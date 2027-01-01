//! Versioned `.reef` binary checkpoints for headless restarts and Godot save/resume.
//!
//! A checkpoint holds the tank config plus every piece of state that evolves or is expensive to
//! solve: the quasi-steady flow, Darcy and light caches, temperature, all chemistry
//! (bulk water, live-rock pores, sand and plenum), CCA, ecology (detritus, algae, microfauna,
//! snails and their RNG state) and the clock. Only the procedural aquascape bake is redone on
//! load, because it is cheap and deterministic from the config. A loaded world continues
//! bit-for-bit like the world that was saved.
//!
//! Layout: `b"REEF"`, `u32` format version, then sections, each a name (`u8` length, UTF-8), the `u64` length of what
//! follows, and that, encoded with [postcard]. All numbers are little-endian.
//!
//! New state gets a section of its own, read with [`Sections::or_default`]: a save from before it then loads without
//! any other change, and needs no new version. So does a new species, as long as counts per species go through
//! [`crate::per_species`]. The version only changes when an existing section changes its meaning; give that section
//! another name instead if you can. [`old`] reads what was written before there were sections.

mod old;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use reef_kernels::chem::{PoreReactionParams, N_SPECIES};
use reef_procgen::{bake_aquascape, AquascapeField};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::config::TankConfig;
use crate::coral::{CoralState, StonySpecies};
use crate::coral_sheet::Sheet;
use crate::cucumber::CucumberState;
use crate::ecology::EcologyState;
use crate::fish::FishState;
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::MacroalgaState;
use crate::mat_coral::MatCoralState;
use crate::obstruction::{water_cells, FlowUpkeep, SavedUpkeep};
use crate::per_species;
use crate::percolation::{DarcyFlowCache, SandBedChemState};
use crate::refugium::Refugium;
use crate::sand_star::SandStarState;
use crate::sandbed::SandSurface;
use crate::settled::SettledState;
use crate::shrimp::ShrimpState;
use crate::skimmer::Skimmate;
use crate::snail_life::SnailLife;
use crate::thermal::ThermalState;
use crate::urchin::{UrchinSpecies, UrchinState};
use crate::world::ReefWorld;

const MAGIC: &[u8; 4] = b"REEF";
/// Version 46 holds sections. Versions 7 to 45 still load, see [`old`].
pub const FORMAT_VERSION: u32 = 46;

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Append the section `name`.
fn put(out: &mut Vec<u8>, name: &str, value: &impl Serialize) -> io::Result<()> {
    out.push(u8::try_from(name.len()).expect("a short name"));
    out.extend_from_slice(name.as_bytes());
    let at = out.len();
    out.extend_from_slice(&[0; 8]);
    postcard::to_io(value, &mut *out).map_err(|e| invalid(format!("encode .reef {name}: {e}")))?;
    let len = (out.len() - at - 8) as u64;
    out[at..at + 8].copy_from_slice(&len.to_le_bytes());
    Ok(())
}

/// The sections of a file that have not been read yet.
struct Sections<'a>(BTreeMap<&'a str, &'a [u8]>);

impl<'a> Sections<'a> {
    fn split(mut rest: &'a [u8]) -> io::Result<Self> {
        let mut take = |n: usize| -> io::Result<&'a [u8]> {
            let (part, left) = (rest.split_at_checked(n))
                .ok_or_else(|| invalid("The .reef checkpoint is cut short"))?;
            rest = left;
            Ok(part)
        };
        let mut all = BTreeMap::new();
        while let Ok(n) = take(1) {
            let name = std::str::from_utf8(take(n[0] as usize)?);
            let name = name.map_err(|_| invalid("bad name of a .reef section"))?;
            let len = u64::from_le_bytes(take(8)?.try_into().expect("8 bytes"));
            all.insert(name, take(usize::try_from(len).unwrap_or(usize::MAX))?);
        }
        Ok(Self(all))
    }

    fn find<T: DeserializeOwned>(&mut self, name: &str) -> io::Result<Option<T>> {
        let bytes = self.0.remove(name);
        let read = bytes.map(postcard::from_bytes).transpose();
        read.map_err(|e| invalid(format!("decode .reef {name}: {e}")))
    }

    /// What every tank has.
    fn need<T: DeserializeOwned>(&mut self, name: &str) -> io::Result<T> {
        self.find(name)?
            .ok_or_else(|| invalid(format!("The .reef checkpoint has no {name}")))
    }

    /// What older saves may lack.
    fn or_default<T: DeserializeOwned + Default>(&mut self, name: &str) -> io::Result<T> {
        Ok(self.find(name)?.unwrap_or_default())
    }

    /// Whatever is left was written by a build that knows more than this one, and would be lost.
    fn finish(self) -> io::Result<()> {
        let Some((name, _)) = self.0.first_key_value() else {
            return Ok(());
        };
        Err(invalid(format!(
            "The .reef checkpoint was saved by a newer build: this one does not know its {name}"
        )))
    }
}

