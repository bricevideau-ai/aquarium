//! Phase 3: Feeding, Shear-Driven Detritus Dynamics, 3-Guild Lower Algae Succession,
//! Microfauna/Meiofauna Bioturbation, and Discrete Grazing Snails on the 2D Surface Patch Graph.

use reef_kernels::chem::{SP_DIC, SP_DOC, SP_H2S, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::{
    bioturbation_diffusivity_m2_s, detritus_resuspension_per_day, detritus_settling_factor,
    eval_patch_algae_rates, AlgaeFood, DetritusParams, ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF,
    N_ALGAE_TYPES,
};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::{idx_2d, idx_sand, PatchMaterial};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use reef_kernels::rates::{monod, warmth_rate};
use reef_kernels::units::{molar_mass, HOURS_PER_DAY, SECONDS_PER_DAY, SECONDS_PER_HOUR};

use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::config::{
    CleanupCrewConfig, FeedingConfig, GlassAlgaePolicy, LightFixtureConfig, PanePolicy, StartConfig,
};
use crate::flow::{FlowFieldCache, OPEN_SAND_FRAC};
use crate::light::LightFieldCache;
use crate::macroalga::MacroalgaState;
use crate::matter::{nh3_harm_per_day, Cnp, NH3_LC50_INVERTEBRATE};
use crate::percolation::{SandBedChemState, WASTE_DECAY_PER_DAY};
use crate::random::{unit_16, unit_8};
use crate::rockwork::Moves;
use crate::snail_life::{meal_at, Day, SnailLife, Water, FEEDING_HOUR, N_SNAILS, STARVED, WEAK};

/// Fastest turn of a crawling snail on screen (rad/s, about 60 degrees). Assumed.
const SNAIL_TURN_RAD_PER_S: f32 = 1.0;

/// How much of a smell is left one patch further over the sand.
const DECAY_SAND: f32 = 0.91;
/// Seconds a *Nassarius* takes to burst out of the sand, and to dig itself in again.
const RISING_S: f32 = 2.5;
const BURYING_S: f32 = 8.0;

/// Midday light (PAR) of the places *Stomatella* and *Collonista* spend the day in.
const HIDING_PAR: f32 = 25.0;

/// Fraction of settled sand-top detritus per day carried into the pores by interfacial pore-water
/// flow (particle filtration of permeable sand), at 2 mm grain size.
const BURIAL_FILTRATION_PER_DAY: f32 = 0.5;
/// Extra fraction per day worked into the sand by infauna and burrowing snails at full density.
const BURIAL_BIOTURBATION_PER_DAY: f32 = 0.20;
/// E-folding depth (m) of where buried organic matter ends up in the bed.
const BURIAL_DEPTH_M: f32 = 0.03;

/// Growth of the worms and other small animals in the sand (per day): a population of the worm
/// *Capitella* grows 1.8 times a week in sediment with half a percent of organic matter (Ramskov &
/// Forbes 2008). And the few that come over from the rock, relative to a full stock (assumed).
const INFAUNA_GROWTH_PER_DAY: f32 = 0.084;
const INFAUNA_DRIFTING: f32 = 0.002;
/// Water a full stock of worms pumps through its burrows (130 `L/m^2/day` in the Scheldt estuary, De
/// Borger et al. 2020), and the depth over which that fades (assumed; tracer reached 10 cm within 3
/// days in Baltic sand, Powilleit & Forster 2018).
const WORM_PUMPING_M_PER_DAY: f32 = 0.13;
const WORM_PUMPING_DEPTH_M: f32 = 0.05;

/// Part of the corals' mucus that stays solid and sinks: 56 to 80% of it dissolves at once (Wild et
/// al. 2004).
const SOLID_MUCUS_SHARE: f64 = 0.32;
/// What is used up of the mucus on the sand (per day): at least 7% per hour (Wild et al. 2004).
const MUCUS_DECAY_PER_DAY: f32 = 1.68;

/// Fraction of the detritus lying on rock that falls off per day and ends up in the sand below,
/// shaken loose by the flow and by grazers. An assumption: no measurement was found.
const ROCK_SHED_PER_DAY: f32 = 0.05;
/// Part of fish feces too fine to settle: settling tanks missed 20 to 31% of those of trout.
const FINE_WASTE: f32 = 0.25;

/// Waste lying on a surface (`g/m^2`): no more than this stays.
const MOST_WASTE_G_M2: f32 = 25.0;
/// Settling of what drifts (per day) for each square metre of calm ground, and its limits (assumed).
const SETTLING_PER_M2: f32 = 22.0;
const SETTLING_PER_DAY: [f32; 2] = [0.4, 9.0];
/// Waste rots this much faster while it drifts, and up to this much more where small crustaceans are
/// many (assumed).
const DRIFTING_ROTS: f32 = 1.4;
const PODS_HELP_ROT: f32 = 0.85;
/// Cells with more water than this take up what rots in the open water.
const ROT_WATER_FRAC: f32 = 0.25;
/// Grain size (mm) for which `BURIAL_FILTRATION_PER_DAY` is given, and the limits of what other sizes
/// change.
const FILTRATION_GRAIN_MM: f32 = 2.0;
const FILTRATION_LIMITS: [f32; 2] = [0.2, 2.0];

/// Share of the phosphate from rotting waste that rock and sand bind at once, and the phosphate in the
/// water (`mol/m^3`) that halves it (after Millero et al. 2001; numbers assumed).
const PO4_BOUND: f32 = 0.60;
const PO4_BOUND_HALF: f32 = 0.003;
/// Phosphate that rock and sand take from the water: above this (`mol/m^3`), up to this much more, at
/// this speed (m/day) (assumed).
const PO4_TAKEN_ABOVE: f32 = 0.00035;
const PO4_TAKEN_MOST: f32 = 0.0020;
const PO4_TAKEN_M_PER_DAY: f32 = 0.018;

/// How films, turf and cyanobacteria spread. All assumed.
mod spreading {
    /// Share of the ground under coralline crust that is closed to diatoms (assumed).
    pub const CRUST_STOPS_DIATOMS: f32 = 0.70;
    /// Room and growth per day from which they spread from neighbours, whose covers add up to at least
    /// this.
    pub const LEAST_ROOM: f32 = 0.02;
    pub const LEAST_GROWTH: f32 = 0.015;
    pub const LEAST_NEIGHBOURS: f32 = 0.02;
    /// How well diatoms, turf and cyanobacteria do it. Mats of the last creep fast.
    pub const FROM_NEIGHBOURS: [f32; 3] = [0.45, 0.55, 0.70];
    /// Spores settle where there is less cover than this, more room and faster growth, on this share of
    /// the patches, and count as this much cover.
    pub const SPORES_BELOW: f32 = 0.03;
    pub const SPORES_ROOM: f32 = 0.30;
    pub const SPORES_GROWTH: f32 = 0.035;
    pub const SPORES_PATCHES: f32 = 0.30;
    pub const SPORES: f32 = 0.035;
    /// What small crustaceans eat of each (per day) where they are as many as can be.
    pub const EATEN_BY_PODS: [f32; 3] = [0.18, 0.025, 0.01];
    /// How much a full cover of living coralline slows mats: *Ulva* grew 55% faster without it
    /// (Vermeij et al. 2011); taken over for cyanobacteria.
    pub const CRUST_SLOWS: f32 = 0.355;
    /// What a full stock of worms and other small animals in the sand eats and breaks up of a mat of
    /// cyanobacteria (per day): chlorophyll fell to 25% in two weeks (Fenchel 1998).
    pub const MATS_BROKEN_BY_WORMS: f32 = 0.10;
}
/// Silicon in a dry gram of diatoms (mol): about as much as nitrogen.
const SI_PER_G: f32 = 0.0055;
/// Part of dead algae that stays as waste where they grew (assumed).
const DEAD_ALGAE_LEFT: f32 = 0.65;
/// Films hold this much of the nitrogen and phosphorus of waste, per gram (assumed).
pub(crate) const FILM_NP: f64 = 0.7;
/// Cover too thin to count for the oxygen it makes.
const LEAST_COVER: f32 = 0.005;
/// How much of the light a full cover of diatoms, and of the others, takes from coralline crust.
const DIATOM_SHADE: f32 = 0.20;
const TURF_SHADE: f32 = 0.85;
/// Silicate in the water (`umol/L`): what dissolves from the sand per day (assumed), and its limits.
const SILICATE_PER_DAY: f32 = 0.08;
const LEAST_SILICATE: f32 = 0.15;
const MOST_SILICATE: f32 = 40.0;
/// Most food that one pinch gives (g).
const MOST_PINCH_G: f32 = 5.0;

/// Copepods and other small crustaceans on rock and sand, relative to as many as can be. All assumed.
mod pods {
    /// Food: a gram of waste per m2, and a full cover of diatoms. The most that counts, and what gives
    /// half of the greatest number.
    pub const WASTE: f32 = 0.5;
    pub const DIATOMS: f32 = 1.4;
    pub const MOST_FOOD: f32 = 2.0;
    pub const HALF_FOOD: f32 = 0.45;
    /// How many there are without food, and what food adds.
    pub const UNFED: f32 = 0.10;
    pub const FED: f32 = 0.85;
    /// Shelter on sand relative to rock, and the shear (Pa) that halves their number.
    pub const ON_SAND: f32 = 0.55;
    pub const HALF_SHEAR_PA: f32 = 0.015;
    /// Oxygen and sulfide (`mol/m^3`) that halve it.
    pub const HALF_O2: f32 = 0.06;
    pub const HALF_H2S: f32 = 0.005;
    /// How fast their number follows (per day), and the most of the way it goes in one step.
    pub const PER_DAY: f32 = 0.22;
    pub const MOST_PER_STEP: f32 = 0.6;
    pub const LEAST: f32 = 0.01;
}

/// Worms and other small animals in the sand, relative to a full stock. Assumed, save what is said
/// above of their growth and pumping.
mod infauna {
    /// How many come with live sand.
    pub const START: f32 = 0.18;
    /// Oxygen and sulfide (mg/L) that halve what the sand can feed.
    pub const HALF_O2_MG_L: f32 = 1.4;
    pub const HALF_H2S_MG_L: f32 = 0.25;
    /// Grain size (mm) that suits them, and the limits of what other sizes change.
    pub const GRAIN_MM: f32 = 2.2;
    pub const GRAIN_LIMITS: [f32; 2] = [0.20, 1.25];
    /// Food (`g/m^2`) as `(FOOD_LOW + food) / (FOOD_HIGH + food)`; that where no sand is seen; and what
    /// a full cover of diatoms counts for.
    pub const FOOD_LOW: f32 = 0.25;
    pub const FOOD_HIGH: f32 = 0.65;
    pub const FOOD_UNSEEN: f32 = 0.15;
    pub const DIATOMS: f32 = 1.5;
    /// The fewest that stay, and how fast they die back to what the sand can feed, or under rock (per day).
    pub const LEAST: f32 = 0.02;
    pub const DECLINE_PER_DAY: f32 = 0.14;
    pub const BURIED_PER_DAY: f32 = 0.2;
}

/// Films, waste and small crustaceans on the rock and sand of a new tank: the least, and by how much
/// they vary from patch to patch. All assumed.
mod start {
    pub const ROCK_WASTE_G_M2: [f32; 2] = [0.08, 0.12];
    pub const ROCK_PODS: [f32; 2] = [0.14, 0.12];
    pub const SAND_WASTE_G_M2: [f32; 2] = [0.05, 0.08];
    pub const SAND_PODS: [f32; 2] = [0.06, 0.05];
    /// Share of the patches with a little of an alga, and how much.
    pub const ROCK_WITH_DIATOMS: f32 = 0.08;
    pub const SAND_WITH_DIATOMS: f32 = 0.06;
    pub const DIATOMS: f32 = 0.015;
    /// Turf starts on rock patches whose chance is above this.
    pub const ROCK_WITH_TURF_ABOVE: f32 = 0.94;
    pub const TURF: f32 = 0.010;
    /// Crumbs in the water (g).
    pub const DRIFTING_G: f32 = 0.015;
}
/// Columns with more open sand than this start with animals, and count in the mean shown.
const SEEDED_SAND_FRAC: f32 = 0.10;

/// How strongly each food draws the grazers. A full cover of an alga counts by the first numbers, a
/// gram of waste per m2 by `WASTE`, up to `MOST_WASTE`. All assumed.
mod smell {
    pub const TROCHUS_DIATOMS: f32 = 1.9;
    pub const TROCHUS_TURF: f32 = 3.2;
    pub const TROCHUS_CYANO: f32 = 0.35;
    pub const STOMATELLA_DIATOMS: f32 = 1.9;
    pub const STOMATELLA_TURF: f32 = 2.6;
    pub const STOMATELLA_CYANO: f32 = 0.8;
    pub const CLIMBER_WASTE: f32 = 0.05;
    pub const CLIMBER_MOST_WASTE: f32 = 0.05;
    /// Food on sand draws the climbers less than that on rock and glass.
    pub const CLIMBER_ON_SAND: f32 = 0.22;
    pub const CERITH_DIATOMS: f32 = 2.4;
    pub const CERITH_HAIR: f32 = 1.5;
    pub const CERITH_CYANO: f32 = 1.25;
    pub const CERITH_WASTE: f32 = 0.55;
    pub const CERITH_MOST_WASTE: f32 = 1.8;
    pub const HERMIT_TURF: f32 = 2.4;
    pub const HERMIT_WASTE: f32 = 0.3;
    pub const HERMIT_MOST_WASTE: f32 = 1.0;
    pub const HERMIT_FILM: f32 = 0.5;
    pub const HERMIT_MORSEL: f32 = 2.0;
    pub const EMERALD_TURF: f32 = 2.6;
    pub const EMERALD_WASTE: f32 = 0.2;
    pub const EMERALD_MOST_WASTE: f32 = 0.8;
    pub const STAR_WASTE: f32 = 1.2;
    pub const STAR_MOST_WASTE: f32 = 2.0;
    pub const STAR_ALGAE: f32 = 0.8;
    /// Fresh food for the crab and the brittle star.
    pub const NIGHT_MORSEL: f32 = 3.0;
    pub const NORI: f32 = 1.5;
    /// Bright rock and glass draw Trochus a little by themselves, in full from this light on
    /// (`umol/m^2/s`).
    pub const BRIGHT_PAR: f32 = 180.0;
    pub const BRIGHT_ROCK: f32 = 0.04;
    pub const BRIGHT_GLASS: f32 = 0.025;
    /// What is left of the smell of a patch that has just been grazed.
    pub const GRAZED: f32 = 0.35;
    /// How much is left one patch further, for climbers and hermit crabs.
    pub const DECAY: f32 = 0.93;
}

/// How snails choose the next patch: the scores of its smell, of going straight on, of chance, of
/// going back, and of company within `CROWD_M2` (m2: 3 cm, squared). All assumed.
mod wander {
    pub const SMELL: f32 = 3.5;
    pub const STRAIGHT: f32 = 0.055;
    pub const CHANCE: f32 = 0.045;
    pub const BACK: f32 = -0.18;
    pub const CROWD_M2: f32 = 0.0009;
    pub const CROWD: f32 = 0.45;
    /// They mind company less at a feast, which is a smell stronger than this.
    pub const CROWD_AT_FEAST: f32 = 0.08;
    pub const FEAST: f32 = 1.01;
    /// Likes and dislikes of the climbers. Rock counts by how far it faces up, at least `LEAST_UP`.
    pub const ROCK_AT_NIGHT: f32 = 0.02;
    pub const ROCK_FACING_UP: f32 = 0.04;
    pub const LEAST_UP: f32 = -0.5;
    pub const SAND: f32 = -0.025;
    pub const GLASS: f32 = 0.015;
}

/// Speed of a crawling snail (m/s) when weak, and what health adds; the lowest size and share of the
/// speed while it turns that count.
const CRAWL_M_S: f32 = 0.0028;
const CRAWL_HEALTHY_M_S: f32 = 0.0018;
const LEAST_CRAWL_SIZE: f32 = 0.3;
const TURNING_CRAWL: f32 = 0.15;
/// Longest time (s) that one picture moves the animals on.
pub(crate) const LONGEST_FRAME_S: f32 = 0.08;
/// Shortest way between patches (m), and how far out of the sand a *Nassarius* starts to crawl.
const LEAST_EDGE_M: f32 = 0.004;
const OUT_ENOUGH: f32 = 0.9;
/// Steps shorter than this (s) are for the viewer, which moves the animals from picture to picture.
pub(crate) const VIEWER_STEP_S: f32 = 120.0;
/// Time per hop of a snail in longer steps (s), and the most hops in one.
const HOP_S: f32 = 600.0;
const MOST_HOPS: usize = 20;
/// Sand that a snail has stirred settles at this pace (per day). What one snail adds, and the most.
const STIR_FADES_PER_DAY: f32 = 2.0;
const STIR: f32 = 0.45;
const MOST_STIR: f32 = 1.6;
/// Appetite and stirring of a dying snail, and what health adds.
const VIGOUR_WEAK: f32 = 0.35;
const VIGOUR_HEALTHY: f32 = 0.65;
/// It is day while the lamp gives more than this share of its full light.
pub(crate) const DAYLIGHT: f32 = 0.05;
/// Snails this close to the nori eat it (m), up to so many times their usual pace.
const NORI_REACH_M: f32 = 0.03;
const NORI_PACE: f32 = 4.0;
/// Most of a patch that is cleared in one visit.
const MOST_CLEARED: f32 = 0.92;
/// Patches that a snail grazes from one place: the one it sits on and its neighbours.
const SWATH_PATCHES: usize = 7;
/// Size of a bought snail relative to a grown one: the least, and by how much it varies.
const BOUGHT_SIZE: [f32; 2] = [0.86, 0.30];
const BOUGHT_HEALTH: f32 = 0.96;
/// Bought snails are put on rock that faces up at least this much.
const PLACED_FACING_UP: f32 = 0.05;

/// What harms snails, in health lost per day. All assumed, but for ammonia (see [`crate::matter`]).
mod harm {
    /// Water colder or warmer than this (C).
    pub const COMFORT_C: [f32; 2] = [21.0, 29.5];
    pub const HEAT: f32 = 0.25;
    /// Oxygen below this (mg/L), for each mg/L.
    pub const O2_BELOW_MG_L: f32 = 3.5;
    pub const PER_O2: f32 = 0.18;
    /// Sulfide above this (mg/L), for each mg/L.
    pub const H2S_ABOVE_MG_L: f32 = 0.15;
    pub const PER_H2S: f32 = 0.8;
    /// Less than this lets them recover, at this pace when well fed.
    pub const BEARABLE: f32 = 0.02;
    pub const RECOVERY_PER_DAY: f32 = 0.12;
    /// Hunger alone does not bring health below this.
    pub const HUNGRY: f32 = 0.10;
}
/// Algae prefer ammonium to nitrate by this factor (assumed).
const AMMONIUM_PREFERENCE: f32 = 5.0;
/// Passes that carry a smell on, and so the farthest it goes, in patches.
const SMELL_PASSES: usize = 48;

/// Room a crawler needs (m). Trochus and the other climbers: a point this far out of the rock must be
/// this far from other rock and from sand, and the patch itself this far above the sand.
mod room {
    pub const CLIMBER_OUT_M: f32 = 0.010;
    pub const CLIMBER_CLEAR_M: f32 = 0.003;
    pub const CLIMBER_ABOVE_SAND_M: f32 = 0.005;
    /// The underside of an overhang that is flatter than this is out of reach.
    pub const LOWEST_NORMAL: f32 = -0.95;
    /// On sand: height at which rock must be at least this far off, for climbers and for sand snails.
    pub const CLIMBER_OVER_SAND_M: [f32; 2] = [0.012, 0.004];
    pub const DIGGER_OVER_SAND_M: [f32; 2] = [0.014, 0.010];
    /// Distance kept from the glass, and from the surface of the water.
    pub const GLASS_M: f32 = 0.003;
    pub const DIGGER_GLASS_M: f32 = 0.005;
    pub const SURFACE_M: f32 = 0.004;
}
/// Tell the random numbers of one patch, snail or alga from those of the next.
const PATCH_SALT: u32 = 1_664_525;
const START_SALT: u32 = 73;
const SNAIL_SALT: u32 = 2_654_435_761;
const NTH_SALT: u32 = 97;
const SPORE_SALT: u32 = 747_796_405;
const ALGA_SALT: u32 = 313;

/// Put `grams` of detritus into one sand column, or beside the rock that fills it, spread over the sand layers with an exponential
/// depth profile. It then decays there slowly (`SandBedChemState::react`).
pub(crate) fn bury_detritus_in_sand(
    sand: &mut SandBedChemState,
    bed: &JaubertBedConfig,
    ix: usize,
    iz: usize,
    grams: f32,
) {
    let nx = sand.dims.nx as usize;
    let nz = sand.dims.nz as usize;
    let n_layers = sand.dims.total_layers();
    if grams <= 0.0 || n_layers < 2 || ix >= nx || iz >= nz {
        return;
    }
    for (cell, share) in burial_shares(sand, bed, idx_2d(ix, iz, nx)) {
        sand.buried_detritus_g[cell] += grams * share;
    }
}

/// The sand cells that waste falling on column `col` gets into, and the share of each.
fn burial_shares(sand: &SandBedChemState, bed: &JaubertBedConfig, col: usize) -> Vec<(usize, f32)> {
    let cols = sand.dims.columns();
    let n_layers = sand.dims.total_layers();
    let dy = bed.layer_m(sand.dims.n_sand_layers);
    let col = sand.landing[col];
    let weight = |k: usize| (-(((n_layers - 1 - k) as f32 + 0.5) * dy) / BURIAL_DEPTH_M).exp();
    // From the surface down to the first rock, which nothing gets through
    let mut cells: Vec<usize> = (1..n_layers).rev().map(|k| k * cols + col).collect();
    if sand.rock[cells[0]] {
        // No open sand in the tank at all
        cells.retain(|&cell| !sand.rock[cell]);
    } else if let Some(depth) = cells.iter().position(|&cell| sand.rock[cell]) {
        cells.truncate(depth);
    }
    let mut shares: Vec<_> = (cells.into_iter())
        .map(|cell| (cell, weight(cell / cols)))
        .collect();
    let all: f32 = shares.iter().map(|&(_, w)| w).sum();
    shares.iter_mut().for_each(|(_, w)| *w /= all);
    shares
}

/// Discrete clean-up crew snail species navigating the 2D `SurfacePatchGraph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SnailSpecies {
    /// Banded *Trochus* top-shell: rock & natural back-glass herbivore (grazes diatoms & green turf).
    Trochus,
    /// *Cerithium* sand snail: sand-bed detritivore & diatom grazer driving local bioturbation.
    Cerith,
    /// *Stomatella*: a flat, slug-like trochid with an ear-shaped shell, on rock and glass at night,
    /// under the rocks by day.
    Stomatella,
    /// *Columbella*, a dove snail: small, on rock and glass, breeds fast from clear egg capsules.
    Columbella,
    /// *Nassarius*: a scavenger that lies buried in the sand, siphon out, until it smells food.
    Nassarius,
    /// Small hermit crab, on rock and sand but never on glass: grazer and scavenger.
    HermitCrab,
    /// *Collonista*: a tiny round top-shell that comes with live rock, out at night like *Stomatella*.
    Collonista,
    /// *Lithopoma tectum* (sold as *Astraea*): a knobbly cone that grazes rock and glass.
    Astraea,
    /// *Turbo fluctuosus*: a large turban snail that eats much, hair algae above all.
    Turbo,
    /// *Mithraculus sculptus*, the emerald crab: under the rock by day, plucks algae and scavenges at night.
    EmeraldCrab,
    /// *Ophiocoma echinata*, a brittle star: under the rock by day, gathers waste and leftovers at night.
    BrittleStar,
    /// *Ophiolepis superba*, the banded serpent star: a brittle star with smooth arms that lives the same way.
    SerpentStar,
    /// *Lithopoma phoebium* (sold as spiny star *Astraea*): with long spines around the edge; lives like *Astraea*.
    StarSnail,
}

