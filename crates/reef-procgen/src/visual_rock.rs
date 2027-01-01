//! Render-only high-resolution live rock surface.
//!
//! The simulation meshes the rock on a 5 mm grid, which is right for patch ecology but turns
//! every rock into smooth rounded lumps. Real live rock (dead coral limestone, worked over by
//! boring sponges, worms and bivalves) is knobby and riddled with round bore holes and
//! cavities. Here we add that erosion on top of the simulation's signed distance field and
//! re-extract the surface on a fine grid. The added detail stays within a few millimetres of
//! the simulated surface, so snails crawling the 5 mm patch graph still sit on the rock.
//!
//! Detail, all in metres of the signed distance (positive = outside rock):
//! - bore holes: spheres subtracted at Worley feature points (two size classes), so holes
//!   have crisp round rims like sponge and worm borings;
//! - knobby nodules (encrusting coralline / coral knobs) as Worley domes;
//! - fine fractal roughness.

use rayon::prelude::*;
use reef_kernels::sdf_math::{fbm_3d, hash3, hash_f32, hash_u32};

use crate::aquascape::{AquascapeField, FOOT_M};
use crate::proc_mesh::{normalize, ProcMesh};

/// Fine-grid meshing options.
#[derive(Clone, Debug)]
pub struct VisualRockOptions {
    /// Fine grid spacing (m).
    pub cell_m: f32,
    /// Fine cells per refinement brick edge.
    pub brick: usize,
    /// Scale of all erosion detail (1 = default).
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
            cell_m: 0.0016,
            brick: 6,
            detail: 1.0,
            bared: Vec::new(),
        }
    }
}

/// Worley nearest feature: returns (distance, feature hash) in cell units.
fn worley_feature(x: f32, y: f32, z: f32, seed: u32) -> (f32, u32) {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let mut best = f32::MAX;
    let mut best_h = 0u32;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (cx, cy, cz) = (ix + dx, iy + dy, iz + dz);
                let h0 = hash3(cx, cy, cz, seed);
                let h1 = hash_u32(h0 ^ 0x9e37_79b9);
                let h2 = hash_u32(h1 ^ 0x85eb_ca6b);
                let vx = cx as f32 + hash_f32(h0) - x;
                let vy = cy as f32 + hash_f32(h1) - y;
                let vz = cz as f32 + hash_f32(h2) - z;
                let d2 = vx * vx + vy * vy + vz * vz;
                if d2 < best {
                    best = d2;
                    best_h = hash_u32(h2 ^ 0x27d4_eb2f);
                }
            }
        }
    }
    (best.sqrt(), best_h)
}

/// Allowance for how far the detail moves the surface, with detail 1 (m).
const MOST_DETAIL_M: f32 = 0.005;

/// Knobs of coralline algae and corals, one in each cell of noise.
mod knobs {
    pub const CELL_M: f32 = 0.0062;
    pub const SALT: u32 = 0x51;
    /// How wide they are, in cells.
    pub const WIDE: f32 = 0.75;
    /// How high the highest are (m), the lowest relative to them, and what chance adds.
    pub const HIGH_M: f32 = 0.0016;
    pub const LEAST: f32 = 0.6;
    pub const MORE: f32 = 0.4;
}

/// Fine roughness: noise at three scales, the largest of this size (m).
mod rough {
    pub const CELL_M: f32 = 0.0022;
    pub const OCTAVES: u32 = 3;
    pub const SALT: u32 = 0x77;
    pub const HIGH_M: f32 = 0.00045;
}

/// Cavities where noise is higher than `FROM`: how much deeper for each unit of noise (in cells), and at most (m).
mod cavities {
    pub const CELL_M: f32 = 0.010;
    pub const OCTAVES: u32 = 3;
    pub const SALT: u32 = 0xca;
    /// Another place in the noise than the others.
    pub const AT: [f32; 3] = [3.1, -7.7, 1.3];
    pub const FROM: f32 = 0.22;
    pub const STEEP: f32 = 0.55;
    pub const DEEP_M: f32 = 0.0045;
}

/// Round holes: one in some of the cells of noise.
struct Holes {
    cell_m: f32,
    salt: u32,
    /// The share of the cells that have one.
    share: f32,
    /// Radius of the smallest, and how much wider they can be (m).
    radius_m: f32,
    wider_m: f32,
}

