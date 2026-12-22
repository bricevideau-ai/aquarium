//! Render mesh of a *Sargassum ilicifolium*: holdfast, stems with side branches, toothed leaves
//! with a midrib, and gas floats, after the measurements in Dixon & Huisman's description
//! (Florabase): lower leaves 20-75 mm long and 6-22 mm wide, upper ones 10-59 by 3-20 mm, floats
//! 2-7 mm, stems 1-2.5 mm, holdfast to 18 mm.
//!
//! The mesh is made in the plant's still-water pose. The viewer bends it: every vertex says which
//! branch it hangs on and where, so it can follow that point of the moving branch.
//! - `uvs`: leaf `(across -1..1, along 0..1)`; elsewhere `(around, along)`.
//! - `uv2s`: `(8 * branch + part, place along the branch 0..1)`, `part` = one of `PART_*`.
//! - `colors`: rgb = tissue colour (linear), a = distance from the stem / [`FLEX_RANGE_M`].
//!
//! Organs are numbered from the base, so a leaf stays where it is while the tip grows on.

use crate::proc_mesh::{
    add, cross, icosphere, lerp, lerp3, normalize, scale3, smoothstep, sub, ProcMesh,
};
use reef_kernels::sdf_math::hash_u32;

/// Points per branch, evenly spaced from the holdfast (first) to the tip (last).
pub const BRANCH_NODES: usize = 32;
/// Distance from the stem stored as 1 in the vertex colour's alpha.
pub const FLEX_RANGE_M: f32 = 0.12;
/// How much wider the leaf strip is than the leaf cut out of it by the shader (room for teeth).
pub const LEAF_STRIP: f32 = 1.12;

pub const PART_STEM: u32 = 0;
pub const PART_LEAF: u32 = 1;
pub const PART_FLOAT: u32 = 2;
pub const PART_HOLDFAST: u32 = 3;

/// Nutrient-replete dark brown, young golden tissue, and the yellowish tone of starved plants.
const MATURE: [f32; 3] = [0.080, 0.038, 0.010];
const YOUNG: [f32; 3] = [0.215, 0.112, 0.022];
const PALE: [f32; 3] = [0.36, 0.25, 0.075];

/// One primary branch to draw.
#[derive(Clone, Debug)]
pub struct BranchShape {
    /// Leaves below this distance from the holdfast have been eaten (m).
    pub bare_m: f32,
    pub seed: u32,
    pub nodes: [[f32; 3]; BRANCH_NODES],
    pub length_m: f32,
    /// Leafiness relative to a normal branch of this length (1 = normal).
    pub bushiness: f32,
}

/// Leaves left on a stem at `from_tip` metres below its tip (1 = all): the older ones have fallen.
pub fn leaf_density(from_tip: f32) -> f32 {
    lerp(1.0, 0.35, smoothstep(0.08, 0.28, from_tip))
}

