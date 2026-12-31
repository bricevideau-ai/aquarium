//! Render mesh of the sand star *Archaster typicus*: a flat body with five long arms, paved on top with rows of small
//! plates, and edged by larger ones that carry a fringe of short, flat, blunt spines. [`crate::sand_star_rig`] moves it.
//!
//! Sizes are in lengths of an arm from the middle of the body, by eye from photos of wild ones and one from the project
//! owner. The arms lie straight out, arm 0 towards `+z`, up `+y`, the ground at height 0. Channels:
//! - `uv2s`: `(part, half the width of the arm there or the place along the spine 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: `(across the arm, along it from the middle)`; on the sides `(0 = above .. 1 = below, along the arm)`.
//! - `colors`: `(bone / 255, second bone / 255, weight of the second, 1)`.

use crate::aquascape::SplitMix64;
use crate::limbs::{bones, chain, organ, Ring};
use crate::loose_sand::Block;
use crate::proc_mesh::{
    add, grid_indices, grid_normals, lerp, mat_vec, normalize, profile, scale3, smoothstep,
    ProcMesh,
};
use crate::rigid::Bone;
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];

pub const PART_TOP: u32 = 0;
pub const PART_SIDE: u32 = 1;
pub const PART_BELOW: u32 = 2;
pub const PART_SPINE: u32 = 3;

pub const ARMS: usize = 5;
/// Bones: the middle, then the links of each arm.
pub const LINKS: usize = 8;
pub const BONES: usize = 1 + ARMS * LINKS;
/// Its arms bend from so far from the middle on.
pub const ARM_FROM: f32 = 0.16;
pub const LINK: f32 = (1.0 - ARM_FROM) / LINKS as f32;

/// Half the width of an arm, and the height of its back, along it.
const WIDE: [(f32, f32); 6] = [
    (0.0, 0.142),
    (0.19, 0.139),
    (0.40, 0.124),
    (0.65, 0.096),
    (0.85, 0.062),
    (1.0, 0.036),
];
const HIGH: [(f32, f32); 5] = [
    (0.0, 0.110),
    (0.20, 0.110),
    (0.55, 0.088),
    (0.85, 0.064),
    (1.0, 0.040),
];
/// Length of the round tip.
const TIP: f32 = 0.040;
/// The back falls by this share towards its edge, and the belly lies so high.
const FALLS: f32 = 0.20;
const BELLY: f32 = 0.012;
/// Large plates along each edge of an arm, how much each bulges, and how far the sides stand out.
const PLATES: f32 = 46.0;
const BULGE: f32 = 0.0035;
const SIDES_OUT: f32 = 0.010;
/// Spines along each edge, length at the root of the arm and at its tip, half their width and thickness.
const SPINES: f32 = 33.0;
const SPINE_LONG: [f32; 2] = [0.074, 0.032];
const SPINE_WIDE: [f32; 2] = [0.0092, 0.0034];

pub fn arm_dir(i: usize) -> V3 {
    let a = TAU * i as f32 / ARMS as f32;
    [a.sin(), 0.0, a.cos()]
}

/// Half the width of the arm at `t`, or up to the next arm where they meet.
fn half_width(t: f32) -> f32 {
    let end = ((t - 1.0 + TIP) / TIP).max(0.0);
    let own = profile(t, &WIDE) * (1.0 - end * end).max(0.0).sqrt();
    own.min(t * (PI / ARMS as f32).tan())
}

/// Height of the back at `x` across and `t` along an arm.
fn back(x: f32, t: f32) -> f32 {
    let w = half_width(t).max(1e-4);
    let end = ((t - 1.0 + TIP) / TIP).max(0.0);
    // Flat where the arms meet
    let falls = FALLS * smoothstep(0.12, 0.45, t);
    profile(t, &HIGH) * (1.0 - falls * (x / w).powi(2)) * (1.0 - 0.5 * end * end)
}

/// Boxes that stand for its body in loose sand, moved by the `bones` of the rig; `len` is the length of an arm (m).
pub fn blocks(bones: &[[f32; 8]], len: f32) -> Vec<Block> {
    /// The links overlap by this share, so that no grain slips between them.
    const OVERLAP: f32 = 1.1;
    let block = |b: usize, i: usize, from: f32, to: f32| {
        let mid = 0.5 * (from + to);
        let high = 0.5 * profile(mid, &HIGH);
        let dir = arm_dir(i);
        let bone = Bone::unpacked(&bones[b]);
        Block {
            at: bone.at(add(scale3(dir, mid), [0.0, high, 0.0]), len),
            axes: [[dir[2], 0.0, -dir[0]], [0.0, 1.0, 0.0], dir].map(|a| mat_vec(bone.turn, a)),
            half: [profile(mid, &WIDE), high, 0.5 * (to - from) * OVERLAP].map(|v| v * len),
        }
    };
    let arm = |i: usize| {
        let link = move |k: usize| {
            let from = ARM_FROM + k as f32 * LINK;
            block(1 + i * LINKS + k, i, from, from + LINK)
        };
        std::iter::once(block(0, i, 0.0, ARM_FROM)).chain((0..LINKS).map(link))
    };
    (0..ARMS).flat_map(arm).collect()
}

fn held(i: usize, t: f32) -> [f32; 4] {
    if t < ARM_FROM {
        // Half with the arm where that begins
        return bones(0, 1 + i * LINKS, 0.5 * (t / ARM_FROM).powi(3));
    }
    let s = (t - ARM_FROM) / (1.0 - ARM_FROM);
    let at = s * LINKS as f32;
    if at < 0.5 {
        return bones(1 + i * LINKS, 0, 0.5 - at);
    }
    chain(1 + i * LINKS, LINKS, s)
}

