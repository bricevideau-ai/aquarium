//! The seaweeds that keepers of reef tanks know best, one sheet each: what they are made of, how fast they live and
//! how they spread. [`crate::seaweed`] runs them. Sources, and what is assumed, are in `docs/sources/seaweeds.md`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeaweedSpecies {
    /// *Halimeda opuntia*: chains of green discs of lime.
    Halimeda,
    /// *Caulerpa racemosa*: bunches of grapes on a runner.
    Racemosa,
    /// *Caulerpa prolifera*: smooth blades on a runner, on rock and sand.
    Prolifera,
    /// *Chaetomorpha linum*: a loose tangle of stiff green threads.
    Chaetomorpha,
    /// *Gracilaria*: a red bush.
    Gracilaria,
    /// *Ulva lactuca*: sea lettuce.
    Ulva,
    /// *Valonia ventricosa*: bubble algae, each bubble a single cell.
    Valonia,
}

pub const N_SEAWEEDS: usize = 7;

/// Who bites: their tastes differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grazer {
    Urchin,
    Fish,
    Crab,
}

/// How a tuft grows out of its spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// It stands up from its foot.
    Upright,
    /// A loose ball that lies on the ground.
    Ball,
    /// A bubble on the rock.
    Bubble,
}

/// How a grown tuft gets company.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spreads {
    /// A runner creeps over everything in its way.
    Runner,
    /// Pieces break off and take hold on open ground.
    Pieces,
    /// Spores or daughter cells settle on open ground, not on crusts and mats.
    Spores,
}

/// All masses are organic dry mass, without lime.
#[derive(Clone, Copy, Debug)]
pub struct SeaweedTraits {
    pub name: &'static str,
    /// Name of its columns in the telemetry.
    pub key: &'static str,
    /// Share of carbon in structural tissue.
    pub carbon: f32,
    /// Share of nitrogen and of phosphorus: no growth below, growth no longer limited above, and full.
    pub nitrogen: [f32; 3],
    pub phosphorus: [f32; 3],
    /// Fastest growth of well-fed tissue, and what is always lost (`1/day`).
    pub growth: f32,
    pub sheds: f32,
    /// Gross photosynthesis in full light, and breath at 25 C (`umol C/g/h`).
    pub pmax: f32,
    pub resp: f32,
    /// Light where photosynthesis starts to saturate (`umol/m^2/s`).
    pub ik: f32,
    /// Fastest uptake (`umol/g/h`) and half-saturation (`umol/L`) of ammonium, nitrate and phosphate.
    pub uptake: [[f32; 2]; 3],
    /// One-sided area (`m^2/g`) and width of a frond, along which the water passes (m).
    pub area: f32,
    pub frond_m: f32,
    /// Lime laid down with each gram of tissue (g).
    pub lime: f32,
    /// How well urchins, fishes and crabs like it, against 1 for the best.
    pub liked: [f32; 3],
    pub form: Form,
    /// Mass of a tuft as bought, of a new one that has just taken hold, and the most that one grows to (g).
    pub bought_g: f32,
    pub young_g: f32,
    pub full_g: f32,
    /// Height (a ball or bubble: width) and width of a full one (m), and the power of its mass that they go with.
    pub full_m: [f32; 2],
    pub slender: f32,
    pub spreads: Spreads,
    /// From this share of a full one on it spreads, so often a day at best, and so far away (m).
    pub spreads_from: f32,
    pub spreads_per_day: f32,
    pub reach_m: [f32; 2],
    /// Room that a tuft keeps to others (m).
    pub spacing_m: f32,
    /// It takes hold on sand too, and only on ground at least this level (y of the normal).
    pub on_sand: bool,
    pub level: f32,
    /// Now and then a whole plant turns into gametes overnight and is gone in the morning.
    pub spawns: bool,
    /// Pieces that the viewer puts in at most.
    pub most: usize,
}

