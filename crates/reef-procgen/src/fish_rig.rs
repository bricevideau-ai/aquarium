//! Moves the meshes of [`crate::fish`] and [`crate::fish_plan`]. A hovering firefish holds its place with its pectoral fins and
//! ripples along the long fins, beats its tail when it swims, folds its fins when it darts, and
//! flicks its white pennant. The other fishes go by the same bones, each with its own [`Gait`]: tangs
//! row with their pectoral fins and beat the tail only in a hurry.

use crate::fish::{
    self, pectoral_joints, pelvic_joints, pennant, spine_joint, BONES, FRONT, PECTORAL_BONES,
    PELVIC_BONES, PENNANT, PENNANT_BONES, SPINE,
};
use crate::fish_plan::{Plan, ANTHIAS, CARDINALFISH, CLOWNFISH, PURPLE_TANG, WRASSE, YELLOW_TANG};
use crate::fish_plan_more::{
    BLENNY, BLUE_TANG, CHROMIS, FLAME_ANGEL, FOXFACE, MANDARIN, PINK_GOBY, ROYAL_GRAMMA,
    WATCHMAN_GOBY, YELLOW_WRASSE,
};
use crate::proc_mesh::{
    add, cross, dot, length, lerp, mat_mul, mat_vec, normalize, rot_x, rot_y, rot_z, scale3,
    smoothstep, sub,
};
use crate::rigid::{own_time, transpose, Bone, M3};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

type V3 = [f32; 3];

/// Breaths per second (by eye from films), and how many times as many more at full effort: 1.74 times
/// the usual in water with half its oxygen, as in sticklebacks (`docs/sources/reef-fishes.md`).
const BREATHS_PER_S: f32 = 1.6;
const PANTS: f32 = 1.67;
/// How much further the gill covers lift, and how far the mouth opens with each breath, at full
/// effort (by eye).
const HEAVES: f32 = 4.0;
const MOUTHS: f32 = 2.0;
/// One flick of the pennant takes this long (s, by eye).
const FLICK_S: f32 = 0.26;

/// Least and most beats of the tail per second, whatever its speed.
const BEATS_PER_S: [f32; 2] = [0.9, 11.0];
/// Rowing gets no faster from this speed on (body lengths per second).
const ROWS_UP_TO: f32 = 3.0;
/// Ripples along the long fins per second, and their height, when hovering and when swimming (by eye).
const RIPPLES_PER_S: [f32; 2] = [1.5, 3.0];
const RIPPLE: [f32; 2] = [0.16, 0.05];
/// Fins are folded by this share between these speeds (body lengths per second).
const FOLDED: f32 = 0.85;
const FOLDS_AT: [f32; 2] = [2.0, 5.0];
/// How much later (rad of a beat) each link of the back swings than the one before.
const WAVE_LAG: f32 = 0.50;
/// Bend of each link in a turn (rad for each rad/s), and at most.
const BENDS: f32 = 0.035;
const BENDS_MOST: f32 = 0.16;
/// The pennant is laid back so far with folded fins, and in a flick (rad).
const LAID_BACK: f32 = 0.95;
const FLICKED: f32 = 0.62;
/// Pectoral fins, by eye: share of the sculling left at speed, how far they stand off when folded and spread, and
/// how far they swing and twist (rad).
const AT_SPEED: f32 = 0.35;
const PECTORAL_OPEN: [f32; 2] = [-0.22, 0.50];
const SCULL: f32 = 0.42;
const SCULL_TWIST: f32 = 0.40;
/// Pelvic fins lie back by this when folded (rad).
const PELVIC_FOLDED: f32 = 0.68;
/// Jumps of the eyes per second, sideways and up, and how far they look up against sideways.
const LOOKS_PER_S: [f32; 2] = [0.9, 0.7];
const LOOKS_UP: f32 = 0.6;
/// A goby warns its shrimp with a quiver of the tail: how long (s), how many beats a second, and how far each link
/// swings (rad), by eye.
const QUIVER_S: f32 = 0.7;
const QUIVERS_PER_S: f32 = 6.0;
const QUIVER: f32 = 0.16;
/// Propped on its front fins: these links lay the hind part flat again, and the middle comes down by this for each rad.
const LEVELS_OFF: usize = 3;
/// It raises its head less and less where its snout points up already, between these (y of the way it points).
const UPHILL: [f32; 2] = [0.12, 0.42];
const COMES_DOWN: f32 = 0.10;
/// The pectoral fins then stand off by this and their tips point down by this (rad); the pelvic fins stand steeper and
/// further apart by these (rad). Little is left of the sculling.
const PLANTED: [f32; 2] = [0.62, 0.42];
const PELVIC_PLANTED: [f32; 2] = [0.45, 0.30];
const SCULLS_PLANTED: f32 = 0.10;
/// A dead fish: sag of each link (rad), spread of the fins, and open mouth.
const DEAD_SAG: f32 = -0.010;
const DEAD_FINS: f32 = 0.25;
const DEAD_GAPE: f32 = 0.35;

