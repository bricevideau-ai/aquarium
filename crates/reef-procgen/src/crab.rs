//! Render mesh of the emerald crab *Mithraculus sculptus*: a glossy, humped back with toothed edges, two smooth
//! claws whose fingers end in white spoons, and eight walking legs thick with hair. [`crate::crab_rig`] moves it.
//!
//! Sizes are in lengths of the carapace, drawn by eye from photos. Head towards `+z`, up `+y`, the bases of the
//! legs around the origin. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: on the back `(how high the hump stands 0..1, 0 = middle of the back .. 1 = edge .. 2 = middle of the
//!   belly)`; on hairs `(random number, -)`.
//! - `colors`: `(bone / 255, second bone / 255, weight of the second, 1)`.

use crate::aquascape::SplitMix64;
use crate::limbs::{bones, limb, organ, Ring};
use crate::proc_mesh::{
    add, cross, grid_indices, grid_normals, lerp, lerp3, normalize, scale3, smoothstep, sub,
    ProcMesh,
};
use reef_kernels::sdf_math::value_noise_2d;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

type V3 = [f32; 3];

pub const PART_BODY: u32 = 0;
pub const PART_EYE: u32 = 1;
pub const PART_LEG: u32 = 2;
pub const PART_HAIR: u32 = 3;
/// Arm of the claw, its hand, and the two fingers.
pub const PART_ARM: u32 = 4;
pub const PART_HAND: u32 = 5;
pub const PART_FINGER: u32 = 6;

/// Bones: the body, three for each walking leg, and arm, hand and movable finger for each claw.
pub const LEGS: usize = 8;
pub const LEG_BONES: usize = 1;
pub const CLAW_BONES: usize = LEG_BONES + 3 * LEGS;
pub const BONES: usize = CLAW_BONES + 6;

/// Height of the bases of the legs over the ground.
pub const STAND: f32 = 0.20;

/// Half the width and length of the back.
const HALF: [f32; 2] = [0.59, 0.50];
/// Middle of the back, seen from the bases of the legs.
const MIDDLE_Z: f32 = 0.02;
/// Height of its edge and of its top above that, and depth of the belly below the edge.
const EDGE_Y: f32 = 0.06;
const DOME: f32 = 0.16;
const BELLY: f32 = 0.17;

/// Humps on the back: across (mirrored), ahead, radius across and ahead, height. The furrows are what lies between.
const HUMPS: [[f32; 5]; 17] = [
    // Middle: stomach, heart, gut
    [0.00, 0.13, 0.085, 0.10, 0.050],
    [0.00, -0.08, 0.10, 0.075, 0.045],
    [0.00, -0.30, 0.10, 0.09, 0.050],
    // Beside the stomach, and the two ridges that run to the horns
    [0.15, 0.19, 0.060, 0.075, 0.050],
    [0.14, 0.04, 0.055, 0.060, 0.045],
    [0.07, 0.32, 0.045, 0.080, 0.040],
    // Slanting rows over the gills
    [0.28, 0.20, 0.070, 0.050, 0.050],
    [0.27, 0.07, 0.060, 0.048, 0.050],
    [0.39, 0.13, 0.055, 0.045, 0.045],
    [0.25, -0.06, 0.060, 0.050, 0.050],
    [0.38, 0.00, 0.060, 0.045, 0.050],
    [0.20, -0.19, 0.060, 0.055, 0.050],
    [0.34, -0.13, 0.065, 0.048, 0.050],
    [0.44, -0.09, 0.045, 0.045, 0.040],
    [0.29, -0.26, 0.060, 0.050, 0.045],
    [0.17, -0.35, 0.055, 0.050, 0.045],
    [0.38, -0.23, 0.045, 0.045, 0.035],
];

/// Teeth along the edge: angle from straight ahead (rad), half its width there (rad), and how far it stands out.
/// The first is the pair of horns between the eyes.
const TEETH: [[f32; 3]; 6] = [
    [0.13, 0.085, 0.085],
    [0.60, 0.075, 0.040],
    [0.92, 0.085, 0.055],
    [1.23, 0.085, 0.055],
    [1.54, 0.080, 0.050],
    [1.84, 0.070, 0.035],
];

/// Radii at the joints of a walking leg.
const LEG_R: [f32; 4] = [0.062, 0.054, 0.042, 0.010];
/// Hairs on each walking leg, how long they are, and their radius at the root.
const HAIRS: usize = 200;
const HAIR_LEN: [f32; 2] = [0.035, 0.10];
const HAIR_R: f32 = 0.0060;

