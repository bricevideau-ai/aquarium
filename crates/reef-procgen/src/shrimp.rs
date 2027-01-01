//! Render mesh of a shrimp (*Lysmata* or *Stenopus*, see [`Build`]): carapace with a toothed rostrum, stalked eyes, six tail
//! segments whose plates overlap, a tail fan, ten legs, long whips of antennae, swimmerets and a
//! load of eggs. [`crate::shrimp_rig`] moves it.
//!
//! Sizes are in body lengths, drawn by eye. The tables name the organ and
//! the joint each number belongs to; the numbers left in the formulas bend the plates and blades between them.
//!
//! The animal is 1 long from the eyes to the end of the tail and stands straight: head towards
//! `+z`, up `+y`, the bases of the legs around the origin. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: on the body `(place from eyes to tail 0..1, side: 0 = back .. 1 = belly)`, signed by
//!   side; on flat blades `(-, across -1..1)`; else the random number of the organ.
//! - `colors`: `(bone / 255, second bone / 255, weight of the second, 1)`.

use crate::aquascape::SplitMix64;
use crate::limbs::{blade, bones, limb, organ, Ring};
use crate::proc_mesh::{
    add, cross, grid_indices, grid_normals, icosphere, lerp, lerp3, normalize, profile, scale3,
    smoothstep, sub, ProcMesh,
};
use std::f32::consts::PI;

type V3 = [f32; 3];

pub const PART_BODY: u32 = 0;
pub const PART_ROSTRUM: u32 = 1;
pub const PART_EYE: u32 = 2;
pub const PART_STALK: u32 = 3;
/// Base of the antennules, and of the antennae with their scales.
pub const PART_ANTENNULE_BASE: u32 = 4;
pub const PART_ANTENNA_BASE: u32 = 5;
pub const PART_ANTENNA: u32 = 6;
pub const PART_ANTENNULE: u32 = 7;
/// First two pairs of legs, with small claws, and the three that it walks on.
pub const PART_CLAW_LEG: u32 = 8;
pub const PART_WALK_LEG: u32 = 9;
pub const PART_MAXILLIPED: u32 = 10;
pub const PART_SWIMMERET: u32 = 11;
pub const PART_TELSON: u32 = 12;
pub const PART_UROPOD: u32 = 13;
pub const PART_EGG: u32 = 14;
/// The arms of *Stenopus*, with the hand from [`HAND_FROM`] on.
pub const PART_ARM: u32 = 15;

/// Bones: carapace, six tail segments and the fan; then three per leg, two per maxilliped, the
/// links of the whips, and one per swimmeret.
pub const TAIL_BONES: usize = 7;
pub const LEG_BONES: usize = 1 + TAIL_BONES;
pub const LEGS: usize = 10;
pub const JAW_BONES: usize = LEG_BONES + 3 * LEGS;
pub const WHIP_BONES: usize = JAW_BONES + 4;
pub const WHIPS: usize = 6;
pub const LINKS: usize = 9;
/// Five pairs, under the first five segments of the tail.
pub const SWIMMERETS: usize = 10;
pub const SWIM_BONES: usize = WHIP_BONES + WHIPS * LINKS;
pub const BONES: usize = SWIM_BONES + SWIMMERETS;

/// Where the eyes are (distance ahead of the bases of the legs).
const FRONT: f32 = 0.16;

/// Points of a curve along the body: (distance from the eyes, height or half width).
type Curve = [(f32, f32); 9];

/// The build of one kind of shrimp, in body lengths. Limbs are given for the right side; the bases of the legs lie
/// around the origin.
pub struct Build {
    /// Joints of the tail (distance from the eyes).
    joints: [f32; 8],
    /// Back line, lower edge of the plates and half width.
    top: Curve,
    bottom: Curve,
    width: Curve,
    /// How far the side plates hang down over their neighbours: carapace, then the tail segments.
    plate_hangs: [f32; 7],
    /// The rostrum: length, and half its height at the root.
    rostrum: [f32; 2],
    /// Joints of the five pairs of legs at rest (base, knee, wrist, tip), and their radii there.
    legs: [[V3; 4]; 5],
    leg_r: [[f32; 4]; 5],
    /// The three pairs it stands on, from the front.
    pub(crate) feet: [usize; 3],
    /// The pair that carries large claws, if there is one.
    pub(crate) arms: Option<usize>,
    /// Height of the bases of the legs over the ground.
    pub(crate) stand: f32,
    /// Joints of the third maxillipeds at rest.
    jaws: [V3; 3],
    /// Antennae, outer and inner branch of the antennules: root, length, way they point at rest, radius at the root.
    whips: [(V3, f32, V3, f32); 3],
    /// How they bend from link to link, outwards, up and ahead (rad, by eye).
    pub(crate) bow: [V3; 3],
    /// How much the tail is humped, against that of *Lysmata*.
    pub(crate) hump: f32,
    /// Radius of the eye.
    eye_r: f32,
    /// Prickles on the body and on each arm.
    prickles: [usize; 2],
    /// Stalk of the eye: where it grows and ends.
    eye_stalk: [V3; 2],
    hand: Hand,
    /// Size of the left arm against the right one.
    left_arm: f32,
}

