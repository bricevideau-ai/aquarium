//! Render mesh of a *Lysmata* shrimp: carapace with a toothed rostrum, stalked eyes, six tail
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
use crate::proc_mesh::{
    add, cross, grid_indices, grid_normals, icosphere, lerp, lerp3, normalize, profile, scale3,
    smoothstep, sub, ProcMesh,
};
use crate::rigid::MOST_BONES;
use std::f32::consts::{PI, TAU};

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

/// Where the eyes are, and the joints of the tail (distance from the eyes).
const FRONT: f32 = 0.16;
const JOINTS: [f32; 8] = [0.32, 0.40, 0.485, 0.58, 0.66, 0.735, 0.84, 1.0];

/// Point about which tail bone `k` (1..=7) turns.
pub fn tail_joint(k: usize) -> V3 {
    let s = JOINTS[k - 1];
    [0.0, 0.5 * (top(s) + bottom(s)) + 0.02, FRONT - s]
}

/// End of the tail fan.
pub const TAIL_END: V3 = [0.0, 0.075, FRONT - 1.0];

/// Rest position of the joints of leg `i` (pairs from the front; even = right): base, knee, wrist, tip.
pub fn leg_joints(i: usize) -> [V3; 4] {
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let j: [V3; 4] = match i / 2 {
        0 => [
            [0.030, 0.0, 0.085],
            [0.075, -0.055, 0.150],
            [0.060, -0.060, 0.215],
            [0.045, -0.085, 0.285],
        ],
        1 => [
            [0.036, 0.0, 0.050],
            [0.110, 0.010, 0.140],
            [0.110, -0.030, 0.260],
            [0.080, -0.090, 0.310],
        ],
        2 => [
            [0.042, 0.0, 0.015],
            [0.145, 0.060, 0.100],
            [0.200, 0.015, 0.140],
            [0.255, -0.145, 0.170],
        ],
        3 => [
            [0.044, 0.0, -0.025],
            [0.175, 0.065, -0.035],
            [0.235, 0.015, -0.040],
            [0.290, -0.145, -0.045],
        ],
        _ => [
            [0.042, 0.0, -0.065],
            [0.150, 0.060, -0.145],
            [0.200, 0.015, -0.190],
            [0.250, -0.145, -0.240],
        ],
    };
    j.map(|p| [side * p[0], p[1], p[2]])
}

/// Rest position of the joints of a third maxilliped.
pub fn jaw_joints(right: bool) -> [V3; 3] {
    let side = if right { 1.0 } else { -1.0 };
    [
        [0.022, 0.01, 0.115],
        [0.045, -0.045, 0.200],
        [0.030, -0.060, 0.315],
    ]
    .map(|p| [side * p[0], p[1], p[2]])
}

/// Where whip `i` grows, its length and the way it points at rest. In pairs: antennae, outer and
/// inner branch of the antennules; even = right.
pub fn whip(i: usize) -> (V3, f32, V3) {
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let (at, len, to): (V3, f32, V3) = match i / 2 {
        0 => ([0.058, 0.060, 0.235], 1.75, [0.80, 0.25, 0.55]),
        1 => ([0.034, 0.108, 0.285], 1.05, [0.45, 0.62, 0.65]),
        _ => ([0.024, 0.102, 0.285], 0.95, [0.24, 0.36, 0.90]),
    };
    let m = |p: V3| [side * p[0], p[1], p[2]];
    (m(at), len, normalize(m(to)))
}

/// Base of a swimmeret and its length downwards.
pub fn swimmeret(i: usize) -> (V3, f32) {
    /// Length of the first pair, and how much shorter each pair behind it is.
    const LONGEST: f32 = 0.100;
    const SHORTER: f32 = 0.007;
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let k = i / 2;
    let s = 0.5 * (JOINTS[k] + JOINTS[k + 1]);
    (
        [side * 0.45 * width(s), bottom(s) + 0.026, FRONT - s],
        LONGEST - SHORTER * k as f32,
    )
}

