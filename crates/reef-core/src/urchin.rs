//! Collector urchins (*Tripneustes gratilla*) and long-spined urchins (*Diadema setosum*): round grazers of rock,
//! glass and sand that browse the Sargassum and a sheet of nori, and scrape everything else, crustose corallines included, down to
//! the bare surface along their path.
//!
//! *D. setosum* spends the day in the darkest hole it can find near by, grazes at night and is back by dawn. It
//! also eats *Xenia*, as in the real tank that this model is compared with.
//!
//! An urchin has soft tissue of fixed composition, a gut and a calcite skeleton. What it eats
//! passes through the gut; it absorbs what it needs to live and grow, breathes out carbon,
//! excretes the nitrogen and phosphorus it does not build in, and drops the rest as feces.
//! Carbon, nitrogen and phosphorus are followed exactly ([`UrchinState::total`]). Its skeleton is
//! taken from the water: calcium, magnesium and alkalinity.
//!
//! Sources: growth to ~56 mm in 147 days in culture (Dworjanyn & Byrne 2018) and 60 mm in 5-10
//! months elsewhere, 1.3 m walked per day (Nojima & Mukai 1985), both as reviewed by Toha et al.
//! 2017; Sargassum among its preferred foods (Seymour et al. 2013); size-dependent feeding (Westbrook
//! et al. 2015). For *D. setosum*: growth from young ones in culture, mass from 722 wild ones, and the
//! way it walks in a night from tagged *D. africanum*, see `docs/sources/urchin-and-cucumber.md`. Constants marked
//! "assumed" have no measurement of these species behind them; those that no species is named with hold for both.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use reef_kernels::chem::{SP_CA, SP_DIC, SP_MG, SP_TA};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::rates::q10_from;
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, SECONDS_PER_DAY};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::cca::{CcaState, FILM_CACO3, N_CCA_MORPHS, TISSUE};
use crate::chemistry::BulkChemState;
use crate::ecology::{
    leave_waste, EcologyState, FILM_G_M2, FILM_NP, LONGEST_FRAME_S, VIEWER_STEP_S,
};
use crate::light::LightFieldCache;
use crate::macroalga::MacroalgaState;
use crate::mat_coral::{MatCoralState, MatSpecies};
use crate::matter::{nh3_wasting, Cnp, Makeup, Surroundings, NH3_LC50_INVERTEBRATE};
use crate::random::{roll, unit_16};
use crate::rockwork::Moves;
use crate::seaweed::Grazer;
use crate::vec3::{cross, dist, normalize, tangent};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UrchinSpecies {
    /// Collector urchin, *Tripneustes gratilla*.
    #[default]
    Tripneustes,
    /// Long-spined urchin, *Diadema setosum*.
    Diadema,
}

/// Everything that tells one species from the other.
#[derive(Clone, Copy, Debug)]
pub struct UrchinTraits {
    pub name: &'static str,
    /// Largest test diameter (m) and growth of a small, well-fed one (m/day).
    pub max_m: f32,
    pub growth_m_day: f32,
    /// Fresh mass (`g`) = `mass.0 * D^mass.1`, D in mm.
    pub mass: (f32, f32),
    /// Distance walked per day (m) by a 6 cm one; goes with the square root of size. Then how active it is by night
    /// and by day, against the mean.
    pub walk_m_day: f32,
    pub night: f32,
    pub day: f32,
    /// Glide speed while walking in real time (m/s), same size.
    pub glide_m_s: f32,
    /// It goes back to a hole for the day.
    pub homes: bool,
    /// Soft corals that it eats.
    pub eats: &'static [MatSpecies],
}

impl UrchinSpecies {
    pub const ALL: [Self; 2] = [Self::Tripneustes, Self::Diadema];

    pub fn traits(self) -> &'static UrchinTraits {
        match self {
            Self::Tripneustes => &UrchinTraits {
                name: "Collector urchin",
                // Largest: Toha et al. 2017. Together they take it from 5 to 57 mm in 147 days (56 measured,
                // Dworjanyn & Byrne 2018)
                max_m: 0.16,
                growth_m_day: 0.45e-3,
                // Assumed; 25-89 g adults are reported
                mass: (0.00075, 2.8),
                walk_m_day: 1.3,
                night: 1.5,
                day: 0.5,
                glide_m_s: 0.0006,
                homes: false,
                eats: &[],
            },
            Self::Diadema => &UrchinTraits {
                name: "Long-spined urchin",
                // Largest of a wild population; 0.5 to 9.5 mm in the first three months of culture
                max_m: 0.089,
                growth_m_day: 0.105e-3,
                // Between the two places measured: 72 g at 50 mm
                mass: (0.00165, 2.73),
                // 3.7 m a night, at up to 33 cm an hour on average (*D. africanum*)
                walk_m_day: 3.7,
                night: 2.0,
                day: 0.0,
                glide_m_s: 0.33 / 3600.0,
                homes: true,
                eats: &[MatSpecies::Xenia],
            },
        }
    }
}

/// Soft-tissue carbon (`mol/g` fresh), and its molar C:N and C:P (assumed, usual for echinoids).
const SOFT_C: f32 = 0.030 / molar_mass::C;
const MAKEUP: Makeup = Makeup {
    c_to_n: 5.0,
    c_to_p: 120.0,
};
/// Test and spines: share of fresh mass that is calcite, and its magnesium.
const SKELETON: f32 = 0.30;
const SKELETON_MG: f32 = 0.12;
/// Molar mass of calcite (g/mol), rounded.
const CALCITE_G_MOL: f32 = 100.0;
/// Respiration of a feeding urchin at 25 C (`mol C/day` at 1 g fresh, times mass^0.75; assumed),
/// and the part left when it starves.
const RESP: f32 = 0.07 * 24.0 / 32_000.0;
const RESP_EXP: f32 = 0.75;
const RESP_AT_C: f32 = 25.0;
const RESP_Q10: f32 = 2.0;
const RESP_STARVED: f32 = 0.4;
/// Most food taken per day (`g` dry at 1 g fresh, times mass^0.6; assumed: ~5% of a small
/// urchin's fresh mass). The gut holds half a day of it.
const INTAKE: f32 = 0.08;
const INTAKE_EXP: f32 = 0.6;
const GUT_DAYS: f32 = 0.5;
/// Most that can be absorbed of the carbon, nitrogen and phosphorus eaten (assumed).
const ABSORB: [f64; 3] = [0.65, 0.75, 0.60];
/// Below this share of its normal soft tissue an urchin dies.
const STARVED: f32 = 0.35;
/// How far above that its breathing slows down for want of food (assumed).
const FASTING_RANGE: f32 = 0.5;
/// It lengthens from this share of its normal soft tissue on, at full speed with this much more, and
/// stores up to `STORES` times the normal. Its skeleton grows from aragonite saturation 1 to 2 (assumed).
const GROWS_FROM: f32 = 0.85;
const GROWS_RANGE: f32 = 0.15;
const STORES: f64 = 1.05;