/// Where snails of a species can go, and the smell they follow: the mask and the scent of a state
/// `$eco`, borrowed apart from its other fields; with `mut` to change them.
macro_rules! trail {
    ($eco:ident, $species:expr $(, $mut:tt)?) => {
        match $species {
            SnailSpecies::Trochus
            | SnailSpecies::Columbella
            | SnailSpecies::Astraea
            | SnailSpecies::StarSnail
            | SnailSpecies::Turbo => (&$($mut)? $eco.trochus_walkable, &$($mut)? $eco.trochus_scent),
            SnailSpecies::Cerith => (&$($mut)? $eco.cerith_walkable, &$($mut)? $eco.cerith_scent),
            SnailSpecies::Stomatella | SnailSpecies::Collonista => {
                (&$($mut)? $eco.trochus_walkable, &$($mut)? $eco.stomatella_scent)
            }
            SnailSpecies::Nassarius => (&$($mut)? $eco.cerith_walkable, &$($mut)? $eco.nassarius_scent),
            SnailSpecies::HermitCrab => (&$($mut)? $eco.hermit_walkable, &$($mut)? $eco.hermit_scent),
            SnailSpecies::EmeraldCrab => (&$($mut)? $eco.hermit_walkable, &$($mut)? $eco.emerald_scent),
            SnailSpecies::BrittleStar | SnailSpecies::SerpentStar => (&$($mut)? $eco.hermit_walkable, &$($mut)? $eco.star_scent),
        }
    };
}

/// Discrete macro-invertebrate grazer navigating CSR surface patch edges in 3D world space.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SnailAgent {
    pub id: u32,
    pub species: SnailSpecies,
    pub patch_idx: usize,
    pub target_patch_idx: usize,
    pub last_patch_idx: usize,
    /// Smooth interpolation `[0..1]` along the edge from `patch_idx` to `target_patch_idx`.
    pub edge_progress: f32,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    pub shell_scale: f32,
    /// Soft tissue relative to a well-fed snail with this shell (see [`crate::snail_life`]).
    pub condition: f32,
    /// Physiological vigor (`0..1`).
    pub health: f32,
    pub alive: bool,
    rng_state: u32,
    /// Dry mass (g) of the eggs or sperm it carries, and days since it last laid or spawned.
    #[serde(skip)]
    pub eggs_g: f32,
    #[serde(skip)]
    pub rested_days: f32,
    /// How far a *Nassarius* is out of the sand (0 = buried, 1 = crawling on it).
    #[serde(skip)]
    pub emerged: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EcologyTelemetry {
    pub daily_feed_grams: f32,
    pub suspended_detritus_mg: f32,
    pub mean_detritus_g_m2: f32,
    pub silicate_umol_l: f32,
    pub diatom_cover_pct: f32,
    pub turf_cover_pct: f32,
    /// Hair algae on rock and sand (`g/m^2` dry).
    pub hair_algae_g_m2: f32,
    pub cyano_cover_pct: f32,
    pub mean_pods_density: f32,
    pub mean_infauna_density: f32,
    pub mean_bioturbation_e9: f32,
    /// Per species, in the order of [`SnailSpecies::ALL`].
    pub snails_alive: [usize; N_SNAILS],
    pub mean_snail_health: f32,
    /// Per species (in the order of `SnailSpecies::ALL`): mean condition (1 = well fed), and young born and
    /// deaths so far.
    pub snail_condition: [f32; N_SNAILS],
    pub snails_born: [u32; N_SNAILS],
    pub snails_died: [u32; N_SNAILS],
}

/// Dry mass (`g/m^2` at full cover) of diatoms, turf and cyanobacteria.
pub(crate) const FILM_G_M2: [f32; 3] = [1.8, 7.5, 4.2];

/// Complete Phase 3 ecological state coupled to Phase 1 flow/light and Phase 2 chemistry/CCA.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EcologyState {
    pub n_patches: usize,
    pub nx: usize,
    pub nz: usize,
    /// Food and other crumbs that drift in the open water (`g` dry mass).
    pub suspended_detritus_g: f32,
    /// Dissolved reactive silicate (`umol/L`) governing diatom blooms.
    pub silicate_umol_l: f32,
    /// Settled benthic organic detritus per surface patch (`g/m^2`).
    pub detritus_g_m2: Vec<f32>,
    /// Flat SoA lower algae fractional cover (`algae_type * n_patches + patch_idx`, `0..1`).
    pub algae_cover: Vec<f32>,
    /// Cached sum of lower algae cover (`Diatom + Turf + Cyano`, `0..1`).
    pub algae_total: Vec<f32>,
    /// Nitrogen that cyanobacteria have taken from the air since the tank was built or loaded (`mol`).
    #[serde(skip)]
    pub fixed_n_mol: f64,
    /// Iron that leaves each column of sand (`umol/m^2/day`), and the part of it that spreads through the
    /// tank, see [`crate::iron`]. Worked out once a day.
    #[serde(skip)]
    pub iron_from_sand: Vec<f32>,
    #[serde(skip)]
    pub iron_in_water: f32,
    /// Hair algae (`g/m^2` dry) per patch, see [`crate::hair_algae`]. Saved on its own.
    #[serde(skip)]
    pub hair_g_m2: Vec<f32>,
    /// Solid mucus of the corals lying on the open sand, evenly (`mol C`). Saved on its own.
    #[serde(skip)]
    pub mucus_c_mol: f64,
    /// Droppings and stirred-up waste that drift in the open water (`g` dry mass). Corals and skimmers
    /// catch them as they do food, but no fish eats them. Saved on its own.
    #[serde(skip)]
    pub drifting_waste_g: f32,
    /// Film on the surface of the water (`g` dry mass), see [`crate::surface_film`]. Saved on its own.
    #[serde(skip)]
    pub film_g: f32,
    /// Optical shading index on underlying CCA (`0.20 * Diatom + 0.85 * Turf + 0.85 * Cyano`).
    /// Thin translucent diatom films barely shade CCA, whereas thick turf & cyano mats smother it.
    pub cca_shade_index: Vec<f32>,
    /// Epiphytic microfauna (copepods/amphipods) normalized density per patch (`0..1`).
    pub pods_density: Vec<f32>,
    /// Sand-bed meiofauna (polychaetes/nematodes/micro-crustaceans) per `(ix, iz)` column (`0..1`).
    pub infauna_density: Vec<f32>,
    /// Transient burrowing bioturbation impulse per `(ix, iz)` column from sand-patrolling snails.
    pub snail_stir: Vec<f32>,
    /// Discrete grazing snails crawling on the `SurfacePatchGraph`.
    pub snails: Vec<SnailAgent>,
    /// Precomputed open-surface walkability masks (prevents snails getting trapped under rocks).
    trochus_walkable: Vec<bool>,
    cerith_walkable: Vec<bool>,
    /// Where hermit crabs climb, found anew when a checkpoint is loaded.
    #[serde(skip)]
    hermit_walkable: Vec<bool>,
    /// Geodesic max-decay olfactory scent fields along CSR edges pulling snails directly to algae/detritus.
    /// Dove snails follow that of the Trochus.
    trochus_scent: Vec<f32>,
    cerith_scent: Vec<f32>,
    /// Food by night, shade by day.
    #[serde(skip)]
    pub(crate) stomatella_scent: Vec<f32>,
    /// Fresh food on the sand.
    #[serde(skip)]
    pub(crate) nassarius_scent: Vec<f32>,
    #[serde(skip)]
    pub(crate) hermit_scent: Vec<f32>,
    /// Food by night, shade by day.
    #[serde(skip)]
    pub(crate) emerald_scent: Vec<f32>,
    #[serde(skip)]
    pub(crate) star_scent: Vec<f32>,
    /// It is day for the animals that hide from light.
    #[serde(skip)]
    pub(crate) daylight: bool,
    #[serde(skip)]
    pub life: SnailLife,
    pub detritus_params: DetritusParams,
    pub cumulative_feed_g: f64,
    pub cumulative_grazed_m2: f64,
    pub(crate) next_snail_id: u32,
}