/// The large claw at the end of an arm. Thickness and distances are relative to its radius `r`.
struct Hand {
    r: f32,
    /// Thickness from the wrist (0) to the tips of the fingers (1).
    palm: [(f32, f32); 6],
    /// Where the fingers part, how far apart they root, gape and end, and their radius.
    fingers_from: f32,
    apart: [f32; 3],
    finger_r: f32,
    /// How blunt they are.
    blunt: f32,
    /// The fingers lie above each other rather than side by side.
    upright: bool,
}

/// Slender claws with long fingers.
const SLENDER: Hand = Hand {
    r: 0.0245,
    palm: [
        (0.0, 0.55),
        (0.08, 0.95),
        (0.30, 1.16),
        (0.50, 1.10),
        (0.58, 0.80),
        (0.62, 0.05),
    ],
    fingers_from: 0.52,
    apart: [0.52, 0.16, 0.16],
    finger_r: 0.46,
    blunt: 3.0,
    upright: false,
};
/// Eyes on short stalks that stand out to the sides.
const STALKS: [V3; 2] = [[0.018, 0.106, FRONT - 0.012], [0.050, 0.119, FRONT + 0.026]];

/// *Lysmata*: a humped back, a long toothed rostrum and thin legs.
pub static LYSMATA: Build = Build {
    joints: [0.32, 0.40, 0.485, 0.58, 0.66, 0.735, 0.84, 1.0],
    top: [
        (0.0, 0.126),
        (0.06, 0.143),
        (0.16, 0.160),
        (0.30, 0.163),
        (0.44, 0.170),
        (0.55, 0.158),
        (0.66, 0.132),
        (0.76, 0.108),
        (0.86, 0.094),
    ],
    bottom: [
        (0.0, 0.050),
        (0.06, 0.020),
        (0.16, 0.002),
        (0.30, 0.004),
        (0.44, 0.008),
        (0.55, 0.026),
        (0.66, 0.044),
        (0.76, 0.055),
        (0.86, 0.060),
    ],
    width: [
        (0.0, 0.038),
        (0.06, 0.054),
        (0.16, 0.066),
        (0.30, 0.066),
        (0.44, 0.064),
        (0.55, 0.054),
        (0.66, 0.043),
        (0.76, 0.034),
        (0.86, 0.027),
    ],
    plate_hangs: [0.0, 0.016, 0.030, 0.022, 0.020, 0.016, 0.004],
    rostrum: [0.150, 0.020],
    legs: [
        [
            [0.030, 0.0, 0.085],
            [0.075, -0.055, 0.150],
            [0.060, -0.060, 0.215],
            [0.045, -0.085, 0.285],
        ],
        [
            [0.036, 0.0, 0.050],
            [0.110, 0.010, 0.140],
            [0.110, -0.030, 0.260],
            [0.080, -0.090, 0.310],
        ],
        [
            [0.042, 0.0, 0.015],
            [0.145, 0.060, 0.100],
            [0.200, 0.015, 0.140],
            [0.255, -0.145, 0.170],
        ],
        [
            [0.044, 0.0, -0.025],
            [0.175, 0.065, -0.035],
            [0.235, 0.015, -0.040],
            [0.290, -0.145, -0.045],
        ],
        [
            [0.042, 0.0, -0.065],
            [0.150, 0.060, -0.145],
            [0.200, 0.015, -0.190],
            [0.250, -0.145, -0.240],
        ],
    ],
    // Legs that groom, that hold the claws, and that walk
    leg_r: [
        [0.0110, 0.0095, 0.0088, 0.0050],
        [0.0085, 0.0062, 0.0050, 0.0040],
        [0.0115, 0.0085, 0.0068, 0.0022],
        [0.0115, 0.0085, 0.0068, 0.0022],
        [0.0115, 0.0085, 0.0068, 0.0022],
    ],
    feet: [2, 3, 4],
    arms: None,
    stand: 0.145,
    jaws: [
        [0.022, 0.01, 0.115],
        [0.045, -0.045, 0.200],
        [0.030, -0.060, 0.315],
    ],
    whips: [
        ([0.058, 0.060, 0.235], 1.75, [0.80, 0.25, 0.55], 0.0058),
        ([0.034, 0.108, 0.285], 1.05, [0.45, 0.62, 0.65], 0.0052),
        ([0.024, 0.102, 0.285], 0.95, [0.24, 0.36, 0.90], 0.0040),
    ],
    bow: [
        [0.050, -0.012, -0.115],
        [0.045, 0.010, -0.060],
        [0.060, 0.020, -0.035],
    ],
    hump: 1.0,
    eye_r: 0.0205,
    prickles: [0, 0],
    eye_stalk: STALKS,
    hand: SLENDER,
    left_arm: 1.0,
};

