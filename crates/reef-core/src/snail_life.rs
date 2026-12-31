//! What a grazing snail lives on: tissue built from what it eats and burnt to stay alive, a shell
//! that takes lime from the water, eggs, and death by hunger. Moving and grazing are in
//! [`crate::ecology`]; this module holds the species sheets ([`SnailTraits`]) and the budgets.
//!
//! A snail's **condition** is its soft tissue relative to a well-fed one with the same shell. It
//! eats, absorbs part of it, and respires the rest of its needs from tissue. Above 1 it grows and
//! lays down eggs, below [`WEAK`] it crawls and grazes less, and at [`STARVED`] it dies. All it is
//! made of comes from and returns to the tank: faeces and dead bodies are detritus, respiration
//! gives back carbon, nitrogen and phosphorus.
//!
//! Ceriths (*Cerithium*) lay egg masses that hatch as crawling snails, so they breed in a tank
//! without plankton (Cannon 1975, *C. moniliferum*). *Stomatella* spawn into the water, and larvae
//! that live on yolk settle within days; so do the tiny *Collonista* of live rock, on any night. Dove snails (*Columbella*) glue a few clear capsules to
//! rock and glass from which crawling young come out, and breed faster than all others. *Trochus*
//! and *Nassarius* are not bred here: the larvae of *Nassarius* feed in the plankton for weeks.
//!
//! *Nassarius* lie buried in the sand and live on [`Morsel`]s: pieces of food that sink to the
//! bottom, and dead snails.
//!
//! Hermit crabs (small Diogenidae: *Clibanarius*, *Calcinus*) are kept here as well: they carry a snail's
//! shell, walk on rock and sand, pluck algae with their claws and pick up leftovers. They do not
//! make shell: a growing one moves into a larger empty one, taken to be at hand. Their larvae do
//! not survive in a tank.
//!
//! The emerald crab (*Mithraculus sculptus*) and a brittle star (*Ophiocoma echinata*) live the same way: they
//! hide under the rock by day and come out at night, the crab to pluck algae and pick up leftovers, the star
//! to sweep up waste, comb crumbs from the water and gather leftovers. The crab grows only when it molts
//! ([`Molting`]); the brittle star's skeleton grows along with it. Neither breeds in a tank, nor do *Astraea* and
//! *Turbo*, whose larvae drift for days.

use crate::hair_algae::detritus_per_g;
use reef_kernels::chem::{SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::{DetritusParams, ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::rates::{monod, warmth_rate};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, HOURS_PER_DAY};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::ecology::{ammonium_share, EcologyState, SnailAgent, SnailSpecies, FILM_G_M2};
use crate::random::{unit_16, unit_24};

/// The thin film of bacteria and single-celled algae on every hard surface, coralline crust
/// included, is what rock grazers live on where no turf is left. It is too thin to be seen or to
/// shade anything, but grows back fast: up to two or three doublings a day in full light. In the shade its
/// bacteria live on what the seaweed and corals leak. Full film (`g/m^2` dry), what sits in pits
/// out of reach, growth on light and on dissolved organic carbon, losses to its own upkeep and
/// tiny grazers, and the light (PAR), nitrogen and organic carbon (`mol/m^3`) that half satisfy it.
const FILM_FULL_G_M2: f32 = 1.2;
pub const FILM_PITS_G_M2: f32 = 0.06;
const FILM_START_G_M2: f32 = 0.2;
const FILM_GROWTH_PER_DAY: f32 = 2.0;
const FILM_GROWTH_ON_DOC_PER_DAY: f32 = 0.3;
/// Share of the organic carbon taken up that becomes film; the rest is respired.
const FILM_DOC_YIELD: f32 = 0.3;
const FILM_LOSS_PER_DAY: f32 = 0.06;
const FILM_HALF_PAR: f32 = 30.0;
const FILM_HALF_N: f32 = 0.0005;
/// High, so that the film only lives on organic carbon where there is plenty: in a young tank the
/// sand needs what little there is to turn nitrate into gas.
const FILM_HALF_DOC: f32 = 1.0;

/// Algae between the uppermost grains of the sand (microphytobenthos). Most oxygen they make in an
/// hour of strong light (`mol/m^2`, coarse sand: Billerbeck et al. 2006), the light that half
/// satisfies them, the share they breathe at once, the biomass that catches half the light and the
/// most the sand holds (`g/m^2` dry), and what they burn and what dies per day.
const SAND_ALGAE_O2_PER_HOUR: f32 = 4.24e-3;
const SAND_ALGAE_HALF_PAR: f32 = 100.0;
const SAND_ALGAE_BREATH: f32 = 0.3;
const SAND_ALGAE_HALF_G_M2: f32 = 1.0;
const SAND_ALGAE_FULL_G_M2: f32 = 10.0;
const SAND_ALGAE_UPKEEP_PER_DAY: f32 = 0.04;
const SAND_ALGAE_DEATHS_PER_DAY: f32 = 0.06;
pub(crate) const SAND_ALGAE_SETTLED_G_M2: f32 = 3.0;

/// Condition below which a snail gets weaker, and at which it dies. Starved snails live off
/// their own tissue and lose more than half of it first.
pub const WEAK: f32 = 0.7;
pub const STARVED: f32 = 0.4;
/// Condition a snail that has nothing left to grow stops eating at.
const FULL: f32 = 1.25;
/// Share of its ration a full grazer still takes.
const GRAZES_WHEN_FULL: f32 = 0.3;
/// Snails of one kind that can be put in; how many live there later depends on their food alone. Of dove
/// snails and the tiny *Collonista* more fit: 240 of the latter weigh as much as three Trochus.
pub const MAX_SNAILS: usize = 60;
pub const MAX_TINY_SNAILS: usize = 240;
/// How high above the sand a snail that comes from there sticks its eggs.
const LAYING_HEIGHT_M: f32 = 0.02;
/// Moon cycle (days). The tank starts at new moon.
const MOON_DAYS: f64 = 29.53;
/// Share of the food put in that sinks as pieces a *Nassarius* can find, in how many pieces, the
/// hour of the daily feeding, and how fast pieces fall apart into crumbs. Assumed.
const PIECES_SHARE: f32 = 0.4;
const PIECES: usize = 8;
pub(crate) const FEEDING_HOUR: f32 = 18.0;
/// Water over the middle of the nori (m).
const NORI_DEPTH_M: f32 = 0.05;
const CRUMBLING_PER_DAY: f32 = 2.0;
/// How close (m) to its food a *Nassarius* crawls, the reach of its proboscis when others are in
/// the way, and the room it leaves them.
const MEAL_M: f32 = 0.014;
const PROBOSCIS_M: f32 = 0.032;
const ELBOW_M: f32 = 0.018;
/// Weakest smell of food that brings a buried *Nassarius* out; a piece itself has 1.
const FAINTEST_SMELL: f32 = 0.012;
/// What is left of the smell where a piece has just been eaten up.
const SMELL_LINGERS: f32 = 0.35;
/// Pieces smaller than this fall apart (g).
const LEAST_PIECE_G: f32 = 1e-5;

/// A *Nassarius* comes out for a meal below the first condition, or the second once it is out, and at
/// night without a smell below the third (assumed).
const COMES_OUT_BELOW: f32 = 1.1;
const STAYS_OUT_BELOW: f32 = 1.2;
const SEARCHES_BELOW: f32 = 0.9;
/// Upkeep per mass goes with this power of the length: mass to the power -1/4, as in most animals. Down
/// to the smallest size.
const PACE_EXP: f32 = -0.75;
const LEAST_SCALE: f32 = 0.05;
/// How far below `FULL` a snail is as hungry as it gets.
const HUNGRY_WITHIN: f32 = 0.15;
/// Upkeep of a snail about to starve, relative to a well-fed one, and what food adds (assumed).
const THRIFTY: f32 = 0.4;
const NOT_THRIFTY: f32 = 0.6;
/// No shell is laid down below this alkalinity (meq/L), and it is at full speed this far above it
/// (assumed).
const LEAST_SHELL_TA: f32 = 0.8;
const SHELL_TA_RANGE: f32 = 0.7;
/// Health below which a snail is dead.
const DEAD_HEALTH: f32 = 0.05;

/// Least film a patch grows back from (`g/m^2`), and its molar N:P (Redfield).
const FILM_SEED_G_M2: f32 = 0.01;
const FILM_N_TO_P: f32 = 16.0;
/// Animals in the sand from which it counts as settled, with its algae.
const SETTLED_INFAUNA: f32 = 0.1;

/// Snails spawn when the lamp gives less than this share of its full light, and the moon is full for so
/// many days before and after the middle of its cycle.
const SPAWNING_DARK: f32 = 0.02;
const FULL_MOON_DAYS: f64 = 1.5;
/// Condition a parent needs, and how much of its clutch has to be ripe.
const FIT_TO_BREED: f32 = 0.9;
const RIPE: f32 = 0.95;
/// Most steeply overhanging place for eggs (y of its normal).
const LAYING_OVERHANG: f32 = -0.3;
/// Food (`g/m^2`) at which half of the young make it (assumed). Those that crawl out of eggs start
/// within the square root of this from them (`m^2`), or else on one of the nearest patches.
const YOUNG_HALF_FOOD_G_M2: f32 = 0.10;
const NURSERY_M2: f32 = 0.0025;
const NURSERY_PATCHES: usize = 20;
/// How far to the front the nori hangs, relative to the depth of the tank.
const NORI_FORWARD: f32 = 0.65;

/// How a species multiplies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Breeding {
    /// Not in a tank.
    None,
    /// The female lays egg masses after mating, on the glass or rock next to her.
    EggMasses,
    /// All ripe animals shed eggs and sperm into the water in the nights around the full moon.
    Spawning,
    /// The same on any night.
    SpawningAnyNight,
}

