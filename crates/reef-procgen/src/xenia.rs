//! One polyp of the pulsing soft coral *Xenia umbellata*, for the heads of
//! [`crate::mat_coral`].
//!
//! Sizes follow *Xenia* type material (polyp bodies 3 to 10 mm, tentacles 4 to 11 mm with three or
//! four rows of pinnules a side, 20 to 33 in the outermost, up to 0.8 mm long and 0.25 mm wide) and
//! the 4 to 5 mm tentacles filmed by Samson et al. 2019. Bodies are drawn at the long end of that,
//! so that what shows of them below the open crown is as long as the arms, as on living colonies.
//! Two rows of pinnules a side are drawn, the outer one of 17.
//!
//! Vertex channels, in millimetres with the mouth towards +Y: `uv` = (part, place along it 0..1).
//! Body and disc lie where they are drawn. A tentacle is bent by the shader, so its vertices hold
//! (sideways, along, up) from the middle of the tentacle at `uv.y`, and `uv2` = (angle of the
//! tentacle / turn, place along the pinnule 0..1).

use std::f32::consts::TAU;

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::mat_coral::frame;
use crate::proc_mesh::{add, normalize, scale3, smoothstep, ProcMesh};

pub const PART_BODY: f32 = 0.0;
pub const PART_DISC: f32 = 1.0;
pub const PART_TENTACLE: f32 = 2.0;
pub const PART_PINNULE: f32 = 3.0;

/// Height of the mouth above the crown, and length of a tentacle (mm). `xenia.gdshader` has them
/// too.
pub const BODY_MM: f32 = 11.0;
pub const TENTACLE_MM: f32 = 6.0;

/// One polyp. `detail`: 2 = tentacles with round pinnules, 1 = flat pinnules, 0 = ribbons, for a
/// view from afar.
pub fn polyp_mesh(detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [4, 7, 12][detail];
    let ring = |m: &mut ProcMesh, r: f32, y: f32, slope: f32, part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        for i in 0..sides {
            let turn = i as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let n = normalize([cos * (1.0 - slope.abs()), slope, sin * (1.0 - slope.abs())]);
            m.push_vertex([r * cos, y, r * sin], n, [part, s], [turn, 0.0], [1.0; 4]);
        }
        base
    };
    // Body: a slender tube, with rings where the current bends it, that widens below the
    // tentacles, then the disc around the mouth
    let tube: &[(f32, f32)] = if detail > 0 {
        &[(0.74, 0.20), (0.66, 0.45), (0.72, 0.72)]
    } else {
        &[(0.68, 0.5)]
    };
    let mut rows = vec![ring(&mut m, 0.85, -0.6, 0.0, PART_BODY, 0.0)];
    for &(r, s) in tube {
        rows.push(ring(&mut m, r, s * BODY_MM, 0.0, PART_BODY, s));
    }
    rows.push(ring(&mut m, 1.18, BODY_MM - 0.25, -0.35, PART_BODY, 1.0));
    rows.push(ring(&mut m, 1.12, BODY_MM, 0.7, PART_DISC, 0.0));
    if detail > 0 {
        rows.push(ring(&mut m, 0.40, BODY_MM + 0.16, 0.9, PART_DISC, 0.6));
    }
    for w in rows.windows(2) {
        for i in 0..sides as u32 {
            let j = (i + 1) % sides as u32;
            m.push_tri_oriented(w[0] + i, w[1] + i, w[1] + j);
            m.push_tri_oriented(w[0] + i, w[1] + j, w[0] + j);
        }
    }
    let up = [0.0, 1.0, 0.0];
    let mouth = [0.0, BODY_MM + 0.05, 0.0];
    let mouth = m.push_vertex(mouth, up, [PART_DISC, 1.0], [0.0; 2], [1.0; 4]);
    let last = rows[rows.len() - 1];
    for i in 0..sides as u32 {
        m.push_tri_oriented(last + i, last + (i + 1) % sides as u32, mouth);
    }

    for t in 0..8 {
        tentacle(&mut m, detail, t);
    }
    m
}

/// Half the width of a tentacle's stem at `s` (mm).
fn stem(s: f32) -> f32 {
    0.36 * (1.0 - s).powf(0.55) + 0.05
}

fn tentacle(m: &mut ProcMesh, detail: usize, t: i32) {
    let turn = t as f32 / 8.0;
    if detail == 0 {
        // A leaf as wide as the pinnules reach, bent down at the edges
        let base = m.vertex_count() as u32;
        for i in 0..=3 {
            let s = i as f32 / 3.0;
            let w =
                0.80 * (1.0 - smoothstep(0.55, 1.0, s)) * (0.45 + 0.55 * smoothstep(0.0, 0.3, s));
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
        for i in 0..3 {
            let q = base + 2 * i;
            m.push_tri_oriented(q, q + 1, q + 3);
            m.push_tri_oriented(q, q + 3, q + 2);
        }
        return;
    }
    let (around, along) = [(3, 5), (6, 9)][detail - 1];
    let base = m.vertex_count() as u32;
    for i in 0..=along {
        let s = i as f32 / along as f32;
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

    // Pinnules: an outer row and an inner one that stands up more, on both sides
    let rows: &[(usize, f32, f32)] = [
        &[(13, 0.10, 1.0)][..],
        &[(17, -0.05, 1.0), (10, 0.75, 0.72)][..],
    ][detail - 1];
    for (row, &(count, rise, size)) in rows.iter().enumerate() {
        for i in 0..count {
            for side in [-1.0_f32, 1.0] {
                let r =
                    |k: i32| hash_f32(hash3(i as i32 * 2 + (side > 0.0) as i32, t, k, row as u32));
                let s = 0.07 + 0.90 * (i as f32 + 0.5 + 0.3 * (r(1) - 0.5)) / count as f32;
                // Longest in the middle of the tentacle
                let long = 0.95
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
                pinnule(m, detail, root, dir, long, s, turn);
            }
        }
    }
}

fn pinnule(
    m: &mut ProcMesh,
    detail: usize,
    root: [f32; 3],
    dir: [f32; 3],
    long: f32,
    s: f32,
    turn: f32,
) {
    let (u, v) = frame(dir);
    let sides = if detail == 2 { 3 } else { 2 };
    let base = m.vertex_count() as u32;
    // Blunt fingers
    let rows: &[(f32, f32)] = if detail == 2 {
        &[(0.0, 0.13), (1.0, 0.08)]
    } else {
        &[(0.0, 0.15), (1.0, 0.09)]
    };
    for &(l, w) in rows {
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
        for (detail, most) in [(0, 80), (1, 800), (2, 4000)] {
            let m = polyp_mesh(detail);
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