/// All that a file holds, before the tank is put together from it.
struct Saved {
    config: TankConfig,
    sim_time_s: f64,
    start_hour_of_day: f32,
    flow: FlowFieldCache,
    darcy: DarcyFlowCache,
    light: LightFieldCache,
    thermal: ThermalState,
    sand_chem: SandBedChemState,
    /// Share of each column open to the water, if animals have dug some free.
    dug_free: Option<Vec<f32>>,
    bulk_chem: BulkChemState,
    cca: CcaState,
    ecology: EcologyState,
    sand: SandSurface,
    macroalga: MacroalgaState,
    urchins: UrchinState,
    /// Collector urchins if there are none.
    urchin_kinds: Vec<(UrchinSpecies, Option<usize>)>,
    cucumbers: CucumberState,
    sand_stars: SandStarState,
    settled: SettledState,
    shrimps: ShrimpState,
    fishes: FishState,
    corals: CoralState,
    /// *Stylophora* if there are none.
    coral_kinds: Vec<(StonySpecies, Sheet)>,
    /// Not bare anywhere if there is none.
    coral_flesh: Vec<Vec<f32>>,
    mat_corals: MatCoralState,
    /// Without it the snails start out well fed.
    snails: Option<(SnailLife, Vec<(f32, f32)>)>,
    upkeep: Option<SavedUpkeep>,
    skimmate: Skimmate,
    /// Its flow (L/h), and a checkpoint of its own.
    refugium: Option<(f32, Vec<u8>)>,
}

/// Serialize the full simulation state of `world` into `.reef` bytes.
pub fn checkpoint_to_bytes(world: &ReefWorld) -> io::Result<Vec<u8>> {
    if world.is_refugium() {
        return Err(invalid("the refugium is in the place of the main tank"));
    }
    // JSON, so config fields added later with `#[serde(default)]` still load
    let config =
        serde_json::to_string(&world.config).map_err(|e| invalid(format!("encode config: {e}")))?;
    let mut bytes = Vec::with_capacity(8 << 20);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    let out = &mut bytes;
    put(out, "config", &config)?;
    put(out, "clock", &(world.sim_time_s, world.start_hour_of_day))?;
    put(out, "flow", &world.flow)?;
    put(out, "flow swing", &world.flow.swing)?;
    put(out, "flow upkeep", &SavedUpkeep::of(&world.upkeep))?;
    put(out, "darcy", &world.darcy)?;
    put(out, "light", &world.light)?;
    put(out, "thermal", &world.thermal)?;
    put(out, "sand chemistry", &world.sand_chem)?;
    put(out, "phosphate on sand", &world.sand_chem.po4_on_grains)?;
    put(out, "bed shape", &world.sand_chem.shape)?;
    let open =
        (!world.sand_chem.shape.laid_open.is_empty()).then_some(&world.baked.sand_open_fraction);
    put(out, "sand dug free", &open)?;
    put(out, "water chemistry", &world.bulk_chem)?;
    put(out, "phosphate on rock", &world.bulk_chem.rock_po4)?;
    put(out, "sand", &world.sand)?;
    put(out, "coralline", &world.cca)?;
    put(out, "coralline reserve", &world.cca.reserve_mol)?;
    let ecology = &world.ecology;
    put(out, "ecology", ecology)?;
    put(out, "snails", &(&ecology.life, ecology.snail_eggs()))?;
    put(out, "hair algae", &ecology.hair_g_m2)?;
    put(out, "mucus", &ecology.mucus_c_mol)?;
    put(out, "drifting waste", &ecology.drifting_waste_g)?;
    put(out, "surface film", &ecology.film_g)?;
    let iron = (&ecology.iron_from_sand, ecology.iron_in_water);
    put(out, "iron", &iron)?;
    put(out, "sargassum", &world.macroalga)?;
    put(out, "seaweeds", &world.macroalga.seaweeds)?;
    put(out, "urchins", &world.urchins)?;
    put(out, "urchin species", &world.urchins.kinds())?;
    put(out, "cucumbers", &world.cucumbers)?;
    put(out, "sand stars", &world.sand_stars)?;
    put(out, "settled", &world.settled)?;
    put(out, "shrimps", &world.shrimps)?;
    put(out, "fishes", &world.fishes)?;
    put(
        out,
        "fishes suffocated",
        &world.fishes.suffocated.as_slice(),
    )?;
    put(out, "burrows", &world.fishes.burrows)?;
    put(out, "stony corals", &world.corals)?;
    put(out, "stony species", &world.corals.kinds())?;
    put(out, "stony flesh", &world.corals.flesh())?;
    put(out, "mat corals", &world.mat_corals)?;
    put(out, "skimmate", &world.skimmate)?;
    if let Some(r) = world.refugium.as_deref() {
        put(
            out,
            "refugium",
            &(r.flow_lph, checkpoint_to_bytes(&r.world)?),
        )?;
    }
    Ok(bytes)
}

