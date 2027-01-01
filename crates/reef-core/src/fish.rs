//! Fishes: the firefish, a dartfish of up to 9 cm that is often kept in small tanks, two tangs, the
//! clownfish, the lyretail anthias, the Banggai cardinalfish and the six-line wrasse, and ten more
//! that reefkeepers often add: blue tang, foxface, flame angelfish, royal gramma, blue-green chromis,
//! yellow wrasse, lawnmower blenny, yellow and pink-spotted watchman gobies and mandarin.
//!
//! By day a firefish hovers over its hole and eats what drifts by; at night it lies in the hole.
//! Tangs roam the reef and graze the films on rock and glass, nori and seaweed. Clownfish stay by a
//! coral that stands in for their anemone; anthias hang together in the current; cardinalfish
//! hover before their shelter; the wrasse searches the rocks. These eat what drifts by. The mandarin and
//! the wrasses pick copepods and other small animals off rock and sand; the mandarin takes nothing else.
//!
//! Food passes through the gut; the fish absorbs what it needs, breathes out carbon,
//! excretes the nitrogen and phosphorus it does not build in, and drops the rest over the ground
//! below. It grows all its life, ever more slowly, and one that finds too little gets thin and dies.
//!
//! It breathes harder the less oxygen the water holds. With too little it stops eating and gasps, and soon suffocates if that lasts.
//!
//! Skin parasites and slime build up on it, which bothers it but does no harm here; a cleaner shrimp
//! picks them off and gets a little food from it.
//!
//! Carbon, nitrogen and phosphorus are followed exactly ([`FishState::total`]).
//!
//! Sources: size, mass from length, diet and life in pairs, FishBase; respiration of anemonefish,
//! Norin et al. 2018 (Proc. R. Soc. B 285, 20180282), its dependence on mass and temperature,
//! Barneche et al. 2014 (Ecol. Lett. 17, 1067); small crustaceans on reefs, Kramer et al. 2014
//! (MEPS 511, 105);
//! `docs/sources/firefish.md` and `docs/sources/reef-fishes.md` have them all.
//! Constants marked "assumed" have no measurement of this species behind them.

use reef_kernels::chem::{o2_saturation_mol_m3, SP_O2};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, SECONDS_PER_DAY, ZERO_CELSIUS_K};
use reef_kernels::PatchMaterial;
use reef_procgen::fish_rig::{place, seen_from, Drive, Shape};
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::burrow::{goby_digs_m3_day, shrimp_digs_m3_day, Burrow};
use crate::chemistry::BulkChemState;
use crate::ecology::{
    drop_waste, water_l, EcologyState, DAYLIGHT, FILM_G_M2, FILM_NP, LONGEST_FRAME_S, VIEWER_STEP_S,
};
use crate::fish_chart::Chart;
use crate::fish_swim::{rest, Habit, Motion, Sea, Shelter, Shoal, Station, Swimmer, Territory};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::MacroalgaState;
use crate::matter::{nh3_wasting, Body, Cnp, Makeup, Surroundings, NH3_LC50_FISH};
use crate::random::{roll, unit_24};
use crate::sandbed::SandSurface;
use crate::seaweed::Grazer;
use crate::shoal::{self, Standing};
use crate::shrimp::ShrimpState;
use crate::shrimp_den::{Den, Guard};
use crate::shrimp_swim::Water;
use crate::vec3::dist;

type V3 = [f32; 3];

/// Tissue: carbon per fresh mass (`mol/g`), molar C:N and, with the bones, C:P (assumed, usual for
/// small fishes).
const SOFT_C: f32 = 0.0095;
/// Share of its phosphorus that sits in bones and scales.
const BONY_P: f64 = 0.5;
const MAKEUP: Makeup = Makeup {
    c_to_n: 4.4,
    c_to_p: 42.0,
};

/// Respiration at rest (g C per day at 1 g and 20 C), measured on anemonefish, its exponent and
/// activation energy (eV); how much more an active fish uses over a day and a night, and the part left
/// when it starves (assumed).
const REST_G_C: f32 = 0.001_67;
const RESP_EXP: f32 = 0.76;
const RESP_EV: f32 = 0.589;
const ACTIVE: f32 = 1.27;
const RESP_STARVED: f32 = 0.5;
/// Deaths a day among fishes in water in which they lose their balance: they last an hour there. The
/// rate goes with the square of the oxygen that they lack, so that half of them are dead after four
/// days in 1.6 mg/L.
const SUFFOCATE_PER_DAY: f32 = 24.0;
/// Share of the oxygen that water holds in air below which fishes start to breathe harder (assumed),
/// and the effort from which one sees it (by eye).
const BREATHES_EASY: f32 = 0.70;
const SEEN_TO_LABOUR: f32 = 0.25;
/// How long food stays in the gut (days, assumed).
const GUT_DAYS: f32 = 0.2;
/// Share of dry food that fishes digest, plant eaters too (assumed).
const DIET_DIGESTED: f64 = 0.80;
/// Rock and glass that a grazer of 10 cm can go over per day (m2), and the share of the diatoms and
/// turf that it takes off with its bites (assumed).
const GRAZED_M2: f32 = 0.6;
const BITTEN: [f32; 3] = [0.5, 0.8, 0.16];
/// Copepods and the like at their greatest density (`EcologyState::pods_density` of 1), g dry per m2:
/// Kramer et al. 2014 found 14.4 g wet of crustaceans per m2 of reef, all but 1.9 g of that crabs and
/// shrimps; a fifth of it is dry (assumed).
const PODS_G_M2: f32 = 0.38;
/// Rock and sand that a hunter of 6 cm picks clean of them per day (m2; assumed).
const HUNTED_M2: f32 = 2.0;
/// Lengths (m) that the grazed area and the water searched for food hold for; both go with the square.
const GRAZER_M: f32 = 0.10;
const HUNTER_M: f32 = 0.06;
/// Light, relative to midday, from which they see their food as well as they can (assumed).
const SEES_WELL: f32 = 0.3;
/// How often a day all the nori would be eaten, and the seaweed gone over, by a fish that never gets full
/// (assumed). Of what it still has room for it takes this share as seaweed.
const NORI_PER_DAY: f32 = 24.0;
const SEAWEED_PER_DAY: f32 = 24.0;
const SEAWEED_SHARE: f32 = 0.5;
/// It finds seaweed anywhere in the tank (m).
const ANYWHERE_M: f32 = 10.0;

/// Tissue relative to a normal fish of its length: the most it stores, and where it dies (assumed).
const FULL: f32 = 1.2;
const STARVED: f32 = 0.5;
/// How far below `FULL` its appetite starts to fall, and what is left of it (assumed). It gets longer
/// once it weighs more than normal, at full speed with this much more.
const APPETITE_RANGE: f32 = 0.1;
const LEAST_APPETITE: f32 = 0.1;
const WELL_FILLED: f32 = 0.05;
/// Fishes on sale differ in length: the shortest, and what chance adds.
const ON_SALE: f32 = 0.95;
const ON_SALE_RANGE: f32 = 0.10;

/// Parasites and slime come back within about this time (days); how often a cleaner picks them off,
/// what it leaves, and the share of the tissue that it takes as slime (assumed).
const ITCH_DAYS: f32 = 4.0;
const CLEANINGS_PER_DAY: f32 = 4.0;
const ITCH_LEFT: f32 = 0.3;
const SLIME: f64 = 0.0004;
/// Its droppings fall to the ground within this distance (m).
const DROP_M: f32 = 0.14;
/// The nearest they fall, relative to that, and what chance adds.
const DROP_NEAR: f32 = 0.3;
const DROP_RANGE: f32 = 0.7;
/// Ground counts as below them if it is no farther aside than this (m) and this level (y of the normal).
/// Of several such places the highest is hit: a drop weighs this much against the way aside.
const DROP_ASIDE_M: f32 = 0.05;
const LEVEL: f32 = 0.3;
const DROP_WEIGHT: f32 = 0.2;
/// Room (m) between the middle of a cell and the rock for its water to be open.
const OPEN_WATER_M: f32 = 0.004;
/// Longest step (s) of the motion in the viewer, short enough for darts.
const DART_STEP_S: f32 = 0.017;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FishSpecies {
    /// Firefish, *Nemateleotris magnifica*.
    Firefish,
    /// Yellow tang, *Zebrasoma flavescens*.
    YellowTang,
    /// Purple tang, *Zebrasoma xanthurum*.
    PurpleTang,
    /// Clownfish, *Amphiprion ocellaris*.
    Clownfish,
    /// Lyretail anthias, *Pseudanthias squamipinnis*.
    Anthias,
    /// Banggai cardinalfish, *Pterapogon kauderni*.
    Cardinalfish,
    /// Six-line wrasse, *Pseudocheilinus hexataenia*.
    Wrasse,
    /// Blue tang, *Paracanthurus hepatus*.
    BlueTang,
    /// Foxface, *Siganus vulpinus*.
    Foxface,
    /// Flame angelfish, *Centropyge loricula*.
    FlameAngel,
    /// Royal gramma, *Gramma loreto*.
    RoyalGramma,
    /// Blue-green chromis, *Chromis viridis*.
    Chromis,
    /// Yellow wrasse, *Halichoeres chrysus*.
    YellowWrasse,
    /// Lawnmower blenny, *Salarias fasciatus*.
    Blenny,
    /// Yellow watchman goby, *Cryptocentrus cinctus*.
    WatchmanGoby,
    /// Mandarin, *Synchiropus splendidus*.
    Mandarin,
    /// Pink-spotted watchman goby, *Cryptocentrus leptocephalus*.
    PinkGoby,
}

