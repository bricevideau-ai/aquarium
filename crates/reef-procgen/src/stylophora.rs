//! Render mesh of the stony coral *Stylophora pistillata* from the branches the simulation grew
//! (`reef_core::coral`), and its polyps.
//!
//! The branches are capsules melted into each other where they fork, over a crust that hugs the
//! rock, meshed with Surface Nets on a 0.8 mm grid. Polyps sit about 1.4 mm apart (calices are
//! 0.85 to 1.19 mm wide in shallow water, Malik et al. 2022), each a round mouth disc with twelve
//! tentacles under a small hood that points up the branch.
//!
//! Vertex channels of the colony: `uv` = (closeness to a growing tip 0..1, light reaching in
//! between the branches 0..1), `uv2` = (crust 0..1, random per place 0..1).
//! Of a polyp: `uv` = (part, place along it 0..1), `uv2` = (angle / turn, random per tentacle);
//! parts: 0 = calice rim and hood, 1 = mouth disc, 2 = tentacle.

use rayon::prelude::*;
use reef_kernels::sdf_math::{fbm_3d, hash3, hash_f32};
use std::collections::HashMap;
use std::f32::consts::TAU;

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{
    add, cross, dot, length, lerp, normalize, scale3, smoothstep, sub, ProcMesh,
};

const CELL: f32 = 0.0008;
/// How softly branches melt into each other (m).
const MELT: f32 = 0.0007;
/// Polyps are at least this far apart (m).
const POLYP_GAP: f32 = 0.00135;
/// Length of the pale zone behind a growing tip (m).
const TIP_ZONE: f32 = 0.007;

/// One branch: centreline with radii, and whether its tip still grows.
pub struct Stem {
    pub nodes: Vec<([f32; 3], f32)>,
    pub growing: bool,
}

