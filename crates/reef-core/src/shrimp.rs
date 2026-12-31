//! Cleaner shrimps of the genus *Lysmata*: the scarlet cleaner (*L. amboinensis*), the fire shrimp
//! (*L. debelius*) and the peppermint shrimp (*L. wurdemanni*); and the coral banded shrimp (*Stenopus
//! hispidus*). A pistol shrimp (*Alpheus bellulus*), which digs, shares their life; what it does in its burrow is in
//! [`crate::shrimp_den`].
//!
//! They live on what falls their way: food drifting in the water, detritus, the dead, and now and
//! then a *Stomatella*; *L. amboinensis* also picks parasites and slime off fishes. Food passes through the gut; a
//! shrimp absorbs what it needs, breathes out carbon, excretes the nitrogen and phosphorus it does
//! not build in and drops the rest. Its shell does not grow: every few weeks, at night, it slips
//! out of it, stretches, and hardens a new one with lime from the water. The empty shell lies about
//! until it is eaten or has rotted and dissolved.
//!
//! Each starts life as a male and later is male and female at once, so any two grown ones breed.
//! Right after a molt one spawns under its tail and carries the eggs until they hatch, just in time
//! for the next molt. The larvae drift for months in the plankton and do not survive in a tank.
//!
//! *L. amboinensis* and *L. debelius* live in pairs. In a larger group the others kill whichever
//! has just molted, until two are left. *L. wurdemanni* lives in crowds.
//!
//! *S. hispidus* is male or female for life, and lives in pairs of one of each. It defends its place: two of one sex
//! fight, and shrimps of other kinds that live near it are killed when they have just molted. It walks and hardly
//! ever swims. That it cleans fishes in the wild is not modelled.
//!
//! In the viewer a cleaner swims over to a fish that holds still for it, clings to its side and picks
//! about for a while (how long is assumed).
//!
//! Carbon, nitrogen and phosphorus are followed exactly ([`ShrimpState::total`]).
//!
//! Sources: sizes, eggs, incubation (12-13 days at 28 C) and ration (3.5% of the fresh mass per
//! day), Tziouveli 2011 (thesis, James Cook University); molts (0.049-0.065 per day) and killing in
//! groups, Wong & Michiels 2011 (Front. Zool. 8, 30); larvae 5-6 months, Fletcher et al. 1995;
//! mating after the molt, Bauer & Holt 1998 (*L. wurdemanni*); oxygen use, Emmerson 1985 (*Palaemon
//! pacificus*, with mass^0.832 and a Q10 of 3 near 30 C). That they eat *Stomatella* is known from
//! aquarium keepers only. *S. hispidus*: molts, incubation and larvae, Gregati et al. 2010; sizes and the half metre
//! that it keeps to, see `docs/sources/shrimps.md`; what it kills is known from keepers. Constants marked "assumed" have no measurement of these species behind
//! them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use reef_kernels::chem::{SP_DOC, SP_O2};
use reef_kernels::rates::q10_from;
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::ecology::{
    leave_waste, EcologyState, SnailAgent, SnailSpecies, DAYLIGHT, LONGEST_FRAME_S, VIEWER_STEP_S,
};
use crate::fish::{flesh_p, Fish, FishSpecies};
use crate::fish_swim::Station;
use crate::light::LightFieldCache;
use crate::macroalga::MacroalgaState;
use crate::matter::{nh3_wasting, Body, Cnp, Makeup, Surroundings, NH3_LC50_INVERTEBRATE};
use crate::random::{roll, unit_24, unit_8};
use crate::rockwork::Moves;
use crate::shrimp_den::{Den, Digging};
use crate::shrimp_swim::{Swim, Water};
use crate::snail_life::{Morsel, Shed};
use crate::urchin::Urchin;
use crate::vec3::{cross, dist, normalize, tangent};
use reef_kernels::ecology::DetritusParams;

/// Fresh mass (g) = `MASS_A * L^3`, L in cm from the eyes to the end of the tail (assumed, usual for
/// slender shrimps).
const MASS_A: f32 = 0.0085;
/// Soft tissue: carbon per fresh mass (`mol/g`), molar C:N and C:P (assumed, usual for shrimps).
const SOFT_C: f32 = 0.0075;
const MAKEUP: Makeup = Makeup {
    c_to_n: 4.4,
    c_to_p: 110.0,
};
/// Calcium carbonate in a hard shell (`mol/g` fresh mass; assumed: 2% of it).
const SHELL_LIME: f32 = 0.0002;
/// Share of the soft tissue's carbon that leaves with a shed shell (assumed).
const SHED: f64 = 0.06;

/// Respiration at 25 C (`mol C/day` at 1 g fresh), its exponent and Q10, and the part left when it
/// starves (assumed).
const RESP: f32 = 0.40 * 24.0 / 32_000.0;
const RESP_EXP: f32 = 0.832;
const RESP_AT_C: f32 = 25.0;
const RESP_Q10: f32 = 3.0;
const RESP_STARVED: f32 = 0.4;
/// Most it eats per day (g dry at 1 g fresh, with the same exponent) and how long food stays in the
/// gut (days, assumed).
const RATION: f32 = 0.035;
const GUT_DAYS: f32 = 0.25;
/// Share digested of drifting food, of detritus, and of flesh (assumed).
const DIGEST_DRIFT: f64 = 0.75;
const DIGEST_DETRITUS: f64 = 0.45;
const DIGEST_FLESH: f64 = 0.85;
/// Share of the food drifting in the tank that a wide-awake 45 mm shrimp gets hold of per day
/// (assumed).
const CATCH_PER_DAY: f32 = 3.0;
const TYPICAL_LENGTH_M: f32 = 0.045;
/// How awake food in the water keeps one that hides (assumed).
const WOKEN_BY_FOOD: f32 = 0.4;
/// Share of the detritus it picks off a patch in passing (assumed).
const PICK: f32 = 0.5;

/// Soft tissue relative to a normal shrimp of its length: the most it stores, and where it dies
/// (assumed).
const FULL: f32 = 1.25;
const STARVED: f32 = 0.5;
/// How far below `FULL` its appetite starts to fall, and what is left of it (assumed).
const APPETITE_RANGE: f32 = 0.1;
const LEAST_APPETITE: f32 = 0.15;

/// Temperature that the days between molts and until eggs hatch are given for; twice as long 10 C cooler
/// (assumed). Small ones molt more often.
const MOLT_AT_C: f32 = 28.0;
const MOLT_Q10: f32 = 2.0;
/// Shortest animal that this holds for, relative to 45 mm, and the condition needed to molt (assumed).
const LEAST_MOLT_SIZE: f32 = 0.3;
const FIT_TO_MOLT: f32 = 0.7;
/// A new shrimp molted so many days ago, and is this far on its way to the next molt, with what chance adds.
const BOUGHT_SINCE_MOLT: f32 = 5.0;
const BOUGHT_MOLT: f32 = 0.2;
const BOUGHT_MOLT_RANGE: f32 = 0.6;
/// Shrimps on sale differ in length: the shortest, and what chance adds.
const ON_SALE: f32 = 0.94;
const ON_SALE_RANGE: f32 = 0.12;
/// Longest step in length at one molt (assumed).
const MOLT_STEP: f32 = 0.06;
/// How long the new shell stays soft, and how fast it takes up lime (days, assumed).
const SOFT_DAYS: f32 = 1.0;
const HARDENING_DAYS: f32 = 0.7;
/// How active it is until then, relative to its usual self (assumed).
const SOFT_ACTIVITY: f32 = 0.1;
/// It takes up no lime below this aragonite saturation, and does so at full speed this far above it
/// (assumed).
const LEAST_SHELL_OMEGA: f32 = 0.8;
const SHELL_OMEGA_RANGE: f32 = 0.7;
/// Chance that a crowd of a pair-living species kills one that has just molted, and that a fierce one kills a
/// shrimp of another kind then (assumed).
const KILLED_AT_MOLT: f32 = 0.5;
/// A fierce shrimp reaches this far from its home (m): *S. hispidus* was not seen to go further. It leaves those
/// alone that are longer than itself by this factor (assumed).
const TERRITORY_M: f32 = 0.5;
const TOO_LARGE: f32 = 1.3;
/// How the number of eggs grows with length, and their share of the soft tissue.
const EGGS_EXP: f32 = 3.6;
const ROE: f64 = 0.08;
/// Part of what it has to spare that goes into roe at once, and the least roe worth laying, relative to a
/// full load (assumed).
const TO_ROE: f64 = 0.5;
const LEAST_ROE: f64 = 0.3;

/// Times a day a hungry shrimp sets out to catch a snail, and the part of it when it is well
/// fed (assumed).
const HUNTS_PER_DAY: f32 = 0.25;
const HUNTS_FED: f32 = 0.2;
/// Condition from which it is well fed, and how far below that it is as hungry as it gets.
const WELL_FED: f32 = 1.1;
const HUNGRY_WITHIN: f32 = 0.3;
/// It easily overpowers a snail up to this share of its own length; a larger one often gets away
/// (assumed).
const EASY_PREY: f32 = 0.30;
const HARD_PREY_LUCK: f32 = 0.35;
/// How close it has to be to reach food (m).
const REACH_M: f32 = 0.025;
/// It walks up closer than that before it stops, relative to it.
const WALKS_UP: f32 = 0.7;
/// Time (s) in which it has cleaned the place where it stands.
const FEEDS_HERE_S: f32 = 20.0;
/// Food that is not worth the way: carbon (mol), and dry mass (g) for the snails.
const CRUMB_MOL_C: f64 = 1e-7;
const CRUMB_G: f32 = 1e-4;