/// `BRANCH_NODES` evenly spaced points along a polyline.
pub fn resample(path: &[[f32; 3]]) -> [[f32; 3]; BRANCH_NODES] {
    let last = path.len().saturating_sub(1).max(1) as f32;
    std::array::from_fn(|i| {
        let f = i as f32 / (BRANCH_NODES - 1) as f32 * last;
        let k = (f as usize).min(path.len().saturating_sub(2));
        lerp3(path[k], path[(k + 1).min(path.len() - 1)], f - k as f32)
    })
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32, k: u32) -> Self {
        Self(hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)))
    }
    fn f(&mut self) -> f32 {
        self.0 = hash_u32(self.0.wrapping_add(0x9e37_79b9));
        (self.0 & 0xffff) as f32 / 65535.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// Position and direction of a branch at `t` in 0..1.
fn along(b: &BranchShape, t: f32) -> ([f32; 3], [f32; 3]) {
    let f = t.clamp(0.0, 1.0) * (BRANCH_NODES - 1) as f32;
    let k = (f as usize).min(BRANCH_NODES - 2);
    let p = lerp3(b.nodes[k], b.nodes[k + 1], f - k as f32);
    let d = sub(
        b.nodes[(k + 2).min(BRANCH_NODES - 1)],
        b.nodes[k.saturating_sub(1)],
    );
    (p, normalize(d))
}

/// Unit vector at `angle` around `axis`.
fn around(axis: [f32; 3], angle: f32) -> [f32; 3] {
    let r = if axis[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(axis, r));
    let v = cross(axis, u);
    add(scale3(u, angle.cos()), scale3(v, angle.sin()))
}

/// Where an organ hangs: branch number, place along it, distance of its base from the stem.
#[derive(Clone, Copy)]
struct Hang {
    branch: usize,
    t: f32,
    off: f32,
}

impl Hang {
    fn uv2(&self, part: u32) -> [f32; 2] {
        [(8 * self.branch as u32 + part) as f32, self.t]
    }
}

fn flex(d: f32) -> f32 {
    (d / FLEX_RANGE_M).clamp(0.0, 1.0)
}

fn tissue(age: f32, pale: f32, rng: &mut Rng) -> [f32; 3] {
    let c = lerp3(lerp3(YOUNG, MATURE, age), PALE, pale * 0.75);
    let j = rng.range(0.8, 1.25);
    [c[0] * j, c[1] * j * rng.range(0.94, 1.06), c[2] * j]
}

/// Tapering tube through `pts`.
fn tube(
    m: &mut ProcMesh,
    pts: &[([f32; 3], f32, f32)], // position, radius, place along the branch
    hang: Hang,
    flexible: bool,
    color: [f32; 3],
) {
    const SIDES: usize = 7;
    let base = m.vertex_count() as u32;
    let n = pts.len();
    let mut dist = 0.0;
    for i in 0..n {
        let d = normalize(sub(pts[(i + 1).min(n - 1)].0, pts[i.saturating_sub(1)].0));
        if i > 0 {
            let s = sub(pts[i].0, pts[i - 1].0);
            dist += (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
        }
        let h = Hang {
            t: pts[i].2,
            ..hang
        };
        for k in 0..SIDES {
            let nrm = around(d, k as f32 / SIDES as f32 * std::f32::consts::TAU);
            let a = if flexible { flex(hang.off + dist) } else { 0.0 };
            m.push_vertex(
                add(pts[i].0, scale3(nrm, pts[i].1)),
                nrm,
                [k as f32 / SIDES as f32, dist * 100.0],
                h.uv2(PART_STEM),
                [color[0], color[1], color[2], a],
            );
        }
    }
    crate::proc_mesh::grid_indices(m, base, n, SIDES, true);
}

/// Half-width of the leaf outline (1 = widest) at `v` along it: spatulate with a wedge-shaped
/// base on a short stalk and a blunt tip.
fn leaf_outline(v: f32) -> f32 {
    let stalk = 0.09;
    if v < stalk {
        return 0.10;
    }
    let x = (v - stalk) / (1.0 - stalk);
    let body = x.powf(0.85) * (1.0 - x.powf(4.5)).max(0.0).sqrt() * 1.32;
    body.clamp(0.10 * (1.0 - x), 1.0)
}

#[allow(clippy::too_many_arguments)]
fn leaf(
    m: &mut ProcMesh,
    base: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    len: f32,
    width: f32,
    hang: Hang,
    color: [f32; 3],
    rng: &mut Rng,
) {
    const ROWS: usize = 9;
    const COLS: usize = 5;
    let side = normalize(cross(dir, up));
    let face = cross(side, dir);
    let curl = rng.range(-0.2, 0.9);
    let fold = rng.range(0.10, 0.40);
    let ruffle = rng.range(0.04, 0.16);
    let phase = rng.range(0.0, std::f32::consts::TAU);
    let twist = rng.range(-0.6, 0.6);
    let start = m.vertex_count() as u32;
    let mut pos = Vec::with_capacity(ROWS * COLS);
    let (mut p, mut ang) = (base, 0.0_f32);
    let step = len / (ROWS - 1) as f32;
    for r in 0..ROWS {
        let v = r as f32 / (ROWS - 1) as f32;
        let along = add(scale3(dir, ang.cos()), scale3(face, -ang.sin()));
        let nrm = add(scale3(face, ang.cos()), scale3(dir, ang.sin()));
        let tw = twist * v;
        let s = add(scale3(side, tw.cos()), scale3(nrm, tw.sin()));
        let n2 = add(scale3(nrm, tw.cos()), scale3(side, -tw.sin()));
        // The strip stays a little open at the tip so the shader can cut the round end
        let half = 0.5 * width * LEAF_STRIP * leaf_outline(v.min(0.985)).max(0.10);
        for c in 0..COLS {
            let u = c as f32 / (COLS - 1) as f32 * 2.0 - 1.0;
            let lift =
                half * (fold * u.abs() + ruffle * u * u * (v * 13.0 + phase + u * 1.3).sin() * 2.0);
            pos.push(add(p, add(scale3(s, half * u), scale3(n2, lift))));
        }
        p = add(p, scale3(along, step));
        ang += curl / (ROWS - 1) as f32;
    }
    let nrm = crate::proc_mesh::grid_normals(&pos, ROWS, COLS, false, 1.0);
    for r in 0..ROWS {
        let v = r as f32 / (ROWS - 1) as f32;
        for c in 0..COLS {
            let i = r * COLS + c;
            m.push_vertex(
                pos[i],
                nrm[i],
                [c as f32 / (COLS - 1) as f32 * 2.0 - 1.0, v],
                hang.uv2(PART_LEAF),
                [color[0], color[1], color[2], flex(hang.off + v * len)],
            );
        }
    }
    crate::proc_mesh::grid_indices(m, start, ROWS, COLS, false);
}

fn gas_float(
    m: &mut ProcMesh,
    ball: &ProcMesh,
    base: [f32; 3],
    dir: [f32; 3],
    d: f32,
    hang: Hang,
    color: [f32; 3],
) {
    // Stalk about as long as the float
    let tip = add(base, scale3(dir, d * 0.8));
    let r = (d * 0.09).max(0.0002);
    tube(
        m,
        &[(base, r, hang.t), (tip, r * 1.2, hang.t)],
        hang,
        true,
        color,
    );
    let c = add(tip, scale3(dir, d * 0.48));
    let start = m.vertex_count() as u32;
    for q in &ball.positions {
        m.push_vertex(
            add(c, scale3(*q, d * 0.5)),
            *q,
            [q[0], q[1]],
            hang.uv2(PART_FLOAT),
            [
                color[0] * 1.3,
                color[1] * 1.3,
                color[2] * 1.3,
                flex(hang.off + d),
            ],
        );
    }
    m.indices.extend(ball.indices.iter().map(|i| i + start));
}

/// Leaves and floats of a shoot running from `t0`, where `at(s)` gives place and direction at `s`
/// metres along it, and `hang_at(s)` what it hangs on.
#[allow(clippy::too_many_arguments)]
fn dress_shoot(
    m: &mut ProcMesh,
    ball: &ProcMesh,
    seed: u32,
    len: f32,
    spacing: f32,
    first: f32,
    leaf_len: impl Fn(f32) -> f32,
    floats_from: f32,
    float_chance: f32,
    pale: f32,
    kept: impl Fn(f32) -> f32,
    at: impl Fn(f32) -> ([f32; 3], [f32; 3]),
    hang_at: impl Fn(f32) -> Hang,
) {
    let mut s = first;
    let mut i = 0u32;
    let spin = Rng::new(seed, 77).range(0.0, std::f32::consts::TAU);
    while s < len - 0.0005 {
        let mut rng = Rng::new(seed, 1000 + i);
        let from_tip = len - s;
        // Young organs crowd at the growing tip
        let grown = smoothstep(-0.006, 0.035, from_tip);
        let age = smoothstep(0.0, 0.10, from_tip);
        let (p, d) = at(s);
        let hang = hang_at(s);
        let a = spin + i as f32 * 2.399_963 + rng.range(-0.35, 0.35);
        let out = around(d, a);
        let open = lerp(0.35, rng.range(0.75, 1.15), grown);
        let dir = normalize(add(scale3(d, open.cos()), scale3(out, open.sin())));
        let step = spacing * rng.range(0.75, 1.25) * lerp(0.45, 1.0, age);
        i += 1;
        s += step;
        if rng.f() > kept(from_tip) {
            continue;
        }
        let s = s - step;
        let l = leaf_len(s) * lerp(0.18, 1.0, grown) * rng.range(0.75, 1.2);
        let w = l * rng.range(0.27, 0.40);
        let col = tissue(age, pale, &mut rng);
        leaf(m, p, dir, d, l, w, hang, col, &mut rng);
        if s > floats_from && grown > 0.35 {
            let n = (float_chance * rng.range(0.4, 1.6)).round() as u32;
            for k in 0..n {
                let b = around(d, a + rng.range(-0.9, 0.9));
                let dir = normalize(add(scale3(d, rng.range(0.3, 1.0)), scale3(b, 0.8)));
                let size = rng.range(0.003, 0.0062) * lerp(0.45, 1.0, grown);
                let base = add(p, scale3(dir, 0.0006 * k as f32));
                gas_float(
                    m,
                    ball,
                    base,
                    dir,
                    size,
                    hang,
                    tissue(age * 0.8, pale, &mut rng),
                );
            }
        }
    }
}

/// The whole plant. `nutrients` in 0..1 is its nutrient status (starved plants turn yellowish).
pub fn sargassum_mesh(
    anchor: [f32; 3],
    normal: [f32; 3],
    branches: &[BranchShape],
    nutrients: f32,
) -> ProcMesh {
    let mut m = ProcMesh::default();
    let pale = 1.0 - nutrients.clamp(0.0, 1.0);
    let ball = icosphere(if branches.iter().map(|b| b.length_m).sum::<f32>() < 1.0 {
        2
    } else {
        1
    });
    let longest = branches.iter().fold(0.0_f32, |a, b| a.max(b.length_m));
    let stem_col = |age: f32| lerp3([0.16, 0.085, 0.022], [0.060, 0.032, 0.012], age);

    holdfast(
        &mut m,
        anchor,
        normal,
        lerp(0.0035, 0.009, (longest / 0.3).min(1.0)),
    );

    for (bi, b) in branches.iter().enumerate() {
        let len = b.length_m;
        let r0 = lerp(0.0007, 0.0012, (len / 0.3).min(1.0));
        let pts: Vec<_> = (0..BRANCH_NODES * 2 - 1)
            .map(|i| {
                let t = i as f32 / (BRANCH_NODES * 2 - 2) as f32;
                (along(b, t).0, r0 * lerp(1.0, 0.35, t), t)
            })
            .collect();
        let hang0 = Hang {
            branch: bi,
            t: 0.0,
            off: 0.0,
        };
        tube(&mut m, &pts, hang0, false, stem_col((len / 0.1).min(1.0)));

        // Big leaves near the base, smaller ones higher up
        let mut rng = Rng::new(b.seed, 5);
        let basal = rng.range(0.032, 0.046) * smoothstep(-0.02, 0.05, len);
        let upper = rng.range(0.024, 0.032);
        dress_shoot(
            &mut m,
            &ball,
            b.seed,
            len,
            0.0068,
            0.005,
            |s| lerp(basal, upper, smoothstep(0.02, 0.12, s)),
            0.04,
            1.1,
            pale,
            |from_tip| {
                if len - from_tip < b.bare_m {
                    0.0
                } else {
                    leaf_density(from_tip)
                }
            },
            |s| along(b, s / len),
            |s| Hang {
                branch: bi,
                t: s / len,
                off: 0.0,
            },
        );

        // Side branches fill in behind the tip
        let mut s = 0.022;
        let mut i = 0u32;
        while s < len - 0.045 {
            let mut rng = Rng::new(b.seed, 5000 + i);
            let grown = smoothstep(0.045, 0.16, len - s);
            let sl = rng.range(0.025, 0.065) * grown * b.bushiness.clamp(0.4, 1.7);
            if sl > 0.008 && s >= b.bare_m && rng.f() < leaf_density(len - s) + 0.15 {
                let (p, d) = along(b, s / len);
                let out = around(d, i as f32 * 2.399_963 + rng.range(-0.4, 0.4) + 1.2);
                let open = rng.range(0.6, 0.95);
                let dir = normalize(add(scale3(d, open.cos()), scale3(out, open.sin())));
                // Side branches curve back up
                let at = move |x: f32| {
                    let bend = (x / 0.05).min(1.4) * 0.35;
                    let q = add(p, add(scale3(dir, x), scale3(d, bend * x * 0.5)));
                    (q, normalize(add(dir, scale3(d, bend))))
                };
                let t = s / len;
                let n = 6;
                let pts: Vec<_> = (0..n)
                    .map(|k| {
                        let f = k as f32 / (n - 1) as f32;
                        (at(f * sl).0, r0 * lerp(0.55, 0.25, f), t)
                    })
                    .collect();
                let hang = Hang {
                    branch: bi,
                    t,
                    off: 0.0,
                };
                tube(&mut m, &pts, hang, true, stem_col(0.6));
                dress_shoot(
                    &mut m,
                    &ball,
                    hash_u32(b.seed ^ (i * 977 + 13)),
                    sl,
                    0.0075,
                    0.006,
                    |_| upper * 0.72,
                    0.008,
                    if s > 0.05 { 0.9 } else { 0.0 },
                    pale,
                    |_| 1.0,
                    at,
                    |x| Hang {
                        branch: bi,
                        t,
                        off: x,
                    },
                );
            }
            s += 0.017 * rng.range(0.7, 1.3);
            i += 1;
        }
    }
    m
}

/// Irregular low cone gripping the rock.
fn holdfast(m: &mut ProcMesh, anchor: [f32; 3], normal: [f32; 3], radius: f32) {
    const RINGS: usize = 7;
    const SIDES: usize = 20;
    let start = m.vertex_count() as u32;
    let mut pos = Vec::new();
    for r in 0..RINGS {
        let f = r as f32 / (RINGS - 1) as f32; // 0 rim, 1 top
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            let lobe = 1.0 + 0.16 * (a * 5.0 + 1.0).sin() * (1.0 - f) + 0.08 * (a * 9.0).sin();
            let rad = radius * lobe * lerp(1.0, 0.10, f.powf(0.7));
            let h = radius * (0.55 * f * f + 0.25 * f) - 0.0025 * (1.0 - f);
            pos.push(add(
                anchor,
                add(scale3(around(normal, a), rad), scale3(normal, h)),
            ));
        }
    }
    let mut nrm = crate::proc_mesh::grid_normals(&pos, RINGS, SIDES, true, 1.0);
    let c = nrm[SIDES * 2];
    if crate::proc_mesh::dot(c, sub(pos[SIDES * 2], anchor)) < 0.0 {
        nrm.iter_mut().for_each(|n| *n = scale3(*n, -1.0));
    }
    let hang = Hang {
        branch: 0,
        t: 0.0,
        off: 0.0,
    };
    for (i, (p, n)) in pos.iter().zip(&nrm).enumerate() {
        m.push_vertex(
            *p,
            *n,
            [(i % SIDES) as f32 / SIDES as f32, (i / SIDES) as f32],
            hang.uv2(PART_HOLDFAST),
            [0.075, 0.042, 0.018, 0.0],
        );
    }
    crate::proc_mesh::grid_indices(m, start, RINGS, SIDES, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(len: f32, seed: u32) -> BranchShape {
        BranchShape {
            seed,
            nodes: std::array::from_fn(|i| [0.0, len * i as f32 / 31.0, 0.0]),
            length_m: len,
            bushiness: 1.0,
            bare_m: 0.0,
        }
    }

    #[test]
    fn mesh_is_valid_and_grows_with_the_plant() {
        let up = [0.0, 1.0, 0.0];
        let mut last = 0;
        for len in [0.025, 0.08, 0.2, 0.6] {
            let m = sargassum_mesh([0.0; 3], up, &[straight(len, 3)], 1.0);
            m.validate().expect("mesh");
            assert!(m.vertex_count() > last);
            last = m.vertex_count();
            let (lo, hi) = m.bounds();
            assert!(hi[1] > len && hi[1] < len + 0.09, "top at {}", hi[1]);
            assert!(lo[0] > -0.12 && hi[0] < 0.12);
        }
    }

    /// Lower leaves must not jump about while the branch gets longer.
    #[test]
    fn organs_stay_in_place_as_the_tip_grows() {
        let up = [0.0, 1.0, 0.0];
        let leaf_bases = |len: f32| -> Vec<[f32; 3]> {
            let m = sargassum_mesh([0.0; 3], up, &[straight(len, 9)], 1.0);
            (0..m.vertex_count())
                .filter(|&i| {
                    m.uv2s[i][0] == PART_LEAF as f32 && m.uvs[i] == [0.0, 0.0] && m.uv2s[i][1] < 0.3
                })
                .map(|i| m.positions[i])
                .collect()
        };
        let (a, b) = (leaf_bases(0.30), leaf_bases(0.303));
        assert!(a.len() > 5);
        for (p, q) in a.iter().zip(&b).take(5) {
            assert!((p[1] - q[1]).abs() < 1e-3, "{p:?} {q:?}");
        }
    }
}