/// Hair algae thicker than this (`g/m^2`, some 1.5 cm high) can be eaten from beside the pit they grow
/// in. Assumed.
const OUT_OF_PITS_G_M2: f32 = 5.0;
/// Silicate that comes with a dry gram of food (umol).
const FOOD_SILICATE_UMOL_PER_G: f32 = 34.0;

/// Open water in the tank (L).
pub(crate) fn water_l(baked: &BakedAquascape, flow: &FlowFieldCache) -> f32 {
    let open: f32 = flow.bulk_fluid_frac.iter().sum();
    (open * baked.bulk_dims.dx.powi(3) * 1e3).max(1e-3)
}

impl EcologyTelemetry {
    pub fn alive(&self, species: SnailSpecies) -> usize {
        self.snails_alive[species as usize]
    }
}

impl EcologyState {
    /// Corals give off mucus of `c` (`mol C`): what stays solid sinks onto the sand, the rest, which
    /// is returned, dissolves in the water.
    pub(crate) fn shed_mucus(&mut self, c: f64) -> f64 {
        let solid = SOLID_MUCUS_SHARE * c;
        self.mucus_c_mol += solid;
        c - solid
    }

    /// The rocks were moved: what grows on them goes along, snails keep their footing. `fresh`: the
    /// state of a new tank with this rock.
    pub(crate) fn rearranged(&mut self, fresh: Self, moves: &Moves) {
        for (now, new) in [
            (&mut self.detritus_g_m2, &fresh.detritus_g_m2),
            (&mut self.algae_cover, &fresh.algae_cover),
            (&mut self.algae_total, &fresh.algae_total),
            (&mut self.cca_shade_index, &fresh.cca_shade_index),
            (&mut self.pods_density, &fresh.pods_density),
            (&mut self.hair_g_m2, &fresh.hair_g_m2),
            (&mut self.life.film_g_m2, &fresh.life.film_g_m2),
        ] {
            *now = moves.carry(now, new);
        }
        self.n_patches = fresh.n_patches;
        self.trochus_walkable = fresh.trochus_walkable;
        self.cerith_walkable = fresh.cerith_walkable;
        self.hermit_walkable = fresh.hermit_walkable;
        self.trochus_scent = fresh.trochus_scent;
        self.cerith_scent = fresh.cerith_scent;
        self.stomatella_scent = fresh.stomatella_scent;
        self.nassarius_scent = fresh.nassarius_scent;
        self.hermit_scent = fresh.hermit_scent;
        self.emerald_scent = fresh.emerald_scent;
        self.star_scent = fresh.star_scent;
        let p = &moves.new.patches;
        for s in &mut self.snails {
            let was = s.patch_idx;
            let i = moves.footing(was);
            s.heading = moves.direction(was, s.heading);
            s.pos = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            s.normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            (s.patch_idx, s.target_patch_idx, s.last_patch_idx) = (i, i, i);
            s.edge_progress = 0.0;
        }
        for b in &mut self.life.broods {
            b.patch = moves.footing(b.patch);
        }
        for m in &mut self.life.morsels {
            m.patch = moves.footing(m.patch);
        }
    }

    pub fn new(
        baked: &BakedAquascape,
        light: &LightFieldCache,
        glass_policy: GlassAlgaePolicy,
        feeding: FeedingConfig,
        crew: CleanupCrewConfig,
        start: StartConfig,
        seed: u64,
    ) -> Self {
        let n = baked.patches.len();
        let nx = baked.bulk_dims.nx as usize;
        let nz = baked.bulk_dims.nz as usize;

        let mut detritus_g_m2 = vec![0.0_f32; n];
        let mut algae_cover = vec![0.0_f32; N_ALGAE_TYPES * n];
        let mut algae_total = vec![0.0_f32; n];
        let mut pods_density = vec![0.0_f32; n];
        let (trochus_walkable, cerith_walkable) = walkable_masks(baked);
        let hermit_walkable = hermit_ground(baked);

        for i in 0..n {
            let mat = PatchMaterial::from_u8(baked.patches.material[i]);

            let h = hash_u32(
                (i as u32).wrapping_mul(PATCH_SALT) ^ (seed as u32).wrapping_add(START_SALT),
            );
            let r = unit_16(h);
            let vary = |[least, more]: [f32; 2]| least + more * r;
            match mat {
                PatchMaterial::LiveRock => {
                    // Live rock brings starter dormant algal spores, trace biofilm, and cryptic pods
                    detritus_g_m2[i] = vary(start::ROCK_WASTE_G_M2);
                    pods_density[i] = vary(start::ROCK_PODS);
                    if r < start::ROCK_WITH_DIATOMS {
                        algae_cover[ALGAE_DIATOM * n + i] = start::DIATOMS;
                        algae_total[i] += start::DIATOMS;
                    }
                    if r > start::ROCK_WITH_TURF_ABOVE {
                        algae_cover[ALGAE_TURF * n + i] = start::TURF;
                        algae_total[i] += start::TURF;
                    }
                }
                PatchMaterial::SandTop => {
                    detritus_g_m2[i] = vary(start::SAND_WASTE_G_M2);
                    pods_density[i] = vary(start::SAND_PODS);
                    if r < start::SAND_WITH_DIATOMS {
                        algae_cover[ALGAE_DIATOM * n + i] = start::DIATOMS;
                        algae_total[i] += start::DIATOMS;
                    }
                }
                _ => {}
            }
        }

        // What died on its way here lies on the rock
        let is_rock = |i: &usize| baked.patches.material[*i] == PatchMaterial::LiveRock as u8;
        let rock_m2: f32 = (0..n)
            .filter(is_rock)
            .map(|i| baked.patches.area_m2[i])
            .sum();
        for i in (0..n).filter(is_rock) {
            detritus_g_m2[i] += start.die_off_g / rock_m2.max(1e-6);
        }
        if !start.live_sand {
            for i in 0..n {
                if baked.patches.material[i] == PatchMaterial::SandTop as u8 {
                    detritus_g_m2[i] = 0.0;
                    pods_density[i] = 0.0;
                    algae_cover[ALGAE_DIATOM * n + i] = 0.0;
                    algae_total[i] = 0.0;
                }
            }
        }

        // Seed modest starter live-sand meiofauna in open sand columns
        let mut infauna_density = vec![0.0_f32; nx * nz];
        for col in 0..(nx * nz) {
            if baked.sand_open_fraction[col] > SEEDED_SAND_FRAC {
                infauna_density[col] = if start.live_sand { infauna::START } else { 0.0 };
            }
        }

        let mut state = Self {
            n_patches: n,
            nx,
            nz,
            suspended_detritus_g: start::DRIFTING_G,
            silicate_umol_l: feeding.initial_silicate_umol_l.max(0.0),
            detritus_g_m2,
            algae_cover,
            algae_total,
            fixed_n_mol: 0.0,
            iron_from_sand: Vec::new(),
            iron_in_water: 0.0,
            hair_g_m2: vec![0.0_f32; n],
            mucus_c_mol: 0.0,
            drifting_waste_g: 0.0,
            film_g: 0.0,
            cca_shade_index: vec![0.0_f32; n],
            pods_density,
            infauna_density,
            snail_stir: vec![0.0_f32; nx * nz],
            snails: Vec::new(),
            trochus_walkable,
            cerith_walkable,
            hermit_walkable,
            trochus_scent: vec![0.0_f32; n],
            cerith_scent: vec![0.0_f32; n],
            stomatella_scent: vec![0.0_f32; n],
            nassarius_scent: vec![0.0_f32; n],
            hermit_scent: vec![0.0_f32; n],
            emerald_scent: vec![0.0_f32; n],
            star_scent: vec![0.0_f32; n],
            daylight: false,
            life: SnailLife::default(),
            detritus_params: DetritusParams::default(),
            cumulative_feed_g: 0.0,
            cumulative_grazed_m2: 0.0,
            next_snail_id: 1,
        };
        state.seed_film(baked);
        state.refresh_food_scent(baked, light, glass_policy);
        for species in SnailSpecies::ALL {
            state.set_snail_count(species, crew.snails(species), baked, seed);
        }
        state
    }

    #[inline]
    pub fn algae_slice(&self, kind: usize) -> &[f32] {
        &self.algae_cover[kind * self.n_patches..(kind + 1) * self.n_patches]
    }

    /// Take a `share` of all that drifts out of the water, food and waste alike. Returns the grams.
    pub(crate) fn take_drifting(&mut self, share: f32) -> f32 {
        let all = [&mut self.suspended_detritus_g, &mut self.drifting_waste_g];
        all.into_iter().fold(0.0, |taken, g| {
            let part = *g * share;
            *g = (*g - part).max(0.0);
            taken + part
        })
    }

    /// Add an interactive feeding pinch (`grams` dry food) directly into the suspended organic pool.
    pub fn add_feed_pinch(&mut self, grams: f32, water_l: f32) {
        let g = grams.clamp(0.0, MOST_PINCH_G);
        self.suspended_detritus_g += self.sink_pieces(g, self.next_snail_id ^ g.to_bits());
        self.cumulative_feed_g += g as f64;
        self.silicate_umol_l =
            (self.silicate_umol_l + g * FOOD_SILICATE_UMOL_PER_G / water_l).min(MOST_SILICATE);
    }

