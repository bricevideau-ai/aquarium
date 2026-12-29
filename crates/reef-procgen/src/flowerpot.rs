//! One polyp of the flowerpot coral *Goniopora*: a long bare stalk that carries a disc with a cone around
//! the mouth and 24 blunt tentacles, in two rows of twelve.
//!
//! The shader (`goniopora.gdshader`) has the way of the stalk and the arc of the tentacles, since both
//! move. Vertex channels, in millimetres with the mouth towards +Y: `uv` = (part, place along it 0..1),
//! `uv2` = (turn 0..1, row of the tentacle 0 or 1). Parts:
//! - [`STALK`] and [`DISC`]: the position is (sideways, height over the end of the stalk, sideways);
//! - [`TENTACLE`]: (sideways, along, up) from its middle line at `uv.y`.

use std::f32::consts::{PI, TAU};

use crate::proc_mesh::{lerp, normalize, smoothstep, ProcMesh};

pub const STALK: f32 = 0.0;
pub const DISC: f32 = 1.0;
pub const TENTACLE: f32 = 2.0;

/// Radius of the disc and length of a tentacle (mm), as the shader has them. Calices are 3 to 5 mm wide;
/// the open flowers of a red one in a tank are 10 to 14 mm across (by eye).
pub const DISC_MM: f32 = 1.7;
pub const TENTACLE_MM: f32 = 6.4;
const TENTACLES: usize = 24;
/// Radius of the stalk, how much more at its foot (mm), and from where along it it widens to the disc (by eye).
const STALK_MM: f32 = 1.05;
const STALK_FOOT_MM: f32 = 0.5;
const WIDENS: f32 = 0.86;
/// Power that brings the rings of the stalk closer together there.
const RINGS: f32 = 1.3;
/// Radius of a tentacle at the root and before the end, and how much its end swells (mm; by eye).
const TENTACLE_R_MM: [f32; 2] = [0.52, 0.36];
const SWELLS_MM: f32 = 0.08;
/// Where along a tentacle its round end begins, and the rest of the way.
const END: f32 = 0.94;
const END_LONG: f32 = 0.06;

/// Radius of the stalk at `s` of its length (mm).
fn stalk_r(s: f32) -> f32 {
    let foot = STALK_FOOT_MM * (1.0 - s).powi(8);
    STALK_MM + foot + (DISC_MM - STALK_MM) * smoothstep(WIDENS, 1.0, s)
}

/// One polyp. `detail`: 2 = seen close by, 0 = from afar, where every tentacle is a blade.
pub fn flowerpot_polyp_mesh(detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let (sides, along) = [(4, 6), (6, 10), (12, 20)][detail];
    let mut rows: Vec<u32> = Vec::new();
    let mut ring = |m: &mut ProcMesh, r: f32, y: f32, tilt: f32, part: f32, s: f32| {
        rows.push(m.vertex_count() as u32);
        for i in 0..sides {
            let turn = i as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let n = normalize([cos, tilt, sin]);
            m.push_vertex([r * cos, y, r * sin], n, [part, s], [turn, 0.0], [1.0; 4]);
        }
    };
    for i in 0..=along {
        // Closer together where it widens into the flower
        let s = 1.0 - (1.0 - i as f32 / along as f32).powf(RINGS);
        ring(&mut m, stalk_r(s), 0.0, 0.0, STALK, s);
    }
    // The disc, then the cone that the mouth sits on: radius (1 = that of the disc), height (mm) and tilt of the
    // skin, drawn by eye
    let cone: &[(f32, f32, f32)] = match detail {
        0 => &[(0.98, 0.10, 2.0)],
        _ => &[
            (0.98, 0.10, 2.0),
            (0.62, 0.16, 2.5),
            (0.44, 0.75, 1.0),
            (0.22, 1.15, 2.0),
        ],
    };
    for &(r, y, tilt) in cone {
        ring(&mut m, r * DISC_MM, y, tilt, DISC, 1.0 - r);
    }
    for w in rows.windows(2) {
        for i in 0..sides as u32 {
            let j = (i + 1) % sides as u32;
            m.indices.extend([w[0] + i, w[1] + i, w[1] + j]);
            m.indices.extend([w[0] + i, w[1] + j, w[0] + j]);
        }
    }
    let top = [0.0, if detail == 0 { 0.7 } else { 1.05 }, 0.0];
    let mouth = m.push_vertex(top, [0.0, 1.0, 0.0], [DISC, 1.0], [0.0; 2], [1.0; 4]);
    let last = rows[rows.len() - 1];
    for i in 0..sides as u32 {
        m.indices
            .extend([last + i, mouth, last + (i + 1) % sides as u32]);
    }
    for k in 0..TENTACLES {
        tentacle(&mut m, detail, k);
    }
    m
}