const HALIMEDA: SeaweedTraits = SeaweedTraits {
    name: "Halimeda",
    key: "halimeda",
    carbon: 0.40,
    nitrogen: [0.010, 0.027, 0.040],
    phosphorus: [0.0003, 0.0010, 0.0025],
    growth: 0.055,
    sheds: 0.010,
    pmax: 290.0,
    resp: 30.0,
    ik: 100.0,
    uptake: [[12.0, 3.0], [6.0, 3.0], [0.6, 0.5]],
    area: 0.0065,
    frond_m: 0.008,
    lime: 1.86,
    liked: [0.15, 0.05, 0.20],
    form: Form::Upright,
    bought_g: 0.8,
    young_g: 0.06,
    full_g: 4.0,
    full_m: [0.09, 0.10],
    slender: 0.38,
    spreads: Spreads::Pieces,
    spreads_from: 0.25,
    spreads_per_day: 0.10,
    reach_m: [0.03, 0.09],
    spacing_m: 0.045,
    on_sand: false,
    level: 0.0,
    spawns: true,
    most: 6,
};

const RACEMOSA: SeaweedTraits = SeaweedTraits {
    name: "Grape Caulerpa",
    key: "caulerpa_racemosa",
    carbon: 0.32,
    nitrogen: [0.017, 0.052, 0.060],
    phosphorus: [0.0006, 0.0015, 0.0040],
    growth: 0.090,
    sheds: 0.006,
    pmax: 230.0,
    resp: 29.0,
    ik: 100.0,
    uptake: [[40.0, 10.0], [20.0, 10.0], [2.0, 1.0]],
    area: 0.012,
    frond_m: 0.006,
    lime: 0.0,
    liked: [0.35, 0.35, 0.5],
    form: Form::Upright,
    bought_g: 0.10,
    young_g: 0.040,
    full_g: 0.12,
    full_m: [0.055, 0.045],
    slender: 0.33,
    spreads: Spreads::Runner,
    spreads_from: 0.40,
    spreads_per_day: 0.40,
    reach_m: [0.020, 0.045],
    spacing_m: 0.028,
    on_sand: true,
    level: -0.6,
    spawns: true,
    most: 6,
};

const PROLIFERA: SeaweedTraits = SeaweedTraits {
    name: "Blade Caulerpa",
    key: "caulerpa_prolifera",
    pmax: 200.0,
    resp: 24.0,
    ik: 45.0,
    area: 0.020,
    frond_m: 0.018,
    bought_g: 0.18,
    young_g: 0.080,
    full_g: 0.26,
    full_m: [0.11, 0.05],
    slender: 0.45,
    spreads_per_day: 0.25,
    reach_m: [0.022, 0.050],
    spacing_m: 0.030,
    level: -0.2,
    ..RACEMOSA
};

const CHAETOMORPHA: SeaweedTraits = SeaweedTraits {
    name: "Chaetomorpha",
    key: "chaetomorpha",
    carbon: 0.32,
    nitrogen: [0.006, 0.012, 0.035],
    phosphorus: [0.0002, 0.0005, 0.0020],
    growth: 0.120,
    sheds: 0.006,
    pmax: 420.0,
    resp: 30.0,
    ik: 90.0,
    uptake: [[62.0, 14.0], [17.0, 14.0], [21.5, 10.4]],
    area: 0.010,
    frond_m: 0.0005,
    lime: 0.0,
    liked: [0.3, 0.3, 0.4],
    form: Form::Ball,
    bought_g: 2.0,
    young_g: 2.0,
    full_g: 20.0,
    full_m: [0.185, 0.185],
    slender: 1.0 / 3.0,
    spreads: Spreads::Pieces,
    spreads_from: 0.6,
    spreads_per_day: 0.05,
    reach_m: [0.10, 0.24],
    spacing_m: 0.05,
    on_sand: true,
    level: 0.5,
    spawns: false,
    most: 4,
};