/// What a fish grazes besides what drifts by.
#[derive(Clone, Copy, Debug)]
pub struct Browse {
    /// Rock and glass that it goes over, relative to a tang of its length (assumed).
    films: f32,
    nori: bool,
    seaweed: bool,
}

impl Browse {
    const EVERYTHING: Self = Self {
        films: 1.0,
        nori: true,
        seaweed: true,
    };
    /// Those that also live on other food.
    const PARTLY: Self = Self {
        films: 0.5,
        nori: true,
        seaweed: false,
    };
    const FILMS: Self = Self {
        films: 1.0,
        nori: false,
        seaweed: false,
    };
}

/// Everything that tells one species from another.
#[derive(Clone, Copy, Debug)]
pub struct FishTraits {
    pub name: &'static str,
    /// Name of its columns in `telemetry.csv`.
    pub key: &'static str,
    /// Length (m) from the snout to the end of the tail: when bought, and at most.
    pub stock_m: f32,
    pub max_m: f32,
    /// Length of the others when bought, relative to the first (which leads the group).
    follower: f32,
    /// Most of them that the tank takes in. Firefish live in pairs and fight others of their kind,
    /// and so do tangs.
    pub most: usize,
    /// Fresh mass (g) = `a * L^b`, L in cm from the snout to the end of the tail.
    pub mass: [f32; 2],
    /// Growth in length: share of the way to its full size per year when well fed (assumed).
    pub growth_per_year: f32,
    /// Most it eats per day (g dry at 1 g fresh, with the exponent of its respiration; assumed).
    ration: f32,
    /// Share that it digests of what it grazes or catches itself (assumed; [`DIET_DIGESTED`] of dry
    /// food, much less of algae).
    digest: f64,
    /// Water (L) that a hungry one of 6 cm clears of food per second in full light: 1.2 for anthias
    /// in a flume (Genin et al. 2024), a little less for the others and tangs (assumed); none for those
    /// that do not take food from the water.
    search_l_s: f32,
    /// Oxygen (share of what the water holds in air) below which it cannot breathe as much as it
    /// needs, and at which it loses its balance.
    pub breathes: [f32; 2],
    /// It grazes films, nori or seaweed.
    grazes: Option<Browse>,
    /// It picks copepods and other small animals off rock and sand, on this area relative to a
    /// mandarin of its length (assumed).
    hunts: f32,
    pub shape: Shape,
    pub(crate) habit: Habit,
}

const FIREFISH: FishTraits = FishTraits {
    name: "Firefish",
    key: "firefish",
    stock_m: 0.060,
    max_m: 0.090,
    follower: 1.0,
    most: 2,
    mass: [0.00389, 3.12],
    growth_per_year: 1.2,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.22, 0.08],
    grazes: None,
    hunts: 0.0,
    shape: Shape::Firefish,
    habit: Habit::FIREFISH,
};

const YELLOW_TANG: FishTraits = FishTraits {
    name: "Yellow tang",
    key: "yellow_tang",
    stock_m: 0.100,
    max_m: 0.200,
    follower: 1.0,
    most: 1,
    mass: [0.0195, 2.98],
    growth_per_year: 0.5,
    ration: 0.070,
    digest: 0.55,
    search_l_s: 0.5,
    breathes: [0.21, 0.11],
    grazes: Some(Browse::EVERYTHING),
    hunts: 0.0,
    shape: Shape::YellowTang,
    habit: Habit::TANG,
};

const PURPLE_TANG: FishTraits = FishTraits {
    name: "Purple tang",
    key: "purple_tang",
    max_m: 0.250,
    mass: [0.02291, 2.97],
    shape: Shape::PurpleTang,
    ..YELLOW_TANG
};

const CLOWNFISH: FishTraits = FishTraits {
    name: "Clownfish",
    key: "clownfish",
    stock_m: 0.065,
    max_m: 0.110,
    follower: 0.78,
    most: 3,
    mass: [0.01445, 3.00],
    growth_per_year: 0.8,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.25, 0.09],
    grazes: None,
    hunts: 0.0,
    shape: Shape::Clownfish,
    habit: Habit::CLOWNFISH,
};

const ANTHIAS: FishTraits = FishTraits {
    name: "Lyretail anthias",
    key: "anthias",
    stock_m: 0.085,
    max_m: 0.150,
    follower: 0.80,
    most: 5,
    mass: [0.01862, 2.96],
    growth_per_year: 0.5,
    ration: 0.060,
    digest: 0.80,
    search_l_s: 1.2,
    breathes: [0.25, 0.10],
    grazes: None,
    hunts: 0.0,
    shape: Shape::Anthias,
    habit: Habit::ANTHIAS,
};

const CARDINALFISH: FishTraits = FishTraits {
    name: "Banggai cardinalfish",
    key: "cardinalfish",
    stock_m: 0.055,
    max_m: 0.086,
    follower: 0.92,
    most: 4,
    mass: [0.02399, 2.91],
    growth_per_year: 0.8,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.23, 0.08],
    grazes: None,
    hunts: 0.0,
    shape: Shape::Cardinalfish,
    habit: Habit::CARDINALFISH,
};

/// Its mass is that of a fish of its build; no measurement was found.
const WRASSE: FishTraits = FishTraits {
    name: "Six-line wrasse",
    key: "six_line_wrasse",
    stock_m: 0.055,
    max_m: 0.100,
    follower: 1.0,
    most: 1,
    mass: [0.0120, 3.00],
    growth_per_year: 0.6,
    ration: 0.050,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.25, 0.10],
    grazes: None,
    hunts: 0.5,
    shape: Shape::Wrasse,
    habit: Habit::WRASSE,
};

const BLUE_TANG: FishTraits = FishTraits {
    name: "Blue tang",
    key: "blue_tang",
    stock_m: 0.090,
    max_m: 0.310,
    mass: [0.02291, 2.97],
    digest: 0.65,
    search_l_s: 1.0,
    grazes: Some(Browse::PARTLY),
    shape: Shape::BlueTang,
    habit: Habit::BLUE_TANG,
    ..YELLOW_TANG
};

/// It grows to 25 cm in the wild (without the tail); most stay near 20 cm.
const FOXFACE: FishTraits = FishTraits {
    name: "Foxface",
    key: "foxface",
    stock_m: 0.100,
    max_m: 0.200,
    mass: [0.01318, 3.06],
    breathes: [0.25, 0.10],
    shape: Shape::Foxface,
    habit: Habit::FOXFACE,
    ..YELLOW_TANG
};

const FLAME_ANGEL: FishTraits = FishTraits {
    name: "Flame angelfish",
    key: "flame_angelfish",
    stock_m: 0.065,
    max_m: 0.150,
    follower: 1.0,
    most: 1,
    mass: [0.02951, 2.89],
    growth_per_year: 0.5,
    ration: 0.055,
    digest: 0.65,
    search_l_s: 0.8,
    breathes: [0.25, 0.10],
    grazes: Some(Browse::PARTLY),
    hunts: 0.0,
    shape: Shape::FlameAngel,
    habit: Habit::FLAME_ANGEL,
};

