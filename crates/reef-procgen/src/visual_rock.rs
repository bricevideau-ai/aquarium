//! Render-only high-resolution live rock surface.
//!
//! The simulation meshes the rock on a 5 mm grid, which is right for patch ecology but turns every rock into smooth
//! rounded lumps. Here the relief of reef rock ([`crate::rock_detail`]) is laid over the simulation's signed distance
//! field and the surface is extracted again on a fine grid. What is finer still is in [`crate::rock_texture`].

use crate::aquascape::{AquascapeField, FOOT_M};
use crate::proc_mesh::{add, length, normalize, sub, ProcMesh};
use crate::rock_detail::{self, DEEPEST_M};
use rayon::prelude::*;

/// Fine-grid meshing options.
#[derive(Clone, Debug)]
pub struct VisualRockOptions {
    /// Fine grid spacing (m).
    pub cell_m: f32,
    /// Fine cells per refinement brick edge.
    pub brick: usize,
    /// Scale of all relief (1 = default).
    pub detail: f32,
    /// Where animals have dug sand away from the rock.
    pub bared: Vec<Bared>,
}

/// A pit in the sand beside and below a rock, which is drawn further down there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bared {
    /// Its middle (`x, z`), its radius, and how far down (m).
    pub at: [f32; 2],
    pub radius_m: f32,
    pub depth_m: f32,
}

/// Rock that leans on the glass is flat there, this far from it (m).
const GLASS_GAP_M: f32 = 0.0012;

/// Distance to the nearest pane (m).
fn to_glass(field: &AquascapeField, x: f32, z: f32) -> f32 {
    let tank = &field.tank;
    x.min(tank.length_x - x).min(z).min(tank.depth_z - z)
}

impl VisualRockOptions {
    /// How far a place is under the foot of the rock or in the glass: more than 0 there (m).
    fn cut_off(&self, field: &AquascapeField, p: [f32; 3]) -> f32 {
        let foot = self.foot_y(field, p[0], p[2]) - p[1];
        foot.max(GLASS_GAP_M - to_glass(field, p[0], p[2]))
    }

    /// Height at which the rock over `(x, z)` is closed at its foot (m).
    fn foot_y(&self, field: &AquascapeField, x: f32, z: f32) -> f32 {
        /// Over this width the pit fades out (m).
        const EDGE_M: f32 = 0.01;
        /// This near to the glass one sees the rock down through the sand (m).
        const AT_GLASS_M: f32 = 0.010;
        if to_glass(field, x, z) < AT_GLASS_M {
            return field.bed.plenum_height_m - FOOT_M;
        }
        let bared = self.bared.iter().map(|b| {
            let inside = b.radius_m - (x - b.at[0]).hypot(z - b.at[1]);
            b.depth_m * (inside / EDGE_M).clamp(0.0, 1.0)
        });
        let bared = bared.fold(0.0, f32::max);
        field.sand_height(x, z) - FOOT_M - bared
    }
}

impl Default for VisualRockOptions {
    fn default() -> Self {
        Self {
            cell_m: 0.0012,
            brick: 8,
            detail: 1.0,
            bared: Vec::new(),
        }
    }
}

/// Further from the surface than this no detail is worked out (m).
const DETAIL_NEAR_M: f32 = 0.0085;
/// The farthest that detail moves the surface (m).
const MOST_DETAIL_M: f32 = DEEPEST_M;
/// Detail starts this far above the foot of the rock, and is complete after the next distance (m), so that rock
/// stays sealed into the sand.
const SEAL_M: f32 = 0.001;
const SEAL_FADE_M: f32 = 0.006;
/// Rock thinner than this (m) gets the least detail: this share.
const THIN_M: f32 = 0.0015;
const THIN_DETAIL: f32 = 0.2;
/// Mixed into the seed of the rock for the detail.
const DETAIL_SALT: u32 = 0x0ca1_c17e;
/// Step for the slope of the distance (m).
const SLOPE_M: f32 = 0.001;
/// How much farther than the size of a brick the surface can be from its middle: the distances are not exact where
/// the shape is bent.
const BAND: f32 = 1.6;
/// Taken for the distance in bricks that the surface does not come near (m).
const FAR_M: f32 = 0.02;
/// How closed in a point is, is looked up at so many places in front of it, this far apart (m).
const SHADE_LOOKS: usize = 5;
const SHADE_STEP_M: f32 = 0.0018;
/// Faces that close the rock off at the sand are left out: this near above the sand (m), facing down (y of the
/// normal).
const CAP_M: f32 = 0.0005;
const CAP_DOWN: f32 = -0.75;
/// Vertices closer than this are one, in cells.
const WELD: f32 = 0.05;
/// Smoothing after Taubin (1995): a step in, and a slightly larger one out again, so that nothing shrinks.
const TAUBIN: [f32; 2] = [0.5, -0.53];
const SMOOTHED: usize = 1;
/// The normals drawn: so much of those of the faces, and of those of the distance field.
const NORMAL_MIX: [f32; 2] = [0.7, 0.3];