/// Back line, lower edge of the plates and half width at `s` from the eyes. The tables are (distance from the
/// eyes, height or half width).
fn top(s: f32) -> f32 {
    profile(
        s,
        &[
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
    )
}

fn bottom(s: f32) -> f32 {
    profile(
        s,
        &[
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
    )
}

fn width(s: f32) -> f32 {
    profile(
        s,
        &[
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
    )
}

fn bones(a: usize, b: usize, w: f32) -> [f32; 4] {
    [a as f32 / MOST_BONES, b as f32 / MOST_BONES, w, 1.0]
}

/// Middle of the front of the face: height, and how far its tip stands out.
const FACE_Y: f32 = 0.092;
const FACE_OUT: f32 = 0.004;
/// How far the side plates hang down over their neighbours: carapace, then the tail segments.
const PLATE_HANGS: [f32; 7] = [0.0, 0.016, 0.030, 0.022, 0.020, 0.016, 0.004];
/// Half around the body from the back (0) to the middle of the belly (1), the plates end here, at this angle from
/// the back (share of half a turn), and the skin turns in under the belly.
const PLATE_EDGE: f32 = 0.82;
const EDGE_ANGLE: f32 = 0.86;
/// Exponent of the cross-section: a little flatter on the sides than an ellipse (1).
const KEEL: f32 = 0.85;
/// The rostrum: from here to its tip ahead of there, height of its middle at the root and how far that sinks,
/// and half its height and width at the root and at the tip.
const ROSTRUM_FROM: f32 = FRONT - 0.045;
const ROSTRUM_LEN: f32 = 0.150;
const ROSTRUM_Y: f32 = 0.126;
const ROSTRUM_SINKS: f32 = 0.010;
const ROSTRUM_HIGH: f32 = 0.020;
const ROSTRUM_WIDE: f32 = 0.010;
const ROSTRUM_TIP: f32 = 0.0008;
/// Teeth on its upper and lower edge: how many, place of the first one along it and steps, and height.
const TEETH: [usize; 2] = [6, 3];
const TEETH_AT: [[f32; 2]; 2] = [[0.05, 0.13], [0.50, 0.14]];
const TEETH_HIGH: [f32; 2] = [0.010, 0.008];
/// Radius of the eye, and how far its middle is beyond the end of the stalk.
const EYE_R: f32 = 0.0205;
const EYE_OUT: f32 = 0.008;
/// Radius at the base, knee, wrist and tip of the legs that groom, that hold the claws, and that walk.
const LEG_R: [[f32; 4]; 3] = [
    [0.0110, 0.0095, 0.0088, 0.0050],
    [0.0085, 0.0062, 0.0050, 0.0040],
    [0.0115, 0.0085, 0.0068, 0.0022],
];
/// Radius at the joints of a maxilliped, and at the root of the whips (antennae, outer and inner antennules).
const JAW_R: [f32; 3] = [0.011, 0.009, 0.0035];
const WHIP_R: [f32; 3] = [0.0058, 0.0052, 0.0040];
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
fn body(m: &mut ProcMesh) {
    const COLS: usize = 48;
    let mut rows: Vec<(f32, usize, f32)> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            (JOINTS[0] * t, 0, t)
        })
        .collect();
    for k in 1..=6 {
        rows.extend((0..=8).map(|i| {
            let t = i as f32 / 8.0;
            (lerp(JOINTS[k - 1], JOINTS[k], t), k, t)
        }));
    }
    let mut pos = Vec::new();
    for &(s, k, t) in &rows {
        let (hi, lo, w) = (top(s), bottom(s), width(s));
        // Each plate slides over the front of the next
        let rim = if k == 0 {
            1.0 + 0.015 * smoothstep(0.9, 1.0, t)
        } else {
            0.965 + 0.055 * t.powi(2)
        };
        let round = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
        // The second plate hangs widest, over its neighbours: the mark of these shrimps
        let lobe = PLATE_HANGS[k] * (round - 0.45);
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

/// One ring of a round organ: centre, radii across and along `up`, second bone's weight.
struct Ring {
    at: V3,
    r: [f32; 2],
    along: f32,
    bones: [f32; 4],
}

/// Organ through `rings`, wide across `flat` where its radii differ.
fn organ(m: &mut ProcMesh, rings: &[Ring], sides: usize, part: u32, u: f32, flat: V3) {
    let start = m.vertex_count() as u32;
    let n = rings.len();
    for (i, r) in rings.iter().enumerate() {
        let dir = normalize(sub(
            rings[(i + 1).min(n - 1)].at,
            rings[i.saturating_sub(1)].at,
        ));
        let b = normalize(cross(dir, flat));
        let a = cross(b, dir);
        for k in 0..sides {
            let ang = TAU * k as f32 / sides as f32;
            let (s, c) = ang.sin_cos();
            let p = add(r.at, add(scale3(a, c * r.r[0]), scale3(b, s * r.r[1])));
            let nrm = add(
                scale3(a, c * r.r[1].max(1e-5)),
                scale3(b, s * r.r[0].max(1e-5)),
            );
            m.push_vertex(p, normalize(nrm), [u, c], [part as f32, r.along], r.bones);
        }
    }
    grid_indices(m, start, n, sides, true);
}

/// Limb through `joints`, its segments moved by bones from `first` on.
#[allow(clippy::too_many_arguments)]
fn limb(m: &mut ProcMesh, joints: &[V3], radii: &[f32], first: usize, part: u32, id: f32) {
    /// Share of a segment that is joint, and how much thicker that is.
    const JOINT: f32 = 0.12;
    const KNOB: f32 = 0.22;
    let segs = joints.len() - 1;
    let mut rings = Vec::new();
    for k in 0..segs {
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            // Joints are a little thicker than the shafts; the skin at the start of a segment goes half with the
            // one before
            let knob = 1.0 + KNOB * ((1.0 - t / JOINT).max(0.0) + ((t - 0.9) / 0.1).max(0.0));
            let r = lerp(radii[k], radii[k + 1], t) * knob;
            let bend = if k > 0 {
                0.5 * (1.0 - t / JOINT).max(0.0)
            } else {
                0.0
            };
            rings.push(Ring {
                at: lerp3(joints[k], joints[k + 1], t),
                r: [r, r],
                along: (k as f32 + t) / segs as f32,
                bones: bones(first + k, first + k.saturating_sub(1), bend),
            });
        }
    }
    organ(m, &rings, 7, part, id, [0.0, 0.3, 1.0]);
}

/// Oval blade from `at` towards `to`.
fn blade(m: &mut ProcMesh, at: V3, to: V3, wide: f32, flat: V3, bone: usize, part: u32) {
    /// Half its thickness at the base.
    const THICK: f32 = 0.0022;
    let rings: Vec<Ring> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            // Narrow at the base, broad and round at the end
            let w = wide * (0.35 + 0.65 * smoothstep(0.0, 0.45, t)) * (1.0 - t.powi(6)).sqrt();
            Ring {
                at: lerp3(at, to, t),
                r: [w.max(1e-4), THICK * (1.0 - 0.6 * t)],
                along: t,
                bones: bones(bone, bone, 0.0),
            }
        })
        .collect();
    let side = if at[0] + to[0] < 0.0 { -1.0 } else { 1.0 };
    organ(m, &rings, 14, part, side, flat);
}