const ROYAL_GRAMMA: FishTraits = FishTraits {
    name: "Royal gramma",
    key: "royal_gramma",
    stock_m: 0.050,
    max_m: 0.080,
    follower: 1.0,
    most: 1,
    mass: [0.01122, 3.04],
    growth_per_year: 0.8,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.25, 0.10],
    grazes: None,
    hunts: 0.0,
    shape: Shape::RoyalGramma,
    habit: Habit::ROYAL_GRAMMA,
};

const CHROMIS: FishTraits = FishTraits {
    name: "Blue-green chromis",
    key: "chromis",
    stock_m: 0.045,
    max_m: 0.100,
    follower: 0.90,
    most: 7,
    mass: [0.02089, 2.90],
    growth_per_year: 0.8,
    ration: 0.050,
    digest: 0.80,
    search_l_s: 1.2,
    breathes: [0.25, 0.09],
    grazes: None,
    hunts: 0.0,
    shape: Shape::Chromis,
    habit: Habit::CHROMIS,
};

const YELLOW_WRASSE: FishTraits = FishTraits {
    name: "Yellow wrasse",
    key: "yellow_wrasse",
    stock_m: 0.070,
    max_m: 0.120,
    follower: 0.85,
    most: 2,
    mass: [0.00977, 3.08],
    growth_per_year: 0.6,
    ration: 0.050,
    digest: 0.80,
    search_l_s: 1.0,
    breathes: [0.25, 0.10],
    grazes: None,
    hunts: 0.5,
    shape: Shape::YellowWrasse,
    habit: Habit::YELLOW_WRASSE,
};

const BLENNY: FishTraits = FishTraits {
    name: "Lawnmower blenny",
    key: "lawnmower_blenny",
    stock_m: 0.080,
    max_m: 0.140,
    follower: 1.0,
    most: 1,
    mass: [0.00851, 3.00],
    growth_per_year: 0.6,
    ration: 0.065,
    digest: 0.55,
    search_l_s: 0.0,
    breathes: [0.25, 0.10],
    grazes: Some(Browse::FILMS),
    hunts: 0.0,
    shape: Shape::Blenny,
    habit: Habit::BLENNY,
};

const WATCHMAN_GOBY: FishTraits = FishTraits {
    name: "Yellow watchman goby",
    key: "watchman_goby",
    stock_m: 0.060,
    max_m: 0.120,
    follower: 0.85,
    most: 2,
    mass: [0.00741, 3.09],
    growth_per_year: 0.8,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 0.8,
    breathes: [0.22, 0.08],
    grazes: None,
    hunts: 0.5,
    shape: Shape::WatchmanGoby,
    habit: Habit::WATCHMAN_GOBY,
};

const PINK_GOBY: FishTraits = FishTraits {
    name: "Pink-spotted watchman goby",
    key: "pink_spotted_goby",
    stock_m: 0.080,
    max_m: 0.145,
    follower: 0.85,
    most: 2,
    mass: [0.00741, 3.09],
    growth_per_year: 0.8,
    ration: 0.045,
    digest: 0.80,
    search_l_s: 0.8,
    breathes: [0.22, 0.08],
    grazes: None,
    hunts: 0.5,
    shape: Shape::PinkGoby,
    habit: Habit::WATCHMAN_GOBY,
};

/// Its mass is that of a stout fish without scales; no measurement was found. It takes live prey only.
const MANDARIN: FishTraits = FishTraits {
    name: "Mandarin",
    key: "mandarin",
    stock_m: 0.045,
    max_m: 0.060,
    follower: 0.80,
    most: 2,
    mass: [0.0145, 3.00],
    growth_per_year: 0.8,
    ration: 0.050,
    digest: 0.80,
    search_l_s: 0.0,
    breathes: [0.25, 0.10],
    grazes: None,
    hunts: 1.0,
    shape: Shape::Mandarin,
    habit: Habit::MANDARIN,
};

impl FishSpecies {
    pub const ALL: [Self; 17] = [
        Self::Firefish,
        Self::YellowTang,
        Self::PurpleTang,
        Self::Clownfish,
        Self::Anthias,
        Self::Cardinalfish,
        Self::Wrasse,
        Self::BlueTang,
        Self::Foxface,
        Self::FlameAngel,
        Self::RoyalGramma,
        Self::Chromis,
        Self::YellowWrasse,
        Self::Blenny,
        Self::WatchmanGoby,
        Self::Mandarin,
        Self::PinkGoby,
    ];

    pub const fn traits(self) -> &'static FishTraits {
        match self {
            Self::Firefish => &FIREFISH,
            Self::YellowTang => &YELLOW_TANG,
            Self::PurpleTang => &PURPLE_TANG,
            Self::Clownfish => &CLOWNFISH,
            Self::Anthias => &ANTHIAS,
            Self::Cardinalfish => &CARDINALFISH,
            Self::Wrasse => &WRASSE,
            Self::BlueTang => &BLUE_TANG,
            Self::Foxface => &FOXFACE,
            Self::FlameAngel => &FLAME_ANGEL,
            Self::RoyalGramma => &ROYAL_GRAMMA,
            Self::Chromis => &CHROMIS,
            Self::YellowWrasse => &YELLOW_WRASSE,
            Self::Blenny => &BLENNY,
            Self::WatchmanGoby => &WATCHMAN_GOBY,
            Self::Mandarin => &MANDARIN,
            Self::PinkGoby => &PINK_GOBY,
        }
    }

    fn fresh_mass_g(self, length_m: f32) -> f32 {
        let [a, b] = self.traits().mass;
        a * (length_m * 100.0).powf(b)
    }

    /// How high (m) its middle is over the ground when it rests on that.
    fn belly_m(self, length_m: f32) -> f32 {
        /// Where the body touches the ground, in body lengths from the snout.
        const TOUCHES: f32 = 0.35;
        let deep = (self.traits().shape.plan()).map_or(0.0, |p| -p.bottom(TOUCHES));
        (deep + rest::PROPPED) * length_m
    }

    fn soft_c_mol(self, length_m: f32) -> f32 {
        self.fresh_mass_g(length_m) * SOFT_C
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fish {
    pub id: u32,
    pub species: FishSpecies,
    pub length_m: f32,
    /// Tissue, digestible food in the gut and the rest of it (`mol`).
    pub soft: Cnp,
    pub gut: Cnp,
    pub waste: Cnp,
    /// How much parasites and old slime bother it, 0..1.
    pub itch: f32,
    pub home: Territory,
    /// The middle of its body, and where its snout points.
    pub pos: V3,
    pub nose: V3,
    /// How short of oxygen it is: 0 = not at all, 1 = it loses its balance.
    #[serde(skip)]
    pub breathless: f32,
    /// How hard it breathes: 0 = at ease, 1 = as hard as it can.
    #[serde(skip)]
    pub effort: f32,
    /// Its place in the pecking order, if it lives in a shoal.
    #[serde(skip)]
    pub standing: Standing,
    /// What it is about in the viewer.
    #[serde(skip)]
    pub motion: Motion,
    /// Times the simulation itself has moved it (rather than the viewer).
    moves: u32,
    rng: u32,
}

impl Fish {
    pub fn fresh_g(&self) -> f32 {
        self.species.fresh_mass_g(self.length_m) * self.condition()
    }

    /// Tissue relative to a normal fish of this length.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / self.species.soft_c_mol(self.length_m)
    }

    fn matter(&self) -> Cnp {
        let mut t = self.soft;
        t.add(self.gut);
        t.add(self.waste);
        t
    }

    /// Dry food (g) that still fits in.
    fn room_g(&self, mol_c_per_g: f32) -> f32 {
        if self.breathless > 0.0 {
            return 0.0;
        }
        let held = (self.gut.c + self.waste.c) as f32 / mol_c_per_g;
        let full = FULL - self.standing.thinner();
        let wants = ((full - self.condition()) / APPETITE_RANGE).clamp(LEAST_APPETITE, 1.0);
        let ration =
            self.species.traits().ration * self.species.fresh_mass_g(self.length_m).powf(RESP_EXP);
        (ration * GUT_DAYS * wants - held).max(0.0)
    }

    /// Whether it is larger than `o`, or was there first if they are alike.
    pub(crate) fn outranks(&self, o: &Fish) -> bool {
        (self.length_m, o.id) > (o.length_m, self.id)
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }

    /// How the viewer's rig is to hold it.
    pub fn drive(&self) -> Drive {
        Drive {
            shape: self.species.traits().shape,
            pos: self.pos,
            nose: self.nose,
            lean: self.motion.lean,
            length_m: self.length_m,
            fins: self.motion.fins,
            flicks: self.motion.flicks,
            gape: self.motion.gape,
            effort: self.effort,
            sits: self.motion.sits(),
            warnings: self.motion.warnings,
            dead: false,
        }
    }

    /// A place on its flank to hold on to, `s` body lengths from the snout: the point, the way out
    /// from the skin, and the way towards the snout.
    pub(crate) fn holdfast(&self, s: f32, side: f32) -> (V3, V3, V3) {
        let d = self.drive();
        let (p, n) = d.shape.flank(s, side);
        let at = place(&d, p);
        let out = place(&d, std::array::from_fn(|k| p[k] + n[k]));
        let normal = std::array::from_fn(|k| (out[k] - at[k]) / d.length_m);
        (at, normal, self.nose)
    }

    /// Which of its sides (1 = its `x`) `p` is on.
    pub(crate) fn side_towards(&self, p: V3) -> f32 {
        seen_from(&self.drive(), p)[0].signum()
    }

    /// The shrimp by which it holds still to be cleaned.
    pub fn asks(&self) -> Option<u32> {
        self.motion.asks()
    }
}

