//! The fishes, one sheet each: how large they get, what they eat and how they live. [`crate::fish`] runs them.

use crate::fish_swim::Habit;
use reef_procgen::fish_rig::Shape;
use serde::{Deserialize, Serialize};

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
    pub(crate) films: f32,
    pub(crate) nori: bool,
    pub(crate) seaweed: bool,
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
    pub(crate) follower: f32,
    /// Most of them that the tank takes in. Firefish live in pairs and fight others of their kind,
    /// and so do tangs.
    pub most: usize,
    /// Fresh mass (g) = `a * L^b`, L in cm from the snout to the end of the tail.
    pub mass: [f32; 2],
    /// Growth in length: share of the way to its full size per year when well fed (assumed).
    pub growth_per_year: f32,
    /// Most it eats per day (g dry at 1 g fresh, with the exponent of its respiration; assumed).
    pub(crate) ration: f32,
    /// Share that it digests of what it grazes or catches itself (assumed; [`DIET_DIGESTED`] of dry
    /// food, much less of algae).
    pub(crate) digest: f64,
    /// Water (L) that a hungry one of 6 cm clears of food per second in full light: 1.2 for anthias
    /// in a flume (Genin et al. 2024), a little less for the others and tangs (assumed); none for those
    /// that do not take food from the water.
    pub(crate) search_l_s: f32,
    /// Oxygen (share of what the water holds in air) below which it cannot breathe as much as it
    /// needs, and at which it loses its balance.
    pub breathes: [f32; 2],
    /// It grazes films, nori or seaweed.
    pub(crate) grazes: Option<Browse>,
    /// It picks copepods and other small animals off rock and sand, on this area relative to a
    /// mandarin of its length (assumed).
    pub(crate) hunts: f32,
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
}
