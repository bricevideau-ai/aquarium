//! Versioned `.reef` binary checkpoints for headless restarts and Godot save/resume.
//!
//! A checkpoint holds the tank config plus every piece of state that evolves or is expensive to
//! solve: the quasi-steady flow, Darcy and light caches, temperature, all chemistry
//! (bulk water, live-rock pores, sand and plenum), CCA, ecology (detritus, algae, microfauna,
//! snails and their RNG state) and the clock. Only the procedural aquascape bake is redone on
//! load, because it is cheap and deterministic from the config. A loaded world continues
//! bit-for-bit like the world that was saved.
//!
//! Layout: `b"REEF"`, `u32` format version (LE), then a [postcard] payload of the checkpoint.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use reef_kernels::chem::{PoreReactionParams, N_SPECIES};
use reef_procgen::{bake_aquascape, AquascapeField};
use serde::{Deserialize, Serialize};

use crate::burrow::Burrow;
use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::config::TankConfig;
use crate::coral::CoralState;
use crate::cucumber::CucumberState;
use crate::ecology::EcologyState;
use crate::fish::{FishSpecies, FishState, FishStateV21};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{MacroalgaState, MacroalgaStateV8};
use crate::mat_coral::MatCoralState;
use crate::obstruction::{water_cells, FlowUpkeep, SavedUpkeep};
use crate::percolation::{DarcyFlowCache, SandBedChemState};
use crate::refugium::Refugium;
use crate::sand_star::SandStarState;
use crate::sandbed::SandSurface;
use crate::seaweed::SeaweedState;
use crate::settled::SettledState;
use crate::shrimp::{ShrimpState, ShrimpStateV36, ShrimpStateV42};
use crate::snail_life::{
    SnailLife, SnailLifeV14, SnailLifeV24, SnailLifeV31, SnailLifeV35, SnailLifeV38, SnailLifeV42,
};
use crate::thermal::ThermalState;
use crate::urchin::UrchinState;
use crate::world::ReefWorld;

const MAGIC: &[u8; 4] = b"REEF";
/// Version 1 only stored temperatures and a few cached fields and could not restore a world.
/// Version 8 appended a single macroalga to version 7, version 9 holds several, and urchins, and
/// version 10 appended sea cucumbers, version 11 stony corals, version 12 mat
/// corals (*Xenia*), and version 13 the species of the stony corals (before, all were
/// *Stylophora*), and version 14 how the snails feed and breed (snails of older saves start out
/// well fed), version 16 dove snails and *Nassarius*, version 17 shrimps, version 18 fishes, version 19 the
/// sugars that coralline crusts hold, version 20 the corals and sand the flow was solved around, version 21 the swing of pulsing
/// pumps, version 22 more than one species of fish, version 23 which parts of the stony corals are
/// bare (in older saves none), version 24 hair algae (in older saves none),
/// version 25 hermit crabs, and version 26 the mucus on the sand, and version 27 what the skimmer took out (in older saves
/// none), and version 28 the refugium, a checkpoint within the checkpoint, version 29 the drifting waste, version 30 the film on the water, version 31 how many fishes suffocated, version 32 the counts of *Collonista*, version 33 the iron that leaves the sand, version 34 the phosphate on sand and rock, version 35 anemones, giant clams and feather dusters, and version 36 the counts of emerald crabs, brittle stars, *Astraea* and *Turbo*, version 37 coral banded shrimps and which species the urchins are, version 38 the counts of nine more fishes that suffocated, version 39 sand stars and the counts of serpent stars, version 40 the burrow of the gobies, version 41 the count of pink-spotted gobies that suffocated, version 42 a burrow for each species of goby (in older saves they share one), version 43 the counts of spiny star snails, version 44 the seaweeds other than the *Sargassum*, and version 45 the counts of pistol shrimps and the burrow of those that live alone. All of them still load. Version 15 was an unfinished build of the shrimps.
pub const FORMAT_VERSION: u32 = 45;
const VERSION_WITHOUT_MACROALGA: u32 = 7;
const VERSION_ONE_MACROALGA: u32 = 8;
const VERSION_WITHOUT_CUCUMBERS: u32 = 9;
const VERSION_WITHOUT_CORALS: u32 = 10;
const VERSION_WITHOUT_MAT_CORALS: u32 = 11;
const VERSION_ONE_STONY_CORAL: u32 = 12;
const VERSION_WITHOUT_SNAIL_LIFE: u32 = 13;
const VERSION_THREE_SNAILS: u32 = 14;
const VERSION_SHRIMP_DRAFT: u32 = 15;
const VERSION_WITHOUT_SHRIMPS: u32 = 16;
const VERSION_WITHOUT_FISHES: u32 = 17;
const VERSION_WITHOUT_CRUST_RESERVE: u32 = 18;
const VERSION_WITHOUT_UPKEEP: u32 = 19;
const VERSION_WITHOUT_SWING: u32 = 20;
const VERSION_ONE_FISH: u32 = 21;
const VERSION_ALL_FLESH: u32 = 22;
const VERSION_WITHOUT_HAIR: u32 = 23;
const VERSION_WITHOUT_HERMITS: u32 = 24;
const VERSION_WITHOUT_MUCUS: u32 = 25;
const VERSION_WITHOUT_SKIMMER: u32 = 26;
const VERSION_WITHOUT_REFUGIUM: u32 = 27;
const VERSION_WITHOUT_DRIFT: u32 = 28;
const VERSION_WITHOUT_FILM: u32 = 29;
const VERSION_WITHOUT_BREATH: u32 = 30;
const VERSION_WITHOUT_COLLONISTA: u32 = 31;
const VERSION_WITHOUT_IRON: u32 = 32;
const VERSION_WITHOUT_BOUND_PHOSPHATE: u32 = 33;
const VERSION_WITHOUT_SETTLED: u32 = 34;
const VERSION_WITHOUT_CRABS: u32 = 35;
const VERSION_THREE_SHRIMPS: u32 = 36;
const VERSION_SEVEN_FISHES: u32 = 37;
const VERSION_WITHOUT_SAND_STARS: u32 = 38;
const VERSION_WITHOUT_BURROW: u32 = 39;
const VERSION_SIXTEEN_FISHES: u32 = 40;
const VERSION_ONE_BURROW: u32 = 41;
const VERSION_WITHOUT_STAR_SNAILS: u32 = 42;
const VERSION_WITHOUT_SEAWEEDS: u32 = 43;
const VERSION_FOUR_SHRIMPS: u32 = 44;