/// How quickly the drawn fish follows what it is told (1/s, unless noted), by eye.
mod follow {
    /// It starts anew after a jump of so many body lengths.
    pub const JUMPS: f32 = 1.5;
    pub const SPEED: f32 = 14.0;
    pub const YAW: f32 = 12.0;
    pub const PITCH: f32 = 8.0;
    /// No turn is taken to be faster than this (rad/s).
    pub const TURNS_MOST: f32 = 12.0;
    /// Each link of the back after the one before.
    pub const LINK: f32 = 60.0;
    pub const FINS: f32 = 9.0;
    /// It props itself up, and lets itself down.
    pub const PROPS: f32 = 5.0;
    /// The first link of the pennant, and how much less for each further one.
    pub const PENNANT: [f32; 2] = [14.0, 1.6];
}

/// Whose body it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Firefish,
    YellowTang,
    PurpleTang,
    Clownfish,
    Anthias,
    Cardinalfish,
    Wrasse,
    BlueTang,
    Foxface,
    FlameAngel,
    RoyalGramma,
    Chromis,
    YellowWrasse,
    Blenny,
    WatchmanGoby,
    Mandarin,
    PinkGoby,
}

/// How a species swims.
#[derive(Clone, Copy, Debug)]
struct Gait {
    /// Distance covered per beat of the tail, in body lengths (0.6 to 0.8 is usual for fishes).
    stride: f32,
    /// Speeds (body lengths per second) between which the tail takes over from the pectoral fins.
    tail_from: [f32; 2],
    /// How far each link bends when hovering and when swimming, and how much more the hind ones do.
    wave: [f32; 2],
    behind: i32,
    /// Strokes of the pectoral fins per second when hovering, and how much more often at speed.
    sculls_per_s: f32,
    hurry: f32,
    /// How far they swing (1 as a firefish does), and whether both go together (0) or by turns.
    row: f32,
    turns: f32,
    /// Swing of the head against the tail when hovering and when swimming (rad).
    wag: [f32; 2],
    /// The hind part of a hovering fish hangs by this much (rad per link).
    hang: f32,
    /// At rest it props itself on its front fins, with the head raised by this much (rad).
    props: f32,
    /// How far the gill covers (1 as in a firefish) and the mouth move with every breath.
    pumps: [f32; 2],
}

