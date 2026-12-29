//! One polyp of a zoanthid ("button polyp"): a fleshy column that widens to a flat disc, fringed by
//! two rows of short, blunt tentacles, for the heads of [`crate::mat_coral`].
//!
//! Vertex channels, in millimetres with the mouth towards +Y: `uv` = (part as in [`crate::polyp`],
//! place along it 0..1), `uv2` = (angle / turn, row of a tentacle: 0 = outer, 1 = inner). The shader
//! opens and closes the polyp and works out where the column and disc lie from `uv` and `uv2`; they
//! are drawn here wide open. The vertices of a tentacle hold its cross-section (sideways, 0, up).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::polyp::{PART_BODY, PART_DISC, PART_TENTACLE};
use crate::proc_mesh::{lerp, normalize, smoothstep, ProcMesh};

/// Sizes of a full-grown polyp (mm). The shader has the first three too (`BODY_MM`, `DISC_MM`,
/// `TENTACLE_MM`).
pub struct ZoanthidShape {
    pub body: f32,
    /// Radius of the disc.
    pub disc: f32,
    pub tentacle: f32,
    /// Radius of a tentacle at its root.
    pub tentacle_r: f32,
    /// Tentacles in each of the two rows.
    pub each_row: usize,
}

/// *Zoanthus sansibaricus*: 40 to 58 tentacles, polyps 3 to 12 mm wide and up to 20 mm high (Reimer
/// & Hickman 2009). The proportions of disc and tentacles are read from photographs; in good light the columns are short.
pub const ZOANTHUS: ZoanthidShape = ZoanthidShape {
    body: 7.5,
    disc: 4.2,
    tentacle: 2.7,
    tentacle_r: 0.36,
    each_row: 26,
};

/// Radius of the column (mm), and from where along it it widens to the disc (by eye).
const COLUMN_MM: f32 = 2.3;
const WIDENS: f32 = 0.55;
/// Part of its length by which its foot is sunk into the mat.
const SUNK: f32 = 0.04;

/// One polyp. `detail`: 2 = seen close by, 1 = thin tentacles, 0 = flat ones, for a view from afar.
pub fn zoanthid_mesh(shape: &ZoanthidShape, detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [10, 20, 52][detail];
    let mut ring = |r: f32, y: f32, n: [f32; 2], part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        // The seam has two vertices, for the angle
        for i in 0..=sides {
            let turn = i as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let n = normalize([cos * n[0], n[1], sin * n[0]]);
            m.push_vertex([r * cos, y, r * sin], n, [part, s], [turn, 0.0], [1.0; 4]);
        }
        base
    };
    let mut strips = Vec::new();
    let up = [4, 8, 16][detail];
    let column: Vec<u32> = (0..=up)
        .map(|i| {
            let s = i as f32 / up as f32;
            let r = lerp(COLUMN_MM, shape.disc, smoothstep(WIDENS, 1.0, s));
            ring(
                r,
                shape.body * ((1.0 + SUNK) * s - SUNK),
                [1.0, 0.0],
                PART_BODY,
                s,
            )
        })
        .collect();
    strips.extend(column.windows(2).map(|w| (w[0], w[1])));
    // Rings of the disc from the rim (0) to the mouth (1), closer together around the mouth
    let across: &[f32] = match detail {
        0 => &[0.0, 0.7, 0.999],
        1 => &[0.0, 0.3, 0.6, 0.85, 0.999],
        _ => &[
            0.0, 0.1, 0.25, 0.4, 0.55, 0.7, 0.8, 0.86, 0.91, 0.95, 0.98, 0.999,
        ],
    };
    let disc: Vec<u32> = across
        .iter()
        .map(|&s| ring(shape.disc * (1.0 - s), shape.body, [0.0, 1.0], PART_DISC, s))
        .collect();
    strips.extend(disc.windows(2).map(|w| (w[0], w[1])));
    for (a, b) in strips {
        for i in 0..sides as u32 {
            m.indices
                .extend([a + i, b + i, b + i + 1, a + i, b + i + 1, a + i + 1]);
        }
    }
    for row in 0..2 {
        for t in 0..shape.each_row {
            // The rows stand gap over gap
            let turn = (t as f32 + 0.5 * row as f32) / shape.each_row as f32;
            tentacle(&mut m, shape, detail, turn, row as f32);
        }
    }
    m
}

fn tentacle(m: &mut ProcMesh, shape: &ZoanthidShape, detail: usize, turn: f32, row: f32) {
    // Along the tentacle, a little thicker beyond the middle, and round at the end
    let (around, along, cap) = [(2, 2, 0), (4, 4, 1), (7, 7, 3)][detail];
    let round = shape.tentacle_r / shape.tentacle;
    let mut rings: Vec<(f32, f32)> = (0..=along)
        .map(|i| {
            let s = i as f32 / along as f32 * (1.0 - round);
            // It bulges by a sixth
            (s, shape.tentacle_r * (0.88 + 0.16 * (PI * s).sin()))
        })
        .collect();
    let last = rings[along].1;
    rings.extend((1..=cap).map(|i| {
        // The last ring stops a little before the tip, so that it is not a point
        let a = i as f32 / (cap as f32 + 0.15) * FRAC_PI_2;
        (1.0 - round + round * a.sin(), last * a.cos())
    }));
    let base = m.vertex_count() as u32;
    for &(s, r) in &rings {
        for k in 0..around {
            let (sin, cos) = (TAU * k as f32 / around as f32).sin_cos();
            // A flat one looks up
            let n = if detail == 0 {
                [0.3 * cos, 0.0, 1.0]
            } else {
                [cos, 0.0, sin]
            };
            let at = [r * cos, 0.0, r * sin];
            m.push_vertex(at, normalize(n), [PART_TENTACLE, s], [turn, row], [1.0; 4]);
        }
    }
    let n = around as u32;
    for i in 0..rings.len() as u32 - 1 {
        let (a, b) = (base + i * n, base + (i + 1) * n);
        for k in 0..if n == 2 { 1 } else { n } {
            let k1 = (k + 1) % n;
            m.indices
                .extend([a + k, b + k, b + k1, a + k, b + k1, a + k1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_polyp_has_two_rows_of_tentacles_and_the_far_one_is_light() {
        for (detail, most) in [(0, 420), (1, 2600), (2, 10_500)] {
            let m = zoanthid_mesh(&ZOANTHUS, detail);
            m.validate().unwrap();
            let tris = m.indices.len() / 3;
            assert!(tris < most, "{tris}");
            let mut turns: Vec<i32> = (0..m.vertex_count())
                .filter(|&i| m.uvs[i][0] == PART_TENTACLE)
                .map(|i| (m.uv2s[i][0] * 104.0).round() as i32)
                .collect();
            turns.sort();
            turns.dedup();
            // As many as the species has, no two in one place
            assert!((40..=58).contains(&turns.len()) && turns.len() == 52);
        }
    }
}