    /// Put grown snails of a species in, or take the last ones out, until there are `target`.
    pub fn set_snail_count(
        &mut self,
        species: SnailSpecies,
        target: usize,
        baked: &BakedAquascape,
        seed: u64,
    ) {
        while self.snail_count(species) > target {
            let last = self.snails.iter().rposition(|s| s.species == species);
            let s = self.snails.remove(last.expect("counted"));
            self.life.exported_g += (s.condition * s.healthy_tissue_g() + s.eggs_g) as f64;
        }
        let missing = target - self.snail_count(species);
        let candidates: Vec<usize> = (0..baked.patches.len())
            .filter(|&i| {
                let mat = PatchMaterial::from_u8(baked.patches.material[i]);
                self.walkable_mask(species)[i]
                    && if species.on_sand() {
                        mat == PatchMaterial::SandTop
                    } else {
                        mat == PatchMaterial::LiveRock && baked.patches.norm_y[i] > PLACED_FACING_UP
                    }
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        for k in 0..missing {
            let h = hash_u32(
                self.next_snail_id.wrapping_mul(SNAIL_SALT)
                    ^ (seed as u32)
                    ^ ((k as u32).wrapping_mul(NTH_SALT)),
            );
            let at = candidates[(h as usize) % candidates.len()];
            let scale = BOUGHT_SIZE[0] + unit_8(h >> 8) * BOUGHT_SIZE[1];
            self.add_snail(species, at, scale, baked, h);
            let s = self.snails.last_mut().expect("just added");
            s.rested_days = s.bought_since_molt(unit_8(h >> 16));
            self.life.imported_g += s.healthy_tissue_g() as f64;
        }
    }

    /// A well-fed snail on patch `at`.
    pub(crate) fn add_snail(
        &mut self,
        species: SnailSpecies,
        at: usize,
        shell_scale: f32,
        baked: &BakedAquascape,
        h: u32,
    ) {
        let p = &baked.patches;
        let normal = [p.norm_x[at], p.norm_y[at], p.norm_z[at]];
        self.snails.push(SnailAgent {
            id: self.next_snail_id,
            species,
            patch_idx: at,
            target_patch_idx: at,
            last_patch_idx: at,
            edge_progress: 0.0,
            pos: [p.pos_x[at], p.pos_y[at], p.pos_z[at]],
            normal,
            heading: tangent_from_normal(normal, h),
            shell_scale,
            condition: 1.0,
            health: BOUGHT_HEALTH,
            alive: true,
            rng_state: h ^ 0x9e37_79b9,
            eggs_g: 0.0,
            rested_days: 0.0,
            emerged: 0.0,
        });
        self.next_snail_id += 1;
    }

    /// Bring the cached sums of patch `i` in line with its algae covers.
    pub(crate) fn refresh_cover_sums(&mut self, i: usize) {
        let n = self.n_patches;
        let [d, t, c] =
            [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO].map(|a| self.algae_cover[a * n + i]);
        self.algae_total[i] = (d + t + c).min(1.0);
        let hair = 1.0 - self.light_under_hair(i);
        self.cca_shade_index[i] = (DIATOM_SHADE * d + TURF_SHADE * (t + c + hair)).clamp(0.0, 1.0);
    }

    /// Take the algae and the biofilm off patch `i` and return what they held (`mol`).
    pub(crate) fn scrape(&mut self, i: usize, area: f32) -> Cnp {
        let mol = self.detritus_params;
        let mut g = 0.0;
        for (a, g_m2) in [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO]
            .into_iter()
            .zip(FILM_G_M2)
        {
            g += (std::mem::take(&mut self.algae_cover[a * self.n_patches + i]) * g_m2 * area)
                as f64;
        }
        let mut held = self.take_hair(i, 1.0, area);
        let biofilm = std::mem::take(&mut self.life.film_g_m2[i]) * area;
        held.add(Cnp::per_gram(&mol).scaled(biofilm as f64));
        self.refresh_cover_sums(i);
        held.add(Cnp {
            c: g * mol.mol_c_per_g as f64,
            n: g * FILM_NP * mol.mol_n_per_g as f64,
            p: g * FILM_NP * mol.mol_p_per_g as f64,
        });
        held
    }

    #[inline]
    fn is_patch_allowed_algae(mat: PatchMaterial, policy: GlassAlgaePolicy) -> bool {
        match mat {
            PatchMaterial::LiveRock | PatchMaterial::SandTop => true,
            PatchMaterial::GlassFront => policy.front == PanePolicy::Natural,
            PatchMaterial::GlassBack => policy.back == PanePolicy::Natural,
            PatchMaterial::GlassLeft => policy.left == PanePolicy::Natural,
            PatchMaterial::GlassRight => policy.right == PanePolicy::Natural,
        }
    }

    #[inline]
    /// Recompute the geometry-derived crawl masks (after loading a checkpoint).
    pub fn refresh_walkable(&mut self, baked: &BakedAquascape) {
        let (t, c) = walkable_masks(baked);
        self.trochus_walkable = t;
        self.cerith_walkable = c;
        self.hermit_walkable = hermit_ground(baked);
    }

    /// Keep snails off patches where something stands in the way (after [`Self::refresh_walkable`]).
    pub(crate) fn block_patches(&mut self, blocked: &[bool]) {
        for (i, _) in blocked.iter().enumerate().filter(|(_, b)| **b) {
            self.trochus_walkable[i] = false;
            self.cerith_walkable[i] = false;
            self.hermit_walkable[i] = false;
        }
    }

    /// Patches a snail species may crawl on (open, exposed surfaces).
    pub fn walkable_mask(&self, species: SnailSpecies) -> &[bool] {
        match species {
            _ if species.on_sand() => &self.cerith_walkable,
            _ if species.on_legs() => &self.hermit_walkable,
            _ => &self.trochus_walkable,
        }
    }

    fn is_trochus_material_allowed(mat: PatchMaterial, policy: GlassAlgaePolicy) -> bool {
        match mat {
            PatchMaterial::LiveRock | PatchMaterial::SandTop => true,
            PatchMaterial::GlassBack => policy.back == PanePolicy::Natural,
            PatchMaterial::GlassFront => policy.front == PanePolicy::Natural,
            PatchMaterial::GlassLeft => policy.left == PanePolicy::Natural,
            PatchMaterial::GlassRight => policy.right == PanePolicy::Natural,
        }
    }

    /// The panes that snails climb: those with algae, and the one where nori is clipped, even if it is
    /// kept clean.
    fn climbed(&self, mut policy: GlassAlgaePolicy) -> GlassAlgaePolicy {
        if self.life.nori_in_g > 0.0 {
            policy.right = PanePolicy::Natural;
        }
        policy
    }

    /// Recompute geodesic max-decay olfactory scent fields (`trochus_scent`, `cerith_scent`)
    /// along CSR surface patch edges (~35 cm sensing radius across rock, sand & natural glass!)
    /// so snails actively climb toward green turf, diatoms, and detritus on rocks AND glass.
    pub fn refresh_food_scent(
        &mut self,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        policy: GlassAlgaePolicy,
    ) {
        let policy = self.climbed(policy);
        let n = self.n_patches;
        let patches = &baked.patches;
        self.stomatella_scent.resize(n, 0.0);
        self.hermit_scent.resize(n, 0.0);
        self.emerald_scent.resize(n, 0.0);
        self.star_scent.resize(n, 0.0);

        // 1. Seed direct food concentrations on walkable exposed surfaces
        for i in 0..n {
            // A thick stand of hair algae smells like a full cover of turf
            let hair = (self.hair_g_m2[i] / FILM_G_M2[ALGAE_TURF]).min(1.0);
            let mat = PatchMaterial::from_u8(patches.material[i]);
            let t_ok = self.trochus_walkable[i] && Self::is_trochus_material_allowed(mat, policy);
            let c_ok = self.cerith_walkable[i] && mat == PatchMaterial::SandTop;
            self.hermit_scent[i] = if self.hermit_walkable[i] {
                let d = self.algae_cover[ALGAE_DIATOM * n + i];
                let t = self.algae_cover[ALGAE_TURF * n + i] + hair;
                let litter =
                    (self.detritus_g_m2[i] * smell::HERMIT_WASTE).min(smell::HERMIT_MOST_WASTE);
                t * smell::HERMIT_TURF + d + litter + smell::HERMIT_FILM * self.film_in_reach(i)
            } else {
                0.0
            };
            [self.emerald_scent[i], self.star_scent[i]] = if !self.hermit_walkable[i] {
                [0.0; 2]
            } else if self.daylight {
                let den = light.peak_patch_par[i] < HIDING_PAR && mat == PatchMaterial::LiveRock;
                [den as u8 as f32; 2]
            } else {
                let algae = self.algae_cover[ALGAE_TURF * n + i] + hair;
                let waste = |weight: f32, most: f32| (self.detritus_g_m2[i] * weight).min(most);
                [
                    algae * smell::EMERALD_TURF
                        + waste(smell::EMERALD_WASTE, smell::EMERALD_MOST_WASTE)
                        + self.film_in_reach(i),
                    algae * smell::STAR_ALGAE + waste(smell::STAR_WASTE, smell::STAR_MOST_WASTE),
                ]
            };

            if t_ok {
                let d = self.algae_cover[ALGAE_DIATOM * n + i];
                let t = self.algae_cover[ALGAE_TURF * n + i] + hair;
                let c = self.algae_cover[ALGAE_CYANO * n + i];
                // Trochus love grazing biofilms off rocks & glass; they cross sand mainly as a bridge
                let substrate_w = if mat == PatchMaterial::SandTop {
                    smell::CLIMBER_ON_SAND
                } else {
                    1.0
                };
                let bright = (light.peak_patch_par[i] / smell::BRIGHT_PAR).clamp(0.0, 1.0);
                let lit_bias = if mat == PatchMaterial::LiveRock {
                    bright * patches.norm_y[i].clamp(0.0, 1.0) * smell::BRIGHT_ROCK
                } else if mat != PatchMaterial::SandTop {
                    bright * smell::BRIGHT_GLASS
                } else {
                    0.0
                };
                let litter = (self.detritus_g_m2[i] * smell::CLIMBER_WASTE)
                    .min(smell::CLIMBER_MOST_WASTE)
                    + self.film_in_reach(i);
                self.trochus_scent[i] = (t * smell::TROCHUS_TURF
                    + d * smell::TROCHUS_DIATOMS
                    + c * smell::TROCHUS_CYANO
                    + litter)
                    * substrate_w
                    + lit_bias;
                self.stomatella_scent[i] = if !self.daylight {
                    (t * smell::STOMATELLA_TURF
                        + d * smell::STOMATELLA_DIATOMS
                        + c * smell::STOMATELLA_CYANO
                        + litter)
                        * substrate_w
                } else if light.peak_patch_par[i] < HIDING_PAR && mat == PatchMaterial::LiveRock {
                    1.0
                } else {
                    0.0
                };
            } else {
                self.trochus_scent[i] = 0.0;
                self.stomatella_scent[i] = 0.0;
            }

            if c_ok {
                let d = self.algae_cover[ALGAE_DIATOM * n + i];
                let c = self.algae_cover[ALGAE_CYANO * n + i];
                let det =
                    (self.detritus_g_m2[i] * smell::CERITH_WASTE).min(smell::CERITH_MOST_WASTE);
                self.cerith_scent[i] = d * smell::CERITH_DIATOMS
                    + hair * smell::CERITH_HAIR
                    + c * smell::CERITH_CYANO
                    + det;
            } else {
                self.cerith_scent[i] = 0.0;
            }
        }

        if self.life.nori_g > 1e-5 {
            if let Some(i) = self.nori_patch(baked) {
                self.trochus_scent[i] += smell::NORI;
                if !self.daylight {
                    self.stomatella_scent[i] += smell::NORI;
                }
            }
        }

        if self.snail_count(SnailSpecies::HermitCrab) > 0 {
            for m in &self.life.morsels {
                self.hermit_scent[m.patch] += smell::HERMIT_MORSEL;
            }
            let open = |i: usize| self.hermit_walkable[i];
            spread_scent(&mut self.hermit_scent, open, baked, smell::DECAY);
        }
        let counts = [
            self.snail_count(SnailSpecies::EmeraldCrab),
            self.snail_count(SnailSpecies::BrittleStar)
                + self.snail_count(SnailSpecies::SerpentStar),
        ];
        for (scent, count) in [&mut self.emerald_scent, &mut self.star_scent]
            .into_iter()
            .zip(counts)
        {
            if count == 0 {
                continue;
            }
            if !self.daylight {
                for m in &self.life.morsels {
                    scent[m.patch] += smell::NIGHT_MORSEL;
                }
            }
            spread_scent(scent, |i| self.hermit_walkable[i], baked, smell::DECAY);
        }

        // 2. 48 geodesic max-decay CSR passes (~32-38 cm range so Trochus smell algae on back glass
        //    from the live rock, cross the sand bed, and climb right up the glass!)
        let climbers = [
            SnailSpecies::Trochus,
            SnailSpecies::Columbella,
            SnailSpecies::Astraea,
            SnailSpecies::StarSnail,
            SnailSpecies::Turbo,
        ];
        if climbers.iter().any(|&s| self.snail_count(s) > 0) {
            let open = |i: usize| {
                let mat = PatchMaterial::from_u8(patches.material[i]);
                self.trochus_walkable[i] && Self::is_trochus_material_allowed(mat, policy)
            };
            spread_scent(&mut self.trochus_scent, open, baked, smell::DECAY);
        }
        if SnailSpecies::ALL
            .iter()
            .any(|&s| s.nocturnal() && s.climbs_glass() && self.snail_count(s) > 0)
        {
            let open = |i: usize| {
                let mat = PatchMaterial::from_u8(patches.material[i]);
                self.trochus_walkable[i] && Self::is_trochus_material_allowed(mat, policy)
            };
            spread_scent(&mut self.stomatella_scent, open, baked, smell::DECAY);
        }
        if self.snail_count(SnailSpecies::Cerith) > 0 {
            let open = |i: usize| self.cerith_walkable[i];
            spread_scent(&mut self.cerith_scent, open, baked, DECAY_SAND);
        }
        self.refresh_morsel_scent(baked);
    }

    /// Let the pieces of food on the sand smell as far as they do now.
    pub(crate) fn refresh_morsel_scent(&mut self, baked: &BakedAquascape) {
        self.nassarius_scent.clear();
        self.nassarius_scent.resize(self.n_patches, 0.0);
        if !self.life.morsels.is_empty() {
            for m in &self.life.morsels {
                self.nassarius_scent[m.patch] = 1.0;
            }
            let open = |i: usize| self.cerith_walkable[i];
            spread_scent(&mut self.nassarius_scent, open, baked, DECAY_SAND);
        }
    }

    #[inline]
    fn is_patch_walkable_checked(
        &self,
        species: SnailSpecies,
        idx: usize,
        baked: &BakedAquascape,
        policy: GlassAlgaePolicy,
    ) -> bool {
        let policy = self.climbed(policy);
        let mat = PatchMaterial::from_u8(baked.patches.material[idx]);
        match species {
            _ if species.on_sand() => self.cerith_walkable[idx] && mat == PatchMaterial::SandTop,
            _ if species.on_legs() => self.hermit_walkable[idx],
            _ => self.trochus_walkable[idx] && Self::is_trochus_material_allowed(mat, policy),
        }
    }

    /// Copy where each snail is and where it is heading (position, edge, heading, path RNG) from
    /// `from`, matched by snail id. Used when the simulation runs on another thread so the
    /// frame-rate crawl done on the viewer's copy carries over into the simulated copy.
    pub fn adopt_snail_motion(&mut self, from: &[SnailAgent]) {
        for snail in &mut self.snails {
            if let Some(src) = from
                .iter()
                .find(|s| s.id == snail.id && s.species == snail.species)
            {
                if !(snail.alive && src.alive) {
                    continue;
                }
                snail.patch_idx = src.patch_idx;
                snail.target_patch_idx = src.target_patch_idx;
                snail.last_patch_idx = src.last_patch_idx;
                snail.edge_progress = src.edge_progress;
                snail.pos = src.pos;
                snail.normal = src.normal;
                snail.heading = src.heading;
                snail.rng_state = src.rng_state;
                snail.emerged = src.emerged;
            }
        }
    }

    /// Whether every snail that is also in `from` is still on the same edge between patches.
    pub fn snails_are_where(&self, from: &[SnailAgent]) -> bool {
        let on = |s: &SnailAgent| (s.patch_idx, s.target_patch_idx, s.last_patch_idx);
        self.snails.iter().all(|s| {
            let was = from.iter().find(|o| o.id == s.id && o.species == s.species);
            was.is_none_or(|o| on(o) == on(s))
        })
    }

    /// Whether `s` sits in its den, as animals of the night do by day.
    pub fn is_hidden(&self, s: &SnailAgent) -> bool {
        let den = || trail!(self, s.species).1.get(s.patch_idx).copied();
        s.species.nocturnal() && self.daylight && den().is_some_and(|scent| scent >= 1.0)
    }

    /// Ground (m^2) that an animal on patch `p` reaches from there.
    fn swath_m2(&self, p: usize, baked: &BakedAquascape) -> f32 {
        let patches = &baked.patches;
        let around = patches.neighbors(p).iter().take(SWATH_PATCHES - 1);
        let m2 = patches.area_m2[p] + around.map(|&i| patches.area_m2[i as usize]).sum::<f32>();
        m2.max(1e-6)
    }

    /// Smooth real-time visual crawl along `SurfacePatchGraph` edges (called every frame at 60 FPS
    /// so snails glide visibly across the bulbous coral rocks, back glass, and coral pebbles).
    pub fn advance_snails_visual(
        &mut self,
        baked: &BakedAquascape,
        policy: GlassAlgaePolicy,
        dt_real_s: f32,
    ) {
        let policy = self.climbed(policy);
        let dt = dt_real_s.clamp(0.0, LONGEST_FRAME_S);
        if dt <= 0.0 {
            return;
        }
        let patches = &baked.patches;
        let snail_positions: Vec<([f32; 3], u32)> = self
            .snails
            .iter()
            .filter(|s| s.alive)
            .map(|s| (s.pos, s.id))
            .collect();

        for snail in &mut self.snails {
            if !snail.alive {
                continue;
            }
            let (walk_mask, scent) = trail!(self, snail.species);
            if snail.species == SnailSpecies::Nassarius {
                let up = snail.stays_up(scent[snail.patch_idx], self.daylight);
                let change = if up { dt / RISING_S } else { -dt / BURYING_S };
                snail.emerged = (snail.emerged + change).clamp(0.0, 1.0);
                if !up || snail.emerged < OUT_ENOUGH {
                    continue;
                }
                let food = meal_at(
                    &self.life.morsels,
                    snail.pos,
                    snail.id,
                    &snail_positions,
                    true,
                    baked,
                );
                if let Some(food) = food {
                    // It turns its head to the food and stays
                    let to: [f32; 3] = std::array::from_fn(|k| food[k] - snail.pos[k]);
                    let d = (to[0] * to[0] + to[2] * to[2]).sqrt().max(1e-3);
                    let h = [
                        snail.heading[0] + to[0] / d * dt,
                        snail.heading[1],
                        snail.heading[2] + to[2] / d * dt,
                    ];
                    let len = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt().max(1e-3);
                    snail.heading = h.map(|x| x / len);
                    continue;
                }
            }
            let soft = snail.shell_is_soft();
            let nocturnal = snail.species.nocturnal();
            let hidden = |i: usize| {
                soft || nocturnal && self.daylight && scent.get(i).is_some_and(|s| *s >= 1.0)
            };
            let pa_cur = [
                patches.pos_x[snail.patch_idx],
                patches.pos_y[snail.patch_idx],
                patches.pos_z[snail.patch_idx],
            ];
            let pb_cur = [
                patches.pos_x[snail.target_patch_idx],
                patches.pos_y[snail.target_patch_idx],
                patches.pos_z[snail.target_patch_idx],
            ];
            let edge_len_m = ((pb_cur[0] - pa_cur[0]).powi(2)
                + (pb_cur[1] - pa_cur[1]).powi(2)
                + (pb_cur[2] - pa_cur[2]).powi(2))
            .sqrt()
            .max(LEAST_EDGE_M);
            // Consistent physical crawl speed (~3.5 mm/s) across 5mm rock, 1cm sand & 2cm glass patches
            let speed_m_s = (CRAWL_M_S + CRAWL_HEALTHY_M_S * snail.health)
                * snail.species.traits().speed
                * snail.shell_scale.clamp(LEAST_CRAWL_SIZE, 1.0);
            let speed_patches_s = speed_m_s / edge_len_m;

            if snail.target_patch_idx == snail.patch_idx {
                if hidden(snail.patch_idx) {
                    continue;
                }
                snail.target_patch_idx = pick_next_snail_patch(
                    snail.id,
                    snail.species,
                    snail.patch_idx,
                    snail.last_patch_idx,
                    snail.heading,
                    &mut snail.rng_state,
                    baked,
                    policy,
                    walk_mask,
                    scent,
                    &snail_positions,
                );
                snail.edge_progress = 0.0;
            }

            // A snail that has to turn does so nearly on the spot, then crawls on
            let ahead: f32 = (0..3)
                .map(|k| snail.heading[k] * (pb_cur[k] - pa_cur[k]) / edge_len_m)
                .sum();
            snail.edge_progress += speed_patches_s * dt * ahead.clamp(TURNING_CRAWL, 1.0);
            if snail.edge_progress >= 1.0 {
                snail.edge_progress -= 1.0;
                snail.last_patch_idx = snail.patch_idx;
                snail.patch_idx = snail.target_patch_idx;
                if hidden(snail.patch_idx) {
                    snail.edge_progress = 0.0;
                    continue;
                }
                snail.target_patch_idx = pick_next_snail_patch(
                    snail.id,
                    snail.species,
                    snail.patch_idx,
                    snail.last_patch_idx,
                    snail.heading,
                    &mut snail.rng_state,
                    baked,
                    policy,
                    walk_mask,
                    scent,
                    &snail_positions,
                );
            }

            let a = snail.patch_idx;
            let b = snail.target_patch_idx;
            let t = snail.edge_progress.clamp(0.0, 1.0);

            let pa = [patches.pos_x[a], patches.pos_y[a], patches.pos_z[a]];
            let pb = [patches.pos_x[b], patches.pos_y[b], patches.pos_z[b]];
            let na = [patches.norm_x[a], patches.norm_y[a], patches.norm_z[a]];
            let nb = [patches.norm_x[b], patches.norm_y[b], patches.norm_z[b]];

            snail.pos = [
                pa[0] + (pb[0] - pa[0]) * t,
                pa[1] + (pb[1] - pa[1]) * t,
                pa[2] + (pb[2] - pa[2]) * t,
            ];
            let nn = [
                na[0] + (nb[0] - na[0]) * t,
                na[1] + (nb[1] - na[1]) * t,
                na[2] + (nb[2] - na[2]) * t,
            ];
            let nlen = (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2])
                .sqrt()
                .max(1e-5);
            snail.normal = [nn[0] / nlen, nn[1] / nlen, nn[2] / nlen];

            let dir = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let proj =
                dir[0] * snail.normal[0] + dir[1] * snail.normal[1] + dir[2] * snail.normal[2];
            let tx = dir[0] - proj * snail.normal[0];
            let ty = dir[1] - proj * snail.normal[1];
            let tz = dir[2] - proj * snail.normal[2];
            let tlen = (tx * tx + ty * ty + tz * tz).sqrt();
            if tlen > 1e-4 {
                let target_h = [tx / tlen, ty / tlen, tz / tlen];
                let up = snail.normal;
                let cross = |a: [f32; 3], b: [f32; 3]| {
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                };
                let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                let lean = dot(snail.heading, up);
                let level: [f32; 3] = std::array::from_fn(|k| snail.heading[k] - lean * up[k]);
                let side = cross(up, target_h);
                // Angle from where it must go, eased and never faster than a snail turns
                let off = dot(level, side).atan2(dot(level, target_h));
                let most = SNAIL_TURN_RAD_PER_S * dt;
                let left = off - (off * (dt * 6.0).min(1.0)).clamp(-most, most);
                snail.heading =
                    std::array::from_fn(|k| target_h[k] * left.cos() + side[k] * left.sin());
            }
        }
    }

    /// Give the food of this step. What the fishes leave of it goes to everything else: call it before
    /// they feed, and [`Self::step`] after.
    pub fn feed(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        light_cfg: &LightFixtureConfig,
        feeding: FeedingConfig,
        hour_of_day: f32,
        day: f64,
        dt_s: f32,
    ) {
        let dt_days = dt_s / SECONDS_PER_DAY;
        if dt_days <= 0.0 {
            return;
        }
        self.crumble_morsels(dt_days);
        // Crumbs drift in while the fishes can see them, pieces that sink come at one hour of the day
        let meal = feeding.daily_feed_grams.max(0.0);
        let crumbs = meal * self.crumbs_share();
        let dt_h = HOURS_PER_DAY * dt_days;
        let mut feed_g = crumbs * light_cfg.photoperiod.share_of_full_light(hour_of_day, dt_h);
        let mut sunk_g = 0.0;
        if meal > crumbs && (FEEDING_HOUR - hour_of_day).rem_euclid(HOURS_PER_DAY) < dt_h {
            feed_g += meal - crumbs;
            // Pieces that find no sand stay in the water
            sunk_g = meal - self.sink_pieces(meal, day.floor() as u32 ^ 0x5eed);
        }
        if feed_g > 0.0 {
            self.suspended_detritus_g += feed_g - sunk_g;
            self.cumulative_feed_g += feed_g as f64;
            // Trace food silicate replenishment
            self.silicate_umol_l = (self.silicate_umol_l
                + feed_g * FOOD_SILICATE_UMOL_PER_G / water_l(baked, flow))
            .min(MOST_SILICATE);
        }
    }

    /// Advance Phase 3 detritus transport & mineralization, lower algae succession,
    /// microfauna/meiofauna bioturbation, and discrete snail grazing/excretion by `dt_s`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        flow: &FlowFieldCache,
        light: &LightFieldCache,
        light_cfg: &LightFixtureConfig,
        feeding: FeedingConfig,
        glass_policy: GlassAlgaePolicy,
        chem: &BulkChemState,
        sand_chem: &mut SandBedChemState,
        cca: &CcaState,
        bulk_temp_c: &[f32],
        hour_of_day: f32,
        day: f64,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        let n = self.n_patches;
        let n_bulk = chem.bulk_dims.len();
        let dt_days = (dt_s / SECONDS_PER_DAY).max(0.0);
        if dt_days <= 0.0 {
            return;
        }
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / SECONDS_PER_HOUR);
        let dp = self.detritus_params;
        let patches = &baked.patches;

