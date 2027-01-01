//! Reads `.reef` files from before the sections (versions 7 to 45): the state in a fixed order, to which each version
//! appended something. What a save is too old for stays as it is by default. No new version is ever added here.

use std::io;

use serde::Deserialize;

use super::{invalid, Saved};
use crate::burrow::Burrow;
use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::coral::CoralState;
use crate::cucumber::CucumberState;
use crate::ecology::EcologyState;
use crate::fish::{FishSpecies, FishStateV21};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{MacroalgaState, MacroalgaStateV8};
use crate::mat_coral::MatCoralState;
use crate::percolation::{DarcyFlowCache, SandBedChemState};
use crate::sandbed::SandSurface;
use crate::seaweed::{SeaweedState, SeaweedStateV45};
use crate::settled::SettledStateV45;
use crate::shrimp::{ShrimpStateV36, ShrimpStateV44, ShrimpStateV45};
use crate::snail_life::{
    SnailLifeV14, SnailLifeV24, SnailLifeV31, SnailLifeV35, SnailLifeV38, SnailLifeV42,
    SnailLifeV45,
};
use crate::thermal::ThermalState;
use crate::urchin::UrchinState;

/// The last version of this kind.
pub(super) const LAST_VERSION: u32 = 45;
/// The first one that still loads.
pub(super) const FIRST_VERSION: u32 = VERSION_WITHOUT_MACROALGA;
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

/// What every version begins with.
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

fn unread(e: postcard::Error) -> io::Error {
    invalid(format!("decode .reef macroalga: {e}"))
}