/// Rest position of the joints of walking leg `i` (pairs from the front; even = right): base, knee, wrist, tip.
pub fn leg_joints(i: usize) -> [V3; 4] {
    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
    let pair = i / 2;
    // From ahead of the middle to behind it, the first pair the longest
    let base_z = [0.17, 0.04, -0.09, -0.22][pair];
    let angle = [0.62_f32, 0.18, -0.28, -0.80][pair];
    let long = [1.0, 0.95, 0.88, 0.80][pair];
    let at = |out: f32, y: f32| {
        [
            side * (0.37 + out * long * angle.cos()),
            y,
            base_z + out * long * angle.sin(),
        ]
    };
    [
        at(0.0, 0.0),
        at(0.42, 0.14),
        at(0.68, 0.05),
        at(0.88, -STAND),
    ]
}

/// Rest position of the joints of a claw: shoulder, wrist, root of the fingers, tip. It is held folded before the
/// mouth.
pub fn claw_joints(right: bool) -> [V3; 4] {
    let side = if right { 1.0 } else { -1.0 };
    [
        [0.32, 0.00, 0.28],
        [0.74, 0.03, 0.56],
        [0.50, -0.02, 0.95],
        [0.18, -0.07, 1.10],
    ]
    .map(|p| [side * p[0], p[1], p[2]])
}

/// How far the edge of the back is from its middle in the direction `a` (rad from straight ahead), across and ahead.
fn edge(a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    // Narrower at the front, broad behind the middle
    let wide = HALF[0] * (1.0 - 0.16 * c.max(0.0).powi(2) + 0.02 * (-c).max(0.0));
    let from_front = a.abs();
    let tooth: f32 = TEETH
        .iter()
        .map(|[at, half, high]| high * (1.0 - ((from_front - at) / half).abs()).max(0.0).powf(0.8))
        .sum();
    // The eyes sit in notches beside the horns
    let notch = 0.035 * (-((from_front - 0.36) / 0.10).powi(2)).exp();
    let out = 1.0 + (tooth - notch) / HALF[1];
    [wide * s * out, HALF[1] * c * out]
}

/// Height of the humps at a place on the back.
fn humps(x: f32, z: f32) -> f32 {
    /// Outlines wander by this much, over waves of this many to a length; grains between the humps.
    const WANDER: f32 = 0.030;
    const WAVES: f32 = 11.0;
    const GRAIN: f32 = 0.007;
    const GRAINS: f32 = 34.0;
    let out = x.abs();
    let bent = |k: u32| WANDER * value_noise_2d(out * WAVES, z * WAVES, k);
    let (x, z) = (out + bent(5), z + bent(6));
    let grain = GRAIN * (1.0 + value_noise_2d(out * GRAINS, z * GRAINS, 7));
    let highest = HUMPS
        .iter()
        .map(|[cx, cz, rx, rz, h]| {
            let d = ((x - cx) / rx).powi(2) + ((z - cz) / rz).powi(2);
            // Round tops with clear furrows between them
            // Low and smooth on the front half, sharp behind and at the sides
            let clear =
                1.0 - 0.65 * smoothstep(0.02, 0.26, *cz) * (1.0 - smoothstep(0.2, 0.4, *cx));
            h * clear * (1.0 - 0.42 * d).max(0.0).powf(0.7)
        })
        .fold(0.0, f32::max);
    highest + grain
}

fn body(m: &mut ProcMesh) {
    const RINGS: usize = 44;
    const UNDER: usize = 14;
    const COLS: usize = 128;
    /// Height of the highest hump.
    const HIGHEST: f32 = 0.055;
    let rows = RINGS + UNDER;
    let mut pos = Vec::with_capacity(rows * COLS);
    let mut uv = Vec::with_capacity(rows * COLS);
    for r in 0..rows {
        for c in 0..COLS {
            let a = TAU * c as f32 / COLS as f32;
            let a = if a > PI { a - TAU } else { a };
            let [ex, ez] = edge(a);
            if r < RINGS {
                let t = (r as f32 / (RINGS - 1) as f32).max(0.004);
                // Teeth belong to the rim alone
                let calm = [HALF[0] * a.sin(), HALF[1] * a.cos()];
                let rim = smoothstep(0.75, 1.0, t);
                let x = t * lerp(calm[0], ex, rim);
                let z = t * lerp(calm[1], ez, rim);
                let hump = humps(x, z) * (1.0 - smoothstep(0.93, 1.0, t));
                // The face slopes down
                let face = 0.05 * smoothstep(0.1, 0.5, z);
                let y = EDGE_Y + DOME * (1.0 - t.powf(2.6)).max(0.0).powf(0.8) - face * (1.0 - rim);
                pos.push([x, y + hump, z + MIDDLE_Z]);
                uv.push([hump / HIGHEST, t]);
            } else {
                let t = (r - RINGS + 1) as f32 / UNDER as f32;
                let q = (t * FRAC_PI_2).cos().max(0.004);
                let y = EDGE_Y - BELLY * (t * FRAC_PI_2).sin();
                pos.push([ex * q, y, ez * q + MIDDLE_Z]);
                uv.push([0.0, 1.0 + t]);
            }
        }
    }
    let mut normals = grid_normals(&pos, rows, COLS, true, 1.0);
    if normals[COLS * 4][1] < 0.0 {
        for n in &mut normals {
            *n = scale3(*n, -1.0);
        }
    }
    let start = m.vertex_count() as u32;
    for i in 0..pos.len() {
        let along = 0.5 * (1.0 - pos[i][2] / HALF[1]);
        m.push_vertex(
            pos[i],
            normals[i],
            uv[i],
            [PART_BODY as f32, along],
            bones(0, 0, 0.0),
        );
    }
    grid_indices(m, start, rows, COLS, true);
}