/// *Stenopus hispidus*, after photos: a slender, prickly body high on long thin legs, and a third pair of legs
/// that are arms as long as the animal, held out ahead in an arc. It stands on the second, fourth and fifth.
pub static STENOPUS: Build = Build {
    joints: [0.34, 0.42, 0.50, 0.59, 0.67, 0.745, 0.84, 1.0],
    top: [
        (0.0, 0.118),
        (0.06, 0.140),
        (0.16, 0.160),
        (0.30, 0.160),
        (0.44, 0.150),
        (0.55, 0.142),
        (0.66, 0.126),
        (0.76, 0.108),
        (0.86, 0.094),
    ],
    bottom: [
        (0.0, 0.050),
        (0.06, 0.024),
        (0.16, 0.004),
        (0.30, 0.006),
        (0.44, 0.016),
        (0.55, 0.026),
        (0.66, 0.040),
        (0.76, 0.050),
        (0.86, 0.058),
    ],
    width: [
        (0.0, 0.042),
        (0.06, 0.060),
        (0.16, 0.074),
        (0.30, 0.073),
        (0.44, 0.064),
        (0.55, 0.060),
        (0.66, 0.053),
        (0.76, 0.044),
        (0.86, 0.034),
    ],
    plate_hangs: [0.0, 0.010, 0.014, 0.014, 0.012, 0.010, 0.004],
    rostrum: [0.085, 0.012],
    legs: [
        [
            [0.030, 0.0, 0.085],
            [0.105, 0.005, 0.190],
            [0.115, -0.050, 0.290],
            [0.085, -0.120, 0.360],
        ],
        [
            [0.038, 0.0, 0.050],
            [0.175, 0.085, 0.175],
            [0.265, 0.005, 0.280],
            [0.335, -0.200, 0.350],
        ],
        [
            [0.050, 0.010, 0.015],
            [0.330, 0.110, 0.185],
            [0.500, 0.035, 0.470],
            [0.360, -0.020, 0.900],
        ],
        [
            [0.044, 0.0, -0.025],
            [0.240, 0.105, -0.030],
            [0.370, 0.005, -0.055],
            [0.460, -0.200, -0.075],
        ],
        [
            [0.042, 0.0, -0.065],
            [0.200, 0.105, -0.205],
            [0.305, 0.005, -0.320],
            [0.375, -0.200, -0.410],
        ],
    ],
    leg_r: [
        [0.0070, 0.0055, 0.0050, 0.0040],
        [0.0080, 0.0060, 0.0050, 0.0020],
        [0.0085, 0.0215, 0.0245, 0.0060],
        [0.0085, 0.0062, 0.0050, 0.0020],
        [0.0085, 0.0062, 0.0050, 0.0020],
    ],
    feet: [1, 3, 4],
    arms: Some(2),
    stand: 0.200,
    jaws: [
        [0.022, 0.01, 0.115],
        [0.060, -0.040, 0.215],
        [0.040, -0.050, 0.330],
    ],
    whips: [
        ([0.058, 0.064, 0.225], 2.40, [0.75, 0.50, 0.45], 0.0064),
        ([0.034, 0.104, 0.270], 1.70, [0.40, 0.75, 0.55], 0.0056),
        ([0.024, 0.100, 0.270], 1.50, [0.25, 0.40, 0.88], 0.0050),
    ],
    bow: [
        [0.030, -0.060, -0.070],
        [0.050, -0.060, 0.015],
        [0.070, -0.040, -0.020],
    ],
    hump: 0.55,
    eye_r: 0.0150,
    prickles: [330, 260],
    eye_stalk: STALKS,
    hand: SLENDER,
    left_arm: 1.0,
};

/// *Alpheus bellulus*, after photos: a stout, round body low on short legs, small eyes under the edge of the shell,
/// and a first pair of legs that are arms with swollen hands, the right one much larger. It stands on the last three.
pub static ALPHEUS: Build = Build {
    joints: [0.36, 0.43, 0.50, 0.58, 0.66, 0.745, 0.84, 1.0],
    top: [
        (0.0, 0.122),
        (0.06, 0.142),
        (0.16, 0.162),
        (0.30, 0.170),
        (0.44, 0.172),
        (0.55, 0.166),
        (0.66, 0.150),
        (0.76, 0.130),
        (0.86, 0.108),
    ],
    bottom: [
        (0.0, 0.045),
        (0.06, 0.016),
        (0.16, -0.006),
        (0.30, -0.008),
        (0.44, -0.002),
        (0.55, 0.008),
        (0.66, 0.022),
        (0.76, 0.036),
        (0.86, 0.048),
    ],
    width: [
        (0.0, 0.048),
        (0.06, 0.074),
        (0.16, 0.096),
        (0.30, 0.108),
        (0.44, 0.108),
        (0.55, 0.102),
        (0.66, 0.090),
        (0.76, 0.074),
        (0.86, 0.054),
    ],
    plate_hangs: [0.0, 0.008, 0.010, 0.010, 0.008, 0.006, 0.002],
    rostrum: [0.060, 0.005],
    legs: [
        [
            [0.050, 0.0, 0.090],
            [0.140, 0.030, 0.125],
            [0.150, 0.045, 0.225],
            [0.105, 0.010, 0.780],
        ],
        [
            [0.046, 0.0, 0.050],
            [0.125, 0.030, 0.140],
            [0.140, -0.015, 0.230],
            [0.100, -0.080, 0.290],
        ],
        [
            [0.052, 0.0, 0.010],
            [0.170, 0.045, 0.070],
            [0.235, 0.000, 0.100],
            [0.275, -0.105, 0.115],
        ],
        [
            [0.054, 0.0, -0.030],
            [0.190, 0.045, -0.040],
            [0.250, 0.000, -0.055],
            [0.300, -0.105, -0.060],
        ],
        [
            [0.050, 0.0, -0.070],
            [0.165, 0.045, -0.140],
            [0.215, 0.000, -0.185],
            [0.250, -0.105, -0.225],
        ],
    ],
    leg_r: [
        [0.0180, 0.0320, 0.0480, 0.0060],
        [0.0110, 0.0085, 0.0075, 0.0045],
        [0.0150, 0.0120, 0.0095, 0.0032],
        [0.0150, 0.0120, 0.0095, 0.0032],
        [0.0150, 0.0120, 0.0095, 0.0032],
    ],
    feet: [2, 3, 4],
    arms: Some(0),
    stand: 0.105,
    jaws: [
        [0.022, 0.01, 0.115],
        [0.050, -0.025, 0.190],
        [0.035, -0.040, 0.260],
    ],
    whips: [
        ([0.055, 0.058, 0.215], 1.60, [0.72, 0.35, 0.60], 0.0078),
        ([0.030, 0.086, 0.240], 0.62, [0.30, 0.45, 0.85], 0.0056),
        ([0.020, 0.082, 0.240], 0.48, [0.12, 0.30, 0.95], 0.0046),
    ],
    bow: [
        [0.040, -0.010, -0.080],
        [0.045, 0.010, -0.040],
        [0.050, 0.015, -0.030],
    ],
    hump: 0.50,
    eye_r: 0.0130,
    prickles: [0, 0],
    eye_stalk: [[0.018, 0.104, FRONT - 0.020], [0.034, 0.120, FRONT - 0.004]],
    hand: Hand {
        r: 0.085,
        palm: [
            (0.0, 0.45),
            (0.07, 0.85),
            (0.28, 1.12),
            (0.50, 1.10),
            (0.70, 0.88),
            (0.77, 0.05),
        ],
        fingers_from: 0.63,
        apart: [0.46, 0.10, 0.22],
        finger_r: 0.50,
        blunt: 6.0,
        upright: true,
    },
    left_arm: 0.72,
};