/// Light, relative to midday, from which on one with a hole goes back to it, and how much faster than at night
/// (assumed).
const GOES_HOME_AT: f32 = 0.05;
const HURRIES: f32 = 2.0;
/// It looks for a hole this far around (m), and takes one this much further off (m) if it gets only so much less
/// light (PAR; assumed).
const HOLE_WITHIN_M: f32 = 0.6;
const HOLE_M_PER_PAR: f32 = 0.01;
/// Its mouth reaches a soft coral that stands this far outside its test (m; assumed).
const CORAL_REACH_M: f32 = 0.012;
/// Size that both speeds hold for (m).
const TYPICAL_DIAMETER_M: f32 = 0.06;
/// How much less a full urchin walks (assumed).
const RESTS_WHEN_FULL: f32 = 0.8;
/// How much faster than its daily ration a hungry one fills its gut, and how full it stops scraping
/// (assumed).
const HASTE: f32 = 4.0;
const SATED: f32 = 0.98;
/// Longest walk (m) still to go once it has found fronds to eat.
const LINGERS_M: f32 = 0.02;
/// Shortest path worth scraping (m), and the least that one step counts for.
const LEAST_SCRAPE_M: f32 = 1e-4;
const LEAST_STEP_M: f32 = 0.001;
/// Patches whose centres are this far outside the trail (m) may still reach into it.
const PATCH_MARGIN_M: f32 = 0.014;
/// Spacing of the trail's points, relative to half its width.
const TRAIL_SPACING: f32 = 0.35;
/// Leaves within reach that attract an urchin fully (g dry), looked for this close to a holdfast (m).
const GOOD_BITE_G: f32 = 0.05;
const PLANT_SMELL_M: f32 = 0.10;
/// Width of the scraped trail relative to the test (assumed: the teeth sweep under the mouth).
const TRAIL_WIDTH: f32 = 0.5;
/// Share scraped off in one pass: diatoms, turf, cyanobacteria, young coralline crust.
const SCRAPE: [f32; 4] = [0.95, 0.85, 0.30, 0.92];
/// A crust thicker than this (mm) comes off only in part.
const CRUST_MM: f32 = 0.4;
/// Half the height of a sheet of nori (m), all of which it can get hold of.
const NORI_HALF_M: f32 = 0.025;
/// How far beyond its test the tube feet can hold on to a frond, in diameters (assumed). What a tall
/// plant carries higher up is out of reach.
const REACH: f32 = 0.5;

/// Dry organic mass per mole of carbon, to fill the gut (`g`).
const G_PER_MOL_C: f32 = 32.0;

/// What is left of a smell one patch further on.
const SCENT_FADE: f32 = 0.93;

/// Trail points older than this are forgotten (days).
const TRAIL_DAYS: f32 = 60.0;

/// What draws an urchin on, relative to a full cover of the thing itself: seaweed, films (hair algae
/// and turf, diatoms, cyanobacteria) and coralline crust (assumed).
mod smell {
    pub const PLANT: f32 = 1.5;
    pub const NORI: f32 = 1.5;
    pub const HAIR: f32 = 0.8;
    pub const TURF: f32 = 0.8;
    pub const DIATOMS: f32 = 0.5;
    pub const CYANO: f32 = 0.05;
    pub const CRUST: f32 = 0.35;
    /// A soft coral that it eats, for those of its kind that do.
    pub const CORAL: f32 = 0.5;
    /// How many patches far it is spread.
    pub const PATCHES: usize = 40;
}

/// How it picks the next patch: marks for the strength of the smell and for the way it comes from when
/// hungry, for going straight on, for chance, for not turning back and for having room (assumed).
mod pick {
    pub const SMELL: f32 = 0.9;
    pub const UPWIND: f32 = 0.2;
    pub const AHEAD: f32 = 0.16;
    pub const CHANCE: f32 = 0.20;
    pub const BACK: f32 = 0.3;
    pub const ROOM: f32 = 0.5;
    /// It keeps this far from others, in diameters.
    pub const APART: f32 = 1.5;
}

/// Where its round body fits. All but the last three relative to its diameter; the test is flatter than a
/// ball, so its centre sits lower than half of that.
mod room {
    pub const CENTRE_HEIGHT: f32 = 0.4;
    pub const CLEARANCE: f32 = 0.35;
    /// Bumps shorter than this do not tilt it.
    pub const RIDES_OVER: f32 = 0.35;
    /// How far, relative to its trail, it may be pushed off a patch and still clean it.
    pub const PUSHED_OFF: f32 = 0.4;
    /// How near a wall comes to its centre, relative to its radius.
    pub const TOUCHES: f32 = 0.9;
    /// How far it stays off tentacles that sting (assumed).
    pub const OFF_STINGS: f32 = 0.5;
    /// How far under the sand a patch may lie (m).
    pub const BURIED_M: f32 = 0.004;
    /// Its size is rounded up to one in so many parts of a metre.
    pub const CLASSES_PER_M: f32 = 500.0;
}

/// Length of the way over patches in micrometres, so that it can be ordered.
const UM_PER_M: f32 = 1e6;

/// A new urchin: at least this large (m), at most this share of the largest, on ground at least this
/// level (y of the normal) and this far from a plant (m).
const LEAST_DIAMETER_M: f32 = 0.01;
const MOST_OF_MAX: f32 = 0.9;
const LEVEL: f32 = 0.3;
const FROM_PLANT_M: f32 = 0.10;
/// Shortest way between two patches (m), and how far from its middle a patch of glass is crossed, relative
/// to its width.
const LEAST_EDGE_M: f32 = 0.002;
const WANDERS: f32 = 0.8;
/// How much of its old heading is left after one patch.
const KEEPS_HEADING: f32 = 0.6;
const TURNS: f32 = 0.4;