/// Everything that tells one snail species from another. Sizes belong to a snail of scale 1;
/// tissue, shell and eggs go with the cube of the scale, grazed area with its square.
#[derive(Clone, Copy, Debug)]
pub struct SnailTraits {
    pub name: &'static str,
    /// Shell length (m) at scale 1, and the largest scale it grows to.
    pub length_m: f32,
    pub max_scale: f32,
    /// Dry soft tissue and shell (g).
    pub tissue_g: f32,
    pub shell_g: f32,
    /// Share of its tissue burnt per day when well fed at 25.5 C, and the most it can eat.
    pub upkeep_per_day: f32,
    pub ration_per_day: f32,
    /// Share of the food absorbed; the rest leaves as faeces.
    pub absorbed: f32,
    /// Ground grazed per day (m^2), and how well it takes up diatoms, turf, cyanobacteria,
    /// detritus, the film on hard surfaces and hair algae while passing.
    pub graze_m2_per_day: f32,
    pub bite: [f32; 6],
    /// Crawling speed relative to a Trochus, and surface patches passed in ten minutes of grazing: at least so
    /// many, more if the ground it clears takes more.
    pub speed: f32,
    pub strides: usize,
    /// Fastest growth of the shell (m/day).
    pub growth_m_per_day: f32,
    pub breeding: Breeding,
    /// Scale at which it can breed, and the share of its tissue one clutch takes.
    pub mature_scale: f32,
    pub clutch: f32,
    /// Days between two clutches, until the eggs hatch, and from laying until the young are big
    /// enough to follow.
    pub rest_days: f32,
    pub hatching_days: f32,
    pub nursery_days: f32,
    /// Young that live that long per clutch where there is plenty to eat, and their scale then.
    pub young: f32,
    pub young_scale: f32,
    /// How long a full-grown one lives on average (days); none where unknown, and it does not die of age.
    pub lives_days: Option<f32>,
    /// Water (L/h) that one of scale 1 combs for crumbs while it is out.
    pub combs_l_per_h: f32,
    pub molts: Option<Molting>,
}

/// How a crab sheds its shell. It grows into the new one with the tissue it has saved up, and stays hidden
/// while that is soft.
#[derive(Clone, Copy, Debug)]
pub struct Molting {
    /// Days from one molt to the next at scale 1, longer in proportion for larger ones.
    pub every_days: f32,
    /// Share of its tissue that goes with the old shell.
    pub shed: f32,
}

/// Days until a new crab shell is hard enough to go out in, and in which it takes up all but exp(-1) of its
/// lime (assumed, as in [`crate::shrimp`]). Below the condition it puts the molt off.
const SOFT_DAYS: f32 = 1.0;
const HARDENING_DAYS: f32 = 0.7;
const FIT_TO_MOLT: f32 = 0.7;
/// A bought crab is this far on its way to the next molt: the least, and what chance adds.
const BOUGHT_MOLT: [f32; 2] = [0.2, 0.6];