/// Organ of rings `(place, radius across, radius up)` on one bone.
fn lump(
    m: &mut ProcMesh,
    rings: &[(V3, f32, f32)],
    sides: usize,
    part: u32,
    bone: usize,
    flat: V3,
) {
    let n = rings.len() - 1;
    let rings: Vec<Ring> = rings
        .iter()
        .enumerate()
        .map(|(i, (at, wide, high))| Ring {
            at: *at,
            r: [*wide, *high],
            along: i as f32 / n as f32,
            bones: bones(bone, bone, 0.0),
        })
        .collect();
    organ(m, &rings, sides, part, 0.0, flat);
}

/// A claw: arm, wrist, swollen hand, and two bent fingers with spoon-shaped ends.
fn claw(m: &mut ProcMesh, right: bool) {
    const SIDES: usize = 18;
    /// Rings of each piece.
    const STEPS: usize = 12;
    let first = CLAW_BONES + if right { 0 } else { 3 };
    let [shoulder, wrist, root, tip] = claw_joints(right);
    let up = [0.0, 1.0, 0.0];
    let round = |from: V3, to: V3, wide: &dyn Fn(f32) -> [f32; 2]| -> Vec<(V3, f32, f32)> {
        (0..=STEPS)
            .map(|i| {
                let t = i as f32 / STEPS as f32;
                let [w, h] = wide(t);
                // Closed at both ends
                let cap = (1.0 - (2.0 * t - 1.0).powi(8)).max(0.0).sqrt().max(0.02);
                (lerp3(from, to, t), w * cap, h * cap)
            })
            .collect()
    };
    let arm = normalize(sub(wrist, shoulder));
    let elbow = sub(wrist, scale3(arm, 0.06));
    let thick = |t: f32| [lerp(0.070, 0.100, t), lerp(0.070, 0.100, t)];
    lump(
        m,
        &round(shoulder, elbow, &thick),
        SIDES,
        PART_ARM,
        first,
        up,
    );
    // The wrist: a knob of its own
    let knob = |_: f32| [0.108, 0.104];
    let hand_dir = normalize(sub(root, wrist));
    let ends = [
        sub(wrist, scale3(arm, 0.085)),
        add(wrist, scale3(hand_dir, 0.085)),
    ];
    lump(
        m,
        &round(ends[0], ends[1], &knob),
        SIDES,
        PART_ARM,
        first,
        up,
    );
    // The hand is deeper than it is thick, and deepest in its middle
    let deep = |t: f32| {
        let k = 0.72 + 0.28 * (PI * (t * 0.9 + 0.08)).sin();
        [0.178 * k, 0.138 * k]
    };
    let from = add(wrist, scale3(hand_dir, 0.03));
    let to = add(root, scale3(hand_dir, 0.03));
    lump(m, &round(from, to, &deep), SIDES, PART_HAND, first + 1, up);
    // The fingers gape in the middle and meet at their tips
    // They begin inside the hand
    let root = sub(root, scale3(hand_dir, 0.05));
    let along = sub(tip, root);
    for (bone, side, root_r) in [(first + 1, -1.0, 0.078), (first + 2, 1.0, 0.070)] {
        let rings: Vec<(V3, f32, f32)> = (0..=STEPS)
            .map(|i| {
                let t = i as f32 / STEPS as f32;
                let gape = 0.064 * (1.0 - t).powf(0.6) + 0.030 * (PI * t).sin();
                let at = add(add(root, scale3(along, 1.06 * t)), scale3(up, side * gape));
                // Thinner to the end, which widens to a spoon
                let spoon = 0.012 * smoothstep(0.72, 0.9, t);
                let end = (1.0 - ((t - 0.86) / 0.14).max(0.0).powi(2))
                    .sqrt()
                    .max(0.05);
                let r = (lerp(root_r, 0.024, t.powf(0.8)) + spoon) * end;
                (at, 0.85 * r, r)
            })
            .collect();
        lump(m, &rings, 12, PART_FINGER, bone, up);
    }
}

