//! One polyp of a soft coral with eight feathered arms, for the heads of [`crate::mat_coral`]. The
//! species differ in their [`PolypShape`].
//!
//! Vertex channels, in millimetres with the mouth towards +Y: `uv` = (part, place along it 0..1).
//! Body and disc lie where they are drawn. A tentacle is bent by the shader, so its vertices hold
//! (sideways, along, up) from the middle of the tentacle at `uv.y`, and `uv2` = (angle of the
//! tentacle / turn, place along the pinnule 0..1).
//!
//! Counts, sizes and proportions that can be compared with a living one have a name. The numbers left in
//! the formulas draw its curves and set how much one part differs from the next, all by eye.

use std::f32::consts::TAU;

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::mat_coral::frame;
use crate::proc_mesh::{add, normalize, scale3, smoothstep, ProcMesh};

pub const PART_BODY: f32 = 0.0;
pub const PART_DISC: f32 = 1.0;
pub const PART_TENTACLE: f32 = 2.0;
pub const PART_PINNULE: f32 = 3.0;

/// Sizes of a full-grown polyp (mm).
pub struct PolypShape {
    /// Height of the mouth above the crown or crust, and length of a tentacle. The shader of the
    /// species has them too (`BODY_MM`, `TENTACLE_MM`).
    pub body: f32,
    pub tentacle: f32,
    /// Radius of the disc, whose width the body follows.
    pub disc: f32,
    /// Width of the tentacles relative to those of *Xenia*.
    pub stem: f32,
    /// Longest pinnules, and how thick they are at the root.
    pub pinnule: f32,
    pub pinnule_r: f32,
    /// The tentacles are strings, about as thick from root to tip.
    pub strings: bool,
    /// Pinnules a side in the outer row and in the one above it (0 = none), seen close by.
    pub rows: [usize; 2],
}

/// *Xenia umbellata*. After *Xenia* type material (polyp bodies 3 to 10 mm, tentacles 4 to 11 mm
/// with three or four rows of pinnules a side, 20 to 33 in the outermost, up to 0.8 mm long and
/// 0.25 mm wide) and the 4 to 5 mm tentacles filmed by Samson et al. 2019. Bodies are drawn at the
/// long end of that, so that what shows of them below the open crown is as long as the arms, as on
/// living colonies. A film of a living colony
/// shows bodies about a sixth as wide as the open cup. Two rows of pinnules a side are drawn, the
/// outer one of 17.
pub const XENIA: PolypShape = PolypShape {
    body: 11.0,
    tentacle: 6.5,
    disc: 0.90,
    stem: 1.0,
    pinnule: 1.0,
    pinnule_r: 0.17,
    strings: false,
    rows: [17, 10],
};

/// *Briareum violaceum* wide open: hardly a stalk, and tentacles like long strings, whose pinnules
/// are too small to draw (Samimi-Namin & van Ofwegen 2016: "very small"). No sizes are published;
/// these are read from photographs and a film of living colonies, in which an arm is 20 to 30 times
/// as long as it is wide and the mouth about twice as wide as an arm. The shader draws them in when it closes.
pub const BRIAREUM: PolypShape = PolypShape {
    body: 3.4,
    tentacle: 15.0,
    disc: 0.70,
    stem: 0.62,
    pinnule: 0.0,
    pinnule_r: 0.0,
    strings: true,
    rows: [0, 0],
};

/// Eight arms, as all soft corals have.
const ARMS: i32 = 8;
/// Radius of the disc, where the body is one unit wide.
const DISC_R: f32 = 1.12;
/// Half the width of the stem of a tentacle at the root and what is left at the tip (mm; by eye): of a string,
/// and of the tapering kind. A string loses a little on its way.
const STRING_MM: f32 = 0.40;
const STRING_TIP_MM: f32 = 0.02;
const STRING_TAPER: f32 = 0.08;
const STEM_MM: f32 = 0.36;
const STEM_TIP_MM: f32 = 0.05;