/// The flesh of the dead rots slowly at first, until bacteria have taken hold of it: exp(-1) of it is
/// left after this many days at 21 C, and exp(-(t / FLESH_DAYS)^3) after `t`. Twice as fast 10 C warmer.
/// Fitted to dead fishes in tanks and ponds, see `docs/sources/reef-fishes.md`.
const FLESH_DAYS: f32 = 7.2;
/// The thin skin of a coral, laid bare on all sides, goes faster (assumed).
const CORAL_DAYS: f32 = 2.0;
const FLESH_AT_C: f32 = 21.0;
const FLESH_Q10: f32 = 2.0;
/// It counts as gone after so many times that.
const FLESH_GONE: f32 = 2.2;
/// Oxygen (mol/m3) at which half of what rots is burnt; the rest dissolves (assumed).
const ROT_HALF_O2: f32 = 0.02;
/// What a shed shell loses to rot, and all remains lose of their lime by dissolving (1/day, assumed).
const ROT_PER_DAY: f32 = 0.4;
const DISSOLVE_PER_DAY: f32 = 0.2;
/// A shed shell is gone after this time (days).
const REMAINS_DAYS: f32 = 8.0;
/// Size that the remains of a snail and of a coral are drawn with (m).
const SCRAPS_M: f32 = 0.01;

/// Outings per hour when wide awake, how far they go (m), and walking speed (body lengths per second).
const TRIPS_PER_HOUR: f32 = 6.0;
const TRIP_M: f32 = 0.22;
const WALK_LENGTHS_S: f32 = 0.35;
const TURN_RAD_S: f32 = 2.2;
/// Most outings in one step of the simulation. Slowest pace while it turns, relative to its walk. The way
/// (m) over which it takes on the slope of the next patch, and how near its middle counts as there.
const MOST_OUTINGS: f32 = 24.0;
const TURNING_PACE: f32 = 0.1;
const LEANS_OVER_M: f32 = 0.012;
const THERE_M: f32 = 0.002;
/// Farther than this from its patch (m) it is off the ground.
const ADRIFT_M: f32 = 0.02;
/// How much of its old heading is left after one patch.
const KEEPS_HEADING: f32 = 0.4;
/// Rests (s) at home, away from it and after a swim: at least half of the first two, and up to twice
/// (`RESTS`); after a swim, at least the first and up to the second more (by eye).
const REST_HOME_S: f32 = 25.0;
const REST_AWAY_S: f32 = 6.0;
const RESTS: [f32; 2] = [0.5, 1.5];
const REST_SWUM_S: [f32; 2] = [2.0, 6.0];
/// It may swim to a place this far off (m), this often if it could walk straight there and if it
/// would have to walk round (assumed).
const SWIM_FROM_M: f32 = 0.06;
const SWIM_ALONG: f32 = 0.3;
const SWIM_ROUND: f32 = 0.85;
/// A way this many times as long as the straight line goes round.
const ROUND: f32 = 1.6;
/// Coming down it tries this many places, spread over the nearest so many.
const LANDINGS: usize = 40;
const LANDINGS_AMONG: usize = 400;
/// How soon it flicks away from something that scares it (1/s, assumed).
const FRIGHTS_PER_S: f32 = 2.0;
/// How near a shrimp of another kind may come, in body lengths (assumed).
const TOO_CLOSE: f32 = 0.4;
/// How long a cleaner stays on a fish (s, assumed), and over which part of it it roams (body lengths
/// from the snout).
const CLEANING_S: [f32; 2] = [14.0, 30.0];
const ROAMS: [f32; 2] = [0.27, 0.47];
/// How soon it sets out to a fish that asks (1/s), how fast it goes to and fro on it (rad/s) and how firmly it
/// follows it (1/s; all by eye).
const DECIDES_PER_S: f32 = 0.6;
const ROAMS_RAD_S: f32 = 0.30;
const CLINGS_PER_S: f32 = 5.0;
/// Light (PAR) below which a patch counts as a hideout.
const DARK_PAR: f32 = 25.0;

/// Room for a shrimp (m): its body is this high over the ground, that far from the rock and the sand, from
/// the panes and from the surface.
mod room {
    pub const LEGS_M: f32 = 0.014;
    pub const ROCK_M: f32 = 0.009;
    pub const SAND_M: f32 = 0.008;
    pub const GLASS_M: f32 = 0.012;
    pub const SURFACE_M: f32 = 0.02;
}

/// How a shrimp picks its home: marks for the right light, for a place that faces the front and is near it, for
/// its own kind close by, and for chance (by eye).
mod home {
    /// Light (PAR) of the half-shaded ledge of a cleaner.
    pub const LEDGE_PAR: f32 = 45.0;
    /// The worst that wrong light counts, for one that hides and for a cleaner.
    pub const TOO_BRIGHT: f32 = 2.0;
    pub const WRONG_LIGHT: f32 = 1.5;
    /// Facing the front, for one that hides and for a cleaner, and being near it.
    pub const HIDDEN_FACING: f32 = 0.3;
    pub const FACING: f32 = 0.7;
    pub const FORWARD: f32 = 0.8;
    /// Best distance to its own kind (m), and the least to any (m) with the mark that it costs.
    pub const KIN_M: f32 = 0.05;
    pub const APART_M: f32 = 0.035;
    pub const CROWDED: f32 = 5.0;
    pub const CHANCE: f32 = 0.3;
    /// Steepest ground (y of its normal): it may cling to a wall, but does not hang.
    pub const LEVEL: f32 = 0.1;
}

/// What it does by day, relative to the night, below which it counts as hiding.
const HIDES_BELOW: f32 = 0.3;
/// Ways are searched up to this far (m); ground without room counts as so many times as far.
const FARTHEST_M: f32 = 0.8;
const NO_ROOM: f32 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShrimpSpecies {
    /// Scarlet cleaner shrimp, *L. amboinensis*.
    Amboinensis,
    /// Fire shrimp, *L. debelius*.
    Debelius,
    /// Peppermint shrimp, *L. wurdemanni*.
    Wurdemanni,
    /// Coral banded shrimp, *Stenopus hispidus*.
    Hispidus,
    /// Tiger pistol shrimp, *Alpheus bellulus*.
    Bellulus,
}

/// Everything that tells one species from another.
#[derive(Clone, Copy, Debug)]
pub struct ShrimpTraits {
    pub name: &'static str,
    /// Length (m) from the eyes to the end of the tail: when bought, when it can lay eggs, at most.
    pub stock_m: f32,
    pub mature_m: f32,
    pub max_m: f32,
    /// Lives in pairs and tolerates no third.
    pub pairs: bool,
    /// How active it is by day and by night.
    pub by_day: f32,
    pub by_night: f32,
    /// Days between molts of a 45 mm animal, and until eggs hatch, at 28 C.
    pub molt_days: f32,
    pub hatch_days: f32,
    /// Eggs of a female, and her length (m).
    pub eggs: (f32, f32),
    /// Male or female for life, rather than both at once.
    pub sexes: bool,
    /// Kills shrimps of other kinds near its home.
    pub fierce: bool,
    /// It takes to the water to get about.
    pub swims: bool,
    /// It lives in a burrow of its own making, alone or with gobies ([`crate::shrimp_den`]).
    pub digs: bool,
    /// How far it goes from home (m).
    pub trip_m: f32,
    /// Which snails and hermit crabs it hunts.
    pub prey: &'static [SnailSpecies],
}

/// What the three kinds of *Lysmata* have in common.
const LYSMATA: ShrimpTraits = ShrimpTraits {
    name: "",
    stock_m: 0.0,
    mature_m: 0.0,
    max_m: 0.0,
    pairs: false,
    by_day: 0.1,
    by_night: 1.0,
    molt_days: 15.0,
    hatch_days: 13.0,
    eggs: (1144.0, 0.0429),
    sexes: false,
    fierce: false,
    swims: true,
    digs: false,
    trip_m: TRIP_M,
    prey: &[SnailSpecies::Stomatella],
};

impl ShrimpSpecies {
    pub const ALL: [Self; 5] = [
        Self::Amboinensis,
        Self::Debelius,
        Self::Wurdemanni,
        Self::Hispidus,
        Self::Bellulus,
    ];

    pub fn traits(self) -> &'static ShrimpTraits {
        match self {
            // Stands at its station in the open, day and night
            Self::Amboinensis => &ShrimpTraits {
                name: "Cleaner shrimp",
                stock_m: 0.042,
                mature_m: 0.037,
                max_m: 0.060,
                pairs: true,
                by_day: 0.6,
                ..LYSMATA
            },
            Self::Debelius => &ShrimpTraits {
                name: "Fire shrimp",
                stock_m: 0.038,
                mature_m: 0.034,
                max_m: 0.050,
                pairs: true,
                ..LYSMATA
            },
            Self::Wurdemanni => &ShrimpTraits {
                name: "Peppermint shrimp",
                stock_m: 0.034,
                mature_m: 0.030,
                max_m: 0.050,
                ..LYSMATA
            },
            Self::Hispidus => &ShrimpTraits {
                name: "Coral banded shrimp",
                stock_m: 0.040,
                // Assumed: below the smallest females that carried eggs
                mature_m: 0.032,
                max_m: 0.062,
                pairs: true,
                by_day: 0.1,
                // 25.5 and 22.8 days at 26 C, at about 40 mm
                molt_days: 25.0,
                hatch_days: 19.8,
                eggs: (1025.0, 0.040),
                sexes: true,
                fierce: true,
                swims: false,
                prey: &[
                    SnailSpecies::Stomatella,
                    SnailSpecies::Collonista,
                    SnailSpecies::HermitCrab,
                ],
                ..LYSMATA
            },
            Self::Bellulus => &ShrimpTraits {
                name: "Tiger pistol shrimp",
                stock_m: 0.035,
                mature_m: 0.030,
                max_m: 0.050,
                pairs: true,
                // It works while the goby can see
                by_day: 1.0,
                by_night: 0.1,
                molt_days: 20.0,
                hatch_days: 20.0,
                eggs: (500.0, 0.040),
                sexes: true,
                swims: false,
                digs: true,
                trip_m: 0.10,
                prey: &[],
                ..LYSMATA
            },
        }
    }

    /// Whether it spends the day hidden.
    fn hides(self) -> bool {
        self.traits().by_day < HIDES_BELOW
    }
}