const TROCHUS: SnailTraits = SnailTraits {
    name: "Trochus",
    length_m: 0.019,
    max_scale: 1.5,
    tissue_g: 0.12,
    shell_g: 1.5,
    upkeep_per_day: 0.02,
    ration_per_day: 0.24,
    absorbed: 0.5,
    graze_m2_per_day: 0.035,
    bite: [1.40, 1.25, 0.25, 0.35, 1.0, 1.25],
    speed: 1.0,
    strides: 1,
    // 2.3 to 2.6 mm a month in young Trochus niloticus on a reef flat
    growth_m_per_day: 0.0025 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: Some(3.0 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const CERITH: SnailTraits = SnailTraits {
    name: "Cerith",
    length_m: 0.024,
    max_scale: 1.25,
    tissue_g: 0.05,
    shell_g: 1.0,
    upkeep_per_day: 0.02,
    ration_per_day: 0.24,
    absorbed: 0.5,
    graze_m2_per_day: 0.020,
    bite: [1.45, 0.0, 0.75, 0.90, 0.0, 0.75],
    speed: 1.15,
    strides: 1,
    growth_m_per_day: 0.0020 / 30.0,
    // Cerithium moniliferum: 1500 to 2000 eggs of about 0.2 mm in a clump, crawling young after
    // 16 days, a hidden life at a fraction of a millimetre for months
    breeding: Breeding::EggMasses,
    mature_scale: 0.5,
    clutch: 0.04,
    rest_days: 30.0,
    hatching_days: 16.0,
    nursery_days: 75.0,
    young: 1.5,
    young_scale: 0.17,
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const STOMATELLA: SnailTraits = SnailTraits {
    name: "Stomatella",
    // Shells of S. varia are 6 to 17 mm long; the animal reaches 25 mm
    length_m: 0.014,
    max_scale: 1.25,
    tissue_g: 0.10,
    // A thin ear of a shell, smaller than the animal
    shell_g: 0.15,
    upkeep_per_day: 0.02,
    // It has only the night to eat in
    ration_per_day: 0.19,
    absorbed: 0.5,
    graze_m2_per_day: 0.080,
    bite: [1.40, 0.90, 0.60, 0.50, 1.0, 0.90],
    // Quick for a snail: it has to get to its food and back in one night
    speed: 1.5,
    strides: 3,
    growth_m_per_day: 0.0021 / 30.0,
    breeding: Breeding::Spawning,
    mature_scale: 0.5,
    clutch: 0.08,
    rest_days: 20.0,
    hatching_days: 0.0,
    nursery_days: 30.0,
    young: 3.0,
    young_scale: 0.20,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: None,
};

const COLUMBELLA: SnailTraits = SnailTraits {
    name: "Dove snail",
    length_m: 0.013,
    max_scale: 1.15,
    tissue_g: 0.02,
    shell_g: 0.35,
    upkeep_per_day: 0.02,
    ration_per_day: 0.10,
    absorbed: 0.5,
    graze_m2_per_day: 0.012,
    bite: [1.40, 0.60, 0.40, 0.40, 1.0, 0.60],
    speed: 0.9,
    strides: 1,
    growth_m_per_day: 0.0020 / 30.0,
    // Columbella mercatoria: domes 2 to 3 mm wide, of which 4 to 8 young crawl out after 33 days;
    // those of Euplica in aquaria hold 3 to 9 eggs. How often it lays and how many of the young
    // live on are assumed
    breeding: Breeding::EggMasses,
    mature_scale: 0.6,
    clutch: 0.05,
    rest_days: 10.0,
    hatching_days: 33.0,
    nursery_days: 45.0,
    young: 4.0,
    young_scale: 0.18,
    // One to two years, without a source for the family. Any day may be the last
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const NASSARIUS: SnailTraits = SnailTraits {
    name: "Nassarius",
    length_m: 0.021,
    max_scale: 1.15,
    tissue_g: 0.08,
    shell_g: 1.0,
    // It lies still most of its life, and gorges on what it finds
    upkeep_per_day: 0.012,
    ration_per_day: 3.0,
    absorbed: 0.7,
    graze_m2_per_day: 0.008,
    bite: [0.10, 0.0, 0.0, 0.60, 0.0, 0.0],
    speed: 1.6,
    strides: 10,
    growth_m_per_day: 0.0015 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

/// A hermit crab clears over four times as much turf as a dove snail (Altman-Kurosaki et al. 2018).
/// Its upkeep is that of a crustacean of 0.5 g fresh, as in [`crate::shrimp`]. Size, ration, armour and the time
/// between molts are assumed. A larger one finds an empty shell that fits.
const HERMIT_CRAB: SnailTraits = SnailTraits {
    name: "Hermit crab",
    // Of the shell it lives in
    length_m: 0.018,
    max_scale: 1.5,
    tissue_g: 0.10,
    // Lime in its armour; the hind part of the body is soft
    shell_g: 0.05,
    upkeep_per_day: 0.05,
    ration_per_day: 0.30,
    absorbed: 0.5,
    graze_m2_per_day: 0.050,
    bite: [0.50, 1.25, 0.25, 0.90, 0.40, 1.25],
    speed: 3.0,
    strides: 3,
    // Only when it molts
    growth_m_per_day: 0.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: Some(Molting {
        every_days: 45.0,
        shed: 0.06,
    }),
};

/// *Collonista*: up to 6 mm, many below 3 mm, eats films and diatoms at night, multiplies in tanks and
/// comes out of eggs and larvae that settle within days. Tissue goes with the cube of the length of a
/// Trochus; upkeep, ration and ground grazed are those of a Trochus for its mass (powers -1/4 and
/// 3/4). Growth and breeding are assumed.
const COLLONISTA: SnailTraits = SnailTraits {
    name: "Collonista",
    length_m: 0.0045,
    max_scale: 1.33,
    tissue_g: 0.0016,
    shell_g: 0.020,
    upkeep_per_day: 0.059,
    ration_per_day: 0.70,
    absorbed: 0.5,
    graze_m2_per_day: 0.0014,
    bite: [1.40, 0.60, 0.40, 0.40, 1.0, 0.30],
    speed: 0.4,
    strides: 1,
    growth_m_per_day: 0.0010 / 30.0,
    breeding: Breeding::SpawningAnyNight,
    mature_scale: 0.6,
    clutch: 0.10,
    rest_days: 20.0,
    hatching_days: 0.0,
    nursery_days: 30.0,
    young: 2.0,
    young_scale: 0.25,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: None,
};

/// *Mithraculus sculptus*. Sizes are lengths of the carapace, up to 4 cm. Fresh mass 0.45 g times the cube of
/// the length in cm (assumed for a broad, flat crab), a seventh of it dry flesh and another seventh lime
/// (assumed); upkeep that of a crustacean of that mass, as in [`crate::shrimp`]. It grazes for its mass as much as
/// the hermit crab, turf and hair algae first (it eats most seaweeds, Stachowicz & Hay 1996), and takes
/// pellets and flesh over algae when it can choose. Time between molts and speed are assumed.
const EMERALD_CRAB: SnailTraits = SnailTraits {
    name: "Emerald crab",
    length_m: 0.022,
    max_scale: 1.8,
    tissue_g: 0.67,
    shell_g: 0.67,
    upkeep_per_day: 0.05,
    // Twice that of a day's work, since it has only the night
    ration_per_day: 0.50,
    absorbed: 0.5,
    graze_m2_per_day: 0.42,
    bite: [0.40, 1.25, 0.25, 0.50, 0.30, 1.35],
    speed: 4.0,
    strides: 4,
    growth_m_per_day: 0.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: Some(Molting {
        every_days: 60.0,
        shed: 0.06,
    }),
};

/// *Ophiocoma echinata*. Sizes are widths of the disk, up to 32 mm. Tissue and breathing go by those of other
/// brittle stars for the width of the disk (19 ug C times mm^2.796; 0.6 nmol O2/h times mm^2.60 near 0 C, twice
/// as fast 10 C warmer), see `docs/sources/crab-star.md`. Skeleton 80% of the dry mass (assumed). Its food
/// is waste, algae, crumbs and leftovers; ground swept, water combed and growth are assumed.
const BRITTLE_STAR: SnailTraits = SnailTraits {
    name: "Brittle star",
    length_m: 0.018,
    max_scale: 1.78,
    tissue_g: 0.154,
    shell_g: 0.62,
    upkeep_per_day: 0.032,
    // It has only the night to eat in
    ration_per_day: 0.34,
    absorbed: 0.5,
    graze_m2_per_day: 0.120,
    bite: [0.30, 0.30, 0.10, 1.00, 0.20, 0.10],
    speed: 5.0,
    strides: 5,
    growth_m_per_day: 0.0004 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.3,
    molts: None,
};

/// *Ophiolepis superba*, up to 27 mm across the disk and 30 cm from tip to tip. It lives on waste and carrion. Not
/// known to comb the water, so it does not; for the rest that of the brittle star, whose tissue goes with the disk.
const SERPENT_STAR: SnailTraits = SnailTraits {
    name: "Serpent star",
    max_scale: 1.5,
    // More of a scavenger (assumed)
    bite: [0.20, 0.10, 0.10, 1.00, 0.20, 0.05],
    combs_l_per_h: 0.0,
    ..BRITTLE_STAR
};

/// *Lithopoma tectum*, up to 63 mm high in the wild, sold at 2 to 3 cm. Tissue goes with the cube of the length of
/// a Trochus; upkeep, ration and ground grazed are those of a Trochus for its mass (powers -1/4 and 3/4).
/// Growth is assumed.
const ASTRAEA: SnailTraits = SnailTraits {
    name: "Astraea",
    length_m: 0.024,
    max_scale: 2.6,
    tissue_g: 0.24,
    shell_g: 3.4,
    upkeep_per_day: 0.017,
    ration_per_day: 0.20,
    graze_m2_per_day: 0.059,
    bite: [1.40, 1.25, 0.30, 0.35, 1.0, 1.0],
    speed: 0.8,
    // Enough of the 4 mm patches for the ground it grazes
    strides: 4,
    growth_m_per_day: 0.0015 / 30.0,
    // 2 to 3 years, from an aquarium site without a source
    lives_days: Some(2.5 * DAYS_PER_YEAR),
    ..TROCHUS
};

/// *Turbo fluctuosus*, 25 to 86 mm, sold at 3 to 4 cm: scaled from a Trochus like *Astraea*. Growth is assumed.
const TURBO: SnailTraits = SnailTraits {
    name: "Turbo",
    length_m: 0.034,
    max_scale: 2.5,
    tissue_g: 0.69,
    shell_g: 9.0,
    upkeep_per_day: 0.013,
    ration_per_day: 0.155,
    graze_m2_per_day: 0.13,
    bite: [1.25, 1.40, 0.40, 0.35, 0.90, 1.60],
    speed: 1.3,
    strides: 8,
    growth_m_per_day: 0.0025 / 30.0,
    // 1 to 2 years, from an aquarium site without a source
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    ..TROCHUS
};

/// *Lithopoma phoebium*, up to 76 mm in the wild, sold at 13 to 25 mm. The spines are a quarter of its width; without
/// them it is as wide as a *Trochus*, so flesh, shell, upkeep and ground grazed are those of *Trochus* (estimated).
/// The rest is as in *Astraea*.
const STAR_SNAIL: SnailTraits = SnailTraits {
    name: "Spiny star snail",
    length_m: 0.025,
    max_scale: 3.0,
    // The shops say that it likes hair algae best (amount assumed)
    bite: [1.40, 1.25, 0.30, 0.35, 1.0, 1.25],
    speed: 0.8,
    growth_m_per_day: ASTRAEA.growth_m_per_day,
    lives_days: ASTRAEA.lives_days,
    ..TROCHUS
};

/// Number of snail species, crabs and the brittle star included.
pub const N_SNAILS: usize = SnailSpecies::ALL.len();

impl SnailSpecies {
    pub const ALL: [Self; 13] = [
        Self::Trochus,
        Self::Cerith,
        Self::Stomatella,
        Self::Columbella,
        Self::Nassarius,
        Self::HermitCrab,
        Self::Collonista,
        Self::Astraea,
        Self::Turbo,
        Self::EmeraldCrab,
        Self::BrittleStar,
        Self::SerpentStar,
        Self::StarSnail,
    ];

    /// Those that carry a shell, in the order of `reef_procgen::snail::SNAILS` and of the viewer's lists.
    pub const SHELLED: [Self; 10] = [
        Self::Trochus,
        Self::Cerith,
        Self::Stomatella,
        Self::Columbella,
        Self::Nassarius,
        Self::HermitCrab,
        Self::Collonista,
        Self::Astraea,
        Self::Turbo,
        Self::StarSnail,
    ];

    /// It looks for pieces of food and dead snails.
    pub fn scavenges(self) -> bool {
        matches!(self, Self::Nassarius) || self.on_legs()
    }

    /// It hides in the shade of the rock by day and grazes at night.
    pub fn nocturnal(self) -> bool {
        matches!(
            self,
            Self::Stomatella
                | Self::Collonista
                | Self::EmeraldCrab
                | Self::BrittleStar
                | Self::SerpentStar
        )
    }

    /// It walks on legs or arms: over all of the rock, undersides included, and the sand, but not up glass.
    pub fn on_legs(self) -> bool {
        matches!(
            self,
            Self::HermitCrab | Self::EmeraldCrab | Self::BrittleStar | Self::SerpentStar
        )
    }

    /// It crawls up the panes.
    pub fn climbs_glass(self) -> bool {
        !self.on_legs() && !self.on_sand()
    }

    /// It has no shell to crawl under, and is drawn with limbs of its own.
    pub fn is_bare(self) -> bool {
        matches!(
            self,
            Self::EmeraldCrab | Self::BrittleStar | Self::SerpentStar
        )
    }

    /// It lives on the sand and never climbs; the others live on rock and glass.
    pub fn on_sand(self) -> bool {
        matches!(self, Self::Cerith | Self::Nassarius)
    }

    pub fn traits(self) -> &'static SnailTraits {
        match self {
            Self::Trochus => &TROCHUS,
            Self::Cerith => &CERITH,
            Self::Stomatella => &STOMATELLA,
            Self::Columbella => &COLUMBELLA,
            Self::Nassarius => &NASSARIUS,
            Self::HermitCrab => &HERMIT_CRAB,
            Self::Collonista => &COLLONISTA,
            Self::EmeraldCrab => &EMERALD_CRAB,
            Self::BrittleStar => &BRITTLE_STAR,
            Self::SerpentStar => &SERPENT_STAR,
            Self::Astraea => &ASTRAEA,
            Self::Turbo => &TURBO,
            Self::StarSnail => &STAR_SNAIL,
        }
    }
}

impl SnailAgent {
    /// Dry tissue (g) of a well-fed snail with this shell.
    pub fn healthy_tissue_g(&self) -> f32 {
        self.species.traits().tissue_g * self.shell_scale.powi(3)
    }

    pub fn length_m(&self) -> f32 {
        self.species.traits().length_m * self.shell_scale
    }

    /// It has just molted, and hides until its new shell is hard.
    pub fn shell_is_soft(&self) -> bool {
        self.species.traits().molts.is_some() && self.rested_days < SOFT_DAYS
    }

    /// Days since its last molt that a bought one starts with; `chance` 0..1.
    pub(crate) fn bought_since_molt(&self, chance: f32) -> f32 {
        let molts = self.species.traits().molts;
        molts.map_or(0.0, |m| {
            (BOUGHT_MOLT[0] + BOUGHT_MOLT[1] * chance) * m.every_days * self.shell_scale
        })
    }

    fn mature(&self) -> bool {
        self.shell_scale >= self.species.traits().mature_scale
    }

    /// Every other snail of a kind is a female.
    fn female(&self) -> bool {
        self.id % 2 == 0
    }

    /// Whether a *Nassarius* that smells food of strength `smell` is up on the sand: it comes out
    /// for a meal, and at night when it is hungry.
    pub(crate) fn stays_up(&self, smell: f32, daylight: bool) -> bool {
        let filled = if self.emerged > 0.5 {
            STAYS_OUT_BELOW
        } else {
            COMES_OUT_BELOW
        };
        (smell > FAINTEST_SMELL && self.condition < filled)
            || (!daylight && self.condition < SEARCHES_BELOW)
    }

    /// Smaller animals burn and eat more for their mass.
    fn pace(&self) -> f32 {
        self.shell_scale.max(LEAST_SCALE).powf(PACE_EXP)
    }

    /// From 1 when it is hungry to 0 when it is full.
    fn hunger(&self) -> f32 {
        ((FULL - self.condition) / HUNGRY_WITHIN).clamp(0.0, 1.0)
    }

    /// The least a snail eats, as a share of its ration: grazers do not stop when they are full.
    fn least(&self) -> f32 {
        if self.species == SnailSpecies::Nassarius {
            0.0
        } else {
            GRAZES_WHEN_FULL
        }
    }

    /// Share of its food it absorbs; what a full snail has no use for passes through.
    pub(crate) fn absorbed(&self) -> f32 {
        let used = (self.hunger() / self.least().max(1e-6)).min(1.0);
        self.species.traits().absorbed * if self.least() > 0.0 { used } else { 1.0 }
    }

    /// The most it eats (g dry) in `dt_days`; less as it fills up.
    pub(crate) fn appetite_g(&self, dt_days: f32) -> f32 {
        let hunger = self.hunger().max(self.least());
        self.species.traits().ration_per_day
            * self.healthy_tissue_g()
            * self.pace()
            * hunger
            * dt_days
    }
}

/// Eggs or larvae on their way to becoming snails.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Brood {
    pub species: SnailSpecies,
    pub eggs_g: f32,
    pub patch: usize,
    pub days_left: f32,
}

impl Brood {
    /// Egg masses can be seen until the young crawl out of them.
    pub fn eggs_visible(&self) -> bool {
        let t = self.species.traits();
        t.breeding == Breeding::EggMasses && t.nursery_days - self.days_left < t.hatching_days
    }
}

/// A piece of food or a dead snail (g dry) on the sand.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Morsel {
    pub patch: usize,
    pub grams: f32,
}

/// The piece for which a *Nassarius* at `pos` stops crawling: one right in front of it, or one in
/// reach of its proboscis if another of the `snails` is in the way. If they `queue`, it also waits
/// behind another further off.
pub(crate) fn meal_at(
    morsels: &[Morsel],
    pos: [f32; 3],
    id: u32,
    snails: &[([f32; 3], u32)],
    queue: bool,
    baked: &BakedAquascape,
) -> Option<[f32; 3]> {
    let p = &baked.patches;
    let gap = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let places = morsels.iter().filter(|m| m.grams > 0.0).map(|m| {
        let i = m.patch;
        [p.pos_x[i], p.pos_y[i], p.pos_z[i]]
    });
    let food = places.min_by(|a, b| gap(*a, pos).total_cmp(&gap(*b, pos)))?;
    let left = gap(food, pos);
    let ahead = |q: [f32; 3]| gap(q, pos) < ELBOW_M && gap(q, food) < left;
    let crowded = || snails.iter().any(|(q, k)| *k != id && ahead(*q));
    (left < MEAL_M || (queue || left < PROBOSCIS_M) && crowded()).then_some(food)
}

/// The nearest piece of glass or rock a finger's breadth above patch `from`: eggs are stuck to
/// something firm, not laid on loose sand.
fn laying_site(from: usize, baked: &BakedAquascape) -> usize {
    let p = &baked.patches;
    let d2 = |i: usize| {
        (p.pos_x[i] - p.pos_x[from]).powi(2)
            + (p.pos_y[i] - p.pos_y[from] - LAYING_HEIGHT_M).powi(2)
            + (p.pos_z[i] - p.pos_z[from]).powi(2)
    };
    (0..p.len())
        .filter(|&i| PatchMaterial::from_u8(p.material[i]) != PatchMaterial::SandTop)
        .filter(|&i| {
            p.pos_y[i] > p.pos_y[from] + 0.5 * LAYING_HEIGHT_M && p.norm_y[i] > LAYING_OVERHANG
        })
        .min_by(|&a, &b| d2(a).total_cmp(&d2(b)))
        .unwrap_or(from)
}

/// The shell that a crab has just slipped out of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shed {
    pub species: SnailSpecies,
    pub patch: usize,
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    pub length_m: f32,
    /// Dry skin (g) and lime (mol).
    pub skin_g: f32,
    pub lime_mol: f64,
}

/// The parts of the snails' lives that saves before version 14 lack.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SnailLife {
    pub broods: Vec<Brood>,
    /// Film of microbes and single-celled algae on rock and glass (`g/m^2` dry), per patch.
    pub film_g_m2: Vec<f32>,
    /// Per species: young that grew big enough to follow, and deaths.
    pub born: [u32; N_SNAILS],
    pub died: [u32; N_SNAILS],
    /// Dry matter (g) in animals put in, taken out, eaten, and respired.
    pub imported_g: f64,
    pub exported_g: f64,
    pub eaten_g: f64,
    /// Part of it that was absorbed, since the tank was built or loaded (g).
    #[serde(skip)]
    pub absorbed_g: f64,
    pub respired_g: f64,
    /// Skeleton (mol CaCO3) laid down as shell.
    pub shell_mol: f64,
    /// Dried seaweed held on the rock (g), and the day it was put in.
    pub nori_g: f32,
    nori_day: i64,
    /// Nori put in and taken out uneaten (g).
    pub nori_in_g: f64,
    pub nori_out_g: f64,
    /// Fresh food on the sand; only kept while there are scavengers to look for it.
    pub morsels: Vec<Morsel>,
    /// Shells shed in this step.
    #[serde(skip)]
    pub(crate) shed: Vec<Shed>,
    /// Seaweed plucked in this step: who by, and what it is worth as ordinary food (g).
    #[serde(skip)]
    pub(crate) plucked_g: Vec<(u32, f32)>,
}