/// Right (even `i`) or left.
fn side_of(i: usize) -> f32 {
    if i.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

fn on_side(side: f32, p: V3) -> V3 {
    [side * p[0], p[1], p[2]]
}

impl Build {
    /// Room between level ground and what hangs under its body as it stands.
    pub fn room_under(&self) -> f32 {
        /// Swimmerets and claws reach so far below the middle of the body.
        const HANGS: f32 = 0.09;
        self.stand - HANGS
    }

    /// Point about which tail bone `k` (1..=7) turns.
    pub fn tail_joint(&self, k: usize) -> V3 {
        let s = self.joints[k - 1];
        [0.0, 0.5 * (self.top(s) + self.bottom(s)) + 0.02, FRONT - s]
    }

    /// Rest position of the joints of leg `i` (pairs from the front; even = right): base, knee, wrist, tip.
    pub fn leg_joints(&self, i: usize) -> [V3; 4] {
        let joints = self.legs[i / 2];
        let size = self.arm_size(i);
        joints.map(|p| {
            let p = std::array::from_fn(|k| joints[0][k] + size * (p[k] - joints[0][k]));
            on_side(side_of(i), p)
        })
    }

    /// Size of leg `i`, against how it is given.
    fn arm_size(&self, i: usize) -> f32 {
        if self.arms == Some(i / 2) && side_of(i) < 0.0 {
            self.left_arm
        } else {
            1.0
        }
    }

    /// The leg that foot `f` belongs to.
    pub(crate) fn foot_leg(&self, f: usize) -> usize {
        2 * self.feet[f / 2] + f % 2
    }

    /// Rest position of the joints of a third maxilliped.
    pub fn jaw_joints(&self, right: bool) -> [V3; 3] {
        self.jaws
            .map(|p| on_side(if right { 1.0 } else { -1.0 }, p))
    }

    /// Where whip `i` grows, its length and the way it points at rest. In pairs: antennae, outer and
    /// inner branch of the antennules; even = right.
    pub fn whip(&self, i: usize) -> (V3, f32, V3) {
        let (at, len, to, _) = self.whips[i / 2];
        let side = side_of(i);
        (on_side(side, at), len, normalize(on_side(side, to)))
    }

    /// Base of a swimmeret and its length downwards.
    pub fn swimmeret(&self, i: usize) -> (V3, f32) {
        /// Length of the first pair, and how much shorter each pair behind it is.
        const LONGEST: f32 = 0.100;
        const SHORTER: f32 = 0.007;
        let k = i / 2;
        let s = 0.5 * (self.joints[k] + self.joints[k + 1]);
        (
            [
                side_of(i) * 0.45 * self.width(s),
                self.bottom(s) + 0.026,
                FRONT - s,
            ],
            LONGEST - SHORTER * k as f32,
        )
    }

    fn top(&self, s: f32) -> f32 {
        profile(s, &self.top)
    }

    fn bottom(&self, s: f32) -> f32 {
        profile(s, &self.bottom)
    }

    fn width(&self, s: f32) -> f32 {
        profile(s, &self.width)
    }
}

/// Middle of the front of the face: height, and how far its tip stands out.
const FACE_Y: f32 = 0.092;
const FACE_OUT: f32 = 0.004;
/// Half around the body from the back (0) to the middle of the belly (1), the plates end here, at this angle from
/// the back (share of half a turn), and the skin turns in under the belly.
const PLATE_EDGE: f32 = 0.82;
const EDGE_ANGLE: f32 = 0.86;
/// Exponent of the cross-section: a little flatter on the sides than an ellipse (1).
const KEEL: f32 = 0.85;
/// The rostrum: it starts here, height of its middle at the root and how far that sinks, half its width at the root,
/// and half its height and width at the tip.
const ROSTRUM_FROM: f32 = FRONT - 0.045;
const ROSTRUM_Y: f32 = 0.126;
const ROSTRUM_SINKS: f32 = 0.010;
const ROSTRUM_WIDE: f32 = 0.010;
const ROSTRUM_TIP: f32 = 0.0008;
/// Teeth on its upper and lower edge: how many, place of the first one along it and steps, and height.
const TEETH: [usize; 2] = [6, 3];
const TEETH_AT: [[f32; 2]; 2] = [[0.05, 0.13], [0.50, 0.14]];
const TEETH_HIGH: [f32; 2] = [0.010, 0.008];
/// How far the middle of the eye is beyond the end of the stalk.
const EYE_OUT: f32 = 0.008;
/// Radius at the joints of a maxilliped.
const JAW_R: [f32; 3] = [0.011, 0.009, 0.0035];
/// Radius of the segments at the base of the antennules and antennae.
const ANTENNULE_BASE_R: f32 = 0.0125;
const ANTENNA_BASE_R: f32 = 0.0140;
/// The tail fan: how far out the ends of its two blades a side are, their length and half width; and the length
/// of the spike between them.
const UROPODS: [[f32; 3]; 2] = [[0.030, 0.150, 0.020], [0.068, 0.158, 0.026]];
const TELSON_LEN: f32 = 0.140;
/// Eggs that are drawn, and their radius.
const EGGS: usize = 720;
const EGG_R: f32 = 0.0062;

/// Skin over rows of `(place from the eyes, tail segment 0..=6, place in the segment)`.
fn body(m: &mut ProcMesh, build: &Build) {
    const COLS: usize = 48;
    let mut rows: Vec<(f32, usize, f32)> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            (build.joints[0] * t, 0, t)
        })
        .collect();
    for k in 1..=6 {
        rows.extend((0..=8).map(|i| {
            let t = i as f32 / 8.0;
            (lerp(build.joints[k - 1], build.joints[k], t), k, t)
        }));
    }
    let mut pos = Vec::new();
    for &(s, k, t) in &rows {
        let (hi, lo, w) = (build.top(s), build.bottom(s), build.width(s));
        // Each plate slides over the front of the next
        let rim = if k == 0 {
            1.0 + 0.015 * smoothstep(0.9, 1.0, t)
        } else {
            0.965 + 0.055 * t.powi(2)
        };
        let round = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
        // The second plate hangs widest, over its neighbours: the mark of these shrimps
        let lobe = build.plate_hangs[k] * (round - 0.45);
        for c in 0..COLS {
            let u = 2.0 * c as f32 / COLS as f32 - 1.0;
            let (side, u) = (u.signum(), u.abs());
            let mid = 0.5 * (hi + lo);
            let half = 0.5 * (hi - lo);
            let p = if u < PLATE_EDGE {
                let a = u / PLATE_EDGE * EDGE_ANGLE * PI;
                let x = a.sin().max(0.0).powf(KEEL) * w;
                // A keel along the front of the back
                let keel = 0.05 * (1.0 - smoothstep(0.0, 0.25, s)) * (1.0 - u * 6.0).max(0.0);
                let y = mid + half * (a.cos() / 0.905f32.max(-a.cos()) * (1.0 + keel)).max(-1.0);
                [side * x * rim, mid + (y - mid) * rim, FRONT - s]
            } else {
                // Tucked in under the belly
                let v = (u - PLATE_EDGE) / 0.18;
                let edge = (EDGE_ANGLE * PI).sin().powf(KEEL) * w * rim;
                let y = lo + 0.30 * half * smoothstep(0.0, 0.6, v);
                [side * edge * (1.0 - v), y, FRONT - s]
            };
            let hang = lobe * smoothstep(0.35, 0.80, u) * (1.0 - smoothstep(0.84, 0.95, u));
            // The face closes in front
            let close = 1.0 - smoothstep(0.0, 0.05, s);
            let face = [0.0, FACE_Y, FRONT - FACE_OUT];
            let p = lerp3([p[0], p[1] - hang, p[2]], face, 0.55 * close * close);
            pos.push(p);
            let (a, b, wt) = if k == 0 {
                (0, 0, 0.0)
            } else {
                (k, k - 1, 0.5 * (1.0 - smoothstep(0.0, 0.35, t)))
            };
            m.push_vertex(
                p,
                [0.0, 1.0, 0.0],
                [s, side * u],
                [PART_BODY as f32, t],
                bones(a, b, wt),
            );
        }
    }
    let normals = grid_normals(&pos, rows.len(), COLS, true, 1.0);
    let out = |i: usize| {
        let c = [0.0, 0.09, pos[i][2]];
        let d = sub(pos[i], c);
        normals[i][0] * d[0] + normals[i][1] * d[1]
    };
    // Column order decides which way they point; the back tells
    let sign = if out(COLS / 2 + 24 * COLS) < 0.0 {
        -1.0
    } else {
        1.0
    };
    for (i, n) in normals.iter().enumerate() {
        m.normals[i] = scale3(*n, sign);
    }
    grid_indices(m, 0, rows.len(), COLS, true);
    // Close the face
    let tip = m.push_vertex(
        [0.0, FACE_Y, FRONT + FACE_OUT],
        [0.0, 0.0, 1.0],
        [0.0, 0.5],
        [PART_BODY as f32, 0.0],
        bones(0, 0, 0.0),
    );
    for c in 0..COLS {
        m.push_tri_oriented(tip, c as u32, ((c + 1) % COLS) as u32);
    }
}