/// Eggs glued under the tail.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clutch {
    pub eggs: u32,
    pub tissue: Cnp,
    /// How far they have developed: 1 = ready to hatch.
    pub ripe: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemainsOf {
    /// An empty shell after a molt.
    Molt(ShrimpSpecies),
    /// A dead shrimp.
    Shrimp(ShrimpSpecies),
    /// A killed snail.
    Snail,
    /// A dead firefish, in a save from before there were other fishes.
    Firefish,
    /// A dead fish.
    Fish(FishSpecies),
    /// Tissue of a dead coral.
    Coral,
    /// An empty shell of an emerald crab.
    CrabMolt,
    /// The cast skin of a hermit crab.
    HermitMolt,
}

impl RemainsOf {
    pub fn fish(self) -> Option<FishSpecies> {
        match self {
            Self::Firefish => Some(FishSpecies::Firefish),
            Self::Fish(species) => Some(species),
            Self::Molt(_)
            | Self::CrabMolt
            | Self::HermitMolt
            | Self::Shrimp(_)
            | Self::Snail
            | Self::Coral => None,
        }
    }

    /// Days until exp(-1) of its flesh is left at 21 C.
    fn rots_in_days(self) -> f32 {
        match self {
            Self::Coral => CORAL_DAYS,
            _ => FLESH_DAYS,
        }
    }

    fn is_flesh(self) -> bool {
        !matches!(self, Self::Molt(_) | Self::CrabMolt | Self::HermitMolt)
    }
}

/// Something dead lying about.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Remains {
    pub of: RemainsOf,
    pub patch: usize,
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    pub length_m: f32,
    pub food: Cnp,
    pub lime_mol: f64,
    /// Age (days).
    pub age: f32,
}

/// A fish that a shrimp cleans, or swims to for that.
#[derive(Clone, Copy, Debug)]
pub struct Client {
    pub fish: u32,
    /// Which side of it: 1 = its `x`.
    pub side: f32,
    /// It clings to it already; seconds until it leaves.
    pub on: bool,
    left_s: f32,
    /// Runs on as it roams over the fish.
    clock: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shrimp {
    pub id: u32,
    pub species: ShrimpSpecies,
    pub length_m: f32,
    /// Soft tissue, ripening eggs inside, digestible food in the gut and the rest of it (`mol`).
    pub soft: Cnp,
    pub roe: Cnp,
    pub gut: Cnp,
    pub waste: Cnp,
    /// Lime in the shell (`mol CaCO3`).
    pub shell_mol: f64,
    pub clutch: Option<Clutch>,
    /// Days since the last molt, and how far along the next is: 1 = due.
    pub since_molt: f32,
    pub molt: f32,
    /// Out to catch a snail.
    pub hunting: bool,
    pub home: usize,
    pub patch_idx: usize,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    /// Patches still to walk over, the next one last.
    pub route: Vec<u32>,
    /// Seconds it still stays where it is.
    pub pause_s: f32,
    /// Set while the viewer has it swimming. Then `patch_idx` is where it will land.
    #[serde(skip)]
    pub swim: Option<Swim>,
    /// Set while the viewer has it cleaning a fish.
    #[serde(skip)]
    pub client: Option<Client>,
    /// Set while the viewer has it in its burrow.
    #[serde(skip)]
    pub den: Option<Digging>,
    /// Times the simulation itself has moved it (rather than the viewer).
    walks: u32,
    rng: u32,
}

impl Shrimp {
    pub fn fresh_g(&self) -> f32 {
        fresh_mass_g(self.length_m)
    }

    /// Soft tissue relative to a normal shrimp of this length.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / soft_c_mol(self.length_m)
    }

    pub fn shell_is_soft(&self) -> bool {
        self.since_molt < SOFT_DAYS
    }

    /// Whether it cleans fishes now.
    fn cleans(&self) -> bool {
        self.species == ShrimpSpecies::Amboinensis && !self.shell_is_soft()
    }

    /// Whether it can lay eggs once grown: every other one where there are two sexes.
    pub fn female(&self) -> bool {
        !self.species.traits().sexes || self.id.is_multiple_of(2)
    }

    fn hunts(&self, prey: SnailSpecies) -> bool {
        self.species.traits().prey.contains(&prey)
    }

    fn mature(&self) -> bool {
        self.length_m >= self.species.traits().mature_m
    }

    fn ration_g_day(&self) -> f32 {
        RATION * self.fresh_g().powf(RESP_EXP)
    }

    /// Dry food (g) that still fits in the gut.
    fn room_g(&self, mol_c_per_g: f32) -> f32 {
        let held = (self.gut.c + self.waste.c) as f32 / mol_c_per_g;
        let wants = ((FULL - self.condition()) / APPETITE_RANGE).clamp(LEAST_APPETITE, 1.0);
        (self.ration_g_day() * GUT_DAYS * wants - held).max(0.0)
    }

    fn swallow(&mut self, m: Cnp, digestible: f64) {
        self.gut.add(m.scaled(digestible));
        self.waste.add(m.scaled(1.0 - digestible));
    }

    fn matter(&self) -> Cnp {
        let mut t = self.soft;
        for m in [self.roe, self.gut, self.waste] {
            t.add(m);
        }
        if let Some(c) = &self.clutch {
            t.add(c.tissue);
        }
        t
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }

    pub(crate) fn rng(&self) -> u32 {
        self.rng
    }

    pub(crate) fn set_rng(&mut self, rng: u32) {
        self.rng = rng;
    }

    /// Outings per hour now, relative to a wide-awake shrimp.
    fn activity(&self, light_mult: f32) -> f32 {
        let day = light_mult.clamp(0.0, 1.0);
        let t = self.species.traits();
        let awake = t.by_night + (t.by_day - t.by_night) * day;
        if self.shell_is_soft() {
            SOFT_ACTIVITY * awake
        } else {
            awake
        }
    }

    fn stand_on(&mut self, patch: usize, baked: &BakedAquascape) {
        let p = &baked.patches;
        let to = at(baked, patch);
        let dir: [f32; 3] = std::array::from_fn(|k| to[k] - self.pos[k]);
        self.patch_idx = patch;
        self.pos = to;
        self.normal = [p.norm_x[patch], p.norm_y[patch], p.norm_z[patch]];
        let l = dist(dir, [0.0; 3]).max(1e-6);
        self.heading = tangent(
            self.normal,
            std::array::from_fn(|k| KEEPS_HEADING * self.heading[k] + dir[k] / l),
        );
    }
}

fn fresh_mass_g(length_m: f32) -> f32 {
    MASS_A * (length_m * 100.0).powi(3)
}

fn soft_c_mol(length_m: f32) -> f32 {
    fresh_mass_g(length_m) * SOFT_C
}

/// Numbers of one species.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShrimpTelemetry {
    pub alive: usize,
    /// Longest one.
    pub length_mm: f32,
    /// Lowest condition of any of them (1 = normal).
    pub condition: f32,
    /// How many carry eggs, and the larvae hatched so far.
    pub with_eggs: usize,
    pub larvae: u32,
    pub molts: u32,
    pub snails_eaten: u32,
    pub starved: u32,
    pub killed: u32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Tally {
    larvae: u32,
    molts: u32,
    snails_eaten: u32,
    starved: u32,
    killed: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShrimpState {
    pub shrimps: Vec<Shrimp>,
    pub remains: Vec<Remains>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten or
    /// killed, and given back to the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    tally: [Tally; ShrimpSpecies::ALL.len()],
    next_id: u32,
    /// Derived from the geometry and the corals; empty until needed.
    #[serde(skip)]
    walkable: Vec<bool>,
    /// Ground that corals stand on, found with `walkable`.
    #[serde(skip)]
    corals: Vec<[f32; 3]>,
}

/// [`ShrimpState`] in saves of versions 17 to 36, with three species.
#[derive(Deserialize)]
pub(crate) struct ShrimpStateV36 {
    shrimps: Vec<Shrimp>,
    remains: Vec<Remains>,
    imported: Cnp,
    exported: Cnp,
    eaten: Cnp,
    returned: Cnp,
    tally: [Tally; 3],
    next_id: u32,
}

impl From<ShrimpStateV36> for ShrimpState {
    fn from(v: ShrimpStateV36) -> Self {
        Self {
            shrimps: v.shrimps,
            remains: v.remains,
            imported: v.imported,
            exported: v.exported,
            eaten: v.eaten,
            returned: v.returned,
            tally: std::array::from_fn(|k| v.tally.get(k).copied().unwrap_or_default()),
            next_id: v.next_id,
            ..Self::default()
        }
    }
}

/// [`ShrimpState`] in saves of versions 37 to 42, without the pistol shrimp.
#[derive(Deserialize)]
pub(crate) struct ShrimpStateV42 {
    shrimps: Vec<Shrimp>,
    remains: Vec<Remains>,
    imported: Cnp,
    exported: Cnp,
    eaten: Cnp,
    returned: Cnp,
    tally: [Tally; 4],
    next_id: u32,
}

impl From<ShrimpStateV42> for ShrimpState {
    fn from(v: ShrimpStateV42) -> Self {
        Self {
            shrimps: v.shrimps,
            remains: v.remains,
            imported: v.imported,
            exported: v.exported,
            eaten: v.eaten,
            returned: v.returned,
            tally: std::array::from_fn(|k| v.tally.get(k).copied().unwrap_or_default()),
            next_id: v.next_id,
            ..Self::default()
        }
    }
}

/// The parts of the tank a shrimp lives on and gives back to.
pub struct Haunt<'a> {
    pub baked: &'a BakedAquascape,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
}