pub struct ColonyShape {
    pub seed: u32,
    pub stems: Vec<Stem>,
    pub anchor: [f32; 3],
    /// Radius and thickness of the crust (m).
    pub base: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Polyp {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Way towards the tip of its branch, along the surface.
    pub up: [f32; 3],
    /// Closeness to a growing tip, light, random number (0..1).
    pub tip: f32,
    pub light: f32,
    pub random: f32,
}

/// Distance from `p` to a tapering capsule, and the place along it.
fn capsule(p: [f32; 3], a: ([f32; 3], f32), b: ([f32; 3], f32)) -> (f32, f32) {
    let ab = sub(b.0, a.0);
    let t = (dot(sub(p, a.0), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    let q = add(a.0, scale3(ab, t));
    (length(sub(p, q)) - lerp(a.1, b.1, t), t)
}

struct Grid {
    lo: [f32; 3],
    n: [usize; 3],
    d: Vec<f32>,
}

impl Grid {
    fn id(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.n[0] * (j + self.n[1] * k)
    }

    fn at(&self, i: usize, j: usize, k: usize) -> [f32; 3] {
        [
            self.lo[0] + i as f32 * CELL,
            self.lo[1] + j as f32 * CELL,
            self.lo[2] + k as f32 * CELL,
        ]
    }

    /// Trilinear distance; far away outside the grid.
    fn sample(&self, p: [f32; 3]) -> f32 {
        let q: [f32; 3] = std::array::from_fn(|a| (p[a] - self.lo[a]) / CELL);
        if (0..3).any(|a| q[a] < 0.0 || q[a] >= (self.n[a] - 1) as f32) {
            return 1.0;
        }
        let i: [usize; 3] = std::array::from_fn(|a| q[a] as usize);
        let f: [f32; 3] = std::array::from_fn(|a| q[a] - i[a] as f32);
        let mut s = 0.0;
        for c in 0..8 {
            let o = [c & 1, (c >> 1) & 1, c >> 2];
            let w: f32 = (0..3)
                .map(|a| if o[a] == 1 { f[a] } else { 1.0 - f[a] })
                .product();
            s += w * self.d[self.id(i[0] + o[0], i[1] + o[1], i[2] + o[2])];
        }
        s
    }

    fn normal(&self, p: [f32; 3]) -> [f32; 3] {
        let e = 0.75 * CELL;
        normalize(std::array::from_fn(|a| {
            let (mut u, mut v) = (p, p);
            u[a] += e;
            v[a] -= e;
            self.sample(u) - self.sample(v)
        }))
    }
}

fn distance_grid(shape: &ColonyShape, rock: &(dyn Fn([f32; 3]) -> f32 + Sync)) -> Grid {
    let pad = 0.004;
    let reach = shape.base[0] + pad;
    let mut lo: [f32; 3] = std::array::from_fn(|a| shape.anchor[a] - reach);
    let mut hi: [f32; 3] = std::array::from_fn(|a| shape.anchor[a] + reach);
    for (q, r) in shape.stems.iter().flat_map(|s| &s.nodes) {
        for a in 0..3 {
            lo[a] = lo[a].min(q[a] - r - pad);
            hi[a] = hi[a].max(q[a] + r + pad);
        }
    }
    let n = std::array::from_fn(|a| ((hi[a] - lo[a]) / CELL).ceil() as usize + 2);
    let mut grid = Grid { lo, n, d: vec![] };

    // Segments by the slices they reach, so slices can be filled side by side
    let far = 0.0035_f32;
    let boxes: Vec<([f32; 3], [f32; 3])> = shape
        .stems
        .iter()
        .map(|s| {
            let mut b = ([f32::MAX; 3], [f32::MIN; 3]);
            for (q, r) in &s.nodes {
                for a in 0..3 {
                    b.0[a] = b.0[a].min(q[a] - r - far);
                    b.1[a] = b.1[a].max(q[a] + r + far);
                }
            }
            b
        })
        .collect();
    let slices: Vec<Vec<f32>> = (0..n[2])
        .into_par_iter()
        .map(|k| {
            // Branches: the nearest piece of each, then all of them melted together
            let mut sum = vec![0.0_f32; n[0] * n[1]];
            let mut near = vec![f32::MAX; n[0] * n[1]];
            let z = lo[2] + k as f32 * CELL;
            let range = |a: usize, lo_a: f32, hi_a: f32| {
                let i0 = ((lo_a - lo[a]) / CELL).floor().max(0.0) as usize;
                let i1 = (((hi_a - lo[a]) / CELL).ceil() as usize).min(n[a] - 1);
                i0..=i1
            };
            for (s, b) in shape.stems.iter().zip(&boxes) {
                if z < b.0[2] || z > b.1[2] {
                    continue;
                }
                let (xs, ys) = (range(0, b.0[0], b.1[0]), range(1, b.0[1], b.1[1]));
                for w in s.nodes.windows(2) {
                    let r = w[0].1.max(w[1].1) + far;
                    if z < w[0].0[2].min(w[1].0[2]) - r || z > w[0].0[2].max(w[1].0[2]) + r {
                        continue;
                    }
                    let lo_x = w[0].0[0].min(w[1].0[0]) - r;
                    let hi_x = w[0].0[0].max(w[1].0[0]) + r;
                    let lo_y = w[0].0[1].min(w[1].0[1]) - r;
                    let hi_y = w[0].0[1].max(w[1].0[1]) + r;
                    for j in range(1, lo_y, hi_y) {
                        for i in range(0, lo_x, hi_x) {
                            let p = [lo[0] + i as f32 * CELL, lo[1] + j as f32 * CELL, z];
                            let q = &mut near[i + n[0] * j];
                            *q = q.min(capsule(p, w[0], w[1]).0);
                        }
                    }
                }
                for j in ys {
                    for i in xs.clone() {
                        let q = &mut near[i + n[0] * j];
                        if *q < f32::MAX {
                            sum[i + n[0] * j] += (-*q / MELT).exp();
                            *q = f32::MAX;
                        }
                    }
                }
            }
            (0..n[0] * n[1])
                .map(|c| {
                    let p = [
                        lo[0] + (c % n[0]) as f32 * CELL,
                        lo[1] + (c / n[0]) as f32 * CELL,
                        z,
                    ];
                    // The crust: thinner and ragged towards its edge
                    let out = length(sub(p, shape.anchor));
                    let edge = shape.base[0]
                        * (1.0
                            + 0.25
                                * fbm_3d(p[0] * 220.0, p[1] * 220.0, p[2] * 220.0, 2, shape.seed));
                    let mut e = sum[c];
                    if out < edge + far {
                        let thick = shape.base[1] * (1.0 - 0.5 * smoothstep(0.5 * edge, edge, out));
                        let crust = (rock(p) - thick).max(out - edge);
                        e += (-crust / MELT).exp();
                    }
                    let d = if e > 1e-3 { -MELT * e.ln() } else { 7.0 * MELT };
                    // Living skeleton is never quite round
                    let lumps = fbm_3d(
                        p[0] * 170.0,
                        p[1] * 170.0,
                        p[2] * 170.0,
                        2,
                        shape.seed ^ 0x31,
                    );
                    d - 0.0007 * lumps
                })
                .collect()
        })
        .collect();
    grid.d = slices.concat();
    grid
}

/// Surface of the colony, and where its polyps sit. `rock` is the distance to the rock (m).
pub fn colony_mesh(
    shape: &ColonyShape,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
) -> (ProcMesh, Vec<Polyp>) {
    let grid = distance_grid(shape, rock);
    let n = grid.n;
    // One vertex per cell that the surface passes through
    let mut vertex = vec![u32::MAX; grid.d.len()];
    let mut points: Vec<[f32; 3]> = Vec::new();
    for k in 0..n[2] - 1 {
        for j in 0..n[1] - 1 {
            for i in 0..n[0] - 1 {
                let corner: [f32; 8] = std::array::from_fn(|c| {
                    grid.d[grid.id(i + (c & 1), j + ((c >> 1) & 1), k + (c >> 2))]
                });
                let inside = corner.iter().filter(|d| **d < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut at, mut cuts) = ([0.0_f32; 3], 0.0);
                for c in 0..8_usize {
                    for a in 0..3 {
                        let o = c | (1 << a);
                        if o == c || (corner[c] < 0.0) == (corner[o] < 0.0) {
                            continue;
                        }
                        let t = corner[c] / (corner[c] - corner[o]);
                        let mut q = [(c & 1) as f32, ((c >> 1) & 1) as f32, (c >> 2) as f32];
                        q[a] += t;
                        at = add(at, q);
                        cuts += 1.0;
                    }
                }
                let o = grid.at(i, j, k);
                vertex[grid.id(i, j, k)] = points.len() as u32;
                points.push(add(o, scale3(at, CELL / cuts)));
            }
        }
    }

    // Which way is up the branch, and how far the nearest growing tip is
    let mut near: HashMap<[i32; 3], Vec<(usize, usize)>> = HashMap::new();
    let bin = |p: [f32; 3]| p.map(|v| (v / 0.012).floor() as i32);
    for (s, stem) in shape.stems.iter().enumerate() {
        for (i, (q, _)) in stem.nodes.iter().enumerate() {
            near.entry(bin(*q)).or_default().push((s, i));
        }
    }
    let lengths: Vec<Vec<f32>> = shape
        .stems
        .iter()
        .map(|s| {
            // From the tip back
            let mut l = vec![0.0; s.nodes.len()];
            for i in (0..s.nodes.len() - 1).rev() {
                l[i] = l[i + 1] + length(sub(s.nodes[i].0, s.nodes[i + 1].0));
            }
            l
        })
        .collect();
    let place = |p: [f32; 3]| -> (f32, [f32; 3]) {
        let b = bin(p);
        let mut best = (f32::MAX, 0.0, [0.0, 1.0, 0.0]);
        for c in 0..27 {
            let key = [b[0] + c % 3 - 1, b[1] + (c / 3) % 3 - 1, b[2] + c / 9 - 1];
            for &(s, i) in near.get(&key).into_iter().flatten() {
                let stem = &shape.stems[s];
                let i = i.min(stem.nodes.len() - 2);
                let (a, z) = (stem.nodes[i], stem.nodes[i + 1]);
                let (d, t) = capsule(p, a, z);
                if d < best.0 {
                    let back = lerp(lengths[s][i], lengths[s][i + 1], t);
                    let tip = if stem.growing {
                        (1.0 - back / TIP_ZONE).max(0.0)
                    } else {
                        0.0
                    };
                    best = (d, tip, normalize(sub(z.0, a.0)));
                }
            }
        }
        (best.1, best.2)
    };
    let shade = |p: [f32; 3], n: [f32; 3]| -> f32 {
        // How open it is out to a centimetre
        let mut open = 1.0_f32;
        for (step, weight) in [(0.002, 0.25), (0.004, 0.35), (0.007, 0.35), (0.011, 0.3)] {
            let q = add(p, scale3(n, step));
            let free = grid.sample(q).min(rock(q)).min(step) / step;
            open -= weight * (1.0 - free.max(0.0)) * 0.8;
        }
        open.clamp(0.12, 1.0)
    };
    let mut mesh = ProcMesh::default();
    type Channels = ([f32; 3], [f32; 2], [f32; 2]);
    let channels: Vec<Channels> = points
        .par_iter()
        .map(|p| {
            let n = grid.normal(*p);
            let (tip, _) = place(*p);
            let crust = 1.0 - smoothstep(0.0025, 0.0045, rock(*p));
            let c = p.map(|v| (v / 0.0016).floor() as i32);
            let random = hash_f32(hash3(c[0], c[1], c[2], shape.seed));
            (n, [tip * (1.0 - crust), shade(*p, n)], [crust, random])
        })
        .collect();
    for (p, (n, uv, uv2)) in points.iter().zip(&channels) {
        mesh.push_vertex(*p, *n, *uv, *uv2, [1.0; 4]);
    }
    for k in 1..n[2] - 1 {
        for j in 1..n[1] - 1 {
            for i in 1..n[0] - 1 {
                let here = grid.d[grid.id(i, j, k)] < 0.0;
                for a in 0..3 {
                    let step = [(1, 0, 0), (0, 1, 0), (0, 0, 1)][a];
                    if here == (grid.d[grid.id(i + step.0, j + step.1, k + step.2)] < 0.0) {
                        continue;
                    }
                    let ring = match a {
                        0 => [(0, 1, 1), (0, 0, 1), (0, 0, 0), (0, 1, 0)],
                        1 => [(1, 0, 1), (0, 0, 1), (0, 0, 0), (1, 0, 0)],
                        _ => [(1, 1, 0), (0, 1, 0), (0, 0, 0), (1, 0, 0)],
                    };
                    let v = ring.map(|(x, y, z)| vertex[grid.id(i - x, j - y, k - z)]);
                    if v.contains(&u32::MAX) {
                        continue;
                    }
                    mesh.push_tri_oriented(v[0], v[1], v[2]);
                    mesh.push_tri_oriented(v[0], v[2], v[3]);
                }
            }
        }
    }
    let polyps = settle_polyps(shape, &grid, &mesh, &place, rock);
    (mesh, polyps)
}

/// Polyps thrown on the surface at random, kept where no other is too close.
fn settle_polyps(
    shape: &ColonyShape,
    grid: &Grid,
    mesh: &ProcMesh,
    place: &dyn Fn([f32; 3]) -> (f32, [f32; 3]),
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
) -> Vec<Polyp> {
    let mut rng = SplitMix64::new(shape.seed as u64 ^ 0x90_1b);
    let mut taken: HashMap<[i32; 3], Vec<[f32; 3]>> = HashMap::new();
    let bin = |p: [f32; 3]| p.map(|v| (v / POLYP_GAP).floor() as i32);
    let mut out = Vec::new();
    let mut tris: Vec<&[u32]> = mesh.indices.chunks(3).collect();
    for i in (1..tris.len()).rev() {
        tris.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
    for t in tris.iter().chain(tris.iter()).chain(tris.iter()) {
        let (mut u, mut v) = (rng.next_f32(), rng.next_f32());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        let p = add(a, add(scale3(sub(b, a), u), scale3(sub(c, a), v)));
        let key = bin(p);
        let free = (0..27).all(|c| {
            let k = [
                key[0] + c % 3 - 1,
                key[1] + (c / 3) % 3 - 1,
                key[2] + c / 9 - 1,
            ];
            taken
                .get(&k)
                .into_iter()
                .flatten()
                .all(|q| length(sub(*q, p)) >= POLYP_GAP)
        });
        if !free || rock(p) < 0.0010 {
            continue;
        }
        let (tip, along) = place(p);
        // The very tip is bare white skeleton in the making
        if tip > 0.80 {
            continue;
        }
        taken.entry(key).or_default().push(p);
        let n = grid.normal(p);
        let up = normalize(add(sub(along, scale3(n, dot(along, n))), [1e-6, 0.0, 0.0]));
        out.push(Polyp {
            pos: p,
            normal: n,
            up,
            tip,
            light: mesh.uvs[t[0] as usize][1],
            random: rng.next_f32(),
        });
    }
    out
}

/// One polyp, its calice 1 unit in radius, looking along +Y with the hood towards -Z. `detail`:
/// 2 = tentacles round and tapering, 1 = needles, 0 = blades, for a view from afar.
pub fn polyp_mesh(detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [5, 8, 12][detail];
    // Rim and hood, then down to the disc
    let ring = |m: &mut ProcMesh, r: f32, y: f32, hood: f32, tilt: f32, part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        for i in 0..sides {
            let a = TAU * i as f32 / sides as f32;
            let (x, z) = (a.cos(), a.sin());
            // The hood rises on one side
            let h = hood * (0.5 - 0.5 * z).powi(2);
            let n = normalize([tilt * x, 1.0 - tilt.abs(), tilt * z]);
            m.push_vertex(
                [r * x, y + h, r * z],
                n,
                [part, s],
                [i as f32 / sides as f32, 0.0],
                [1.0; 4],
            );
        }
        base
    };
    let rows = [
        ring(&mut m, 1.45, -0.12, 0.0, 0.5, 0.0, 0.0),
        ring(&mut m, 1.12, 0.12, 0.42, 0.35, 0.0, 0.6),
        ring(&mut m, 0.92, 0.10, 0.38, -0.4, 0.0, 1.0),
        ring(&mut m, 0.80, -0.06, 0.0, -0.5, 1.0, 0.0),
        ring(&mut m, 0.30, 0.10, 0.0, 0.1, 1.0, 0.7),
    ];
    for w in rows.windows(2) {
        for i in 0..sides {
            let j = (i + 1) % sides;
            let q = |r: u32, i: usize| r + i as u32;
            m.push_tri_oriented(q(w[0], i), q(w[1], i), q(w[1], j));
            m.push_tri_oriented(q(w[0], i), q(w[1], j), q(w[0], j));
        }
    }
    let mouth = m.push_vertex(
        [0.0, 0.05, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0],
        [0.0, 0.0],
        [1.0; 4],
    );
    for i in 0..sides {
        m.push_tri_oriented(
            rows[4] + i as u32,
            rows[4] + ((i + 1) % sides) as u32,
            mouth,
        );
    }

    // Twelve tentacles, six long and six short in turn, blunt with a knob of stinging cells
    let (around, along) = [(2, 1), (3, 2), (5, 5)][detail];
    for t in 0..12 {
        let a = TAU * (t as f32 + 0.5) / 12.0;
        let r = hash_f32(hash3(t, 3, 7, 11));
        let long = if t % 2 == 0 { 1.45 } else { 1.15 } * (0.9 + 0.2 * r);
        let lean = if t % 2 == 0 { 0.55 } else { 0.85 };
        let out = [a.cos(), 0.0, a.sin()];
        let side = [-a.sin(), 0.0, a.cos()];
        let base = m.vertex_count() as u32;
        for s in 0..=along {
            let v = s as f32 / along as f32;
            // Up and outwards, curving over
            let bend = lean + 0.55 * v;
            let dir = normalize(add(scale3(out, bend.sin()), [0.0, bend.cos(), 0.0]));
            let c = add(scale3(out, 0.62), scale3(dir, long * v));
            let w = 0.17 * (1.0 - 0.45 * v) + 0.045 * smoothstep(0.80, 0.92, v);
            let w = if s == along { 0.35 * w } else { w };
            let up = cross(side, dir);
            for k in 0..around {
                let b = TAU * k as f32 / around as f32;
                let n = normalize(add(scale3(side, b.cos()), scale3(up, b.sin())));
                m.push_vertex(add(c, scale3(n, w)), n, [2.0, v], [a / TAU, r], [1.0; 4]);
            }
        }
        // A blade has one face, the rest are closed round
        let faces = if around == 2 { 1 } else { around };
        for s in 0..along {
            for k in 0..faces {
                let k1 = (k + 1) % around;
                let q = |s: usize, k: usize| base + (s * around + k) as u32;
                m.push_tri_oriented(q(s, k), q(s + 1, k), q(s + 1, k1));
                m.push_tri_oriented(q(s, k), q(s + 1, k1), q(s, k1));
            }
        }
        let c = m.vertex_count() as u32 - around as u32;
        for k in 1..around as u32 - 1 {
            m.push_tri_oriented(c, c + k, c + k + 1);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fork() -> ColonyShape {
        let stem = |a: [f32; 3], b: [f32; 3], growing| Stem {
            nodes: (0..=6)
                .map(|i| {
                    let t = i as f32 / 6.0;
                    (add(a, scale3(sub(b, a), t)), 0.0035)
                })
                .collect(),
            growing,
        };
        ColonyShape {
            seed: 5,
            stems: vec![
                stem([0.1, 0.099, 0.1], [0.1, 0.115, 0.1], false),
                stem([0.1, 0.115, 0.1], [0.108, 0.128, 0.1], true),
                stem([0.1, 0.115, 0.1], [0.092, 0.128, 0.1], true),
            ],
            anchor: [0.1, 0.1, 0.1],
            base: [0.009, 0.002],
        }
    }

    #[test]
    fn a_colony_is_one_closed_skin_set_with_polyps() {
        let (m, polyps) = colony_mesh(&fork(), &|p| p[1] - 0.1);
        m.validate().unwrap();
        // Every edge joins two triangles
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in m.indices.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        assert!(edges.values().all(|n| n % 2 == 0));
        let (lo, hi) = m.bounds();
        assert!(hi[1] > 0.130 && hi[1] < 0.133, "{hi:?}");
        assert!(lo[1] < 0.1, "{lo:?}");
        // ~11 cm^2 with ~40 polyps on each
        assert!((250..700).contains(&polyps.len()), "{}", polyps.len());
        for (i, a) in polyps.iter().enumerate() {
            assert!(dot(a.normal, a.up).abs() < 1e-2);
            for b in &polyps[..i] {
                assert!(length(sub(a.pos, b.pos)) >= POLYP_GAP);
            }
        }
        assert!(m.uvs.iter().any(|u| u[0] > 0.9));
    }

    #[test]
    fn polyps_are_valid_and_the_far_one_is_light() {
        for (detail, most) in [(0, 110), (1, 300), (2, 800)] {
            let m = polyp_mesh(detail);
            m.validate().unwrap();
            assert!(m.indices.len() / 3 < most, "{}", m.indices.len() / 3);
        }
    }
}