/// Bore holes of sponges and worms.
const BORES: Holes = Holes {
    cell_m: 0.008,
    salt: 0xb0,
    share: 0.7,
    radius_m: 0.0013,
    wider_m: 0.0017,
};
/// Small pores.
const PORES: Holes = Holes {
    cell_m: 0.004,
    salt: 0x5c,
    share: 0.55,
    radius_m: 0.0006,
    wider_m: 0.0005,
};
/// Holes are no deeper than so many times their radius.
const HOLE_DEEP: f32 = 1.5;

/// Further from the surface than this no detail is worked out (m).
const DETAIL_NEAR_M: f32 = 0.012;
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
/// How closed in a point is, is looked up at so many places in front of it, this many cells apart.
const SHADE_LOOKS: usize = 5;
const SHADE_STEP: f32 = 1.1;
/// Faces that close the rock off at the sand are left out: this near above the sand (m), facing down (y of the
/// normal).
const CAP_M: f32 = 0.0005;
const CAP_DOWN: f32 = -0.75;
/// Vertices closer than this are one, in cells.
const WELD: f32 = 0.05;
/// Smoothing after Taubin (1995): a step in, and a slightly larger one out again, so that nothing shrinks.
const TAUBIN: [f32; 2] = [0.5, -0.53];
/// The normals drawn: so much of those of the faces, and of those of the distance field.
const NORMAL_MIX: [f32; 2] = [0.7, 0.3];

/// Largest outward displacement the detail can add (m); used to size the refinement band.
pub fn max_detail_m(opts: &VisualRockOptions) -> f32 {
    MOST_DETAIL_M * opts.detail
}

/// Erosion detail added to the simulation SDF at `p` (m, positive = carve away).
pub fn erosion_detail(p: [f32; 3], d_sim: f32, seed: u32, opts: &VisualRockOptions) -> f32 {
    let k = opts.detail;
    if k <= 0.0 {
        return d_sim;
    }
    let mut d = d_sim;
    // Noise in cells of `cell_m`: the distance to the nearest of points strewn about, and its hash
    let points = |cell_m: f32, salt: u32| {
        worley_feature(p[0] / cell_m, p[1] / cell_m, p[2] / cell_m, seed ^ salt)
    };
    let (f, h) = points(knobs::CELL_M, knobs::SALT);
    let r = (f / knobs::WIDE).min(1.0);
    let knob = (1.0 - r * r).powi(2) * (knobs::LEAST + knobs::MORE * hash_f32(h));
    d -= knobs::HIGH_M * k * knob;
    d += rough::HIGH_M
        * k
        * fbm_3d(
            p[0] / rough::CELL_M,
            p[1] / rough::CELL_M,
            p[2] / rough::CELL_M,
            rough::OCTAVES,
            seed ^ rough::SALT,
        );
    // Irregular solution cavities and channels: where band-limited noise is high the
    // limestone is eaten away (connected, tunnel-like voids)
    let c = fbm_3d(
        p[0] / cavities::CELL_M + cavities::AT[0],
        p[1] / cavities::CELL_M + cavities::AT[1],
        p[2] / cavities::CELL_M + cavities::AT[2],
        cavities::OCTAVES,
        seed ^ cavities::SALT,
    );
    let cav = (c - cavities::FROM) * cavities::CELL_M * cavities::STEEP * k;
    d = d.max(cav.min(d_sim + cavities::DEEP_M * k));
    for holes in [BORES, PORES] {
        let (f, h) = points(holes.cell_m, holes.salt);
        if hash_f32(h) < holes.share {
            let rad = (holes.radius_m + holes.wider_m * hash_f32(hash_u32(h))) * k;
            // Intersect the ball with a shallow layer so only holes opening at the surface are cut
            // (no hidden bubbles inside the rock)
            d = d.max((rad - f * holes.cell_m).min(d_sim + HOLE_DEEP * rad));
        }
    }
    d
}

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
    let o = VisualRockOptions {
        detail: opts.detail * fade * thin,
        cell_m: opts.cell_m,
        brick: opts.brick,
        bared: Vec::new(),
    };
    erosion_detail(p, d_rock, (field.seed as u32) ^ DETAIL_SALT, &o).max(cut)
}