/// Place along an arm where the hand starts.
pub const HAND_FROM: f32 = 0.60;

/// An arm of three pieces with a large claw: a thin root that widens to the elbow, a forearm, and a swollen hand
/// with two slender fingers.
fn arm(m: &mut ProcMesh, joints: &[V3; 4], r: &[f32; 4], hand: &Hand, first: usize, id: f32) {
    /// Place along the arm of the elbow, and how much a piece narrows at its joints, over which share of it.
    const ELBOW: f32 = 0.30;
    const NECK: f32 = 0.45;
    const NECK_OVER: f32 = 0.12;
    /// Flatness of the hand.
    const FLAT: f32 = 0.72;
    let marks = [0.0, ELBOW, HAND_FROM];
    for k in 0..2 {
        let rings: Vec<Ring> = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.0;
                let neck = |d: f32| NECK * (1.0 - d / NECK_OVER).max(0.0).powi(2);
                let thick = lerp(r[k], r[k + 1], smoothstep(0.45, 0.95, t));
                let bend = if k > 0 { neck(t) } else { 0.0 };
                Ring {
                    at: lerp3(joints[k], joints[k + 1], t),
                    r: [thick * (1.0 - neck(t) - neck(1.0 - t)); 2],
                    along: lerp(marks[k], marks[k + 1], t),
                    bones: bones(first + k, first + k.saturating_sub(1), bend),
                }
            })
            .collect();
        organ(m, &rings, 10, PART_ARM, id, [0.0, 0.3, 1.0]);
    }
    let (wrist, tip, wide) = (joints[2], joints[3], hand.r);
    let along = |t: f32| lerp(HAND_FROM, 1.0, t);
    let ahead = normalize(sub(tip, wrist));
    let up = [0.0, 1.0, 0.0];
    let aside = normalize(cross(up, ahead));
    // The way the fingers part, in which the hand is also the wider
    let aside = if hand.upright {
        cross(ahead, aside)
    } else {
        aside
    };
    let rings: Vec<Ring> = (0..=20)
        .map(|i| {
            let t = hand.palm[5].0 * i as f32 / 20.0;
            let thick = wide * profile(t, &hand.palm);
            Ring {
                at: lerp3(wrist, tip, t),
                r: [thick, FLAT * thick],
                along: along(t),
                bones: bones(first + 2, first + 1, 0.4 * (1.0 - t / 0.08).max(0.0)),
            }
        })
        .collect();
    organ(m, &rings, 12, PART_ARM, id, aside);
    for side in [1.0_f32, -1.0] {
        let rings: Vec<Ring> = (0..=10)
            .map(|i| {
                let k = i as f32 / 10.0;
                let t = lerp(hand.fingers_from, 1.0, k);
                // Bowed, so that the tips nearly meet
                let [root, gape, tips] = hand.apart;
                let off = lerp(root, tips, k) + gape * (PI * k).sin();
                let thick = wide * hand.finger_r * (1.0 - k.powf(hand.blunt)).max(0.02).powf(0.7);
                Ring {
                    at: add(lerp3(wrist, tip, t), scale3(aside, side * off * wide)),
                    r: [thick * 0.8, thick],
                    along: along(t),
                    bones: bones(first + 2, first + 2, 0.0),
                }
            })
            .collect();
        organ(m, &rings, 7, PART_ARM, id, aside);
    }
}