/// Probe depths of the rock thickness estimate (m). The deepest one bounds
/// [`crate::RockAttachment::PIT_FULL_DEPTH_RANGE_MM`].
const THICKNESS_PROBES_M: [f32; 2] = [0.005, 0.009];

/// Fine signed distance used for the visual rock: simulation rock SDF clipped at the sand
/// (as the simulation mesh is), plus erosion detail.
pub fn visual_rock_sdf(field: &AquascapeField, p: [f32; 3], opts: &VisualRockOptions) -> f32 {
    let d_rock = field.eval_rock_sdf(p);
    let ys = opts.foot_y(field, p[0], p[2]);
    let cut = opts.cut_off(field, p);
    let d_sim = d_rock.max(cut);
    // Detail only matters near the surface; fade it out right at the sand line so rock bases
    // stay sealed into the bed.
    if d_sim.abs() > DETAIL_NEAR_M {
        return d_sim;
    }
    let fade = ((p[1] - ys - SEAL_M) / SEAL_FADE_M).clamp(0.0, 1.0);
    // Pits and cavities would eat through thin rock and leave lobes hanging by threads, so
    // carve less where the rock is thin: probe the simulated rock 5 and 9 mm inward along its
    // normal; the deepest probe says how thick the rock behind `p` is.
    let e = SLOPE_M;
    let g = [
        field.eval_rock_sdf([p[0] + e, p[1], p[2]]) - d_rock,
        field.eval_rock_sdf([p[0], p[1] + e, p[2]]) - d_rock,
        field.eval_rock_sdf([p[0], p[1], p[2] + e]) - d_rock,
    ];
    let gl = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-9);
    let mut depth = 0.0f32;
    for l in THICKNESS_PROBES_M {
        let q = [
            p[0] - g[0] / gl * l,
            p[1] - g[1] / gl * l,
            p[2] - g[2] / gl * l,
        ];
        depth = depth.max(-field.eval_rock_sdf(q));
    }
    let full = field.attachment.pit_full_depth_mm * 1e-3;
    let thin = ((depth - THIN_M) / (full - THIN_M)).clamp(THIN_DETAIL, 1.0);
    let seed = (field.seed as u32) ^ DETAIL_SALT;
    rock_detail::with_relief(p, d_rock, seed, opts.detail * fade * thin).max(cut)
}

/// The signed distance on a fine grid, worked out only in the bricks that the surface passes through.
///
/// Distances to the simulated rock jump where loose lobes were cut off it, so how far a brick is from the surface is
/// only a first guess at which are needed. [`Bricks::seal`] finds the others: the surface never ends at the side of a
/// brick.
struct Bricks<'a> {
    field: &'a AquascapeField,
    opts: &'a VisualRockOptions,
    /// Cells along the side of a brick, their size (m), and the height of the lowest nodes (m).
    b: usize,
    ds: f32,
    y0: f32,
    /// Nodes and bricks along each axis.
    n: [usize; 3],
    nb: [usize; 3],
    /// Distances at the nodes of a brick, those on all its sides included, if they were worked out.
    fine: Vec<Option<Vec<f32>>>,
    /// Whether the middle of a brick is in the rock.
    inside: Vec<bool>,
}