/// Numbers of one species.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FishTelemetry {
    pub alive: usize,
    /// Longest one, and its fresh mass.
    pub length_mm: f32,
    pub fresh_g: f32,
    /// Lowest condition of any of them (1 = normal).
    pub condition: f32,
    /// Food taken (g dry) and visits to cleaners so far.
    pub eaten_g: f64,
    pub cleanings: u32,
    pub starved: u32,
    pub suffocated: u32,
    /// Those that visibly breathe hard now, and those that are short of oxygen all the same.
    pub labouring: usize,
    pub gasping: usize,
}

impl FishTelemetry {
    pub fn died(&self) -> u32 {
        self.starved + self.suffocated
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Tally {
    eaten_g: f64,
    cleanings: u32,
    starved: u32,
}

/// A goby digs for this share of its greatest length, or its own if that is more.
const GROWN: f32 = 0.65;
/// The water over the burrow and this far around it is mapped again when the sand has moved (m).
const BY_BURROW_M: f32 = 0.09;
/// Until the burrow is deep enough it lies this far below the sand (body lengths).
const DIVES: f32 = 0.22;
/// Where it keeps guard, as shares of the ramp, and how high the middle of its body is there, relative to when it
/// lies on the ground. So many other places it keeps.
const GUARD: [f32; 3] = [0.55, 0.68, 0.80];
const GUARD_OVER: f32 = 1.3;
const ELSEWHERE: usize = 7;
/// With a shrimp to guard it stays closer to home. It leaves this share of what it catches to the shrimps (assumed).
const ELSEWHERE_HELPED: usize = 1;
const BRINGS: f64 = 0.25;
/// It still guards the burrow from this far off (body lengths).
const GUARDS: f32 = 0.6;
/// Pistol shrimps on their own make a burrow with room for a goby this long (m), should one come.
const SHRIMPS_MAKE_ROOM_M: f32 = 0.078;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FishState {
    pub fishes: Vec<Fish>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and
    /// given back to the tank, its cleaners and scavengers.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    /// In the order of [`FishSpecies::ALL`]; a save from before a species existed has fewer.
    tally: Vec<Tally>,
    /// Like `tally`; saved apart from it.
    #[serde(skip)]
    pub(crate) suffocated: [u32; FishSpecies::ALL.len()],
    /// Whether pistol shrimps live in the first burrow. For the viewer.
    #[serde(skip)]
    pub(crate) helped: bool,
    next_id: u32,
    /// Burrows, one for each species of goby, shared by a pair; that of pistol shrimps that live alone has none. The
    /// shrimps live in the first and do the digging there. Saved apart.
    #[serde(skip)]
    pub(crate) burrows: Vec<(Option<FishSpecies>, Burrow)>,
    /// Those that found no place for one in this rockwork.
    #[serde(skip)]
    no_burrow: Vec<Option<FishSpecies>>,
    /// Derived from the geometry and the corals; empty until needed.
    #[serde(skip)]
    chart: Chart,
}

/// As it was written up to version 21 of `.reef`, with the firefish alone.
#[derive(Deserialize)]
pub(crate) struct FishStateV21 {
    fishes: Vec<Fish>,
    imported: Cnp,
    exported: Cnp,
    eaten: Cnp,
    returned: Cnp,
    tally: [Tally; 1],
    next_id: u32,
}

impl From<FishStateV21> for FishState {
    fn from(old: FishStateV21) -> Self {
        Self {
            fishes: old.fishes,
            imported: old.imported,
            exported: old.exported,
            eaten: old.eaten,
            returned: old.returned,
            tally: old.tally.to_vec(),
            suffocated: Default::default(),
            helped: false,
            next_id: old.next_id,
            burrows: Vec::new(),
            no_burrow: Vec::new(),
            chart: Chart::default(),
        }
    }
}

/// The parts of the tank a fish lives on and gives back to.
pub struct Waters<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub salinity_ppt: f32,
    pub light: &'a LightFieldCache,
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
    pub shrimps: &'a mut ShrimpState,
}

/// Whether it lives in a burrow of its own making.
fn digs(species: FishSpecies) -> bool {
    species.traits().habit.shelter == Shelter::Burrow
}

impl FishState {
    /// The rocks were moved. Fishes that lost the hole they lived in (`homeless`) look for another, and
    /// all of them get out of the way.
    pub(crate) fn find_new_homes(
        &mut self,
        homeless: &[bool],
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
    ) {
        // Sand has slid into the burrows
        self.burrows.clear();
        for (i, &homeless) in homeless.iter().enumerate() {
            let f = &self.fishes[i];
            if homeless {
                if let Some(home) = self.home_for(f.species, f.length_m, f.id, f.rng, baked, flow) {
                    self.fishes[i].home = home;
                }
            }
            let f = &mut self.fishes[i];
            f.motion = Motion::default();
            f.pos = f.home.places.first().copied().unwrap_or(f.home.mouth);
        }
    }

    /// A shelter and places for a fish of this species and length, near its kin where that matters.
    fn home_for(
        &self,
        species: FishSpecies,
        length_m: f32,
        id: u32,
        rng: u32,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
    ) -> Option<Territory> {
        let t = species.traits();
        let kin = self
            .fishes
            .iter()
            .find(|o| o.species == species && o.id != id);
        let kin = kin.map(|o| o.home.hole);
        // A hole has to do for the grown fish
        let room = match t.habit.shelter {
            Shelter::Hole => t.max_m,
            Shelter::Crevice | Shelter::Host | Shelter::Sand | Shelter::Burrow => length_m,
        };
        let others = self.fishes.iter().filter(|o| o.id != id);
        let taken: Vec<V3> = others.map(|o| o.home.hole).collect();
        Territory::settle(&t.habit, baked, flow, &self.chart, room, kin, &taken, rng)
    }

    fn tally(&mut self, species: FishSpecies) -> &mut Tally {
        let k = species as usize;
        if self.tally.len() <= k {
            self.tally.resize(k + 1, Tally::default());
        }
        &mut self.tally[k]
    }

    pub fn count(&self, species: FishSpecies) -> usize {
        self.fishes.iter().filter(|f| f.species == species).count()
    }