pub fn shrimp_mesh(seed: u64) -> ProcMesh {
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    body(&mut m);
    let head = bones(0, 0, 0.0);

    // Rostrum: a flat spike with teeth above and below
    let rings: Vec<Ring> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Ring {
                at: [
                    0.0,
                    ROSTRUM_Y - ROSTRUM_SINKS * t + 0.004 * (PI * t).sin(),
                    ROSTRUM_FROM + ROSTRUM_LEN * t,
                ],
                r: [
                    lerp(ROSTRUM_HIGH, ROSTRUM_TIP, t.powf(0.8)),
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
        let z = ROSTRUM_FROM + ROSTRUM_LEN * t;
        let half = lerp(ROSTRUM_HIGH, ROSTRUM_TIP, t.powf(0.8));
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
        let (from, eye) = (
            x([0.018, 0.106, FRONT - 0.012]),
            x([0.050, 0.119, FRONT + 0.026]),
        );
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
        ball.transform(still, EYE_R, add(eye, scale3(looks, EYE_OUT)));
        m.append(&ball);

        // Bases of the antennules (three joints) and antennae, and the scale beside them
        let bases: [(V3, V3, f32, u32); 2] = [
            (
                [0.016, 0.088, FRONT - 0.01],
                whip(2).0,
                ANTENNULE_BASE_R,
                PART_ANTENNULE_BASE,
            ),
            (
                [0.036, 0.056, FRONT - 0.02],
                whip(0).0,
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
            let z = FRONT - JOINTS[6] + 0.006;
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
        let jaw = jaw_joints(side > 0.0);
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
                    FRONT - JOINTS[6] + 0.01 - TELSON_LEN * t,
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
        let (part, r) = match i / 2 {
            0 => (PART_CLAW_LEG, LEG_R[0]),
            1 => (PART_CLAW_LEG, LEG_R[1]),
            _ => (PART_WALK_LEG, LEG_R[2]),
        };
        limb(
            &mut m,
            &leg_joints(i),
            &r,
            LEG_BONES + 3 * i,
            part,
            i as f32,
        );
    }

    for i in 0..WHIPS {
        let (at, len, dir) = whip(i);
        let r = WHIP_R[i / 2];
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
        let (at, len) = swimmeret(i);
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
        let s = lerp(JOINTS[0] + 0.012, JOINTS[4], rng.next_f32());
        let fill = (PI * (s - JOINTS[0]) / (JOINTS[4] + 0.03 - JOINTS[0]))
            .sin()
            .max(0.1)
            .sqrt();
        let a = rng.range(-1.0, 1.0) * 0.5 * PI;
        // Mostly the outer layer shows
        let r = rng.next_f32().powf(0.25);
        let at = [
            0.92 * width(s) * r * a.sin(),
            bottom(s) + 0.030 - 0.058 * fill * r * a.cos(),
            FRONT - s,
        ];
        let k = JOINTS.iter().rposition(|j| *j <= s).unwrap_or(0) + 1;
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
        let m = shrimp_mesh(1);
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
                let mid = 0.5 * (top(m.uvs[i][0]) + bottom(m.uvs[i][0]));
                assert!(n[0] * p[0] + n[1] * (p[1] - mid) > -0.02, "{p:?} {n:?}");
            }
        }
    }

    #[test]
    fn walking_legs_reach_the_ground_under_a_standing_shrimp() {
        for i in 4..LEGS {
            assert!((leg_joints(i)[3][1] + 0.145).abs() < 1e-6);
        }
        assert_eq!(BONES, 106);
    }
}