/// Stiff hairs all over a leg.
fn hairs(m: &mut ProcMesh, joints: &[V3; 4], first: usize, rng: &mut SplitMix64) {
    /// They lean towards the end of the leg by this against standing straight out.
    const LEAN: f32 = 0.55;
    for _ in 0..HAIRS {
        let k = ((rng.next_f32() * 3.0) as usize).min(2);
        let t = rng.range(
            // The first segment is nearly bare
            if k == 0 { 0.55 } else { 0.0 },
            if k == 2 { 0.75 } else { 1.0 },
        );
        let (from, to) = (joints[k], joints[k + 1]);
        let dir = normalize(sub(to, from));
        let a = normalize(cross(dir, [0.0, 0.3, 1.0]));
        let b = cross(dir, a);
        let turn = rng.range(0.0, TAU);
        let out = add(scale3(a, turn.cos()), scale3(b, turn.sin()));
        let r = lerp(LEG_R[k], LEG_R[k + 1], t);
        let root = add(lerp3(from, to, t), scale3(out, 0.8 * r));
        let long = rng.range(HAIR_LEN[0], HAIR_LEN[1]) * if k == 2 { 0.7 } else { 1.0 };
        let way = normalize(add(out, scale3(dir, LEAN * rng.range(0.3, 1.5))));
        let bone = bones(first + k, first + k, 0.0);
        let ring = |s: f32, r: f32| Ring {
            at: add(root, scale3(way, long * s)),
            r: [r, r],
            along: s,
            bones: bone,
        };
        let rings = [
            ring(0.0, HAIR_R),
            ring(0.6, 0.7 * HAIR_R),
            ring(1.0, 0.0006),
        ];
        organ(m, &rings, 3, PART_HAIR, rng.next_f32(), dir);
    }
}

pub fn crab_mesh(seed: u64) -> ProcMesh {
    /// Eye: root and end of the stalk, its radius and that of the eye.
    const STALK: [V3; 2] = [[0.15, 0.10, 0.42], [0.185, 0.145, 0.50]];
    const STALK_R: f32 = 0.030;
    const EYE_R: f32 = 0.036;
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    body(&mut m);
    for right in [true, false] {
        claw(&mut m, right);
        let side = if right { 1.0 } else { -1.0 };
        let [from, to] = STALK.map(|p| [side * p[0], p[1], p[2]]);
        let dir = normalize(sub(to, from));
        let stalk: Vec<_> = (0..=4)
            .map(|i| (lerp3(from, to, i as f32 / 4.0), STALK_R, STALK_R))
            .collect();
        lump(&mut m, &stalk, 10, PART_LEG, 0, [0.0, 1.0, 0.0]);
        let eye: Vec<_> = (0..=8)
            .map(|i| {
                let a = PI * i as f32 / 8.0;
                let r = (EYE_R * a.sin()).max(0.0004);
                (add(to, scale3(dir, -EYE_R * a.cos())), r, r)
            })
            .collect();
        lump(&mut m, &eye, 12, PART_EYE, 0, [0.0, 1.0, 0.0]);
    }
    for i in 0..LEGS {
        let joints = leg_joints(i);
        let first = LEG_BONES + 3 * i;
        limb(&mut m, &joints, &LEG_R, first, PART_LEG, rng.next_f32());
        hairs(&mut m, &joints, first, &mut rng);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crab_mesh_is_sound() {
        let m = crab_mesh(1);
        m.validate().unwrap();
        assert!(m.vertex_count() < 32_000, "{}", m.vertex_count());
        for c in &m.colors {
            let bone = |v: f32| (v * 255.0).round() as usize;
            assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
        }
        // The back faces up and the belly down
        for i in 0..m.vertex_count() {
            if m.uv2s[i][0] == PART_BODY as f32 {
                let v = m.uvs[i][1];
                if v < 0.5 {
                    assert!(m.normals[i][1] > 0.0, "{:?}", m.positions[i]);
                } else if v > 1.5 {
                    assert!(m.normals[i][1] < 0.0, "{:?}", m.positions[i]);
                }
            }
        }
    }
}