/// Set `count` prickles on the skin of what was drawn since vertex `from`, in its colours.
fn prickle(m: &mut ProcMesh, rng: &mut SplitMix64, from: usize, count: usize) {
    /// Length and radius (by eye, after photos), and how much they lean forwards.
    const LONG: [f32; 2] = [0.008, 0.019];
    const THICK: f32 = 0.0042;
    const LEANS: f32 = 0.55;
    /// None on the belly, on the face and on the fan (as in `uvs`), and on the fingers.
    const BACK: f32 = 0.66;
    const SKIN: [f32; 2] = [0.05, 0.90];
    const FINGERS: f32 = 0.84;
    let skin = m.vertex_count() - from;
    let mut set = 0;
    while set < count {
        let i = from + ((rng.next_f32() * skin as f32) as usize).min(skin - 1);
        let ([s, u], [part, along]) = (m.uvs[i], m.uv2s[i]);
        let body = part == PART_BODY as f32;
        let bare = if body {
            u.abs() > BACK || !(SKIN[0]..SKIN[1]).contains(&s)
        } else {
            along > FINGERS || along < 0.10
        };
        if bare {
            // Drawn again, so that all find a place
            continue;
        }
        let (p, n, hung) = (m.positions[i], m.normals[i], m.colors[i]);
        let forwards = if body && s > 0.34 { -LEANS } else { LEANS };
        let dir = normalize(add(n, [0.0, 0.0, forwards]));
        let len = rng.range(LONG[0], LONG[1]);
        let start = m.vertex_count() as u32;
        let a = normalize(cross(dir, [0.31, 0.77, 0.55]));
        let b = cross(dir, a);
        for (t, r) in [(-0.15, 1.0), (0.45, 0.62), (1.0, 0.06)] {
            for k in 0..4 {
                let (sin, cos) = (0.5 * PI * k as f32).sin_cos();
                let out = add(scale3(a, cos), scale3(b, sin));
                let at = add(add(p, scale3(dir, t * len)), scale3(out, r * THICK));
                m.push_vertex(at, out, [s, u], [part, along], hung);
            }
        }
        grid_indices(m, start, 3, 4, true);
        set += 1;
    }
}

