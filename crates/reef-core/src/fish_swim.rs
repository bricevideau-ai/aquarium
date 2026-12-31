//! How the viewer's fishes move from moment to moment: holding a place in the current, snapping at
//! drifting food, picking at the rock, darting into their hole, and holding still for a cleaner
//! shrimp. What each species does is in its [`Habit`].
//!
//! Only the viewer moves fishes at this pace. The simulation's own steps put them at their hole or
//! at their feeding place, by the light.
//!
//! From descriptions (FishBase; aquarium keepers): a firefish hovers a
//! short way over its hole, facing the current, feeds on what drifts by, flicks its first dorsal
//! fin, and darts into the hole at any threat and at dusk. A tang roams the whole reef by day, stops
//! every few seconds to pick at rock and glass, and wedges itself into a crevice at night. Speeds and
//! times are assumed. More on what each does with its time: docs/sources/reef-fishes.md; the example
//! `fish_diary` measures it.
//!
//! Blennies, gobies and mandarins rest on the ground and move in short hops. The yellow wrasse sleeps
//! under the sand and the watchman goby dives into it; a royal gramma turns its belly to the rock.

use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::fish_rig::{place, Drive, Shape};
use reef_procgen::visual_rock::{visual_rock_sdf, VisualRockOptions};
use reef_procgen::BakedAquascape;

use crate::burrow::Burrow;
use crate::fish_chart::{all_ways, current, Chart};
pub use crate::fish_home::Territory;
use crate::fish_home::HOLE_ROOM_M;
use crate::flow::FlowFieldCache;
use crate::random::Dice;
use crate::shrimp_swim::Water;
use crate::vec3::{add_scaled, closing, cross, dist, dot, normalize, V3};

/// The room (m) a fish keeps to solid things on its way.
pub(crate) const ROOM_M: f32 = 0.013;
/// Large fishes keep no more than this (m).
const MOST_ROOM_M: f32 = 0.05;
/// Speeds in body lengths per second: after food, in a fright, backing into the hole.
const SNAP: f32 = 4.0;
const DART: f32 = 11.0;
const BACK_IN: f32 = 0.6;
/// How close a large animal has to come to frighten it (m).
const FRIGHT_M: f32 = 0.045;

/// Where a species hides and sleeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shelter {
    /// A hole of its own, over which it spends the day.
    Hole,
    /// The best covered place between the rocks.
    Crevice,
    /// The soft crown of a coral that stands in for an anemone, or a crevice where there is none.
    Host,
    /// Under the sand, or a crevice where the bed is too shallow.
    Sand,
    /// A burrow that it digs under a rock ([`crate::burrow`]). Until that is deep enough, or where there is no place
    /// for one, as `Sand`.
    Burrow,
}

/// The ground that a species rests on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Perch {
    Rock,
    Sand,
}

/// What a species spends its day with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Habit {
    pub shelter: Shelter,
    /// Room it keeps to solid things on its way, in body lengths (a firefish: [`ROOM_M`]).
    pub room: f32,
    /// How far from its shelter it goes (m).
    pub range_m: f32,
    /// Speed from place to place (body lengths per second), and how fast it turns then (rad/s).
    pub cruise: f32,
    pub turn: f32,
    /// How long it stays at a place (s), and the share of its moves that take it to rock or glass
    /// to pick at them instead.
    pub stay_s: (f32, f32),
    pub picks: f32,
    /// It picks at glass too, and tears what it has bitten off with a flick of its head.
    pub glass: bool,
    pub tears: bool,
    /// It snaps at specks in the water even when nobody feeds.
    pub plankton: bool,
    /// What it looks for in a place: a current, room around it, height, the front of the tank.
    pub likes: [f32; 4],
    /// Light relative to midday below which it stays in its shelter.
    pub bedtime: f32,
    /// Share of its moves by day that take it into its shelter for a while.
    pub looks_in: f32,
    /// How far up the snout of a hovering one points.
    pub snout_up: f32,
    /// It flees from large animals that come close.
    pub shy: bool,
    /// It hides near others of its species.
    pub shoals: bool,
    /// They hang and move together with the largest of them, which chases the others ([`crate::shoal`]).
    pub schools: bool,
    /// How far a hovering one bobs (a firefish: 1).
    pub bob: f32,
    /// It rests on this ground instead of hovering, and picks at it now and then if it does not live
    /// on plankton.
    pub perch: Option<Perch>,
    /// It turns its belly to the rock beside or above it.
    pub belly_to_rock: bool,
}

/// Light relative to midday at which they go to bed. Off Hawaii the small wrasses take cover around sunset,
/// and surgeonfishes still mill about over the reef 5 to 15 minutes later (Hobson 1972); in the
/// morning those are also the first and the wrasses the last. The numbers are assumed.
mod bed {
    pub const EARLY: f32 = 0.10;
    pub const BED: f32 = 0.05;
    pub const LATE: f32 = 0.015;
}

impl Habit {
    pub const FIREFISH: Self = Self {
        shelter: Shelter::Hole,
        room: 0.0,
        range_m: 0.17,
        cruise: 1.3,
        turn: 2.6,
        stay_s: (12.0, 45.0),
        picks: 0.0,
        glass: false,
        tears: false,
        plankton: true,
        likes: [1.0, 0.4, 0.0, 1.2],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.24,
        shy: true,
        shoals: true,
        schools: false,
        bob: 1.0,
        perch: None,
        belly_to_rock: false,
    };
    pub const TANG: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.26,
        range_m: 3.0,
        cruise: 1.1,
        turn: 2.0,
        stay_s: (0.2, 2.5),
        picks: 0.35,
        glass: true,
        tears: true,
        plankton: false,
        likes: [0.0, 0.5, 0.2, 0.6],
        bedtime: bed::LATE,
        looks_in: 0.0,
        snout_up: 0.0,
        shy: false,
        shoals: false,
        schools: false,
        bob: 1.0,
        perch: None,
        belly_to_rock: false,
    };
    pub const CLOWNFISH: Self = Self {
        shelter: Shelter::Host,
        room: 0.20,
        range_m: 0.16,
        cruise: 1.3,
        turn: 3.5,
        stay_s: (1.0, 8.0),
        picks: 0.0,
        glass: false,
        tears: false,
        plankton: true,
        likes: [0.2, 0.2, 0.3, 0.8],
        bedtime: bed::BED,
        looks_in: 0.18,
        snout_up: 0.12,
        shy: false,
        shoals: true,
        schools: false,
        bob: 2.5,
        perch: None,
        belly_to_rock: false,
    };
    pub const ANTHIAS: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.24,
        range_m: 0.30,
        cruise: 1.6,
        turn: 3.2,
        stay_s: (2.0, 9.0),
        picks: 0.0,
        glass: false,
        tears: false,
        plankton: true,
        likes: [1.1, 0.5, 0.9, 0.8],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.05,
        shy: false,
        shoals: true,
        schools: false,
        bob: 1.6,
        perch: None,
        belly_to_rock: false,
    };

    pub const CARDINALFISH: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.26,
        range_m: 0.13,
        cruise: 0.8,
        turn: 2.2,
        stay_s: (6.0, 25.0),
        picks: 0.0,
        glass: false,
        tears: false,
        plankton: true,
        likes: [0.1, 0.5, 0.0, 1.0],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.0,
        shy: true,
        shoals: true,
        schools: false,
        bob: 0.8,
        perch: None,
        belly_to_rock: false,
    };
    pub const WRASSE: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.20,
        range_m: 3.0,
        cruise: 1.7,
        turn: 4.0,
        stay_s: (0.2, 1.6),
        picks: 0.55,
        glass: false,
        tears: false,
        plankton: true,
        likes: [0.0, -1.2, 0.0, 0.4],
        bedtime: bed::EARLY,
        looks_in: 0.07,
        snout_up: 0.0,
        shy: false,
        shoals: false,
        schools: false,
        bob: 1.0,
        perch: None,
        belly_to_rock: false,
    };
    pub const BLUE_TANG: Self = Self {
        stay_s: (0.5, 4.0),
        picks: 0.15,
        plankton: true,
        likes: [0.5, 0.6, 0.5, 0.6],
        ..Self::TANG
    };
    pub const FOXFACE: Self = Self {
        cruise: 0.9,
        stay_s: (0.5, 5.0),
        picks: 0.30,
        tears: false,
        ..Self::TANG
    };
    pub const FLAME_ANGEL: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.24,
        range_m: 0.60,
        cruise: 1.3,
        turn: 3.0,
        stay_s: (0.3, 2.5),
        picks: 0.45,
        glass: false,
        tears: false,
        plankton: false,
        likes: [0.0, -0.5, 0.0, 0.6],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.0,
        shy: true,
        shoals: false,
        schools: false,
        bob: 1.0,
        perch: None,
        belly_to_rock: false,
    };
    pub const ROYAL_GRAMMA: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.20,
        range_m: 0.18,
        cruise: 1.2,
        turn: 3.0,
        stay_s: (6.0, 25.0),
        picks: 0.0,
        glass: false,
        tears: false,
        plankton: true,
        likes: [0.4, -1.0, 0.0, 0.7],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.0,
        shy: true,
        shoals: false,
        schools: false,
        bob: 0.8,
        perch: None,
        belly_to_rock: true,
    };
    pub const CHROMIS: Self = Self {
        range_m: 0.35,
        stay_s: (1.5, 8.0),
        likes: [1.0, 0.6, 0.9, 0.8],
        looks_in: 0.0,
        schools: true,
        ..Self::ANTHIAS
    };
    pub const YELLOW_WRASSE: Self = Self {
        shelter: Shelter::Sand,
        picks: 0.40,
        likes: [0.0, -0.3, -0.3, 0.6],
        looks_in: 0.0,
        shoals: true,
        ..Self::WRASSE
    };
    pub const BLENNY: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.16,
        range_m: 0.80,
        cruise: 1.6,
        turn: 5.0,
        stay_s: (4.0, 20.0),
        picks: 0.35,
        glass: true,
        tears: false,
        plankton: false,
        likes: [0.0, 0.3, 0.2, 0.9],
        bedtime: bed::BED,
        looks_in: 0.0,
        snout_up: 0.0,
        shy: true,
        shoals: false,
        schools: false,
        bob: 0.0,
        perch: Some(Perch::Rock),
        belly_to_rock: false,
    };
    pub const WATCHMAN_GOBY: Self = Self {
        shelter: Shelter::Burrow,
        range_m: 3.0,
        stay_s: (2.0, 8.0),
        picks: 0.0,
        plankton: true,
        likes: [0.2, 0.2, 0.0, 0.8],
        shoals: true,
        perch: Some(Perch::Sand),
        ..Self::BLENNY
    };
    pub const MANDARIN: Self = Self {
        room: 0.20,
        cruise: 0.6,
        turn: 2.0,
        stay_s: (2.0, 9.0),
        picks: 0.0,
        shoals: true,
        shy: false,
        ..Self::BLENNY
    };

    /// Room (m) that one of this length keeps on its way.
    pub(crate) fn room_m(&self, length_m: f32) -> f32 {
        (self.room * length_m).clamp(ROOM_M, MOST_ROOM_M)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Act {
    /// Holds its place in the current.
    #[default]
    Hover,
    /// Shoots at something to eat, and has it.
    Snap,
    /// To a patch of rock or glass, and picking at it.
    Pick,
    /// To the hole and into it, frightened.
    Flee,
    /// To the hole, slowly, and in with the tail first.
    Retire,
    InHole,
    /// To a cleaner shrimp, and holding still for it.
    Visit,
    /// Into its burrow and out again with a mouthful of sand.
    Dig,
    /// After a smaller one of its shoal, and away from the one that chases it.
    Chase,
    Dodge,
}

/// A mouthful of sand, step by step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Digs {
    /// To the mouth of the burrow.
    #[default]
    There,
    Down,
    Bites,
    /// Sorts what it has in its mouth for food, where it lies on guard.
    Sorts,
    Up,
    /// Off to where it spits the sand out.
    Off,
    /// Turns to where the sand has room.
    Turns,
    Spits,
}