/// A bare spot left behind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrailPoint {
    pub pos: [f32; 3],
    pub radius_m: f32,
    /// When it was scraped (tank days).
    pub day: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Urchin {
    pub id: u32,
    pub patch_idx: usize,
    pub target_patch_idx: usize,
    pub last_patch_idx: usize,
    /// Progress `0..1` from `patch_idx` to `target_patch_idx`.
    pub edge_progress: f32,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    /// Test diameter without spines (m).
    pub diameter_m: f32,
    /// Soft tissue, and food in the gut (`mol`).
    pub soft: Cnp,
    pub gut: Cnp,
    /// Calcite in test and spines (`mol`).
    pub skeleton_mol: f64,
    /// Kept apart in a save ([`UrchinState::kinds`]).
    #[serde(skip)]
    pub species: UrchinSpecies,
    /// The hole it goes back to for the day.
    #[serde(skip)]
    pub home: Option<usize>,
    walk_left_m: f32,
    scraped_to: [f32; 3],
    rng: u32,
}

impl Urchin {
    pub fn fresh_g(&self) -> f32 {
        fresh_mass_g(self.species, self.diameter_m)
    }

    /// Soft tissue relative to a healthy urchin of this size.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / soft_c_mol(self.species, self.diameter_m)
    }

    fn intake_g_day(&self) -> f32 {
        INTAKE * self.fresh_g().powf(INTAKE_EXP)
    }

    /// How full the gut is, `0..1`.
    fn fullness(&self) -> f32 {
        (self.gut.c as f32 * G_PER_MOL_C / (self.intake_g_day() * GUT_DAYS)).clamp(0.0, 1.0)
    }

    pub(crate) fn centre(&self) -> [f32; 3] {
        std::array::from_fn(|k| {
            self.pos[k] + room::CENTRE_HEIGHT * self.diameter_m * self.normal[k]
        })
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }

    fn size_factor(&self) -> f32 {
        (self.diameter_m / TYPICAL_DIAMETER_M).sqrt()
    }
}

fn fresh_mass_g(species: UrchinSpecies, diameter_m: f32) -> f32 {
    let (a, b) = species.traits().mass;
    a * (diameter_m * 1000.0).powf(b)
}