        // 1. What drifts settles where the water is calm
        // Compute shear-weighted settling capacities across upward-facing patches
        let mut settle_w = vec![0.0_f32; n];
        let mut sum_settle_w = 0.0_f64;
        for i in 0..n {
            let mat = PatchMaterial::from_u8(patches.material[i]);
            if !matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                continue;
            }
            let sf = detritus_settling_factor(
                patches.norm_y[i],
                flow.patch_wall_shear_pa[i],
                dp.tau_deposit_pa,
            );
            let w = sf * patches.area_m2[i];
            settle_w[i] = w;
            sum_settle_w += w as f64;
        }

        // Exponential settling from suspended pool onto low-shear patches
        // (faster settling when more quiet area exists; high-flow tanks keep more in suspension)
        let [slowest, fastest] = SETTLING_PER_DAY;
        let settle_rate_per_day = (sum_settle_w as f32 * SETTLING_PER_M2).clamp(slowest, fastest);
        let settle_frac = 1.0 - (-settle_rate_per_day * dt_days).exp();
        let settled_total_g = self.take_drifting(settle_frac);

        if settled_total_g > 0.0 && sum_settle_w > 1e-8 {
            let inv_w = 1.0 / sum_settle_w as f32;
            for i in 0..n {
                let w = settle_w[i];
                if w > 0.0 {
                    let area = patches.area_m2[i].max(1e-6);
                    let mass_i = settled_total_g * (w * inv_w);
                    self.detritus_g_m2[i] =
                        (self.detritus_g_m2[i] + mass_i / area).min(MOST_WASTE_G_M2);
                }
            }
        }

        // Water-column mineralization of suspended particulates (keeps high-flow tanks mass-conserving)
        let susp_min_frac = 1.0 - (-dp.k_mineral_per_day * DRIFTING_ROTS * dt_days).exp();
        let susp_min_g = self.take_drifting(susp_min_frac);
        if susp_min_g > 1e-9 {
            let mut fluid_cells = 0usize;
            for &ff in &flow.bulk_fluid_frac {
                if ff > ROT_WATER_FRAC {
                    fluid_cells += 1;
                }
            }
            if fluid_cells > 0 {
                let per_cell = susp_min_g / fluid_cells as f32;
                let d_doc = per_cell * dp.mol_c_per_g * dp.doc_yield_frac;
                let d_dic = per_cell * dp.mol_c_per_g * (1.0 - dp.doc_yield_frac);
                let d_tan = per_cell * dp.mol_n_per_g;
                let d_po4 = per_cell * dp.mol_p_per_g;
                for (bidx, &ff) in flow.bulk_fluid_frac.iter().enumerate() {
                    if ff > ROT_WATER_FRAC {
                        out_bulk_flux_mol[SP_DOC * n_bulk + bidx] += d_doc;
                        out_bulk_flux_mol[SP_DIC * n_bulk + bidx] += d_dic;
                        out_bulk_flux_mol[SP_O2 * n_bulk + bidx] -= d_dic;
                        out_bulk_flux_mol[SP_TAN * n_bulk + bidx] += d_tan;
                        out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] += d_po4;
                        out_bulk_flux_mol[SP_TA * n_bulk + bidx] += d_tan - d_po4;
                    }
                }
            }
        }

        // ------------------------------------------------------------------
        // 2. Patch-level Detritus Resuspension/Mineralization, Lower Algae & Pods
        // ------------------------------------------------------------------
        let prev_algae = self.algae_cover.clone();
        let mut next_algae = self.algae_cover.clone();
        let mut total_diatom_si_uptake_mol = 0.0_f64;

        // Track per-column sand-top organic food for meiofauna
        let mut col_sand_food = vec![0.0_f32; self.nx * self.nz];
        let mut col_sand_o2 = vec![0.0_f32; self.nx * self.nz];
        let mut col_sand_cnt = vec![0u32; self.nx * self.nz];
        let dx_b = baked.bulk_dims.dx;

        for i in 0..n {
            let mat = PatchMaterial::from_u8(patches.material[i]);
            let bidx = patches.bulk_cell_idx[i] as usize;
            let area = patches.area_m2[i].max(1e-6);
            let temp = bulk_temp_c[bidx];
            let o2 = chem.conc[SP_O2 * n_bulk + bidx];
            let tan = chem.conc[SP_TAN * n_bulk + bidx];
            let din = tan + chem.conc[SP_NO3 * n_bulk + bidx];
            let po4 = chem.conc[SP_PO4 * n_bulk + bidx];
            let h2s = chem.conc[SP_H2S * n_bulk + bidx];
            let shear = flow.patch_wall_shear_pa[i];
            let dbl = flow.patch_dbl_thickness_m[i];

            // Nitrogen and phosphate that waste gives off here (`mol`)
            let mut rotted = [0.0_f32; 2];

            // 2a. Detritus resuspension & microbial/microfauna mineralization
            if self.detritus_g_m2[i] > 1e-6 {
                let resusp_r = detritus_resuspension_per_day(shear, dp.tau_resuspend_pa);
                if resusp_r > 0.0 {
                    let f_res = 1.0 - (-resusp_r * dt_days).exp();
                    let moved_g = self.detritus_g_m2[i] * f_res * area;
                    self.detritus_g_m2[i] *= 1.0 - f_res;
                    self.drifting_waste_g += moved_g;
                }
                // Burial into the bed: permeable coarse sand filters settled particles into its
                // pores (Huettel et al. 1996; Huettel & Rusch 2000) and infauna and sand snails
                // work them down (bioturbation). That organic matter is then broken down inside the
                // sand, where its carbon feeds the suboxic denitrifiers instead of the water column.
                // What falls off the rock feeds the sand beneath it in the same way.
                let ix = ((patches.pos_x[i] / dx_b).floor() as isize).clamp(0, self.nx as isize - 1)
                    as usize;
                let iz = ((patches.pos_z[i] / dx_b).floor() as isize).clamp(0, self.nz as isize - 1)
                    as usize;
                let bury_r = if mat == PatchMaterial::SandTop {
                    let col = idx_2d(ix, iz, self.nx);
                    let [least, most] = FILTRATION_LIMITS;
                    let f_grain = (bed.grain_diameter_mm / FILTRATION_GRAIN_MM).clamp(least, most);
                    BURIAL_FILTRATION_PER_DAY * f_grain
                        + BURIAL_BIOTURBATION_PER_DAY
                            * (self.infauna_density[col] + self.snail_stir[col].min(1.0))
                } else if mat == PatchMaterial::LiveRock {
                    ROCK_SHED_PER_DAY
                } else {
                    0.0
                };
                if bury_r > 0.0 {
                    let f_bury = 1.0 - (-bury_r * dt_days).exp();
                    let bury_g = self.detritus_g_m2[i] * f_bury * area;
                    self.detritus_g_m2[i] *= 1.0 - f_bury;
                    bury_detritus_in_sand(sand_chem, bed, ix, iz, bury_g);
                }
                let q10_t = warmth_rate(temp);
                let pod_boost = 1.0 + PODS_HELP_ROT * self.pods_density[i];
                let min_r = dp.k_mineral_per_day * q10_t * pod_boost;
                let f_min = 1.0 - (-min_r * dt_days).exp();
                let min_g = self.detritus_g_m2[i] * f_min * area;
                self.detritus_g_m2[i] *= 1.0 - f_min;

                let d_doc = min_g * dp.mol_c_per_g * dp.doc_yield_frac;
                let d_dic = min_g * dp.mol_c_per_g * (1.0 - dp.doc_yield_frac);
                let d_tan = min_g * dp.mol_n_per_g;
                // Aragonite CaCO3 crystal surfaces naturally adsorb/co-precipitate part of benthic
                // remineralized PO4 (Millero et al. 2001), saturating under heavy overfeeding
                let arag_p_bind = if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                {
                    PO4_BOUND / (1.0 + (po4 / PO4_BOUND_HALF).powi(2))
                } else {
                    0.0
                };
                let d_po4 = min_g * dp.mol_p_per_g * (1.0 - arag_p_bind);
                rotted = [d_tan, d_po4];
                out_bulk_flux_mol[SP_DOC * n_bulk + bidx] += d_doc;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] += d_dic;
                out_bulk_flux_mol[SP_O2 * n_bulk + bidx] -= d_dic;
                out_bulk_flux_mol[SP_TAN * n_bulk + bidx] += d_tan;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] += d_po4;
                // Ammonium comes out as NH3 and takes up a proton: +1 alkalinity per nitrogen,
                // -1 per phosphorus (Wolf-Gladrow et al. 2007). Nitrification then costs 2.
                out_bulk_flux_mol[SP_TA * n_bulk + bidx] += d_tan - d_po4;
            }

            // Reversible CaCO3-aragonite phosphate surface sorption (keeps lightly fed Jaubert
            // reefs oligotrophic at ~0.03-0.08 mg/L PO4; saturates cleanly under heavy overfeeding!)
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                && po4 > PO4_TAKEN_ABOVE
            {
                let excess_p = (po4 - PO4_TAKEN_ABOVE).min(PO4_TAKEN_MOST);
                let p_adsorb = area * excess_p * PO4_TAKEN_M_PER_DAY * dt_days;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] -= p_adsorb;
            }

            // 2b. Lower Algae Succession (Diatoms, Green Turf, Red Cyano)
            if !Self::is_patch_allowed_algae(mat, glass_policy) {
                for a in 0..N_ALGAE_TYPES {
                    next_algae[a * n + i] = 0.0;
                }
                self.algae_total[i] = 0.0;
                self.pods_density[i] = 0.0;
                self.life.film_g_m2[i] = 0.0;
                self.hair_g_m2[i] = 0.0;
                continue;
            }

            self.grow_hair(
                i,
                bidx,
                area,
                light.peak_patch_par[i] * light_mult,
                [tan, din - tan, po4],
                dt_days,
                &mut Water {
                    flux_mol: out_bulk_flux_mol,
                    n_bulk,
                    stoich: dp,
                },
            );
            let under_hair = self.light_under_hair(i);
            let peak_par = light.peak_patch_par[i] * under_hair;
            let red_band = light.peak_patch_band[4 * n + i];
            let blue_band = light.peak_patch_band[1 * n + i];
            let red_blue_ratio = red_band / (blue_band + 1.0);
            let is_sand = mat == PatchMaterial::SandTop;
            let is_glass = !matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop);

            let held = FILM_G_M2.map(|g| {
                let g = g * FILM_NP as f32;
                [g * dp.mol_n_per_g, g * dp.mol_p_per_g]
            });
            let food = AlgaeFood {
                tan,
                no3: din - tan,
                po4,
                o2: chem.conc[SP_O2 * n_bulk + bidx],
                rotting: rotted.map(|mol| mol / (area * dt_days)),
                iron: self.iron_in_water
                    + if is_sand {
                        let at = |x: f32, n: usize| ((x / dx_b) as usize).min(n - 1);
                        let col = idx_2d(
                            at(patches.pos_x[i], self.nx),
                            at(patches.pos_z[i], self.nz),
                            self.nx,
                        );
                        self.iron_from_sand.get(col).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    },
                held,
                cover: std::array::from_fn(|a| prev_algae[a * n + i]),
            };
            let rates = eval_patch_algae_rates(
                peak_par,
                red_blue_ratio,
                light_mult,
                &food,
                self.silicate_umol_l,
                shear,
                dbl,
                temp,
                is_sand,
                is_glass,
            );

            let cca_c = cca.total_cover[i];
            let prev_alg_sum = prev_algae[ALGAE_DIATOM * n + i]
                + prev_algae[ALGAE_TURF * n + i]
                + prev_algae[ALGAE_CYANO * n + i];
            // Turf and mats grow over living crust, which slows them (`CRUST_SLOWS`) and keeps their
            // spores off. It does not close the ground to them as well: that would count it twice
            let open_space_diat =
                (1.0 - prev_alg_sum - spreading::CRUST_STOPS_DIATOMS * cca_c).clamp(0.0, 1.0);
            let open_space_overgrow = (1.0 - prev_alg_sum).clamp(0.0, 1.0);

            let mut patch_o2_mol = 0.0_f32;
            let mut patch_biomass_growth_g = 0.0_f32;
            let mut fixing_g = 0.0_f32;

            for a in 0..N_ALGAE_TYPES {
                let c_a = prev_algae[a * n + i];
                let g = if a == ALGAE_DIATOM {
                    rates.growth_per_day[a]
                } else {
                    rates.growth_per_day[a] * (1.0 - spreading::CRUST_SLOWS * cca_c)
                };
                let l = rates.loss_per_day[a];
                let space = if a == ALGAE_DIATOM {
                    open_space_diat
                } else {
                    open_space_overgrow
                };

                // Local logistic expansion
                // The growth measured on mats includes their creeping, so what they put into it is taken off
                let stays = if a == ALGAE_CYANO {
                    1.0 - spreading::FROM_NEIGHBOURS[a]
                } else {
                    1.0
                };
                let mut dc = c_a * g * space * stays * dt_days;

                // CSR neighbor vegetative/mat spread
                if space > spreading::LEAST_ROOM && g > spreading::LEAST_GROWTH {
                    let mut nbr_sum = 0.0_f32;
                    let mut nbr_cnt = 0u32;
                    for &nb in patches.neighbors(i) {
                        let nb_i = nb as usize;
                        if PatchMaterial::from_u8(patches.material[nb_i]) == mat {
                            nbr_sum += prev_algae[a * n + nb_i];
                            nbr_cnt += 1;
                        }
                    }
                    if nbr_cnt > 0 && nbr_sum > spreading::LEAST_NEIGHBOURS {
                        dc += spreading::FROM_NEIGHBOURS[a]
                            * (nbr_sum / nbr_cnt as f32)
                            * g
                            * space
                            * dt_days;
                    }
                }

                // Waterborne spore/filament colonization when local niche is strongly favorable
                if c_a < spreading::SPORES_BELOW
                    && space > spreading::SPORES_ROOM
                    && g > spreading::SPORES_GROWTH
                {
                    let h =
                        hash_u32((i as u32).wrapping_mul(SPORE_SALT) ^ ((a as u32) * ALGA_SALT));
                    if unit_16(h) < spreading::SPORES_PATCHES {
                        // Hardly any spores settle near living coralline (Vermeij et al. 2011)
                        let settle = if a == ALGAE_DIATOM { 1.0 } else { 1.0 - cca_c };
                        dc += spreading::SPORES * g * space * settle.max(0.0) * dt_days;
                    }
                }

                // Natural senescence + microfauna grazing on diatoms
                let pod_graze = spreading::EATEN_BY_PODS[a] * self.pods_density[i];
                let worms = if a == ALGAE_CYANO && is_sand {
                    let at = |x: f32, n: usize| ((x / dx_b) as usize).min(n - 1);
                    let col = idx_2d(
                        at(patches.pos_x[i], self.nx),
                        at(patches.pos_z[i], self.nz),
                        self.nx,
                    );
                    // At night a mat has no oxygen left down to the ground (Brocke et al. 2015), which keeps
                    // them away (Fenchel 1998): they come from the bare sand around it
                    spreading::MATS_BROKEN_BY_WORMS * self.infauna_density[col] * (1.0 - c_a)
                } else {
                    0.0
                };
                let loss_dc = c_a * (l + pod_graze + worms) * dt_days;
                let net_dc = dc - loss_dc;
                let new_c = (c_a + net_dc).clamp(0.0, 1.0);
                next_algae[a * n + i] = new_c;

                // Biomass density per 100% cover (`g dry mass / m^2`)
                let dry_g_per_m2 = FILM_G_M2[a];
                if dc > 0.0 {
                    let dg = dc * area * dry_g_per_m2;
                    patch_biomass_growth_g += dg;
                    if a == ALGAE_CYANO {
                        fixing_g = dg * rates.fixed_n;
                    }
                    if a == ALGAE_DIATOM {
                        total_diatom_si_uptake_mol += (dg * SI_PER_G) as f64;
                    }
                }
                if loss_dc > 0.0 && matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                {
                    // Dead algae become waste
                    self.detritus_g_m2[i] = (self.detritus_g_m2[i]
                        + loss_dc * dry_g_per_m2 * DEAD_ALGAE_LEFT)
                        .min(MOST_WASTE_G_M2);
                }
                if c_a > LEAST_COVER {
                    patch_o2_mol += c_a * area * rates.net_o2_mol_m2_day[a] * dt_days;
                    if a == ALGAE_CYANO {
                        // Out of the carbon they have taken up
                        out_bulk_flux_mol[SP_DOC * n_bulk + bidx] +=
                            c_a * area * rates.leaked_c * dt_days;
                    }
                }
            }

            // Clamp combined lower algae cover to 1.0
            let sum_a = next_algae[ALGAE_DIATOM * n + i]
                + next_algae[ALGAE_TURF * n + i]
                + next_algae[ALGAE_CYANO * n + i];
            if sum_a > 1.0 {
                let inv = 1.0 / sum_a;
                for a in 0..N_ALGAE_TYPES {
                    next_algae[a * n + i] *= inv;
                }
            }
            self.algae_total[i] = sum_a.min(1.0);
            self.cca_shade_index[i] = (DIATOM_SHADE * next_algae[ALGAE_DIATOM * n + i]
                + TURF_SHADE * next_algae[ALGAE_TURF * n + i]
                + TURF_SHADE * next_algae[ALGAE_CYANO * n + i]
                + TURF_SHADE * (1.0 - under_hair))
                .clamp(0.0, 1.0);

            // Couple lower algae photosynthesis & Redfield nutrient assimilation into bulk chemistry
            if patch_o2_mol.abs() > 1e-12 {
                out_bulk_flux_mol[SP_O2 * n_bulk + bidx] += patch_o2_mol;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] -= patch_o2_mol;
            }
            if patch_biomass_growth_g > 1e-9 {
                // Nitrogen from the air comes without a charge and leaves the water as it is
                let n_fixed = fixing_g * dp.mol_n_per_g * FILM_NP as f32;
                self.fixed_n_mol += n_fixed as f64;
                let n_req = patch_biomass_growth_g * dp.mol_n_per_g * FILM_NP as f32 - n_fixed;
                let p_req = patch_biomass_growth_g * dp.mol_p_per_g * FILM_NP as f32;
                let as_tan = n_req * ammonium_share(tan, din - tan);
                out_bulk_flux_mol[SP_TAN * n_bulk + bidx] -= as_tan;
                out_bulk_flux_mol[SP_NO3 * n_bulk + bidx] -= n_req - as_tan;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] -= p_req;
                out_bulk_flux_mol[SP_TA * n_bulk + bidx] += n_req - 2.0 * as_tan + p_req;
            }

            if is_sand {
                let (dead_g, sugar) = self.grow_sand_algae(
                    i,
                    bidx,
                    area,
                    peak_par * light_mult,
                    [tan, din - tan, po4],
                    dt_days,
                    &mut Water {
                        flux_mol: out_bulk_flux_mol,
                        n_bulk,
                        stoich: dp,
                    },
                );
                let ix = ((patches.pos_x[i] / dx_b).floor() as isize).clamp(0, self.nx as isize - 1)
                    as usize;
                let iz = ((patches.pos_z[i] / dx_b).floor() as isize).clamp(0, self.nz as isize - 1)
                    as usize;
                bury_detritus_in_sand(sand_chem, bed, ix, iz, dead_g);
                let top = sand_chem.dims.total_layers() - 1;
                let pore = sand_chem.layer_pore_volume(bed, top).max(1e-12);
                let cell = idx_sand(ix, top, iz, self.nx, self.nz);
                sand_chem.conc[SP_DOC * sand_chem.dims.len() + cell] += sugar / pore;
            } else {
                self.grow_film(
                    i,
                    bidx,
                    area,
                    peak_par * light_mult,
                    [tan, din - tan, po4, chem.conc[SP_DOC * n_bulk + bidx]],
                    dt_days,
                    &mut Water {
                        flux_mol: out_bulk_flux_mol,
                        n_bulk,
                        stoich: dp,
                    },
                );
            }

            // 2c. Epiphytic Microfauna (Copepods & Amphipods)
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                let food = (self.detritus_g_m2[i] * pods::WASTE
                    + next_algae[ALGAE_DIATOM * n + i] * pods::DIATOMS)
                    .clamp(0.0, pods::MOST_FOOD);
                let shelter = if mat == PatchMaterial::LiveRock {
                    1.0
                } else {
                    pods::ON_SAND
                } / (1.0 + (shear / pods::HALF_SHEAR_PA).powi(2));
                let env_ok = monod(o2, pods::HALF_O2) / (1.0 + (h2s / pods::HALF_H2S).powi(2));
                let target_pods =
                    (pods::UNFED + pods::FED * monod(food, pods::HALF_FOOD)) * shelter * env_ok;
                let p_cur = self.pods_density[i];
                let p_rate = pods::PER_DAY * dt_days;
                self.pods_density[i] = (p_cur
                    + (target_pods - p_cur) * p_rate.min(pods::MOST_PER_STEP))
                .clamp(pods::LEAST, 1.0);

                if mat == PatchMaterial::SandTop {
                    let ix = ((patches.pos_x[i] / dx_b).floor() as isize)
                        .clamp(0, self.nx as isize - 1) as usize;
                    let iz = ((patches.pos_z[i] / dx_b).floor() as isize)
                        .clamp(0, self.nz as isize - 1) as usize;
                    let col = idx_2d(ix, iz, self.nx);
                    col_sand_food[col] += self.detritus_g_m2[i]
                        + self.life.film_g_m2[i]
                        + next_algae[ALGAE_DIATOM * n + i] * infauna::DIATOMS;
                    col_sand_o2[col] += o2;
                    col_sand_cnt[col] += 1;
                }
            }
        }
        self.algae_cover = next_algae;

        // Update dissolved reactive silicate
        let si_drop_umol_l = total_diatom_si_uptake_mol as f32 * 1e6 / water_l(baked, flow);
        // A little dissolves from the sand, so that a few diatoms can always live
        self.silicate_umol_l = (self.silicate_umol_l - si_drop_umol_l + SILICATE_PER_DAY * dt_days)
            .clamp(LEAST_SILICATE, MOST_SILICATE);

        // ------------------------------------------------------------------
        // 3. Discrete Grazing Snails (Geodesic Chemotaxis, Multi-Hop Grazing & Sand Stirring)
        // ------------------------------------------------------------------
        // Refresh geodesic olfactory scent fields so snails lock directly onto growing algae & detritus!
        self.daylight = light_mult > DAYLIGHT;
        self.hang_nori(feeding.nori_g_per_day, day);
        self.refresh_food_scent(baked, light, glass_policy);
        let nori_at = self.nori_patch(baked);
        let mut water = Water {
            flux_mol: out_bulk_flux_mol,
            n_bulk,
            stoich: dp,
        };

        // Decay previous sand-snail bioturbation stir impulse (~12h relaxation)
        let stir_decay = (-dt_days * STIR_FADES_PER_DAY).exp();
        for s in &mut self.snail_stir {
            *s *= stir_decay;
        }

        // Compute tank-average environmental stress for snail vigor
        let mut hops_per_step = ((dt_s / HOP_S).round() as usize).clamp(1, MOST_HOPS);
        if dt_s < VIEWER_STEP_S {
            hops_per_step = 0; // Real-time 60 FPS crawl handled visually; still graze current patch!
        }

        let mut snail_positions: Vec<([f32; 3], u32)> = self
            .snails
            .iter()
            .filter(|s| s.alive)
            .map(|s| (s.pos, s.id))
            .collect();

        for s_idx in 0..self.snails.len() {
            if !self.snails[s_idx].alive {
                continue;
            }
            let species = self.snails[s_idx].species;
            let snail_id = self.snails[s_idx].id;
            let bidx0 = patches.bulk_cell_idx[self.snails[s_idx].patch_idx] as usize;
            let temp = bulk_temp_c[bidx0];
            let o2_mg_l = chem.conc[SP_O2 * n_bulk + bidx0] * molar_mass::O2;
            let h2s_mg_l = chem.conc[SP_H2S * n_bulk + bidx0] * molar_mass::H2S;

            let traits = species.traits();
            let health = self.snails[s_idx].health;

            // Walk along CSR graph during macro-steps
            let vigour = VIGOUR_WEAK + VIGOUR_HEALTHY * health;
            // A small snail clears its share of what a grown one does
            let scale = self.snails[s_idx].shell_scale;
            let clears_m2 = traits.graze_m2_per_day * vigour * scale * scale * dt_days;
            // It walks on to fresh ground as often as that takes
            let mut visit_count = (hops_per_step * traits.strides).max(1);
            if hops_per_step > 0 {
                let here = self.snails[s_idx].patch_idx;
                let swath_m2 = self.swath_m2(here, baked);
                visit_count =
                    visit_count.max((clears_m2 / (MOST_CLEARED * swath_m2)).ceil() as usize);
            }

            let appetite_g = self.snails[s_idx].appetite_g(dt_days);
            let absorbed = self.snails[s_idx].absorbed();
            let mut total_eaten_g = 0.0_f32;
            let soft = self.snails[s_idx].shell_is_soft();
            // What it has plucked off the seaweeds this hour
            let mut plucked = self.life.plucked_g.iter();
            if let Some(&(_, g)) = plucked.find(|(id, _)| *id == snail_id) {
                let p = self.snails[s_idx].patch_idx;
                total_eaten_g += g;
                self.detritus_g_m2[p] += g * (1.0 - absorbed) / patches.area_m2[p].max(1e-6);
            }
            if traits.combs_l_per_h > 0.0 && !(species.nocturnal() && self.daylight) {
                let size = self.snails[s_idx].shell_scale;
                let litres = traits.combs_l_per_h * size * size * HOURS_PER_DAY * dt_days;
                let drifting = self.suspended_detritus_g + self.drifting_waste_g;
                let share = (1.0 - (-litres / water_l(baked, flow)).exp())
                    .min(appetite_g / drifting.max(1e-9));
                let caught = self.take_drifting(share);
                total_eaten_g += caught;
                let at = self.snails[s_idx].patch_idx;
                self.detritus_g_m2[at] += caught * (1.0 - absorbed) / patches.area_m2[at].max(1e-6);
            }
            for step_k in 0..visit_count {
                let hiding = species.nocturnal() && self.daylight;
                let at = self.snails[s_idx].patch_idx;
                let settled = match species {
                    _ if species.nocturnal() => hiding && trail!(self, species).1[at] >= 1.0,
                    // Buried, or at its meal
                    SnailSpecies::Nassarius => {
                        let smell = self.nassarius_scent[at];
                        let up = self.snails[s_idx].stays_up(smell, self.daylight);
                        if hops_per_step > 0 {
                            self.snails[s_idx].emerged = up as u8 as f32;
                        }
                        let q = [patches.pos_x[at], patches.pos_y[at], patches.pos_z[at]];
                        let morsels = &self.life.morsels;
                        !up || meal_at(morsels, q, snail_id, &snail_positions, false, baked)
                            .is_some()
                    }
                    _ => false,
                };
                if hops_per_step > 0 && step_k > 0 && !settled && !soft {
                    let cur_p = self.snails[s_idx].patch_idx;
                    let last_p = self.snails[s_idx].last_patch_idx;
                    let cur_h = self.snails[s_idx].heading;
                    let mut rng = self.snails[s_idx].rng_state;
                    let climbed = self.climbed(glass_policy);
                    let next_p = {
                        let (walk_mask, scent) = trail!(self, species);
                        pick_next_snail_patch(
                            snail_id,
                            species,
                            cur_p,
                            last_p,
                            cur_h,
                            &mut rng,
                            baked,
                            climbed,
                            walk_mask,
                            scent,
                            &snail_positions,
                        )
                    };
                    self.snails[s_idx].rng_state = rng;
                    let step_dir = [
                        patches.pos_x[next_p] - patches.pos_x[cur_p],
                        patches.pos_y[next_p] - patches.pos_y[cur_p],
                        patches.pos_z[next_p] - patches.pos_z[cur_p],
                    ];
                    let slen = (step_dir[0] * step_dir[0]
                        + step_dir[1] * step_dir[1]
                        + step_dir[2] * step_dir[2])
                        .sqrt();
                    if slen > 1e-4 {
                        self.snails[s_idx].heading =
                            [step_dir[0] / slen, step_dir[1] / slen, step_dir[2] / slen];
                    }
                    self.snails[s_idx].last_patch_idx = cur_p;
                    self.snails[s_idx].patch_idx = next_p;
                    self.snails[s_idx].target_patch_idx = next_p;
                    self.snails[s_idx].edge_progress = 0.0;
                }

                if hiding || soft {
                    continue;
                }
                let p = self.snails[s_idx].patch_idx;
                let area = patches.area_m2[p].max(1e-6);
                let mut wants_g = appetite_g - total_eaten_g;

                // Nori first: it holds far more than any film
                let mut at_nori = false;
                if species.climbs_glass() && self.life.nori_g > 0.0 {
                    if let Some(at) = nori_at {
                        let d2 = (patches.pos_x[p] - patches.pos_x[at]).powi(2)
                            + (patches.pos_y[p] - patches.pos_y[at]).powi(2)
                            + (patches.pos_z[p] - patches.pos_z[at]).powi(2);
                        at_nori = d2 < NORI_REACH_M.powi(2);
                        if at_nori {
                            let bite = wants_g
                                .min(NORI_PACE * appetite_g / visit_count as f32)
                                .clamp(0.0, self.life.nori_g);
                            self.life.nori_g -= bite;
                            wants_g -= bite;
                            total_eaten_g += bite;
                            self.detritus_g_m2[p] += bite * (1.0 - absorbed) / area;
                        }
                    }
                }

                if species.scavenges() && wants_g > 0.0 {
                    let meal = self.eat_morsels(p, wants_g, baked);
                    if meal > 0.0 {
                        wants_g -= meal;
                        total_eaten_g += meal;
                        self.detritus_g_m2[p] += meal * (1.0 - absorbed) / area;
                    }
                }

                // Graze current patch + immediate walkable neighborhood (represents grazing swath width!)
                let mut graze_targets = [p; SWATH_PATCHES];
                let mut n_targets = 1usize;
                for &nb in patches.neighbors(p) {
                    if n_targets >= graze_targets.len() {
                        break;
                    }
                    let nb_i = nb as usize;
                    // Hair algae stand out of the pits that are too narrow for it
                    if self.is_patch_walkable_checked(species, nb_i, baked, glass_policy)
                        || self.hair_g_m2[nb_i] > OUT_OF_PITS_G_M2
                    {
                        graze_targets[n_targets] = nb_i;
                        n_targets += 1;
                    }
                }

                let clear_per_patch = clears_m2 / visit_count as f32 / n_targets as f32;

                let hair_food = crate::hair_algae::detritus_per_g(&dp);
                // What it could take off each patch: share of the diatoms, turf, cyano, detritus, film
                // and hair algae
                let mut bites = [[0.0_f32; 6]; SWATH_PATCHES];
                let mut offered_g = 0.0_f32;
                for (bite, &tp) in bites.iter_mut().zip(&graze_targets[..n_targets]) {
                    let tp_area = patches.area_m2[tp].max(1e-6);
                    let frac_cap = (clear_per_patch / tp_area).clamp(0.0, MOST_CLEARED);
                    let pit = tp != p
                        && !self.is_patch_walkable_checked(species, tp, baked, glass_policy);
                    for (a, b) in bite.iter_mut().enumerate() {
                        if pit && a != 5 {
                            continue;
                        }
                        *b = (frac_cap * traits.bite[a]).min(1.0);
                        let g_m2 = match a {
                            3 => self.detritus_g_m2[tp],
                            4 => self.film_in_reach(tp),
                            5 => self.hair_g_m2[tp] * hair_food,
                            _ => self.algae_cover[a * n + tp] * FILM_G_M2[a],
                        };
                        offered_g += *b * g_m2 * tp_area;
                    }
                }
                let share = (wants_g / offered_g.max(1e-12)).clamp(0.0, 1.0);
                let mut eaten_here_g = 0.0_f32;
                for (bite, &tp) in bites.iter().zip(&graze_targets[..n_targets]) {
                    let tp_area = patches.area_m2[tp].max(1e-6);
                    for a in 0..N_ALGAE_TYPES {
                        let cover = &mut self.algae_cover[a * n + tp];
                        let gone = *cover * bite[a] * share;
                        *cover -= gone;
                        eaten_here_g += gone * FILM_G_M2[a] * tp_area;
                        self.cumulative_grazed_m2 += (gone * tp_area) as f64;
                    }
                    let gone = self.detritus_g_m2[tp] * bite[3] * share;
                    self.detritus_g_m2[tp] -= gone;
                    eaten_here_g += gone * tp_area;
                    let gone = self.film_in_reach(tp) * bite[4] * share;
                    self.life.film_g_m2[tp] -= gone;
                    eaten_here_g += gone * tp_area;
                    // Filaments are cut near the base: more comes off than it eats
                    let cut = self.hair_g_m2[tp] * bite[5];
                    let gone = cut * share.max(crate::hair_algae::CUT_LOOSE);
                    self.hair_g_m2[tp] -= gone;
                    let cell = patches.bulk_cell_idx[tp] as usize;
                    let solid = Self::break_up_hair(cell, gone * tp_area, &mut water);
                    let eaten = solid * (cut * share / gone.max(1e-12)).min(1.0);
                    eaten_here_g += eaten;
                    self.detritus_g_m2[tp] += (solid - eaten) / tp_area;
                    self.refresh_cover_sums(tp);
                    // Dim local scent immediately so the snail advances along the algae margin;
                    // it stays with the nori
                    let (_, scent) = trail!(self, species, mut);
                    if !at_nori && species != SnailSpecies::Nassarius {
                        scent[tp] *= smell::GRAZED;
                    }
                }
                total_eaten_g += eaten_here_g;
                self.detritus_g_m2[p] += eaten_here_g * (1.0 - absorbed) / area;

                // Sand snails actively stir the upper sand column as they plow through coral rubble!
                let on_sand = PatchMaterial::from_u8(patches.material[p]) == PatchMaterial::SandTop;
                if (species.on_sand() || species.on_legs() && on_sand)
                    && !(species == SnailSpecies::Nassarius && settled)
                {
                    let ix = ((patches.pos_x[p] / dx_b).floor() as isize)
                        .clamp(0, self.nx as isize - 1) as usize;
                    let iz = ((patches.pos_z[p] / dx_b).floor() as isize)
                        .clamp(0, self.nz as isize - 1) as usize;
                    let col = idx_2d(ix, iz, self.nx);
                    self.snail_stir[col] = (self.snail_stir[col]
                        + STIR * vigour * scale * scale * hops_per_step.max(1) as f32
                            / visit_count as f32)
                        .min(MOST_STIR);
                }
            }

            // Sync world pose & shared position list after macro-step hops
            let snail = &mut self.snails[s_idx];
            if hops_per_step > 0 {
                let p = snail.patch_idx;
                snail.pos = [patches.pos_x[p], patches.pos_y[p], patches.pos_z[p]];
                snail.normal = [patches.norm_x[p], patches.norm_y[p], patches.norm_z[p]];
                if let Some(entry) = snail_positions.iter_mut().find(|(_, id)| *id == snail_id) {
                    entry.0 = snail.pos;
                }
            }

            // Tissue, shell and eggs from what it ate, then its health
            self.metabolize(
                s_idx,
                total_eaten_g,
                &Day {
                    dt_days,
                    temp_c: temp,
                    ta: chem.conc[SP_TA * n_bulk + bidx0],
                    cell: bidx0,
                },
                &mut water,
            );
            let snail = &mut self.snails[s_idx];
            let mut stress = 0.0_f32;
            let [too_cold, too_warm] = harm::COMFORT_C;
            if temp < too_cold || temp > too_warm {
                stress += harm::HEAT;
            }
            if o2_mg_l < harm::O2_BELOW_MG_L {
                stress += (harm::O2_BELOW_MG_L - o2_mg_l) * harm::PER_O2;
            }
            stress += nh3_harm_per_day(chem.nh3_mg_l(bidx0, temp), NH3_LC50_INVERTEBRATE);
            if h2s_mg_l > harm::H2S_ABOVE_MG_L {
                stress += (h2s_mg_l - harm::H2S_ABOVE_MG_L) * harm::PER_H2S;
            }
            if stress > harm::BEARABLE {
                snail.health = (snail.health - stress * dt_days).clamp(0.0, 1.0);
            } else {
                snail.health = (snail.health + harm::RECOVERY_PER_DAY * snail.condition * dt_days)
                    .clamp(0.0, 1.0);
            }
            // Hunger weakens it, whatever the water is like
            let strength = (snail.condition - STARVED) / (WEAK - STARVED);
            snail.health = snail.health.min(strength.clamp(harm::HUNGRY, 1.0));
        }
        self.bury_dead_snails(baked, day, dt_days);
        self.breed_snails(baked, light_mult, day, dt_days);

        // ------------------------------------------------------------------
        // 4. Sand-Bed Meiofauna Dynamics & Jaubert Bioturbation Coupling
        // ------------------------------------------------------------------
        let n_layers = sand_chem.dims.total_layers();
        let n_sand = sand_chem.dims.len();
        let dy_sand = bed.layer_m(sand_chem.dims.n_sand_layers);
        let top_k = n_layers - 1;
        let sub_k = n_layers.saturating_sub(3);

        // Mucus on the sand turns into dissolved matter within a day. The small animals eat it as it
        // comes, so it counts as the store of waste that would yield as much food a day.
        let open_sand: f32 = baked
            .sand_open_fraction
            .iter()
            .filter(|&&o| o > OPEN_SAND_FRAC)
            .sum();
        let mucus_c = if open_sand > 0.0 {
            self.mucus_c_mol * (1.0 - (-MUCUS_DECAY_PER_DAY * dt_days).exp()) as f64
        } else {
            0.0
        };
        self.mucus_c_mol -= mucus_c;
        let mucus_c = mucus_c as f32 / open_sand.max(1e-6);
        let as_waste_g = 1.0 / (dp.mol_c_per_g * dt_days * WASTE_DECAY_PER_DAY);

        for iz in 0..self.nz {
            for ix in 0..self.nx {
                let col = idx_2d(ix, iz, self.nx);
                let open = baked.sand_open_fraction[col];
                if open <= OPEN_SAND_FRAC {
                    self.infauna_density[col] *= (-infauna::BURIED_PER_DAY * dt_days).exp();
                } else {
                    let s_top = idx_sand(ix, sub_k, iz, self.nx, self.nz);
                    // Worms breathe the tank water that they pump down their burrows
                    let o2_mg_l = if col_sand_cnt[col] > 0 {
                        col_sand_o2[col] / col_sand_cnt[col] as f32 * molar_mass::O2
                    } else {
                        sand_chem.conc[SP_O2 * n_sand + s_top] * molar_mass::O2
                    };
                    let h2s_mg_l = sand_chem.conc[SP_H2S * n_sand + s_top] * molar_mass::H2S;
                    let food = if col_sand_cnt[col] > 0 {
                        col_sand_food[col] / col_sand_cnt[col] as f32
                    } else {
                        infauna::FOOD_UNSEEN
                    };
                    // Waste in the sand feeds them as well
                    let area = sand_chem.dims.dx_horiz * sand_chem.dims.dx_horiz;
                    let buried: f32 = (1..n_layers)
                        .map(|k| sand_chem.buried_detritus_g[idx_sand(ix, k, iz, self.nx, self.nz)])
                        .sum();
                    let mucus_c = mucus_c * open;
                    for (cell, share) in burial_shares(sand_chem, bed, col) {
                        let water = sand_chem.layer_pore_volume(bed, 1);
                        sand_chem.conc[SP_DOC * n_sand + cell] += mucus_c * share / water;
                    }
                    let food = food + (buried + mucus_c * as_waste_g) / area;
                    // Meiofauna thrive in well-oxygenated coarse sand with organic food; die back if H2S rises!
                    let f_o2 = monod(o2_mg_l, infauna::HALF_O2_MG_L).clamp(0.0, 1.0);
                    let f_tox = 1.0 / (1.0 + (h2s_mg_l / infauna::HALF_H2S_MG_L).powi(2));
                    let [least, most] = infauna::GRAIN_LIMITS;
                    let f_grain = (bed.grain_diameter_mm / infauna::GRAIN_MM).clamp(least, most);
                    let f_food = (infauna::FOOD_LOW + food) / (infauna::FOOD_HIGH + food);
                    let target_inf =
                        (open * f_o2 * f_tox * f_grain * f_food).clamp(infauna::LEAST, 1.0);
                    // They multiply up to what the sand can feed, from the few that drift over
                    // from the rock (rates assumed)
                    let cur = self.infauna_density[col].max(INFAUNA_DRIFTING);
                    let gained = if cur < target_inf {
                        INFAUNA_GROWTH_PER_DAY * cur * (1.0 - cur / target_inf)
                    } else {
                        infauna::DECLINE_PER_DAY * (target_inf - cur)
                    };
                    self.infauna_density[col] = (cur + gained * dt_days).clamp(0.0, 1.0);
                }

                sand_chem.carry_by_worms(bed, col, self.infauna_density[col], dt_days);

                // Worms pump tank water down their burrows, most of it near the surface
                let depth = |k: usize| ((top_k - k) as f32 + 0.5) * dy_sand;
                let reach = |k: usize| (-depth(k) / WORM_PUMPING_DEPTH_M).exp();
                let all: f32 = (1..n_layers).map(reach).sum();
                let area = sand_chem.dims.dx_horiz * sand_chem.dims.dx_horiz;
                let pumped =
                    WORM_PUMPING_M_PER_DAY * self.infauna_density[col] * area / SECONDS_PER_DAY;
                sand_chem.burrow_flow.resize(n_sand, 0.0);
                for k in 1..n_layers {
                    let i = idx_sand(ix, k, iz, self.nx, self.nz);
                    sand_chem.burrow_flow[i] = if open > OPEN_SAND_FRAC && !sand_chem.rock[i] {
                        pumped * reach(k) / all
                    } else {
                        0.0
                    };
                }

                // Write coupled bioturbation diffusivity into Phase 2 Jaubert SandBedChemState!
                let inf = self.infauna_density[col];
                let stir = self.snail_stir[col];
                // Snails are too large for the screen in the sand
                let snails_reach = bed.screen_y().map_or(f32::MAX, |y| {
                    bed.plenum_height_m + bed.sand_mean_depth_m - y
                });
                for k in 0..n_layers {
                    let depth_below_top = if k == 0 {
                        bed.sand_mean_depth_m + 0.5 * bed.plenum_height_m
                    } else {
                        ((top_k - k) as f32 + 0.5) * dy_sand
                    };
                    let sidx = idx_sand(ix, k, iz, self.nx, self.nz);
                    sand_chem.bioturbation_diff[sidx] = bioturbation_diffusivity_m2_s(
                        inf,
                        depth_below_top,
                        if depth_below_top < snails_reach {
                            stir
                        } else {
                            0.0
                        },
                    );
                }
            }
        }
    }

    pub fn telemetry(
        &self,
        baked: &BakedAquascape,
        sand_chem: &SandBedChemState,
    ) -> EcologyTelemetry {
        let n = self.n_patches;
        let mut bio_area = 0.0_f64;
        let mut det_sum = 0.0_f64;
        let mut diat_sum = 0.0_f64;
        let mut turf_sum = 0.0_f64;
        let mut cyano_sum = 0.0_f64;
        let mut pod_sum = 0.0_f64;
        let mut hair_sum = 0.0_f64;

        for i in 0..n {
            let mat = PatchMaterial::from_u8(baked.patches.material[i]);
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                let a = baked.patches.area_m2[i] as f64;
                bio_area += a;
                det_sum += self.detritus_g_m2[i] as f64 * a;
                diat_sum += self.algae_cover[ALGAE_DIATOM * n + i] as f64 * a;
                turf_sum += self.algae_cover[ALGAE_TURF * n + i] as f64 * a;
                cyano_sum += self.algae_cover[ALGAE_CYANO * n + i] as f64 * a;
                pod_sum += self.pods_density[i] as f64 * a;
                hair_sum += self.hair_g_m2[i] as f64 * a;
            }
        }
        let ba = bio_area.max(1e-6);

        let mut inf_sum = 0.0_f64;
        let mut open_cols = 0usize;
        for (col, &open) in baked.sand_open_fraction.iter().enumerate() {
            if open > SEEDED_SAND_FRAC {
                inf_sum += self.infauna_density[col] as f64;
                open_cols += 1;
            }
        }

        // Mean upper-sand bioturbation diffusivity (top 3 layers, in 10^-9 m^2/s)
        let n_layers = sand_chem.dims.total_layers();
        let mut bio_d_sum = 0.0_f64;
        let mut bio_d_cnt = 0usize;
        for k in n_layers.saturating_sub(3)..n_layers {
            for iz in 0..self.nz {
                for ix in 0..self.nx {
                    let sidx = idx_sand(ix, k, iz, self.nx, self.nz);
                    bio_d_sum += sand_chem.bioturbation_diff[sidx] as f64;
                    bio_d_cnt += 1;
                }
            }
        }

        let snails_alive = SnailSpecies::ALL.map(|s| self.snail_count(s));
        let health_sum: f32 = self.snails.iter().map(|s| s.health).sum();
        let total_snails = self.snails.len();
        let snail_condition = SnailSpecies::ALL.map(|species| {
            let of_kind = self.snails.iter().filter(|s| s.species == species);
            of_kind.map(|s| s.condition).sum::<f32>() / self.snail_count(species).max(1) as f32
        });

        EcologyTelemetry {
            daily_feed_grams: 0.0, // Filled in by ReefWorld::telemetry_from_thermal
            suspended_detritus_mg: (self.suspended_detritus_g + self.drifting_waste_g) * 1000.0,
            mean_detritus_g_m2: (det_sum / ba) as f32,
            silicate_umol_l: self.silicate_umol_l,
            diatom_cover_pct: (diat_sum / ba * 100.0) as f32,
            turf_cover_pct: (turf_sum / ba * 100.0) as f32,
            hair_algae_g_m2: (hair_sum / ba) as f32,
            cyano_cover_pct: (cyano_sum / ba * 100.0) as f32,
            mean_pods_density: (pod_sum / ba) as f32,
            mean_infauna_density: if open_cols > 0 {
                (inf_sum / open_cols as f64) as f32
            } else {
                0.0
            },
            mean_bioturbation_e9: if bio_d_cnt > 0 {
                (bio_d_sum / bio_d_cnt as f64 * 1e9) as f32
            } else {
                0.0
            },
            snails_alive,
            snail_condition,
            snails_born: self.life.born,
            snails_died: self.life.died,
            mean_snail_health: if total_snails > 0 {
                health_sum / total_snails as f32
            } else {
                1.0
            },
        }
    }
}