impl ShrimpState {
    /// The rocks were moved, the shrimps on them too. [`Self::find_new_homes`] follows once it is known
    /// where they can walk.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        for s in &mut self.shrimps {
            s.heading = moves.direction(s.patch_idx, s.heading);
            s.home = moves.footing(s.home);
            s.patch_idx = moves.footing(s.patch_idx);
            s.route.clear();
            s.swim = None;
            s.client = None;
        }
        for r in &mut self.remains {
            r.normal = moves.direction(r.patch, r.normal);
            r.patch = moves.footing(r.patch);
        }
        self.walkable.clear();
    }

    /// Those whose home is buried or open to all sides now look for another; all stand on the ground.
    pub(crate) fn find_new_homes(&mut self, baked: &BakedAquascape, light: &LightFieldCache) {
        for k in 0..self.shrimps.len() {
            if !self.walkable[self.shrimps[k].home] {
                let (species, rng) = (self.shrimps[k].species, self.shrimps[k].rng);
                if let Some(home) = self.find_home(species, baked, light, rng) {
                    self.shrimps[k].home = home;
                }
            }
            let s = &mut self.shrimps[k];
            let at = if self.walkable[s.patch_idx] {
                s.patch_idx
            } else {
                s.home
            };
            s.stand_on(at, baked);
        }
    }

    /// Lengths (m) of those that dig.
    pub(crate) fn diggers(&self) -> Vec<f32> {
        let digs = |s: &&Shrimp| s.species.traits().digs;
        self.shrimps
            .iter()
            .filter(digs)
            .map(|s| s.length_m)
            .collect()
    }

    /// Those that dig live at `mouth`, the way into their burrow.
    pub(crate) fn live_at(&mut self, mouth: [f32; 3], baked: &BakedAquascape) {
        /// It has moved when it is this far from where they live (m).
        const MOVED_M: f32 = 0.03;
        let near = (0..baked.patches.len())
            .filter(|&i| self.walkable[i])
            .map(|i| (dist(at(baked, i), mouth), i))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, home)) = near else {
            return;
        };
        for s in &mut self.shrimps {
            let lives = dist(at(baked, s.home), mouth);
            if s.species.traits().digs && s.home != home && lives > far + MOVED_M {
                s.home = home;
                s.stand_on(home, baked);
                s.route.clear();
            }
        }
    }

    pub fn count(&self, species: ShrimpSpecies) -> usize {
        self.shrimps.iter().filter(|s| s.species == species).count()
    }

    /// Add grown shrimps of a species, or take the largest out, until there are `count`.
    pub fn set_count(
        &mut self,
        species: ShrimpSpecies,
        count: usize,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        seed: u64,
    ) {
        while self.count(species) > count {
            let largest = (0..self.shrimps.len())
                .filter(|&i| self.shrimps[i].species == species)
                .max_by(|&a, &b| {
                    self.shrimps[a]
                        .length_m
                        .total_cmp(&self.shrimps[b].length_m)
                });
            let s = self.shrimps.remove(largest.expect("counted"));
            self.exported.add(s.matter());
        }
        while self.count(species) < count {
            self.next_id += 1;
            if species.traits().sexes {
                // Of the sex that is missing for a pair
                let kin = || self.shrimps.iter().filter(|s| s.species == species);
                let females = kin().filter(|s| s.female()).count();
                let want_female = 2 * females <= kin().count();
                if self.next_id.is_multiple_of(2) != want_female {
                    self.next_id += 1;
                }
            }
            let mut rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x2c1b_3c6d));
            let Some(home) = self.find_home(species, baked, light, rng) else {
                break;
            };
            rng = hash_u32(rng ^ 0x5bd1_e995);
            let spread = unit_24(rng);
            let length_m = species.traits().stock_m * (ON_SALE + ON_SALE_RANGE * spread);
            let soft = MAKEUP.tissue(soft_c_mol(length_m) as f64);
            self.imported.add(soft);
            let mut s = Shrimp {
                id: self.next_id,
                species,
                length_m,
                soft,
                roe: Cnp::default(),
                gut: Cnp::default(),
                waste: Cnp::default(),
                shell_mol: (fresh_mass_g(length_m) * SHELL_LIME) as f64,
                clutch: None,
                since_molt: BOUGHT_SINCE_MOLT,
                // Not all in step
                molt: BOUGHT_MOLT + BOUGHT_MOLT_RANGE * unit_8(rng),
                hunting: false,
                home,
                patch_idx: home,
                pos: at(baked, home),
                normal: [0.0, 1.0, 0.0],
                heading: [0.0, 0.0, 1.0],
                route: Vec::new(),
                pause_s: 5.0,
                swim: None,
                client: None,
                den: None,
                walks: 0,
                rng,
            };
            s.stand_on(home, baked);
            // Out of its hole, towards the front of the tank
            s.heading = tangent(s.normal, [spread - 0.5, 0.0, 1.0]);
            self.shrimps.push(s);
        }
    }

    /// Carbon, nitrogen and phosphorus in all shrimps and in what lies dead (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for s in &self.shrimps {
            t.add(s.matter());
        }
        for r in &self.remains {
            t.add(r.food);
        }
        t
    }

    pub fn telemetry(&self, species: ShrimpSpecies) -> ShrimpTelemetry {
        let of_kind = || self.shrimps.iter().filter(|s| s.species == species);
        let t = self.tally[species as usize];
        ShrimpTelemetry {
            alive: of_kind().count(),
            length_mm: of_kind().fold(0.0, |m: f32, s| m.max(s.length_m)) * 1000.0,
            condition: of_kind()
                .map(|s| s.condition())
                .reduce(f32::min)
                .unwrap_or(0.0),
            with_eggs: of_kind().filter(|s| s.clutch.is_some()).count(),
            larvae: t.larvae,
            molts: t.molts,
            snails_eaten: t.snails_eaten,
            starved: t.starved,
            killed: t.killed,
        }
    }

    /// Forget where shrimps can walk, after corals have grown or gone.
    pub(crate) fn corals_changed(&mut self) {
        self.walkable.clear();
    }

    /// Work out where they can walk, unless that is known: not where corals stand. Needed before
    /// [`Self::set_count`] and [`Self::step`].
    pub(crate) fn prepare(&mut self, baked: &BakedAquascape, blocked: &[&[bool]]) {
        if self.walkable.len() == baked.patches.len() {
            return;
        }
        self.refresh_walkable(baked);
        self.corals = (0..baked.patches.len())
            .filter(|&i| blocked.iter().any(|b| b.get(i) == Some(&true)))
            .map(|i| at(baked, i))
            .collect();
        for b in blocked {
            for (w, taken) in self.walkable.iter_mut().zip(b.iter()) {
                *w &= !taken;
            }
        }
    }

    /// Rock and sand with room for a shrimp standing on its long legs.
    fn refresh_walkable(&mut self, baked: &BakedAquascape) {
        let p = &baked.patches;
        let tank = &baked.field.tank;
        self.walkable = (0..p.len())
            .map(|i| {
                let on = at(baked, i);
                let over: [f32; 3] = [
                    on[0] + room::LEGS_M * p.norm_x[i],
                    on[1] + room::LEGS_M * p.norm_y[i],
                    on[2] + room::LEGS_M * p.norm_z[i],
                ];
                let inside = |v: f32, max: f32| v > room::GLASS_M && v < max - room::GLASS_M;
                matches!(
                    PatchMaterial::from_u8(p.material[i]),
                    PatchMaterial::LiveRock | PatchMaterial::SandTop
                ) && baked.field.eval_rock_sdf(over) > room::ROCK_M
                    && over[1] > baked.field.sand_height(over[0], over[2]) + room::SAND_M
                    && over[1] < tank.water_surface_y - room::SURFACE_M
                    && inside(over[0], tank.length_x)
                    && inside(over[2], tank.depth_z)
            })
            .collect();
    }

    /// Where a new shrimp settles: a cleaner on a half-shaded ledge in sight of the front, the
    /// others in the dark; next to its own kind.
    fn find_home(
        &self,
        species: ShrimpSpecies,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        rng: u32,
    ) -> Option<usize> {
        let p = &baked.patches;
        let depth = baked.field.tank.depth_z;
        let kin: Vec<[f32; 3]> = self
            .shrimps
            .iter()
            .filter(|s| s.species == species)
            .map(|s| at(baked, s.home))
            .collect();
        let others: Vec<[f32; 3]> = self.shrimps.iter().map(|s| at(baked, s.home)).collect();
        let score = |i: usize| {
            let q = at(baked, i);
            let par = light.peak_patch_par[i];
            let shade = if species.hides() {
                1.0 - (par / DARK_PAR).min(home::TOO_BRIGHT)
            } else {
                1.0 - ((par - home::LEDGE_PAR) / home::LEDGE_PAR)
                    .abs()
                    .min(home::WRONG_LIGHT)
            };
            let sight = if species.hides() {
                home::HIDDEN_FACING * p.norm_z[i]
            } else {
                home::FACING * p.norm_z[i] + home::FORWARD * q[2] / depth
            };
            let near = kin
                .iter()
                .map(|k| dist(*k, q))
                .reduce(f32::min)
                .map_or(0.0, |d| -(d - home::KIN_M).abs() / home::KIN_M);
            let room = others.iter().all(|o| dist(*o, q) > home::APART_M);
            let h = hash_u32(rng ^ i as u32) & 0xffff;
            shade + sight + near + home::CHANCE * h as f32 / u16::MAX as f32
                - if room { 0.0 } else { home::CROWDED }
        };
        (0..p.len())
            .filter(|&i| {
                self.walkable[i]
                    && PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock
                    // Stands or clings to a wall, but does not hang
                    && p.norm_y[i] > home::LEVEL
            })
            .map(|i| (score(i), i))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    /// Shortest way over the surface from `from` to the first patch that `there` accepts, next
    /// step last. Empty if it is there already, `None` if there is no way.
    fn find_route(
        &self,
        from: usize,
        baked: &BakedAquascape,
        there: impl Fn(usize) -> bool,
    ) -> Option<Vec<u32>> {
        let p = &baked.patches;
        let mut best = vec![f32::MAX; p.len()];
        let mut came = vec![u32::MAX; p.len()];
        // Micrometres, so that they can be ordered
        let mut open = BinaryHeap::from([(Reverse(0u32), from as u32)]);
        best[from] = 0.0;
        while let Some((Reverse(d), i)) = open.pop() {
            let i = i as usize;
            let d = d as f32 * 1e-6;
            if d > best[i] + 1e-5 {
                continue;
            }
            if there(i) {
                let mut route = Vec::new();
                let mut k = i;
                while k != from {
                    route.push(k as u32);
                    k = came[k] as usize;
                }
                return Some(route);
            }
            let first = p.nbr_offsets[i] as usize;
            for (k, &nb) in p.neighbors(i).iter().enumerate() {
                let n = nb as usize;
                // Where something has grown over it, it still finds its way out
                let step = p.nbr_dist_m[first + k] * if self.walkable[n] { 1.0 } else { NO_ROOM };
                if !self.walkable[n] && self.walkable[i] {
                    continue;
                }
                let to = d + step;
                if to < best[n] - 1e-6 && to < FARTHEST_M {
                    best[n] = to;
                    came[n] = i as u32;
                    open.push((Reverse((to * 1e6) as u32), nb));
                }
            }
        }
        None
    }

    /// Decide where shrimp `s` goes next and find the way.
    fn set_out(
        &self,
        s: &mut Shrimp,
        baked: &BakedAquascape,
        ecology: &EcologyState,
        light_mult: f32,
    ) {
        s.route.clear();
        let here = s.pos;
        let near = |i: usize, q: [f32; 3]| dist(at(baked, i), q) < WALKS_UP * REACH_M;
        let resting = s.shell_is_soft() || s.random() > s.activity(light_mult);
        if !resting && s.hunting {
            let prey = ecology
                .snails
                .iter()
                .filter(|n| n.alive && s.hunts(n.species))
                .min_by(|a, b| dist(a.pos, here).total_cmp(&dist(b.pos, here)));
            if let Some(way) =
                prey.and_then(|n| self.find_route(s.patch_idx, baked, |i| near(i, n.pos)))
            {
                s.route = way;
                return;
            }
        }
        let hungry = s.room_g(ecology.detritus_params.mol_c_per_g) > 0.0;
        if !resting && hungry {
            let meal = self
                .remains
                .iter()
                .filter(|r| r.food.c > CRUMB_MOL_C)
                .map(|r| at(baked, r.patch))
                .min_by(|a, b| dist(*a, here).total_cmp(&dist(*b, here)));
            if let Some(way) =
                meal.and_then(|q| self.find_route(s.patch_idx, baked, |i| near(i, q)))
            {
                s.route = way;
                return;
            }
        }
        let goal = if resting {
            s.home
        } else {
            // Of a few places around its home, the one with most to pick up
            let trip_m = s.species.traits().trip_m;
            let home = at(baked, s.home);
            let n = baked.patches.len();
            let mut best = (f32::MIN, s.home);
            for _ in 0..60 {
                let i = ((s.random() * n as f32) as usize).min(n - 1);
                let far = dist(at(baked, i), home);
                if !self.walkable[i] || far > trip_m {
                    continue;
                }
                let food = ecology.detritus_g_m2[i] / (1.0 + ecology.detritus_g_m2[i]);
                let score = food - far / trip_m + 0.5 * s.random();
                if score > best.0 {
                    best = (score, i);
                }
            }
            best.1
        };
        if let Some(way) = self.find_route(s.patch_idx, baked, |i| i == goal) {
            s.route = way;
        }
    }

    /// Forage, digest, molt and breed. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(&mut self, tank: &mut Haunt, light_mult: f32, dt_s: f32, flux: &mut [f32]) {
        let days = dt_s / SECONDS_PER_DAY;
        self.rot(tank, days, flux);
        if self.shrimps.is_empty() {
            return;
        }
        let mut shrimps = std::mem::take(&mut self.shrimps);
        for s in &mut shrimps {
            self.forage(s, tank, light_mult, dt_s);
            self.metabolize(s, tank, days, flux);
        }
        let night = light_mult < DAYLIGHT;
        self.molt_and_breed(&mut shrimps, tank, night, days);
        shrimps.retain(|s| {
            let alive = s.condition() > STARVED;
            if !alive {
                self.tally[s.species as usize].starved += 1;
                self.lay_out(s);
            }
            alive
        });
        self.shrimps = shrimps;
    }

    /// A dead shrimp is left where it stood.
    fn lay_out(&mut self, s: &Shrimp) {
        self.remains.push(Remains {
            of: RemainsOf::Shrimp(s.species),
            patch: s.patch_idx,
            normal: s.normal,
            heading: s.heading,
            length_m: s.length_m,
            food: s.matter(),
            lime_mol: s.shell_mol,
            age: 0.0,
        });
    }

    /// A dead fish sinks to `patch`.
    pub(crate) fn lay_out_fish(
        &mut self,
        species: FishSpecies,
        food: Cnp,
        length_m: f32,
        patch: usize,
        nose: [f32; 3],
        baked: &BakedAquascape,
    ) {
        let p = &baked.patches;
        let normal = [p.norm_x[patch], p.norm_y[patch], p.norm_z[patch]];
        self.eaten.add(food);
        self.remains.push(Remains {
            of: RemainsOf::Fish(species),
            patch,
            normal,
            heading: tangent(normal, nose),
            length_m,
            food,
            lime_mol: 0.0,
            age: 0.0,
        });
    }

    /// The dead that others can eat, as pieces of food, and which of the remains each is.
    pub(crate) fn bodies(&self, food: &DetritusParams) -> Vec<(usize, Morsel)> {
        let grams = |r: &Remains| r.food.c as f32 / food.mol_c_per_g;
        (self.remains.iter().enumerate())
            .filter(|(_, r)| r.of.is_flesh() && grams(r) > CRUMB_G)
            .map(|(k, r)| {
                let (patch, grams) = (r.patch, grams(r));
                (k, Morsel { patch, grams })
            })
            .collect()
    }

    /// Shells that crabs have slipped out of lie about like those of shrimps.
    pub(crate) fn add_crab_molts(&mut self, shed: Vec<Shed>, mol: &DetritusParams) {
        for s in shed {
            let food = Cnp::of_food(s.skin_g, mol);
            self.eaten.add(food);
            self.remains.push(Remains {
                of: if s.species == SnailSpecies::HermitCrab {
                    RemainsOf::HermitMolt
                } else {
                    RemainsOf::CrabMolt
                },
                patch: s.patch,
                normal: s.normal,
                heading: s.heading,
                length_m: s.length_m,
                food,
                lime_mol: s.lime_mol,
                age: 0.0,
            });
        }
    }

    /// Hermit crabs and *Nassarius* have eaten so many grams of some bodies. Flesh holds more
    /// nitrogen than they are made of: the surplus goes into the water.
    pub(crate) fn gnaw(
        &mut self,
        bitten: &[(usize, f32)],
        food: &DetritusParams,
        baked: &BakedAquascape,
        flux: &mut [f32],
    ) {
        for &(k, grams) in bitten.iter().filter(|b| b.1 > 0.0) {
            let r = &mut self.remains[k];
            let kept = Cnp::of_food(grams, food);
            let bite = r.food.scaled((kept.c / r.food.c).min(1.0));
            r.food.add(bite.scaled(-1.0));
            self.returned.add(bite);
            let mut water = Surroundings {
                flux,
                n_bulk: baked.bulk_dims.len(),
                cell: baked.patches.bulk_cell_idx[r.patch] as usize,
            };
            let surplus = Cnp {
                c: 0.0,
                n: bite.n - kept.n,
                p: bite.p - kept.p,
            };
            water.take_up(surplus, 0.0);
        }
    }

    /// Tissue of a coral has come off and lies on surface patch `patch`.
    pub(crate) fn lay_out_coral(&mut self, tissue: Cnp, patch: usize, baked: &BakedAquascape) {
        self.eaten.add(tissue);
        let same = |r: &&mut Remains| r.of == RemainsOf::Coral && r.patch == patch && r.age < 0.5;
        if let Some(r) = self.remains.iter_mut().find(same) {
            r.food.add(tissue);
            return;
        }
        let p = &baked.patches;
        self.remains.push(Remains {
            of: RemainsOf::Coral,
            patch,
            normal: [p.norm_x[patch], p.norm_y[patch], p.norm_z[patch]],
            heading: [1.0, 0.0, 0.0],
            length_m: SCRAPS_M,
            food: tissue,
            lime_mol: 0.0,
            age: 0.0,
        });
    }

    /// Let a cleaner shrimp, chosen by `pick` (0..1), eat `slime` off a fish. Returns whether there
    /// is one that can.
    pub(crate) fn clean(&mut self, slime: Cnp, pick: f32) -> bool {
        let mut able: Vec<&mut Shrimp> = self.shrimps.iter_mut().filter(|s| s.cleans()).collect();
        let n = able.len();
        if n == 0 {
            return false;
        }
        able[((pick * n as f32) as usize).min(n - 1)].swallow(slime, DIGEST_FLESH);
        self.eaten.add(slime);
        true
    }

    /// A goby brings food to the pistol shrimps. Returns which share of it they have room for.
    pub(crate) fn be_brought(&mut self, food: Cnp, g_c: f32) -> f64 {
        let mut fed: Vec<&mut Shrimp> = self.shrimps.iter_mut().collect();
        fed.retain(|s| s.species.traits().digs);
        let room: f64 = fed.iter().map(|s| (s.room_g(g_c) * g_c) as f64).sum();
        if room <= 0.0 || food.c <= 0.0 {
            return 0.0;
        }
        let part = (room / food.c).min(1.0);
        for s in fed {
            let own = (s.room_g(g_c) * g_c) as f64 / room;
            s.swallow(food.scaled(part * own), DIGEST_FLESH);
        }
        self.eaten.add(food.scaled(part));
        part
    }

    /// The water that shrimps swim through.
    pub(crate) fn water<'a>(&'a self, baked: &'a BakedAquascape) -> Water<'a> {
        let corals = &self.corals;
        Water { baked, corals }
    }

    /// The cleaner shrimps as a fish sees them.
    pub(crate) fn stations(&self) -> Vec<Station> {
        self.shrimps
            .iter()
            .filter(|s| s.species == ShrimpSpecies::Amboinensis)
            .map(|s| Station {
                id: s.id,
                pos: s.pos,
                normal: s.normal,
                free: s.cleans() && s.swim.is_none() && s.client.is_none(),
                on: s.client.filter(|c| c.on).map(|c| c.fish),
            })
            .collect()
    }

    /// What lies dead falls apart: shells into detritus, flesh into the water, bones into litter.
    fn rot(&mut self, tank: &mut Haunt, days: f32, flux: &mut [f32]) {
        let n_bulk = tank.chem.bulk_dims.len();
        let dissolves = tank.ecology.detritus_params.doc_yield_frac;
        for r in &mut self.remains {
            let cell = tank.baked.patches.bulk_cell_idx[r.patch] as usize;
            let mut water = Surroundings { flux, n_bulk, cell };
            let was = r.age;
            r.age += days;
            let part = |by: f32| (1.0 - (-by as f64).exp()).clamp(0.0, 1.0);
            let old = if r.of.is_flesh() {
                let pace = q10_from(FLESH_Q10, tank.temp_c[cell], FLESH_AT_C) / r.of.rots_in_days();
                let (from, to) = (was * pace, r.age * pace);
                let mut lost = r.food.scaled(part(to.powi(3) - from.powi(3)));
                if r.of.fish().is_some() {
                    lost.p = flesh_p(lost.c).min(r.food.p);
                }
                r.food.add(lost.scaled(-1.0));
                let o2 = tank.chem.conc[SP_O2 * n_bulk + cell].max(0.0);
                let burnt = (1.0 - dissolves) * o2 / (o2 + ROT_HALF_O2);
                let doc = lost.c * (1.0 - burnt as f64);
                water.give(SP_DOC, doc);
                let burnt = Cnp {
                    c: lost.c - doc,
                    ..lost
                };
                water.take_up(burnt, 0.0);
                self.returned.add(lost);
                to > FLESH_GONE
            } else {
                let lost = r.food.scaled(part(ROT_PER_DAY * days));
                r.food.add(lost.scaled(-1.0));
                leave_waste(tank.ecology, tank.macroalga, tank.baked, r.patch, lost);
                self.returned.add(lost);
                r.age > REMAINS_DAYS
            };
            let old = old || r.food.c < CRUMB_MOL_C;
            let lime = r.lime_mol
                * if old {
                    1.0
                } else {
                    part(DISSOLVE_PER_DAY * days)
                };
            r.lime_mol -= lime;
            water.harden(-lime);
            if old {
                leave_waste(tank.ecology, tank.macroalga, tank.baked, r.patch, r.food);
                self.returned.add(r.food);
                r.age = f32::MAX;
            }
        }
        self.remains.retain(|r| r.age < f32::MAX);
    }

    fn forage(&mut self, s: &mut Shrimp, tank: &mut Haunt, light_mult: f32, dt_s: f32) {
        let days = dt_s / SECONDS_PER_DAY;
        let g_c = tank.ecology.detritus_params.mol_c_per_g;
        let awake = s.activity(light_mult);
        if !s.hunting && !s.shell_is_soft() {
            let hunger = ((WELL_FED - s.condition()) / HUNGRY_WITHIN).clamp(0.0, 1.0);
            let rate = HUNTS_PER_DAY * awake * (HUNTS_FED + (1.0 - HUNTS_FED) * hunger);
            s.hunting = s.random() < 1.0 - (-rate * days).exp();
        }

        // Food in the water brings out even one that hides, but it catches less of it
        let size = (s.length_m / TYPICAL_LENGTH_M).powi(2);
        let reach = CATCH_PER_DAY * size * awake.max(WOKEN_BY_FOOD) * days;
        let drifting = &mut tank.ecology.suspended_detritus_g;
        let g = (*drifting * (1.0 - (-reach).exp())).min(s.room_g(g_c));
        *drifting -= g;
        self.swallow_grams(s, g, DIGEST_DRIFT, tank);

        if dt_s < VIEWER_STEP_S {
            // The viewer walks it at frame rate; here it feeds where it stands
            self.feed_here(s, tank, (dt_s / FEEDS_HERE_S).min(1.0));
            return;
        }
        s.client = None;
        // It ends the step at rest if it is mostly resting
        if s.swim.take().is_some() || (s.route.is_empty() && adrift(s, tank.baked)) {
            s.stand_on(s.patch_idx, tank.baked);
        }
        let outings = TRIPS_PER_HOUR * dt_s / SECONDS_PER_HOUR;
        let n = outings.clamp(1.0, MOST_OUTINGS) as usize;
        for _ in 0..n {
            self.set_out(s, tank.baked, tank.ecology, light_mult);
            while let Some(next) = s.route.pop() {
                s.stand_on(next as usize, tank.baked);
                self.pick_up(s, tank, PICK);
            }
            self.feed_here(s, tank, 1.0);
        }
        if s.species.traits().digs {
            s.stand_on(s.home, tank.baked);
            s.den = None;
        }
        s.walks = s.walks.wrapping_add(1);
        s.pause_s = 0.0;
    }

    /// Eat `g` dry grams of ordinary particles.
    fn swallow_grams(&mut self, s: &mut Shrimp, g: f32, digestible: f64, tank: &Haunt) {
        let mol = tank.ecology.detritus_params;
        let m = Cnp::of_food(g, &mol);
        self.eaten.add(m);
        s.swallow(m, digestible);
    }

    fn pick_up(&mut self, s: &mut Shrimp, tank: &mut Haunt, share: f32) {
        let room = s.room_g(tank.ecology.detritus_params.mol_c_per_g);
        let area = tank.baked.patches.area_m2[s.patch_idx].max(1e-6);
        let lying = &mut tank.ecology.detritus_g_m2[s.patch_idx];
        let g = (share * *lying * area).min(room);
        *lying = (*lying - g / area).max(0.0);
        self.swallow_grams(s, g, DIGEST_DETRITUS, tank);
    }

    /// Catch a snail, eat of what lies dead within reach, pick up detritus.
    fn feed_here(&mut self, s: &mut Shrimp, tank: &mut Haunt, share: f32) {
        let here = s.pos;
        if s.hunting {
            let within = |n: &SnailAgent| n.alive && s.hunts(n.species);
            let prey =
                (tank.ecology.snails.iter()).position(|n| within(n) && dist(n.pos, here) < REACH_M);
            if let Some(k) = prey {
                self.attack(s, k, tank);
            }
        }
        let g_c = tank.ecology.detritus_params.mol_c_per_g;
        let room_c = (s.room_g(g_c) * g_c) as f64;
        let meal = self
            .remains
            .iter_mut()
            .filter(|r| r.food.c > CRUMB_MOL_C)
            .find(|r| dist(at(tank.baked, r.patch), here) < REACH_M);
        if let Some(r) = meal {
            let bite = r.food.scaled((room_c * share as f64 / r.food.c).min(1.0));
            r.food.add(bite.scaled(-1.0));
            // Counted as eaten when it was killed, shed or laid out
            s.swallow(bite, DIGEST_FLESH);
        }
        self.pick_up(s, tank, PICK * share);
    }

    fn attack(&mut self, s: &mut Shrimp, prey: usize, tank: &mut Haunt) {
        s.hunting = false;
        let n = &tank.ecology.snails[prey];
        if n.length_m() > EASY_PREY * s.length_m && s.random() > HARD_PREY_LUCK {
            return;
        }
        let mol = tank.ecology.detritus_params;
        let (g, patch) = (tank.ecology.lose_snail(prey), s.patch_idx);
        let flesh = Cnp::of_food(g, &mol);
        self.eaten.add(flesh);
        self.tally[s.species as usize].snails_eaten += 1;
        self.remains.push(Remains {
            of: RemainsOf::Snail,
            patch,
            normal: s.normal,
            heading: s.heading,
            length_m: SCRAPS_M,
            food: flesh,
            lime_mol: 0.0,
            age: 0.0,
        });
    }

    /// Digest, breathe, grow, harden the shell, excrete and defecate.
    fn metabolize(&mut self, s: &mut Shrimp, tank: &mut Haunt, days: f32, flux: &mut [f32]) {
        let cell = tank.baked.patches.bulk_cell_idx[s.patch_idx] as usize;
        let passed = 1.0 - (-(days / GUT_DAYS) as f64).exp();
        let q10 = q10_from(RESP_Q10, tank.temp_c[cell], RESP_AT_C);
        let fed = ((s.condition() - STARVED) / (1.0 - STARVED)).clamp(0.0, 1.0);
        let resp = (RESP
            * s.fresh_g().powf(RESP_EXP)
            * q10
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * days) as f64;
        let nh3 = tank.chem.nh3_mg_l(cell, tank.temp_c[cell]);
        let resp = resp + s.soft.c * nh3_wasting(nh3, NH3_LC50_INVERTEBRATE, STARVED, days);
        let normal = soft_c_mol(s.length_m) as f64;
        let body = Body {
            soft: &mut s.soft,
            gut: &mut s.gut,
            waste: &mut s.waste,
            makeup: MAKEUP,
        };
        let (out, feces) = body.digest(passed, resp, FULL as f64 * normal);
        let mut water = Surroundings {
            flux,
            n_bulk: tank.chem.bulk_dims.len(),
            cell,
        };
        water.take_up(out, 0.0);

        // Eggs ripen on what it has to spare
        if s.female() && s.mature() && s.soft.c > normal {
            let room = (ROE * normal - s.roe.c).max(0.0);
            let roe = MAKEUP.tissue((TO_ROE * (s.soft.c - normal)).min(room));
            s.roe.add(roe);
            s.soft.add(roe.scaled(-1.0));
        }

        let omega =
            ((tank.chem.omega_arag[cell] - LEAST_SHELL_OMEGA) / SHELL_OMEGA_RANGE).clamp(0.0, 1.0);
        let missing = (s.fresh_g() * SHELL_LIME) as f64 - s.shell_mol;
        let lime = missing.max(0.0) * (1.0 - (-days / HARDENING_DAYS).exp() as f64) * omega as f64;
        s.shell_mol += lime;
        water.harden(lime);

        leave_waste(tank.ecology, tank.macroalga, tank.baked, s.patch_idx, feces);
        self.returned.add(out);
        self.returned.add(feces);
    }

    fn molt_and_breed(
        &mut self,
        shrimps: &mut Vec<Shrimp>,
        tank: &mut Haunt,
        night: bool,
        days: f32,
    ) {
        let mut dead = Vec::new();
        for k in 0..shrimps.len() {
            let species = shrimps[k].species;
            let tally = &mut self.tally[species as usize];
            let kin =
                |(j, o): &(usize, &Shrimp)| *j != k && o.species == species && !dead.contains(j);
            let company = shrimps.iter().enumerate().filter(kin).count();
            let traits = species.traits();
            let female = shrimps[k].female();
            let same_sex = |(_, o): &(usize, &Shrimp)| o.female() == female;
            let mate = shrimps
                .iter()
                .enumerate()
                .filter(kin)
                .filter(|o| !traits.sexes || !same_sex(o))
                .any(|(_, o)| o.mature() && o.since_molt > SOFT_DAYS);
            // Who would kill it when it has just molted
            let rivals = if traits.sexes {
                shrimps.iter().enumerate().filter(kin).any(|o| same_sex(&o))
            } else {
                traits.pairs && company > 1
            };
            let home = at(tank.baked, shrimps[k].home);
            let length_m = shrimps[k].length_m;
            let hunted = shrimps.iter().enumerate().any(|(j, o)| {
                o.species.traits().fierce
                    && o.species != species
                    && !dead.contains(&j)
                    && !o.shell_is_soft()
                    && length_m < TOO_LARGE * o.length_m
                    && dist(at(tank.baked, o.home), home) < TERRITORY_M
            });
            let s = &mut shrimps[k];
            let cell = tank.baked.patches.bulk_cell_idx[s.patch_idx] as usize;
            let warmth = q10_from(MOLT_Q10, tank.temp_c[cell], MOLT_AT_C);
            s.since_molt += days;
            s.molt += days * warmth
                / (traits.molt_days * (s.length_m / TYPICAL_LENGTH_M).max(LEAST_MOLT_SIZE));

            if let Some(c) = &mut s.clutch {
                c.ripe += days * warmth / traits.hatch_days;
                if c.ripe >= 1.0 && night {
                    // The larvae drift off to be eaten, or caught in the pumps
                    tally.larvae += c.eggs;
                    let tissue = c.tissue;
                    leave_waste(
                        tank.ecology,
                        tank.macroalga,
                        tank.baked,
                        s.patch_idx,
                        tissue,
                    );
                    self.returned.add(tissue);
                    s.clutch = None;
                }
                continue;
            }
            if s.molt < 1.0 || !night || s.condition() < FIT_TO_MOLT {
                continue;
            }

            // Out of the old shell
            tally.molts += 1;
            let shed = s.soft.scaled(SHED);
            s.soft.add(shed.scaled(-1.0));
            self.remains.push(Remains {
                of: RemainsOf::Molt(species),
                patch: s.patch_idx,
                normal: s.normal,
                heading: s.heading,
                length_m: s.length_m,
                food: shed,
                lime_mol: std::mem::take(&mut s.shell_mol),
                age: 0.0,
            });
            s.molt = 0.0;
            s.since_molt = 0.0;
            s.hunting = false;
            let slowing = 1.0 - (s.length_m / species.traits().max_m).powi(3);
            let most = s.length_m * (1.0 + MOLT_STEP * slowing.max(0.0));
            let filled = (s.soft.c as f32 / SOFT_C / MASS_A).cbrt() * 0.01;
            s.length_m = s.length_m.max(most.min(filled));

            if (rivals || hunted) && s.random() < KILLED_AT_MOLT {
                tally.killed += 1;
                dead.push(k);
                continue;
            }
            if mate
                && female
                && s.mature()
                && s.roe.c > LEAST_ROE * ROE * soft_c_mol(s.length_m) as f64
            {
                let full = s.roe.c / (ROE * soft_c_mol(s.length_m) as f64);
                let (eggs, laid_by_m) = traits.eggs;
                let eggs = eggs * (s.length_m / laid_by_m).powf(EGGS_EXP) * (full as f32).min(1.0);
                s.clutch = Some(Clutch {
                    eggs: eggs as u32,
                    tissue: std::mem::take(&mut s.roe),
                    ripe: 0.0,
                });
            }
        }
        for &k in dead.iter().rev() {
            let s = shrimps.remove(k);
            self.lay_out(&s);
        }
    }

    /// Frame-rate walk for the viewer, on its own copy of the tank.
    pub(crate) fn advance_visual(
        &mut self,
        baked: &BakedAquascape,
        ecology: &EcologyState,
        light_mult: f32,
        urchins: &[Urchin],
        fishes: &[Fish],
        den: Option<&Den>,
        dt_real_s: f32,
    ) {
        let dt = dt_real_s.clamp(0.0, LONGEST_FRAME_S);
        if self.walkable.len() != baked.patches.len() {
            return;
        }
        let mut shrimps = std::mem::take(&mut self.shrimps);
        let others: Vec<_> = shrimps.iter().map(|s| (s.species, s.pos)).collect();
        let water = Water {
            baked,
            corals: &self.corals,
        };
        let mut diggers = 0;
        for s in &mut shrimps {
            if let Some(den) = den.filter(|_| s.species.traits().digs) {
                s.route.clear();
                crate::shrimp_den::advance(s, diggers, den, dt);
                diggers += 1;
                continue;
            }
            s.den = None;
            if self.tend(s, &water, fishes, dt) {
                continue;
            }
            if let Some(mut swim) = s.swim.take() {
                let flicking = swim.flicking();
                let len = s.length_m;
                if swim.advance(&mut s.pos, &mut s.normal, &mut s.heading, len, dt) {
                    s.swim = Some(swim);
                } else if flicking {
                    s.client = None;
                    self.swim_down(s, &water);
                } else if let Some(c) = &mut s.client {
                    c.on = true;
                } else {
                    let p = &baked.patches;
                    let i = s.patch_idx;
                    s.normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
                    s.heading = tangent(s.normal, s.heading);
                    s.pause_s = REST_SWUM_S[0] + REST_SWUM_S[1] * s.random();
                }
                continue;
            }
            if s.route.is_empty() && adrift(s, baked) {
                // Saved on its way
                self.swim_down(s, &water);
                continue;
            }
            // Large animals and shrimps of another kind that come too close give it a fright
            let strange = others.iter().filter(|o| o.0 != s.species);
            let fright = urchins
                .iter()
                .filter(|u| dist(u.pos, s.pos) < 0.5 * u.diameter_m + 0.5 * s.length_m)
                .map(|u| u.pos)
                .chain(
                    strange
                        .filter(|o| dist(o.1, s.pos) < TOO_CLOSE * s.length_m)
                        .map(|o| o.1),
                )
                .next();
            if let Some(from) = fright {
                if s.random() < 1.0 - (-FRIGHTS_PER_S * dt).exp() {
                    startle(s, &water, from);
                    continue;
                }
            }
            let Some(&next) = s.route.last() else {
                s.pause_s -= dt;
                if s.pause_s <= 0.0 {
                    self.set_out(s, baked, ecology, light_mult);
                    // It rests at home, and picks about for a while elsewhere
                    let long = if s.route.is_empty() {
                        REST_HOME_S
                    } else {
                        REST_AWAY_S
                    };
                    s.pause_s = long * (RESTS[0] + RESTS[1] * s.random());
                    self.maybe_swim(s, &water);
                }
                continue;
            };
            let next = next as usize;
            let p = &baked.patches;
            let to = at(baked, next);
            let dir: [f32; 3] = std::array::from_fn(|k| to[k] - s.pos[k]);
            let left = dist(dir, [0.0; 3]);
            let want = tangent(s.normal, dir);
            let facing: f32 = (0..3).map(|k| want[k] * s.heading[k]).sum();
            // Turn first, then walk
            let side = cross(s.normal, s.heading);
            let off = (0..3).map(|k| want[k] * side[k]).sum::<f32>().atan2(facing);
            let turn = off.clamp(-TURN_RAD_S * dt, TURN_RAD_S * dt);
            let speed = WALK_LENGTHS_S * s.length_m * facing.clamp(TURNING_PACE, 1.0);
            let step = (speed * dt).min(left);
            for k in 0..3 {
                s.pos[k] += dir[k] / left.max(1e-6) * step;
            }
            let n = [p.norm_x[next], p.norm_y[next], p.norm_z[next]];
            let ease = (step / LEANS_OVER_M).min(1.0);
            s.normal = normalize(std::array::from_fn(|k| {
                s.normal[k] + (n[k] - s.normal[k]) * ease
            }));
            s.heading = tangent(
                s.normal,
                std::array::from_fn(|k| s.heading[k] * turn.cos() + side[k] * turn.sin()),
            );
            if left - step < THERE_M {
                s.patch_idx = next;
                s.route.pop();
            }
        }
        self.shrimps = shrimps;
    }

    /// What a cleaner does with a fish that holds still for it: swim over, cling to its side and
    /// roam over it, and swim back. Returns whether that took care of its motion.
    fn tend(&self, s: &mut Shrimp, water: &Water, fishes: &[Fish], dt: f32) -> bool {
        let Some(c) = s.client else {
            let asks = fishes.iter().find(|f| f.asks() == Some(s.id));
            let Some(f) = asks.filter(|_| s.swim.is_none() && s.cleans()) else {
                return false;
            };
            // It takes a moment to make up its mind
            if s.random() > 1.0 - (-DECIDES_PER_S * dt).exp() {
                return false;
            }
            // The near flank, or else the other
            let near = f.side_towards(s.pos);
            for side in [near, -near] {
                let (to, normal, _) = f.holdfast(ROAMS[0], side);
                // Square to its skin, or else straight at it, the way the fish chose its place by
                let straight = normalize(std::array::from_fn(|k| s.pos[k] - to[k]));
                let course = |landing| water.course(s.pos, s.normal, to, landing);
                let Some(swim) = course(normal).or_else(|| course(straight)) else {
                    continue;
                };
                s.route.clear();
                s.swim = Some(swim);
                s.client = Some(Client {
                    fish: f.id,
                    side,
                    on: false,
                    left_s: CLEANING_S[0] + (CLEANING_S[1] - CLEANING_S[0]) * s.random(),
                    clock: 0.0,
                });
                return true;
            }
            return false;
        };
        let fish = fishes.iter().find(|f| f.id == c.fish);
        let still = fish.filter(|f| f.asks() == Some(s.id));
        let Some(f) = still.filter(|_| c.left_s > 0.0) else {
            // Done, or it has swum off: back to where it came from
            s.client = None;
            self.swim_down(s, water);
            return true;
        };
        if !c.on {
            return false;
        }
        // Slowly to and fro along the flank
        let clock = c.clock + dt;
        let pass = 0.5 - 0.5 * (ROAMS_RAD_S * clock).cos();
        let (to, normal, along) = f.holdfast(ROAMS[0] + (ROAMS[1] - ROAMS[0]) * pass, c.side);
        let ease = 1.0 - (-CLINGS_PER_S * dt).exp();
        s.pos = std::array::from_fn(|k| s.pos[k] + (to[k] - s.pos[k]) * ease);
        s.normal = normalize(std::array::from_fn(|k| {
            s.normal[k] + (normal[k] - s.normal[k]) * ease
        }));
        // Whichever way along the fish it came
        let facing: f32 = (0..3).map(|k| along[k] * s.heading[k]).sum();
        let way = along.map(|x| if facing < 0.0 { -x } else { x });
        s.heading = tangent(
            s.normal,
            std::array::from_fn(|k| s.heading[k] + (way[k] - s.heading[k]) * 0.5 * ease),
        );
        s.client = Some(Client {
            clock,
            left_s: c.left_s - dt,
            ..c
        });
        true
    }

    /// Give shrimp `k` a fright from `from`: it flicks away backwards.
    pub fn startle(&mut self, k: usize, baked: &BakedAquascape, from: [f32; 3]) {
        let corals = &self.corals;
        if let Some(s) = self.shrimps.get_mut(k) {
            startle(s, &Water { baked, corals }, from);
        }
    }

    /// Swim instead of walking the route just found, mostly where that is a long way round.
    fn maybe_swim(&self, s: &mut Shrimp, water: &Water) {
        let Some(&goal) = s.route.first().filter(|_| s.species.traits().swims) else {
            return;
        };
        let to = at(water.baked, goal as usize);
        let gap = dist(s.pos, to);
        if gap < SWIM_FROM_M || s.shell_is_soft() {
            return;
        }
        let mut walk = 0.0;
        let mut q = s.pos;
        for &i in s.route.iter().rev() {
            let next = at(water.baked, i as usize);
            walk += dist(q, next);
            q = next;
        }
        let keen = if walk > ROUND * gap {
            SWIM_ROUND
        } else {
            SWIM_ALONG
        };
        if s.random() > keen {
            return;
        }
        let p = &water.baked.patches;
        let i = goal as usize;
        let landing = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
        if let Some(swim) = water.course(s.pos, s.normal, to, landing) {
            s.route.clear();
            s.patch_idx = i;
            s.swim = Some(swim);
        }
    }

    /// From open water to a place to stand: where it was bound, or else the nearest it can reach.
    fn swim_down(&self, s: &mut Shrimp, water: &Water) {
        let p = &water.baked.patches;
        let landing = |i: usize| [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
        let up = [0.0, 1.0, 0.0];
        let mut near: Vec<(f32, usize)> = (0..p.len())
            .filter(|&i| self.walkable[i])
            .map(|i| (dist(at(water.baked, i), s.pos), i))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let bound = s.patch_idx;
        let some = near
            .iter()
            .step_by(near.len().min(LANDINGS_AMONG) / LANDINGS + 1)
            .take(LANDINGS);
        let goals = std::iter::once(bound).chain(some.map(|n| n.1));
        let found = goals
            .filter(|&i| self.walkable[i])
            .find_map(|i| Some((i, water.course(s.pos, up, at(water.baked, i), landing(i))?)));
        let (i, swim) = found.unwrap_or_else(|| {
            let i = near.first().map_or(bound, |n| n.1);
            (i, Swim::straight(s.pos, at(water.baked, i), landing(i)))
        });
        s.route.clear();
        s.patch_idx = i;
        s.swim = Some(swim);
    }

    /// Take over where the viewer has walked each shrimp, unless the simulation has walked it
    /// since.
    pub fn adopt_motion(&mut self, from: &[Shrimp]) {
        for s in &mut self.shrimps {
            let same = |f: &&Shrimp| f.id == s.id && f.walks == s.walks;
            if let Some(f) = from.iter().find(same) {
                s.patch_idx = f.patch_idx;
                s.pos = f.pos;
                s.normal = f.normal;
                s.heading = f.heading;
                s.route = f.route.clone();
                s.pause_s = f.pause_s;
                s.swim = f.swim.clone();
                s.client = f.client;
                s.den = f.den;
                s.rng = f.rng;
            }
        }
    }
}

/// Whether it is off the ground it is said to stand on.
fn adrift(s: &Shrimp, baked: &BakedAquascape) -> bool {
    dist(s.pos, at(baked, s.patch_idx)) > ADRIFT_M
}

fn startle(s: &mut Shrimp, water: &Water, from: [f32; 3]) {
    s.client = None;
    let home = at(water.baked, s.home);
    s.swim = Some(water.flick(s.pos, s.normal, s.heading, from, home));
    s.route.clear();
    s.patch_idx = s.home;
}

fn at(baked: &BakedAquascape, i: usize) -> [f32; 3] {
    let p = &baked.patches;
    [p.pos_x[i], p.pos_y[i], p.pos_z[i]]
}