/// What a fish is about in the viewer. Not saved.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    started: bool,
    act: Act,
    vel: V3,
    /// Corners still to pass, the next one last.
    way: Vec<V3>,
    place: V3,
    /// Seconds until it moves to another place, snaps, flicks its pennant, comes out of its hole,
    /// and seeks a cleaner.
    stay_s: f32,
    snap_s: f32,
    flick_s: f32,
    hide_s: f32,
    clean_s: f32,
    /// On guard: where it looks (rad off the way out), for how long yet, and whether something large was near.
    look: f32,
    look_s: f32,
    company: bool,
    /// For how long yet its shrimp heeds its warning (s), and how many warnings it has given.
    alarm_s: f32,
    pub(crate) warnings: u32,
    /// Flicks still to come in this bout.
    bout: u32,
    clock: f32,
    /// The shrimp it visits, how long it has waited for it, and whether that is on it.
    host: Option<u32>,
    waited: f32,
    served: bool,
    /// The way into the surface it picks at, and the bites left there.
    into: V3,
    bites: f32,
    /// The ground it rests on, and the way up from that.
    seat: Option<(V3, V3)>,
    /// Belly to the rock.
    rolled: bool,
    /// For how long it has got nowhere on its way (s).
    stuck_s: f32,
    /// Digging: what it does now, for how long yet (s), and how many mouthfuls more.
    dig: Digs,
    dig_s: f32,
    loads: u32,
    /// Mouthfuls of sand it has spat out so far.
    spits: u32,
    /// Whether it only sifts the sand where it lies, rather than digging.
    sifting: bool,
    /// The way its snout points where it lies on the ground.
    lies: V3,
    /// Whether it has food in its mouth for its shrimp, and how often it has brought some.
    brings: bool,
    brought: u32,
    /// In a shoal: how often it has led the others on, and the last time that it has followed.
    trips: u32,
    followed: Option<u32>,
    /// Seconds until it follows, until the next chase or the end of this one, and until it dives with the others.
    follow_s: Option<f32>,
    chase_s: f32,
    dive_s: Option<f32>,
    /// The one it chases, and whether it is in its hole because it was chased there.
    prey: Option<u32>,
    driven: bool,
    /// Where its last stroke brought it.
    came_to: V3,
    dice: Dice,
    pub(crate) gape: f32,
    pub(crate) fins: f32,
    pub(crate) flicks: u32,
    pub(crate) lean: f32,
}

/// A cleaner shrimp a fish can go to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Station {
    pub id: u32,
    pub pos: V3,
    pub normal: V3,
    /// Free to clean, and on which fish it is now.
    pub free: bool,
    pub on: Option<u32>,
}

/// Everything around a fish that bears on what it does.
pub(crate) struct Sea<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub chart: &'a Chart,
    /// Light relative to midday, and food drifting in the water (g).
    pub light: f32,
    pub food_g: f32,
    /// Large animals (place, radius).
    pub threats: &'a [(V3, f32)],
    pub cleaners: &'a [Station],
    /// Cleaners that other fishes are with or on their way to.
    pub taken: &'a [u32],
    /// What the cleaners have to swim through.
    pub water: &'a Water<'a>,
    /// Fishes (middle, length) that it makes way for.
    pub others: &'a [(V3, f32)],
    /// All those of other species.
    pub strangers: &'a [(V3, f32)],
    /// The rest of its shoal, if it lives in one.
    pub shoal: Option<&'a Shoal>,
}

/// The body that is moved.
pub(crate) struct Swimmer<'a> {
    pub id: u32,
    pub length_m: f32,
    /// Its middle is this high over the ground when it rests there (m).
    pub belly_m: f32,
    pub itch: f32,
    /// How much the largest of its shoal bothers it, 0..1.
    pub bullied: f32,
    pub shape: Shape,
    /// Its burrow, whether it can lie in it yet, and whether there is something to dig there.
    /// Whether pistol shrimps live with it.
    pub helped: bool,
    pub burrow: Option<&'a Burrow>,
    pub housed: bool,
    pub works: bool,
    /// Which side of the burrow is its own (m).
    pub beside_m: f32,
    pub habit: &'static Habit,
    pub home: &'a Territory,
    pub pos: &'a mut V3,
    pub nose: &'a mut V3,
}

/// One of the others in the shoal of a fish.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mate {
    pub id: u32,
    pub pos: V3,
    /// Where it holds its place, or will.
    pub place: V3,
    /// It has taken fright, not just been chased off.
    pub flees: bool,
    pub hides: bool,
    /// The one it chases.
    pub chases: Option<u32>,
    pub bullied: f32,
}

/// The rest of the shoal, for one of its fishes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shoal {
    /// Where the one that leads holds its place, and how often it has led them on. None for that one itself.
    pub leader: Option<(V3, u32)>,
    pub mates: Vec<Mate>,
    /// How often this one chases another (1/s).
    pub chases_s: f32,
}

/// Life in a shoal. Lengths without a unit are in body lengths; all but the distance between them is by eye.
mod school {
    /// How far they keep from each other, and how flat the shoal is.
    pub const APART: f32 = 1.9;
    pub const FLAT: f32 = 0.6;
    /// So many places are looked at for one beside the others.
    pub const LOOKS: usize = 10;
    /// Share of its moves with which the leader takes them elsewhere, and how soon they follow (s).
    pub const LEADS_ON: f32 = 0.35;
    pub const FOLLOWS_S: (f32, f32) = (0.05, 0.8);
    /// They dive within this time (s) of one that takes fright and is this near (m).
    pub const DIVES_S: (f32, f32) = (0.03, 0.2);
    pub const SEEN_M: f32 = 1.0;
    /// A chase lasts so long at most (s), at this speed, and ends this near to the other. That one is faster.
    pub const CHASE_S: (f32, f32) = (0.8, 2.0);
    pub const CHASES: f32 = 4.0;
    pub const CAUGHT: f32 = 0.6;
    pub const DODGES: f32 = 5.0;
    /// How fast they turn then (rad/s).
    pub const TURN: f32 = 8.0;
    /// It gets away this far, and stays there for a while (s).
    pub const OFF: (f32, f32) = (2.5, 5.0);
    pub const OFF_S: (f32, f32) = (3.0, 8.0);
    /// How much of the direction it takes is chance.
    pub const CHANCE: f32 = 0.7;
    pub const DODGING: f32 = 0.3;
    /// Share of the chases that end in its hole when it is bullied all the time.
    pub const HIDES: f32 = 0.5;
    /// How much longer it waits between snaps then.
    pub const WARY: f32 = 1.5;
}

impl Swimmer<'_> {
    /// Whether it is at its burrow.
    fn on_guard(&self) -> bool {
        let near = guard::GUARDS * self.length_m;
        (self.burrow).is_some_and(|b| b.is_near(self.pos[0], self.pos[2], near))
    }
}

/// Faster than this many body lengths per second it is in a hurry.
const HURRY: f32 = 2.0;
const PI: f32 = std::f32::consts::PI;

/// Its fins, mouth and colours. Paces are parts of the way to go covered in a second (1/s).
mod pose {
    /// How soon the mouth shuts again (1/s), and how far it hangs open for a cleaner.
    pub const SHUTS: f32 = 5.0;
    pub const AJAR: f32 = 0.35;
    /// How far the fins are spread when it picks, snaps, backs into its hole and lies in it (1 = fully).
    pub const PICKING: f32 = 0.8;
    pub const SNAPPING: f32 = 0.7;
    pub const RETIRING: f32 = 0.6;
    pub const LYING: f32 = 0.12;
    pub const FINS_PACE: f32 = 8.0;
    /// How far one that poses for a cleaner leans over (rad).
    pub const LEAN: f32 = 0.22;
    pub const LEAN_PACE: f32 = 2.0;
    /// Flicks of the pennant: up to so many in a bout, how long between them, and between bouts (s).
    pub const BOUT: f32 = 3.0;
    pub const FLICK_S: f32 = 0.33;
    pub const BOUTS_S: (f32, f32) = (1.8, 7.0);
}

/// When it first does things after the viewer has started (s).
mod first {
    pub const SNAP_S: (f32, f32) = (1.0, 4.0);
    pub const FLICK_S: (f32, f32) = (1.0, 4.0);
    pub const CLEAN_S: (f32, f32) = (20.0, 90.0);
    pub const HIDE_S: (f32, f32) = (1.0, 5.0);
    pub const STAY_S: (f32, f32) = (5.0, 30.0);
    pub const SEED: u32 = 0x71c9_a3b5;
    /// It starts in its hole if it is this near to it (m).
    pub const AT_HOLE_M: f32 = 0.01;
}

/// Holding a place and snapping at what drifts by. Lengths without a unit are in body lengths.
mod hover {
    /// Its wish for a cleaner grows at this pace without an itch.
    pub const ITCH: f32 = 0.3;
    /// A corner of its way is passed at this distance, and its end reached at this (m).
    pub const CORNER: f32 = 0.25;
    pub const THERE_M: f32 = 0.004;
    /// One that does not live on plankton snaps at food when this much drifts in the tank (g).
    pub const FOOD_G: f32 = 0.004;
    /// How long between snaps when `KEEN` and food add up to 1 (s). They come up to five times as fast with
    /// `PLENTY_G` in the water as with none.
    pub const SNAP_S: (f32, f32) = (1.0, 3.5);
    pub const KEEN: f32 = 0.25;
    pub const PLENTY_G: f32 = 0.02;
    /// What it snaps at is rather ahead of it (weight of its heading against chance), and this far off.
    pub const AHEAD: f32 = 0.9;
    pub const REACH: (f32, f32) = (0.35, 0.9);
    /// It has it when it is this near.
    pub const CAUGHT: f32 = 0.12;
    /// It rides up and down with the water, a few millimetres: size (m) and pace (rad/s) of the waves along the
    /// tank, a second one on top of that, up and down, and across, which is this far ahead (rad).
    pub const RIDE_X: (f32, f32) = (0.0030, 0.61);
    pub const RIDE_X2: (f32, f32) = (0.0015, 1.7);
    pub const RIDE_Y: (f32, f32) = (0.0035, 0.47);
    pub const RIDE_Z: (f32, f32) = (0.0025, 0.53);
    pub const RIDE_Z_AHEAD: f32 = 1.0;
    /// So many fishes ride apart from each other, by this much time (s).
    pub const APART: u32 = 7;
    pub const APART_S: f32 = 40.0;
    /// How fast it swims at most to hold its place (body lengths per second).
    pub const HOLD: f32 = 0.9;
}

/// Resting on the ground. Lengths without a unit are in body lengths.
pub(crate) mod rest {
    /// It props itself up on its pelvic fins by this much.
    pub const PROPPED: f32 = 0.025;
    /// The ground is looked for this far down, and found when it is this near (m).
    pub const LOOK_DOWN: f32 = 1.5;
    pub const TOUCH_M: f32 = 0.001;
    pub const LOOKS: usize = 24;
    /// It does not rest on ground steeper than this (y of its normal).
    pub const LEVEL: f32 = 0.75;
    /// How soon it settles, and how fast it goes down at most (1/s, body lengths per second).
    pub const SETTLES: f32 = 5.0;
    pub const SINKS: f32 = 1.2;
    /// Least room beside it, relative to how high its middle lies.
    pub const BESIDE: f32 = 0.8;
    pub const PASSING: f32 = 0.7;
    /// It goes elsewhere when the middle of another is nearer than this share of both lengths.
    pub const ELBOW: f32 = 0.35;
    /// It leaves its seat when it is pushed this far off.
    pub const OFF: f32 = 1.5;
    /// Snout up from the ground (sine).
    pub const SNOUT_UP: f32 = 0.10;
    /// It lies on the ground so far ahead of its middle and behind it.
    pub const SPANS: f32 = 0.4;
    /// On ground that climbs like this (y of the way ahead) it does not raise its snout any further.
    pub const STEEP: f32 = 0.35;
    /// Room (m) on its way when it snaps at something from the ground, and least rise of that way (y).
    pub const SNAP_ROOM_M: f32 = 0.0045;
    pub const SNAP_UP: f32 = 0.25;
    /// Pecks at the ground: how long between them and how long one takes (s), and how far down the snout goes
    /// (sine).
    pub const PECK_S: (f32, f32) = (0.8, 3.0);
    pub const PECK_TAKES_S: f32 = 0.45;
    pub const PECK_DOWN: f32 = 0.30;
}