/// [`SnailLife`] in older saves, whose counts per species `A` are shorter.
#[derive(Deserialize)]
pub(crate) struct SavedSnailLife<A> {
    broods: Vec<Brood>,
    film_g_m2: Vec<f32>,
    born: A,
    died: A,
    imported_g: f64,
    exported_g: f64,
    eaten_g: f64,
    respired_g: f64,
    shell_mol: f64,
    nori_g: f32,
    nori_day: i64,
    nori_in_g: f64,
    nori_out_g: f64,
    morsels: Vec<Morsel>,
}

/// In saves of versions 16 to 24, without hermit crabs.
pub(crate) type SnailLifeV24 = SavedSnailLife<[u32; 5]>;
/// In saves of versions 25 to 31, without *Collonista*.
pub(crate) type SnailLifeV31 = SavedSnailLife<[u32; 6]>;
/// In saves of versions 32 to 35, without the emerald crab, the brittle star, *Astraea* and *Turbo*.
pub(crate) type SnailLifeV35 = SavedSnailLife<[u32; 7]>;
/// In saves of versions 36 to 38, without the serpent star.
pub(crate) type SnailLifeV38 = SavedSnailLife<[u32; 11]>;
/// In saves of versions 39 to 42, without the spiny star snail.
pub(crate) type SnailLifeV42 = SavedSnailLife<[u32; 12]>;