fn read(bytes: &[u8]) -> io::Result<Saved> {
    let mut s = Sections::split(bytes)?;
    let config: String = s.need("config")?;
    let (sim_time_s, start_hour_of_day) = s.need("clock")?;
    let mut saved = Saved {
        config: serde_json::from_str(&config)
            .map_err(|e| invalid(format!("decode config: {e}")))?,
        sim_time_s,
        start_hour_of_day,
        flow: s.need("flow")?,
        darcy: s.need("darcy")?,
        light: s.need("light")?,
        thermal: s.need("thermal")?,
        sand_chem: s.need("sand chemistry")?,
        dug_free: None,
        bulk_chem: s.need("water chemistry")?,
        cca: s.need("coralline")?,
        ecology: s.need("ecology")?,
        sand: s.need("sand")?,
        macroalga: s.or_default("sargassum")?,
        urchins: s.or_default("urchins")?,
        urchin_kinds: s.or_default("urchin species")?,
        cucumbers: s.or_default("cucumbers")?,
        sand_stars: s.or_default("sand stars")?,
        settled: s.or_default("settled")?,
        shrimps: s.or_default("shrimps")?,
        fishes: s.or_default("fishes")?,
        corals: s.or_default("stony corals")?,
        coral_kinds: s.or_default("stony species")?,
        coral_flesh: s.or_default("stony flesh")?,
        mat_corals: s.or_default("mat corals")?,
        snails: s.find("snails")?,
        upkeep: s.find("flow upkeep")?,
        skimmate: s.or_default("skimmate")?,
        refugium: s.find("refugium")?,
    };
    saved.flow.swing = s.or_default("flow swing")?;
    saved.sand_chem.po4_on_grains = s.or_default("phosphate on sand")?;
    saved.sand_chem.shape = s.or_default("bed shape")?;
    saved.dug_free = s.or_default("sand dug free")?;
    saved.bulk_chem.rock_po4 = s.or_default("phosphate on rock")?;
    saved.cca.reserve_mol = s.or_default("coralline reserve")?;
    let ecology = &mut saved.ecology;
    ecology.hair_g_m2 = s.or_default("hair algae")?;
    ecology.mucus_c_mol = s.or_default("mucus")?;
    ecology.drifting_waste_g = s.or_default("drifting waste")?;
    ecology.film_g = s.or_default("surface film")?;
    (ecology.iron_from_sand, ecology.iron_in_water) = s.or_default("iron")?;
    saved.macroalga.seaweeds = s.or_default("seaweeds")?;
    let suffocated: Vec<u32> = s.or_default("fishes suffocated")?;
    saved.fishes.suffocated = per_species::padded(&suffocated);
    saved.fishes.burrows = s.or_default("burrows")?;
    s.finish()?;
    Ok(saved)
}

/// Rebuild a world from `.reef` bytes produced by [`checkpoint_to_bytes`].
pub fn checkpoint_from_bytes(bytes: &[u8]) -> io::Result<ReefWorld> {
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return Err(invalid("Invalid .reef checkpoint magic header"));
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    match version {
        FORMAT_VERSION => assemble(read(&bytes[8..])?),
        old::FIRST_VERSION..=old::LAST_VERSION => assemble(old::read(version, &bytes[8..])?),
        _ => Err(invalid(format!(
            "Unsupported .reef format version {version} (this build reads version {FORMAT_VERSION}; \
             version 1 files did not hold enough state to resume a tank; version 2 lacks turbulence and wave box state; version 3 lacks the live sand surface; versions 4 and 5 were saved with rock lobes that hung by thin necks, since cut away)"
        ))),
    }
}