/// On guard at its burrow. Times and angles are by eye.
mod guard {
    /// It is on guard when no further than this from its burrow (body lengths).
    pub const GUARDS: f32 = 0.6;
    /// It looks one way for so long (s), at most this far aside (rad), and stays in one place for so long (s).
    pub const LOOKS_S: (f32, f32) = (0.8, 3.5);
    pub const ASIDE: f32 = 0.32;
    pub const STAYS_S: (f32, f32) = (5.0, 14.0);
    /// It warns of a fish at least this long, against its own length, that comes nearer than this share of both lengths,
    /// and its shrimp stays in for so long (s).
    pub const LARGE: f32 = 0.8;
    pub const NEAR: f32 = 1.0;
    pub const HEEDED_S: (f32, f32) = (3.0, 8.0);
    /// How often it sifts the sand before it when it has lain still for so long (away from its burrow, the last), mouthfuls in one go, how long it sorts
    /// one (s), and how fast (rad/s) and wide its mouth works then. By eye; keepers see it shift sand all day.
    pub const SIFTS: f32 = 0.7;
    pub const LOADS: (f32, f32) = (1.0, 4.0);
    pub const SIFTS_AWAY: f32 = 0.95;
    pub const SORTS_S: f32 = 1.6;
    pub const CHEWS: f32 = 14.0;
    pub const CHEWS_WIDE: f32 = 0.35;
    /// Its mouth while it carries food to its shrimp.
    pub const HOLDS: f32 = 0.3;
    /// It comes and goes over a point before the ramp, so far beyond it and so high (body lengths).
    pub const BEFORE: f32 = 0.3;
    pub const OVER: f32 = 0.35;
}

/// Belly to the rock. Lengths are in body lengths.
mod roll {
    /// It turns over when the rock is nearer than the first, and back when it is farther than the second.
    pub const NEAR: f32 = 0.55;
    pub const FAR: f32 = 0.80;
    /// The nearest thing is rock if that is no farther than anything else and this (m).
    pub const ROCK_M: f32 = 0.002;
}

/// Swimming. Lengths without a unit are in body lengths.
mod swim {
    /// It slows down before the end of its way: speed for each metre left (1/s).
    pub const BRAKES: f32 = 2.5;
    /// How soon it reaches its speed (1/s), in a hurry or not.
    pub const QUICK: f32 = 14.0;
    pub const CALM: f32 = 3.5;
    /// It may come closer to things than its way was planned by this share of the room, or the two would work
    /// against each other.
    pub const SLACK: f32 = 0.7;
    /// One that is slower than this (body lengths per second) for this long (s) looks for another way.
    pub const STUCK: f32 = 0.15;
    pub const STUCK_S: f32 = 1.5;
    /// Slower than the first (body lengths per second) it points into the current, and from this much faster on
    /// the way it goes.
    pub const DRIFTS: f32 = 0.35;
    pub const GOES: f32 = 0.5;
    /// How fast it turns in a hurry (rad/s).
    pub const TURN: f32 = 11.0;
    /// Fishes make way for each other when their middles are nearer than this share of both lengths, with this
    /// push (body lengths per second, each second).
    pub const NEAR: f32 = 0.45;
    pub const PUSH: f32 = 4.0;
    /// Pushed off things that it comes too close to: for each metre that is missing (1/s), and at most (m/s).
    pub const OFF: f32 = 6.0;
    pub const OFF_M_S: f32 = 0.1;
    /// Shortest step that speeds are worked out from (s).
    pub const LEAST_S: f32 = 1e-4;
}

/// Keeping snout, tail and fins out of rock, sand and glass.
mod clear {
    /// The gap left to them (m), more than the detail of the drawn rock stands out from the rock of the
    /// simulation, and that of one that rests on the ground.
    pub const GAP_M: f32 = 0.004;
    pub const REST_GAP_M: f32 = 0.0015;
    /// No end is farther from the middle than this (body lengths).
    pub const REACH: f32 = 0.70;
    /// It moves off, and turns off, for each metre that an end is too near (1/s), and at most this fast (body
    /// lengths per second, rad/s), or as fast as it swims.
    pub const OFF: f32 = 12.0;
    pub const MOST_OFF: f32 = 1.2;
    pub const TURNS: f32 = 20.0;
    pub const MOST_TURN: f32 = 5.0;
    /// In a hurry it turns off this much faster.
    pub const QUICKER: f32 = 1.6;
    /// Ends nearer to the middle than this, along the body, do not turn it (body lengths).
    pub const ARM: f32 = 0.12;
    /// The snout, from here on (body lengths ahead of the middle), may touch what it picks at.
    pub const SNOUT: f32 = 0.33;
    /// The middle is not pushed nearer to things than this (m), and off them when it is, whatever the ends touch.
    pub const MIDDLE_M: f32 = 0.006;
    /// One that rests with an end this much too near (m) leaves within this time (s).
    pub const UNEASY_M: f32 = 0.0025;
    pub const UNEASY_S: f32 = 0.5;
    /// The snout is this far ahead of the middle (body lengths).
    pub const AHEAD: f32 = 0.40;
    /// How far the fins stay spread where there is no room.
    pub const FINS: f32 = 0.35;
}

/// Picking at rock and glass. Lengths are in body lengths.
mod pick {
    /// Random patches looked at. None that faces up or down more than this (y of its normal).
    pub const LOOKS: usize = 80;
    pub const STEEP: f32 = 0.85;
    /// Where the middle of the fish is while it picks: half of it without the tail, and a gap.
    pub const STAND: f32 = 0.40 + 0.03;
    /// Chance makes a patch seem up to this much farther off (m).
    pub const CHANCE_M: f32 = 0.25;
    /// Room where it stands, relative to what it keeps on its way, and at its snout: how far off the patch, and
    /// how much.
    pub const ROOM: f32 = 0.8;
    pub const SNOUT: f32 = 0.15;
    pub const SNOUT_ROOM: f32 = 0.08;
    /// Bites at a place: at least so many, and what chance adds.
    pub const BITES: f32 = 2.0;
    pub const BITES_RANGE: f32 = 5.0;
    pub const BITES_PER_S: f32 = 1.8;
    /// Corners of its way are passed at this distance, and its end reached at this.
    pub const CORNER: f32 = 0.25;
    pub const THERE: f32 = 0.10;
    /// It turns to the patch this much faster than it usually does, and picks when it faces it (cosine).
    pub const TURN: f32 = 1.2;
    pub const FACES: f32 = 0.97;
    /// Part of a bite (from 1 to 0, the snout touches at 0.5) in which it tears, how far the head goes aside
    /// (sideways for each length ahead), how fast, and how fast it comes back (rad/s) from where it still nearly
    /// faces the patch (cosine). *Z. xanthurum* flicks its head 0.08 s after contact (Perevolotsky et al. 2020);
    /// the rest is by eye.
    pub const TEAR: std::ops::Range<f32> = 0.15..0.36;
    pub const TEAR_ASIDE: f32 = 0.38;
    pub const TEAR_TURN: f32 = 6.0;
    pub const TEAR_BACK: f32 = 4.5;
    pub const TORN_FACES: f32 = 0.85;
    /// With each bite: how far the mouth opens, how far the fish goes forward, and moves along at most.
    pub const GAPE: f32 = 0.9;
    pub const DIP: f32 = 0.035;
    pub const ALONG: f32 = 0.05;
    pub const BESIDE_M: f32 = 0.008;
    pub const PACE: f32 = 9.0;
    /// Then it backs off, at this speed (body lengths per second) and this far, and is soon off again (s).
    pub const BACK: f32 = 0.5;
    pub const BACK_OFF: f32 = 0.25;
    pub const STAY_S: (f32, f32) = (0.0, 0.6);
}

/// Digging. Lengths are in body lengths.
mod dig {
    /// How often it digs rather than going elsewhere, while there is something to dig, and mouthfuls in one go.
    pub const KEEN: f32 = 0.7;
    pub const LOADS: (f32, f32) = (3.0, 8.0);
    /// Out from under the rock it is this far before its edge.
    pub const OUT: f32 = 0.35;
    /// From here on it goes in along the bottom.
    pub const GOES_IN: f32 = 1.0;
    /// The snout is this far ahead of the middle when it bites.
    pub const SNOUT: f32 = 0.45;
    pub const THERE: f32 = 0.08;
    pub const NEAR: f32 = 0.25;
    /// How long it takes to fill its mouth, and to spit the sand out (s), and how far its snout goes down (y).
    pub const BITE_S: f32 = 0.9;
    pub const SPIT_S: f32 = 0.6;
    /// First it turns to where the sand has room: so far it flies, with so much around it (m), and so long at most (s).
    pub const FLIES_M: f32 = 0.035;
    pub const ROOM_M: f32 = 0.008;
    pub const TURN_S: f32 = 1.5;
    pub const NODS: f32 = 0.35;
    /// It spits the sand out this far beyond the ramp and to the side, this high over the ground.
    pub const OFF: (f32, f32) = (0.2, 0.7);
    pub const ASIDE: f32 = 0.8;
    pub const OVER: f32 = 0.30;
    /// How it goes along the bottom: slope felt over this distance, turning (rad/s), facing ahead (cosine) at full
    /// speed, and how soon it stops (1/s).
    pub const FEELS: f32 = 0.3;
    pub const TURN: f32 = 5.0;
    pub const FACES: f32 = 0.9;
    pub const STOPS: f32 = 6.0;
}

/// Into the hole, and lying there. Distances (m) are those of a firefish; they grow with fishes longer than
/// `LENGTH_M`.
mod go_in {
    pub const LENGTH_M: f32 = 0.06;
    /// It is on its way in when it is this near to the middle line, and no further out than the mouth and this.
    pub const ASIDE_M: f32 = 0.012;
    pub const OUTSIDE_M: f32 = 0.008;
    /// It is at the mouth.
    pub const AT_MOUTH_M: f32 = 0.006;
    /// A corner of its way is passed, in a fright and calmly. In a fright it is too fast to stop at the mouth: at
    /// this distance it goes straight on in.
    pub const CORNER_FRIGHT_M: f32 = 0.02;
    pub const CORNER_M: f32 = 0.012;
    pub const STRAIGHT_ON_M: f32 = 0.014;
    /// How fast it turns, in a fright and calmly (rad/s).
    pub const TURN_FRIGHT: f32 = 14.0;
    pub const TURN: f32 = 2.6;
    /// Speed in a fright, relative to `DART`.
    pub const SLOWER: f32 = 0.7;
    /// Calmly, it backs in once it has turned round: how well it faces out (cosine) when it starts, and how much
    /// better when it is at full speed.
    pub const FACES: f32 = 0.80;
    pub const FACES_MORE: f32 = 0.15;
    /// It aims at a point on the middle line this much deeper (m), but less deep for each metre it is off the line,
    /// or a larger fish hangs on the edge.
    pub const DEEPER_M: f32 = 0.012;
    pub const OFF_LINE: f32 = 3.0;
    /// It slows down before the end: speed for each metre left (1/s), and how soon it has its speed (1/s).
    pub const BRAKES: f32 = 6.0;
    pub const PACE: f32 = 10.0;
    /// The rock may be this near, relative to `HOLE_ROOM_M`.
    pub const ROOM: f32 = 0.6;
    /// It is in (m), and stays in for this long (s).
    pub const IN_M: f32 = 0.004;
    pub const HIDE_S: (f32, f32) = (6.0, 20.0);
    /// Inside it turns round (rad/s), and comes to rest at this pace (1/s).
    pub const TURN_INSIDE: f32 = 5.0;
    pub const REST: f32 = 4.0;
    /// Into the sand it dives head first at this speed (body lengths per second), snout down this much (sine), and
    /// starts when it faces that way (cosine).
    pub const DIVE: f32 = 1.5;
    pub const DIVE_DOWN: f32 = 0.70;
    pub const DIVE_FACES: f32 = 0.60;
    /// Its breath moves it: how far (m) and how fast (rad/s).
    pub const BREATH_M: f32 = 0.0006;
    pub const BREATH: f32 = 1.3;
    /// How long after dawn it comes out (s), and how well it has to face out first (cosine).
    pub const DAWN_S: f32 = 3.0;
    pub const LOOKS_OUT: f32 = 0.95;
}