pub fn shrimp_mesh(build: &Build, seed: u64) -> ProcMesh {
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    body(&mut m, build);
    let [rostrum_len, rostrum_high] = build.rostrum;
    prickle(&mut m, &mut rng, 0, build.prickles[0]);
    let head = bones(0, 0, 0.0);

    // Rostrum: a flat spike with teeth above and below
    let rings: Vec<Ring> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Ring {
                at: [
                    0.0,
                    ROSTRUM_Y - ROSTRUM_SINKS * t + 0.004 * (PI * t).sin(),
                    ROSTRUM_FROM + rostrum_len * t,
                ],
                r: [
                    lerp(rostrum_high, ROSTRUM_TIP, t.powf(0.8)),
                    lerp(ROSTRUM_WIDE, ROSTRUM_TIP, t.powf(0.6)),
                ],
                along: t,
                bones: head,
            }
        })
        .collect();
    organ(&mut m, &rings, 10, PART_ROSTRUM, 0.0, [0.0, 1.0, 0.0]);
    for i in 0..TEETH[0] + TEETH[1] {
        let above = i < TEETH[0];
        let (row, k) = if above { (0, i) } else { (1, i - TEETH[0]) };
        let side = if above { 1.0 } else { -1.0 };
        let [first, step] = TEETH_AT[row];
        let t = first + step * k as f32;
        let z = ROSTRUM_FROM + rostrum_len * t;
        let half = lerp(rostrum_high, ROSTRUM_TIP, t.powf(0.8));
        // Rooted inside the edge, and leaning forwards
        let y = ROSTRUM_Y - ROSTRUM_SINKS * t + side * 0.8 * half;
        let up = side * TEETH_HIGH[row];
        let ring = |k: f32, r: f32| Ring {
            at: [0.0, y + up * k, z + 0.014 * k],
            r: [r, 0.6 * r],
            along: t,
            bones: head,
        };
        let tooth = [ring(0.0, 0.0055), ring(0.5, 0.003), ring(1.0, 0.0003)];
        organ(&mut m, &tooth, 5, PART_ROSTRUM, 0.0, [0.0, 0.0, 1.0]);
    }

    for side in [1.0_f32, -1.0] {
        let x = |p: V3| [side * p[0], p[1], p[2]];
        // Eyes on short stalks
        let [from, eye] = build.eye_stalk.map(x);
        let rings: Vec<Ring> = (0..=4)
            .map(|i| {
                let t = i as f32 / 4.0;
                Ring {
                    at: lerp3(from, eye, t),
                    r: [lerp(0.009, 0.0145, t); 2],
                    along: t,
                    bones: head,
                }
            })
            .collect();
        organ(&mut m, &rings, 9, PART_STALK, side, [0.0, 1.0, 0.0]);
        let mut ball = icosphere(2);
        ball.colors.fill(head);
        let looks = normalize(sub(eye, from));
        for (n, u2) in ball.normals.iter().zip(&mut ball.uv2s) {
            let ahead: f32 = (0..3).map(|k| n[k] * looks[k]).sum();
            *u2 = [PART_EYE as f32, 0.5 + 0.5 * ahead];
        }
        let still = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        ball.transform(still, build.eye_r, add(eye, scale3(looks, EYE_OUT)));
        m.append(&ball);

        // Bases of the antennules (three joints) and antennae, and the scale beside them
        let bases: [(V3, V3, f32, u32); 2] = [
            (
                [0.016, 0.088, FRONT - 0.01],
                build.whip(2).0,
                ANTENNULE_BASE_R,
                PART_ANTENNULE_BASE,
            ),
            (
                [0.036, 0.056, FRONT - 0.02],
                build.whip(0).0,
                ANTENNA_BASE_R,
                PART_ANTENNA_BASE,
            ),
        ];
        for (from, to, r, part) in bases {
            let rings: Vec<Ring> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let step = (t * 3.0).fract();
                    Ring {
                        at: x(lerp3(from, to, t)),
                        r: [r * (1.0 - 0.45 * t) * (0.92 + 0.14 * step); 2],
                        along: t,
                        bones: head,
                    }
                })
                .collect();
            organ(&mut m, &rings, 9, part, side, [0.0, 1.0, 0.0]);
        }
        blade(
            &mut m,
            x([0.044, 0.066, FRONT + 0.005]),
            x([0.060, 0.072, FRONT + 0.125]),
            0.019,
            [1.0, 0.0, 0.0],
            0,
            PART_ANTENNA_BASE,
        );

        // Tail fan: two blades a side
        for [out, len, wide] in UROPODS {
            let z = FRONT - build.joints[6] + 0.006;
            blade(
                &mut m,
                x([0.014, 0.076, z]),
                x([0.014 + out, 0.070, z - len]),
                wide,
                [1.0, 0.12 * side, 0.0],
                TAIL_BONES,
                PART_UROPOD,
            );
        }
        let jaw = build.jaw_joints(side > 0.0);
        let first = JAW_BONES + if side > 0.0 { 0 } else { 2 };
        limb(&mut m, &jaw, &JAW_R, first, PART_MAXILLIPED, side);
    }
    let rings: Vec<Ring> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Ring {
                at: [
                    0.0,
                    0.082 - 0.008 * t,
                    FRONT - build.joints[6] + 0.01 - TELSON_LEN * t,
                ],
                r: [
                    lerp(0.024, 0.009, t) * (1.0 - t.powi(12)),
                    lerp(0.012, 0.003, t),
                ],
                along: t,
                bones: bones(TAIL_BONES, TAIL_BONES, 0.0),
            }
        })
        .collect();
    organ(&mut m, &rings, 12, PART_TELSON, 0.0, [1.0, 0.0, 0.0]);

    for i in 0..LEGS {
        let (first, r) = (LEG_BONES + 3 * i, build.leg_r[i / 2]);
        if build.arms == Some(i / 2) {
            let from = m.vertex_count();
            let small = build.arm_size(i);
            let hand = Hand {
                r: build.hand.r * small,
                ..build.hand
            };
            let r = r.map(|r| r * small);
            arm(&mut m, &build.leg_joints(i), &r, &hand, first, i as f32);
            prickle(&mut m, &mut rng, from, build.prickles[1]);
            continue;
        }
        let part = if i / 2 < 2 {
            PART_CLAW_LEG
        } else {
            PART_WALK_LEG
        };
        limb(&mut m, &build.leg_joints(i), &r, first, part, i as f32);
    }

    for i in 0..WHIPS {
        let (at, len, dir) = build.whip(i);
        let r = build.whips[i / 2].3;
        let rings: Vec<Ring> = (0..=4 * LINKS)
            .map(|k| {
                let x = k as f32 / 4.0;
                let link = (x as usize).min(LINKS - 1);
                let t = x - link as f32;
                // Blend over the joints, so that it bends smoothly
                let (other, w) = if t < 0.5 {
                    (link.saturating_sub(1), 0.5 - t)
                } else {
                    ((link + 1).min(LINKS - 1), t - 0.5)
                };
                let first = WHIP_BONES + LINKS * i;
                let along = x / LINKS as f32;
                Ring {
                    at: add(at, scale3(dir, along * len)),
                    r: [r * (1.0 - 0.90 * along); 2],
                    along,
                    bones: bones(first + link, first + other, w),
                }
            })
            .collect();
        let part = if i < 2 { PART_ANTENNA } else { PART_ANTENNULE };
        organ(&mut m, &rings, 6, part, i as f32, [0.0, 0.8, -0.6]);
    }

    for i in 0..SWIMMERETS {
        let (at, len) = build.swimmeret(i);
        let side = at[0].signum();
        // Two blades on each, the outer one turned to the side
        for (out, short, flat) in [
            (0.022, 1.0, [side * 0.7, 0.0, -0.7]),
            (0.0, 0.85, [side, 0.0, 0.3]),
        ] {
            blade(
                &mut m,
                at,
                add(at, [side * out, -len * short, -0.012]),
                0.019,
                flat,
                SWIM_BONES + i,
                PART_SWIMMERET,
            );
        }
    }

    // Eggs, packed around the swimmerets under the tail
    let egg = icosphere(0);
    for _ in 0..EGGS {
        let s = lerp(build.joints[0] + 0.012, build.joints[4], rng.next_f32());
        let fill = (PI * (s - build.joints[0]) / (build.joints[4] + 0.03 - build.joints[0]))
            .sin()
            .max(0.1)
            .sqrt();
        let a = rng.range(-1.0, 1.0) * 0.5 * PI;
        // Mostly the outer layer shows
        let r = rng.next_f32().powf(0.25);
        let at = [
            0.92 * build.width(s) * r * a.sin(),
            build.bottom(s) + 0.030 - 0.058 * fill * r * a.cos(),
            FRONT - s,
        ];
        let k = build.joints.iter().rposition(|j| *j <= s).unwrap_or(0) + 1;
        let id = rng.next_f32();
        let start = m.vertex_count() as u32;
        for n in &egg.positions {
            m.push_vertex(
                add(at, scale3(*n, EGG_R)),
                *n,
                [id, 0.0],
                [PART_EGG as f32, r],
                bones(k, k, 0.0),
            );
        }
        m.indices.extend(egg.indices.iter().map(|i| i + start));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrimp_mesh_is_sound() {
        shrimp_mesh(&STENOPUS, 1).validate().unwrap();
        shrimp_mesh(&ALPHEUS, 1).validate().unwrap();
        let m = shrimp_mesh(&LYSMATA, 1);
        m.validate().unwrap();
        assert!(m.vertex_count() < 25_000, "{}", m.vertex_count());
        for c in &m.colors {
            let bone = |v: f32| (v * 255.0).round() as usize;
            assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
            assert!((0.0..=0.5).contains(&c[2]));
        }
        // Outward-facing back and sides
        for i in 0..m.vertex_count() {
            if m.uv2s[i][0] == PART_BODY as f32 && m.uvs[i][1].abs() < 0.6 && m.uvs[i][0] > 0.06 {
                let p = m.positions[i];
                let n = m.normals[i];
                let mid = 0.5 * (LYSMATA.top(m.uvs[i][0]) + LYSMATA.bottom(m.uvs[i][0]));
                assert!(n[0] * p[0] + n[1] * (p[1] - mid) > -0.02, "{p:?} {n:?}");
            }
        }
    }

    #[test]
    fn walking_legs_reach_the_ground_under_a_standing_shrimp() {
        for build in [&LYSMATA, &STENOPUS, &ALPHEUS] {
            for f in 0..6 {
                let tip = build.leg_joints(build.foot_leg(f))[3];
                assert!((tip[1] + build.stand).abs() < 1e-6);
            }
        }
        assert_eq!(BONES, 106);
    }
}