impl<A: AsRef<[u32]>> From<SavedSnailLife<A>> for SnailLife {
    fn from(v: SavedSnailLife<A>) -> Self {
        Self {
            broods: v.broods,
            film_g_m2: v.film_g_m2,
            born: widen(v.born.as_ref()),
            died: widen(v.died.as_ref()),
            imported_g: v.imported_g,
            exported_g: v.exported_g,
            eaten_g: v.eaten_g,
            absorbed_g: 0.0,
            respired_g: v.respired_g,
            shell_mol: v.shell_mol,
            nori_g: v.nori_g,
            nori_day: v.nori_day,
            nori_in_g: v.nori_in_g,
            nori_out_g: v.nori_out_g,
            morsels: v.morsels,
            shed: Vec::new(),
            plucked_g: Vec::new(),
        }
    }
}

/// Counts per species from a save that knew fewer.
fn widen(a: &[u32]) -> [u32; N_SNAILS] {
    std::array::from_fn(|k| a.get(k).copied().unwrap_or(0))
}

/// [`SnailLife`] in saves of version 14, with three species.
#[derive(Deserialize)]
pub(crate) struct SnailLifeV14 {
    broods: Vec<Brood>,
    film_g_m2: Vec<f32>,
    born: [u32; 3],
    died: [u32; 3],
    imported_g: f64,
    exported_g: f64,
    eaten_g: f64,
    respired_g: f64,
    shell_mol: f64,
    nori_g: f32,
    nori_day: i64,
    nori_in_g: f64,
    nori_out_g: f64,
}

impl From<SnailLifeV14> for SnailLife {
    fn from(v: SnailLifeV14) -> Self {
        Self {
            broods: v.broods,
            film_g_m2: v.film_g_m2,
            born: widen(v.born.as_ref()),
            died: widen(v.died.as_ref()),
            imported_g: v.imported_g,
            exported_g: v.exported_g,
            eaten_g: v.eaten_g,
            absorbed_g: 0.0,
            respired_g: v.respired_g,
            shell_mol: v.shell_mol,
            nori_g: v.nori_g,
            nori_day: v.nori_day,
            nori_in_g: v.nori_in_g,
            nori_out_g: v.nori_out_g,
            morsels: Vec::new(),
            shed: Vec::new(),
            plucked_g: Vec::new(),
        }
    }
}

/// What [`SnailLife`] needs to hand its gains and losses to the water.
pub(crate) struct Water<'a> {
    pub flux_mol: &'a mut [f32],
    pub n_bulk: usize,
    pub stoich: DetritusParams,
}

impl Water<'_> {
    /// Respiration and excretion of `g` dry matter into cell `b`.
    fn respire(&mut self, b: usize, g: f32) {
        let (dp, n) = (self.stoich, self.n_bulk);
        self.flux_mol[SP_DIC * n + b] += g * dp.mol_c_per_g;
        self.flux_mol[SP_O2 * n + b] -= g * dp.mol_c_per_g;
        self.flux_mol[SP_TAN * n + b] += g * dp.mol_n_per_g;
        self.flux_mol[SP_PO4 * n + b] += g * dp.mol_p_per_g;
        self.flux_mol[SP_TA * n + b] += g * (dp.mol_n_per_g - dp.mol_p_per_g);
    }

    /// Growth of film (g dry) in light and on dissolved organic carbon, with phosphate and nitrogen
    /// (the share `as_tan` of it ammonium, the rest nitrate) from cell `b`.
    fn assimilate(&mut self, b: usize, on_light: f32, on_doc: f32, as_tan: f32) {
        let (dp, n) = (self.stoich, self.n_bulk);
        let doc = on_doc * dp.mol_c_per_g / FILM_DOC_YIELD;
        let burnt = doc * (1.0 - FILM_DOC_YIELD);
        let fixed = on_light * dp.mol_c_per_g;
        let g = on_light + on_doc;
        self.flux_mol[SP_DOC * n + b] -= doc;
        self.flux_mol[SP_DIC * n + b] += burnt - fixed;
        self.flux_mol[SP_O2 * n + b] += fixed - burnt;
        self.flux_mol[SP_TAN * n + b] -= g * dp.mol_n_per_g * as_tan;
        self.flux_mol[SP_NO3 * n + b] -= g * dp.mol_n_per_g * (1.0 - as_tan);
        self.flux_mol[SP_PO4 * n + b] -= g * dp.mol_p_per_g;
        self.flux_mol[SP_TA * n + b] +=
            g * (dp.mol_n_per_g * (1.0 - 2.0 * as_tan) + dp.mol_p_per_g);
    }

    fn calcify(&mut self, b: usize, mol: f32) {
        let n = self.n_bulk;
        self.flux_mol[SP_CA * n + b] -= mol;
        self.flux_mol[SP_DIC * n + b] -= mol;
        self.flux_mol[SP_TA * n + b] -= 2.0 * mol;
    }
}

/// The day's surroundings of one snail.
pub(crate) struct Day {
    pub dt_days: f32,
    pub temp_c: f32,
    /// Alkalinity (mol/m^3) of the water around it.
    pub ta: f32,
    pub cell: usize,
}