/// Visits to a cleaner shrimp.
mod cleaner {
    /// It looks again after this long if it finds none that is free (s).
    pub const AGAIN_S: f32 = 20.0;
    /// Where it stops: at one of these distances (m), and further off by this share of what it is longer than
    /// `LENGTH_M`.
    pub const OFF_M: [f32; 3] = [0.055, 0.07, 0.09];
    pub const FURTHER: f32 = 0.4;
    pub const LENGTH_M: f32 = 0.07;
    /// Before the ground the shrimp stands on (cosine), and seen from this high over it (m), with nothing nearer to
    /// the line of sight than the next (m).
    pub const BEFORE: f32 = 0.25;
    pub const EYE_M: f32 = 0.016;
    pub const SIGHT_M: f32 = 0.006;
    /// Room there (m).
    pub const ROOM_M: f32 = 0.028;
    /// Places at the front are better, and those farther off worse by this much of the distance.
    pub const FAR: f32 = 0.5;
    /// It gives up when the shrimp has not come after this long (s).
    pub const PATIENCE_S: f32 = 30.0;
    /// Then it stays where it is for a moment (s), and comes back after this long: once cleaned, and if not (s).
    pub const STAY_S: f32 = 0.5;
    pub const SERVED_S: (f32, f32) = (240.0, 600.0);
    pub const NOT_SERVED_S: (f32, f32) = (40.0, 120.0);
    /// Flicks of its pennant when it leaves.
    pub const SHAKES: u32 = 2;
    /// Corners of its way are passed at this distance, and its end reached at this (m).
    pub const CORNER_M: f32 = 0.012;
    pub const THERE_M: f32 = 0.005;
    /// It holds its side to the shrimp, snout up this much (y), and turns this fast (rad/s).
    pub const SNOUT_UP: f32 = 0.30;
    pub const TURN: f32 = 1.8;
    /// Its breath moves it: how far (m) and how fast (rad/s); and how soon it comes to rest (1/s).
    pub const BREATH_M: f32 = 0.0012;
    pub const BREATH: f32 = 0.7;
    pub const REST: f32 = 2.0;
}

impl Motion {
    /// The shrimp that it holds still for now.
    pub(crate) fn asks(&self) -> Option<u32> {
        let still = self.act == Act::Visit && self.way.is_empty() && self.waited > 0.0;
        self.host.filter(|_| still)
    }

    /// The shrimp it is with or on its way to.
    pub(crate) fn host(&self) -> Option<u32> {
        self.host
    }

    /// How many mouthfuls of sand it has spat out since it was first seen.
    pub fn spits(&self) -> u32 {
        self.spits
    }

    /// Whether it bites into the sand to dig.
    pub fn bites(&self) -> bool {
        self.act == Act::Dig && self.dig == Digs::Bites
    }

    /// How often it has brought food to its shrimp since it was first seen.
    pub fn brought(&self) -> u32 {
        self.brought
    }

    /// The one of its shoal that it is after.
    pub fn chases(&self) -> Option<u32> {
        self.prey
    }

    /// Whether the sand it bites is only sifted for food, and falls where it lies.
    pub fn sifts(&self) -> bool {
        self.sifting && self.act == Act::Dig
    }

    /// Whether it goes about its day: neither frightened, nor off to bed, nor in its hole, nor giving a warning.
    pub(crate) fn at_ease(&self) -> bool {
        !matches!(self.act, Act::Flee | Act::Retire | Act::InHole) && self.alarm_s <= 0.0
    }

    /// Whether it rests on the ground.
    pub(crate) fn sits(&self) -> bool {
        let sorts = self.sifts() && self.dig != Digs::Bites;
        self.seat.is_some() && (self.act == Act::Hover || sorts)
    }

    /// On guard it looks out now this way, now that way. Returns where it looks (rad off the way out).
    fn look_around(&mut self, dt: f32) -> f32 {
        self.look_s -= dt;
        if self.look_s <= 0.0 {
            self.look_s = self.dice.within(guard::LOOKS_S);
            self.look = self.dice.between(-guard::ASIDE, guard::ASIDE);
        }
        self.look
    }

    /// It warns with its tail when a fish of its size or larger comes near, and leaves the sand alone.
    fn keep_guard(&mut self, me: &Swimmer, sea: &Sea) {
        let near = |o: &(V3, f32)| {
            o.1 > guard::LARGE * me.length_m
                && dist(o.0, *me.pos) < guard::NEAR * (o.1 + me.length_m)
        };
        let company = sea.strangers.iter().any(near);
        if company && !self.company {
            self.warnings += 1;
            self.alarm_s = self.dice.within(guard::HEEDED_S);
            if self.sifts() {
                self.act = Act::Hover;
            }
        }
        self.company = company;
    }

    pub fn in_hole(&self) -> bool {
        self.act == Act::InHole
    }

    /// Something scares it: into the hole.
    pub(crate) fn startle(&mut self) {
        if !matches!(self.act, Act::Flee | Act::InHole) {
            self.act = Act::Flee;
            self.way.clear();
            self.host = None;
        }
    }

    /// Go to `host` to be cleaned as soon as it can.
    pub(crate) fn seek_cleaner(&mut self) {
        self.clean_s = 0.0;
    }

    pub(crate) fn advance(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        if !self.started {
            self.begin(me, sea);
        }
        self.clock += dt;
        self.alarm_s -= dt;
        self.flick_pennant(me, sea, dt);
        self.gape = (self.gape - pose::SHUTS * dt).max(0.0);
        let near = |t: &(V3, f32)| dist(t.0, *me.pos) < t.1 + FRIGHT_M;
        if me.habit.shy && sea.threats.iter().any(near) {
            self.startle();
        }
        if me.on_guard() && (self.sits() || self.sifts()) {
            self.keep_guard(me, sea);
        }
        if let Some(shoal) = sea.shoal {
            self.heed(me, sea, shoal, dt);
        }
        match self.act {
            Act::Hover => self.hover(me, sea, dt),
            Act::Snap => {
                let to = self.way.last().copied().unwrap_or(self.place);
                if self.swim_to(me, sea, to, SNAP, dt) < hover::CAUGHT * me.length_m {
                    self.gape = 1.0;
                    self.act = Act::Hover;
                    self.way.clear();
                }
            }
            Act::Flee | Act::Retire => self.go_in(me, sea, dt),
            Act::InHole => self.lie(me, sea, dt),
            Act::Visit => self.visit(me, sea, dt),
            Act::Pick => self.pick(me, sea, dt),
            Act::Dig => self.dig(me, sea, dt),
            Act::Chase => self.chase(me, sea, dt),
            Act::Dodge => self.dodge(me, sea, dt),
        }
        let tight = match self.act {
            Act::Hover | Act::Snap | Act::Pick | Act::Visit | Act::Chase | Act::Dodge => {
                self.keep_clear(me, sea, dt)
            }
            Act::Flee | Act::Retire | Act::InHole | Act::Dig => false,
        };
        let asleep = sea.light < me.habit.bedtime;
        let spread = match self.act {
            Act::Hover | Act::Visit | Act::Chase => 1.0,
            Act::Dodge => school::DODGING,
            Act::Pick | Act::Dig => pose::PICKING,
            Act::Snap => pose::SNAPPING,
            Act::Retire => pose::RETIRING,
            Act::Flee => 0.0,
            // By day it wriggles among the tentacles
            Act::InHole if me.habit.shelter == Shelter::Host && !asleep => pose::PICKING,
            Act::InHole => pose::LYING,
        };
        let spread = if tight { clear::FINS } else { spread };
        self.fins += (spread - self.fins) * closing(pose::FINS_PACE, dt);
        let lean = if self.asks().is_some() {
            pose::LEAN
        } else if me.habit.belly_to_rock && self.act == Act::Hover {
            self.roll_over(me, sea)
        } else {
            0.0
        };
        let left = (lean - self.lean + PI).rem_euclid(2.0 * PI) - PI;
        self.lean += left * closing(pose::LEAN_PACE, dt);
        self.lean = (self.lean + PI).rem_euclid(2.0 * PI) - PI;
    }

    /// Move and turn off what its snout, tail or fins come too near to. Returns whether they do.
    fn keep_clear(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) -> bool {
        let l = me.length_m;
        let solid = |q: V3| sea.chart.solid_at(sea.baked, q);
        if solid(*me.pos) > clear::REACH * l + clear::GAP_M {
            return false;
        }
        let rests = self.seat.is_some() && self.act == Act::Hover && self.way.is_empty();
        let gap = if rests {
            clear::REST_GAP_M
        } else {
            clear::GAP_M
        };
        let speed = dist(self.vel, [0.0; 3]) / l;
        let quick = if speed > HURRY { clear::QUICKER } else { 1.0 };
        let picking = self.act == Act::Pick && self.way.is_empty();
        let body = Drive {
            pos: *me.pos,
            nose: *me.nose,
            length_m: l,
            lean: self.lean,
            ..Default::default()
        };
        // The ends pull together: each by how much it is too near
        let (mut worst, mut off, mut twist) = (0.0_f32, [0.0; 3], [0.0; 3]);
        for e in me.shape.ends() {
            if picking && e.at[2] > clear::SNOUT {
                continue;
            }
            let p = place(&body, e.with(self.fins));
            let near = gap - solid(p);
            if near <= 0.0 {
                continue;
            }
            worst = worst.max(near);
            let away = sea.chart.away_from_solid(sea.baked, p);
            off = add_scaled(off, away, near);
            if e.at[2].abs() > clear::ARM {
                twist = add_scaled(twist, away, near * e.at[2].signum());
            }
        }
        // The middle first of all
        let near = clear::MIDDLE_M - solid(*me.pos);
        if near > 0.0 {
            worst = worst.max(near);
            off = sea.chart.away_from_solid(sea.baked, *me.pos);
        }
        if worst == 0.0 {
            return false;
        }
        let push = (clear::OFF * worst).min(clear::MOST_OFF.max(speed) * l) * dt;
        if let (true, Some((_, up))) = (rests && near <= 0.0, self.seat) {
            if worst < clear::UNEASY_M {
                // Along the ground, not off it
                off = add_scaled(off, up, -dot(off, up));
            } else {
                // No place to lie: it soon goes elsewhere
                self.stay_s = self.stay_s.min(clear::UNEASY_S);
            }
        }
        let to = add_scaled(*me.pos, normalize(off), push);
        // Never the middle nearer to things for the sake of the ends
        if solid(to) > solid(*me.pos).min(clear::MIDDLE_M) {
            *me.pos = to;
        }
        let across = add_scaled(twist, *me.nose, -dot(twist, *me.nose));
        let size = dist(across, [0.0; 3]);
        if size > 0.0 {
            let by = (clear::TURNS * size / l).min(quick * clear::MOST_TURN) * dt;
            *me.nose = slanted_nose(add_scaled(*me.nose, across, by / size), *me.nose);
        }
        true
    }

    /// How far it leans to turn its belly to the rock near by (rad).
    fn roll_over(&mut self, me: &Swimmer, sea: &Sea) -> f32 {
        let room = sea.chart.room_at(sea.baked, *me.pos);
        let rock = sea.baked.field.eval_rock_sdf(*me.pos);
        let near = if self.rolled { roll::FAR } else { roll::NEAR };
        self.rolled = rock < near * me.length_m && rock < room + roll::ROCK_M;
        if !self.rolled {
            return 0.0;
        }
        let up = sea.chart.away(sea.baked, *me.pos);
        let right = normalize(cross([0.0, 1.0, 0.0], *me.nose));
        dot(up, right).atan2(dot(up, cross(*me.nose, right)))
    }

    fn begin(&mut self, me: &mut Swimmer, sea: &Sea) {
        self.started = true;
        self.dice = Dice(hash_u32(me.id ^ first::SEED) ^ (me.pos[0] * 1e6) as u32);
        self.snap_s = self.dice.within(first::SNAP_S);
        self.flick_s = self.dice.within(first::FLICK_S);
        self.clean_s = self.dice.within(first::CLEAN_S);
        self.fins = 1.0;
        self.place = *me.pos;
        if dist(*me.pos, me.home.hole) < first::AT_HOLE_M || sea.light < me.habit.bedtime {
            self.act = Act::InHole;
            self.hide_s = self.dice.within(first::HIDE_S);
            if dist(*me.pos, me.home.hole) > first::AT_HOLE_M {
                self.act = Act::Retire;
            }
        }
        self.stay_s = self.dice.within(first::STAY_S);
    }

