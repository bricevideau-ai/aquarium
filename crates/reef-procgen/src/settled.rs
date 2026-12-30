//! Bodies of the animals that stay where they settle (`reef_core::settled`): the bubble-tip anemone, the
//! boring giant clam and the feather duster worm.
//!
//! Each stands on the origin with +Y away from the rock and is 1 wide (the clam: 1 long, along X). The
//! shaders of the same names bend and move them; the vertex channels say what a vertex belongs to:
//! `uv` = (part, place along it 0..1), `uv2` as told at each part. The proportions are by eye, after
//! photographs, where no source is named; see `docs/sources/anemone-clam-worm.md`.

use std::f32::consts::{PI, TAU};

use crate::proc_mesh::{
    dot, grid_indices, grid_normals, lerp, profile, scale3, smoothstep, ProcMesh, GOLDEN_SHARE,
};

/// How finely a body is made: for a look from close by, or from across the tank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Coarse,
    Fine,
}

impl Detail {
    fn pick<T>(self, coarse: T, fine: T) -> T {
        match self {
            Self::Coarse => coarse,
            Self::Fine => fine,
        }
    }
}

/// A round organ that the shader lays along a line of its own: positions are (cos, 0, sin) round the line and
/// `uv.y` runs from the root (0) to the end (1); the shader knows how thick it is there.
fn sleeve(m: &mut ProcMesh, part: f32, root: [f32; 2], rows: usize, sides: usize) {
    let base = m.vertex_count() as u32;
    for j in 0..=rows {
        for k in 0..sides {
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            m.push_vertex(
                [c, 0.0, s],
                [c, 0.0, s],
                [part, j as f32 / rows as f32],
                root,
                [1.0; 4],
            );
        }
    }
    let n = sides as u32;
    for j in 0..rows as u32 {
        for k in 0..n {
            let q = |j: u32, k: u32| base + j * n + k % n;
            m.indices.extend([
                q(j, k),
                q(j + 1, k),
                q(j + 1, k + 1),
                q(j, k),
                q(j + 1, k + 1),
                q(j, k + 1),
            ]);
        }
    }
}

/// Parts of the anemone. The column with the disc on top: `uv2.x` = turn. A tentacle: `uv2` = (turn, ring
/// 0 = innermost .. 1), see [`sleeve`].
pub const COLUMN: f32 = 0.0;
pub const TENTACLE: f32 = 1.0;

/// Tentacles in each ring, from the mouth out.
const ANEMONE_RINGS: [usize; 7] = [8, 14, 20, 28, 36, 44, 50];