impl<'a> Bricks<'a> {
    fn new(field: &'a AquascapeField, opts: &'a VisualRockOptions) -> Self {
        let tank = field.tank;
        let ds = opts.cell_m;
        let b = opts.brick.max(2);
        // Further down by whole bricks at the glass and where sand was dug away, so that the rest is meshed the same
        let brick_m = b as f32 * ds;
        let bared = opts.bared.iter().map(|b| b.depth_m);
        let bared = bared.fold(field.bed.buried_m(), f32::max);
        let top = field.bed.plenum_height_m + field.bed.buried_m();
        let y0 = top - (bared / brick_m).ceil() * brick_m;
        let size = [tank.length_x, tank.water_surface_y - y0, tank.depth_z];
        let n = size.map(|l| (l / ds).ceil() as usize + 1);
        let nb = n.map(|n| (n - 1).div_ceil(b));
        let mut bricks = Self {
            field,
            opts,
            b,
            ds,
            y0,
            n,
            nb,
            fine: Vec::new(),
            inside: Vec::new(),
        };
        let all = 0..nb[0] * nb[1] * nb[2];
        let middle: Vec<f32> = (all.clone().into_par_iter())
            .map(|bi| {
                let c = bricks.node(bricks.first_node(bi).map(|g| g + b / 2));
                field.eval_rock_sdf(c).max(opts.cut_off(field, c))
            })
            .collect();
        let band = brick_m * BAND + MOST_DETAIL_M * opts.detail + ds;
        bricks.inside = middle.iter().map(|d| *d < 0.0).collect();
        bricks.fine = vec![None; middle.len()];
        bricks.work_out(
            &all.filter(|bi| middle[*bi].abs() < band)
                .collect::<Vec<_>>(),
        );
        bricks.seal();
        bricks
    }

    fn node(&self, g: [usize; 3]) -> [f32; 3] {
        let [x, y, z] = g.map(|g| g as f32 * self.ds);
        [x, self.y0 + y, z]
    }

    fn number(&self, at: [usize; 3]) -> usize {
        at[0] + self.nb[0] * (at[1] + self.nb[1] * at[2])
    }

    fn place(&self, bi: usize) -> [usize; 3] {
        let [x, y, _] = self.nb;
        [bi % x, bi / x % y, bi / (x * y)]
    }

    fn first_node(&self, bi: usize) -> [usize; 3] {
        self.place(bi).map(|i| i * self.b)
    }

    /// Number of a node within its brick.
    fn local(&self, l: [usize; 3]) -> usize {
        l[0] + (self.b + 1) * (l[1] + (self.b + 1) * l[2])
    }

    fn work_out(&mut self, which: &[usize]) {
        let this = &*self;
        let side = this.b + 1;
        let sampled: Vec<Vec<f32>> = which
            .par_iter()
            .map(|&bi| {
                let first = this.first_node(bi);
                let at = |i: usize| [i % side, i / side % side, i / (side * side)];
                (0..side * side * side)
                    .map(|i| {
                        let l = at(i);
                        let p = this.node(std::array::from_fn(|a| first[a] + l[a]));
                        visual_rock_sdf(this.field, p, this.opts)
                    })
                    .collect()
            })
            .collect();
        for (&bi, v) in which.iter().zip(sampled) {
            self.fine[bi] = Some(v);
        }
    }

    /// Work out more bricks until none that was left out has surface in it.
    fn seal(&mut self) {
        loop {
            let missing: Vec<usize> = (0..self.fine.len())
                .into_par_iter()
                .filter(|&bi| self.fine[bi].is_none() && self.is_entered(bi))
                .collect();
            if missing.is_empty() {
                return;
            }
            self.work_out(&missing);
        }
    }