    fn flick_pennant(&mut self, me: &Swimmer, sea: &Sea, dt: f32) {
        self.flick_s -= dt;
        if self.flick_s > 0.0 || self.act == Act::InHole && sea.light < me.habit.bedtime {
            return;
        }
        self.flicks += 1;
        if self.bout > 0 {
            self.bout -= 1;
            self.flick_s = pose::FLICK_S;
        } else {
            self.bout = 1 + (self.dice.roll() * pose::BOUT) as u32;
            self.flick_s = self.dice.within(pose::BOUTS_S);
        }
    }

    fn hover(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        if sea.light < me.habit.bedtime {
            self.act = Act::Retire;
            self.way.clear();
            return;
        }
        if self.come_out(me, sea, dt) {
            return;
        }
        if self.brings {
            self.gape = self.gape.max(guard::HOLDS);
            if self.seat.is_some() && me.on_guard() {
                // It opens its mouth, and the shrimp takes it
                self.gape = 1.0;
                self.brings = false;
                self.brought += 1;
            }
        }
        self.stay_s -= dt;
        self.snap_s -= dt;
        self.clean_s -= dt * (hover::ITCH + me.itch);
        if let Some(shoal) = sea.shoal {
            if self.school(me, sea, shoal, dt) {
                return;
            }
        }
        if let Some(&next) = self.way.last() {
            self.seat = None;
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            if left < hover::CORNER * me.length_m && (self.way.len() > 1 || left < hover::THERE_M) {
                self.way.pop();
            }
            return;
        }
        if self.clean_s <= 0.0 && self.find_cleaner(me, sea) {
            return;
        }
        if self.stay_s <= 0.0 {
            let stays = if me.on_guard() {
                guard::STAYS_S
            } else {
                me.habit.stay_s
            };
            self.stay_s = self.dice.within(stays);
            if me.habit.looks_in > 0.0 && self.dice.roll() < me.habit.looks_in {
                self.act = Act::Retire;
                return;
            }
            if me.works && self.dice.roll() < dig::KEEN {
                self.act = Act::Dig;
                self.dig = Digs::There;
                self.sifting = false;
                self.loads = self.dice.within(dig::LOADS) as u32;
                self.seat = None;
                return;
            }
            let calm = self.seat.is_some() && self.alarm_s <= 0.0 && !self.brings;
            let keen = if me.on_guard() {
                guard::SIFTS
            } else {
                guard::SIFTS_AWAY
            };
            // Having sifted here, it moves on
            let done = std::mem::take(&mut self.sifting);
            if calm && !done && me.habit.shelter == Shelter::Burrow && self.dice.roll() < keen {
                self.act = Act::Dig;
                self.dig = Digs::Bites;
                self.dig_s = dig::BITE_S;
                self.sifting = true;
                self.loads = self.dice.within(guard::LOADS) as u32;
                return;
            }
            if me.habit.picks > 0.0 && self.dice.roll() < me.habit.picks && self.find_pick(me, sea)
            {
                return;
            }
            let mut to = me.home.places[self.dice.pick(me.home.places.len())];
            if let Some(shoal) = sea.shoal {
                to = match shoal.leader {
                    Some((place, _)) => self.beside_others(me, sea, shoal, place),
                    None if self.dice.roll() > school::LEADS_ON => {
                        self.beside_others(me, sea, shoal, self.place)
                    }
                    None => {
                        self.trips += 1;
                        to
                    }
                };
            }
            if self.brings {
                to = me.home.places[0];
            }
            self.seat = None;
            if let Some(way) = Self::way(me, sea, to) {
                self.place = to;
                self.way = way;
            }
            return;
        }
        if self.snap_s <= 0.0 && (me.habit.plankton || sea.food_g > hover::FOOD_G) {
            // Something drifts by, upstream more often than not
            let keen = 1.0 / (hover::KEEN + (sea.food_g / hover::PLENTY_G).min(1.0));
            self.snap_s =
                self.dice.within(hover::SNAP_S) * keen * (1.0 + school::WARY * me.bullied);
            let aside: V3 = std::array::from_fn(|_| self.dice.between(-1.0, 1.0));
            let mut dir = normalize(add_scaled(aside, *me.nose, hover::AHEAD));
            let mut room = me.habit.room_m(me.length_m);
            if self.seat.is_some() {
                dir = normalize([dir[0], dir[1].abs().max(rest::SNAP_UP), dir[2]]);
                room = rest::SNAP_ROOM_M;
            }
            let to = add_scaled(*me.pos, dir, self.dice.within(hover::REACH) * me.length_m);
            let mouth = add_scaled(to, dir, clear::AHEAD * me.length_m);
            if sea.chart.clear(sea.baked, *me.pos, to, room)
                && sea.chart.solid_at(sea.baked, mouth) > clear::GAP_M
            {
                self.way = vec![to];
                self.act = Act::Snap;
                return;
            }
        }
        if me.habit.perch.is_some() && self.sit(me, sea, dt) {
            return;
        }
        let t = self.clock + hover::APART_S * (me.id % hover::APART) as f32;
        let wave = |(size, pace): (f32, f32), ahead: f32| size * (pace * t + ahead).sin();
        let ride = [
            wave(hover::RIDE_X, 0.0) + wave(hover::RIDE_X2, 0.0),
            wave(hover::RIDE_Y, 0.0),
            wave(hover::RIDE_Z, hover::RIDE_Z_AHEAD),
        ];
        let ride = ride.map(|r| me.habit.bob * r);
        if me.habit.shelter != Shelter::Hole && dist(self.place, *me.pos) > me.length_m {
            // Pushed off, or it gave up on its way
            self.place = *me.pos;
        }
        let to = add_scaled(self.place, ride, 1.0);
        self.swim_to(me, sea, to, hover::HOLD, dt);
    }

    /// Rest on the ground below, and peck at it. Returns whether there is ground to rest on.
    fn sit(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) -> bool {
        let far = |s: &(V3, V3)| dist(s.0, *me.pos) > rest::OFF * me.length_m;
        if self.seat.as_ref().is_none_or(far) {
            let down = rest::LOOK_DOWN * me.length_m;
            self.seat = sea.chart.seat(sea.baked, *me.pos, down);
        }
        let Some((ground, up)) = self.seat else {
            return false;
        };
        let mut to = add_scaled(ground, up, me.belly_m);
        let room = sea.chart.room_at(sea.baked, to);
        if room < rest::BESIDE * me.belly_m {
            // Not into what rises beside its seat
            let off = sea.chart.away(sea.baked, to);
            to = add_scaled(to, off, me.belly_m - room);
        }
        let was = *me.pos;
        let left = dist(to, was);
        let most = rest::SINKS * me.length_m * dt;
        *me.pos = add_scaled(
            was,
            normalize(std::array::from_fn(|k| to[k] - was[k])),
            (left * closing(rest::SETTLES, dt)).min(most),
        );
        // In a narrow place it stays where it touches the first bump
        let room = sea.chart.room_at(sea.baked, *me.pos);
        if room < rest::PASSING * me.belly_m && room < sea.chart.room_at(sea.baked, was) {
            *me.pos = was;
        }
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(swim::LEAST_S));
        self.place = *me.pos;

        // Another one was here first
        let near = |o: &(V3, f32)| dist(o.0, *me.pos) < rest::ELBOW * (o.1 + me.length_m);
        if sea.others.iter().any(near) {
            self.stay_s = self.stay_s.min(0.0);
        }