fn tentacle(m: &mut ProcMesh, detail: usize, k: usize) {
    let root = [(k as f32 + 0.5) / TENTACLES as f32, (k % 2) as f32];
    // Tapers a little to a blunt, slightly swollen end
    let r = |s: f32| {
        lerp(TENTACLE_R_MM[0], TENTACLE_R_MM[1], s) + SWELLS_MM * smoothstep(0.75, 0.93, s)
    };
    let base = m.vertex_count() as u32;
    if detail == 0 {
        // A blade, a little wider than the round one it stands for
        for s in [0.0, 0.55, 1.0] {
            for side in [-1.0, 1.0] {
                let at = [side * 1.25 * r(s), 0.0, 0.0];
                m.push_vertex(at, [0.0, 0.0, 1.0], [TENTACLE, s], root, [1.0; 4]);
            }
        }
        for i in [0, 2] {
            let v = base + i;
            m.indices.extend([v, v + 1, v + 3, v, v + 3, v + 2]);
        }
        return;
    }
    let (around, steps) = [(0, 0), (3, 3), (6, 8)][detail];
    // The end is a half ball
    let line: Vec<(f32, f32, f32)> = (0..=steps)
        .map(|i| i as f32 / steps as f32 * END)
        .map(|s| (s, r(s), 0.0))
        .chain((1..detail).map(|i| {
            let a = 0.5 * PI * i as f32 / detail as f32;
            (END + END_LONG * a.sin(), r(END) * a.cos(), a.tan())
        }))
        .collect();
    for &(s, r, tilt) in &line {
        for i in 0..around {
            let (sin, cos) = (TAU * i as f32 / around as f32).sin_cos();
            let n = normalize([cos, tilt, sin]);
            m.push_vertex([r * cos, 0.0, r * sin], n, [TENTACLE, s], root, [1.0; 4]);
        }
    }
    let end = m.push_vertex([0.0; 3], [0.0, 1.0, 0.0], [TENTACLE, 1.0], root, [1.0; 4]);
    for i in 0..line.len() as u32 {
        for a in 0..around as u32 {
            let b = (a + 1) % around as u32;
            let q = |i: u32, a: u32| base + i * around as u32 + a;
            if i + 1 == line.len() as u32 {
                m.indices.extend([q(i, a), end, q(i, b)]);
            } else {
                m.indices.extend([q(i, a), q(i + 1, a), q(i + 1, b)]);
                m.indices.extend([q(i, a), q(i + 1, b), q(i, b)]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_24_tentacles_and_few_triangles_from_afar() {
        for (detail, most) in [(0, 160), (1, 900), (2, 3_500)] {
            let m = flowerpot_polyp_mesh(detail);
            m.validate().unwrap();
            assert!(m.indices.len() / 3 < most, "{}", m.indices.len() / 3);
            let mut roots: Vec<u32> = (0..m.vertex_count())
                .filter(|&i| m.uvs[i][0] == TENTACLE)
                .map(|i| m.uv2s[i][0].to_bits())
                .collect();
            roots.sort();
            roots.dedup();
            assert_eq!(roots.len(), TENTACLES);
        }
    }
}