/// Extract the visual rock surface with Surface Nets on a narrow-band fine grid.
/// Normals point out of the rock; `colors[0]` holds cavity occlusion, `uv`/`uv2` are left
/// at zero for the caller.
pub fn build_visual_rock_mesh(field: &AquascapeField, opts: &VisualRockOptions) -> ProcMesh {
    let tank = field.tank;
    let ds = opts.cell_m;
    let b = opts.brick.max(2);
    // Further down by whole bricks at the glass and where sand was dug away, so that the rest is meshed the same
    let brick_m = b as f32 * ds;
    let bared = opts.bared.iter().map(|b| b.depth_m);
    let bared = bared.fold(field.bed.buried_m(), f32::max);
    let y0 = field.bed.plenum_height_m + field.bed.buried_m() - (bared / brick_m).ceil() * brick_m;
    let nx = (tank.length_x / ds).ceil() as usize + 1;
    let ny = ((tank.water_surface_y - y0) / ds).ceil() as usize + 1;
    let nz = (tank.depth_z / ds).ceil() as usize + 1;
    let bx = (nx - 1).div_ceil(b);
    let by = (ny - 1).div_ceil(b);
    let bz = (nz - 1).div_ceil(b);
    let node = |i: usize, j: usize, k: usize| [i as f32 * ds, y0 + j as f32 * ds, k as f32 * ds];

    // 1. Coarse classification of bricks from the (cheap) simulation SDF at brick corners and
    //    centre: a brick needs fine samples if the surface may pass within the detail band.
    // Generous margin: the rock SDF is only approximately Lipschitz-1 (domain warping)
    let band = (b as f32 * ds) * BAND + max_detail_m(opts) + ds;
    let brick_ids: Vec<(usize, usize, usize)> = (0..bz)
        .flat_map(|kz| (0..by).flat_map(move |jy| (0..bx).map(move |ix| (ix, jy, kz))))
        .collect();
    let active: Vec<bool> = brick_ids
        .par_iter()
        .map(|&(ix, jy, kz)| {
            let c = node(ix * b + b / 2, jy * b + b / 2, kz * b + b / 2);
            let d_rock = field.eval_rock_sdf(c);
            let d = d_rock.max(opts.cut_off(field, c));
            d.abs() < band
        })
        .collect();
    // Sign of inactive bricks (inside / outside) from their centre
    let inside_sign: Vec<f32> = brick_ids
        .par_iter()
        .zip(active.par_iter())
        .map(|(&(ix, jy, kz), &act)| {
            if act {
                return 0.0;
            }
            let c = node(ix * b + b / 2, jy * b + b / 2, kz * b + b / 2);
            let d = field.eval_rock_sdf(c).max(opts.cut_off(field, c));
            if d < 0.0 {
                -1.0
            } else {
                1.0
            }
        })
        .collect();

    // 2. Fine samples for active bricks (nodes on shared faces are computed twice; harmless)
    let brick_of = |ix: usize, jy: usize, kz: usize| ix + bx * (jy + by * kz);
    let fine: Vec<Option<Vec<f32>>> = brick_ids
        .par_iter()
        .enumerate()
        .map(|(bi, &(ix, jy, kz))| {
            if !active[bi] {
                return None;
            }
            let mut v = Vec::with_capacity((b + 1) * (b + 1) * (b + 1));
            for k in 0..=b {
                for j in 0..=b {
                    for i in 0..=b {
                        let (gi, gj, gk) = (ix * b + i, jy * b + j, kz * b + k);
                        v.push(visual_rock_sdf(field, node(gi, gj, gk), opts));
                    }
                }
            }
            Some(v)
        })
        .collect();
    let mut fine = fine;
    remove_thin_necked_lobes(
        field,
        &mut fine,
        &inside_sign,
        [nx, ny, nz],
        [bx, by, bz],
        b,
        ds,
        y0,
    );
    let sample = |gi: usize, gj: usize, gk: usize| -> f32 {
        let ix = (gi / b).min(bx - 1);
        let jy = (gj / b).min(by - 1);
        let kz = (gk / b).min(bz - 1);
        let bi = brick_of(ix, jy, kz);
        match &fine[bi] {
            Some(v) => {
                let (i, j, k) = (gi - ix * b, gj - jy * b, gk - kz * b);
                v[i + (b + 1) * (j + (b + 1) * k)]
            }
            None => inside_sign[bi] * FAR_M,
        }
    };

    // 3. Surface Nets: one vertex per sign-changing fine cell inside active bricks
    let cell_id = |i: usize, j: usize, k: usize| i + (nx - 1) * (j + (ny - 1) * k);
    let mut cell_vert: std::collections::HashMap<usize, u32> = std::collections::HashMap::new();
    let mut mesh = ProcMesh::default();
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
    // Per-brick vertex placement in parallel, then sequential numbering
    type CellVerts = Vec<(usize, [f32; 3], [f32; 3])>;
    let placed: Vec<CellVerts> = brick_ids
        .par_iter()
        .enumerate()
        .map(|(bi, &(ix, jy, kz))| {
            let mut out = Vec::new();
            if !active[bi] {
                return out;
            }
            for k in kz * b..((kz + 1) * b).min(nz - 1) {
                for j in jy * b..((jy + 1) * b).min(ny - 1) {
                    for i in ix * b..((ix + 1) * b).min(nx - 1) {
                        let mut vals = [0.0f32; 8];
                        let mut mask = 0u8;
                        for (c, o) in CORNERS.iter().enumerate() {
                            vals[c] = sample(i + o[0], j + o[1], k + o[2]);
                            if vals[c] < 0.0 {
                                mask |= 1 << c;
                            }
                        }
                        if mask == 0 || mask == 0xff {
                            continue;
                        }
                        let mut acc = [0.0f32; 3];
                        let mut cnt = 0.0;
                        for [a, e] in EDGES {
                            let (va, vb) = (vals[a], vals[e]);
                            if (va < 0.0) != (vb < 0.0) {
                                let t = (va / (va - vb)).clamp(0.0, 1.0);
                                for d in 0..3 {
                                    acc[d] += CORNERS[a][d] as f32
                                        + t * (CORNERS[e][d] as f32 - CORNERS[a][d] as f32);
                                }
                                cnt += 1.0;
                            }
                        }
                        let f = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt];
                        let p = [
                            (i as f32 + f[0]) * ds,
                            y0 + (j as f32 + f[1]) * ds,
                            (k as f32 + f[2]) * ds,
                        ];
                        // Gradient from the cell's corner values (trilinear derivative)
                        let lerp = |a: f32, c: f32, t: f32| a + (c - a) * t;
                        let gx = lerp(
                            lerp(vals[1] - vals[0], vals[3] - vals[2], f[1]),
                            lerp(vals[5] - vals[4], vals[7] - vals[6], f[1]),
                            f[2],
                        );
                        let gy = lerp(
                            lerp(vals[2] - vals[0], vals[3] - vals[1], f[0]),
                            lerp(vals[6] - vals[4], vals[7] - vals[5], f[0]),
                            f[2],
                        );
                        let gz = lerp(
                            lerp(vals[4] - vals[0], vals[5] - vals[1], f[0]),
                            lerp(vals[6] - vals[2], vals[7] - vals[3], f[0]),
                            f[1],
                        );
                        out.push((cell_id(i, j, k), p, normalize([gx, gy, gz])));
                    }
                }
            }
            out
        })
        .collect();
    // Cavity occlusion from the fine distance field (marching out along the normal): holes,
    // pores and the gaps between knobs get dark interiors that screen-space AO cannot resolve
    // at this scale. Stored in `colors[0]` (1 = open, 0 = fully occluded).
    let trilinear = |p: [f32; 3]| -> f32 {
        let fx = (p[0] / ds).clamp(0.0, (nx - 2) as f32);
        let fy = ((p[1] - y0) / ds).clamp(0.0, (ny - 2) as f32);
        let fz = (p[2] / ds).clamp(0.0, (nz - 2) as f32);
        let (i, j, k) = (fx as usize, fy as usize, fz as usize);
        let (tx, ty, tz) = (fx - i as f32, fy - j as f32, fz - k as f32);
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let c00 = l(sample(i, j, k), sample(i + 1, j, k), tx);
        let c10 = l(sample(i, j + 1, k), sample(i + 1, j + 1, k), tx);
        let c01 = l(sample(i, j, k + 1), sample(i + 1, j, k + 1), tx);
        let c11 = l(sample(i, j + 1, k + 1), sample(i + 1, j + 1, k + 1), tx);
        l(l(c00, c10, ty), l(c01, c11, ty), tz)
    };
    type CellVertsAo = Vec<(usize, [f32; 3], [f32; 3], f32)>;
    let with_ao: Vec<CellVertsAo> = placed
        .into_par_iter()
        .map(|list| {
            list.into_iter()
                .map(|(cid, p, n)| {
                    let mut occ = 0.0f32;
                    let mut wsum = 0.0f32;
                    for step in 1..=SHADE_LOOKS {
                        let h = step as f32 * SHADE_STEP * ds;
                        let q = [p[0] + n[0] * h, p[1] + n[1] * h, p[2] + n[2] * h];
                        let w = 1.0 / step as f32;
                        occ += w * ((h - trilinear(q)) / h).clamp(0.0, 1.0);
                        wsum += w;
                    }
                    (cid, p, n, (1.0 - occ / wsum).clamp(0.0, 1.0))
                })
                .collect()
        })
        .collect();
    for list in with_ao {
        for (cid, p, n, ao) in list {
            let vi = mesh.push_vertex(p, n, [0.0, 0.0], [0.0, 0.0], [ao, ao, ao, 1.0]);
            cell_vert.insert(cid, vi);
        }
    }

    // 4. Quads across sign-changing fine edges; skip the flat underside caps on the sand clip
    let mut quads: Vec<[u32; 4]> = Vec::new();
    for (bi, &(ix, jy, kz)) in brick_ids.iter().enumerate() {
        if !active[bi] {
            continue;
        }
        for k in (kz * b).max(1)..((kz + 1) * b).min(nz - 1) {
            for j in (jy * b).max(1)..((jy + 1) * b).min(ny - 1) {
                for i in (ix * b).max(1)..((ix + 1) * b).min(nx - 1) {
                    let s0 = sample(i, j, k);
                    let dirs: [([usize; 3], [[isize; 3]; 4]); 3] = [
                        ([1, 0, 0], [[0, -1, -1], [0, 0, -1], [0, 0, 0], [0, -1, 0]]),
                        ([0, 1, 0], [[-1, 0, -1], [-1, 0, 0], [0, 0, 0], [0, 0, -1]]),
                        ([0, 0, 1], [[-1, -1, 0], [0, -1, 0], [0, 0, 0], [-1, 0, 0]]),
                    ];
                    for (d, cells) in dirs {
                        let s1 = sample(i + d[0], j + d[1], k + d[2]);
                        if (s0 < 0.0) == (s1 < 0.0) {
                            continue;
                        }
                        let mut q = [u32::MAX; 4];
                        for (c, off) in cells.iter().enumerate() {
                            let ci = (i as isize + off[0]) as usize;
                            let cj = (j as isize + off[1]) as usize;
                            let ck = (k as isize + off[2]) as usize;
                            if let Some(&v) = cell_vert.get(&cell_id(ci, cj, ck)) {
                                q[c] = v;
                            }
                        }
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        // The listed order winds counter-clockwise about +axis; the outside is
                        // on the +axis side when the lower node is inside.
                        if s0 >= 0.0 {
                            q = [q[0], q[3], q[2], q[1]];
                        }
                        quads.push(q);
                    }
                }
            }
        }
    }
    for q in quads {
        let p = [
            mesh.positions[q[0] as usize],
            mesh.positions[q[1] as usize],
            mesh.positions[q[2] as usize],
            mesh.positions[q[3] as usize],
        ];
        let c = [
            0.25 * (p[0][0] + p[1][0] + p[2][0] + p[3][0]),
            0.25 * (p[0][1] + p[1][1] + p[2][1] + p[3][1]),
            0.25 * (p[0][2] + p[1][2] + p[2][2] + p[3][2]),
        ];
        let n = {
            let a = mesh.normals[q[0] as usize];
            let b2 = mesh.normals[q[2] as usize];
            normalize([a[0] + b2[0], a[1] + b2[1], a[2] + b2[2]])
        };
        if n[1] < CAP_DOWN && c[1] < opts.foot_y(field, c[0], c[2]) + FOOT_M + CAP_M {
            continue;
        }
        // Split along the shorter diagonal (fewer folded triangles)
        let d02 = crate::proc_mesh::length(crate::proc_mesh::sub(p[0], p[2]));
        let d13 = crate::proc_mesh::length(crate::proc_mesh::sub(p[1], p[3]));
        if d02 <= d13 {
            mesh.indices
                .extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
        } else {
            mesh.indices
                .extend_from_slice(&[q[0], q[1], q[3], q[1], q[2], q[3]]);
        }
    }
    smooth_and_renormal(&mut mesh, 2);
    drop_floating_fragments(&mut mesh, field, ds);
    mesh
}