/// Whether snail `id` dies of old age in step number `step`, of which it survives all but the share `chance`.
fn last_day(id: u32, step: u32, chance: f32) -> bool {
    unit_24(hash_u32(hash_u32(id) ^ step)) < chance
}

impl EcologyState {
    /// A starting film on rock and on the panes that are left to grow over.
    pub(crate) fn seed_film(&mut self, baked: &BakedAquascape) {
        let material = &baked.patches.material;
        self.life.film_g_m2 = (0..self.n_patches)
            .map(|i| match PatchMaterial::from_u8(material[i]) {
                PatchMaterial::LiveRock => FILM_START_G_M2,
                PatchMaterial::SandTop
                    if self.infauna_density.iter().any(|&d| d > SETTLED_INFAUNA) =>
                {
                    SAND_ALGAE_SETTLED_G_M2
                }
                _ => 0.0,
            })
            .collect();
    }

    /// Growth and upkeep of the film on patch `i`, paid from and to the water of its cell `b`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grow_film(
        &mut self,
        i: usize,
        b: usize,
        area_m2: f32,
        par: f32,
        [tan, no3, po4, doc]: [f32; 4],
        dt_days: f32,
        water: &mut Water,
    ) {
        let f = self.life.film_g_m2[i].max(FILM_SEED_G_M2);
        let din = tan + no3;
        let fed = monod(din, FILM_HALF_N).min(monod(po4, FILM_HALF_N / FILM_N_TO_P));
        let room = f * (1.0 - f / FILM_FULL_G_M2).max(0.0) * fed.max(0.0) * dt_days;
        let on_light = FILM_GROWTH_PER_DAY * par / (FILM_HALF_PAR + par) * room;
        let doc = doc.max(0.0);
        let on_doc = FILM_GROWTH_ON_DOC_PER_DAY * doc / (FILM_HALF_DOC + doc) * room;
        let lost = f * (1.0 - (-FILM_LOSS_PER_DAY * dt_days).exp());
        let as_tan = ammonium_share(tan, no3);
        water.assimilate(b, on_light * area_m2, on_doc * area_m2, as_tan);
        water.respire(b, lost * area_m2);
        self.life.film_g_m2[i] = f + on_light + on_doc - lost;
    }

    /// Growth of the algae in the uppermost sand of patch `i`, paid from and to the water of its cell
    /// `b`. Returns what they leave to the sand below: dead cells (g dry), and sugar that they could
    /// not turn into cells for want of nutrients or room (mol C).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grow_sand_algae(
        &mut self,
        i: usize,
        b: usize,
        area_m2: f32,
        par: f32,
        [tan, no3, po4]: [f32; 3],
        dt_days: f32,
        water: &mut Water,
    ) -> (f32, f32) {
        let f = self.life.film_g_m2[i].max(FILM_SEED_G_M2);
        let din = tan + no3;
        let fed = monod(din, FILM_HALF_N).min(monod(po4, FILM_HALF_N / FILM_N_TO_P));
        let made =
            SAND_ALGAE_O2_PER_HOUR * HOURS_PER_DAY * dt_days * f / (SAND_ALGAE_HALF_G_M2 + f) * par
                / (SAND_ALGAE_HALF_PAR + par)
                * (1.0 - SAND_ALGAE_BREATH);
        let c_per_g = water.stoich.mol_c_per_g;
        let grown = made / c_per_g * (1.0 - f / SAND_ALGAE_FULL_G_M2).max(0.0) * fed.max(0.0);
        let sugar = made - grown * c_per_g;
        let lost = |per_day: f32| f * (1.0 - (-per_day * dt_days).exp());
        let (burnt, dead) = (
            lost(SAND_ALGAE_UPKEEP_PER_DAY),
            lost(SAND_ALGAE_DEATHS_PER_DAY),
        );
        water.assimilate(b, grown * area_m2, 0.0, ammonium_share(tan, no3));
        water.flux_mol[SP_DIC * water.n_bulk + b] -= sugar * area_m2;
        water.flux_mol[SP_O2 * water.n_bulk + b] += sugar * area_m2;
        water.respire(b, burnt * area_m2);
        self.life.film_g_m2[i] = f + grown - burnt - dead;
        (dead * area_m2, sugar * area_m2)
    }

    /// Eggs carried and days since the last clutch of each snail, for a save.
    pub(crate) fn snail_eggs(&self) -> Vec<(f32, f32)> {
        let eggs = |s: &SnailAgent| (s.eggs_g, s.rested_days);
        self.snails.iter().map(eggs).collect()
    }

    /// Restore what a save holds of the snails' lives; in an older one, hunger did not count.
    pub(crate) fn set_snail_life(
        &mut self,
        saved: Option<(SnailLife, Vec<(f32, f32)>)>,
        baked: &BakedAquascape,
    ) {
        // Not in the save: the next step works it out, but the snails crawl before that
        self.stomatella_scent.resize(self.n_patches, 0.0);
        self.nassarius_scent.resize(self.n_patches, 0.0);
        self.hermit_scent.resize(self.n_patches, 0.0);
        self.emerald_scent.resize(self.n_patches, 0.0);
        self.star_scent.resize(self.n_patches, 0.0);
        match saved {
            Some((life, eggs)) => {
                self.life = life;
                for (s, (eggs_g, rested)) in self.snails.iter_mut().zip(eggs) {
                    s.eggs_g = eggs_g;
                    s.rested_days = rested;
                }
            }
            None => {
                self.snails.iter_mut().for_each(|s| s.condition = 1.0);
                self.seed_film(baked);
            }
        }
    }

    /// Dry matter (g) in all snails and broods.
    pub fn snail_tissue_g(&self) -> f64 {
        let snails: f64 = self
            .snails
            .iter()
            .map(|s| (s.condition * s.healthy_tissue_g() + s.eggs_g) as f64)
            .sum();
        snails
            + self
                .life
                .broods
                .iter()
                .map(|b| b.eggs_g as f64)
                .sum::<f64>()
    }

    fn has_scavengers(&self) -> bool {
        self.snails.iter().any(|s| s.species.scavenges())
    }

    pub fn snail_count(&self, species: SnailSpecies) -> usize {
        self.snails.iter().filter(|s| s.species == species).count()
    }

    /// Turn what snail `k` has eaten into tissue, shell and eggs, and burn its upkeep.
    pub(crate) fn metabolize(&mut self, k: usize, eaten_g: f32, day: &Day, water: &mut Water) {
        let s = &mut self.snails[k];
        let t = s.species.traits();
        let dt = day.dt_days;
        let mut healthy = s.healthy_tissue_g();
        let absorbed = eaten_g * s.absorbed();
        let mut tissue = s.condition * healthy + absorbed;

        // A hungry snail lives slower
        let thrift =
            THRIFTY + NOT_THRIFTY * ((s.condition - STARVED) / (1.0 - STARVED)).clamp(0.0, 1.0);
        let q10 = warmth_rate(day.temp_c);
        let burnt = (t.upkeep_per_day * healthy * s.pace() * thrift * q10 * dt).min(tissue);
        tissue -= burnt;
        water.respire(day.cell, burnt);

        // What is left over goes into eggs and a larger shell with the tissue to fill it
        s.rested_days += dt;
        let mut spare = tissue - healthy;
        if spare > 0.0 && t.breeding != Breeding::None && s.mature() {
            let room = t.clutch * healthy - s.eggs_g;
            let share = if s.shell_scale < t.max_scale {
                0.5
            } else {
                1.0
            };
            let eggs = (share * spare).min(room).max(0.0);
            s.eggs_g += eggs;
            tissue -= eggs;
            spare -= eggs;
        }
        if let Some(m) = t.molts {
            let hard = |days: f32| 1.0 - (-days.max(0.0) / HARDENING_DAYS).exp();
            let shell_mol = |scale: f32| t.shell_g * scale.powi(3) / molar_mass::CACO3;
            if s.rested_days > m.every_days * s.shell_scale && s.condition > FIT_TO_MOLT {
                // Out of the old shell, and into one that its tissue fills
                let skin_g = m.shed * tissue;
                tissue -= skin_g;
                self.life.exported_g += skin_g as f64;
                self.life.shed.push(Shed {
                    species: s.species,
                    patch: s.patch_idx,
                    normal: s.normal,
                    heading: s.heading,
                    length_m: s.length_m(),
                    skin_g,
                    lime_mol: shell_mol(s.shell_scale) as f64,
                });
                let filled = (tissue / t.tissue_g).cbrt();
                s.shell_scale = filled.min(t.max_scale).max(s.shell_scale);
                s.rested_days = 0.0;
                healthy = s.healthy_tissue_g();
            } else {
                let laid = hard(s.rested_days) - hard(s.rested_days - dt);
                let mol = laid * shell_mol(s.shell_scale);
                water.calcify(day.cell, mol);
                self.life.shell_mol += mol as f64;
            }
        } else if spare > 0.0 && s.shell_scale < t.max_scale {
            // No shell without lime in the water
            let lime = ((day.ta - LEAST_SHELL_TA) / SHELL_TA_RANGE).clamp(0.0, 1.0);
            let slowing = 1.0 - (s.shell_scale / t.max_scale).powi(3);
            let most = s.shell_scale + t.growth_m_per_day * dt * lime * slowing / t.length_m;
            let filled = (tissue / t.tissue_g).cbrt();
            let grown = filled.min(most).min(t.max_scale).max(s.shell_scale);
            let mol = t.shell_g * (grown.powi(3) - s.shell_scale.powi(3)) / molar_mass::CACO3;
            water.calcify(day.cell, mol);
            self.life.shell_mol += mol as f64;
            s.shell_scale = grown;
            healthy = s.healthy_tissue_g();
        }
        s.condition = tissue / healthy;
        self.life.eaten_g += eaten_g as f64;
        self.life.absorbed_g += absorbed as f64;
        self.life.respired_g += burnt as f64;
    }

    /// Emerald crabs that are about, in the dark and in a hard shell: which, on which patch, where, and what
    /// each would eat in `dt_days` (g).
    pub(crate) fn crabs_out(&self, dt_days: f32) -> Vec<(u32, usize, [f32; 3], f32)> {
        let crabs = self.snails.iter().filter(|s| {
            s.species == SnailSpecies::EmeraldCrab && !self.daylight && !s.shell_is_soft()
        });
        crabs
            .map(|s| (s.id, s.patch_idx, s.pos, s.appetite_g(dt_days)))
            .collect()
    }

    /// Take out snail `k`, killed by a predator. Returns its dry matter (g).
    pub(crate) fn lose_snail(&mut self, k: usize) -> f32 {
        let s = self.snails.remove(k);
        let g = s.condition * s.healthy_tissue_g() + s.eggs_g;
        self.life.died[s.species as usize] += 1;
        self.life.exported_g += g as f64;
        g
    }

    /// Share of the food that drifts as crumbs; the rest sinks in pieces.
    pub(crate) fn crumbs_share(&self) -> f32 {
        if self.has_scavengers() {
            1.0 - PIECES_SHARE
        } else {
            1.0
        }
    }

    /// Part `grams` of food into what drifts off as fine crumbs (returned) and the pieces that
    /// sink to the sand, if there is a scavenger to look for them.
    pub(crate) fn sink_pieces(&mut self, grams: f32, seed: u32) -> f32 {
        if grams <= 0.0 || !self.has_scavengers() {
            return grams;
        }
        let open = self.walkable_mask(SnailSpecies::Nassarius);
        let sand: Vec<usize> = (0..self.n_patches).filter(|&i| open[i]).collect();
        if sand.is_empty() {
            return grams;
        }
        let each = grams * PIECES_SHARE / PIECES as f32;
        let land =
            |k: u32| sand[hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)) as usize % sand.len()];
        self.life
            .morsels
            .extend((1..=PIECES as u32).map(|k| Morsel {
                patch: land(k),
                grams: each,
            }));
        grams * (1.0 - PIECES_SHARE)
    }

    /// Pieces of food fall apart into crumbs that drift off.
    pub(crate) fn crumble_morsels(&mut self, dt_days: f32) {
        let stay = if self.has_scavengers() {
            (-CRUMBLING_PER_DAY * dt_days).exp()
        } else {
            0.0
        };
        let mut lost = 0.0;
        self.life.morsels.retain_mut(|m| {
            let left = if m.grams > LEAST_PIECE_G {
                m.grams * stay
            } else {
                0.0
            };
            lost += m.grams - left;
            m.grams = left;
            left > 0.0
        });
        self.suspended_detritus_g += lost;
    }

    /// Eat up to `wants_g` of the pieces in reach of patch `p`.
    pub(crate) fn eat_morsels(&mut self, p: usize, wants_g: f32, baked: &BakedAquascape) -> f32 {
        let q = &baked.patches;
        let mut eaten = 0.0;
        for m in &mut self.life.morsels {
            let d2 =
                (q.pos_x[m.patch] - q.pos_x[p]).powi(2) + (q.pos_z[m.patch] - q.pos_z[p]).powi(2);
            if d2 < PROBOSCIS_M * PROBOSCIS_M {
                let bite = (wants_g - eaten).clamp(0.0, m.grams);
                m.grams -= bite;
                eaten += bite;
                if m.grams <= 0.0 {
                    // Eaten up: on to the next, if they still smell one
                    self.nassarius_scent[m.patch] *= SMELL_LINGERS;
                }
            }
        }
        eaten
    }

    /// Take the dead out; their bodies are torn apart and drift off as detritus, or sink to the
    /// sand below for the scavengers.
    pub(crate) fn bury_dead_snails(&mut self, baked: &BakedAquascape, day: f64, dt_days: f32) {
        let mut left = 0.0;
        let scavenged = self.has_scavengers();
        let step = (day / dt_days as f64).round() as u32;
        let mut bodies: Vec<([f32; 3], f32)> = Vec::new();
        let died = &mut self.life.died;
        self.snails.retain(|s| {
            let old = s.species.traits().lives_days.filter(|_| s.mature());
            let ends = old.is_some_and(|days| last_day(s.id, step, dt_days / days));
            let lives = s.condition > STARVED && s.health > DEAD_HEALTH && !ends;
            if !lives {
                let grams = s.condition * s.healthy_tissue_g() + s.eggs_g;
                if scavenged {
                    bodies.push((s.pos, grams));
                } else {
                    left += grams;
                }
                died[s.species as usize] += 1;
            }
            lives
        });
        for (pos, grams) in bodies {
            let p = &baked.patches;
            let open = self.walkable_mask(SnailSpecies::Nassarius);
            let d2 = |i: usize| (p.pos_x[i] - pos[0]).powi(2) + (p.pos_z[i] - pos[2]).powi(2);
            let below = (0..self.n_patches)
                .filter(|&i| open[i])
                .min_by(|&a, &b| d2(a).total_cmp(&d2(b)));
            match below {
                Some(patch) => self.life.morsels.push(Morsel { patch, grams }),
                None => left += grams,
            }
        }
        self.suspended_detritus_g += left;
    }

    /// Lay, spawn, and let the young of earlier broods appear. `day` counts from the start of
    /// the tank.
    pub(crate) fn breed_snails(
        &mut self,
        baked: &BakedAquascape,
        light_mult: f32,
        day: f64,
        dt_days: f32,
    ) {
        let moon = (day / MOON_DAYS).fract();
        let night = light_mult < SPAWNING_DARK;
        let full_moon = (moon - 0.5).abs() * MOON_DAYS < FULL_MOON_DAYS;
        for species in SnailSpecies::ALL {
            let t = species.traits();
            let into_water = match t.breeding {
                Breeding::Spawning => night && full_moon,
                Breeding::SpawningAnyNight => night,
                _ => false,
            };
            let of_kind =
                |s: &SnailAgent| s.species == species && s.mature() && s.condition > FIT_TO_BREED;
            let ready = |s: &SnailAgent| {
                of_kind(s)
                    && s.eggs_g >= RIPE * t.clutch * s.healthy_tissue_g()
                    && s.rested_days >= t.rest_days
            };
            let (fathers, mothers): (Vec<usize>, Vec<usize>) = match t.breeding {
                Breeding::None => continue,
                Breeding::EggMasses => (
                    (0..self.snails.len())
                        .filter(|&k| of_kind(&self.snails[k]) && !self.snails[k].female())
                        .collect(),
                    (0..self.snails.len())
                        .filter(|&k| ready(&self.snails[k]) && self.snails[k].female())
                        .collect(),
                ),
                _ if into_water => (0..self.snails.len())
                    .filter(|&k| ready(&self.snails[k]))
                    .partition(|&k| !self.snails[k].female()),
                Breeding::Spawning | Breeding::SpawningAnyNight => continue,
            };
            if fathers.is_empty() || mothers.is_empty() {
                continue;
            }
            for &k in &mothers {
                let at = self.snails[k].patch_idx;
                let patch = match t.breeding {
                    Breeding::EggMasses
                        if PatchMaterial::from_u8(baked.patches.material[at])
                            == PatchMaterial::SandTop =>
                    {
                        laying_site(at, baked)
                    }
                    _ => at,
                };
                let s = &mut self.snails[k];
                self.life.broods.push(Brood {
                    species,
                    eggs_g: std::mem::take(&mut s.eggs_g),
                    patch,
                    days_left: t.nursery_days,
                });
                s.rested_days = 0.0;
            }
            if into_water {
                // Sperm is food for the rest of the tank
                for &k in &fathers {
                    let s = &mut self.snails[k];
                    self.suspended_detritus_g += std::mem::take(&mut s.eggs_g);
                    s.rested_days = 0.0;
                }
            }
        }

        for b in &mut self.life.broods {
            b.days_left -= dt_days;
        }
        let (grown, waiting) = std::mem::take(&mut self.life.broods)
            .into_iter()
            .partition(|b: &Brood| b.days_left <= 0.0);
        self.life.broods = waiting;
        for b in grown {
            self.raise(&b, baked);
        }
    }

    /// The few of a brood that found enough to eat start their lives as snails.
    fn raise(&mut self, b: &Brood, baked: &BakedAquascape) {
        let t = b.species.traits();
        let n = self.n_patches;
        let homes: Vec<usize> = (0..n)
            .filter(|&i| {
                let mat = PatchMaterial::from_u8(baked.patches.material[i]);
                self.walkable_mask(b.species)[i]
                    && if b.species.on_sand() {
                        mat == PatchMaterial::SandTop
                    } else {
                        mat == PatchMaterial::LiveRock
                    }
            })
            .collect();
        let mut left = b.eggs_g;
        if !homes.is_empty() {
            let food = homes.iter().map(|&i| self.food_g_m2(i)).sum::<f32>() / homes.len() as f32;
            let roll = hash_u32(self.next_snail_id ^ (b.patch as u32).wrapping_mul(0x9e37_79b9));
            let luck = unit_16(roll);
            let expected = 2.0 * t.young * food / (food + YOUNG_HALF_FOOD_G_M2);
            let each = t.tissue_g * t.young_scale.powi(3);
            let young = ((expected * luck).round() as usize).min((b.eggs_g / each) as usize);
            for k in 0..young {
                // Young that crawl out of eggs stay near them, Stomatella larvae drift anywhere
                let site = if t.breeding == Breeding::EggMasses {
                    let p = &baked.patches;
                    let d2 = |i: usize| {
                        (p.pos_x[i] - p.pos_x[b.patch]).powi(2)
                            + (p.pos_z[i] - p.pos_z[b.patch]).powi(2)
                    };
                    let mut near: Vec<usize> = homes
                        .iter()
                        .copied()
                        .filter(|&i| d2(i) < NURSERY_M2)
                        .collect();
                    if near.is_empty() {
                        near = homes.clone();
                        near.sort_by(|&a, &b| d2(a).total_cmp(&d2(b)));
                        near.truncate(NURSERY_PATCHES);
                    }
                    let from = &near;
                    from[hash_u32(roll ^ (k as u32 + 1)) as usize % from.len()]
                } else {
                    homes[hash_u32(roll ^ (k as u32 + 1)) as usize % homes.len()]
                };
                self.add_snail(b.species, site, t.young_scale, baked, roll ^ k as u32);
                left -= each;
                self.life.born[b.species as usize] += 1;
            }
        }
        // The others fed the tank
        self.suspended_detritus_g += left.max(0.0);
    }

    /// Film (g/m^2) on patch `i` that a snail can rasp off.
    pub(crate) fn film_in_reach(&self, i: usize) -> f32 {
        (self.life.film_g_m2[i] - FILM_PITS_G_M2).max(0.0)
    }

    /// Algae, film and detritus (g/m^2) on patch `i`.
    fn food_g_m2(&self, i: usize) -> f32 {
        let n = self.n_patches;
        [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO]
            .iter()
            .map(|&a| self.algae_cover[a * n + i] * FILM_G_M2[a])
            .sum::<f32>()
            + self.detritus_g_m2[i]
            + self.film_in_reach(i)
            + self.hair_g_m2[i] * detritus_per_g(&self.detritus_params)
    }

    /// Put in a fresh piece of nori once a day and take out what is left of the last one.
    pub(crate) fn hang_nori(&mut self, g_per_day: f32, day: f64) {
        let today = day.floor() as i64 + 1;
        if self.life.nori_day == today {
            return;
        }
        self.life.nori_day = today;
        self.life.nori_out_g += self.life.nori_g as f64;
        self.life.nori_g = g_per_day.max(0.0);
        self.life.nori_in_g += self.life.nori_g as f64;
    }

    /// Where the nori hangs: on a clip on the right pane, just under water and nearer to the front.
    pub fn nori_patch(&self, baked: &BakedAquascape) -> Option<usize> {
        let (p, tank) = (&baked.patches, &baked.field.tank);
        let at = [
            tank.water_surface_y - NORI_DEPTH_M,
            NORI_FORWARD * tank.depth_z,
        ];
        let off = |i: usize| (p.pos_y[i] - at[0]).hypot(p.pos_z[i] - at[1]);
        (0..self.n_patches)
            .filter(|&i| PatchMaterial::from_u8(p.material[i]) == PatchMaterial::GlassRight)
            .min_by(|&a, &b| off(a).total_cmp(&off(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

    /// What the algae of the sand take from the water is all in them, in the sand below, or back in
    /// the water; and they grow in light only.
    #[test]
    fn snails_live_as_long_as_their_kind_on_average() {
        let (lives, hour) = (100.0, 1.0 / 24.0);
        let ages = (0..2000).map(|id| {
            let steps = (0..).take_while(|&k| !last_day(id, k, hour / lives));
            steps.count() as f32 * hour
        });
        let mean = ages.sum::<f32>() / 2000.0;
        assert!((93.0..107.0).contains(&mean), "{mean} days");
    }

    #[test]
    fn sand_algae_keep_their_carbon_and_nitrogen() {
        let flow = FlowSolveOptions {
            coarse_steps: 50,
            warmup_steps: 10,
            average_steps: 10,
            ..Default::default()
        };
        let light = LightSolveOptions {
            direct_samples: 1,
            bounce_samples: 1,
            volume_samples: 1,
            ..Default::default()
        };
        let mut eco = ReefWorld::build(TankConfig::default(), flow, light).ecology;
        let stoich = DetritusParams::default();
        for (par, grows) in [(150.0, true), (0.0, false)] {
            let mut flux_mol = vec![0.0; reef_kernels::chem::N_SPECIES];
            eco.life.film_g_m2[0] = 2.0;
            let mut water = Water {
                flux_mol: &mut flux_mol,
                n_bulk: 1,
                stoich,
            };
            let food = [0.001, 0.05, 0.002];
            let (dead_g, sugar) = eco.grow_sand_algae(0, 0, 1.0, par, food, 1.0, &mut water);
            let gained = eco.life.film_g_m2[0] - 2.0;
            assert_eq!(gained > 0.0, grows, "{gained} g/m2 at {par}");
            assert_eq!(sugar > 0.0, grows);
            let c = (gained + dead_g) * stoich.mol_c_per_g + sugar + flux_mol[SP_DIC];
            let n = (gained + dead_g) * stoich.mol_n_per_g + flux_mol[SP_TAN] + flux_mol[SP_NO3];
            assert!(c.abs() < 1e-6 && n.abs() < 1e-6, "carbon {c}, nitrogen {n}");
            assert!((flux_mol[SP_O2] + flux_mol[SP_DIC]).abs() < 1e-6);
        }
    }
}