#[derive(Serialize)]
struct CheckpointRef<'a> {
    /// JSON, so config fields added later with `#[serde(default)]` still load
    config_json: String,
    sim_time_s: f64,
    start_hour_of_day: f32,
    flow: &'a FlowFieldCache,
    darcy: &'a DarcyFlowCache,
    light: &'a LightFieldCache,
    thermal: &'a ThermalState,
    sand_chem: &'a SandBedChemState,
    bulk_chem: &'a BulkChemState,
    cca: &'a CcaState,
    ecology: &'a EcologyState,
    sand: &'a SandSurface,
}

#[derive(Deserialize)]
struct Checkpoint {
    config_json: String,
    sim_time_s: f64,
    start_hour_of_day: f32,
    flow: FlowFieldCache,
    darcy: DarcyFlowCache,
    light: LightFieldCache,
    thermal: ThermalState,
    sand_chem: SandBedChemState,
    bulk_chem: BulkChemState,
    cca: CcaState,
    ecology: EcologyState,
    sand: SandSurface,
}

/// Read the next `T` off the front of `rest`.
fn take<T: for<'a> Deserialize<'a>>(rest: &mut &[u8]) -> io::Result<T> {
    let (value, left) =
        postcard::take_from_bytes(rest).map_err(|e| invalid(format!("decode .reef: {e}")))?;
    *rest = left;
    Ok(value)
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Serialize the full simulation state of `world` into `.reef` bytes.
pub fn checkpoint_to_bytes(world: &ReefWorld) -> io::Result<Vec<u8>> {
    if world.is_refugium() {
        return Err(invalid("the refugium is in the place of the main tank"));
    }
    let config_json =
        serde_json::to_string(&world.config).map_err(|e| invalid(format!("encode config: {e}")))?;
    let ck = CheckpointRef {
        config_json,
        sim_time_s: world.sim_time_s,
        start_hour_of_day: world.start_hour_of_day,
        flow: &world.flow,
        darcy: &world.darcy,
        light: &world.light,
        thermal: &world.thermal,
        sand_chem: &world.sand_chem,
        bulk_chem: &world.bulk_chem,
        cca: &world.cca,
        ecology: &world.ecology,
        sand: &world.sand,
    };
    let refugium = match world.refugium.as_deref() {
        Some(r) => Some((r.flow_lph, checkpoint_to_bytes(&r.world)?)),
        None => None,
    };
    let mut out = Vec::with_capacity(8 << 20);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    postcard::to_io(&ck, &mut out).map_err(|e| invalid(format!("encode .reef: {e}")))?;
    postcard::to_io(
        &(
            &world.macroalga,
            &world.urchins,
            &world.cucumbers,
            &world.corals,
            &world.mat_corals,
            &world.corals.kinds(),
            &world.ecology.life,
            &world.ecology.snail_eggs(),
            &world.shrimps,
            &world.fishes,
            &world.cca.reserve_mol,
            SavedUpkeep::of(&world.upkeep),
            &world.flow.swing,
            &world.corals.flesh(),
            &world.ecology.hair_g_m2,
            (
                &world.ecology.mucus_c_mol,
                &world.skimmate,
                &refugium,
                &world.ecology.drifting_waste_g,
                &world.ecology.film_g,
                &world.fishes.suffocated,
                (&world.ecology.iron_from_sand, world.ecology.iron_in_water),
                (&world.sand_chem.po4_on_grains, &world.bulk_chem.rock_po4),
                &world.settled,
                &world.urchins.kinds(),
                &world.sand_stars,
                &world.fishes.burrows,
                &world.macroalga.seaweeds,
            ),
        ),
        &mut out,
    )
    .map_err(|e| invalid(format!("encode .reef macroalga: {e}")))?;
    Ok(out)
}

/// Rebuild a world from `.reef` bytes produced by [`checkpoint_to_bytes`].
pub fn checkpoint_from_bytes(bytes: &[u8]) -> io::Result<ReefWorld> {
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return Err(invalid("Invalid .reef checkpoint magic header"));
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if !(VERSION_WITHOUT_MACROALGA..=FORMAT_VERSION).contains(&version) {
        return Err(invalid(format!(
            "Unsupported .reef format version {version} (this build reads version {FORMAT_VERSION}; \
             version 1 files did not hold enough state to resume a tank; version 2 lacks turbulence and wave box state; version 3 lacks the live sand surface; versions 4 and 5 were saved with rock lobes that hung by thin necks, since cut away)"
        )));
    }
    let (ck, rest): (Checkpoint, &[u8]) = postcard::take_from_bytes(&bytes[8..])
        .map_err(|e| invalid(format!("decode .reef: {e}")))?;

    let mut config: TankConfig = serde_json::from_str(&ck.config_json)
        .map_err(|e| invalid(format!("decode config: {e}")))?;
    let field =
        AquascapeField::from_config(config.dimensions, config.bed.clone(), &config.aquascape);
    let mut baked = bake_aquascape(field);
    if baked.bulk_dims != ck.flow.bulk_dims
        || baked.patches.len() != ck.light.n_patches
        || ck.darcy.dims != ck.sand_chem.dims
    {
        return Err(invalid(
            "The .reef checkpoint does not match the aquascape rebuilt from its config \
             (the rock generator changed since it was saved: start a new tank)",
        ));
    }

    let living = |e| invalid(format!("decode .reef macroalga: {e}"));
    type Living = (
        MacroalgaState,
        UrchinState,
        CucumberState,
        CoralState,
        MatCoralState,
    );
    let mut kinds = Vec::new();
    let mut flesh = Vec::new();
    // In an older save all are collector urchins
    let mut urchin_kinds = Vec::new();
    let mut snails: Option<(SnailLife, Vec<(f32, f32)>)> = None;
    let mut settled = SettledState::default();
    let mut sand_stars = SandStarState::default();
    let mut shrimps = ShrimpState::default();
    let mut fishes = FishState::default();
    let mut upkeep: Option<SavedUpkeep> = None;
    let mut hair: Vec<f32> = Vec::new();
    let (mut mucus_c_mol, mut skimmate) = Default::default();
    let mut refugium: Option<(f32, Vec<u8>)> = None;
    let (mut drifting_waste_g, mut film_g) = (0.0, 0.0);
    // Worked out again at the first step of an older save
    let mut iron: (Vec<f32>, f32) = Default::default();
    // In balance with the water at the first step of an older save
    let mut held_po4: (Vec<f32>, Vec<f32>) = Default::default();
    let mut flow = ck.flow;
    let mut cca = ck.cca;
    cca.reserve_mol = vec![0.0; baked.patches.len()];
    let mut seaweeds = SeaweedState::default();
    let (mut macroalga, mut urchins, cucumbers, mut corals, mat_corals): Living = match version {
        VERSION_WITHOUT_MACROALGA => {
            config.macroalga.sargassum = false;
            Default::default()
        }
        VERSION_ONE_MACROALGA => {
            let one: MacroalgaStateV8 = postcard::from_bytes(rest).map_err(living)?;
            (
                one.into(),
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            )
        }
        VERSION_WITHOUT_CUCUMBERS => {
            let (m, u) = postcard::from_bytes(rest).map_err(living)?;
            (
                m,
                u,
                Default::default(),
                Default::default(),
                Default::default(),
            )
        }
        VERSION_WITHOUT_CORALS => {
            let (m, u, c) = postcard::from_bytes(rest).map_err(living)?;
            (m, u, c, Default::default(), Default::default())
        }
        VERSION_WITHOUT_MAT_CORALS => {
            let (m, u, c, k) = postcard::from_bytes(rest).map_err(living)?;
            (m, u, c, k, Default::default())
        }
        VERSION_ONE_STONY_CORAL => postcard::from_bytes(rest).map_err(living)?,
        _ => {
            let mut rest = rest;
            let all = take(&mut rest)?;
            kinds = take(&mut rest)?;
            if version == VERSION_SHRIMP_DRAFT {
                return Err(invalid(
                    "Version 15 .reef files come from an unfinished build",
                ));
            }
            // Each version appended something: what a save is too old for stays as it is by default
            if version > VERSION_WITHOUT_STAR_SNAILS {
                snails = Some(take(&mut rest)?);
            } else if version > VERSION_WITHOUT_SAND_STARS {
                let (life, eggs) = take::<(SnailLifeV42, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_CRABS {
                let (life, eggs) = take::<(SnailLifeV38, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_COLLONISTA {
                let (life, eggs) = take::<(SnailLifeV35, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_HERMITS {
                let (life, eggs) = take::<(SnailLifeV31, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            } else if version > VERSION_THREE_SNAILS {
                let (life, eggs) = take::<(SnailLifeV24, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_SNAIL_LIFE {
                let (life, eggs) = take::<(SnailLifeV14, _)>(&mut rest)?;
                snails = Some((life.into(), eggs));
            }
            if version > VERSION_WITHOUT_SHRIMPS {
                shrimps = if version > VERSION_FOUR_SHRIMPS {
                    take(&mut rest)?
                } else if version > VERSION_THREE_SHRIMPS {
                    take::<ShrimpStateV42>(&mut rest)?.into()
                } else {
                    take::<ShrimpStateV36>(&mut rest)?.into()
                };
            }
            if version > VERSION_ONE_FISH {
                fishes = take(&mut rest)?;
            } else if version > VERSION_WITHOUT_FISHES {
                fishes = take::<FishStateV21>(&mut rest)?.into();
            }
            if version > VERSION_WITHOUT_CRUST_RESERVE {
                cca.reserve_mol = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_UPKEEP {
                upkeep = Some(take(&mut rest)?);
            }
            if version > VERSION_WITHOUT_SWING {
                flow.swing = take(&mut rest)?;
            }
            if version > VERSION_ALL_FLESH {
                flesh = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_HAIR {
                hair = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_MUCUS {
                mucus_c_mol = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SKIMMER {
                skimmate = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_REFUGIUM {
                refugium = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_DRIFT {
                drifting_waste_g = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_FILM {
                film_g = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BREATH {
                if version > VERSION_SIXTEEN_FISHES {
                    fishes.suffocated = take(&mut rest)?;
                } else if version > VERSION_SEVEN_FISHES {
                    let first: [u32; 16] = take(&mut rest)?;
                    fishes.suffocated[..first.len()].copy_from_slice(&first);
                } else {
                    let first: [u32; 7] = take(&mut rest)?;
                    fishes.suffocated[..first.len()].copy_from_slice(&first);
                }
            }
            if version > VERSION_WITHOUT_IRON {
                iron = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BOUND_PHOSPHATE {
                held_po4 = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SETTLED {
                settled = take(&mut rest)?;
            }
            if version > VERSION_THREE_SHRIMPS {
                urchin_kinds = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SAND_STARS {
                sand_stars = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BURROW {
                if version > VERSION_FOUR_SHRIMPS {
                    fishes.burrows = take(&mut rest)?;
                } else if version > VERSION_ONE_BURROW {
                    let of_gobies: Vec<(FishSpecies, Burrow)> = take(&mut rest)?;
                    let of_gobies = of_gobies.into_iter();
                    fishes.burrows = of_gobies.map(|(s, b)| (Some(s), b)).collect();
                } else {
                    fishes.set_only_burrow(take(&mut rest)?);
                }
            }
            if version > VERSION_WITHOUT_SEAWEEDS {
                seaweeds = take(&mut rest)?;
            }
            all
        }
    };
    macroalga.seaweeds = seaweeds;
    corals.set_kinds(kinds);
    urchins.set_kinds(urchin_kinds);
    corals.set_flesh(flesh);

    let mut ecology = ck.ecology;
    hair.resize(ecology.n_patches, 0.0);
    ecology.hair_g_m2 = hair;
    ecology.mucus_c_mol = mucus_c_mol;
    ecology.drifting_waste_g = drifting_waste_g;
    ecology.film_g = film_g;
    (ecology.iron_from_sand, ecology.iron_in_water) = iron;
    ecology.set_snail_life(snails, &baked);
    ecology.refresh_walkable(&baked);
    ecology.block_patches(&corals.blocked);
    ecology.block_patches(&mat_corals.blocked);
    ecology.block_patches(&settled.blocked);
    // Reaction rates belong to the model, not to the tank: an older save runs on today's
    let mut bulk_chem = ck.bulk_chem;
    bulk_chem.reaction_params = PoreReactionParams::default();
    bulk_chem.rock_po4 = held_po4.1;
    let upkeep = upkeep.map_or_else(FlowUpkeep::default, |u| u.restore(&baked, &config, &flow));
    let mut sand = ck.sand;
    baked.patches.bulk_cell_idx = water_cells(&baked, &upkeep.shape, &flow);
    sand.follow(&upkeep.shape, baked.lbm_dims.dx);
    sand.mind_screen(&config.bed);
    let mut sand_chem = ck.sand_chem;
    sand_chem.po4_on_grains = held_po4.0;
    sand_chem.lay_rocks(&baked, &config.bed);
    let refugium = match refugium {
        Some((flow_lph, bytes)) => Some(Box::new(Refugium {
            flow_lph,
            world: checkpoint_from_bytes(&bytes)?,
            taken_mol: [0.0; N_SPECIES],
            main: false,
        })),
        None => None,
    };
    Ok(ReefWorld {
        upkeep,
        config,
        baked,
        flow,
        darcy: ck.darcy,
        light: ck.light,
        thermal: ck.thermal,
        sand_chem,
        bulk_chem,
        cca,
        ecology,
        macroalga,
        urchins,
        cucumbers,
        sand_stars,
        settled,
        shrimps,
        fishes,
        corals,
        mat_corals,
        sand,
        sim_time_s: ck.sim_time_s,
        start_hour_of_day: ck.start_hour_of_day,
        dosed_mol: [0.0; N_SPECIES],
        skimmate,
        refugium,
    })
}

/// Save a full checkpoint of `world` to `path`.
pub fn save_checkpoint(world: &ReefWorld, path: impl AsRef<Path>) -> io::Result<()> {
    let bytes = checkpoint_to_bytes(world)?;
    let mut w = BufWriter::new(File::create(path)?);
    w.write_all(&bytes)?;
    w.flush()
}

/// Load a full checkpoint written by [`save_checkpoint`] and resume the world it holds.
pub fn load_checkpoint(path: impl AsRef<Path>) -> io::Result<ReefWorld> {
    let mut bytes = Vec::new();
    BufReader::new(File::open(path)?).read_to_end(&mut bytes)?;
    checkpoint_from_bytes(&bytes)
}