fn soft_c_mol(species: UrchinSpecies, diameter_m: f32) -> f32 {
    fresh_mass_g(species, diameter_m) * SOFT_C
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UrchinTelemetry {
    pub alive: usize,
    pub diameter_mm: f32,
    /// Lowest condition of any of them (1 = well fed).
    pub condition: f32,
    /// Sargassum eaten so far (`g` dry).
    pub browsed_g: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UrchinState {
    pub urchins: Vec<Urchin>,
    pub trail: Vec<TrailPoint>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and
    /// given back to the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    pub browsed_g: f64,
    pub starved: u32,
    /// Coralline skeleton ground to sediment (`mol CaCO3`).
    pub ground_caco3_mol: f64,
    next_id: u32,
    #[serde(skip)]
    walkable: Vec<bool>,
    /// Passed on the way, but too deep in a corner for its mouth to get to.
    #[serde(skip)]
    corner: Vec<bool>,
    #[serde(skip)]
    walkable_for_m: f32,
    /// Where nori hangs, if there is any.
    #[serde(skip)]
    nori: Option<[f32; 3]>,
    /// For each species; empty for those that are not there.
    #[serde(skip)]
    scents: [Vec<f32>; UrchinSpecies::ALL.len()],
    /// Balls it has to walk around (centre, radius), and which version of them.
    #[serde(skip)]
    obstacles: Vec<Ball>,
    /// Tentacles that sting, spread out, of large-polyped corals and anemones.
    #[serde(skip)]
    stinging: Vec<Ball>,
    #[serde(skip)]
    obstacles_rev: Option<u32>,
    /// How far each patch is from the hole of an urchin, by its number (m).
    #[serde(skip)]
    ways: HashMap<u32, (usize, Vec<f32>)>,
}

/// Centre and radius (m).
pub type Ball = ([f32; 3], f32);

/// The parts of the tank an urchin grazes on and gives back to.
pub struct Pasture<'a> {
    pub baked: &'a BakedAquascape,
    pub light: &'a LightFieldCache,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub macroalga: &'a mut MacroalgaState,
    pub cca: &'a mut CcaState,
    pub ecology: &'a mut EcologyState,
    pub mat_corals: &'a mut MatCoralState,
}

impl UrchinState {
    /// Species and hole of each urchin, in their order, as kept in a save.
    pub(crate) fn kinds(&self) -> Vec<(UrchinSpecies, Option<usize>)> {
        self.urchins.iter().map(|u| (u.species, u.home)).collect()
    }

    pub(crate) fn set_kinds(&mut self, kinds: Vec<(UrchinSpecies, Option<usize>)>) {
        for (u, (species, home)) in self.urchins.iter_mut().zip(kinds) {
            (u.species, u.home) = (species, home);
        }
    }

    pub fn count(&self, species: UrchinSpecies) -> usize {
        self.urchins.iter().filter(|u| u.species == species).count()
    }

    /// The rocks were moved, the urchins with them.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        let p = &moves.new.patches;
        for u in &mut self.urchins {
            let was = u.patch_idx;
            let i = moves.footing(was);
            u.heading = moves.direction(was, u.heading);
            u.pos = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            u.normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            (u.patch_idx, u.target_patch_idx, u.last_patch_idx) = (i, i, i);
            u.edge_progress = 0.0;
            u.scraped_to = u.pos;
            u.home = None;
        }
        self.walkable.clear();
        self.scents = Default::default();
        self.ways.clear();
    }

    /// Add young urchins of a species, `diameter_m` across, or take the largest out, until there are `count`.
    pub fn set_count(
        &mut self,
        species: UrchinSpecies,
        count: usize,
        diameter_m: f32,
        baked: &BakedAquascape,
        macroalga: &MacroalgaState,
        seed: u64,
    ) {
        while self.count(species) > count {
            let i = (0..self.urchins.len())
                .filter(|&i| self.urchins[i].species == species)
                .max_by(|&a, &b| {
                    self.urchins[a]
                        .diameter_m
                        .total_cmp(&self.urchins[b].diameter_m)
                })
                .expect("not empty");
            let u = self.urchins.remove(i);
            self.exported.add(u.soft);
            self.exported.add(u.gut);
        }
        if self.count(species) >= count {
            return;
        }
        let diameter_m = diameter_m.clamp(LEAST_DIAMETER_M, MOST_OF_MAX * species.traits().max_m);
        self.refresh_walkable(baked, diameter_m);
        let p = &baked.patches;
        let at = |i: usize| [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
        // On top of the rock, not right next to a plant
        let sites: Vec<usize> = (0..p.len())
            .filter(|&i| {
                self.walkable[i]
                    && PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock
                    && p.norm_y[i] > LEVEL
                    && macroalga
                        .plants
                        .iter()
                        .all(|m| dist(m.anchor, at(i)) > FROM_PLANT_M)
            })
            .collect();
        while self.count(species) < count && !sites.is_empty() {
            self.next_id += 1;
            let rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x2c1b_3c6d));
            let i = sites[rng as usize % sites.len()];
            let normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let soft = MAKEUP.tissue(soft_c_mol(species, diameter_m) as f64);
            self.imported.add(soft);
            self.urchins.push(Urchin {
                id: self.next_id,
                patch_idx: i,
                target_patch_idx: i,
                last_patch_idx: i,
                edge_progress: 0.0,
                pos: at(i),
                normal,
                heading: tangent(normal, [1.0, 0.0, 0.3]),
                diameter_m,
                soft,
                gut: Cnp::default(),
                skeleton_mol: (fresh_mass_g(species, diameter_m) * SKELETON / CALCITE_G_MOL) as f64,
                species,
                home: None,
                walk_left_m: 0.0,
                scraped_to: at(i),
                rng,
            });
        }
    }

    /// Carbon, nitrogen and phosphorus in all urchins (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for u in &self.urchins {
            t.add(u.soft);
            t.add(u.gut);
        }
        t
    }

    /// State of one species; the Sargassum eaten is that of all.
    pub fn telemetry(&self, species: UrchinSpecies) -> UrchinTelemetry {
        let of_kind = || self.urchins.iter().filter(|u| u.species == species);
        UrchinTelemetry {
            alive: of_kind().count(),
            diameter_mm: of_kind().fold(0.0, |m, u| u.diameter_m.max(m)) * 1000.0,
            condition: of_kind().fold(9.0, |m, u| u.condition().min(m)),
            browsed_g: self.browsed_g as f32,
        }
    }

    /// Walk, graze, digest, grow. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(
        &mut self,
        tank: &mut Pasture,
        day: f32,
        light_mult: f32,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        if self.urchins.is_empty() {
            self.trail.clear();
            return;
        }
        let largest = self
            .urchins
            .iter()
            .fold(0.0_f32, |m, u| m.max(u.diameter_m));
        self.refresh_walkable(tank.baked, largest);
        let p = &tank.baked.patches;
        self.nori = (tank.ecology.life.nori_g > 0.0)
            .then(|| tank.ecology.nori_patch(tank.baked))
            .flatten()
            .map(|i| [p.pos_x[i], p.pos_y[i], p.pos_z[i]]);
        self.refresh_scent(tank);
        self.trail.retain(|t| day - t.day < TRAIL_DAYS);

        let mut urchins = std::mem::take(&mut self.urchins);
        for k in 0..urchins.len() {
            let others: Vec<[f32; 3]> = (0..urchins.len())
                .filter(|&j| j != k)
                .map(|j| urchins[j].pos)
                .collect();
            if urchins[k].species.traits().homes
                && urchins[k].home.is_none_or(|h| !self.walkable[h])
            {
                let holes: Vec<usize> = urchins.iter().filter_map(|u| u.home).collect();
                urchins[k].home = self.find_hole(&urchins[k], &holes, tank.baked, tank.light);
            }
            let u = &mut urchins[k];
            self.forage(u, &others, tank, day, light_mult, dt_s);
            self.metabolize(u, tank, dt_s, flux);
        }
        // The dead rot where they lie
        urchins.retain(|u| {
            let alive = u.condition() > STARVED;
            if !alive {
                let cell = tank.baked.patches.bulk_cell_idx[u.patch_idx];
                for m in [u.soft, u.gut] {
                    tank.macroalga.add_litter(m, cell);
                    self.returned.add(m);
                }
                self.starved += 1;
            }
            alive
        });
        self.urchins = urchins;
    }

    /// Walk this step's distance, eating along the way.
    fn forage(
        &mut self,
        u: &mut Urchin,
        others: &[[f32; 3]],
        tank: &mut Pasture,
        day: f32,
        light_mult: f32,
        dt_s: f32,
    ) {
        let days = dt_s / SECONDS_PER_DAY;
        let traits = u.species.traits();
        let going_home = goes_home(u, light_mult);
        let activity = traits.night + (traits.day - traits.night) * light_mult.clamp(0.0, 1.0);
        // A full urchin sits still for most of the time
        let pace = if going_home {
            HURRIES * traits.night
        } else {
            activity * (1.0 - RESTS_WHEN_FULL * u.fullness())
        };
        // A hungry urchin fills its gut in a few hours
        let mut bite_g = HASTE * u.intake_g_day() * activity * days;

        // Short steps: the viewer walks it at frame rate, here it eats along that way
        let walk = dt_s >= VIEWER_STEP_S;
        if walk {
            u.walk_left_m += traits.walk_m_day * u.size_factor() * pace * days;
        }
        loop {
            // Nori and fronds first: it holds on and stays while there is something left to eat
            if self.nibble_nori(u, &mut bite_g, tank) {
                u.walk_left_m = u.walk_left_m.min(LINGERS_M);
            }
            let reach = (0.5 + REACH) * u.diameter_m;
            let room = (1.0 - u.fullness()) * u.intake_g_day() * GUT_DAYS;
            let got = tank.macroalga.browse(
                u.centre(),
                reach,
                bite_g.min(room),
                Grazer::Urchin,
                tank.baked,
                tank.light,
            );
            if got.c > 0.0 {
                let g = got.c as f32 * G_PER_MOL_C;
                bite_g -= g;
                self.browsed_g += g as f64;
                self.eaten.add(got);
                u.gut.add(got);
                if bite_g > 1e-6 && room - g > 1e-6 {
                    // Hardly anything left here
                } else {
                    u.walk_left_m = u.walk_left_m.min(LINGERS_M);
                }
            }
            let moved = dist(u.pos, u.scraped_to);
            if moved > LEAST_SCRAPE_M && u.fullness() < SATED {
                self.scrape(u, moved, tank, day);
            }
            u.scraped_to = u.pos;
            self.browse_corals(u, tank);

            if !walk || u.walk_left_m <= 0.0 {
                break;
            }
            let (from, start) = (u.patch_idx, u.pos);
            let next = if going_home {
                self.next_homewards(u, tank.baked)
            } else {
                self.pick_next(u, others, tank.baked)
            };
            if next == from {
                u.walk_left_m = 0.0;
                break;
            }
            step_to(u, next, tank.baked);
            u.walk_left_m -= dist(start, u.pos).max(LEAST_STEP_M);
        }
    }

    /// Eat of the nori if it hangs within reach, `bite_g` at most. Returns whether it is still at it.
    fn nibble_nori(&mut self, u: &mut Urchin, bite_g: &mut f32, tank: &mut Pasture) -> bool {
        let Some(at) = self.nori else {
            return false;
        };
        let room = (1.0 - u.fullness()) * u.intake_g_day() * GUT_DAYS;
        let left = &mut tank.ecology.life.nori_g;
        let g = bite_g.min(room).min(*left).max(0.0);
        if g <= 0.0 || dist(u.pos, at) > NORI_HALF_M + (0.5 + REACH) * u.diameter_m {
            return false;
        }
        *left -= g;
        *bite_g -= g;
        let got = Cnp::of_food(g, &tank.ecology.detritus_params);
        self.eaten.add(got);
        u.gut.add(got);
        tank.ecology.life.nori_g > 0.0
    }

    /// Eat of the soft corals within reach, those that its kind eats, until it is full.
    fn browse_corals(&mut self, u: &mut Urchin, tank: &mut Pasture) {
        let eats = u.species.traits().eats;
        let room = (1.0 - u.fullness()) * u.intake_g_day() * GUT_DAYS / G_PER_MOL_C;
        if eats.is_empty() || room <= 0.0 {
            return;
        }
        let reach = 0.5 * u.diameter_m + CORAL_REACH_M;
        let got = tank.mat_corals.bite(eats, u.pos, reach, room as f64);
        self.eaten.add(got);
        u.gut.add(got);
    }

    /// The darkest hole near `u` that is not taken.
    fn find_hole(
        &self,
        u: &Urchin,
        taken: &[usize],
        baked: &BakedAquascape,
        light: &LightFieldCache,
    ) -> Option<usize> {
        let p = &baked.patches;
        let at = |i: usize| [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
        let way = self.way_from(u.patch_idx, baked);
        let mark = |i: usize| -HOLE_M_PER_PAR * light.peak_patch_par[i] - way[i];
        (0..p.len())
            .filter(|&i| self.walkable[i] && way[i] < HOLE_WITHIN_M)
            .filter(|&i| {
                let clear = pick::APART * u.diameter_m;
                taken.iter().all(|&h| dist(at(h), at(i)) > clear)
            })
            .max_by(|&a, &b| mark(a).total_cmp(&mark(b)))
    }

    /// Length of the shortest way over walkable ground from patch `from` to all others (m).
    fn way_from(&self, from: usize, baked: &BakedAquascape) -> Vec<f32> {
        let p = &baked.patches;
        let mut best = vec![f32::MAX; p.len()];
        best[from] = 0.0;
        let mut open = BinaryHeap::from([(Reverse(0_u32), from)]);
        while let Some((Reverse(d), i)) = open.pop() {
            let d = d as f32 / UM_PER_M;
            if d > best[i] + LEAST_SCRAPE_M {
                continue;
            }
            let first = p.nbr_offsets[i] as usize;
            for (k, &nb) in p.neighbors(i).iter().enumerate() {
                let (n, to) = (nb as usize, d + p.nbr_dist_m[first + k]);
                if self.walkable[n] && to < best[n] {
                    best[n] = to;
                    open.push((Reverse((to * UM_PER_M) as u32), n));
                }
            }
        }
        best
    }

    /// The next patch on the way to its hole, or the one it is on once it is there.
    fn next_homewards(&mut self, u: &Urchin, baked: &BakedAquascape) -> usize {
        let Some(home) = u.home else {
            return u.patch_idx;
        };
        if self.ways.get(&u.id).is_none_or(|w| w.0 != home) {
            let way = self.way_from(home, baked);
            self.ways.insert(u.id, (home, way));
        }
        let way = &self.ways[&u.id].1;
        let near = baked.patches.neighbors(u.patch_idx).iter();
        near.map(|&i| i as usize)
            .chain([u.patch_idx])
            .min_by(|&a, &b| way[a].total_cmp(&way[b]))
            .filter(|&i| way[i] < f32::MAX)
            .unwrap_or(u.patch_idx)
    }

    /// Scrape the last `moved` metres of path: a band under the mouth, sampled by points that each
    /// clean their share of the patch they fall on.
    fn scrape(&mut self, u: &mut Urchin, moved: f32, tank: &mut Pasture, day: f32) {
        let p = &tank.baked.patches;
        let n = p.len();
        let half = 0.5 * TRAIL_WIDTH * u.diameter_m;
        let near = patches_within(p, u.patch_idx, half + PATCH_MARGIN_M);
        let side = cross(u.normal, u.heading);
        const SAMPLES: usize = 40;
        let mut hits: Vec<(usize, f32)> = Vec::new();
        let each = 2.0 * half * moved / SAMPLES as f32;
        for s in 0..SAMPLES {
            let across = ((s % 8) as f32 + 0.5) / 4.0 - 1.0;
            let along = ((s / 8) as f32 + 0.5) / 5.0;
            let q: [f32; 3] = std::array::from_fn(|k| {
                u.pos[k] + (u.scraped_to[k] - u.pos[k]) * along + side[k] * across * half
            });
            let Some(&i) = near.iter().min_by(|&&a, &&b| {
                let d = |i: usize| dist([p.pos_x[i], p.pos_y[i], p.pos_z[i]], q);
                d(a).total_cmp(&d(b))
            }) else {
                continue;
            };
            match hits.iter_mut().find(|h| h.0 == i) {
                Some(h) => h.1 += each,
                None => hits.push((i, each)),
            }
        }

        let mol = tank.ecology.detritus_params;
        let mut food = Cnp::default();
        for (i, swept) in hits {
            if PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop {
                continue;
            }
            let area = p.area_m2[i].max(1e-7);
            let part = (swept / area).min(1.0);
            for (a, (&eff, g_m2)) in [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO]
                .into_iter()
                .zip(SCRAPE.iter().zip(FILM_G_M2))
            {
                let c = &mut tank.ecology.algae_cover[a * n + i];
                let off = *c * part * eff;
                *c -= off;
                let g = (off * g_m2 * area) as f64;
                // Films are built with 70% of the detritus N and P content (see `ecology`)
                food.add(Cnp {
                    c: g * mol.mol_c_per_g as f64,
                    n: g * FILM_NP * mol.mol_n_per_g as f64,
                    p: g * FILM_NP * mol.mol_p_per_g as f64,
                });
            }
            food.add(tank.ecology.take_hair(i, part * SCRAPE[1], area));
            tank.ecology.refresh_cover_sums(i);
            let crust = (CRUST_MM / tank.cca.thickness_mm[i].max(1e-3)).min(1.0);
            let mut off = 0.0;
            for m in 0..N_CCA_MORPHS {
                let c = &mut tank.cca.cover[m * n + i];
                let o = *c * part * SCRAPE[3] * crust;
                *c -= o;
                off += o;
            }
            tank.cca.total_cover[i] = (tank.cca.total_cover[i] - off).max(0.0);
            food.add(TISSUE.scaled((off * area) as f64));
            self.ground_caco3_mol += (off * area * FILM_CACO3) as f64;
        }
        self.eaten.add(food);
        u.gut.add(food);

        let mark = TrailPoint {
            pos: u.pos,
            radius_m: half,
            day,
        };
        if food.c > 0.0
            && self
                .trail
                .last()
                .is_none_or(|t| dist(t.pos, u.pos) > TRAIL_SPACING * half)
        {
            self.trail.push(mark);
        }
    }

    /// Digest, breathe, grow, excrete and defecate.
    fn metabolize(&mut self, u: &mut Urchin, tank: &mut Pasture, dt_s: f32, flux: &mut [f32]) {
        let days = dt_s / SECONDS_PER_DAY;
        let n_bulk = tank.chem.bulk_dims.len();
        let cell = tank.baked.patches.bulk_cell_idx[u.patch_idx] as usize;
        let q10 = q10_from(RESP_Q10, tank.temp_c[cell], RESP_AT_C);
        let omega = tank.chem.omega_arag[cell];

        let digested = u.gut.scaled(1.0 - (-(days / GUT_DAYS) as f64).exp());
        u.gut.add(digested.scaled(-1.0));

        let fed = u
            .fullness()
            .max(((u.condition() - STARVED) / FASTING_RANGE).clamp(0.0, 1.0));
        let resp = (RESP
            * u.fresh_g().powf(RESP_EXP)
            * q10
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * days) as f64;
        let nh3 = tank.chem.nh3_mg_l(cell, tank.temp_c[cell]);
        let resp = resp + u.soft.c * nh3_wasting(nh3, NH3_LC50_INVERTEBRATE, STARVED, days);
        // A well-fed urchin lengthens; a thin one first puts flesh back on
        let ready = ((u.condition() - GROWS_FROM) / GROWS_RANGE).clamp(0.0, 1.0)
            * (omega - 1.0).clamp(0.0, 1.0);
        let (species, traits) = (u.species, u.species.traits());
        let longer = traits.growth_m_day * (1.0 - u.diameter_m / traits.max_m).max(0.0) * days;
        let full = STORES * soft_c_mol(species, u.diameter_m + longer) as f64;
        let wanted = (full - u.soft.c).max(0.0) + resp;

        let used = Cnp {
            c: (ABSORB[0] * digested.c).min(wanted),
            n: ABSORB[1] * digested.n,
            p: ABSORB[2] * digested.p,
        };
        let mut feces = digested;
        feces.add(used.scaled(-1.0));
        let spare = 0.5 * u.soft.c;
        let out = MAKEUP.grow(&mut u.soft, used, resp, spare);
        let mut water = Surroundings { flux, n_bulk, cell };
        water.take_up(out, 0.0);

        // Test and spines
        let before = u.fresh_g();
        u.diameter_m += longer * ready;
        let calcite = ((u.fresh_g() - before) * SKELETON / CALCITE_G_MOL) as f64;
        u.skeleton_mol += calcite;
        water.give(SP_CA, -calcite * (1.0 - SKELETON_MG as f64));
        water.give(SP_MG, -calcite * SKELETON_MG as f64);
        water.give(SP_DIC, -calcite);
        water.give(SP_TA, -2.0 * calcite);

        leave_waste(tank.ecology, tank.macroalga, tank.baked, u.patch_idx, feces);
        self.returned.add(out);
        self.returned.add(feces);
    }

    fn pick_next(&self, u: &mut Urchin, others: &[[f32; 3]], baked: &BakedAquascape) -> usize {
        let p = &baked.patches;
        let hunger = 1.0 - u.fullness();
        let scent = &self.scents[u.species as usize];
        let stuck = !self.walkable[u.patch_idx];
        let here = scent[u.patch_idx].max(1e-6);
        let mut best = (f32::NEG_INFINITY, u.patch_idx);
        for &nb in p.neighbors(u.patch_idx) {
            let i = nb as usize;
            if !self.walkable[i] && !stuck {
                continue;
            }
            let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            let d = dist(q, u.pos).max(1e-5);
            let ahead: f32 = (0..3).map(|k| (q[k] - u.pos[k]) / d * u.heading[k]).sum();
            let crowd: f32 = others
                .iter()
                .map(|o| (1.0 - dist(*o, q) / (pick::APART * u.diameter_m)).max(0.0))
                .sum();
            // Even a faint smell shows the way: what counts is which side it is stronger on
            let nearer = ((scent[i].max(1e-6) / here).ln() / -SCENT_FADE.ln()).clamp(-1.0, 1.0);
            let mut score = hunger * (pick::SMELL * scent[i] + pick::UPWIND * nearer)
                + pick::AHEAD * ahead
                - crowd
                + pick::CHANCE * u.random();
            if i == u.last_patch_idx {
                score -= pick::BACK;
            }
            if self.walkable[i] {
                score += pick::ROOM;
            }
            if score > best.0 {
                best = (score, i);
            }
        }
        best.1
    }

    /// Where the food of each species is, fading over a hand's breadth: urchins smell only what is close.
    fn refresh_scent(&mut self, tank: &Pasture) {
        let here = |s: &UrchinSpecies| self.urchins.iter().any(|u| u.species == *s);
        self.scents = UrchinSpecies::ALL.map(|s| {
            if here(&s) {
                self.scent_for(s, tank)
            } else {
                Vec::new()
            }
        });
    }

    fn scent_for(&self, species: UrchinSpecies, tank: &Pasture) -> Vec<f32> {
        let eats = species.traits().eats;
        let coral = tank.mat_corals.stands_of(eats, tank.baked.patches.len());
        let p = &tank.baked.patches;
        let n = p.len();
        let e = &tank.ecology;
        let mut scent: Vec<f32> = (0..n)
            .map(|i| {
                if !self.walkable[i] || self.corner[i] {
                    return 0.0;
                }
                let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                // Only leaves it can get hold of count
                let near_plant = tank.macroalga.is_near(q, PLANT_SMELL_M);
                let plant = if near_plant {
                    let up = room::CENTRE_HEIGHT * self.walkable_for_m;
                    let centre = [
                        q[0] + up * p.norm_x[i],
                        q[1] + up * p.norm_y[i],
                        q[2] + up * p.norm_z[i],
                    ];
                    let g = tank.macroalga.food_within(
                        centre,
                        (0.5 + REACH) * self.walkable_for_m,
                        Grazer::Urchin,
                    );
                    (g / GOOD_BITE_G).min(1.0)
                } else {
                    0.0
                };
                let nori = match self.nori {
                    Some(at) if dist(at, q) < NORI_HALF_M => smell::NORI,
                    _ => 0.0,
                };
                let films = smell::HAIR * (1.0 - e.light_under_hair(i))
                    + smell::TURF * e.algae_cover[ALGAE_TURF * n + i]
                    + smell::DIATOMS * e.algae_cover[ALGAE_DIATOM * n + i]
                    + smell::CYANO * e.algae_cover[ALGAE_CYANO * n + i];
                smell::PLANT * plant
                    + films
                    + nori
                    + smell::CRUST * tank.cca.total_cover[i]
                    + smell::CORAL * coral[i]
            })
            .collect();
        for _ in 0..smell::PATCHES {
            let old = scent.clone();
            for i in 0..n {
                if self.walkable[i] {
                    scent[i] = p
                        .neighbors(i)
                        .iter()
                        .map(|&nb| old[nb as usize] * SCENT_FADE)
                        .fold(old[i], f32::max);
                }
            }
        }
        scent
    }

    /// Bodies that stand on the rock, and spread tentacles, whose surface is within `reach` (m) of `p`.
    pub fn bodies_near(&self, p: [f32; 3], reach: f32) -> [Vec<Ball>; 2] {
        [&self.obstacles, &self.stinging].map(|all| {
            let near = all.iter().filter(|(o, r)| dist(*o, p) < r + reach);
            near.copied().collect()
        })
    }

    /// Tell the urchins what stands on the rock, corals for one, and which tentacles sting; `rev` changes with it.
    pub(crate) fn set_obstacles(&mut self, rev: u32, balls: impl FnOnce() -> [Vec<Ball>; 2]) {
        if self.obstacles_rev != Some(rev) {
            self.obstacles_rev = Some(rev);
            [self.obstacles, self.stinging] = balls();
            self.walkable.clear();
        }
    }

    /// Where an urchin of this size fits (derived from the geometry, redone as it grows).
    fn refresh_walkable(&mut self, baked: &BakedAquascape, diameter_m: f32) {
        let n = baked.patches.len();
        // In 2 mm classes, so that a reloaded tank finds the same
        let diameter_m = (diameter_m * room::CLASSES_PER_M).ceil() / room::CLASSES_PER_M;
        if self.walkable.len() == n && diameter_m == self.walkable_for_m {
            return;
        }
        self.walkable_for_m = diameter_m;
        self.ways.clear();
        let p = &baked.patches;
        let tank = &baked.field.tank;
        let clear = room::CLEARANCE * diameter_m;
        (self.walkable, self.corner) = (0..n)
            .map(|i| {
                let on = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                let norm = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
                let q = fit(on, norm, diameter_m, baked);
                let centre: [f32; 3] = std::array::from_fn(|k| q[k] + 0.5 * diameter_m * norm[k]);
                let walkable = on[1] < tank.water_surface_y - 0.5 * diameter_m
                    && on[1] > baked.field.sand_height(on[0], on[2]) - room::BURIED_M
                    && baked.field.eval_rock_sdf(centre) > clear
                    && self
                        .obstacles
                        .iter()
                        .all(|(o, r)| dist(*o, centre) > r + 0.5 * diameter_m)
                    && self
                        .stinging
                        .iter()
                        .all(|(o, r)| dist(*o, centre) > r + (0.5 + room::OFF_STINGS) * diameter_m);
                (
                    walkable,
                    dist(q, on) > room::PUSHED_OFF * TRAIL_WIDTH * diameter_m,
                )
            })
            .unzip();
    }

    /// Frame-rate walk for the viewer, on its own copy of the tank.
    pub fn advance_visual(&mut self, baked: &BakedAquascape, light_mult: f32, dt_real_s: f32) {
        let dt = dt_real_s.clamp(0.0, LONGEST_FRAME_S);
        if self.walkable.len() != baked.patches.len() {
            return;
        }
        let mut urchins = std::mem::take(&mut self.urchins);
        for k in 0..urchins.len() {
            let others: Vec<[f32; 3]> = (0..urchins.len())
                .filter(|&j| j != k)
                .map(|j| urchins[j].pos)
                .collect();
            let u = &mut urchins[k];
            if self.scents[u.species as usize].len() != self.walkable.len() {
                continue;
            }
            let going_home = goes_home(u, light_mult);
            if u.target_patch_idx == u.patch_idx {
                u.target_patch_idx = if going_home {
                    self.next_homewards(u, baked)
                } else {
                    self.pick_next(u, &others, baked)
                };
                u.edge_progress = 0.0;
            }
            let (a, b) = (u.patch_idx, u.target_patch_idx);
            if a == b {
                continue;
            }
            let p = &baked.patches;
            let facing = |i: usize| [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let (pa, pb) = (crossing(u, a, baked), crossing(u, b, baked));
            let len = dist(pa, pb).max(LEAST_EDGE_M);
            let pace = if going_home {
                HURRIES
            } else {
                1.0 - RESTS_WHEN_FULL * u.fullness()
            };
            let speed = u.species.traits().glide_m_s * u.size_factor() * pace;
            u.edge_progress = (u.edge_progress + speed * dt / len).min(1.0);
            let t = u.edge_progress;
            let (na, nb) = (facing(a), facing(b));
            u.pos = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * t);
            // It rides over bumps rather than following each of them
            let ease = (speed * dt / (room::RIDES_OVER * u.diameter_m)).min(1.0);
            let want: [f32; 3] = std::array::from_fn(|k| na[k] + (nb[k] - na[k]) * t);
            u.normal = normalize(std::array::from_fn(|k| {
                u.normal[k] + (want[k] - u.normal[k]) * ease
            }));
            let dir: [f32; 3] = std::array::from_fn(|k| pb[k] - pa[k]);
            u.heading = tangent(
                u.normal,
                std::array::from_fn(|k| u.heading[k] + dir[k] / len * ease),
            );
            if t >= 1.0 {
                u.last_patch_idx = a;
                u.patch_idx = b;
                u.edge_progress = 0.0;
            }
        }
        self.urchins = urchins;
    }

    /// Take over where the viewer has walked each urchin.
    pub fn adopt_motion(&mut self, from: &[Urchin]) {
        for u in &mut self.urchins {
            if let Some(f) = from.iter().find(|f| f.id == u.id) {
                u.patch_idx = f.patch_idx;
                u.target_patch_idx = f.target_patch_idx;
                u.last_patch_idx = f.last_patch_idx;
                u.edge_progress = f.edge_progress;
                u.pos = f.pos;
                u.normal = f.normal;
                u.heading = f.heading;
                u.rng = f.rng;
            }
        }
    }
}