/// One polyp. `detail`: 2 = tentacles with round pinnules, 1 = flat pinnules, 0 = ribbons, for a
/// view from afar.
pub fn polyp_mesh(shape: &PolypShape, detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [4, 7, 12][detail];
    let (body, wide) = (shape.body, shape.disc / DISC_R);
    let ring = |m: &mut ProcMesh, r: f32, y: f32, slope: f32, part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        for i in 0..sides {
            let turn = i as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let n = normalize([cos * (1.0 - slope.abs()), slope, sin * (1.0 - slope.abs())]);
            let r = r * wide;
            m.push_vertex([r * cos, y, r * sin], n, [part, s], [turn, 0.0], [1.0; 4]);
        }
        base
    };
    // Radii below are in units of the body, of which the disc has `DISC_R`; heights in millimetres.
    // Body: a slender tube, with rings where the current bends it, that widens below the
    // tentacles, then the disc around the mouth
    let tube: &[(f32, f32)] = if detail > 0 {
        &[(0.74, 0.20), (0.66, 0.45), (0.72, 0.72)]
    } else {
        &[(0.68, 0.5)]
    };
    let mut rows = vec![ring(&mut m, 0.85, -0.6, 0.0, PART_BODY, 0.0)];
    for &(r, s) in tube {
        rows.push(ring(&mut m, r, s * body, 0.0, PART_BODY, s));
    }
    rows.push(ring(&mut m, 1.18, body - 0.25, -0.35, PART_BODY, 1.0));
    rows.push(ring(&mut m, DISC_R, body, 0.7, PART_DISC, 0.0));
    if detail > 0 {
        rows.push(ring(&mut m, 0.40, body + 0.16, 0.9, PART_DISC, 0.6));
    }
    for w in rows.windows(2) {
        for i in 0..sides as u32 {
            let j = (i + 1) % sides as u32;
            m.push_tri_oriented(w[0] + i, w[1] + i, w[1] + j);
            m.push_tri_oriented(w[0] + i, w[1] + j, w[0] + j);
        }
    }
    let up = [0.0, 1.0, 0.0];
    let mouth = [0.0, body + 0.05, 0.0];
    let mouth = m.push_vertex(mouth, up, [PART_DISC, 1.0], [0.0; 2], [1.0; 4]);
    let last = rows[rows.len() - 1];
    for i in 0..sides as u32 {
        m.push_tri_oriented(last + i, last + (i + 1) % sides as u32, mouth);
    }

    for t in 0..ARMS {
        tentacle(&mut m, shape, detail, t);
    }
    m
}

/// Half the width of a tentacle's stem at `s` (mm).
fn stem(shape: &PolypShape, s: f32) -> f32 {
    shape.stem
        * if shape.strings {
            // Blunt at the end
            STRING_MM * (1.0 - STRING_TAPER * s) * (1.0 - s.powi(24)).sqrt() + STRING_TIP_MM
        } else {
            STEM_MM * (1.0 - s).powf(0.55) + STEM_TIP_MM
        }
}