/// *Entacmaea quadricolor*: a smooth column that widens to a flat disc, set with stout tentacles that swell
/// into a bulb below the tip.
pub fn anemone_mesh(detail: Detail) -> ProcMesh {
    /// (radius, height) from the foot over the rim to the mouth.
    const OUTLINE: [[f32; 2]; 12] = [
        [0.215, -0.03],
        [0.200, 0.01],
        [0.165, 0.05],
        [0.160, 0.09],
        [0.195, 0.135],
        [0.245, 0.165],
        [0.262, 0.182],
        [0.245, 0.190],
        [0.170, 0.180],
        [0.080, 0.172],
        [0.030, 0.180],
        [0.004, 0.160],
    ];
    let mut m = ProcMesh::default();
    let sides = detail.pick(24, 64);
    let last = OUTLINE.len() - 1;
    for (j, [r, y]) in OUTLINE.into_iter().enumerate() {
        for i in 0..=sides {
            let turn = i as f32 / sides as f32;
            let (s, c) = (TAU * turn).sin_cos();
            m.push_vertex(
                [r * c, y, r * s],
                [0.0, 1.0, 0.0],
                [COLUMN, j as f32 / last as f32],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    seal(&mut m, 0, OUTLINE.len(), sides + 1, |p, _| {
        [p[0], 0.0, p[2]]
    });
    let (rows, around) = detail.pick((12, 6), (26, 12));
    for (k, n) in ANEMONE_RINGS.into_iter().enumerate() {
        let ring = k as f32 / (ANEMONE_RINGS.len() - 1) as f32;
        for i in 0..n {
            // No two rings in step
            let turn = (i as f32 + GOLDEN_SHARE * k as f32) / n as f32;
            let base = m.vertex_count();
            sleeve(&mut m, TENTACLE, [turn.fract(), ring], rows, around);
            // Finer towards the bubble at the end
            for uv in &mut m.uvs[base..] {
                uv[1] = 1.0 - (1.0 - uv[1]).powf(1.7);
            }
        }
    }
    m
}

/// Normals and triangles of the last `rows x cols` grid pushed from `base` on. `out` tells for a point and its
/// row which way is outside there.
fn seal(
    m: &mut ProcMesh,
    base: usize,
    rows: usize,
    cols: usize,
    out: impl Fn([f32; 3], usize) -> [f32; 3],
) {
    let normals = grid_normals(&m.positions[base..], rows, cols, false, 1.0);
    // The way round the grid decides the sign: ask in its middle
    let (r, c) = (rows / 2, cols / 2);
    let k = r * cols + c;
    let sign = dot(out(m.positions[base + k], r), normals[k]).signum();
    for (n, new) in m.normals[base..].iter_mut().zip(normals) {
        *n = scale3(new, sign);
    }
    grid_indices(m, base as u32, rows, cols, false);
}

/// Parts of the clam. Shell: `uv.y` = from the hinge (0) to the margin (1), `uv2` = (place along the
/// shell 0..1, side -1 or 1). Mantle: `uv.y` = 0 at the seam in the middle to 1 at its free edge, `uv2` the same.
/// Siphon: the short chimney that the water leaves through; `uv.y` up it, `uv2.x` = turn.
pub const SHELL: f32 = 0.0;
pub const MANTLE: f32 = 1.0;
pub const SIPHON: f32 = 2.0;

/// Shape of the clam, relative to its length, after photographs. Folds of the shell, how high the margin stands
/// over the hinge, how far the valves gape to either side, and how far the folds swing the margin.
mod clam {
    pub const FOLDS: f32 = 4.4;
    pub const HIGH: f32 = 0.52;
    pub const GAPE: f32 = 0.085;
    pub const SWING: f32 = 0.042;
    /// How deep it sits in the hole that it has bored.
    pub const SUNK: f32 = 0.38;
    /// The mantle: how wide it is on a lobe and between two, and how far a lobe fans out.
    pub const LOBE: f32 = 0.185;
    pub const NECK: f32 = 0.150;
    pub const FANS: f32 = 0.034;
    /// Slit that the water enters by: where along the shell, half its length and its width.
    pub const INLET: [f32; 3] = [0.21, 0.12, 0.018];
    /// Chimney: where along the shell, height, radius at foot and end.
    pub const OUTLET: [f32; 4] = [-0.12, 0.060, 0.034, 0.018];
}

/// The folds of the two valves mesh like the teeth of a zip: 1 where the margin swings to +Z, -1 where it swings
/// to -Z.
fn fold(x: f32) -> f32 {
    (TAU * clam::FOLDS * x).cos()
}

/// How far the shell is open at `x` (-0.5..0.5) against its middle.
fn body(x: f32) -> f32 {
    let t = (2.0 * x).abs().min(1.0);
    (1.0 - t.powi(4)).max(0.0).sqrt()
}

/// Where the seam between the two halves runs at `x`.
fn seam(x: f32) -> f32 {
    clam::SWING * fold(x) * smoothstep(0.0, 0.6, body(x))
}

/// Margin of the valve on this `side` (-1 or 1) at `x`: height over the hinge and place along Z.
fn margin(x: f32, side: f32) -> [f32; 2] {
    let b = body(x);
    let out = 0.5 + 0.5 * side * fold(x);
    [
        clam::HIGH * (0.50 + 0.50 * b) + 0.02 * out * b,
        seam(x) + side * clam::GAPE * b,
    ]
}

/// *Tridacna crocea*: two folded valves that gape upwards, and between and over them the mantle.
pub fn clam_mesh(detail: Detail) -> ProcMesh {
    let mut m = ProcMesh::default();
    let (cols, rows) = detail.pick((49, 10), (161, 44));
    for side in [-1.0_f32, 1.0] {
        // Outside from the hinge to the margin, then a little way down inside
        const INSIDE: f32 = 0.22;
        let base = m.vertex_count();
        for j in 0..rows {
            let s = j as f32 / (rows - 1) as f32 * (1.0 + INSIDE);
            let (up, inner) = (s.min(1.0), (s - 1.0).max(0.0));
            for i in 0..cols {
                let along = i as f32 / (cols - 1) as f32;
                let x = along - 0.5;
                let [h, z] = margin(x, side);
                // From the beak near the hinge the shell spreads out in a fan
                let near = up.powf(0.75);
                let bulge = 0.13 * (PI * up.powf(0.8)).sin() * (1.0 - (2.0 * x).powi(4));
                // Growth steps: thin scales, tighter towards the margin
                const STEPS: f32 = 13.0;
                let step = (up * up * STEPS).fract();
                let scale = 0.011 * step * up * (0.4 + 0.6 * (side * fold(x)).max(0.0));
                let rib = 0.8 * seam(x) * side * (up - up.powi(4));
                let thick = if inner > 0.0 { 0.014 } else { 0.0 };
                let p = [
                    x * lerp(0.35, 1.0, near) * (1.0 - 0.3 * inner),
                    h * up - 0.9 * h * inner - clam::SUNK,
                    z * near + side * (bulge + rib + scale - thick),
                ];
                m.push_vertex(p, [0.0, 1.0, 0.0], [SHELL, up], [along, side], [1.0; 4]);
            }
        }
        seal(&mut m, base, rows, cols, |_, _| [0.0, 0.0, side]);
    }
    // The mantle: one sheet from edge to edge
    let (cols, half) = detail.pick((65, 10), (201, 40));
    let base = m.vertex_count();
    let rows = 2 * half + 1;
    for j in 0..rows {
        let w = (j as f32 - half as f32) / half as f32;
        let side = if w < 0.0 { -1.0 } else { 1.0 };
        let out = w.abs();
        for i in 0..cols {
            let along = i as f32 / (cols - 1) as f32;
            // It reaches a little beyond the ends of the shell
            let x = (along - 0.5) * 1.04;
            let b = body(x * 0.96).max(0.12);
            let phase = TAU * clam::FOLDS * x;
            let lobe = (0.5 + 0.5 * side * phase.cos()).powf(0.55);
            let [h, _] = margin(x * 0.96, side);
            let middle = seam(x * 0.96);
            let wide = lerp(clam::NECK, clam::LOBE, lobe) * b.powf(0.6);
            let away = out * wide;
            // Up from the seam, nearly level over the margin, and down along the edge
            let lift = profile(
                out,
                &[
                    (0.0, -0.050),
                    (0.20, -0.012),
                    (0.45, 0.026),
                    (0.80, 0.022),
                    (0.93, 0.006),
                    (1.0, -0.018),
                ],
            );
            // Lobes arch, and frill along the edge
            let frill = smoothstep(0.7, 1.0, out);
            let wave =
                frill * (0.012 * (TAU * (23.0 * x + 0.3 * side)).sin() + 0.016 * (lobe - 0.5));
            let mut y = h - clam::SUNK + lift + wave;
            // A lobe is round: it fans out beyond its neck
            let fan = clam::FANS * side * phase.sin() * smoothstep(0.2, 1.0, out) * b;
            // The slit that it draws water through, with raised lips
            let [at, long, slit] = clam::INLET;
            let u = (x - at) / long;
            if u.abs() < 1.0 {
                let gap = slit * (1.0 - u * u).sqrt();
                let lip = (away - gap) / slit;
                y += 0.014 * (-lip * lip).exp() * (1.0 - u * u).sqrt();
                if away < gap {
                    y -= 0.07 * (1.0 - (away / gap).powi(2)).sqrt();
                }
            }
            m.push_vertex(
                [x + fan, y, middle + side * away],
                [0.0, 1.0, 0.0],
                [MANTLE, out],
                [along, side],
                [1.0; 4],
            );
        }
    }
    seal(&mut m, base, rows, cols, |_, _| [0.0, 1.0, 0.0]);
    // The chimney
    let [at, high, foot, end] = clam::OUTLET;
    let floor = clam::HIGH - clam::SUNK - 0.045;
    let middle = seam(at);
    let sides = detail.pick(10, 32);
    /// (up, radius against foot or end): outside up, over the lip and down inside.
    const WALL: [[f32; 2]; 9] = [
        [0.0, 1.0],
        [0.25, 0.80],
        [0.5, 0.66],
        [0.75, 0.58],
        [0.92, 0.56],
        [1.0, 0.52],
        [0.97, 0.44],
        [0.75, 0.38],
        [0.45, 0.30],
    ];
    let base = m.vertex_count();
    for (j, [up, r]) in WALL.into_iter().enumerate() {
        let r = r * lerp(foot, end / 0.52, up);
        for i in 0..=sides {
            let turn = i as f32 / sides as f32;
            let (s, c) = (TAU * turn).sin_cos();
            m.push_vertex(
                [
                    at - 0.02 * up + 1.25 * r * c,
                    floor + high * up,
                    middle + r * s,
                ],
                [0.0, 1.0, 0.0],
                [SIPHON, j as f32 / (WALL.len() - 1) as f32],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    seal(&mut m, base, WALL.len(), sides + 1, |p, _| {
        [p[0] - at, 0.0, p[2] - middle]
    });
    m
}

/// Parts of the worm. Tube: `uv2.x` = turn. Radiole, a ray of the crown: `uv2` = (its number along the
/// spiral of its half 0..1, which half: 0 or 1), see [`sleeve`]. Barb on a ray: positions are (sideways, along, up)
/// from the middle of the ray at `uv.y`, and colour red = how far out on the barb.
pub const TUBE: f32 = 0.0;
pub const RAY: f32 = 1.0;
pub const BARB: f32 = 2.0;

/// Rays in each half of the crown.
const RAYS: usize = 52;

/// *Sabellastarte spectabilis*: a crown of feathers in two spiral halves on a leathery tube.
pub fn feather_duster_mesh(detail: Detail) -> ProcMesh {
    let mut m = ProcMesh::default();
    let (rows, sides) = detail.pick((8, 10), (40, 28));
    sleeve(&mut m, TUBE, [0.0, 0.0], rows, sides);
    // The turn is what the tube is painted by
    for i in 0..m.uv2s.len() {
        m.uv2s[i][0] = (i % sides) as f32 / sides as f32;
    }
    let (rows, around, barbs) = detail.pick((8, 3, 26), (16, 5, 62));
    /// Length of a barb in the middle of a ray, its width at the root, how far it leans to the end of the ray, and
    /// how much it is raised.
    const BARB_L: f32 = 0.046;
    const BARB_W: f32 = 0.0055;
    const LEANS: f32 = 0.65;
    const RISES: f32 = 0.35;
    for half in 0..2 {
        for i in 0..RAYS {
            let root = [i as f32 / (RAYS - 1) as f32, half as f32];
            sleeve(&mut m, RAY, root, rows, around);
            for k in 0..barbs {
                // The end of a ray is bare
                let v = 0.10 + 0.86 * (k as f32 + 0.5) / barbs as f32;
                let long =
                    BARB_L * smoothstep(0.02, 0.35, v) * (1.0 - 0.75 * smoothstep(0.7, 1.0, v));
                let wide = BARB_W * detail.pick(62.0 / 26.0, 1.0) * 0.5;
                for side in [-1.0_f32, 1.0] {
                    let base = m.vertex_count() as u32;
                    const CUTS: usize = 3;
                    for c in 0..=CUTS {
                        let f = c as f32 / CUTS as f32;
                        // Bent towards the end and up, so that the feathers of two rays make a trough
                        let (out, ahead) = (long * f * (1.0 - 0.15 * f), long * LEANS * f * f);
                        let up = long * RISES * f * (1.4 - 0.6 * f);
                        let w = wide * (1.0 - 0.7 * f);
                        for e in [-w, w] {
                            m.push_vertex(
                                [side * out, ahead + e, up],
                                [0.0, 0.0, 1.0],
                                [BARB, v],
                                root,
                                [f, 0.5 + 0.5 * side, 0.0, 1.0],
                            );
                        }
                    }
                    for c in 0..CUTS as u32 {
                        let q = base + 2 * c;
                        m.indices.extend([q, q + 1, q + 3, q, q + 3, q + 2]);
                    }
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_are_sound_and_coarser_from_afar() {
        type Build = fn(Detail) -> ProcMesh;
        let builds: [Build; 3] = [anemone_mesh, clam_mesh, feather_duster_mesh];
        for (k, build) in builds.into_iter().enumerate() {
            let [coarse, fine] = [Detail::Coarse, Detail::Fine].map(build);
            for m in [&coarse, &fine] {
                m.validate().unwrap();
            }
            let n = [&coarse, &fine].map(|m| m.indices.len() / 3);
            assert!(2 * n[0] < n[1], "{k}: {n:?} triangles");
            assert!(n[1] < 150_000, "{k}: {n:?} triangles");
        }
    }

    #[test]
    fn the_clam_is_one_long_and_its_mantle_covers_the_margins() {
        let m = clam_mesh(Detail::Fine);
        let (lo, hi) = m.bounds();
        assert!((0.95..1.15).contains(&(hi[0] - lo[0])));
        // Only what shows over the rock, near the margins of the shell
        let near_margin = clam::HIGH - clam::SUNK - 0.05;
        let widest = |part: f32| {
            (m.uvs.iter().zip(&m.positions))
                .filter(|(uv, p)| uv[0] == part && p[1] > near_margin)
                .map(|(_, p)| p[2].abs())
                .fold(0.0, f32::max)
        };
        let (mantle, shell) = (widest(MANTLE), widest(SHELL));
        assert!(mantle > shell, "{mantle} over {shell}");
    }
}