/// Whether `u` is on its way back to its hole, or stays in it, in `light` relative to midday.
fn goes_home(u: &Urchin, light: f32) -> bool {
    u.species.traits().homes && u.home.is_some() && light > GOES_HOME_AT
}

/// Slide an urchin that sits at `q` away from what is in its way: in the corner between sand and
/// glass, or between two panes, it rests against both.
fn fit(q: [f32; 3], n: [f32; 3], diameter_m: f32, baked: &BakedAquascape) -> [f32; 3] {
    let tank = &baked.field.tank;
    let r = 0.5 * diameter_m;
    let c: [f32; 3] = std::array::from_fn(|k| q[k] + r * n[k]);
    let off = room::TOUCHES * r;
    let x = c[0].clamp(off, tank.length_x - off);
    let z = c[2].clamp(off, tank.depth_z - off);
    let y = c[1]
        .max(baked.field.sand_height(x, z) + off)
        .min(tank.water_surface_y - r);
    let slid = [x, y, z];
    std::array::from_fn(|k| q[k] + slid[k] - c[k])
}

/// Where urchin `u` crosses patch `i`: on the coarse, regular patches of the glass anywhere around
/// the middle, so that its path wanders instead of following the grid.
fn crossing(u: &Urchin, i: usize, baked: &BakedAquascape) -> [f32; 3] {
    let p = &baked.patches;
    let mut q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
    let n = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
    if matches!(
        PatchMaterial::from_u8(p.material[i]),
        PatchMaterial::LiveRock | PatchMaterial::SandTop
    ) {
        return fit(q, n, u.diameter_m, baked);
    }
    let side = tangent(n, [1.0, 0.0, 1.0]);
    let up = cross(n, side);
    let h = hash_u32(i as u32 ^ u.id.wrapping_mul(0x9e37_79b9));
    let reach = WANDERS * p.area_m2[i].sqrt();
    let a = reach * (unit_16(h) - 0.5);
    let b = reach * (unit_16(h >> 16) - 0.5);
    for k in 0..3 {
        q[k] += a * side[k] + b * up[k];
    }
    fit(q, n, u.diameter_m, baked)
}