const GRACILARIA: SeaweedTraits = SeaweedTraits {
    name: "Gracilaria",
    key: "gracilaria",
    carbon: 0.30,
    nitrogen: [0.008, 0.020, 0.050],
    phosphorus: [0.0004, 0.0010, 0.0030],
    growth: 0.075,
    sheds: 0.010,
    pmax: 290.0,
    resp: 22.0,
    ik: 150.0,
    uptake: [[30.0, 15.0], [37.0, 61.5], [2.0, 1.5]],
    area: 0.007,
    frond_m: 0.002,
    lime: 0.0,
    liked: [1.0, 0.8, 0.8],
    form: Form::Upright,
    bought_g: 1.0,
    young_g: 0.05,
    full_g: 7.0,
    full_m: [0.15, 0.15],
    slender: 0.36,
    spreads: Spreads::Pieces,
    spreads_from: 0.25,
    spreads_per_day: 0.06,
    reach_m: [0.05, 0.20],
    spacing_m: 0.070,
    on_sand: false,
    level: 0.2,
    spawns: false,
    most: 6,
};

const ULVA: SeaweedTraits = SeaweedTraits {
    name: "Sea lettuce",
    key: "ulva",
    carbon: 0.30,
    nitrogen: [0.008, 0.020, 0.050],
    phosphorus: [0.0001, 0.00025, 0.0025],
    growth: 0.200,
    sheds: 0.030,
    pmax: 600.0,
    resp: 45.0,
    ik: 55.0,
    uptake: [[35.0, 20.0], [15.0, 10.0], [8.8, 3.65]],
    area: 0.030,
    frond_m: 0.050,
    lime: 0.0,
    liked: [0.9, 1.0, 1.0],
    form: Form::Upright,
    bought_g: 0.30,
    young_g: 0.010,
    full_g: 1.6,
    full_m: [0.15, 0.16],
    slender: 0.45,
    spreads: Spreads::Spores,
    spreads_from: 0.25,
    spreads_per_day: 0.25,
    reach_m: [0.05, 0.40],
    spacing_m: 0.060,
    on_sand: false,
    level: 0.0,
    spawns: false,
    most: 6,
};

const VALONIA: SeaweedTraits = SeaweedTraits {
    name: "Bubble algae",
    key: "valonia",
    carbon: 0.30,
    nitrogen: [0.008, 0.013, 0.017],
    phosphorus: [0.0003, 0.0007, 0.0012],
    growth: 0.055,
    sheds: 0.004,
    pmax: 150.0,
    resp: 14.0,
    ik: 100.0,
    uptake: [[8.0, 2.5], [4.0, 5.0], [0.4, 0.4]],
    area: 0.0040,
    frond_m: 0.012,
    lime: 0.0,
    liked: [0.4, 0.5, 1.0],
    form: Form::Bubble,
    bought_g: 0.025,
    young_g: 0.0012,
    full_g: 0.16,
    full_m: [0.025, 0.025],
    slender: 1.0 / 3.0,
    spreads: Spreads::Spores,
    spreads_from: 0.10,
    spreads_per_day: 0.20,
    reach_m: [0.010, 0.050],
    spacing_m: 0.010,
    on_sand: false,
    level: -0.8,
    spawns: false,
    most: 10,
};

impl SeaweedSpecies {
    pub const ALL: [Self; N_SEAWEEDS] = [
        Self::Halimeda,
        Self::Racemosa,
        Self::Prolifera,
        Self::Chaetomorpha,
        Self::Gracilaria,
        Self::Ulva,
        Self::Valonia,
    ];

    pub const fn traits(self) -> &'static SeaweedTraits {
        match self {
            Self::Halimeda => &HALIMEDA,
            Self::Racemosa => &RACEMOSA,
            Self::Prolifera => &PROLIFERA,
            Self::Chaetomorpha => &CHAETOMORPHA,
            Self::Gracilaria => &GRACILARIA,
            Self::Ulva => &ULVA,
            Self::Valonia => &VALONIA,
        }
    }
}

impl SeaweedTraits {
    /// Height and width of a tuft of `g` grams (m).
    pub fn size_m(&self, g: f32) -> [f32; 2] {
        let k = (g / self.full_g).max(0.0).powf(self.slender);
        self.full_m.map(|m| m * k)
    }

    pub(crate) fn likes(&self, grazer: Grazer) -> f32 {
        self.liked[grazer as usize]
    }
}