        // The body along the ground; on guard at a burrow it looks out, with its tail to the way in
        let mut level = normalize([me.nose[0], 0.0, me.nose[2]]);
        let guarded = me.burrow.filter(|_| me.on_guard());
        if let Some(b) = guarded {
            let (sin, cos) = self.look_around(dt).sin_cos();
            let [x, z] = b.out;
            level = [x * cos + z * sin, 0.0, z * cos - x * sin];
        }
        let mut along = normalize(add_scaled(level, up, -dot(level, up)));
        if guarded.is_some() {
            // The ramp under all of it, not just under its middle
            let reach = rest::SPANS * me.length_m;
            let under = |far: f32| {
                let p = add_scaled(*me.pos, level, far);
                sea.chart.sand_y(sea.baked, p[0], p[2])
            };
            let climbs = (under(reach) - under(-reach)) / (2.0 * reach);
            along = normalize([level[0], climbs, level[2]]);
        }
        // Lying uphill it looks up already
        let mut rise = rest::SNOUT_UP * (1.0 - along[1] / rest::STEEP).clamp(0.0, 1.0);
        if !me.habit.plankton && self.snap_s <= rest::PECK_TAKES_S {
            let nod = (PI * (self.snap_s / rest::PECK_TAKES_S).clamp(0.0, 1.0)).sin();
            rise -= rest::PECK_DOWN * nod;
            self.gape = self.gape.max(pick::GAPE * nod);
            if self.snap_s <= 0.0 {
                self.snap_s = rest::PECK_TAKES_S + self.dice.within(rest::PECK_S);
            }
        }
        let want = normalize(add_scaled(along, up, rise));
        self.lies = want;
        if guarded.is_some() {
            turn_level(me.nose, want, me.habit.turn * dt);
        } else {
            turn(me.nose, want, me.habit.turn * dt);
        }
        true
    }

    /// Swim towards `to` at up to `lengths` body lengths per second, slowing down before it.
    /// Returns how far it is (m).
    fn swim_to(&mut self, me: &mut Swimmer, sea: &Sea, to: V3, lengths: f32, dt: f32) -> f32 {
        let l = me.length_m;
        let left = dist(to, *me.pos);
        let last = self.way.len() <= 1;
        let top = lengths * l;
        let pace = if last && self.act != Act::Flee {
            top.min(swim::BRAKES * left)
        } else {
            top
        };
        let ahead = normalize(std::array::from_fn(|k| to[k] - me.pos[k]));
        let quick = if lengths > HURRY {
            swim::QUICK
        } else {
            swim::CALM
        };
        let ease = closing(quick, dt);
        for k in 0..3 {
            self.vel[k] += (pace * ahead[k] - self.vel[k]) * ease;
        }
        if me.habit.shelter != Shelter::Hole {
            self.make_way(me, sea, dt);
        }
        let slack = if me.habit.shelter == Shelter::Hole {
            1.0
        } else {
            swim::SLACK
        };
        self.move_by(me, sea, slack * me.habit.room_m(l), dt);

        // One that gets nowhere, or is pushed back every time, looks for another way
        if me.habit.shelter != Shelter::Hole && !self.way.is_empty() {
            let got_on = dist(self.came_to, *me.pos) > swim::STUCK * l * dt;
            self.stuck_s = if got_on { 0.0 } else { self.stuck_s + dt };
            if self.stuck_s > swim::STUCK_S {
                self.stuck_s = 0.0;
                self.way.clear();
                self.stay_s = 0.0;
                if matches!(self.act, Act::Pick | Act::Snap) {
                    self.act = Act::Hover;
                }
            }
        }
        self.came_to = *me.pos;

        let speed = dist(self.vel, [0.0; 3]);
        let into = into_current(sea.flow, *me.pos, *me.nose, me.habit.snout_up);
        let mut going = normalize(self.vel);
        if me.habit.shelter != Shelter::Hole {
            // Up and down it swims at a slant, not on its head
            going = slanted(going, *me.nose);
        }
        let w = ((speed / l - swim::DRIFTS) / swim::GOES).clamp(0.0, 1.0);
        let want = normalize(std::array::from_fn(|k| w * going[k] + (1.0 - w) * into[k]));
        let most = if matches!(self.act, Act::Chase | Act::Dodge) {
            school::TURN
        } else if lengths > HURRY {
            swim::TURN
        } else {
            me.habit.turn
        } * dt;
        if me.habit.shelter == Shelter::Hole {
            turn(me.nose, want, most);
        } else {
            turn_level(me.nose, slanted(want, *me.nose), most);
        }
        left
    }

    /// Drift off from other fishes that come too close.
    fn make_way(&mut self, me: &Swimmer, sea: &Sea, dt: f32) {
        for (p, l) in sea.others {
            let near = swim::NEAR * (l + me.length_m);
            let gap = dist(*p, *me.pos);
            if gap < near {
                let off = normalize(std::array::from_fn(|k| me.pos[k] - p[k]));
                self.vel = add_scaled(
                    self.vel,
                    off,
                    swim::PUSH * me.length_m * (1.0 - gap / near) * dt,
                );
            }
        }
    }

    /// Take fright with the others, and get out of the way of the one that chases it.
    fn heed(&mut self, me: &mut Swimmer, sea: &Sea, shoal: &Shoal, dt: f32) {
        if self.act == Act::InHole {
            self.dive_s = None;
            return;
        }
        if matches!(self.act, Act::Flee | Act::Retire) {
            return;
        }
        self.driven = false;
        let dives = |m: &Mate| m.flees && dist(m.pos, *me.pos) < school::SEEN_M;
        if self.dive_s.is_none() && shoal.mates.iter().any(dives) {
            self.dive_s = Some(self.dice.within(school::DIVES_S));
        }
        if let Some(left) = &mut self.dive_s {
            *left -= dt;
            if *left <= 0.0 {
                self.dive_s = None;
                self.prey = None;
                self.startle();
                return;
            }
        }
        let bully = shoal.mates.iter().find(|m| m.chases == Some(me.id));
        let Some(bully) = bully.filter(|_| matches!(self.act, Act::Hover | Act::Snap)) else {
            return;
        };
        self.follow_s = None;
        if self.dice.roll() < school::HIDES * me.bullied {
            self.startle();
            self.driven = true;
            return;
        }
        let away = towards(bully.pos, *me.pos);
        let wide = me.habit.room_m(me.length_m);
        let mut best = (0.0, None);
        for _ in 0..school::LOOKS {
            let aside: V3 = std::array::from_fn(|_| self.dice.between(-1.0, 1.0));
            let dir = normalize(add_scaled(away, aside, school::CHANCE));
            let to = add_scaled(*me.pos, dir, self.dice.within(school::OFF) * me.length_m);
            let far = dist(to, bully.pos);
            if far > best.0
                && sea.chart.room_at(sea.baked, to) > wide
                && sea.chart.clear(sea.baked, *me.pos, to, wide)
            {
                best = (far, Some(to));
            }
        }
        if let Some(to) = best.1 {
            self.way = vec![to];
            self.place = to;
            self.act = Act::Dodge;
        }
    }

    fn dodge(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let to = self.place;
        if self.swim_to(me, sea, to, school::DODGES, dt) < hover::CORNER * me.length_m
            || self.way.is_empty()
        {
            self.way.clear();
            self.act = Act::Hover;
            self.stay_s = self.dice.within(school::OFF_S);
        }
    }

    fn chase(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        self.chase_s -= dt;
        let mates = sea.shoal.map_or(&[][..], |s| &s.mates);
        let prey = mates.iter().find(|m| Some(m.id) == self.prey && !m.hides);
        let wide = swim::SLACK * me.habit.room_m(me.length_m);
        let prey = prey.map(|m| m.pos).filter(|&p| {
            self.chase_s > 0.0
                && dist(p, *me.pos) > school::CAUGHT * me.length_m
                && sea.chart.clear(sea.baked, *me.pos, p, wide)
        });
        let Some(prey) = prey else {
            // Back to its place
            self.prey = None;
            self.act = Act::Hover;
            self.chase_s = 0.0;
            self.way = Self::way(me, sea, self.place).unwrap_or_default();
            return;
        };
        // Not braking for it
        let to = add_scaled(prey, towards(*me.pos, prey), 2.0 * me.length_m);
        self.swim_to(me, sea, to, school::CHASES, dt);
    }

    /// Follow the leader, or chase one of the others. Returns whether it sets out on a chase.
    fn school(&mut self, me: &mut Swimmer, sea: &Sea, shoal: &Shoal, dt: f32) -> bool {
        if let Some((place, trips)) = shoal.leader {
            if self.followed != Some(trips) {
                self.followed = Some(trips);
                self.follow_s = Some(self.dice.within(school::FOLLOWS_S));
            }
            if let Some(left) = &mut self.follow_s {
                *left -= dt;
                if *left <= 0.0 {
                    self.follow_s = None;
                    let to = self.beside_others(me, sea, shoal, place);
                    if let Some(way) = Self::way(me, sea, to) {
                        self.place = to;
                        self.way = way;
                        self.stay_s = self.dice.within(me.habit.stay_s);
                    }
                }
            }
        }
        if self.dice.roll() >= shoal.chases_s * dt {
            return false;
        }
        // Rather the smallest
        let out = |m: &&Mate| !m.hides && m.bullied > 0.0;
        let all: f32 = shoal.mates.iter().filter(out).map(|m| m.bullied).sum();
        let mut left = self.dice.roll() * all;
        let prey = shoal.mates.iter().filter(out).find(|m| {
            left -= m.bullied;
            left <= 0.0
        });
        self.prey = prey.map(|m| m.id);
        if self.prey.is_none() {
            return false;
        }
        self.chase_s = self.dice.within(school::CHASE_S);
        self.way.clear();
        self.act = Act::Chase;
        true
    }

    /// A free place in the shoal that hangs around `middle`.
    fn beside_others(&mut self, me: &Swimmer, sea: &Sea, shoal: &Shoal, middle: V3) -> V3 {
        let wide = me.habit.room_m(me.length_m);
        let apart = school::APART * me.length_m;
        // A ball with room for all of them
        let size = apart * (0.75 / PI * (shoal.mates.len() + 1) as f32).cbrt();
        let mut best = (-1.0, middle);
        for _ in 0..school::LOOKS {
            let dir = normalize(std::array::from_fn(|_| self.dice.between(-1.0, 1.0)));
            let far = size * self.dice.roll().cbrt();
            let to = add_scaled(middle, [dir[0], school::FLAT * dir[1], dir[2]], far);
            let free = shoal.mates.iter().filter(|m| !m.hides);
            let free = free.map(|m| dist(m.place, to)).fold(apart, f32::min);
            if free > best.0
                && sea.chart.room_at(sea.baked, to) > wide
                && sea.chart.clear(sea.baked, middle, to, wide)
            {
                best = (free, to);
            }
        }
        best.1
    }

    /// Where it holds its place, how often it has led its shoal on, and what the others see of it.
    pub(crate) fn as_leader(&self) -> (V3, u32) {
        (self.place, self.trips)
    }

    pub(crate) fn as_mate(&self, id: u32, pos: V3, bullied: f32) -> Mate {
        Mate {
            id,
            pos,
            place: if self.started { self.place } else { pos },
            flees: self.act == Act::Flee && !self.driven,
            hides: matches!(self.act, Act::Flee | Act::Retire | Act::InHole),
            chases: self.prey,
            bullied,
        }
    }

    /// Choose a patch of rock or glass near by to pick at. Returns whether it found one.
    fn find_pick(&mut self, me: &Swimmer, sea: &Sea) -> bool {
        let p = &sea.baked.patches;
        let wide = pick::ROOM * me.habit.room_m(me.length_m);
        let mut best: Option<(f32, V3, V3)> = None;
        for _ in 0..pick::LOOKS {
            let i = self.dice.pick(p.len());
            let n = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let grows = PatchMaterial::from_u8(p.material[i]) != PatchMaterial::SandTop;
            let glass = PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock;
            if !grows || glass && !me.habit.glass || n[1].abs() > pick::STEEP {
                continue;
            }
            let at = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            let stand = add_scaled(at, n, pick::STAND * me.length_m);
            let far = dist(stand, *me.pos) + pick::CHANCE_M * self.dice.roll();
            if best.is_some_and(|b| b.0 <= far)
                || dist(stand, me.home.mouth) > me.habit.range_m
                || sea.chart.room_at(sea.baked, stand) < wide
                || sea
                    .chart
                    .room_at(sea.baked, add_scaled(at, n, pick::SNOUT * me.length_m))
                    < pick::SNOUT_ROOM * me.length_m
                || !fits(me, sea, stand, n.map(|x| -x))
            {
                continue;
            }
            best = Some((far, stand, n));
        }
        let Some((_, stand, n)) = best else {
            return false;
        };
        let wide = me.habit.room_m(me.length_m);
        let Some(way) = sea.chart.way(sea.baked, *me.pos, stand, wide) else {
            return false;
        };
        self.way = way;
        self.place = stand;
        self.into = n.map(|x| -x);
        self.bites = (pick::BITES + pick::BITES_RANGE * self.dice.roll()).floor();
        self.act = Act::Pick;
        true
    }

    /// Swim up to the patch and pick at it, a bite or two a second.
    fn pick(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        if sea.light < me.habit.bedtime {
            self.act = Act::Retire;
            self.way.clear();
            return;
        }
        if let Some(&next) = self.way.last() {
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            let near = if self.way.len() > 1 {
                pick::CORNER
            } else {
                pick::THERE
            };
            if left < near * me.length_m {
                self.way.pop();
            }
            return;
        }
        // A bite goes from 1 to 0; once the mouth has shut on the algae the head flicks aside
        let tearing = me.habit.tears && pick::TEAR.contains(&self.bites.rem_euclid(1.0));
        if tearing {
            let side = if self.bites.floor().rem_euclid(2.0) < 1.0 {
                pick::TEAR_ASIDE
            } else {
                -pick::TEAR_ASIDE
            };
            let aside = cross([0.0, 1.0, 0.0], self.into);
            let want = normalize(add_scaled(self.into, aside, side));
            turn(me.nose, want, pick::TEAR_TURN * dt);
        } else {
            let pace = if me.habit.tears {
                pick::TEAR_BACK
            } else {
                pick::TURN * me.habit.turn
            };
            let near = dot(*me.nose, self.into) > pick::TORN_FACES;
            let pace = if near {
                pace
            } else {
                pick::TURN * me.habit.turn
            };
            turn(me.nose, self.into, pace * dt);
        }
        let ready = tearing || dot(*me.nose, self.into) > pick::FACES;
        let mut dip = 0.0;
        if ready {
            let was = self.bites;
            self.bites -= pick::BITES_PER_S * dt;
            dip = (PI * self.bites.rem_euclid(1.0)).sin();
            self.gape = self.gape.max(pick::GAPE * dip);
            if was.ceil() != self.bites.ceil() {
                // Along a little with every bite
                let aside = cross([0.0, 1.0, 0.0], self.into);
                let step = self.dice.between(-pick::ALONG, pick::ALONG) * me.length_m;
                let to = add_scaled(self.place, aside, step);
                // Not up against a bump beside it
                if sea.chart.room_at(sea.baked, to) > pick::BESIDE_M {
                    self.place = to;
                }
            }
        }
        let to = add_scaled(self.place, self.into, pick::DIP * dip * me.length_m);
        // The mouth on the rock as it is drawn, not in it
        let snout = me.shape.ends().iter().map(|e| e.at[2]).fold(0.0, f32::max);
        let mouth = add_scaled(to, *me.nose, snout * me.length_m);
        let field = &sea.baked.field;
        let deep = -visual_rock_sdf(field, mouth, &VisualRockOptions::default());
        let to = add_scaled(to, self.into, -deep.max(0.0));
        let was = *me.pos;
        let ease = closing(pick::PACE, dt);
        *me.pos = std::array::from_fn(|k| was[k] + (to[k] - was[k]) * ease);
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(swim::LEAST_S));
        if self.bites <= 0.0 {
            self.act = Act::Hover;
            self.vel = me.nose.map(|x| -pick::BACK * me.length_m * x);
            self.stay_s = self.dice.within(pick::STAY_S);
            self.place = add_scaled(*me.pos, *me.nose, -pick::BACK_OFF * me.length_m);
        }
    }

    /// Take the step, but not into anything.
    fn move_by(&mut self, me: &mut Swimmer, sea: &Sea, room: f32, dt: f32) {
        let to = add_scaled(*me.pos, self.vel, dt);
        let have = sea.chart.room_at(sea.baked, to);
        *me.pos = to;
        if have < room {
            // Along the wall instead, and gently off it
            let off = sea.chart.away(sea.baked, to);
            let push = ((room - have) * swim::OFF * dt).min(swim::OFF_M_S * dt);
            *me.pos = add_scaled(to, off, push + (-dot(self.vel, off)).max(0.0) * dt);
        }
    }

    /// Along the bottom of its burrow to `goal`, a distance along the way out (m), at `lengths` body lengths per
    /// second. Returns how far it is (m).
    fn glide(&mut self, me: &mut Swimmer, sea: &Sea, goal: f32, lengths: f32, dt: f32) -> f32 {
        let burrow = me.burrow.expect("a burrow");
        let l = me.length_m;
        let ground = |x: f32, z: f32| sea.chart.sand_y(sea.baked, x, z);
        let [s, aside] = burrow.along(*me.pos);
        let left = goal - s;
        // Head first; it turns round before it goes
        let slope = (ground(
            me.pos[0] + dig::FEELS * l * burrow.out[0],
            me.pos[2] + dig::FEELS * l * burrow.out[1],
        ) - ground(
            me.pos[0] - dig::FEELS * l * burrow.out[0],
            me.pos[2] - dig::FEELS * l * burrow.out[1],
        )) / (2.0 * dig::FEELS * l);
        let way = left.signum();
        let heads = normalize([way * burrow.out[0], way * slope, way * burrow.out[1]]);
        let quick = if lengths > HURRY {
            swim::TURN
        } else {
            dig::TURN
        };
        turn_level(me.nose, heads, quick * dt);
        let faces = (dot(*me.nose, heads) / dig::FACES).clamp(0.0, 1.0).powi(2);
        let step = (lengths * l * faces * dt).min(left.abs() * closing(dig::STOPS, dt));
        let own = aside + (me.beside_m - aside) * closing(dig::STOPS, dt);
        let to = burrow.at(s + way * step, own, me.belly_m, ground);
        let most = (lengths.max(1.0) * l * dt).max(step);
        let was = *me.pos;
        *me.pos = [to[0], was[1] + (to[1] - was[1]).clamp(-most, most), to[2]];
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(swim::LEAST_S));
        left.abs()
    }

    /// Whether it is in its burrow, no more than `out` (body lengths) before the edge of the rock.
    fn below(me: &Swimmer, sea: &Sea, out: f32) -> bool {
        me.burrow.is_some_and(|b| {
            let [s, aside] = b.along(*me.pos);
            s < b.door_m + out * me.length_m
                && s > -me.length_m
                && aside.abs() < me.length_m
                && me.pos[1] < sea.baked.field.sand_height(me.pos[0], me.pos[2])
        })
    }

    /// Out of its burrow first, if it is in there. Returns whether it still is.
    fn come_out(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) -> bool {
        if !Self::below(me, sea, dig::OUT) {
            return false;
        }
        let out = me.burrow.expect("a burrow").door_m + 2.0 * dig::OUT * me.length_m;
        self.glide(me, sea, out, me.habit.cruise, dt);
        true
    }

    /// The way it spits the sand: ahead, or as near to that as it can without hitting a pane or rock.
    fn free_side(me: &Swimmer, sea: &Sea) -> V3 {
        /// Looked at in steps of so much to both sides (rad).
        const STEP: f32 = std::f32::consts::PI / 6.0;
        let level = normalize([me.nose[0], 0.0, me.nose[2]]);
        let ways = (0..12).map(|k: i32| STEP * ((k + 1) / 2) as f32 * [1.0, -1.0][k as usize % 2]);
        let ways = ways.map(|a| {
            let (s, c) = a.sin_cos();
            [
                c * level[0] + s * level[2],
                0.0,
                c * level[2] - s * level[0],
            ]
        });
        let room = |way: &V3| {
            let far = dig::SNOUT * me.length_m + dig::FLIES_M;
            let at = |k: f32| {
                sea.chart
                    .solid_at(sea.baked, add_scaled(*me.pos, *way, k * far))
            };
            at(0.5).min(at(1.0))
        };
        let free = ways.clone().find(|w| room(w) > dig::ROOM_M);
        let most = || ways.max_by(|a, b| room(a).total_cmp(&room(b)));
        free.or_else(most).unwrap_or(level)
    }

    /// Mouthful after mouthful out of its burrow.
    fn dig(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let l = me.length_m;
        let Some(burrow) = me.burrow else {
            self.act = Act::Hover;
            return;
        };
        if sea.light < me.habit.bedtime {
            self.act = Act::Retire;
            self.way.clear();
            return;
        }
        let ground = |x: f32, z: f32| sea.chart.sand_y(sea.baked, x, z);
        let mouth = burrow.door_m + 2.0 * dig::OUT * l;
        self.dig_s -= dt;
        match self.dig {
            Digs::There => {
                if Self::below(me, sea, dig::OUT) {
                    self.dig = Digs::Down;
                    return;
                }
                let to = burrow.at(mouth, 0.0, me.belly_m, ground);
                if self.go_to(me, sea, to, dt) {
                    self.dig = Digs::Down;
                }
            }
            Digs::Down => {
                // Its snout at the end of what is open
                let face = burrow
                    .open_to(ground)
                    .max(burrow.lies_at(l) - clear::AHEAD * l);
                if self.glide(me, sea, face + dig::SNOUT * l, me.habit.cruise, dt) < dig::THERE * l
                {
                    self.dig = Digs::Bites;
                    self.dig_s = dig::BITE_S;
                }
            }
            Digs::Bites => {
                self.gape = self.gape.max(pose::AJAR);
                let level = if self.sifting {
                    self.lies
                } else {
                    normalize([me.nose[0], 0.0, me.nose[2]])
                };
                let want = normalize(add_scaled(level, [0.0, 1.0, 0.0], -dig::NODS));
                turn(me.nose, want, dig::TURN * dt);
                if self.dig_s <= 0.0 {
                    self.gape = 1.0;
                    self.dig = Digs::Up;
                    if self.sifting {
                        self.dig = Digs::Sorts;
                        self.dig_s = guard::SORTS_S;
                    }
                }
            }
            Digs::Sorts => {
                let chews = 0.5 + 0.5 * (guard::CHEWS * self.dig_s).sin();
                self.gape = self.gape.max(guard::CHEWS_WIDE * chews);
                turn(me.nose, self.lies, dig::TURN * dt);
                if self.dig_s <= 0.0 {
                    self.dig = Digs::Spits;
                    self.dig_s = dig::SPIT_S;
                    self.spits += 1;
                    self.gape = 1.0;
                }
            }
            Digs::Up => {
                if self.glide(me, sea, mouth, me.habit.cruise, dt) < dig::THERE * l {
                    self.dig = Digs::Off;
                    // Beyond the ramp, to one side or the other
                    let far = burrow.lip_m + self.dice.within(dig::OFF) * l;
                    let aside = self.dice.between(-dig::ASIDE, dig::ASIDE) * l;
                    self.place = burrow.at(far, aside, me.belly_m + dig::OVER * l, ground);
                    if sea.chart.solid_at(sea.baked, self.place) < dig::OVER * l {
                        self.place =
                            burrow.at(burrow.lip_m, 0.0, me.belly_m + dig::OVER * l, ground);
                    }
                }
            }
            Digs::Off => {
                let to = self.place;
                if self.go_to(me, sea, to, dt) {
                    self.dig = Digs::Turns;
                    self.dig_s = dig::TURN_S;
                    self.into = Self::free_side(me, sea);
                }
            }
            Digs::Turns => {
                turn(me.nose, self.into, dig::TURN * dt);
                if self.dig_s <= 0.0 || dot(*me.nose, self.into) > dig::FACES {
                    self.dig = Digs::Spits;
                    self.dig_s = dig::SPIT_S;
                    self.spits += 1;
                    self.gape = 1.0;
                }
            }
            Digs::Spits => {
                let open = if self.dig_s > 0.5 * dig::SPIT_S {
                    1.0
                } else {
                    pose::AJAR
                };
                self.gape = self.gape.max(open);
                if self.dig_s <= 0.0 {
                    self.dig = Digs::There;
                    if self.sifting {
                        self.dig = Digs::Bites;
                        self.dig_s = dig::BITE_S;
                    }
                    self.loads = self.loads.saturating_sub(1);
                    if self.loads == 0 || !(me.works || self.sifting) {
                        self.act = Act::Hover;
                        self.way.clear();
                        self.place = *me.pos;
                        // From further off it brings what it has found to its shrimp
                        self.brings = self.sifting && me.helped && !me.on_guard();
                        self.stay_s = if self.brings {
                            0.0
                        } else if self.sifting {
                            self.dice.within(guard::STAYS_S)
                        } else {
                            0.0
                        };
                    }
                }
            }
        }
    }

    /// The way to `to`, its end first. Into its burrow and out of it that leads along the ramp.
    fn way(me: &Swimmer, sea: &Sea, to: V3) -> Option<Vec<V3>> {
        let l = me.length_m;
        let from = *me.pos;
        let wide = me.habit.room_m(l);
        let straight = |a: V3, b: V3| sea.chart.way(sea.baked, a, b, wide);
        let Some(burrow) = me.burrow else {
            return straight(from, to);
        };
        let ground = |x: f32, z: f32| sea.chart.sand_y(sea.baked, x, z);
        let home = |p: V3| burrow.is_near(p[0], p[2], 0.0);
        let before = burrow.lip_m + guard::BEFORE * l;
        let before = burrow.at(before, 0.0, me.belly_m + guard::OVER * l, ground);
        match (home(from), home(to)) {
            (true, false) => {
                let mut way = straight(before, to)?;
                way.push(before);
                Some(way)
            }
            (false, true) => {
                let mut way = straight(from, before)?;
                way.insert(0, to);
                Some(way)
            }
            _ => straight(from, to),
        }
    }

    /// Swim to `to` through open water. Returns whether it is there.
    fn go_to(&mut self, me: &mut Swimmer, sea: &Sea, to: V3, dt: f32) -> bool {
        if self.way.is_empty() {
            let wide = me.habit.room_m(me.length_m);
            let way = sea.chart.way(sea.baked, *me.pos, to, wide);
            self.way = way.unwrap_or_else(|| vec![to]);
        }
        let next = *self.way.last().expect("not empty");
        let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
        if self.way.is_empty() {
            // It got stuck, and tries again
            return dist(to, *me.pos) < dig::NEAR * me.length_m;
        }
        if left < dig::NEAR * me.length_m {
            self.way.pop();
            return self.way.is_empty();
        }
        false
    }

    fn go_in(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let fleeing = self.act == Act::Flee;
        if me.housed && Self::below(me, sea, dig::GOES_IN) {
            let pace = if fleeing {
                DART * go_in::SLOWER
            } else {
                me.habit.cruise
            };
            let goal = me.burrow.expect("a burrow").lies_at(me.length_m);
            if self.glide(me, sea, goal, pace, dt) < go_in::IN_M {
                self.act = Act::InHole;
                self.hide_s = self.dice.within(go_in::HIDE_S);
            }
            return;
        }
        let from = *me.pos;
        let home = me.home;
        // Into the crown of a coral and the sand from above, into a hole straight on
        let buried = !me.housed && home.is_buried(sea.baked, sea.chart);
        let up = match me.habit.shelter {
            _ if buried => [0.0, 1.0, 0.0],
            Shelter::Host => normalize(std::array::from_fn(|k| home.mouth[k] - home.hole[k])),
            _ => home.out,
        };
        let depth = dot(std::array::from_fn(|k| me.pos[k] - home.hole[k]), up);
        let aside = dist(*me.pos, add_scaled(home.hole, up, depth));
        let size = if me.habit.shelter == Shelter::Hole {
            1.0
        } else {
            (me.length_m / go_in::LENGTH_M).max(1.0)
        };
        let before = dist(*me.pos, home.mouth);
        let inside =
            aside < go_in::ASIDE_M * size && depth < dist(home.mouth, home.hole) + go_in::OUTSIDE_M;
        let swims = !inside && before > go_in::AT_MOUTH_M;
        if swims {
            if self.way.is_empty() {
                let wide = me.habit.room_m(me.length_m);
                let way = sea.chart.way(sea.baked, *me.pos, home.mouth, wide);
                self.way = way.unwrap_or_else(|| vec![home.mouth]);
            }
            let next = *self.way.last().expect("not empty");
            let left = self.swim_to(
                me,
                sea,
                next,
                if fleeing { DART } else { me.habit.cruise },
                dt,
            );
            let corner = if fleeing {
                go_in::CORNER_FRIGHT_M
            } else {
                go_in::CORNER_M
            };
            if left < corner * size && self.way.len() > 1 {
                self.way.pop();
            }
            // Too fast to stop at the mouth: straight on in
            if !(fleeing && left < go_in::STRAIGHT_ON_M * size && self.way.len() <= 1) {
                return;
            }
        }
        self.way.clear();
        self.seat = None;
        // Head first in a fright and into the sand, else turned round and backwards
        let want = if buried {
            let level = (1.0 - go_in::DIVE_DOWN * go_in::DIVE_DOWN).sqrt();
            let out = normalize([home.out[0], 0.0, home.out[2]]);
            [level * out[0], -go_in::DIVE_DOWN, level * out[2]]
        } else if fleeing {
            home.out.map(|x| -x)
        } else {
            home.out
        };
        let facing = dot(*me.nose, want);
        let most = if fleeing && swims {
            // It has turned already in this step
            0.0
        } else if fleeing {
            go_in::TURN_FRIGHT
        } else {
            go_in::TURN
        };
        if me.habit.shelter == Shelter::Hole || buried {
            turn(me.nose, want, most * dt);
        } else {
            turn_level(me.nose, want, most * dt);
        }
        let pace = if fleeing {
            DART * go_in::SLOWER
        } else if buried {
            if facing > go_in::DIVE_FACES {
                go_in::DIVE
            } else {
                0.0
            }
        } else {
            BACK_IN * ((facing - go_in::FACES) / go_in::FACES_MORE).clamp(0.0, 1.0)
        } * me.length_m;
        let left = dist(*me.pos, home.hole);
        let aim = match me.habit.shelter {
            Shelter::Hole => home.hole,
            _ if buried => home.hole,
            _ => add_scaled(
                home.hole,
                up,
                (depth - go_in::DEEPER_M + go_in::OFF_LINE * aside).max(0.0),
            ),
        };
        let ahead = normalize(std::array::from_fn(|k| aim[k] - me.pos[k]));
        let v = pace.min(go_in::BRAKES * left);
        let ease = closing(go_in::PACE, dt);
        for k in 0..3 {
            self.vel[k] += (v * ahead[k] - self.vel[k]) * ease;
        }
        if buried {
            // The sand gives way
            *me.pos = add_scaled(*me.pos, self.vel, dt);
        } else {
            self.move_by(me, sea, go_in::ROOM * HOLE_ROOM_M, dt);
        }
        // One that goes straight on in has swum already in this step
        let most = DART * me.length_m * dt;
        let step = dist(*me.pos, from);
        if step > most {
            *me.pos = std::array::from_fn(|k| from[k] + (me.pos[k] - from[k]) * most / step);
        }
        if left < go_in::IN_M {
            self.act = Act::InHole;
            self.hide_s = self.dice.within(go_in::HIDE_S);
        }
    }

    fn lie(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        // Turned round, it looks out
        let most = go_in::TURN_INSIDE * dt;
        if me.habit.shelter == Shelter::Hole {
            turn(me.nose, me.home.out, most);
        } else {
            turn_level(me.nose, me.home.out, most);
        }
        let ease = closing(go_in::REST, dt);
        let breath = go_in::BREATH_M * (go_in::BREATH * self.clock).sin();
        let to = add_scaled(me.home.hole, me.home.out, breath);
        *me.pos = std::array::from_fn(|k| me.pos[k] + (to[k] - me.pos[k]) * ease);
        self.vel = [0.0; 3];
        if sea.light < me.habit.bedtime {
            self.hide_s = self.hide_s.max(go_in::DAWN_S);
            return;
        }
        self.hide_s -= dt;
        if me.housed && self.hide_s <= 0.0 {
            self.act = Act::Hover;
            self.way.clear();
            self.stay_s = 0.0;
            return;
        }
        if self.hide_s <= 0.0 && dot(*me.nose, me.home.out) > go_in::LOOKS_OUT {
            self.act = Act::Hover;
            self.place = me.home.places[self.dice.pick(me.home.places.len())];
            self.way = sea
                .chart
                .way(
                    sea.baked,
                    me.home.mouth,
                    self.place,
                    me.habit.room_m(me.length_m),
                )
                .unwrap_or_else(|| vec![self.place]);
            self.way.push(me.home.mouth);
            self.stay_s = self.dice.within(me.habit.stay_s);
        }
    }

    fn find_cleaner(&mut self, me: &Swimmer, sea: &Sea) -> bool {
        self.clean_s = cleaner::AGAIN_S;
        let mut free: Vec<&Station> = sea.cleaners.iter().collect();
        free.retain(|c| c.free && !sea.taken.contains(&c.id));
        let wide = me.habit.room_m(me.length_m);
        let more = (cleaner::FURTHER * (me.length_m - cleaner::LENGTH_M)).max(0.0);
        free.sort_by(|a, b| dist(a.pos, *me.pos).total_cmp(&dist(b.pos, *me.pos)));
        for c in free {
            // A place a few centimetres off, in the open, in plain sight of it, where it can come
            let spot = all_ways()
                .filter(|w| dot(*w, c.normal) > cleaner::BEFORE)
                .flat_map(|w| cleaner::OFF_M.map(|r| add_scaled(c.pos, w, r + more)))
                .filter(|p| {
                    let from = add_scaled(c.pos, c.normal, cleaner::EYE_M);
                    sea.chart.room_at(sea.baked, *p) > cleaner::ROOM_M.max(wide)
                        && sea.chart.clear(sea.baked, from, *p, cleaner::SIGHT_M)
                        && sea
                            .water
                            .course(c.pos, c.normal, *p, towards(*p, c.pos))
                            .is_some()
                })
                .max_by(|a, b| {
                    let like = |p: V3| p[2] - cleaner::FAR * dist(p, c.pos);
                    like(*a).total_cmp(&like(*b))
                });
            let way = spot.and_then(|p| Some((p, sea.chart.way(sea.baked, *me.pos, p, wide)?)));
            if let Some((p, way)) = way {
                self.act = Act::Visit;
                self.host = Some(c.id);
                self.place = p;
                self.way = way;
                self.waited = 0.0;
                self.served = false;
                return true;
            }
        }
        false
    }

    fn visit(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let host = sea.cleaners.iter().find(|c| Some(c.id) == self.host);
        let on_me = host.is_some_and(|c| c.on == Some(me.id));
        self.served |= on_me;
        let done = match host {
            None => true,
            // It has left again, or never came
            Some(_) => {
                (self.served && !on_me) || (!self.served && self.waited > cleaner::PATIENCE_S)
            }
        };
        if done || sea.light < me.habit.bedtime {
            self.act = Act::Hover;
            self.host = None;
            self.way.clear();
            self.stay_s = cleaner::STAY_S;
            let again = if self.served {
                cleaner::SERVED_S
            } else {
                cleaner::NOT_SERVED_S
            };
            self.clean_s = self.dice.within(again);
            // Shakes itself, and off
            self.bout = cleaner::SHAKES;
            self.flick_s = 0.0;
            return;
        }
        if let Some(&next) = self.way.last() {
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            if left < cleaner::CORNER_M && (self.way.len() > 1 || left < cleaner::THERE_M) {
                self.way.pop();
            }
            return;
        }
        // Side on to the shrimp, snout a little up, mouth ajar, still but for its breath
        self.waited += dt;
        let host = host.expect("not done").pos;
        let to: V3 = std::array::from_fn(|k| host[k] - self.place[k]);
        let mut across = normalize(cross([0.0, 1.0, 0.0], to));
        if !on_me && dot(across, *me.nose) < 0.0 {
            across = across.map(|x| -x);
        }
        if !on_me {
            let want = normalize(add_scaled(across, [0.0, cleaner::SNOUT_UP, 0.0], 1.0));
            turn(me.nose, want, cleaner::TURN * dt);
        }
        self.gape = self.gape.max(pose::AJAR);
        let ride = [
            0.0,
            cleaner::BREATH_M * (cleaner::BREATH * self.clock).sin(),
            0.0,
        ];
        let ease = closing(cleaner::REST, dt);
        let place = add_scaled(self.place, ride, 1.0);
        let was = *me.pos;
        *me.pos = std::array::from_fn(|k| was[k] + (place[k] - was[k]) * ease);
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(swim::LEAST_S));
    }
}