/// Share of the nitrogen algae take up as ammonium, which they prefer to nitrate.
pub(crate) fn ammonium_share(tan: f32, no3: f32) -> f32 {
    let tan = AMMONIUM_PREFERENCE * tan.max(0.0);
    tan / (tan + no3.max(0.0)).max(1e-9)
}

/// Leave feces or carrion on patch `i`: pellets of ordinary detritus as far as the composition
/// allows; the tough rest rots with the leaves that the macroalga sheds.
pub(crate) fn leave_waste(
    ecology: &mut EcologyState,
    macroalga: &mut MacroalgaState,
    baked: &BakedAquascape,
    i: usize,
    m: Cnp,
) {
    let pellets_g = split_waste(ecology, macroalga, baked, i, m);
    ecology.detritus_g_m2[i] += pellets_g / baked.patches.area_m2[i].max(1e-6);
}

/// Let algae wiped off the glass above patch `i` drift off as a fine powder; the tough part sinks.
pub(crate) fn cloud_water(
    ecology: &mut EcologyState,
    macroalga: &mut MacroalgaState,
    baked: &BakedAquascape,
    i: usize,
    m: Cnp,
) {
    ecology.drifting_waste_g += split_waste(ecology, macroalga, baked, i, m);
}

/// Let the feces of a swimmer fall on patch `i`: the fine part drifts off, and so do pellets that the
/// current there does not let settle.
pub(crate) fn drop_waste(
    ecology: &mut EcologyState,
    macroalga: &mut MacroalgaState,
    baked: &BakedAquascape,
    flow: &FlowFieldCache,
    i: usize,
    m: Cnp,
) {
    let grams = split_waste(ecology, macroalga, baked, i, m);
    let p = &baked.patches;
    let calm = detritus_settling_factor(
        p.norm_y[i],
        flow.patch_wall_shear_pa[i],
        ecology.detritus_params.tau_deposit_pa,
    );
    let settles = grams * (1.0 - FINE_WASTE) * calm.clamp(0.0, 1.0);
    ecology.detritus_g_m2[i] += settles / p.area_m2[i].max(1e-6);
    ecology.drifting_waste_g += grams - settles;
}