fn arm(m: &mut ProcMesh, i: usize, rng: &mut SplitMix64) {
    const ROWS: usize = 185;
    /// Points across the back, down each side, and under the belly.
    const TOP: usize = 21;
    const SIDE: usize = 5;
    const UNDER: usize = 5;
    const COLS: usize = TOP + 2 * SIDE + UNDER;
    let dir = arm_dir(i);
    let side = [dir[2], 0.0, -dir[0]];
    let lay = |x: f32, y: f32, t: f32| add(add(scale3(side, x), [0.0, y, 0.0]), scale3(dir, t));
    let mut pos = Vec::with_capacity(ROWS * COLS);
    let mut uv = Vec::with_capacity(ROWS * COLS);
    let mut part = Vec::with_capacity(ROWS * COLS);
    for r in 0..ROWS {
        // Closer together at the round tip
        let t = 1.0 - (1.0 - r as f32 / (ROWS - 1) as f32).powf(1.15);
        let w = half_width(t);
        let rim = back(w, t);
        let bulge = BULGE * (t * PLATES * PI).sin().abs();
        let free = ((w - 0.02) / 0.03).clamp(0.0, 1.0);
        for c in 0..COLS {
            let (x, y, u, of) = if c < TOP {
                let x = w * (2.0 * c as f32 / (TOP - 1) as f32 - 1.0);
                (x, back(x, t), x, PART_TOP)
            } else if !(TOP + SIDE..COLS - SIDE).contains(&c) {
                let right = c < TOP + SIDE;
                let k = if right { c - TOP } else { COLS - 1 - c };
                let down = (k as f32 + 0.5) / SIDE as f32;
                // Two rows of plates, one above the other
                let out = (SIDES_OUT * (PI * down).sin() + bulge * (TAU * down).sin().abs()) * free;
                let x = (w + out) * if right { 1.0 } else { -1.0 };
                (x, lerp(rim, BELLY.min(rim), down), down, PART_SIDE)
            } else {
                let k = (c - TOP - SIDE) as f32 / (UNDER - 1) as f32;
                let x = w * 0.96 * (1.0 - 2.0 * k);
                // The groove with the feet
                let groove = 0.02 * (1.0 - (x / (0.3 * w).max(1e-4)).powi(2)).max(0.0);
                (x, (BELLY + groove).min(rim), x, PART_BELOW)
            };
            pos.push(lay(x, y, t));
            uv.push([u, t]);
            part.push((of, w));
        }
    }
    let mut normals = grid_normals(&pos, ROWS, COLS, true, 1.0);
    if normals[COLS * (ROWS / 2) + TOP / 2][1] < 0.0 {
        for n in &mut normals {
            *n = scale3(*n, -1.0);
        }
    }
    let start = m.vertex_count() as u32;
    for k in 0..pos.len() {
        let (of, w) = part[k];
        let [x, t] = uv[k];
        if of == PART_TOP {
            // Not from the grid, where the arms meet without an edge
            const E: f32 = 2e-3;
            let (a, b) = ((x - E).max(-w), (x + E).min(w));
            let dx = (back(b, t) - back(a, t)) / (b - a).max(1e-5);
            let dt = (profile(t + E, &HIGH) - profile(t - E, &HIGH)) / (2.0 * E);
            normals[k] = normalize(add(
                [0.0, 1.0, 0.0],
                add(scale3(side, -dx), scale3(dir, -dt)),
            ));
        }
        m.push_vertex(pos[k], normals[k], uv[k], [of as f32, w], held(i, t));
    }
    grid_indices(m, start, ROWS, COLS, true);

    for k in 0..SPINES as usize {
        let t = (k as f32 + 0.5) / SPINES;
        let w = half_width(t);
        // Not in the angle between two arms
        if t < 0.205 || t > 0.985 {
            continue;
        }
        for to in [1.0, -1.0] {
            let long = lerp(SPINE_LONG[0], SPINE_LONG[1], t) * rng.range(0.88, 1.12);
            let out = [1.0, rng.range(-0.02, 0.10), rng.range(0.05, 0.30)];
            let out = normalize(add(
                add(scale3(side, to * out[0]), [0.0, out[1], 0.0]),
                scale3(dir, out[2]),
            ));
            let root = lay(to * (w - 0.004), 0.030_f32.min(0.5 * back(w, t)), t);
            let ring = |s: f32, wide: f32| Ring {
                at: add(root, scale3(out, long * s)),
                r: [wide * SPINE_WIDE[0], SPINE_WIDE[1] * (1.0 - 0.5 * s)],
                along: s,
                bones: held(i, t),
            };
            let rings = [
                ring(0.0, 1.0),
                ring(0.35, 0.92),
                ring(0.70, 0.62),
                ring(0.93, 0.34),
                ring(1.0, 0.08),
            ];
            organ(m, &rings, 6, PART_SPINE, t, dir);
        }
    }
}

pub fn sand_star_mesh(seed: u64) -> ProcMesh {
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    for i in 0..ARMS {
        arm(&mut m, i, &mut rng);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_star_mesh_is_sound() {
        let m = sand_star_mesh(1);
        m.validate().unwrap();
        assert!(m.vertex_count() < 60_000, "{}", m.vertex_count());
        let (low, high) = m.bounds();
        assert!(low[1] >= 0.0 && high[1] < 0.13 && high[2] <= 1.05);
        for c in &m.colors {
            let bone = |v: f32| (v * 255.0).round() as usize;
            assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
            assert!((0.0..=0.501).contains(&c[2]));
        }
    }
}