fn towards(from: V3, to: V3) -> V3 {
    normalize(std::array::from_fn(|k| to[k] - from[k]))
}

/// A hovering fish points straight into a current of this speed (m/s), and keeps its heading in still water.
const FEELS_M_S: f32 = 0.015;
/// Steepest slant of a fish on its way: the sine of 30 degrees.
const STEEPEST: f32 = 0.5;
/// With less than this of its way level, it goes by its heading.
const LEVEL: f32 = 0.3;
/// A turn slows down towards its end: over about a third of what is left to turn, but not less than this (rad),
/// and it still covers this share of it.
const TURN_ENDS: f32 = 3.0;
const TURN_ENDS_RAD: f32 = 0.15;
const TURN_LEAST: f32 = 0.02;

/// How much of `left` (rad) a turn of `most` covers, before it slows down.
fn turn_share(left: f32, most: f32) -> f32 {
    1.0 - (-most * TURN_ENDS / left.max(TURN_ENDS_RAD)).exp()
}

/// Which way a hovering fish points: into the current, its snout `up`.
fn into_current(flow: &FlowFieldCache, p: V3, nose: V3, up: f32) -> V3 {
    let v = current(flow, p);
    let speed = v[0].hypot(v[2]);
    let w = (speed / FEELS_M_S).min(1.0);
    let level = normalize([nose[0], 0.0, nose[2]]);
    let against = [-v[0] / speed.max(1e-5), 0.0, -v[2] / speed.max(1e-5)];
    let dir = normalize(std::array::from_fn(|k| {
        w * against[k] + (1.0 - w) * level[k]
    }));
    normalize([dir[0], up, dir[2]])
}