fn step_to(u: &mut Urchin, next: usize, baked: &BakedAquascape) {
    let p = &baked.patches;
    let to = crossing(u, next, baked);
    let dir: [f32; 3] = std::array::from_fn(|k| to[k] - u.pos[k]);
    u.last_patch_idx = u.patch_idx;
    u.patch_idx = next;
    u.target_patch_idx = next;
    u.edge_progress = 0.0;
    u.pos = to;
    let n = [p.norm_x[next], p.norm_y[next], p.norm_z[next]];
    u.normal = normalize(std::array::from_fn(|k| 0.5 * u.normal[k] + 0.5 * n[k]));
    let l = dist(dir, [0.0; 3]).max(1e-6);
    u.heading = tangent(
        u.normal,
        std::array::from_fn(|k| KEEPS_HEADING * u.heading[k] + TURNS * dir[k] / l),
    );
}

/// Patches reached over the surface from `start` whose centres are within `r`.
fn patches_within(
    p: &reef_procgen::surface_nets::SurfacePatchGraph,
    start: usize,
    r: f32,
) -> Vec<usize> {
    let at = |i: usize| [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
    let mut found = vec![start];
    let mut k = 0;
    while k < found.len() {
        for &nb in p.neighbors(found[k]) {
            let i = nb as usize;
            if dist(at(i), at(start)) < r && !found.contains(&i) {
                found.push(i);
            }
        }
        k += 1;
    }
    found
}