fn tentacle(m: &mut ProcMesh, shape: &PolypShape, detail: usize, t: i32) {
    let stem = |s: f32| stem(shape, s);
    let turn = t as f32 / ARMS as f32;
    if detail == 0 {
        // A leaf as wide as the pinnules reach, bent down at the edges
        let base = m.vertex_count() as u32;
        let along = if shape.strings { 5 } else { 3 };
        for i in 0..=along {
            let s = i as f32 / along as f32;
            let w = if shape.strings {
                1.2 * stem(s)
            } else {
                0.84 * shape.pinnule
                    * (1.0 - smoothstep(0.55, 1.0, s))
                    * (0.45 + 0.55 * smoothstep(0.0, 0.3, s))
            };
            for x in [-1.0_f32, 1.0] {
                let n = normalize([0.35 * x, 0.0, 1.0]);
                m.push_vertex(
                    [x * (w + 0.04), 0.0, -0.1],
                    n,
                    [PART_TENTACLE, s],
                    [turn, 0.4],
                    [1.0; 4],
                );
            }
        }
        for i in 0..along {
            let q = base + 2 * i;
            m.push_tri_oriented(q, q + 1, q + 3);
            m.push_tri_oriented(q, q + 3, q + 2);
        }
        return;
    }
    // Sides and rings of the stem
    let (around, along) = match (shape.strings, detail) {
        (false, 1) => (3, 5),
        (false, _) => (6, 9),
        (true, 1) => (3, 12),
        (true, _) => (6, 24),
    };
    let base = m.vertex_count() as u32;
    for i in 0..=along {
        let s = i as f32 / along as f32;
        // Rings of a string lie closer where it bends, at the root, and at its round tip
        let s = if shape.strings {
            s - 0.10 * (TAU * s).sin()
        } else {
            s
        };
        for k in 0..around {
            let (sin, cos) = (TAU * k as f32 / around as f32).sin_cos();
            let r = stem(s);
            m.push_vertex(
                [r * cos, 0.0, 0.8 * r * sin],
                normalize([cos, 0.0, sin]),
                [PART_TENTACLE, s],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    let faces = |m: &mut ProcMesh, a: u32, b: u32, n: u32| {
        // The place along a tentacle is not in its positions: wind by hand (drawn from both sides)
        for k in 0..n {
            let k1 = (k + 1) % n;
            m.indices
                .extend([a + k, b + k, b + k1, a + k, b + k1, a + k1]);
        }
    };
    for i in 0..along as u32 {
        let n = around as u32;
        faces(m, base + i * n, base + (i + 1) * n, n);
    }

    // Pinnules: an outer row and an inner one that stands up more, on both sides. How many, how far they
    // stand up (rad), and their length against the longest
    let [outer, inner] = shape.rows;
    let rows = if detail == 1 {
        [(outer * 3 / 4 + 1, 0.10, 1.0), (0, 0.0, 0.0)]
    } else {
        [(outer, -0.05, 1.0), (inner, 0.75, 0.72)]
    };
    for (row, &(count, rise, size)) in rows.iter().enumerate() {
        for i in 0..count {
            for side in [-1.0_f32, 1.0] {
                let r =
                    |k: i32| hash_f32(hash3(i as i32 * 2 + (side > 0.0) as i32, t, k, row as u32));
                let s = 0.07 + 0.90 * (i as f32 + 0.5 + 0.3 * (r(1) - 0.5)) / count as f32;
                // Longest in the middle of the tentacle
                let long = shape.pinnule
                    * size
                    * (0.55 + 0.45 * smoothstep(0.0, 0.3, s))
                    * (1.0 - 0.60 * smoothstep(0.6, 1.0, s))
                    * (0.85 + 0.3 * r(2));
                let rise = rise + 0.25 * (r(3) - 0.5);
                let dir = normalize([side * rise.cos(), 0.42 + 0.2 * (r(4) - 0.5), rise.sin()]);
                let root = [
                    0.7 * side * stem(s) * rise.cos(),
                    0.0,
                    0.6 * stem(s) * rise.sin(),
                ];
                pinnule(m, detail, root, dir, long, shape.pinnule_r, s, turn);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn pinnule(
    m: &mut ProcMesh,
    detail: usize,
    root: [f32; 3],
    dir: [f32; 3],
    long: f32,
    thick: f32,
    s: f32,
    turn: f32,
) {
    let (u, v) = frame(dir);
    let sides = if detail == 2 { 3 } else { 2 };
    let base = m.vertex_count() as u32;
    // Blunt fingers: place along them, and radius
    let rows: [(f32, f32); 2] = if detail == 2 {
        [(0.0, thick), (1.0, 0.6 * thick)]
    } else {
        [(0.0, 1.15 * thick), (1.0, 0.7 * thick)]
    };
    for (l, w) in rows {
        let c = add(root, scale3(dir, l * long));
        for k in 0..sides {
            let (sin, cos) = (TAU * k as f32 / sides as f32).sin_cos();
            let out = if detail == 2 {
                add(scale3(u, cos), scale3(v, sin))
            } else {
                // Flat, in the plane of the tentacle
                [0.0, cos, 0.0]
            };
            let n = if detail == 2 { out } else { [0.0, 0.0, 1.0] };
            m.push_vertex(
                add(c, scale3(out, w)),
                n,
                [PART_PINNULE, s],
                [turn, l],
                [1.0; 4],
            );
        }
    }
    for i in 0..rows.len() as u32 - 1 {
        let (a, b) = (base + i * sides, base + (i + 1) * sides);
        for k in 0..if sides == 2 { 1 } else { sides } {
            let k1 = (k + 1) % sides;
            m.indices
                .extend([a + k, b + k, b + k1, a + k, b + k1, a + k1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyps_have_eight_feathered_tentacles_and_the_far_one_is_light() {
        let each = [(0, 120), (1, 800), (2, 4000)];
        for (shape, (detail, most)) in [XENIA, BRIAREUM].iter().flat_map(|s| each.map(|e| (s, e))) {
            let m = polyp_mesh(shape, detail);
            m.validate().unwrap();
            let tris = m.indices.len() / 3;
            assert!(tris < most, "{tris}");
            let mut turns: Vec<i32> = (0..m.vertex_count())
                .filter(|&i| m.uvs[i][0] == PART_TENTACLE)
                .map(|i| (m.uv2s[i][0] * 8.0).round() as i32)
                .collect();
            turns.dedup();
            assert_eq!(turns.len(), 8);
        }
    }
}