    /// Whether what is around a brick that was left out is not all on the same side of the surface as its middle.
    fn is_entered(&self, bi: usize) -> bool {
        let (at, inside) = (self.place(bi), self.inside[bi]);
        for k in 0..27usize {
            let off = [k % 3, k / 3 % 3, k / 9];
            let next: [usize; 3] = std::array::from_fn(|a| (at[a] + off[a]).wrapping_sub(1));
            if k == 13 || (0..3).any(|a| next[a] >= self.nb[a]) {
                continue;
            }
            let q = self.number(next);
            let Some(v) = &self.fine[q] else {
                if self.inside[q] != inside {
                    return true;
                }
                continue;
            };
            // The nodes the two share
            let [x, y, z] = off.map(|o| match o {
                0 => self.b..=self.b,
                1 => 0..=self.b,
                _ => 0..=0,
            });
            for l2 in z {
                for l1 in y.clone() {
                    for l0 in x.clone() {
                        if (v[self.local([l0, l1, l2])] < 0.0) != inside {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// The bricks that hold a node, and its number in each.
    fn holders(&self, g: [usize; 3]) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..8usize).filter_map(move |k| {
            let mut at = [0; 3];
            let mut l = [0; 3];
            for a in 0..3 {
                let back = k >> a & 1;
                at[a] = (g[a] / self.b).checked_sub(back)?;
                l[a] = g[a] - at[a] * self.b;
                if at[a] >= self.nb[a] || l[a] > self.b {
                    return None;
                }
            }
            Some((self.number(at), self.local(l)))
        })
    }

    fn at(&self, g: [usize; 3]) -> f32 {
        let at: [usize; 3] = std::array::from_fn(|a| (g[a] / self.b).min(self.nb[a] - 1));
        let bi = self.number(at);
        match &self.fine[bi] {
            Some(v) => v[self.local(std::array::from_fn(|a| g[a] - at[a] * self.b))],
            None if self.inside[bi] => -FAR_M,
            None => FAR_M,
        }
    }

    /// Between the nodes.
    fn between(&self, p: [f32; 3]) -> f32 {
        let p = [p[0], p[1] - self.y0, p[2]];
        let f: [f32; 3] =
            std::array::from_fn(|a| (p[a] / self.ds).clamp(0.0, (self.n[a] - 2) as f32));
        let g = f.map(|f| f as usize);
        let corners = CORNERS.map(|o| self.at(std::array::from_fn(|a| g[a] + o[a])));
        trilinear(&corners, std::array::from_fn(|a| f[a] - g[a] as f32))
    }

    /// Cut away rock lobes that the relief left hanging by hair-thin necks (or that only graze other rock): seen from
    /// most angles they float in the water. This is done before the surface is drawn, so the cut is closed.
    fn cut_loose_lobes(&mut self) {
        if let Some(cut) = self.loose_lobes() {
            self.cut(cut);
            self.seal();
        }
    }

    /// The nodes of the lobes to cut away.
    fn loose_lobes(&self) -> Option<Vec<[usize; 3]>> {
        use crate::support::{self, DETACHED, NOT_ROCK, SKIN, SUPPORTED};
        // Core depth, as for the simulation rock (`support`): lobes on necks thinner than about
        // `visual_neck_cutoff_mm` are cut. At least half the node spacing, so neighbouring core
        // balls touch.
        let core = (self.field.attachment.visual_neck_cutoff_mm * 0.5e-3).max(0.5 * self.ds);
        let [nx, ny, nz] = self.n;
        let slices: Vec<Vec<u8>> = (0..nz)
            .into_par_iter()
            .map(|k| {
                let mut out = vec![NOT_ROCK; nx * ny];
                for i in 0..nx {
                    let ys = (self.field).sand_height(i as f32 * self.ds, k as f32 * self.ds);
                    for j in 0..ny {
                        let v = self.at([i, j, k]);
                        // The rock is clipped 2 mm below the sand, so its lowest core sits about `core` above that
                        let low = self.y0 + j as f32 * self.ds <= ys + core + 2.0 * self.ds;
                        out[i + nx * j] = match v {
                            v if v >= 0.0 => NOT_ROCK,
                            v if v >= -core => SKIN,
                            _ if low => SUPPORTED,
                            _ => DETACHED,
                        };
                    }
                }
                out
            })
            .collect();
        let mut label = slices.concat();
        let remove = support::detached_removal_mask(self.n, &mut label)?;
        let cut: Vec<[usize; 3]> = (0..remove.len())
            .filter(|&id| remove[id])
            .map(|id| [id % nx, id / nx % ny, id / (nx * ny)])
            .collect();
        if std::env::var_os("REEF_DEBUG_LOBES").is_some() {
            let loose = label.iter().filter(|&&l| l == DETACHED).count();
            eprintln!(
                "visual rock: {loose} detached core nodes, {} cut",
                cut.len()
            );
        }
        Some(cut)
    }

    /// Turn nodes in rock into water.
    fn cut(&mut self, cut: Vec<[usize; 3]>) {
        let mut whole: Vec<usize> = cut
            .iter()
            .flat_map(|g| self.holders(*g))
            .map(|(bi, _)| bi)
            .filter(|bi| self.fine[*bi].is_none())
            .collect();
        whole.sort_unstable();
        whole.dedup();
        self.work_out(&whole);
        for g in cut {
            let holders: Vec<_> = self.holders(g).collect();
            for (bi, l) in holders {
                if let Some(v) = &mut self.fine[bi] {
                    v[l] = v[l].abs().max(0.5 * self.ds);
                }
            }
        }
    }
}

/// Corners of a cell, x fastest, and its edges.
const CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];
const EDGES: [[usize; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn trilinear(v: &[f32; 8], t: [f32; 3]) -> f32 {
    let row = |i: usize| lerp(v[i], v[i + 1], t[0]);
    lerp(lerp(row(0), row(2), t[1]), lerp(row(4), row(6), t[1]), t[2])
}

/// Extract the visual rock surface with Surface Nets on a narrow-band fine grid.
/// Normals point out of the rock; `colors[0]` holds cavity occlusion, `uv`/`uv2` are left
/// at zero for the caller.
pub fn build_visual_rock_mesh(field: &AquascapeField, opts: &VisualRockOptions) -> ProcMesh {
    let mut bricks = Bricks::new(field, opts);
    bricks.cut_loose_lobes();
    let (ds, y0, n, b) = (bricks.ds, bricks.y0, bricks.n, bricks.b);
    let drawn: Vec<usize> = (0..bricks.fine.len())
        .filter(|&bi| bricks.fine[bi].is_some())
        .collect();
    let range = |bi: usize, a: usize| {
        let first = bricks.first_node(bi)[a];
        first..(first + b).min(n[a] - 1)
    };
    let cell_id = |[i, j, k]: [usize; 3]| i + (n[0] - 1) * (j + (n[1] - 1) * k);

    // One vertex in each cell that the surface passes through, with how open it is there: looking out along the normal
    // through the distances. Holes and gaps between knobs get dark insides, too small for shading on the screen.
    type CellVerts = Vec<(usize, [f32; 3], [f32; 3], f32)>;
    let placed: Vec<CellVerts> = drawn
        .par_iter()
        .map(|&bi| {
            let mut out = Vec::new();
            for k in range(bi, 2) {
                for j in range(bi, 1) {
                    for i in range(bi, 0) {
                        let v = CORNERS.map(|o| bricks.at([i + o[0], j + o[1], k + o[2]]));
                        let within = v.iter().filter(|v| **v < 0.0).count();
                        if within == 0 || within == 8 {
                            continue;
                        }
                        let mut sum = [0.0f32; 3];
                        let mut count = 0.0;
                        for [a, e] in EDGES {
                            if (v[a] < 0.0) != (v[e] < 0.0) {
                                let t = (v[a] / (v[a] - v[e])).clamp(0.0, 1.0);
                                for d in 0..3 {
                                    sum[d] += lerp(CORNERS[a][d] as f32, CORNERS[e][d] as f32, t);
                                }
                                count += 1.0;
                            }
                        }
                        let f = sum.map(|s| s / count);
                        let p = [
                            (i as f32 + f[0]) * ds,
                            y0 + (j as f32 + f[1]) * ds,
                            (k as f32 + f[2]) * ds,
                        ];
                        let along = |axis: usize| {
                            let [mut low, mut high] = [f; 2];
                            (low[axis], high[axis]) = (0.0, 1.0);
                            trilinear(&v, high) - trilinear(&v, low)
                        };
                        let normal = normalize([along(0), along(1), along(2)]);
                        let (mut shut, mut weight) = (0.0f32, 0.0f32);
                        for step in 1..=SHADE_LOOKS {
                            let h = step as f32 * SHADE_STEP_M;
                            let q = std::array::from_fn(|a| p[a] + normal[a] * h);
                            let w = 1.0 / step as f32;
                            shut += w * ((h - bricks.between(q)) / h).clamp(0.0, 1.0);
                            weight += w;
                        }
                        let open = (1.0 - shut / weight).clamp(0.0, 1.0);
                        out.push((cell_id([i, j, k]), p, normal, open));
                    }
                }
            }
            out
        })
        .collect();
    let mut mesh = ProcMesh::default();
    let mut cell_vert = std::collections::HashMap::new();
    for (id, p, normal, open) in placed.into_iter().flatten() {
        let v = mesh.push_vertex(p, normal, [0.0; 2], [0.0; 2], [open, open, open, 1.0]);
        cell_vert.insert(id, v);
    }

    // A face across each edge between nodes of which one is in the rock. Each axis comes with the cells around it.
    const AROUND: [[[usize; 3]; 4]; 3] = [
        [[0, 1, 1], [0, 0, 1], [0, 0, 0], [0, 1, 0]],
        [[1, 0, 1], [1, 0, 0], [0, 0, 0], [0, 0, 1]],
        [[1, 1, 0], [0, 1, 0], [0, 0, 0], [1, 0, 0]],
    ];
    let faces: Vec<Vec<[u32; 4]>> = drawn
        .par_iter()
        .map(|&bi| {
            let mut out = Vec::new();
            for k in range(bi, 2) {
                for j in range(bi, 1) {
                    for i in range(bi, 0) {
                        let g = [i, j, k];
                        let within = bricks.at(g) < 0.0;
                        for (axis, cells) in AROUND.iter().enumerate() {
                            let mut next = g;
                            next[axis] += 1;
                            if within == (bricks.at(next) < 0.0) {
                                continue;
                            }
                            let vert = |back: &[usize; 3]| {
                                let [a, b, c] = std::array::from_fn(|a| g[a].checked_sub(back[a]));
                                cell_vert.get(&cell_id([a?, b?, c?])).copied()
                            };
                            let [Some(p), Some(q), Some(r), Some(s)] =
                                [0, 1, 2, 3].map(|c| vert(&cells[c]))
                            else {
                                continue;
                            };
                            // They wind counter-clockwise about the axis, seen from its far end
                            out.push(if within { [p, q, r, s] } else { [p, s, r, q] });
                        }
                    }
                }
            }
            out
        })
        .collect();
    for q in faces.into_iter().flatten() {
        let p = q.map(|v| mesh.positions[v as usize]);
        let c: [f32; 3] = std::array::from_fn(|a| 0.25 * p.iter().map(|p| p[a]).sum::<f32>());
        let (one, other) = (mesh.normals[q[0] as usize], mesh.normals[q[2] as usize]);
        let normal = normalize(add(one, other));
        if normal[1] < CAP_DOWN && c[1] < opts.foot_y(field, c[0], c[2]) + FOOT_M + CAP_M {
            continue;
        }
        // Split along the shorter diagonal (fewer folded triangles)
        let split = if length(sub(p[0], p[2])) <= length(sub(p[1], p[3])) {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 1, 3, 1, 2, 3]
        };
        mesh.indices.extend(split.map(|c: usize| q[c]));
    }
    smooth_and_renormal(&mut mesh, SMOOTHED, ds);
    drop_floating_fragments(&mut mesh, field, ds);
    mesh
}

/// Remove mesh pieces that touch neither the sand nor other rock: erosion detail can pinch off
/// millimetre crumbs that would otherwise hang in the water.
fn drop_floating_fragments(mesh: &mut ProcMesh, field: &AquascapeField, cell_m: f32) {
    let n = mesh.positions.len();
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn find(p: &mut [u32], mut i: u32) -> u32 {
        while p[i as usize] != i {
            p[i as usize] = p[p[i as usize] as usize];
            i = p[i as usize];
        }
        i
    }
    fn union(p: &mut [u32], a: u32, b: u32) {
        let (ra, rb) = (find(p, a), find(p, b));
        if ra != rb {
            p[rb as usize] = ra;
        }
    }
    // Weld coincident vertices (brick seams) so pieces split only where the surface does.
    let q = 1.0 / (cell_m * WELD);
    let mut welded = std::collections::HashMap::with_capacity(n);
    for (i, p) in mesh.positions.iter().enumerate() {
        let key = [
            (p[0] * q).round() as i32,
            (p[1] * q).round() as i32,
            (p[2] * q).round() as i32,
        ];
        let first = *welded.entry(key).or_insert(i as u32);
        union(&mut parent, first, i as u32);
    }
    for t in mesh.indices.chunks(3) {
        union(&mut parent, t[0], t[1]);
        union(&mut parent, t[0], t[2]);
    }
    let mut lowest_gap = vec![f32::MAX; n];
    for i in 0..n {
        let r = find(&mut parent, i as u32) as usize;
        let p = mesh.positions[i];
        let gap = p[1] - field.sand_height(p[0], p[2]);
        lowest_gap[r] = lowest_gap[r].min(gap);
    }
    let rest_gap = 2.0 * cell_m;
    let mut kept = Vec::with_capacity(mesh.indices.len());
    for t in mesh.indices.chunks(3) {
        let r = find(&mut parent, t[0]) as usize;
        if lowest_gap[r] <= rest_gap {
            kept.extend_from_slice(t);
        }
    }
    mesh.indices = kept;
}

/// Wear off thorns and the edges of thin sheets, which hollows leave where they nearly meet: what stands out from the
/// middle of its neighbours by much of a cell moves there, time and again.
fn wear_spikes(at: &mut [[f32; 3]], adj: &[Vec<u32>], cell_m: f32) {
    const ROUNDS: usize = 8;
    /// By how much of a cell.
    const OUT: f32 = 0.45;
    for _ in 0..ROUNDS {
        let src = at.to_vec();
        at.par_iter_mut().zip(adj).for_each(|(p, near)| {
            if near.is_empty() {
                return;
            }
            let sum = near.iter().fold([0.0; 3], |s, j| add(s, src[*j as usize]));
            let middle = sum.map(|s| s / near.len() as f32);
            if length(sub(*p, middle)) > OUT * cell_m {
                *p = middle;
            }
        });
    }
}

/// Taubin (λ|μ) smoothing to take the grid staircase off carved hole rims without shrinking
/// the surface, then area-weighted face normals blended with the field normals.
fn smooth_and_renormal(mesh: &mut ProcMesh, iterations: usize, cell_m: f32) {
    let n = mesh.positions.len();
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for t in mesh.indices.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if !adj[a as usize].contains(&b) {
                adj[a as usize].push(b);
            }
            if !adj[b as usize].contains(&a) {
                adj[b as usize].push(a);
            }
        }
    }
    wear_spikes(&mut mesh.positions, &adj, cell_m);
    for _ in 0..iterations {
        for factor in TAUBIN {
            let src = mesh.positions.clone();
            mesh.positions
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, p)| {
                    let nb = &adj[i];
                    if nb.is_empty() {
                        return;
                    }
                    let mut c = [0.0f32; 3];
                    for &j in nb {
                        let q = src[j as usize];
                        c = [c[0] + q[0], c[1] + q[1], c[2] + q[2]];
                    }
                    let inv = 1.0 / nb.len() as f32;
                    for k in 0..3 {
                        p[k] += factor * (c[k] * inv - src[i][k]);
                    }
                });
        }
    }
    // Blur the cavity occlusion over the surface so single-vertex pits don't show as facets
    for _ in 0..2 {
        let src: Vec<f32> = mesh.colors.iter().map(|c| c[0]).collect();
        for (i, c) in mesh.colors.iter_mut().enumerate() {
            let nb = &adj[i];
            let mut sum = src[i];
            for &j in nb {
                sum += src[j as usize];
            }
            let v = sum / (nb.len() + 1) as f32;
            *c = [v, v, v, 1.0];
        }
    }
    let mut acc = vec![[0.0f32; 3]; n];
    for t in mesh.indices.chunks(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let e1 = crate::proc_mesh::sub(mesh.positions[b], mesh.positions[a]);
        let e2 = crate::proc_mesh::sub(mesh.positions[c], mesh.positions[a]);
        let f = crate::proc_mesh::cross(e1, e2);
        for v in [a, b, c] {
            acc[v] = [acc[v][0] + f[0], acc[v][1] + f[1], acc[v][2] + f[2]];
        }
    }
    for (i, nrm) in mesh.normals.iter_mut().enumerate() {
        let f = normalize(acc[i]);
        // Faces are oriented to the field normals, so the two agree in sign
        *nrm = normalize([
            f[0] * NORMAL_MIX[0] + nrm[0] * NORMAL_MIX[1],
            f[1] * NORMAL_MIX[0] + nrm[1] * NORMAL_MIX[1],
            f[2] * NORMAL_MIX[0] + nrm[2] * NORMAL_MIX[1],
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AquascapeConfig, JaubertBedConfig, TankDimensions};

    #[test]
    fn visual_rock_stays_close_to_the_simulated_surface() {
        let tank = TankDimensions::default();
        let bed = JaubertBedConfig::default();
        let field = AquascapeField::from_config(tank, bed, &AquascapeConfig::default());
        let opts = VisualRockOptions {
            cell_m: 0.003,
            ..Default::default()
        };
        let mesh = build_visual_rock_mesh(&field, &opts);
        mesh.validate().unwrap();
        assert!(mesh.indices.len() > 30_000, "{}", mesh.indices.len());
        // Every visual vertex lies within the detail band of the simulated rock surface
        // except where a lobe hanging by a thin neck was cut away (a few cut faces)
        let mut worst = 0.0f32;
        let mut at = [0.0; 3];
        let (mut sampled, mut strays, mut hollow) = (0usize, 0usize, 0usize);
        for p in mesh.positions.iter().step_by(7) {
            let d = field.eval_rock_sdf(*p);
            let e = d.abs().min((field.sand_height(p[0], p[2]) - p[1]).abs());
            sampled += 1;
            strays += (e > DEEPEST_M + 0.0005) as usize;
            hollow += (e > 0.0055) as usize;
            if e > worst {
                worst = e;
                at = *p;
            }
        }
        println!("{strays} of {sampled} sampled vertices outside the detail band");
        println!("worst {worst} at {at:?} d_rock {}", field.eval_rock_sdf(at));
        let deep = mesh
            .positions
            .iter()
            .filter(|p| field.eval_rock_sdf(**p) < -0.0015)
            .count();
        let proud = mesh
            .positions
            .iter()
            .filter(|p| field.eval_rock_sdf(**p) > 0.001)
            .count();
        println!(
            "verts {} deep {} proud {}",
            mesh.positions.len(),
            deep,
            proud
        );
        assert!(
            strays * 100 < sampled,
            "{strays} of {sampled} visual vertices stray from the simulated rock"
        );
        assert!(
            hollow * 8 < sampled,
            "{hollow} of {sampled} visual vertices lie in deep hollows"
        );
        assert!(
            worst < 0.012,
            "visual surface strays {worst} m from the simulated rock"
        );
    }

    #[test]
    fn drawn_rock_has_no_holes() {
        use crate::config::AquascapePreset::*;
        // All the rocks at once, each with cells coarser than in a tank, which leave the same holes
        let rocks = [CentralBommie, TwinIslandCanyon, ReefSlopeLedge];
        rocks.into_par_iter().for_each(|preset| {
            let field = AquascapeField::from_config(
                TankDimensions::default(),
                JaubertBedConfig::default(),
                &AquascapeConfig {
                    preset,
                    ..Default::default()
                },
            );
            let opts = VisualRockOptions {
                cell_m: 0.0024,
                ..Default::default()
            };
            let mesh = build_visual_rock_mesh(&field, &opts);
            let mut faces = std::collections::HashMap::new();
            for t in mesh.indices.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *faces.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            // It is open below, under the sand
            let over = |v: u32| {
                let p = mesh.positions[v as usize];
                p[1] > field.sand_height(p[0], p[2]) + 2.0 * opts.cell_m
            };
            let open = faces.iter().filter(|(e, n)| **n == 1 && over(e.0));
            assert_eq!(open.count(), 0, "open edges of {preset:?}");
        });
    }

    #[test]
    fn visual_rock_has_no_floating_fragments() {
        let field = AquascapeField::from_config(
            TankDimensions::default(),
            JaubertBedConfig::default(),
            &AquascapeConfig::default(),
        );
        let opts = VisualRockOptions {
            cell_m: 0.003,
            ..Default::default()
        };
        let mesh = build_visual_rock_mesh(&field, &opts);
        let n = mesh.positions.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let mut welded = std::collections::HashMap::new();
        for (i, p) in mesh.positions.iter().enumerate() {
            let key = [
                (p[0] * 1e4) as i32,
                (p[1] * 1e4) as i32,
                (p[2] * 1e4) as i32,
            ];
            let first = *welded.entry(key).or_insert(i);
            let (a, b) = (find(&mut parent, first), find(&mut parent, i));
            parent[b] = a;
        }
        for t in mesh.indices.chunks(3) {
            let a = find(&mut parent, t[0] as usize);
            for &v in &t[1..] {
                let b = find(&mut parent, v as usize);
                parent[b] = a;
            }
        }
        // Lowest point of each connected piece of the mesh, relative to the sand under it.
        let mut used = vec![false; n];
        for &v in &mesh.indices {
            used[v as usize] = true;
        }
        let mut lowest = std::collections::HashMap::new();
        for (i, p) in mesh.positions.iter().enumerate() {
            if !used[i] {
                continue;
            }
            let r = find(&mut parent, i);
            let gap = p[1] - field.sand_height(p[0], p[2]);
            let e = lowest.entry(r).or_insert((f32::MAX, 0usize));
            e.0 = e.0.min(gap);
            e.1 += 1;
        }
        let floating: Vec<_> = lowest.values().filter(|(gap, _)| *gap > 0.0061).collect();
        println!("{} mesh pieces, floating: {:?}", lowest.len(), floating);
        assert!(floating.is_empty(), "floating rock fragments: {floating:?}");
    }
}