/// Bake the rock again, and work out what follows from the rest.
fn assemble(saved: Saved) -> io::Result<ReefWorld> {
    let Saved {
        config,
        sim_time_s,
        start_hour_of_day,
        flow,
        darcy,
        light,
        thermal,
        mut sand_chem,
        dug_free,
        mut bulk_chem,
        mut cca,
        mut ecology,
        mut sand,
        macroalga,
        mut urchins,
        urchin_kinds,
        cucumbers,
        sand_stars,
        settled,
        shrimps,
        fishes,
        mut corals,
        coral_kinds,
        coral_flesh,
        mat_corals,
        snails,
        upkeep,
        skimmate,
        refugium,
    } = saved;
    let field =
        AquascapeField::from_config(config.dimensions, config.bed.clone(), &config.aquascape);
    let mut baked = bake_aquascape(field);
    if baked.bulk_dims != flow.bulk_dims
        || baked.patches.len() != light.n_patches
        || darcy.dims != sand_chem.dims
    {
        return Err(invalid(
            "The .reef checkpoint does not match the aquascape rebuilt from its config \
             (the rock generator changed since it was saved: start a new tank)",
        ));
    }

    if let Some(open) = dug_free {
        baked.sand_open_fraction = open;
    }
    corals.set_kinds(coral_kinds);
    urchins.set_kinds(urchin_kinds);
    corals.set_flesh(coral_flesh);

    // What a save is too old for starts at nothing; the iron and the phosphate on sand and rock are worked out again
    // at the first step
    cca.reserve_mol.resize(baked.patches.len(), 0.0);
    ecology.hair_g_m2.resize(ecology.n_patches, 0.0);
    ecology.set_snail_life(snails, &baked);
    ecology.refresh_walkable(&baked);
    ecology.block_patches(&corals.blocked);
    ecology.block_patches(&mat_corals.blocked);
    ecology.block_patches(&settled.blocked);
    // Reaction rates belong to the model, not to the tank: an older save runs on today's
    bulk_chem.reaction_params = PoreReactionParams::default();
    let upkeep = upkeep.map_or_else(FlowUpkeep::default, |u| {
        u.restore(&baked, &config, &sand_chem.shape, &flow)
    });
    baked.patches.bulk_cell_idx = water_cells(&baked, &upkeep.shape, &flow);
    sand.follow(&upkeep.shape, baked.lbm_dims.dx);
    sand.mind_screen(&config.bed);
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
        darcy,
        light,
        thermal,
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
        sim_time_s,
        start_hour_of_day,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlowSolveOptions, LightSolveOptions, SeaweedSpecies};

    fn tank() -> ReefWorld {
        ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions::steps(60, 20, 10),
            LightSolveOptions::samples(2, 2, 2),
        )
    }

    /// The file without one of its sections.
    fn without(bytes: &[u8], name: &str) -> Vec<u8> {
        let mut all = Sections::split(&bytes[8..]).unwrap().0;
        all.remove(name).expect(name);
        let mut out = bytes[..8].to_vec();
        for (name, part) in all {
            out.push(name.len() as u8);
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&(part.len() as u64).to_le_bytes());
            out.extend_from_slice(part);
        }
        out
    }

    #[test]
    fn a_save_may_lack_a_section_but_not_hold_an_unknown_one() {
        let bytes = checkpoint_to_bytes(&tank()).unwrap();
        let same = checkpoint_from_bytes(&bytes).unwrap();
        assert!(checkpoint_to_bytes(&same).unwrap() == bytes);

        let older = checkpoint_from_bytes(&without(&bytes, "sargassum")).unwrap();
        assert!(!same.macroalga.plants.is_empty() && older.macroalga.plants.is_empty());
        let mut older = checkpoint_from_bytes(&without(&bytes, "seaweeds")).unwrap();
        older.set_seaweed(SeaweedSpecies::Ulva, 1);
        older.step_seconds(3600.0);
        assert_eq!(older.macroalga.seaweeds.tufts.len(), 1);
        let broken = checkpoint_from_bytes(&without(&bytes, "ecology"));
        assert!(broken.unwrap_err().to_string().contains("no ecology"));

        let mut newer = bytes.clone();
        put(&mut newer, "dolphins", &2_u32).unwrap();
        let refused = checkpoint_from_bytes(&newer).unwrap_err().to_string();
        assert!(refused.contains("newer build") && refused.contains("dolphins"));
    }

    /// Version 7 saves end where the macroalga now starts: they load as the plantless tanks they were.
    #[test]
    fn saves_from_before_the_macroalga_load_without_one() {
        let w = tank();
        let mut old = MAGIC.to_vec();
        old.extend_from_slice(&old::FIRST_VERSION.to_le_bytes());
        let state = (
            serde_json::to_string(&w.config).unwrap(),
            w.sim_time_s,
            w.start_hour_of_day,
            (&w.flow, &w.darcy, &w.light, &w.thermal),
            (&w.sand_chem, &w.bulk_chem, &w.cca, &w.ecology, &w.sand),
        );
        postcard::to_io(&state, &mut old).unwrap();
        let mut loaded = checkpoint_from_bytes(&old).expect("version 7");
        assert!(loaded.macroalga.plants.is_empty() && !loaded.config.macroalga.sargassum);
        assert_eq!(loaded.bulk_chem.conc, w.bulk_chem.conc);
        loaded.set_sargassum(true);
        loaded.step_seconds(3600.0);
        assert!(!loaded.macroalga.plants.is_empty());
        assert!(loaded.bulk_chem.conc.iter().all(|c| c.is_finite()));
    }
}