    /// Put fishes of a species in, or take the largest out, until there are `count` (or as many
    /// as the tank can hold). Needs [`Self::prepare`].
    pub fn set_count(
        &mut self,
        species: FishSpecies,
        count: usize,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        seed: u64,
    ) {
        while self.count(species) > count {
            let largest = (0..self.fishes.len())
                .filter(|&i| self.fishes[i].species == species)
                .max_by(|&a, &b| self.fishes[a].length_m.total_cmp(&self.fishes[b].length_m));
            let f = self.fishes.remove(largest.expect("counted"));
            self.exported.add(f.matter());
        }
        while self.count(species) < count.min(species.traits().most) {
            self.next_id += 1;
            let rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x4f1b_bcdd));
            let spread = unit_24(rng);
            let rank = if self.count(species) == 0 {
                1.0
            } else {
                species.traits().follower
            };
            let length_m = species.traits().stock_m * (ON_SALE + ON_SALE_RANGE * spread) * rank;
            let Some(home) = self.home_for(species, length_m, self.next_id, rng, baked, flow)
            else {
                break;
            };
            let soft = MAKEUP.tissue(species.soft_c_mol(length_m) as f64);
            self.imported.add(soft);
            self.fishes.push(Fish {
                id: self.next_id,
                species,
                length_m,
                soft,
                gut: Cnp::default(),
                waste: Cnp::default(),
                itch: 0.5,
                pos: home.places[0],
                nose: [0.0, 0.0, 1.0],
                breathless: 0.0,
                standing: Default::default(),
                effort: 0.0,
                home,
                motion: Motion::default(),
                moves: 0,
                rng,
            });
        }
    }

    /// Carbon, nitrogen and phosphorus in all fishes (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for f in &self.fishes {
            t.add(f.matter());
        }
        t
    }

    pub fn telemetry(&self, species: FishSpecies) -> FishTelemetry {
        let of_kind = || self.fishes.iter().filter(|f| f.species == species);
        let largest = of_kind().max_by(|a, b| a.length_m.total_cmp(&b.length_m));
        let t = self.tally.get(species as usize).copied();
        let t = t.unwrap_or_default();
        FishTelemetry {
            alive: of_kind().count(),
            length_mm: largest.map_or(0.0, |f| f.length_m * 1000.0),
            fresh_g: largest.map_or(0.0, |f| f.fresh_g()),
            condition: of_kind()
                .map(|f| f.condition())
                .reduce(f32::min)
                .unwrap_or(0.0),
            eaten_g: t.eaten_g,
            cleanings: t.cleanings,
            starved: t.starved,
            suffocated: self.suffocated[species as usize],
            labouring: of_kind()
                .filter(|f| f.effort > SEEN_TO_LABOUR && f.breathless == 0.0)
                .count(),
            gasping: of_kind().filter(|f| f.breathless > 0.0).count(),
        }
    }

    /// Forget where there is open water, after corals have grown or gone.
    pub(crate) fn corals_changed(&mut self) {
        self.chart = Chart::default();
        self.no_burrow.clear();
    }

    /// What the gobies dig, if there are any and a place for it.
    pub fn burrows(&self) -> impl Iterator<Item = &Burrow> {
        self.burrows.iter().map(|b| &b.1)
    }

    pub fn burrow(&self, of: FishSpecies) -> Option<&Burrow> {
        self.burrows.iter().find(|b| b.0 == Some(of)).map(|b| &b.1)
    }

    /// Take the burrow of a save from when all gobies shared one: it is that of the first of them.
    pub(crate) fn set_only_burrow(&mut self, burrow: Option<Burrow>) {
        let first = self.fishes.iter().map(|f| f.species).find(|&s| digs(s));
        self.burrows = burrow.map(|b| (first, b)).into_iter().collect();
    }

    /// The species that have digging to do, where no `shrimps` do it for them.
    pub(crate) fn at_work(&self, sand: &SandSurface, shrimps: bool) -> Vec<FishSpecies> {
        let own = self.burrows.iter().skip(shrimps as usize);
        let at_work = own.filter(|b| b.1.needs_work(sand));
        at_work.filter_map(|b| b.0).collect()
    }

    /// The burrow of the pistol shrimps, and the gobies that live in it.
    pub(crate) fn den<'a>(
        &'a self,
        baked: &'a BakedAquascape,
        sand: &SandSurface,
        light: f32,
    ) -> Option<Den<'a>> {
        let (of, burrow) = self.burrows.first().filter(|_| self.is_prepared())?;
        let gobies = self.fishes.iter().filter(|f| Some(f.species) == *of);
        Some(Den {
            burrow,
            baked,
            chart: &self.chart,
            works: burrow.needs_work(sand),
            day: light > DAYLIGHT,
            gobies: gobies
                .map(|f| Guard {
                    pos: f.pos,
                    nose: f.nose,
                    length_m: f.length_m,
                    watches: f.motion.at_ease()
                        && burrow.is_near(f.pos[0], f.pos[2], GUARDS * f.length_m),
                })
                .collect(),
        })
    }

    /// Take the sand as it lies now, if there is a burrow in it.
    pub(crate) fn follow_sand(&mut self, baked: &BakedAquascape, sand: &SandSurface) {
        if !self.burrows.is_empty() {
            self.chart.follow_ground(baked, sand, |x, z| {
                self.burrows.iter().any(|b| b.1.is_near(x, z, BY_BURROW_M))
            });
        }
    }

    /// The gobies dig their burrows under a rock by day, and live in them once they are deep enough. Pistol shrimps
    /// (`shrimps`, their lengths in m) take over the digging in the first one, or make one of their own.
    pub(crate) fn dig(
        &mut self,
        baked: &BakedAquascape,
        sand: &mut SandSurface,
        shrimps: &[f32],
        light_mult: f32,
        dt_s: f32,
    ) {
        for of in FishSpecies::ALL.into_iter().filter(|&s| digs(s)) {
            let Some(f) = self.fishes.iter().find(|f| f.species == of) else {
                continue;
            };
            if self.burrow(of).is_some() {
                continue;
            }
            if let Some(alone) = self.burrows.iter_mut().find(|b| b.0.is_none()) {
                // It moves in with the shrimps
                alone.0 = Some(of);
                continue;
            }
            // Room for a grown one
            let length_m = f.length_m.max(GROWN * of.traits().max_m);
            self.begin_burrow(Some(of), length_m, f.id, baked, sand);
        }
        if self.burrows.is_empty() && !shrimps.is_empty() {
            self.begin_burrow(None, SHRIMPS_MAKE_ROOM_M, 1, baked, sand);
        }
        if light_mult > DAYLIGHT {
            for (k, (of, burrow)) in self.burrows.iter_mut().enumerate() {
                let a_day: f32 = if k == 0 && !shrimps.is_empty() {
                    shrimps.iter().map(|&l| shrimp_digs_m3_day(l)).sum()
                } else {
                    let gobies = self.fishes.iter().filter(|f| Some(f.species) == *of);
                    gobies.map(|f| goby_digs_m3_day(f.length_m)).sum()
                };
                burrow.dig(sand, a_day, dt_s);
            }
        }
        self.follow_sand(baked, sand);
        for of in FishSpecies::ALL.into_iter().filter(|&s| digs(s)) {
            let shrimps =
                !shrimps.is_empty() && self.burrows.first().is_some_and(|b| b.0 == Some(of));
            self.live_in_burrow(of, shrimps, baked);
        }
    }

    /// Look for a place for an animal `length_m` long, away from the burrows of the others.
    fn begin_burrow(
        &mut self,
        of: Option<FishSpecies>,
        length_m: f32,
        seed: u32,
        baked: &BakedAquascape,
        sand: &mut SandSurface,
    ) {
        if self.no_burrow.contains(&of) {
            return;
        }
        let others: Vec<&Burrow> = self.burrows().collect();
        match Burrow::find(baked, sand, length_m, seed, &others) {
            Some(mut b) => {
                b.begin(baked, sand);
                self.burrows.push((of, b));
            }
            None => self.no_burrow.push(of),
        }
    }

    /// Where the gobies of a species hide and keep guard, by the state of their burrow. With `shrimps` in it they do not
    /// leave it alone.
    fn live_in_burrow(&mut self, of: FishSpecies, shrimps: bool, baked: &BakedAquascape) {
        let ground = |x: f32, z: f32| self.chart.sand_y(baked, x, z);
        let burrow = self.burrows.iter().find(|b| b.0 == Some(of));
        let burrow = burrow.map(|b| &b.1);
        let housed = burrow.filter(|b| b.open_to(ground) <= 0.0);
        let dug = |p: V3, near: f32| self.burrows.iter().any(|b| b.1.is_near(p[0], p[2], near));
        let pair = self.fishes.iter().filter(|f| f.species == of).count();
        let gobies = self.fishes.iter_mut().filter(|f| f.species == of);
        for (k, f) in gobies.enumerate() {
            let belly = of.belly_m(f.length_m);
            let aside = beside_m(k, pair, f.length_m);
            let home = &mut f.home;
            if let Some(burrow) = housed {
                home.hole = burrow.at(burrow.lies_at(f.length_m), aside, belly, ground);
                home.mouth = burrow.at(burrow.door_m + 0.7 * f.length_m, 0.0, belly, ground);
                home.out = [burrow.out[0], 0.0, burrow.out[1]];
            } else if burrow.is_some() && home.is_buried(baked, &self.chart) || dug(home.hole, 0.0)
            {
                let top = ground(home.hole[0], home.hole[2]);
                home.hole[1] = top - DIVES * f.length_m;
                home.mouth[1] = home.mouth[1].max(top + belly);
            }
            let Some(burrow) = burrow else {
                continue;
            };
            // On guard on the ramp, and between that off to sift the sand of the tank for food
            let guard = GUARD.map(|s| {
                let s = burrow.door_m + s * (burrow.lip_m - burrow.door_m);
                burrow.at(s, aside, GUARD_OVER * belly, ground)
            });
            home.places.retain(|&p| !dug(p, 0.5 * f.length_m));
            home.places
                .truncate(if shrimps { ELSEWHERE_HELPED } else { ELSEWHERE });
            for p in &mut home.places {
                p[1] = ground(p[0], p[2]) + GUARD_OVER * belly;
            }
            home.places.splice(0..0, guard);
        }
    }

    /// Whether the open water is known ([`Self::prepare`]).
    pub(crate) fn is_prepared(&self) -> bool {
        self.chart.is_drawn()
    }

    /// Whether `f` is the largest of several of its species: the female of a group of clownfish, the
    /// male of a group of anthias.
    pub fn leads(&self, f: &Fish) -> bool {
        let mut kin = self
            .fishes
            .iter()
            .filter(|o| o.species == f.species && o.id != f.id)
            .peekable();
        kin.peek().is_some() && kin.all(|o| f.outranks(o))
    }

    /// Map the open water, unless that is known. `corals` gives the corals as balls, and the crowns
    /// that clownfish may live in, the best first. A fish whose shelter has been overgrown looks for
    /// another.
    pub(crate) fn prepare(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        corals: impl FnOnce() -> (Vec<(V3, f32)>, Vec<(V3, f32)>),
    ) {
        if self.chart.is_drawn() {
            return;
        }
        let (balls, hosts) = corals();
        self.chart = Chart::draw(baked, balls, hosts);
        for i in 0..self.fishes.len() {
            let f = &self.fishes[i];
            let habit = &f.species.traits().habit;
            // What a goby digs is looked after in `dig`
            if self.burrow(f.species).is_some() {
                continue;
            }
            if f.home.is_open(habit, f.length_m, baked, &self.chart) {
                continue;
            }
            let found = self.home_for(f.species, f.length_m, f.id, f.rng, baked, flow);
            // With no other hole left it stays with the old one
            if let Some(home) = found {
                self.fishes[i].home = home;
                self.fishes[i].motion = Motion::default();
            }
        }
    }

    /// Feed, digest, grow, and visit the cleaners. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(&mut self, tank: &mut Waters, light_mult: f32, dt_s: f32, flux: &mut [f32]) {
        let days = dt_s / SECONDS_PER_DAY;
        let mut fishes = std::mem::take(&mut self.fishes);
        let open_o2 = tank.chem.mean_water(tank.flow)[SP_O2];
        shoal::rank(&mut fishes);
        for f in &mut fishes {
            if dt_s >= VIEWER_STEP_S {
                // Too fast for the viewer: at its place by day, in its hole at night
                f.moves = f.moves.wrapping_add(1);
                f.motion = Motion::default();
                let day = light_mult > DAYLIGHT;
                f.pos = if day { f.home.places[0] } else { f.home.hole };
                f.nose = f.home.out;
            }
            let air = air(f, tank, open_o2);
            let [needs, falls] = f.species.traits().breathes;
            f.breathless = ((needs - air) / (needs - falls)).max(0.0);
            f.effort = ((BREATHES_EASY - air) / (BREATHES_EASY - needs)).clamp(0.0, 1.0);
            if let Some(browse) = f.species.traits().grazes {
                self.graze(f, browse, tank, light_mult, days);
            }
        }
        let before: Vec<[Cnp; 2]> = fishes.iter().map(|f| [f.gut, f.waste]).collect();
        self.feed(&mut fishes, tank, light_mult, days);
        for f in &mut fishes {
            self.hunt(f, tank, light_mult, days);
        }
        for (f, had) in fishes.iter_mut().zip(before) {
            self.bring_food(f, had, tank);
        }
        for f in &mut fishes {
            self.metabolize(f, tank, days, flux);
            self.be_cleaned(f, tank, light_mult, days);
        }
        fishes.retain_mut(|f| {
            let risk = SUFFOCATE_PER_DAY * f.breathless.powi(2) * days;
            let suffocates = risk > 0.0 && f.random() < 1.0 - (-risk).exp();
            let alive = f.condition() > STARVED && !suffocates;
            if !alive {
                if suffocates {
                    self.suffocated[f.species as usize] += 1;
                } else {
                    self.tally(f.species).starved += 1;
                }
                let below = ground_below(tank.baked, f.pos, 0.5);
                tank.shrimps.lay_out_fish(
                    f.species,
                    f.matter(),
                    f.length_m,
                    below,
                    f.nose,
                    tank.baked,
                );
                self.returned.add(f.matter());
            }
            alive
        });
        self.fishes = fishes;
    }

    /// All snap at the drifting food at once, so in a long step each gets its part of it, whatever its
    /// place in the list.
    fn feed(&mut self, fishes: &mut [Fish], tank: &mut Waters, light_mult: f32, days: f32) {
        // They hunt by eye
        let sight = (light_mult / SEES_WELL).clamp(0.0, 1.0);
        let mol = tank.ecology.detritus_params;
        let seconds = days * SECONDS_PER_DAY;
        let water_l = water_l(tank.baked, tank.flow);
        let mut hungry: Vec<(usize, f32)> = (fishes.iter().enumerate())
            .map(|(i, f)| {
                let size = (f.length_m / HUNTER_M).powi(2);
                (
                    i,
                    f.species.traits().search_l_s * f.standing.finds() * sight * size * seconds
                        / water_l,
                )
            })
            .collect();
        hungry.retain(|&(_, catch)| catch > 0.0);
        // What the full ones leave goes to the others
        while !hungry.is_empty() {
            let drifting = tank.ecology.suspended_detritus_g;
            let all: f32 = hungry.iter().map(|&(_, catch)| catch).sum();
            let part = (1.0 - (-all).exp()) / all.max(1e-12);
            let room = |i: usize| fishes[i].room_g(mol.mol_c_per_g);
            let (full, rest): (Vec<_>, Vec<_>) =
                (hungry.iter()).partition(|&&(i, catch)| drifting * part * catch >= room(i));
            let eat = if full.is_empty() { &rest } else { &full };
            for &(i, catch) in eat {
                let f = &mut fishes[i];
                let g = (drifting * part * catch).min(f.room_g(mol.mol_c_per_g));
                tank.ecology.suspended_detritus_g -= g;
                self.swallow(f, Cnp::of_food(g, &mol), g, DIET_DIGESTED);
            }
            hungry = if full.is_empty() { Vec::new() } else { rest };
        }
    }

    /// A goby carries some of what it has just caught to the shrimps in its burrow. `had` is what was in its gut
    /// and its waste before.
    fn bring_food(&mut self, f: &mut Fish, had: [Cnp; 2], tank: &mut Waters) {
        let shared = self.burrows.first().is_some_and(|b| b.0 == Some(f.species));
        if !shared {
            return;
        }
        let mut caught = [f.gut, f.waste];
        for (new, old) in caught.iter_mut().zip(had) {
            new.add(old.scaled(-1.0));
        }
        let mut food = caught[0];
        food.add(caught[1]);
        let g_c = tank.ecology.detritus_params.mol_c_per_g;
        let part = tank.shrimps.be_brought(food.scaled(BRINGS), g_c) * BRINGS;
        f.gut.add(caught[0].scaled(-part));
        f.waste.add(caught[1].scaled(-part));
        self.returned.add(food.scaled(part));
    }

    fn swallow(&mut self, f: &mut Fish, m: Cnp, dry_g: f32, digest: f64) {
        self.eaten.add(m);
        self.tally(f.species).eaten_g += dry_g as f64;
        f.gut.add(m.scaled(digest));
        f.waste.add(m.scaled(1.0 - digest));
    }

    /// Copepods and other small animals on all rock and sand it can get its mouth to, for the room that
    /// is left. The model follows their density, not their matter, so that comes out of the waste
    /// they live in and feed on.
    fn hunt(&mut self, f: &mut Fish, tank: &mut Waters, light_mult: f32, days: f32) {
        let sight = (light_mult / SEES_WELL).clamp(0.0, 1.0);
        let mol = tank.ecology.detritus_params;
        let room = f.room_g(mol.mol_c_per_g);
        let keen = f.species.traits().hunts * sight;
        if keen * room <= 0.0 {
            return;
        }
        let p = &tank.baked.patches;
        let ground: Vec<usize> = (0..p.len())
            .filter(|&i| {
                let at = p.pos(i);
                let up = p.normal(i);
                let m = PatchMaterial::from_u8(p.material[i]);
                (m == PatchMaterial::SandTop || m == PatchMaterial::LiveRock && !digs(f.species))
                    && self.chart.mouth_reaches(at, up)
            })
            .collect();
        let area: f32 = ground.iter().map(|&i| p.area_m2[i]).sum();
        let gone_over = HUNTED_M2 * keen * (f.length_m / HUNTER_M).powi(2) * days;
        let part = 1.0 - (-gone_over / area.max(1e-6)).exp();
        let e = &mut *tank.ecology;
        let caught = |e: &EcologyState, i: usize| {
            (part * PODS_G_M2 * e.pods_density[i]).min(e.detritus_g_m2[i])
        };
        let offered: f32 = ground.iter().map(|&i| caught(e, i) * p.area_m2[i]).sum();
        let share = (room / offered.max(1e-12)).min(1.0);
        for &i in &ground {
            let g_m2 = share * caught(e, i);
            e.detritus_g_m2[i] -= g_m2;
            e.pods_density[i] = (e.pods_density[i] - g_m2 / PODS_G_M2).max(0.0);
        }
        let g = share * offered;
        self.swallow(f, Cnp::of_food(g, &mol), g, DIET_DIGESTED);
    }

    /// Nori first, then the diatoms and turf on all rock and glass it can get its mouth to, and then
    /// seaweed: what of these its species eats.
    fn graze(
        &mut self,
        f: &mut Fish,
        browse: Browse,
        tank: &mut Waters,
        light_mult: f32,
        days: f32,
    ) {
        let sight = (light_mult / SEES_WELL).clamp(0.0, 1.0);
        let mol = tank.ecology.detritus_params;
        let mut room = f.room_g(mol.mol_c_per_g);
        if sight * room <= 0.0 {
            return;
        }
        let digest = f.species.traits().digest;
        if browse.nori {
            let nori = &mut tank.ecology.life.nori_g;
            let g = (*nori * (1.0 - (-NORI_PER_DAY * sight * days).exp())).min(room);
            *nori -= g;
            room -= g;
            self.swallow(f, Cnp::of_food(g, &mol), g, digest);
        }

        let p = &tank.baked.patches;
        let n = p.len();
        let films = [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO];
        let within = |i: &usize| {
            let (at, up) = (p.pos(*i), p.normal(*i));
            PatchMaterial::from_u8(p.material[*i]) != PatchMaterial::SandTop
                && self.chart.mouth_reaches(at, up)
        };
        let pasture: Vec<usize> = (0..n).filter(within).collect();
        let area: f32 = pasture.iter().map(|&i| p.area_m2[i]).sum();
        let gone_over = GRAZED_M2 * browse.films * (f.length_m / GRAZER_M).powi(2) * sight * days;
        let part = 1.0 - (-gone_over / area.max(1e-6)).exp();
        let e = &mut *tank.ecology;
        let offered: f32 = pasture
            .iter()
            .map(|&i| {
                let film =
                    |a: usize| e.algae_cover[films[a] * n + i] * BITTEN[a] * FILM_G_M2[films[a]];
                part * p.area_m2[i] * (film(0) + film(1) + film(2) + BITTEN[1] * e.hair_g_m2[i])
            })
            .sum();
        let share = part * (room / offered.max(1e-12)).min(1.0);
        let mut food = Cnp::default();
        let mut dry = 0.0;
        for &i in &pasture {
            for (a, bitten) in films.into_iter().zip(BITTEN) {
                let cover = &mut e.algae_cover[a * n + i];
                let off = *cover * bitten * share;
                *cover -= off;
                let g = (off * FILM_G_M2[a] * p.area_m2[i]) as f64;
                dry += g;
                // Films are built with 70% of the detritus N and P content (see `ecology`)
                food.add(Cnp {
                    c: g * mol.mol_c_per_g as f64,
                    n: g * FILM_NP * mol.mol_n_per_g as f64,
                    p: g * FILM_NP * mol.mol_p_per_g as f64,
                });
            }
            dry += (e.hair_g_m2[i] * BITTEN[1] * share * p.area_m2[i]) as f64;
            food.add(e.take_hair(i, BITTEN[1] * share, p.area_m2[i]));
            e.refresh_cover_sums(i);
        }
        room -= dry as f32;
        self.swallow(f, food, dry as f32, digest);

        if !browse.seaweed {
            return;
        }
        // Tough fronds only when it is still hungry, a bite here and there
        let tank_mid = [0.5 * tank.baked.field.tank.length_x, 0.0, 0.0];
        let bite = SEAWEED_SHARE * room.max(0.0) * (1.0 - (-SEAWEED_PER_DAY * sight * days).exp());
        let got = tank.macroalga.browse(
            tank_mid,
            ANYWHERE_M,
            bite,
            Grazer::Fish,
            tank.baked,
            tank.light,
        );
        self.swallow(f, got, got.c as f32 / mol.mol_c_per_g, digest);
    }

    /// Digest, breathe, grow, excrete and defecate.
    fn metabolize(&mut self, f: &mut Fish, tank: &mut Waters, days: f32, flux: &mut [f32]) {
        let cell = open_cell(tank.chem, f, tank.baked);
        let passed = 1.0 - (-(days / GUT_DAYS) as f64).exp();
        let fed = ((f.condition() - STARVED) / (1.0 - STARVED)).clamp(0.0, 1.0);
        let resp = (resting_mol_c_day(f.species.fresh_mass_g(f.length_m), tank.temp_c[cell])
            * ACTIVE
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * breath_left(f)
            * f.standing.breathes()
            * days) as f64;
        let nh3 = tank.chem.nh3_mg_l(cell, tank.temp_c[cell]);
        let resp = resp + f.soft.c * nh3_wasting(nh3, NH3_LC50_FISH, STARVED, days);
        let body = Body {
            soft: &mut f.soft,
            gut: &mut f.gut,
            waste: &mut f.waste,
            makeup: MAKEUP,
        };
        let full = FULL as f64 * f.species.soft_c_mol(f.length_m) as f64;
        let (out, feces) = body.digest(passed, resp, full);
        let mut water = Surroundings {
            flux,
            n_bulk: tank.chem.bulk_dims.len(),
            cell,
        };
        water.take_up(out, 0.0);

        // A well-filled fish gets longer
        let filled = ((f.condition() - 1.0) / WELL_FILLED).clamp(0.0, 1.0);
        let left = (f.species.traits().max_m - f.length_m).max(0.0);
        f.length_m += left
            * (1.0
                - (-f.species.traits().growth_per_year / DAYS_PER_YEAR
                    * days
                    * filled
                    * f.standing.grows())
                .exp());

        // A roaming fish leaves them anywhere
        let spot = match f.species.traits().habit.shelter {
            Shelter::Hole => f.home.places[0],
            Shelter::Crevice | Shelter::Host | Shelter::Sand | Shelter::Burrow => {
                let (n, any) = (f.home.places.len(), f.random());
                f.home.places[((any * n as f32) as usize).min(n - 1)]
            }
        };
        let near = DROP_NEAR + DROP_RANGE * f.random();
        let turn = std::f32::consts::TAU * f.random();
        let at = [
            spot[0] + DROP_M * near * turn.cos(),
            spot[1],
            spot[2] + DROP_M * near * turn.sin(),
        ];
        let below = ground_below(tank.baked, at, DROP_ASIDE_M);
        drop_waste(
            tank.ecology,
            tank.macroalga,
            tank.baked,
            tank.flow,
            below,
            feces,
        );
        self.returned.add(out);
        self.returned.add(feces);
    }

    fn be_cleaned(&mut self, f: &mut Fish, tank: &mut Waters, light_mult: f32, days: f32) {
        f.itch += (1.0 - f.itch) * (1.0 - (-days / ITCH_DAYS).exp());
        let rate = CLEANINGS_PER_DAY * light_mult.clamp(0.0, 1.0) * f.itch;
        if f.random() > 1.0 - (-rate * days).exp() {
            return;
        }
        let slime = f.soft.scaled(SLIME * f.itch as f64);
        if tank.shrimps.clean(slime, f.random()) {
            f.soft.add(slime.scaled(-1.0));
            self.returned.add(slime);
            f.itch *= ITCH_LEFT;
            self.tally(f.species).cleanings += 1;
        }
    }

    /// Frame-rate swimming for the viewer, on its own copy of the tank.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance_visual(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        light: f32,
        food_g: f32,
        threats: &[(V3, f32)],
        works: &[FishSpecies],
        cleaners: &[Station],
        water: &Water,
        dt_real_s: f32,
    ) {
        let dt = dt_real_s.clamp(0.0, LONGEST_FRAME_S);
        if !self.chart.is_drawn() || dt == 0.0 {
            return;
        }
        shoal::rank(&mut self.fishes);
        let ground = |x: f32, z: f32| self.chart.sand_y(baked, x, z);
        let housed = self.burrows.iter().filter(|b| b.1.open_to(ground) <= 0.0);
        let housed: Vec<FishSpecies> = housed.filter_map(|b| b.0).collect();
        for i in 0..self.fishes.len() {
            let others = self.fishes.iter().filter(|o| o.id != self.fishes[i].id);
            let taken: Vec<u32> = others.filter_map(|o| o.motion.host()).collect();
            // The one that has been here longer goes first
            let others = self.fishes.iter().filter(|o| o.id < self.fishes[i].id);
            let others: Vec<_> = others.map(|o| (o.pos, o.length_m)).collect();
            let of = self.fishes[i].species;
            let strangers = self.fishes.iter().filter(|o| o.species != of);
            let strangers: Vec<_> = strangers.map(|o| (o.pos, o.length_m)).collect();
            let shoal = self.shoal_of(i);
            let sea = Sea {
                baked,
                flow,
                chart: &self.chart,
                light,
                food_g,
                threats,
                cleaners,
                taken: &taken,
                water,
                others: &others,
                strangers: &strangers,
                shoal: shoal.as_ref(),
            };
            let species = self.fishes[i].species;
            let burrow = self.burrows.iter().find(|b| b.0 == Some(species));
            let burrow = burrow.map(|b| &b.1);
            let kin = |fishes: &[Fish]| fishes.iter().filter(|f| f.species == species).count();
            let (side, pair) = (kin(&self.fishes[..i]), kin(&self.fishes));
            let f = &mut self.fishes[i];
            let mut me = Swimmer {
                id: f.id,
                length_m: f.length_m,
                belly_m: f.species.belly_m(f.length_m),
                itch: f.itch,
                bullied: f.standing.bullied,
                shape: f.species.traits().shape,
                burrow,
                helped: self.helped && self.burrows.first().is_some_and(|b| b.0 == Some(species)),
                housed: housed.contains(&species),
                works: works.contains(&species),
                beside_m: beside_m(side, pair, f.length_m),
                habit: &f.species.traits().habit,
                home: &f.home,
                pos: &mut f.pos,
                nose: &mut f.nose,
            };
            // Small steps, for the darts
            let n = (dt / DART_STEP_S).ceil().max(1.0) as usize;
            for _ in 0..n {
                f.motion.advance(&mut me, &sea, dt / n as f32);
            }
        }
    }

    /// What fish `i` sees of its shoal, if it has one.
    fn shoal_of(&self, i: usize) -> Option<Shoal> {
        let me = &self.fishes[i];
        if !me.species.traits().habit.schools {
            return None;
        }
        let kin = || self.fishes.iter().filter(|o| o.species == me.species);
        let first = kin().find(|f| self.leads(f))?;
        Some(Shoal {
            leader: (first.id != me.id).then(|| first.motion.as_leader()),
            mates: kin()
                .filter(|o| o.id != me.id)
                .map(|o| o.motion.as_mate(o.id, o.pos, o.standing.bullied))
                .collect(),
            chases_s: me.standing.chases_s,
        })
    }

    /// Give fish `k` a fright: it darts into its hole.
    pub fn startle(&mut self, k: usize) {
        if let Some(f) = self.fishes.get_mut(k) {
            f.motion.startle();
        }
    }

    /// Send fish `k` to a cleaner shrimp now, if there is one.
    pub fn seek_cleaner(&mut self, k: usize) {
        if let Some(f) = self.fishes.get_mut(k) {
            f.motion.seek_cleaner();
        }
    }

    /// Take over where the viewer has moved each fish, unless the simulation has moved it since.
    pub fn adopt_motion(&mut self, from: &[Fish]) {
        /// A burrow moves a little as sand slides into it (m).
        const SAME_M: f32 = 0.01;
        let at_home = |o: &Fish, f: &Fish| dist(o.home.hole, f.home.hole) < SAME_M;
        for f in &mut self.fishes {
            let same = |o: &&Fish| o.id == f.id && o.moves == f.moves && at_home(o, f);
            if let Some(o) = from.iter().find(same) {
                f.pos = o.pos;
                f.nose = o.nose;
                f.motion = o.motion.clone();
            }
        }
    }
}