/// `v` at a slant of 30 degrees at most; one that points straight up or down gets the heading of `to`.
fn slanted(v: V3, to: V3) -> V3 {
    let far = |v: V3| v[0].hypot(v[2]);
    let slant = v[1].clamp(-STEEPEST, STEEPEST);
    let level = if far(v) > LEVEL { v } else { to };
    let k = (1.0 - slant * slant).sqrt() / far(level).max(1e-3);
    normalize([k * level[0], slant, k * level[2]])
}

/// Whether it can pick from `stand` with its fins and tail clear of everything solid.
fn fits(me: &Swimmer, sea: &Sea, stand: V3, nose: V3) -> bool {
    let body = Drive {
        pos: stand,
        nose,
        length_m: me.length_m,
        ..Default::default()
    };
    let behind = me.shape.ends().iter().filter(|e| e.at[2] <= clear::SNOUT);
    behind.into_iter().all(|e| {
        let p = place(&body, e.with(pose::PICKING));
        sea.chart.solid_at(sea.baked, p) > 0.0
    })
}

/// `v` as a heading, unless that points nearly straight up or down: then `was`.
fn slanted_nose(v: V3, was: V3) -> V3 {
    let v = normalize(v);
    if v[1].abs() > STEEPEST.max(was[1].abs()) {
        was
    } else {
        v
    }
}

/// Like [`turn`], but round sideways and never over its head.
fn turn_level(nose: &mut V3, want: V3, most: f32) {
    use std::f32::consts::TAU;
    let yaw = nose[0].atan2(nose[2]);
    let left = (want[0].atan2(want[2]) - yaw + PI).rem_euclid(TAU) - PI;
    let ease = turn_share(left.abs(), most);
    let yaw = yaw + left.signum() * most.min(left.abs() * ease);
    let slant = nose[1] + (want[1] - nose[1]).clamp(-most, most) * ease.max(TURN_LEAST);
    let level = (1.0 - slant * slant).max(0.0).sqrt();
    *nose = [level * yaw.sin(), slant, level * yaw.cos()];
}

/// Turn `nose` towards `want` by at most `most` (rad).
fn turn(nose: &mut V3, want: V3, most: f32) {
    let cos = dot(*nose, want).clamp(-1.0, 1.0);
    let angle = cos.acos();
    if angle < 1e-4 {
        return;
    }
    let mut aside: V3 = std::array::from_fn(|k| want[k] - cos * nose[k]);
    if dist(aside, [0.0; 3]) < 1e-3 {
        // Dead astern: round sideways
        aside = cross([0.0, 1.0, 0.0], *nose);
        if dist(aside, [0.0; 3]) < 1e-3 {
            aside = [1.0, 0.0, 0.0];
        }
    }
    let aside = normalize(aside);
    let a = most.min(angle * turn_share(angle, most).max(TURN_LEAST));
    *nose = normalize(std::array::from_fn(|k| {
        nose[k] * a.cos() + aside[k] * a.sin()
    }));
}