/// Cut away rock lobes that the erosion detail left hanging by hair-thin necks (or that only
/// graze other rock): seen from most angles they float in the water. Works on the fine samples
/// before Surface Nets, so the cut is a closed surface; each node is read from the brick that
/// owns it, as the mesher does.
#[allow(clippy::too_many_arguments)]
fn remove_thin_necked_lobes(
    field: &AquascapeField,
    fine: &mut [Option<Vec<f32>>],
    inside_sign: &[f32],
    n: [usize; 3],
    nb: [usize; 3],
    b: usize,
    ds: f32,
    y0: f32,
) {
    use crate::support::{self, DETACHED, NOT_ROCK, SKIN, SUPPORTED};
    // Core depth, as for the simulation rock (`support`): lobes on necks thinner than about
    // `visual_neck_cutoff_mm` are cut. At least half the node spacing, so neighbouring core
    // balls touch.
    let core = (field.attachment.visual_neck_cutoff_mm * 0.5e-3).max(0.5 * ds);
    let owner = |g: usize, a: usize| -> (usize, usize) {
        let ib = (g / b).min(nb[a] - 1);
        (ib, g - ib * b)
    };
    let brick_of = |ix: usize, jy: usize, kz: usize| ix + nb[0] * (jy + nb[1] * kz);
    let local = |i: usize, j: usize, k: usize| i + (b + 1) * (j + (b + 1) * k);
    // Labels per z slice in parallel
    let slices: Vec<Vec<u8>> = (0..n[2])
        .into_par_iter()
        .map(|gk| {
            let (kz, lk) = owner(gk, 2);
            let mut out = vec![NOT_ROCK; n[0] * n[1]];
            for gi in 0..n[0] {
                let (ix, li) = owner(gi, 0);
                let ys = field.sand_height(gi as f32 * ds, gk as f32 * ds);
                for gj in 0..n[1] {
                    let (jy, lj) = owner(gj, 1);
                    let bi = brick_of(ix, jy, kz);
                    let v = match &fine[bi] {
                        Some(v) => v[local(li, lj, lk)],
                        None => inside_sign[bi] * FAR_M,
                    };
                    if v < 0.0 && v >= -core {
                        out[gi + n[0] * gj] = SKIN;
                    } else if v < -core {
                        let y = y0 + gj as f32 * ds;
                        // The rock is clipped 2 mm below the sand, so its lowest core sits
                        // about `core` above that
                        out[gi + n[0] * gj] = if y <= ys + core + 2.0 * ds {
                            SUPPORTED
                        } else {
                            DETACHED
                        };
                    }
                }
            }
            out
        })
        .collect();
    let mut label = slices.concat();
    let Some(remove) = support::detached_removal_mask(n, &mut label) else {
        return;
    };
    if std::env::var_os("REEF_DEBUG_LOBES").is_some() {
        eprintln!(
            "visual rock: {} detached core nodes, {} nodes cut",
            label.iter().filter(|&&l| l == DETACHED).count(),
            remove.iter().filter(|&&r| r).count()
        );
    }
    for (id, _) in remove.iter().enumerate().filter(|(_, &r)| r) {
        let (gi, gj, gk) = (id % n[0], (id / n[0]) % n[1], id / (n[0] * n[1]));
        let ((ix, li), (jy, lj), (kz, lk)) = (owner(gi, 0), owner(gj, 1), owner(gk, 2));
        // Lobes sit in the surface band, so their bricks are sampled
        if let Some(v) = &mut fine[brick_of(ix, jy, kz)] {
            let s = &mut v[local(li, lj, lk)];
            *s = s.abs().max(0.5 * ds);
        }
    }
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

/// Taubin (λ|μ) smoothing to take the grid staircase off carved hole rims without shrinking
/// the surface, then area-weighted face normals blended with the field normals.
fn smooth_and_renormal(mesh: &mut ProcMesh, iterations: usize) {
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
        let (mut sampled, mut strays) = (0usize, 0usize);
        for p in mesh.positions.iter().step_by(7) {
            let d = field.eval_rock_sdf(*p);
            let e = d.abs().min((field.sand_height(p[0], p[2]) - p[1]).abs());
            sampled += 1;
            if e > 0.0055 {
                strays += 1;
            }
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
            worst < 0.02,
            "visual surface strays {worst} m from the simulated rock"
        );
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