const FIREFISH_GAIT: Gait = Gait {
    stride: 0.65,
    tail_from: [0.15, 1.6],
    wave: [0.016, 0.34],
    behind: 2,
    sculls_per_s: 2.4,
    hurry: 0.0,
    row: 1.0,
    turns: 0.55,
    wag: [0.012, 0.085],
    hang: 1.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// Tangs keep the deep body stiff and swing only its hind end.
const TANG_GAIT: Gait = Gait {
    stride: 0.75,
    tail_from: [0.8, 2.6],
    wave: [0.006, 0.30],
    behind: 5,
    sculls_per_s: 1.7,
    hurry: 0.9,
    row: 1.55,
    turns: 0.5,
    wag: [0.010, 0.050],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// Clownfish waddle: the whole body swings, and large pectoral fins row by turns.
const CLOWNFISH_GAIT: Gait = Gait {
    stride: 0.50,
    tail_from: [0.1, 1.8],
    wave: [0.050, 0.27],
    behind: 2,
    sculls_per_s: 2.6,
    hurry: 0.6,
    row: 1.5,
    turns: 0.5,
    wag: [0.050, 0.130],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

const ANTHIAS_GAIT: Gait = Gait {
    stride: 0.65,
    tail_from: [0.3, 1.9],
    wave: [0.012, 0.28],
    behind: 3,
    sculls_per_s: 2.2,
    hurry: 0.4,
    row: 1.2,
    turns: 0.5,
    wag: [0.012, 0.070],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// It hangs nearly still and sculls.
const CARDINALFISH_GAIT: Gait = Gait {
    stride: 0.50,
    tail_from: [0.5, 2.2],
    wave: [0.010, 0.20],
    behind: 3,
    sculls_per_s: 2.4,
    hurry: 0.4,
    row: 1.0,
    turns: 0.5,
    wag: [0.008, 0.050],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// It rows with its pectoral fins and uses its tail only in a hurry.
const WRASSE_GAIT: Gait = Gait {
    stride: 0.60,
    tail_from: [1.4, 3.2],
    wave: [0.015, 0.24],
    behind: 2,
    sculls_per_s: 3.0,
    hurry: 0.8,
    row: 1.8,
    turns: 0.5,
    wag: [0.015, 0.080],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// Rabbitfishes row and swing the hind half of the body.
const FOXFACE_GAIT: Gait = Gait {
    behind: 4,
    tail_from: [0.5, 2.0],
    row: 1.2,
    ..TANG_GAIT
};

/// Dwarf angelfishes scull by turns and flit about with short bursts of the tail.
const ANGEL_GAIT: Gait = Gait {
    stride: 0.60,
    tail_from: [0.6, 2.2],
    wave: [0.008, 0.26],
    behind: 4,
    sculls_per_s: 2.2,
    hurry: 0.7,
    row: 1.4,
    turns: 0.5,
    wag: [0.010, 0.055],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

/// Bottom dwellers lie still, and swim in short hops with the whole body.
const BLENNY_GAIT: Gait = Gait {
    stride: 0.60,
    tail_from: [0.3, 1.2],
    wave: [0.004, 0.36],
    behind: 2,
    sculls_per_s: 0.5,
    hurry: 0.0,
    row: 0.35,
    turns: 0.5,
    wag: [0.0, 0.090],
    hang: 0.0,
    props: 0.10,
    pumps: [2.2, 0.30],
};

/// Gobies rest on their pectoral and pelvic fins with the head up, and pump water with mouth and gill covers.
const GOBY_GAIT: Gait = Gait {
    props: 0.17,
    pumps: [2.8, 0.45],
    ..BLENNY_GAIT
};

/// It hovers just over the ground on its pectoral fins, which never rest.
const MANDARIN_GAIT: Gait = Gait {
    stride: 0.45,
    tail_from: [1.2, 3.0],
    wave: [0.006, 0.22],
    behind: 3,
    sculls_per_s: 4.5,
    hurry: 0.5,
    row: 0.9,
    turns: 0.5,
    wag: [0.004, 0.050],
    hang: 0.0,
    props: 0.0,
    pumps: [1.0, 0.0],
};

impl Shape {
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

    /// Its outlines; the firefish has functions of its own.
    pub fn plan(self) -> Option<&'static Plan> {
        match self {
            Self::Firefish => None,
            Self::YellowTang => Some(&YELLOW_TANG),
            Self::PurpleTang => Some(&PURPLE_TANG),
            Self::Clownfish => Some(&CLOWNFISH),
            Self::Anthias => Some(&ANTHIAS),
            Self::Cardinalfish => Some(&CARDINALFISH),
            Self::Wrasse => Some(&WRASSE),
            Self::BlueTang => Some(&BLUE_TANG),
            Self::Foxface => Some(&FOXFACE),
            Self::FlameAngel => Some(&FLAME_ANGEL),
            Self::RoyalGramma => Some(&ROYAL_GRAMMA),
            Self::Chromis => Some(&CHROMIS),
            Self::YellowWrasse => Some(&YELLOW_WRASSE),
            Self::Blenny => Some(&BLENNY),
            Self::WatchmanGoby => Some(&WATCHMAN_GOBY),
            Self::Mandarin => Some(&MANDARIN),
            Self::PinkGoby => Some(&PINK_GOBY),
        }
    }

    fn gait(self) -> &'static Gait {
        match self {
            Self::Firefish => &FIREFISH_GAIT,
            Self::YellowTang | Self::PurpleTang | Self::BlueTang => &TANG_GAIT,
            Self::Clownfish => &CLOWNFISH_GAIT,
            Self::Anthias => &ANTHIAS_GAIT,
            Self::Cardinalfish => &CARDINALFISH_GAIT,
            Self::Wrasse | Self::YellowWrasse => &WRASSE_GAIT,
            Self::Foxface => &FOXFACE_GAIT,
            Self::FlameAngel => &ANGEL_GAIT,
            Self::RoyalGramma | Self::Chromis => &ANTHIAS_GAIT,
            Self::Blenny => &BLENNY_GAIT,
            Self::WatchmanGoby | Self::PinkGoby => &GOBY_GAIT,
            Self::Mandarin => &MANDARIN_GAIT,
        }
    }

    fn joint(self, k: usize) -> V3 {
        match self.plan() {
            Some(p) => [0.0, 0.0, FRONT - (p.neck + p.link * (k as f32 - 1.0))],
            None => spine_joint(k),
        }
    }

    fn pectoral(self, right: bool) -> [V3; 2] {
        match self.plan() {
            Some(p) => p.paired_joints(&p.pectoral, right),
            None => pectoral_joints(right),
        }
    }

    fn pelvic(self, right: bool) -> [V3; 2] {
        match self.plan() {
            Some(p) => p.paired_joints(&p.pelvic, right),
            None => pelvic_joints(right),
        }
    }

    /// Distance (in body lengths) from the skin of a straight fish to `p`.
    pub fn body_distance(self, p: V3) -> f32 {
        match self.plan() {
            Some(plan) => plan.body_distance(p),
            None => fish::body_distance(p),
        }
    }

    /// A place on its flank `s` from the snout, on its right side (+1) or left (-1), and the way out
    /// from the skin.
    pub fn flank(self, s: f32, side: f32) -> (V3, V3) {
        match self.plan() {
            Some(plan) => plan.flank(s, side),
            None => fish::flank(s, side),
        }
    }
}

/// A point where the fish reaches furthest out, fins included (body lengths, straight fish).
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub at: V3,
    /// How far folding its fins draws the point in.
    pub folds: V3,
}

impl End {
    /// Where it is with the fins spread by `fins` (0..1).
    pub fn with(&self, fins: f32) -> V3 {
        add(self.at, scale3(self.folds, 1.0 - fins))
    }
}

impl Shape {
    /// The points that touch things first: the furthest ones of body and fins in directions all around it. The
    /// pennant of a firefish and the paired fins are left out, they give way.
    pub fn ends(self) -> &'static [End] {
        static ENDS: OnceLock<Vec<Vec<End>>> = OnceLock::new();
        &ENDS.get_or_init(|| Self::ALL.iter().map(|s| s.find_ends()).collect())[self as usize]
    }

    fn find_ends(self) -> Vec<End> {
        /// Directions around it, seen from the side.
        const ROUND: usize = 14;
        let (body, fins) = match self.plan() {
            Some(p) => (p.mesh(), p.fins()),
            None => (fish::fish_mesh(), fish::fish_fins()),
        };
        // How far the shader folds fins of the back and belly down and back, and the tail together
        let [down, back] = match self {
            Self::Firefish => [0.82, 0.35],
            _ => [0.62, 0.45],
        };
        const TAIL: f32 = 0.38;
        let mut all: Vec<End> = Vec::new();
        for m in [&body, &fins] {
            for (i, &at) in m.positions.iter().enumerate() {
                let extra = m.uvs[i][1] * m.uv2s[i][1];
                let folds = match (m.uv2s[i][0] + 0.5) as u32 {
                    fish::PART_BODY => [0.0; 3],
                    fish::PART_DORSAL2 => [0.0, -down * extra, -back * extra],
                    fish::PART_ANAL => [0.0, down * extra, -back * extra],
                    fish::PART_CAUDAL => [0.0, -TAIL * m.uvs[i][1] * at[1], 0.0],
                    _ => continue,
                };
                all.push(End { at, folds });
            }
        }
        let furthest = |way: V3| {
            let far = |e: &&End| dot(e.at, way);
            *all.iter()
                .max_by(|a, b| far(a).total_cmp(&far(b)))
                .expect("a mesh")
        };
        let mut ends: Vec<End> = Vec::new();
        let round = (0..ROUND).map(|k| {
            let a = TAU * k as f32 / ROUND as f32;
            [0.0, a.sin(), a.cos()]
        });
        for way in round.chain([[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]]) {
            let e = furthest(way);
            /// Points nearer to each other than this count as one.
            const SAME: f32 = 0.03;
            if ends.iter().all(|o| length(sub(o.at, e.at)) > SAME) {
                ends.push(e);
            }
        }
        ends
    }
}

/// What the animal is doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    pub shape: Shape,
    /// Its middle, the way its snout points, and how far it leans over to its right side (rad).
    pub pos: V3,
    pub nose: V3,
    pub lean: f32,
    pub length_m: f32,
    /// How far the fins are spread, 0..1.
    pub fins: f32,
    /// Flicks of the pennant so far: one more starts another.
    pub flicks: u32,
    /// How far the mouth is open, 0..1.
    pub gape: f32,
    /// How hard it breathes, 0 (at ease) to 1.
    pub effort: f32,
    /// It rests on the ground.
    pub sits: bool,
    /// Warnings with a quiver of the tail so far: one more starts another.
    pub warnings: u32,
    pub dead: bool,
}

/// What the shader needs.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// A quaternion and a shift per bone.
    pub bones: [[f32; 8]; BONES],
    /// Phase of the ripple along the long fins and its height.
    pub ripple: [f32; 2],
    pub fins: f32,
    pub gape: f32,
    /// How far the gill covers stand off: 0..1, more when it breathes hard.
    pub breath: f32,
    /// Where the pupils look: forwards and up, -1..1.
    pub gaze: [f32; 2],
}

pub struct Rig {
    pub time: f32,
    /// Phase of the pectoral fins of a fish that rows faster the faster it swims.
    row: f32,
    known: bool,
    last_pos: V3,
    last_nose: V3,
    /// Speed (body lengths per second), turning sideways and up (rad/s), all smoothed.
    speed: f32,
    yaw: f32,
    pitch: f32,
    /// The bend of a turn runs down the back.
    turn: [f32; SPINE],
    beat: f32,
    /// Phase of its breathing.
    lungs: f32,
    ripple: f32,
    fins: f32,
    flicks: u32,
    flick_s: f32,
    /// How far it is propped on its front fins, 0..1.
    propped: f32,
    warnings: u32,
    quiver_s: f32,
    /// Sideways swing of each link of the pennant.
    sway: [f32; PENNANT],
}

/// Right, up and ahead of an animal that points its nose along `nose`, as columns.
pub fn frame(nose: V3, lean: f32) -> M3 {
    let ahead = normalize(nose);
    let side = cross([0.0, 1.0, 0.0], ahead);
    let right = if length(side) > 1e-3 {
        normalize(side)
    } else {
        [1.0, 0.0, 0.0]
    };
    let turn = transpose([right, cross(ahead, right), ahead]);
    mat_mul(turn, rot_z(-lean))
}

impl Rig {
    /// `seed` keeps animals from moving in step.
    pub fn new(seed: u32) -> Self {
        Self {
            time: own_time(seed),
            row: 0.0,
            known: false,
            last_pos: [0.0; 3],
            last_nose: [0.0, 0.0, 1.0],
            speed: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            turn: [0.0; SPINE],
            beat: 0.0,
            // Anywhere in a breath
            lungs: (seed % 64) as f32 * 0.1,
            ripple: 0.0,
            fins: 1.0,
            flicks: 0,
            flick_s: 1.0,
            propped: 0.0,
            warnings: 0,
            quiver_s: QUIVER_S,
            sway: [0.0; PENNANT],
        }
    }

    /// Move on by `dt` seconds.
    pub fn advance(&mut self, d: &Drive, dt: f32) -> Pose {
        let len = d.length_m;
        let gait = d.shape.gait();
        let stand = frame(d.nose, d.lean);
        if !self.known || length(sub(d.pos, self.last_pos)) > follow::JUMPS * len {
            self.known = true;
            self.speed = 0.0;
            self.last_pos = d.pos;
            self.last_nose = d.nose;
            self.flicks = d.flicks;
            self.warnings = d.warnings;
            self.propped = if d.sits { 1.0 } else { 0.0 };
        }
        if dt > 0.0 && !d.dead {
            self.time += dt;
            let soft = |rate: f32| 1.0 - (-rate * dt).exp();
            let moved = scale3(sub(d.pos, self.last_pos), 1.0 / (dt * len));
            self.speed = lerp(self.speed, length(moved), soft(follow::SPEED));
            // How fast the nose turns, seen from the fish
            let was: V3 =
                std::array::from_fn(|k| (0..3).map(|i| stand[i][k] * self.last_nose[i]).sum());
            let rate =
                |x: f32| (x.atan2(was[2]) / dt).clamp(-follow::TURNS_MOST, follow::TURNS_MOST);
            self.yaw = lerp(self.yaw, rate(-was[0]), soft(follow::YAW));
            self.pitch = lerp(self.pitch, rate(-was[1]), soft(follow::PITCH));
            self.turn[0] = self.yaw;
            for k in 1..SPINE {
                self.turn[k] = lerp(self.turn[k], self.turn[k - 1], soft(follow::LINK));
            }
            let beats = (self.speed / gait.stride).clamp(BEATS_PER_S[0], BEATS_PER_S[1]);
            self.row =
                (self.row + TAU * gait.hurry * self.speed.min(ROWS_UP_TO) * dt) % (8.0 * TAU);
            let pace = BREATHS_PER_S * (1.0 + PANTS * d.effort);
            self.lungs = (self.lungs + TAU * pace * dt) % TAU;
            self.beat = (self.beat + TAU * beats * dt) % (4.0 * TAU);
            self.ripple = (self.ripple
                + TAU * lerp(RIPPLES_PER_S[0], RIPPLES_PER_S[1], self.cruise(gait)) * dt)
                % (8.0 * TAU);
            self.fins = lerp(
                self.fins,
                d.fins * (1.0 - FOLDED * smoothstep(FOLDS_AT[0], FOLDS_AT[1], self.speed)),
                soft(follow::FINS),
            );
            let sits = if d.sits { 1.0 } else { 0.0 };
            self.propped = lerp(self.propped, sits, soft(follow::PROPS));
            self.quiver_s = (self.quiver_s + dt).min(QUIVER_S);
            if self.warnings != d.warnings {
                self.warnings = d.warnings;
                self.quiver_s = 0.0;
            }
            self.flick_s = (self.flick_s + dt).min(1.0);
            if self.flick_s > FLICK_S && self.flicks != d.flicks {
                self.flicks = d.flicks;
                self.flick_s = 0.0;
            }
            for k in 0..PENNANT {
                // A turn and the beat of the tail push it aside, and it sways a little by itself (rad)
                let push = -0.10 * self.yaw
                    - 0.05 * (self.beat - 0.5 * k as f32).sin() * self.cruise(gait);
                let idle = 0.05 * (self.time * 0.9 - 0.7 * k as f32).sin();
                self.sway[k] = lerp(
                    self.sway[k],
                    push.clamp(-0.35, 0.35) + idle,
                    soft(follow::PENNANT[0] - follow::PENNANT[1] * k as f32),
                );
            }
        }
        self.last_pos = d.pos;
        self.last_nose = d.nose;
        self.pose(d, stand)
    }

    /// 0 when it hovers, 1 when it swims with its tail.
    fn cruise(&self, gait: &Gait) -> f32 {
        smoothstep(gait.tail_from[0], gait.tail_from[1], self.speed)
    }

    fn pose(&self, d: &Drive, stand: M3) -> Pose {
        let len = d.length_m;
        let t = self.time;
        let gait = d.shape.gait();
        let cruise = self.cruise(gait);
        let hover = 1.0 - cruise;
        let live = if d.dead { 0.0 } else { 1.0 };
        let propped = if gait.props > 0.0 {
            // Uphill the head is up already
            live * self.propped * (1.0 - smoothstep(UPHILL[0], UPHILL[1], d.nose[1]))
        } else {
            0.0
        };
        let raised = gait.props * propped;
        let quiver = live * QUIVER * (PI * self.quiver_s / QUIVER_S).sin().max(0.0);
        // The head swings a little against the tail
        let wag = live * lerp(gait.wag[0], gait.wag[1], cruise) * (self.beat + 0.6).sin();
        let body = Bone {
            turn: mat_mul(stand, mat_mul(rot_y(wag), rot_x(-raised))),
            shift: sub(d.pos, mat_vec(stand, [0.0, COMES_DOWN * raised * len, 0.0])),
        };
        let mut out = [body; BONES];
        for k in 1..SPINE {
            let far = k as f32 / (SPINE - 1) as f32;
            // A wave runs down the back, growing towards the tail
            // (`behind`: 2 bends all of it, 4 and more only the hind end)
            let stiff = (0.5 * gait.behind as f32 - 1.0).min(1.0);
            let wave = lerp(gait.wave[0], gait.wave[1], cruise)
                * (0.25 * (1.0 - stiff) + 0.95 * far.powi(gait.behind));
            let swim = wave * (self.beat - WAVE_LAG * k as f32).sin();
            // Hovering, it sways slowly
            let lazy = 0.018 * hover * far * (t * 0.53 - 0.25 * k as f32).sin();
            // It bends into a turn
            let turn = (-BENDS * self.turn[k]).clamp(-BENDS_MOST, BENDS_MOST);
            // The hind part hangs a little in a hovering fish
            let hang = -hover * gait.hang * (0.020 + 0.006 * (t * 0.41).sin())
                + (0.010 * self.pitch).clamp(-0.05, 0.05);
            let (side, down) = if d.dead {
                (0.0, DEAD_SAG)
            } else {
                let warns = quiver
                    * far
                    * (TAU * QUIVERS_PER_S * self.quiver_s - WAVE_LAG * k as f32).sin();
                let level = if k <= LEVELS_OFF {
                    raised / LEVELS_OFF as f32
                } else {
                    0.0
                };
                (swim + lazy + turn + warns, hang + level)
            };
            let r = mat_mul(rot_y(side), rot_x(down));
            out[k] = out[k - 1].bent(r, d.shape.joint(k), len);
        }

        // The pennant: laid back when it folds its fins, down and up again in a flick
        let f = (self.flick_s / FLICK_S).min(1.0);
        let dip = (PI * f).sin().powi(2) * live;
        let laid = (1.0 - self.fins) * LAID_BACK + FLICKED * dip;
        let mut bone = out[2];
        for k in 0..PENNANT {
            let whip = if k == 0 {
                -laid.min(1.0)
            } else {
                // The tip follows late
                let late = ((self.flick_s - 0.028 * k as f32) / FLICK_S).clamp(0.0, 1.0);
                0.22 * (TAU * late).sin() * live - 0.05 * cruise + 0.02 * (t * 1.3 - k as f32).sin()
            };
            let joint = pennant(k as f32 / PENNANT as f32);
            let r = mat_mul(rot_z(self.sway[k] * live), rot_x(whip));
            bone = bone.bent(r, joint, len);
            out[PENNANT_BONES + k] = bone;
        }

        for i in 0..2 {
            let right = i == 0;
            let side = if right { 1.0 } else { -1.0 };
            // They scull by turns; pressed to the body at speed
            let phase =
                TAU * gait.sculls_per_s * t + self.row + if right { 0.0 } else { gait.turns * TAU };
            let work = live
                * gait.row
                * (AT_SPEED + (1.0 - AT_SPEED) * hover)
                * lerp(1.0, SCULLS_PLANTED, propped);
            let open = lerp(PECTORAL_OPEN[0], PECTORAL_OPEN[1], self.fins);
            let open = lerp(open, PLANTED[0], propped) + work * SCULL * phase.sin();
            let twist = work * SCULL_TWIST * (phase + 1.4).sin();
            let bow = work * SCULL * (phase - 0.9).sin();
            let joints = d.shape.pectoral(right);
            // `+y` turns the right fin's tip inwards
            let a = out[0].bent(
                mat_mul(
                    mat_mul(rot_y(-side * open), rot_x(-PLANTED[1] * propped)),
                    rot_z(side * twist),
                ),
                joints[0],
                len,
            );
            let b = a.bent(rot_y(-side * bow), joints[1], len);
            out[PECTORAL_BONES + 2 * i] = a;
            out[PECTORAL_BONES + 2 * i + 1] = b;

            // The pelvic fins hang down, or lie against the belly when folded, and stir a little
            let own = t * 0.8 + 1.9 * i as f32;
            let down = lerp(PELVIC_FOLDED, 0.0, self.fins) - PELVIC_PLANTED[0] * propped
                + 0.06 * own.sin() * live * (1.0 - propped)
                + 0.12 * cruise;
            let joints = d.shape.pelvic(right);
            let spread = side
                * (0.10 * self.fins
                    + PELVIC_PLANTED[1] * propped
                    + 0.03 * (own * 1.3).sin() * live);
            let a = out[0].bent(mat_mul(rot_z(spread), rot_x(down)), joints[0], len);
            let b = a.bent(
                rot_x(0.10 * (own - 0.8).sin() * live + 0.15 * cruise),
                joints[1],
                len,
            );
            out[PELVIC_BONES + 2 * i] = a;
            out[PELVIC_BONES + 2 * i + 1] = b;
        }

        let look = |a: f32, b: f32| {
            // Eyes hold still and jump
            let x = (t * a).floor();
            // The common one-line random number of shaders
            let r = ((x * 12.9898 + b).sin() * 43_758.547).fract();
            r * live
        };
        let breath = 0.5 + 0.5 * self.lungs.sin();
        Pose {
            bones: out.map(|b| b.packed()),
            ripple: [self.ripple, live * lerp(RIPPLE[0], RIPPLE[1], cruise)],
            fins: if d.dead { DEAD_FINS } else { self.fins },
            gape: if d.dead {
                DEAD_GAPE
            } else {
                d.gape.max((MOUTHS * d.effort + gait.pumps[1]) * breath)
            },
            breath: live * breath * (gait.pumps[0] + HEAVES * d.effort),
            gaze: [
                look(LOOKS_PER_S[0], 1.0),
                LOOKS_UP * look(LOOKS_PER_S[1], 5.0),
            ],
        }
    }
}

/// Where the point `x` (in body lengths, in the frame of a straight fish) is in the tank.
pub fn place(d: &Drive, x: V3) -> V3 {
    add(d.pos, mat_vec(frame(d.nose, d.lean), scale3(x, d.length_m)))
}

/// The point `p` of the tank in the frame of the fish, in body lengths.
pub fn seen_from(d: &Drive, p: V3) -> V3 {
    let r = transpose(frame(d.nose, d.lean));
    let off = scale3(sub(p, d.pos), 1.0 / d.length_m);
    std::array::from_fn(|k| dot(r[k], off))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(b: &[f32; 8], x: V3, len: f32) -> V3 {
        let (q, w) = ([b[0], b[1], b[2]], b[3]);
        let x = scale3(x, len);
        let c = add(cross(q, x), scale3(x, w));
        add(add(x, scale3(cross(q, c), 2.0)), [b[4], b[5], b[6]])
    }

    fn drive(pos: V3, nose: V3) -> Drive {
        Drive {
            pos,
            nose,
            length_m: 0.06,
            fins: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn it_pants_when_oxygen_is_low() {
        // Breaths in ten seconds, and the widest that the gill covers and the mouth open
        let watch = |effort: f32| {
            let mut rig = Rig::new(4);
            let d = Drive {
                effort,
                ..drive([0.0; 3], [0.0, 0.0, 1.0])
            };
            let mean = 0.5 * (1.0 + HEAVES * effort);
            let (mut n, mut was, mut wide, mut gape) = (0, 0.0, 0.0_f32, 0.0_f32);
            for _ in 0..600 {
                let p = rig.advance(&d, 1.0 / 60.0);
                n += (was < mean && p.breath >= mean) as i32;
                was = p.breath;
                wide = wide.max(p.breath);
                gape = gape.max(p.gape);
            }
            (n, wide, gape)
        };
        let (calm, half, hard) = (watch(0.0), watch(0.44), watch(1.0));
        assert!((15..=17).contains(&calm.0) && calm.1 <= 1.0 && calm.2 == 0.0);
        assert!((26..=30).contains(&half.0), "{half:?}");
        assert!((41..=44).contains(&hard.0), "{hard:?}");
        assert!(hard.1 > 3.0 && hard.2 > 1.0);
    }

    /// On the ground a goby raises its head on its front fins, and its breath shows.
    #[test]
    fn a_goby_props_itself_up() {
        let lie = |shape: Shape, sits: bool| {
            let mut rig = Rig::new(4);
            let d = Drive {
                shape,
                sits,
                ..drive([0.0; 3], [0.0, 0.0, 1.0])
            };
            let (mut snout, mut lo, mut hi) = (0.0, f32::MAX, f32::MIN);
            for _ in 0..300 {
                let p = rig.advance(&d, 1.0 / 60.0);
                snout = moved(&p.bones[0], [0.0, 0.0, 0.45], 0.06)[1];
                lo = lo.min(p.breath);
                hi = hi.max(p.breath);
            }
            (snout, hi - lo)
        };
        let (up, breath) = lie(Shape::WatchmanGoby, true);
        let (level, _) = lie(Shape::WatchmanGoby, false);
        assert!(up > level + 0.02 * 0.06, "{up} m against {level} m");
        assert!(breath > 2.0 * lie(Shape::Firefish, true).1, "{breath}");
    }

    /// Width of the swing of the tail over the last seconds of swimming at `speed` lengths/s.
    fn tail_swing(speed: f32) -> f32 {
        let mut rig = Rig::new(4);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for f in 0..360 {
            let z = speed * 0.06 * f as f32 / 60.0;
            let p = rig.advance(&drive([0.0, 0.0, z], [0.0, 0.0, 1.0]), 1.0 / 60.0);
            for k in 1..SPINE {
                let j = spine_joint(k);
                let gap = sub(moved(&p.bones[k], j, 0.06), moved(&p.bones[k - 1], j, 0.06));
                assert!(length(gap) < 1e-5, "joint {k} opens by {gap:?}");
            }
            if f > 120 {
                let x = moved(&p.bones[SPINE - 1], [0.0, 0.0, -0.6], 0.06)[0];
                (lo, hi) = (lo.min(x), hi.max(x));
            }
        }
        (hi - lo) / 0.06
    }

    #[test]
    fn the_tail_beats_in_a_swimming_fish_only() {
        let (still, fast) = (tail_swing(0.0), tail_swing(3.0));
        assert!(still < 0.10, "hovers with {still}");
        // Fishes swing their tail over about a fifth of their length
        assert!((0.12..0.32).contains(&fast), "swims with {fast}");
    }

    #[test]
    fn it_points_where_it_should() {
        for nose in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [-0.6, 0.3, -0.7]] {
            let nose = normalize(nose);
            let d = drive([0.1, 0.2, 0.3], nose);
            let snout = place(&d, [0.0, 0.0, 0.4]);
            let off = sub(snout, d.pos);
            assert!(length(sub(off, scale3(nose, 0.024))) < 1e-5);
            assert!(place(&d, [0.0, 0.1, 0.0])[1] > d.pos[1]);
            let x = [0.03, -0.02, 0.2];
            assert!(length(sub(seen_from(&d, place(&d, x)), x)) < 1e-4);
        }
    }

    #[test]
    fn a_flick_lays_the_pennant_down_and_up_again() {
        let mut rig = Rig::new(2);
        let mut d = drive([0.0; 3], [0.0, 0.0, 1.0]);
        let tip = |p: &Pose| moved(&p.bones[PENNANT_BONES + PENNANT - 1], pennant(1.0), 0.06)[1];
        for _ in 0..60 {
            rig.advance(&d, 1.0 / 60.0);
        }
        let before = tip(&rig.advance(&d, 1.0 / 60.0));
        d.flicks = 1;
        let low = (0..30)
            .map(|_| tip(&rig.advance(&d, 1.0 / 60.0)))
            .fold(f32::MAX, f32::min);
        assert!(low < 0.8 * before, "{low} of {before}");
        let after = tip(&rig.advance(&d, 1.0 / 60.0));
        assert!((after - before).abs() < 0.15 * before);
    }
}