/// Where the `k`-th of `n` that share a burrow keeps, beside its middle (m).
fn beside_m(k: usize, n: usize, length_m: f32) -> f32 {
    /// How far apart they are, in body lengths.
    const APART: f32 = 0.24;
    (k as f32 - 0.5 * (n.max(1) - 1) as f32) * APART * length_m
}

/// Carbon breathed out by a resting reef fish (`mol/day`).
fn resting_mol_c_day(fresh_g: f32, temp_c: f32) -> f32 {
    const BOLTZMANN_EV: f32 = 8.617e-5;
    const ZERO_C: f32 = ZERO_CELSIUS_K as f32;
    const MEASURED_AT_K: f32 = 293.15;
    let warmth = RESP_EV / BOLTZMANN_EV * (1.0 / MEASURED_AT_K - 1.0 / (temp_c + ZERO_C));
    REST_G_C / molar_mass::C * fresh_g.powf(RESP_EXP) * warmth.exp()
}

/// Oxygen in the water that `f` breathes, as a share of what it holds in air. It leaves a corner that
/// has less than the open water (`open_o2`, mol/m3).
fn air(f: &Fish, tank: &Waters, open_o2: f32) -> f32 {
    let cell = open_cell(tank.chem, f, tank.baked);
    let here = tank.chem.conc[SP_O2 * tank.chem.bulk_dims.len() + cell];
    let full = o2_saturation_mol_m3(tank.temp_c[cell], tank.salinity_ppt);
    here.max(open_o2) / full
}