/// The part of `m` that is ordinary detritus (g); the tough rest is left on patch `i`.
pub(crate) fn split_waste(
    ecology: &EcologyState,
    macroalga: &mut MacroalgaState,
    baked: &BakedAquascape,
    i: usize,
    m: Cnp,
) -> f32 {
    let per_g = Cnp::per_gram(&ecology.detritus_params);
    let pellets_g = (m.c / per_g.c)
        .min(m.n / per_g.n)
        .min(m.p / per_g.p)
        .max(0.0);
    let mut rest = m;
    rest.add(per_g.scaled(-pellets_g));
    macroalga.add_litter(rest, baked.patches.bulk_cell_idx[i]);
    pellets_g as f32
}

/// Where a hermit crab can climb: all the rock out of the sand, corners and undersides included, and
/// the sand, but not the glass.
fn hermit_ground(baked: &BakedAquascape) -> Vec<bool> {
    let p = &baked.patches;
    let tank = &baked.field.tank;
    let inside = |at: f32, end: f32| at > room::GLASS_M && at < end - room::GLASS_M;
    (0..p.len())
        .map(|i| match PatchMaterial::from_u8(p.material[i]) {
            PatchMaterial::LiveRock => {
                p.pos_y[i] > baked.field.sand_height(p.pos_x[i], p.pos_z[i])
                    && p.pos_y[i] < tank.water_surface_y - room::SURFACE_M
            }
            PatchMaterial::SandTop => {
                inside(p.pos_x[i], tank.length_x) && inside(p.pos_z[i], tank.depth_z)
            }
            _ => false,
        })
        .collect()
}