pub(super) fn read(version: u32, bytes: &[u8]) -> io::Result<Saved> {
    let (ck, rest): (Checkpoint, &[u8]) =
        postcard::take_from_bytes(bytes).map_err(|e| invalid(format!("decode .reef: {e}")))?;
    let mut s = Saved {
        config: serde_json::from_str(&ck.config_json)
            .map_err(|e| invalid(format!("decode config: {e}")))?,
        sim_time_s: ck.sim_time_s,
        start_hour_of_day: ck.start_hour_of_day,
        flow: ck.flow,
        darcy: ck.darcy,
        light: ck.light,
        thermal: ck.thermal,
        sand_chem: ck.sand_chem,
        dug_free: None,
        bulk_chem: ck.bulk_chem,
        cca: ck.cca,
        ecology: ck.ecology,
        sand: ck.sand,
        macroalga: Default::default(),
        urchins: Default::default(),
        urchin_kinds: Default::default(),
        cucumbers: Default::default(),
        sand_stars: Default::default(),
        settled: Default::default(),
        shrimps: Default::default(),
        fishes: Default::default(),
        corals: Default::default(),
        coral_kinds: Default::default(),
        coral_flesh: Default::default(),
        mat_corals: Default::default(),
        snails: None,
        upkeep: None,
        skimmate: Default::default(),
        refugium: None,
    };
    type Living = (
        MacroalgaState,
        UrchinState,
        CucumberState,
        CoralState,
        MatCoralState,
    );
    let mut seaweeds = SeaweedState::default();
    let living: Living = match version {
        VERSION_WITHOUT_MACROALGA => {
            s.config.macroalga.sargassum = false;
            Default::default()
        }
        VERSION_ONE_MACROALGA => {
            let one: MacroalgaStateV8 = postcard::from_bytes(rest).map_err(unread)?;
            (
                one.into(),
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            )
        }
        VERSION_WITHOUT_CUCUMBERS => {
            let (m, u) = postcard::from_bytes(rest).map_err(unread)?;
            (
                m,
                u,
                Default::default(),
                Default::default(),
                Default::default(),
            )
        }
        VERSION_WITHOUT_CORALS => {
            let (m, u, c) = postcard::from_bytes(rest).map_err(unread)?;
            (m, u, c, Default::default(), Default::default())
        }
        VERSION_WITHOUT_MAT_CORALS => {
            let (m, u, c, k) = postcard::from_bytes(rest).map_err(unread)?;
            (m, u, c, k, Default::default())
        }
        VERSION_ONE_STONY_CORAL => postcard::from_bytes(rest).map_err(unread)?,
        _ => {
            let mut rest = rest;
            let all = take(&mut rest)?;
            s.coral_kinds = take(&mut rest)?;
            if version == VERSION_SHRIMP_DRAFT {
                return Err(invalid(
                    "Version 15 .reef files come from an unfinished build",
                ));
            }
            if version > VERSION_WITHOUT_STAR_SNAILS {
                let (life, eggs) = take::<(SnailLifeV45, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_SAND_STARS {
                let (life, eggs) = take::<(SnailLifeV42, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_CRABS {
                let (life, eggs) = take::<(SnailLifeV38, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_COLLONISTA {
                let (life, eggs) = take::<(SnailLifeV35, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_HERMITS {
                let (life, eggs) = take::<(SnailLifeV31, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_THREE_SNAILS {
                let (life, eggs) = take::<(SnailLifeV24, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            } else if version > VERSION_WITHOUT_SNAIL_LIFE {
                let (life, eggs) = take::<(SnailLifeV14, _)>(&mut rest)?;
                s.snails = Some((life.into(), eggs));
            }
            if version > VERSION_WITHOUT_SHRIMPS {
                s.shrimps = if version > VERSION_FOUR_SHRIMPS {
                    take::<ShrimpStateV45>(&mut rest)?.into()
                } else if version > VERSION_THREE_SHRIMPS {
                    take::<ShrimpStateV44>(&mut rest)?.into()
                } else {
                    take::<ShrimpStateV36>(&mut rest)?.into()
                };
            }
            if version > VERSION_ONE_FISH {
                s.fishes = take(&mut rest)?;
            } else if version > VERSION_WITHOUT_FISHES {
                s.fishes = take::<FishStateV21>(&mut rest)?.into();
            }
            if version > VERSION_WITHOUT_CRUST_RESERVE {
                s.cca.reserve_mol = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_UPKEEP {
                s.upkeep = Some(take(&mut rest)?);
            }
            if version > VERSION_WITHOUT_SWING {
                s.flow.swing = take(&mut rest)?;
            }
            if version > VERSION_ALL_FLESH {
                s.coral_flesh = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_HAIR {
                s.ecology.hair_g_m2 = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_MUCUS {
                s.ecology.mucus_c_mol = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SKIMMER {
                s.skimmate = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_REFUGIUM {
                s.refugium = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_DRIFT {
                s.ecology.drifting_waste_g = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_FILM {
                s.ecology.film_g = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BREATH {
                if version > VERSION_SIXTEEN_FISHES {
                    let all: [u32; 17] = take(&mut rest)?;
                    s.fishes.suffocated[..all.len()].copy_from_slice(&all);
                } else if version > VERSION_SEVEN_FISHES {
                    let first: [u32; 16] = take(&mut rest)?;
                    s.fishes.suffocated[..first.len()].copy_from_slice(&first);
                } else {
                    let first: [u32; 7] = take(&mut rest)?;
                    s.fishes.suffocated[..first.len()].copy_from_slice(&first);
                }
            }
            if version > VERSION_WITHOUT_IRON {
                (s.ecology.iron_from_sand, s.ecology.iron_in_water) = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BOUND_PHOSPHATE {
                (s.sand_chem.po4_on_grains, s.bulk_chem.rock_po4) = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SETTLED {
                s.settled = take::<SettledStateV45>(&mut rest)?.into();
            }
            if version > VERSION_THREE_SHRIMPS {
                s.urchin_kinds = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_SAND_STARS {
                s.sand_stars = take(&mut rest)?;
            }
            if version > VERSION_WITHOUT_BURROW {
                if version > VERSION_FOUR_SHRIMPS {
                    s.fishes.burrows = take(&mut rest)?;
                } else if version > VERSION_ONE_BURROW {
                    let of_gobies: Vec<(FishSpecies, Burrow)> = take(&mut rest)?;
                    let of_gobies = of_gobies.into_iter();
                    s.fishes.burrows = of_gobies.map(|(s, b)| (Some(s), b)).collect();
                } else {
                    s.fishes.set_only_burrow(take(&mut rest)?);
                }
            }
            if version > VERSION_WITHOUT_SEAWEEDS {
                seaweeds = take::<SeaweedStateV45>(&mut rest)?.into();
            }
            all
        }
    };
    (s.macroalga, s.urchins, s.cucumbers, s.corals, s.mat_corals) = living;
    s.macroalga.seaweeds = seaweeds;
    Ok(s)
}