/// Share of the oxygen it needs that it still gets.
fn breath_left(f: &Fish) -> f32 {
    let [needs, falls] = f.species.traits().breathes;
    (1.0 - f.breathless * (needs - falls) / needs).clamp(0.0, 1.0)
}

/// Phosphorus that comes free with `c` mol of carbon of a rotting fish. The rest stays in the bones.
pub(crate) fn flesh_p(c: f64) -> f64 {
    MAKEUP.tissue(c).p * (1.0 - BONY_P)
}

/// The water cell a fish breathes into: its own, unless rock fills that or it lies in the sand; then
/// the one before its hole.
fn open_cell(chem: &BulkChemState, f: &Fish, baked: &BakedAquascape) -> usize {
    let dims = &chem.bulk_dims;
    let (x, y, z) = dims.world_to_clamped_cell(f.pos);
    let buried = f.pos[1] < baked.field.sand_height(f.pos[0], f.pos[2]);
    if !buried && baked.field.eval_rock_sdf(dims.cell_center(x, y, z)) > OPEN_WATER_M {
        return dims.idx(x, y, z);
    }
    let (x, y, z) = dims.world_to_clamped_cell(f.home.mouth);
    dims.idx(x, y, z)
}

/// The patch of ground that something sinking from `p` lands on: the highest below it within
/// `wide` (m), or else the nearest.
fn ground_below(baked: &BakedAquascape, p: V3, wide: f32) -> usize {
    let q = &baked.patches;
    let score = |i: usize| {
        let aside = (q.pos_x[i] - p[0]).hypot(q.pos_z[i] - p[2]);
        let drop = p[1] - q.pos_y[i];
        let over = if drop < 0.0 { 1.0 } else { 0.0 };
        over + aside + DROP_WEIGHT * drop.abs() + if aside > wide { 1.0 } else { 0.0 }
    };
    (0..q.len())
        .filter(|&i| {
            let m = PatchMaterial::from_u8(q.material[i]);
            matches!(m, PatchMaterial::LiveRock | PatchMaterial::SandTop) && q.norm_y[i] > LEVEL
        })
        .map(|i| (score(i), i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(0, |b| b.1)
}
