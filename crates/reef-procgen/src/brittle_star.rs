//! Render meshes of brittle stars: a flat round disk and five long arms of many joints, with four spines on either side
//! of each joint. Those of *Ophiocoma echinata* bristle, those of the serpent star *Ophiolepis superba* are short pegs
//! that lie along smooth arms. [`crate::brittle_star_rig`] moves them.
//!
//! Sizes are in widths of the disk. The arms lie straight out, arm 0 towards `+z`, up `+y`, the middle of the disk
//! at the origin. Channels:
//! - `uv2s`: `(part, place along the arm or the spine 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: on the disk `(angle from the nearest arm 0..1, distance from the middle)`; on the arms `(joints from the disk,
//!   0 = back .. 1 = underside)`; on spines `(place along the arm 0..1, random number)`.
//! - `colors`: `(bone / 255, second bone / 255, weight of the second, 1)`.

use crate::aquascape::SplitMix64;
use crate::limbs::{bones, chain, organ, Ring};
use crate::proc_mesh::{
    add, grid_indices, grid_normals, lerp, normalize, scale3, smoothstep, ProcMesh,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

type V3 = [f32; 3];

pub const PART_DISK: u32 = 0;
pub const PART_ARM: u32 = 1;
pub const PART_SPINE: u32 = 2;

pub const ARMS: usize = 5;
/// Bones: the disk, then the links of each arm.
pub const LINKS: usize = 14;
pub const BONES: usize = 1 + ARMS * LINKS;

/// The arms begin this far from the middle, under the edge of the disk.
pub const ARM_FROM: f32 = 0.36;
/// Joints that are drawn on an arm (the animal has more of them, too small to be seen).
const JOINTS: usize = 64;
/// Spines on either side of a joint, in both species.
const SPINES: usize = 4;

/// What makes one species look different from the other.
pub struct Shape {
    /// Arms reach this far beyond the disk.
    pub arm: f32,
    /// Half the width of an arm at the disk and at its tip.
    pub thick: [f32; 2],
    /// Half the height of the disk.
    high: f32,
    /// How far the disk is drawn in over the arms (below 0: swollen there).
    waist: f32,
    /// Angle of the lowest and the highest spine against the ground (rad), their length against the half width of
    /// the arm, and how far they lean to the tip.
    tilt: [f32; 2],
    spine: [f32; 2],
    leans: [f32; 2],
    /// At rest it holds arms up into the water, for crumbs.
    pub fishes: bool,
}

/// Disks of up to 32 mm with arms of 150 mm and spines from Animal Diversity Web, the rest by eye.
pub const OPHIOCOMA: Shape = Shape {
    arm: 4.4,
    thick: [0.120, 0.008],
    high: 0.15,
    waist: 0.10,
    tilt: [-0.25, 0.95],
    spine: [1.5, 2.3],
    leans: [0.05, 0.40],
    fishes: true,
};

/// By eye, from photos of wild ones and one from the project owner.
pub const OPHIOLEPIS: Shape = Shape {
    arm: 3.3,
    thick: [0.160, 0.034],
    high: 0.17,
    waist: -0.16,
    tilt: [-0.55, 0.15],
    spine: [0.30, 0.42],
    leans: [1.0, 1.4],
    fishes: false,
};

impl Shape {
    pub fn link(&self) -> f32 {
        self.arm / LINKS as f32
    }

    /// Half the width and height of an arm at `s` (0..1) from the disk.
    pub fn arm_radii(&self, s: f32) -> [f32; 2] {
        let r = lerp(self.thick[0], self.thick[1], s.powf(0.85));
        [r, 0.78 * r]
    }
}

/// Direction of arm `i` at rest.
pub fn arm_dir(i: usize) -> V3 {
    let a = TAU * i as f32 / ARMS as f32;
    [a.sin(), 0.0, a.cos()]
}

/// Bones that hold the arm `i` at `s`.
fn held(i: usize, s: f32) -> [f32; 4] {
    chain(1 + i * LINKS, LINKS, s)
}

fn disk(m: &mut ProcMesh, shape: &Shape) {
    const ROWS: usize = 28;
    const COLS: usize = 100;
    let mut pos = Vec::with_capacity(ROWS * COLS);
    let mut uv = Vec::with_capacity(ROWS * COLS);
    for r in 0..ROWS {
        let up = 1.0 - 2.0 * r as f32 / (ROWS - 1) as f32;
        for c in 0..COLS {
            let a = TAU * c as f32 / COLS as f32;
            // From the nearest arm, -1..1 to the middle between two
            let off = ((a / TAU * ARMS as f32 + 0.5).rem_euclid(1.0) - 0.5) * 2.0;
            // Drawn in over the arms, swollen between them
            let round = 0.5 * (1.0 - shape.waist * (1.0 - smoothstep(0.15, 0.6, off.abs())));
            // A flat top and belly with a round edge
            let q = (up * FRAC_PI_2).cos().max(1e-6).powf(0.55);
            let y = shape.high * up.abs().powf(0.75) * up.signum();
            // Pairs of shields over the root of each arm
            let from = q;
            let shield = (-(((off.abs() - 0.20) / 0.13).powi(2)) - ((from - 0.80) / 0.13).powi(2))
                .exp()
                * up.max(0.0).signum();
            let top = 0.022 * shield - 0.020 * (1.0 - from).powi(2) * up.max(0.0);
            pos.push([round * q * a.sin(), y + top, round * q * a.cos()]);
            uv.push([off.abs(), if up >= 0.0 { from } else { 2.0 - from }]);
        }
    }
    let mut normals = grid_normals(&pos, ROWS, COLS, true, 1.0);
    if normals[COLS * 2][1] < 0.0 {
        for n in &mut normals {
            *n = scale3(*n, -1.0);
        }
    }
    let start = m.vertex_count() as u32;
    for i in 0..pos.len() {
        let hold = bones(0, 0, 0.0);
        m.push_vertex(pos[i], normals[i], uv[i], [PART_DISK as f32, 0.0], hold);
    }
    grid_indices(m, start, ROWS, COLS, true);
}

fn arm(m: &mut ProcMesh, shape: &Shape, i: usize, rng: &mut SplitMix64) {
    /// Rings of each joint, and points around the arm.
    const PER_JOINT: usize = 4;
    const SIDES: usize = 12;
    /// How much the plates of a joint stand out at their far end.
    const PLATE: f32 = 0.13;
    let dir = arm_dir(i);
    let side = [dir[2], 0.0, -dir[0]];
    let at = |s: f32| scale3(dir, ARM_FROM + shape.arm * s);
    // Joints are shorter towards the tip
    let place = |j: f32| (j / JOINTS as f32).powf(0.92);
    let rows = JOINTS * PER_JOINT + 1;
    let start = m.vertex_count() as u32;
    for r in 0..rows {
        let j = r as f32 / PER_JOINT as f32;
        let s = place(j);
        let [w, h] = shape.arm_radii(s);
        let plate = 1.0 + PLATE * (j.fract() - 0.4);
        let end = if r + 1 == rows { 0.05 } else { 1.0 };
        for c in 0..SIDES {
            let a = TAU * c as f32 / SIDES as f32;
            let (sn, cs) = a.sin_cos();
            // Flat below
            let y = if cs < 0.0 { 0.75 * cs } else { cs };
            let p = add(at(s), scale3(side, sn * w * plate * end));
            let p = add(p, [0.0, y * h * plate * end, 0.0]);
            let n = normalize(add(scale3(side, sn * h), [0.0, cs * w, 0.0]));
            m.push_vertex(
                p,
                n,
                [j, a.min(TAU - a) / PI],
                [PART_ARM as f32, s],
                held(i, s),
            );
        }
    }
    grid_indices(m, start, rows, SIDES, true);
    for j in 0..JOINTS {
        let s = place(j as f32 + 0.75);
        let [w, h] = shape.arm_radii(s);
        let hold = held(i, s);
        for k in 0..2 * SPINES {
            let to = if k < SPINES { 1.0 } else { -1.0 };
            let up = (k % SPINES) as f32 / (SPINES - 1) as f32;
            let tilt = lerp(shape.tilt[0], shape.tilt[1], up) + rng.range(-0.12, 0.12);
            let ahead = rng.range(shape.leans[0], shape.leans[1]);
            let out = add(scale3(side, to * tilt.cos()), [0.0, tilt.sin(), 0.0]);
            let way = normalize(add(out, scale3(dir, ahead)));
            let root = add(at(s), scale3(side, to * 0.80 * w * tilt.cos()));
            let root = add(root, [0.0, 0.80 * h * tilt.sin(), 0.0]);
            // The upper ones are the thickest
            let long = w * rng.range(shape.spine[0], shape.spine[1]) + 0.012;
            let thick = lerp(0.15, 0.24, up) * w + 0.0015;
            let ring = |t: f32, r: f32| Ring {
                at: add(root, scale3(way, long * t)),
                r: [r * thick, r * thick],
                along: t,
                bones: hold,
            };
            let rings = [
                ring(0.0, 0.9),
                ring(0.55, 1.0),
                ring(0.93, 0.6),
                ring(1.0, 0.08),
            ];
            organ(m, &rings, 4, PART_SPINE, s, dir);
        }
    }
}

pub fn brittle_star_mesh(shape: &Shape, seed: u64) -> ProcMesh {
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    disk(&mut m, shape);
    for i in 0..ARMS {
        arm(&mut m, shape, i, &mut rng);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brittle_star_mesh_is_sound() {
        for shape in [&OPHIOCOMA, &OPHIOLEPIS] {
            let m = brittle_star_mesh(shape, 1);
            m.validate().unwrap();
            assert!(m.vertex_count() < 70_000, "{}", m.vertex_count());
            for c in &m.colors {
                let bone = |v: f32| (v * 255.0).round() as usize;
                assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
                assert!((0.0..=0.501).contains(&c[2]));
            }
        }
    }
}