/// Let `scent` spread over the `open` patches: each smells of its strongest neighbour, times `decay`
/// per patch, up to `SMELL_PASSES` patches away.
fn spread_scent(
    scent: &mut Vec<f32>,
    open: impl Fn(usize) -> bool,
    baked: &BakedAquascape,
    decay: f32,
) {
    let open: Vec<bool> = (0..scent.len()).map(open).collect();
    let mut next = scent.clone();
    for _ in 0..SMELL_PASSES {
        let mut changed = false;
        for i in (0..scent.len()).filter(|&i| open[i]) {
            let mut best = scent[i];
            for &nb in baked.patches.neighbors(i) {
                if open[nb as usize] {
                    best = best.max(scent[nb as usize] * decay);
                }
            }
            changed |= best != scent[i];
            next[i] = best;
        }
        std::mem::swap(scent, &mut next);
        if !changed {
            break;
        }
    }
}

/// Geodesic olfactory chemotaxis + smooth forward momentum + personal-space CSR neighbor selection.
#[allow(clippy::too_many_arguments)]
fn pick_next_snail_patch(
    snail_id: u32,
    species: SnailSpecies,
    curr: usize,
    last: usize,
    heading: [f32; 3],
    rng: &mut u32,
    baked: &BakedAquascape,
    policy: GlassAlgaePolicy,
    walk_mask: &[bool],
    scent: &[f32],
    other_snails: &[([f32; 3], u32)],
) -> usize {
    let mut best_idx = curr;
    let mut best_score = f32::NEG_INFINITY;
    let mut fallback = curr;

    let patches = &baked.patches;
    let cx = patches.pos_x[curr];
    let cy = patches.pos_y[curr];
    let cz = patches.pos_z[curr];

    for &nb in patches.neighbors(curr) {
        let nb_i = nb as usize;
        let mat = PatchMaterial::from_u8(patches.material[nb_i]);
        let mat_ok = match species {
            _ if species.on_sand() => mat == PatchMaterial::SandTop,
            _ if species.on_legs() => walk_mask[nb_i],
            _ => EcologyState::is_trochus_material_allowed(mat, policy),
        };
        if !mat_ok {
            continue;
        }
        // Strongly enforce open-surface walkability (keep snails out from underneath rocks!)
        if !walk_mask[nb_i] {
            // Only allow stepping onto a non-walkable patch as emergency escape if curr itself isn't walkable
            if walk_mask[curr] {
                continue;
            }
        }
        fallback = nb_i;

        *rng = hash_u32(rng.wrapping_add(0x9e37_79b9) ^ (nb_i as u32));
        let jitter = unit_16(*rng);

        // 1. Geodesic olfactory scent gradient (dominates foraging within ~18 cm!)
        let food_scent = scent[nb_i] * wander::SMELL;

        // 2. Smooth forward momentum so snails glide gracefully instead of dithering
        let dx = patches.pos_x[nb_i] - cx;
        let dy = patches.pos_y[nb_i] - cy;
        let dz = patches.pos_z[nb_i] - cz;
        let dlen = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-5);
        let align = (dx * heading[0] + dy * heading[1] + dz * heading[2]) / dlen;
        let momentum = align * wander::STRAIGHT;

        // 3. Soft personal-space repulsion so multiple snails fan out across separate algae patches
        // They put up with company at a feast, such as a sheet of nori
        let feast = !species.on_sand() && scent[nb_i] > wander::FEAST;
        let elbow_room = if feast {
            wander::CROWD_AT_FEAST
        } else {
            wander::CROWD
        };
        let mut crowd_pen = 0.0_f32;
        for &(op, oid) in other_snails {
            if oid == snail_id {
                continue;
            }
            let rx = patches.pos_x[nb_i] - op[0];
            let ry = patches.pos_y[nb_i] - op[1];
            let rz = patches.pos_z[nb_i] - op[2];
            let dist2 = rx * rx + ry * ry + rz * rz;
            if dist2 < wander::CROWD_M2 {
                crowd_pen -= (1.0 - (dist2 / wander::CROWD_M2)) * elbow_room;
            }
        }

        // 4. Habitat preference for Trochus: favor exposed rock faces & glass walls over bare sand
        let exposed_bias = if !species.on_sand() {
            match mat {
                PatchMaterial::LiveRock if species.nocturnal() => wander::ROCK_AT_NIGHT,
                PatchMaterial::LiveRock => {
                    patches.norm_y[nb_i].clamp(wander::LEAST_UP, 1.0) * wander::ROCK_FACING_UP
                }
                PatchMaterial::SandTop => wander::SAND,
                _ => wander::GLASS,
            }
        } else {
            0.0
        };

        let backtrack_pen = if nb_i == last { wander::BACK } else { 0.0 };
        let score = food_scent
            + momentum
            + crowd_pen
            + exposed_bias
            + wander::CHANCE * jitter
            + backtrack_pen;
        if score > best_score {
            best_score = score;
            best_idx = nb_i;
        }
    }

    if best_idx == curr {
        fallback
    } else {
        best_idx
    }
}

#[inline]
fn tangent_from_normal(n: [f32; 3], seed: u32) -> [f32; 3] {
    let ang = unit_16(seed) * std::f32::consts::TAU;
    let ref_v = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    // u = normalize(cross(ref_v, n))
    let ux = ref_v[1] * n[2] - ref_v[2] * n[1];
    let uy = ref_v[2] * n[0] - ref_v[0] * n[2];
    let uz = ref_v[0] * n[1] - ref_v[1] * n[0];
    let ulen = (ux * ux + uy * uy + uz * uz).sqrt().max(1e-5);
    let u = [ux / ulen, uy / ulen, uz / ulen];
    // v = cross(n, u)
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    let ca = ang.cos();
    let sa = ang.sin();
    [
        u[0] * ca + v[0] * sa,
        u[1] * ca + v[1] * sa,
        u[2] * ca + v[2] * sa,
    ]
}

/// Patches each snail species can crawl on: `(trochus, cerith)`. Derived from the geometry only,
/// so it is recomputed when a checkpoint is loaded.
fn walkable_masks(baked: &BakedAquascape) -> (Vec<bool>, Vec<bool>) {
    let n = baked.patches.len();
    let mut trochus_walkable = vec![false; n];
    let mut cerith_walkable = vec![false; n];
    for i in 0..n {
        let mat = PatchMaterial::from_u8(baked.patches.material[i]);
        let px = baked.patches.pos_x[i];
        let py = baked.patches.pos_y[i];
        let pz = baked.patches.pos_z[i];
        let ny = baked.patches.norm_y[i];
        let ys = baked.field.sand_height(px, pz);
        let water_top = baked.field.tank.water_surface_y;
        // Trochus can graze exposed live rock, cross open coral sand, and scale natural glass panes!
        match mat {
            PatchMaterial::LiveRock => {
                // Trochus graze any rock face they can fit against, overhangs and shaded
                // caves included (they feed mostly at night): require room for the shell
                // (~1.5 cm) off the surface, clear of other rock and of the sand.
                let nrm = [
                    baked.patches.norm_x[i],
                    baked.patches.norm_y[i],
                    baked.patches.norm_z[i],
                ];
                let q = [
                    px + nrm[0] * room::CLIMBER_OUT_M,
                    py + nrm[1] * room::CLIMBER_OUT_M,
                    pz + nrm[2] * room::CLIMBER_OUT_M,
                ];
                let fits = baked.field.eval_rock_sdf(q) > room::CLIMBER_CLEAR_M
                    && q[1] > baked.field.sand_height(q[0], q[2]) + room::CLIMBER_CLEAR_M;
                trochus_walkable[i] =
                    fits && py > ys + room::CLIMBER_ABOVE_SAND_M && ny > room::LOWEST_NORMAL;
            }
            PatchMaterial::SandTop => {
                let clear =
                    |[up, off]: [f32; 2]| baked.field.eval_rock_sdf([px, py + up, pz]) > off;
                let from_glass = |far: f32| {
                    px > far
                        && px < baked.field.tank.length_x - far
                        && pz > far
                        && pz < baked.field.tank.depth_z - far
                };
                trochus_walkable[i] = clear(room::CLIMBER_OVER_SAND_M) && from_glass(room::GLASS_M);
                // Sand snails crawl right up to the glass (patch centres sit 1 cm from it)
                cerith_walkable[i] =
                    clear(room::DIGGER_OVER_SAND_M) && from_glass(room::DIGGER_GLASS_M);
            }
            PatchMaterial::GlassBack
            | PatchMaterial::GlassFront
            | PatchMaterial::GlassLeft
            | PatchMaterial::GlassRight => {
                trochus_walkable[i] = py > ys + room::GLASS_M && py < water_top - room::SURFACE_M;
            }
        }
    }
    (trochus_walkable, cerith_walkable)
}
