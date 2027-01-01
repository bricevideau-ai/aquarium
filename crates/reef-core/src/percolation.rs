//! Phase 2A: Quasi-steady 3D Darcy percolation solver & 2.5D Jaubert sand/plenum biogeochemistry.
//!
//! Couples Phase 1's sand-surface dynamic pressure `bed_pressure_pa[30*20]` and Phase 0's
//! `sand_open_fraction[30*20]` into genuine 3D curved porewater loops through the coarse
//! aragonite sand bed and plenum void (`30 x 19 x 20` cells).

use rayon::prelude::*;
use reef_kernels::chem::{
    solve_carbonate_system, step_pore_reactions_cell, PhosphateOnGrains, PoreReactionParams, D_MOL,
    GUILD_AERO, GUILD_AOB, GUILD_DENIT, GUILD_NOB, INDO_PACIFIC_BASELINE, K_O2_AERO,
    MAX_REACTION_SUBSTEP_S, N_GUILDS, N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_H2S, SP_NO3, SP_O2,
    SP_PO4, SP_TA, SP_TAN,
};
use reef_kernels::ecology::{interfacial_mixing_ratio, DetritusParams};
use reef_kernels::rates::q10_rate;
use reef_kernels::scalar::OPEN_WATER_FRAC;
use reef_kernels::seawater::{DENSITY, DYNAMIC_VISCOSITY, KINEMATIC_VISCOSITY};
use reef_kernels::units::{DAYS_PER_YEAR, SECONDS_PER_DAY};
use reef_kernels::{idx_2d, idx_3d, idx_sand, SandDims25D};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use crate::bed_shape::BedShape;
use crate::flow::{FlowFieldCache, OPEN_SAND_FRAC};
use crate::obstruction::WaterShape;

/// Porosity of the open plenum void beneath the bottom screen.
const PLENUM_POROSITY: f32 = 0.95;
/// Thinnest plenum the solver takes (m): a bed without one has no water moving in that layer.
const LEAST_PLENUM_M: f32 = 0.01;
/// Porosities of sand that the solver accepts, and shares of the clean permeability left in live sand.
const POROSITY_LIMITS: [f32; 2] = [0.15, 0.70];
const PERMEABILITY_LEFT: [f32; 2] = [0.001, 1.0];
/// Porewater dispersivity in grain diameters, along and across the flow: particle Peclet numbers
/// 0.54 and 11.9 for slow water flow through sand (Jacques & Vermeulen 1957, UCRL-8029, table 8).
const DISPERSIVITY_ALONG: f32 = 1.86;
const DISPERSIVITY_ACROSS: f32 = 0.084;
/// E-folding depth (m) of turbulent mixing inside a permeable bed (Chandler et al. 2016, 55 /m).
const TURBULENT_MIXING_DEPTH_M: f32 = 0.018;
/// Decay of fresh detritus in the sand (24 per year at 25.5 C): 8 per year in Long Island Sound sediment
/// for the most labile fraction (Westrich & Berner 1984), ~3x faster for uneaten food.
pub(crate) const WASTE_DECAY_PER_DAY: f32 = 24.0 / DAYS_PER_YEAR;
const K_LABILE_PER_S: f32 = WASTE_DECAY_PER_DAY / SECONDS_PER_DAY;
/// Decay of the old organic matter that comes with live sand: 0.94 per year (same source).
const K_AGED_PER_S: f32 = 0.94 / (DAYS_PER_YEAR * SECONDS_PER_DAY);
/// Carbon of fresh detritus that rots slowly instead, once the rest of it is gone: 0.16 of dead plankton
/// against 0.50 that rots at once (Westrich & Berner 1984). The third that never rots is left out.
const AGING_SHARE: f32 = 0.24;
/// Aged organic matter breaks down this much more slowly without oxygen.
const AGED_ANOXIC_FACTOR: f32 = 0.1;
/// Aged organic carbon in new live sand, `mol C` per `m^3` of bed (about 0.01% by weight). An
/// assumption: with more, sulfide builds up in the default tank once algae grow on its sand.
const LIVE_SAND_ORGANIC_C: f32 = 11.0;
/// Depth (m) through which worms carry waste: fresh algae were 10 cm deep and more within 1.5 days
/// where bamboo worms live (Levin et al. 1997).
const WORM_DEPTH_M: f32 = 0.10;
/// Share of the waste in those layers that a full stock of worms moves per day (assumed).
const WORM_CARRYING_PER_DAY: f32 = 0.2;
/// Mixing of solids by burrowing animals relative to their mixing of porewater. At full density it
/// gives ~20 cm^2/yr, the worldwide mean for marine sediments (Boudreau 1994).
const SOLID_BIOMIXING_RATIO: f32 = 0.02;

/// Share of a mature population of each guild that new live sand brings (assumed).
const LIVE_SAND_BACTERIA: [(usize, f32); N_GUILDS] = [
    (GUILD_AERO, 0.25),
    (GUILD_AOB, 0.08),
    (GUILD_NOB, 0.06),
    (GUILD_DENIT, 0.08),
];
/// The plenum has fewer surfaces than packed sand: how fast lime dissolves and bacteria breathe there
/// relative to sand (assumed).
const PLENUM_DISSOLUTION: f32 = 0.35;
const PLENUM_BREATHING: f32 = 0.45;

/// Cached quasi-steady 3D Darcy pressure & porewater velocity field inside the sand bed & plenum.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DarcyFlowCache {
    pub dims: SandDims25D,
    pub k_sand_m2: f32,
    pub pressure_pa: Vec<f32>,
    /// Top Dirichlet bed pressure boundary condition (30 x 20, Pa) used during SOR.
    pub top_bed_pressure_pa: Vec<f32>,
    /// Volumetric Darcy discharge (`m^3/s`) through each cell's `+x`, `+z` and upward face
    /// (layer-major `idx_sand`), and out of the top open-sand face into the water (`30 x 20`).
    /// These are exactly divergence-free and drive the conservative porewater transport.
    pub q_x: Vec<f32>,
    pub q_z: Vec<f32>,
    pub q_up: Vec<f32>,
    pub q_top: Vec<f32>,
    /// Max cell divergence of the face discharges relative to the max face discharge.
    pub divergence_rel: f32,
    /// Bulk water cell directly above each sand column (`30 x 20`), where porewater exchanges.
    pub top_bulk_idx: Vec<usize>,
    /// Porewater velocity `v_p = q / phi` in `m/s` (layer-major `idx_sand`).
    pub vp_x: Vec<f32>,
    pub vp_y: Vec<f32>,
    pub vp_z: Vec<f32>,
    pub vp_mag: Vec<f32>,
    pub mean_vp_ms: f32,
    pub max_vp_ms: f32,
}

/// Effective grain diameter in the Kozeny-Carman relation, as a share of the median, fitted to the two
/// carbonate sands of Rasheed et al. (2004): 3.75e-10 m^2 at 0.83 mm and 1.37e-11 m^2 at 0.22 mm (this
/// gives 3.0e-10 and 2.1e-11). The least it may be (m), and the constant for packed spheres.
const EFFECTIVE_GRAIN: f32 = 0.60;
const LEAST_GRAIN_M: f32 = 2.0e-5;
const KOZENY_CARMAN: f32 = 180.0;

/// Kozeny-Carman permeability `k` (`m^2`) of natural carbonate sand.
#[inline]
pub fn kozeny_carman_permeability(grain_diameter_mm: f32, porosity: f32) -> f32 {
    let d_eff = (grain_diameter_mm * EFFECTIVE_GRAIN * 1e-3).max(LEAST_GRAIN_M);
    let phi = solver_porosity(porosity);
    (d_eff * d_eff * phi.powi(3)) / (KOZENY_CARMAN * (1.0 - phi).powi(2))
}

fn solver_porosity(porosity: f32) -> f32 {
    let [least, most] = POROSITY_LIMITS;
    porosity.clamp(least, most)
}

fn solver_plenum_m(bed: &JaubertBedConfig) -> f32 {
    bed.plenum_height_m.max(LEAST_PLENUM_M)
}

/// Layers of sand above the plenum.
pub(crate) const SAND_LAYERS: u32 = 18;

/// Slope of poured sand: 35 degrees.
const REPOSE: f32 = 0.70;

/// Cells of the bed that hold no sand: rock laid before the sand was poured around it, the hollows
/// under such a rock that the poured sand did not run into, and the footings of rocks that lie in the
/// sand. The plenum counts as filled where a tank has none.
pub(crate) fn rock_cells(
    baked: &BakedAquascape,
    bed: &JaubertBedConfig,
    shape: &BedShape,
) -> Vec<bool> {
    let cols = baked.rock_in_bed_2d.len();
    let poured = poured_height(baked, bed, shape.laid_open(baked));
    let filled = |i: usize| {
        let (k, col) = (i / cols, i % cols);
        if k == 0 {
            return !bed.has_plenum();
        }
        let [lo, hi] = baked.rock_in_bed_2d[col];
        let y = bed.plenum_height_m + (k as f32 - 0.5) * shape.layer_m(bed, col);
        let top = k == SAND_LAYERS as usize;
        // The top layer is rock where the water does not reach the sand
        let rock =
            lo <= y && (y <= hi || top) && (!top || is_covered(&baked.sand_open_fraction, col));
        rock || y > poured[col]
    };
    (0..cols * (SAND_LAYERS as usize + 1)).map(filled).collect()
}

/// Whether rock keeps the water off the sand of a column.
fn is_covered(open_fraction: &[f32], col: usize) -> bool {
    open_fraction[col] <= OPEN_SAND_FRAC
}

/// The columns that share a side with column `i`.
fn columns_beside(i: usize, nx: usize, cols: usize) -> impl Iterator<Item = usize> {
    let x = i % nx;
    let left = (x > 0).then(|| i - 1);
    let right = (x + 1 < nx).then_some(i + 1);
    let down = (i + nx < cols).then_some(i + nx);
    [left, right, i.checked_sub(nx), down].into_iter().flatten()
}

/// How high sand poured around the rocks comes to lie under them (m), infinite where nothing holds it
/// back: in the open, and under rocks that were laid on the sand.
fn poured_height(baked: &BakedAquascape, bed: &JaubertBedConfig, open: &[f32]) -> Vec<f32> {
    let dims = baked.bulk_dims;
    let nx = dims.nx as usize;
    let cols = baked.rock_in_bed_2d.len();
    let top = bed.plenum_height_m + bed.sand_mean_depth_m;
    let floor = bed.plenum_height_m + 0.5 * bed.sand_mean_depth_m / SAND_LAYERS as f32;
    let beside = |i: usize| columns_beside(i, nx, cols);
    let mut height = vec![f32::INFINITY; cols];
    let mut seen = vec![false; cols];
    for start in 0..cols {
        if seen[start] || !is_covered(open, start) {
            continue;
        }
        // All that one heap of rocks covers
        seen[start] = true;
        let mut heap = vec![start];
        let mut at = 0;
        while at < heap.len() {
            for j in beside(heap[at]) {
                if is_covered(open, j) && !std::mem::replace(&mut seen[j], true) {
                    heap.push(j);
                }
            }
            at += 1;
        }
        // It stands on the floor, so it was there before the sand
        if !heap.iter().any(|&i| baked.rock_in_bed_2d[i][0] <= floor) {
            continue;
        }
        heap.iter().for_each(|&i| height[i] = 0.0);
        loop {
            let mut moved = false;
            for &i in &heap {
                let from = |j: usize| height[j].min(top).min(baked.rock_in_bed_2d[j][0]);
                let h = beside(i).map(from).fold(0.0, f32::max) - REPOSE * dims.dx;
                if h > height[i] + 1e-6 {
                    height[i] = h;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }
    height
}

/// Sand column where waste that falls from above column `i` comes to lie: `i`, or the nearest one of
/// the open bed if rock stands over more than half of it. Sand that rock closes in on all sides gets
/// none.
fn landing_columns(dims: SandDims25D, open_fraction: &[f32]) -> Vec<usize> {
    let (nx, cols) = (dims.nx as usize, dims.columns());
    let closed: Vec<bool> = open_fraction.iter().map(|&open| open < 0.5).collect();
    let beside = |i: usize| columns_beside(i, nx, cols);
    // The largest stretch of sand
    let mut seen = closed;
    let mut sand: Vec<usize> = Vec::new();
    for start in 0..cols {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stretch = vec![start];
        let mut at = 0;
        while at < stretch.len() {
            for j in beside(stretch[at]) {
                if !std::mem::replace(&mut seen[j], true) {
                    stretch.push(j);
                }
            }
            at += 1;
        }
        if stretch.len() > sand.len() {
            sand = stretch;
        }
    }
    let far =
        |i: usize, j: usize| (i % nx).abs_diff(j % nx).pow(2) + (i / nx).abs_diff(j / nx).pow(2);
    let nearest = |i: usize| sand.iter().copied().min_by_key(|&j| (far(i, j), j));
    (0..cols).map(|i| nearest(i).unwrap_or(i)).collect()
}

/// Bottom-most open bulk water cell above each `(ix, iz)` sand column (`30 x 20`).
fn sand_top_bulk_cells(
    baked: &BakedAquascape,
    shape: &WaterShape,
    bulk_fluid_frac: &[f32],
) -> Vec<usize> {
    let bulk_dims = baked.bulk_dims;
    let bnx = bulk_dims.nx as usize;
    let bny = bulk_dims.ny as usize;
    let bnz = bulk_dims.nz as usize;
    let mut top_bulk_idx = vec![0usize; bnx * bnz];
    for iz in 0..bnz {
        for ix in 0..bnx {
            let col = idx_2d(ix, iz, bnx);
            let at = |i: usize| (i as f32 + 0.5) * bulk_dims.dx;
            let ys =
                baked.sand_height_2d[col] + shape.sand_shift(at(ix), at(iz), baked.lbm_dims.dx);
            let mut iy = (((ys - bulk_dims.origin[1]) / bulk_dims.dx).ceil() as isize)
                .clamp(0, bny as isize - 1) as usize;
            while iy + 1 < bny && bulk_fluid_frac[idx_3d(ix, iy, iz, bnx, bny)] <= OPEN_WATER_FRAC {
                iy += 1;
            }
            top_bulk_idx[col] = idx_3d(ix, iy, iz, bnx, bny);
        }
    }
    top_bulk_idx
}

/// Solve `div(k * grad P) = 0` on the `30 x 19 x 20` Jaubert sand + plenum grid (finite volume,
/// conjugate gradient) and derive exactly divergence-free face discharges.
pub fn solve_jaubert_darcy_flow(
    baked: &BakedAquascape,
    bed: &JaubertBedConfig,
    flow: &FlowFieldCache,
) -> DarcyFlowCache {
    solve_darcy_flow(
        baked,
        &WaterShape::default(),
        bed,
        &BedShape::default(),
        flow,
    )
}

/// The same under a flow solved for `shape`, through sand that lies as `lies`.
pub(crate) fn solve_darcy_flow(
    baked: &BakedAquascape,
    shape: &WaterShape,
    bed: &JaubertBedConfig,
    lies: &BedShape,
    flow: &FlowFieldCache,
) -> DarcyFlowCache {
    let bdims = baked.bulk_dims;
    let dims = SandDims25D {
        nx: bdims.nx,
        nz: bdims.nz,
        n_sand_layers: SAND_LAYERS,
        has_plenum: 1,
        dx_horiz: bdims.dx,
        plenum_height: bed.plenum_height_m,
        origin_x: 0.0,
        origin_z: 0.0,
    };

    let nx = dims.nx as usize;
    let nz = dims.nz as usize;
    let n_layers = dims.total_layers(); // 0 = plenum, 1..=18 = sand
    let n_total = dims.len();
    let dx = dims.dx_horiz;
    let [least_left, most_left] = PERMEABILITY_LEFT;
    let k_sand = kozeny_carman_permeability(bed.grain_diameter_mm, bed.porosity)
        * bed.live_permeability_fraction.clamp(least_left, most_left);
    // Open gap between two plates (h^2 / 12): it equalizes the pressure sideways
    let k_plenum = (solver_plenum_m(bed).powi(2) / 12.0).max(k_sand);

    // Permeability and height of a cell in layer `k`
    let cell_k = |k: usize, i: usize| -> f64 {
        if k == 0 {
            k_plenum as f64
        } else {
            (k_sand * lies.ease(i)) as f64
        }
    };
    let cell_dy = |k: usize, col: usize| -> f32 {
        if k == 0 {
            solver_plenum_m(bed)
        } else {
            lies.layer_m(bed, col)
        }
    };

    let top_bulk_idx = sand_top_bulk_cells(baked, shape, &flow.bulk_fluid_frac);

    // Face conductances g = k_face * A_face / (mu * L) (m^3 / (Pa s)); one per cell for its
    // +x / +z / upward face, plus the open top face to the water column.
    let mut g_x = vec![0.0_f64; n_total];
    let mut g_z = vec![0.0_f64; n_total];
    let mut g_up = vec![0.0_f64; n_total];
    let mut g_top = vec![0.0_f64; nx * nz];
    for k in 0..n_layers {
        let dxd = dx as f64;
        for iz in 0..nz {
            for ix in 0..nx {
                let idx = idx_sand(ix, k, iz, nx, nz);
                let kk = cell_k(k, idx);
                let dyk = cell_dy(k, idx_2d(ix, iz, nx)) as f64;
                // Horizontal faces: area dx * height, length dx, half of it in each of the two cells
                let side = |ix: usize, iz: usize| {
                    let there = cell_k(k, idx_sand(ix, k, iz, nx, nz))
                        * cell_dy(k, idx_2d(ix, iz, nx)) as f64;
                    let here = kk * dyk;
                    2.0 * here * there / (here + there) / DYNAMIC_VISCOSITY as f64
                };
                if ix + 1 < nx {
                    g_x[idx] = side(ix + 1, iz);
                }
                if iz + 1 < nz {
                    g_z[idx] = side(ix, iz + 1);
                }
                if k + 1 < n_layers {
                    // Half of each of the two cells, one after the other
                    let dy_up = cell_dy(k + 1, idx_2d(ix, iz, nx)) as f64;
                    let k_up = cell_k(k + 1, idx_sand(ix, k + 1, iz, nx, nz));
                    let held = 0.5 * (dyk / kk + dy_up / k_up);
                    g_up[idx] = dxd * dxd / (DYNAMIC_VISCOSITY as f64 * held);
                } else {
                    let col = idx_2d(ix, iz, nx);
                    let open = baked.sand_open_fraction[col];
                    // Rock-covered columns stay impermeable (no-flux cap), and so
                    // do columns under an enclosed water pocket that cannot exchange with the tank.
                    if open > OPEN_SAND_FRAC
                        && flow.bed_open[col]
                        && flow.bulk_main_water[top_bulk_idx[col]]
                    {
                        g_top[col] =
                            open as f64 * kk * dxd * dxd / (DYNAMIC_VISCOSITY as f64 * 0.5 * dyk);
                    }
                }
            }
        }
    }

    // No water goes through rock
    let rock = rock_cells(baked, bed, lies);
    for i in (0..n_total).filter(|&i| rock[i]) {
        let (ix, iz) = (i % nx, i / nx % nz);
        (g_x[i], g_z[i], g_up[i]) = (0.0, 0.0, 0.0);
        if i >= nx * nz {
            g_up[i - nx * nz] = 0.0;
        }
        if ix > 0 {
            g_x[i - 1] = 0.0;
        }
        if iz > 0 {
            g_z[i - nx] = 0.0;
        }
        if i + nx * nz >= n_total {
            g_top[i + nx * nz - n_total] = 0.0;
        }
    }

    // Matrix-free operator A p = sum_f g_f (p_i - p_j) + g_top p_i, rhs b = g_top * P_bed.
    let apply = |x: &[f64], y: &mut [f64]| {
        for k in 0..n_layers {
            for iz in 0..nz {
                for ix in 0..nx {
                    let i = idx_sand(ix, k, iz, nx, nz);
                    let mut acc = 0.0;
                    if ix + 1 < nx {
                        acc += g_x[i] * (x[i] - x[idx_sand(ix + 1, k, iz, nx, nz)]);
                    }
                    if ix > 0 {
                        let j = idx_sand(ix - 1, k, iz, nx, nz);
                        acc += g_x[j] * (x[i] - x[j]);
                    }
                    if iz + 1 < nz {
                        acc += g_z[i] * (x[i] - x[idx_sand(ix, k, iz + 1, nx, nz)]);
                    }
                    if iz > 0 {
                        let j = idx_sand(ix, k, iz - 1, nx, nz);
                        acc += g_z[j] * (x[i] - x[j]);
                    }
                    if k + 1 < n_layers {
                        acc += g_up[i] * (x[i] - x[idx_sand(ix, k + 1, iz, nx, nz)]);
                    } else {
                        acc += g_top[idx_2d(ix, iz, nx)] * x[i];
                    }
                    if k > 0 {
                        let j = idx_sand(ix, k - 1, iz, nx, nz);
                        acc += g_up[j] * (x[i] - x[j]);
                    }
                    y[i] = acc;
                }
            }
        }
    };
    let mut b = vec![0.0_f64; n_total];
    for iz in 0..nz {
        for ix in 0..nx {
            let col = idx_2d(ix, iz, nx);
            b[idx_sand(ix, n_layers - 1, iz, nx, nz)] =
                g_top[col] * flow.bed_pressure_pa[col] as f64;
        }
    }

    // Conjugate gradient to a tight residual (SPD whenever any sand column is open)
    let mut pd = vec![0.0_f64; n_total];
    let mut r = b.clone();
    let mut d = r.clone();
    let mut ad = vec![0.0_f64; n_total];
    let mut rr: f64 = r.iter().map(|v| v * v).sum();
    let rr0 = rr;
    if rr0 > 0.0 {
        for _ in 0..5000 {
            if rr <= rr0 * 1e-24 {
                break;
            }
            apply(&d, &mut ad);
            let dad: f64 = d.iter().zip(&ad).map(|(a, b)| a * b).sum();
            if dad <= 0.0 {
                break;
            }
            let alpha = rr / dad;
            for i in 0..n_total {
                pd[i] += alpha * d[i];
                r[i] -= alpha * ad[i];
            }
            let rr_new: f64 = r.iter().map(|v| v * v).sum();
            let beta = rr_new / rr;
            for i in 0..n_total {
                d[i] = r[i] + beta * d[i];
            }
            rr = rr_new;
        }
    }

    // Discharge through every face (m^3/s, positive towards +x / +z / up / out of the bed)
    let mut q_x = vec![0.0_f32; n_total];
    let mut q_z = vec![0.0_f32; n_total];
    let mut q_up = vec![0.0_f32; n_total];
    let mut q_top = vec![0.0_f32; nx * nz];
    for k in 0..n_layers {
        for iz in 0..nz {
            for ix in 0..nx {
                let i = idx_sand(ix, k, iz, nx, nz);
                if ix + 1 < nx {
                    q_x[i] = (g_x[i] * (pd[i] - pd[idx_sand(ix + 1, k, iz, nx, nz)])) as f32;
                }
                if iz + 1 < nz {
                    q_z[i] = (g_z[i] * (pd[i] - pd[idx_sand(ix, k, iz + 1, nx, nz)])) as f32;
                }
                if k + 1 < n_layers {
                    q_up[i] = (g_up[i] * (pd[i] - pd[idx_sand(ix, k + 1, iz, nx, nz)])) as f32;
                } else {
                    let col = idx_2d(ix, iz, nx);
                    q_top[col] = (g_top[col] * (pd[i] - flow.bed_pressure_pa[col] as f64)) as f32;
                }
            }
        }
    }

    // Porewater velocities v_p = q / (A phi) from the average of opposite face discharges
    let mut vp_x = vec![0.0_f32; n_total];
    let mut vp_y = vec![0.0_f32; n_total];
    let mut vp_z = vec![0.0_f32; n_total];
    let mut vp_mag = vec![0.0_f32; n_total];
    let mut sum_v = 0.0_f64;
    let mut max_v = 0.0_f32;
    let mut max_div = 0.0_f64;
    let mut max_q = 1e-30_f64;
    for k in 0..n_layers {
        let phi = if k == 0 {
            PLENUM_POROSITY
        } else {
            solver_porosity(bed.porosity)
        };
        for iz in 0..nz {
            for ix in 0..nx {
                let i = idx_sand(ix, k, iz, nx, nz);
                let col = idx_2d(ix, iz, nx);
                let dyk = cell_dy(k, col);
                let qxm = if ix > 0 {
                    q_x[idx_sand(ix - 1, k, iz, nx, nz)]
                } else {
                    0.0
                };
                let qzm = if iz > 0 {
                    q_z[idx_sand(ix, k, iz - 1, nx, nz)]
                } else {
                    0.0
                };
                let qym = if k > 0 {
                    q_up[idx_sand(ix, k - 1, iz, nx, nz)]
                } else {
                    0.0
                };
                let qyp = if k + 1 < n_layers {
                    q_up[i]
                } else {
                    q_top[col]
                };
                let vx = 0.5 * (qxm + q_x[i]) / (dx * dyk * phi);
                let vz = 0.5 * (qzm + q_z[i]) / (dx * dyk * phi);
                let vy = 0.5 * (qym + qyp) / (dx * dx * phi);
                let vm = (vx * vx + vy * vy + vz * vz).sqrt();
                vp_x[i] = vx;
                vp_y[i] = vy;
                vp_z[i] = vz;
                vp_mag[i] = vm;
                sum_v += vm as f64;
                max_v = max_v.max(vm);
                let div = (q_x[i] - qxm + q_z[i] - qzm + qyp - qym) as f64;
                max_div = max_div.max(div.abs());
                max_q = max_q.max((q_x[i].abs()).max(q_z[i].abs()).max(qyp.abs()) as f64);
            }
        }
    }

    DarcyFlowCache {
        dims,
        k_sand_m2: k_sand,
        pressure_pa: pd.iter().map(|&v| v as f32).collect(),
        top_bed_pressure_pa: flow.bed_pressure_pa.clone(),
        q_x,
        q_z,
        q_up,
        q_top,
        divergence_rel: (max_div / max_q) as f32,
        top_bulk_idx,
        vp_x,
        vp_y,
        vp_z,
        vp_mag,
        mean_vp_ms: (sum_v / n_total.max(1) as f64) as f32,
        max_vp_ms: max_v,
    }
}

/// Bacteria that settle per day out of the porewater, relative to those of a mature bed: about a
/// million cells per ml of water, renewed 1.6 times a day in the bed, a tenth of them caught, against
/// 3e9 per ml of reef sand (Schottner et al. 2011) come to 5e-5. Only the last is measured.
const SETTLING_PER_DAY: f32 = 5.0e-5;
/// Depth over which coarse sand filters them out (assumed).
const SETTLING_DEPTH_M: f32 = 0.10;

/// Porewater mixing in the bed: the part shared by all solutes, plus the geometry needed to add
/// each solute's own molecular diffusion (see `SandBedChemState::porewater_mixing`).
#[derive(Clone, Debug)]
pub struct PorewaterMixing {
    /// Vertical and horizontal mixing (`m^2/s`) by dispersion, turbulence and animals, per cell.
    pub vertical: Vec<f32>,
    pub horizontal: Vec<f32>,
    dx: f32,
    /// Height of the layers of sand in each column (m).
    dy_sand: Vec<f32>,
    dy_plenum: f32,
    porosity: f32,
    /// Cells of solid rock, which nothing gets into.
    rock: Vec<bool>,
}

impl PorewaterMixing {
    /// `(thickness, porosity, porosity * diffusivity)` of a cell in layer `k`.
    fn cell(&self, k: usize, i: usize, mixing: f32, d_mol: f32) -> (f32, f32) {
        if k == 0 {
            (self.dy_plenum, PLENUM_POROSITY * (d_mol + mixing))
        } else {
            // Tortuosity of a sediment (Boudreau 1996)
            let tortuosity2 = 1.0 - 2.0 * self.porosity.ln();
            let dy = self.dy_sand[i % self.dy_sand.len()];
            (dy, self.porosity * (d_mol / tortuosity2 + mixing))
        }
    }

    /// Conductance (`m^3/s`) between cell `i` in layer `k` and cell `up` above it.
    pub fn up(&self, k: usize, i: usize, up: usize, d_mol: f32) -> f64 {
        if self.rock[i] || self.rock[up] {
            return 0.0;
        }
        let (ha, da) = self.cell(k, i, self.vertical[i], d_mol);
        let (hb, db) = self.cell(k + 1, up, self.vertical[up], d_mol);
        (self.dx * self.dx / (0.5 * ha / da + 0.5 * hb / db)) as f64
    }

    /// Conductance (`m^3/s`) between horizontal neighbours `i` and `j` in layer `k`.
    pub fn side(&self, k: usize, i: usize, j: usize, d_mol: f32) -> f64 {
        if self.rock[i] || self.rock[j] {
            return 0.0;
        }
        let (ha, da) = self.cell(k, i, self.horizontal[i], d_mol);
        let (hb, db) = self.cell(k, j, self.horizontal[j], d_mol);
        (2.0 / (1.0 / (ha * da) + 1.0 / (hb * db))) as f64
    }

    /// Conductance (`m^3/s`) between the top sand cell `i` and the water above it.
    pub fn top(&self, k: usize, i: usize, open_fraction: f32, d_mol: f32) -> f64 {
        let (h, d) = self.cell(k, i, self.vertical[i], d_mol);
        (open_fraction * self.dx * self.dx * d / (0.5 * h)) as f64
    }
}

/// 2.5D Jaubert sand bed + plenum biogeochemical state (`30 x 19 x 20` cells).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SandBedChemState {
    pub dims: SandDims25D,
    /// Conservative species concentrations (`species * n_cells + idx_sand`, `mol/m^3`).
    pub conc: Vec<f32>,
    /// Microbial functional guilds (`guild * n_cells + idx_sand`, `0..1`).
    pub guilds: Vec<f32>,
    /// Derived porewater pH (total scale).
    pub ph: Vec<f32>,
    /// Derived porewater aragonite saturation state `Omega_arag`.
    pub omega_arag: Vec<f32>,
    /// Optional bioturbation diffusivity `m^2/s` (modulated by Phase 3-4 infauna).
    pub bioturbation_diff: Vec<f32>,
    /// Water that worms pump through their burrows between the tank and each cell (`m^3/s`).
    #[serde(skip)]
    pub burrow_flow: Vec<f32>,
    /// Cells that rock fills: nothing gets into them ([`Self::lay_rocks`]).
    #[serde(skip)]
    pub rock: Vec<bool>,
    /// How the sand lies now.
    #[serde(skip)]
    pub(crate) shape: BedShape,
    /// Column where waste that sinks above each column comes to lie.
    #[serde(skip)]
    pub(crate) landing: Vec<usize>,
    /// Fresh detritus buried in each cell (`g` dry), slowly decaying to DOC, ammonium and PO4.
    pub buried_detritus_g: Vec<f32>,
    /// Aged organic carbon of the live sand left in each cell (`mol C`). A finite stock.
    pub aged_organic_c_mol: Vec<f32>,
    /// Phosphate on the grains of each cell, per volume of pore water (`mol/m^3`). Empty until the
    /// first step, which starts it in balance with the water.
    #[serde(skip)]
    pub po4_on_grains: Vec<f32>,
    /// Cumulative aragonite dissolved in the sand bed (`mol CaCO3`).
    pub cumulative_arag_dissolved_mol: f64,
}

impl SandBedChemState {
    pub fn new(darcy: &DarcyFlowCache, initial_salinity_ppt: f32, initial_temp_c: f32) -> Self {
        let dims = darcy.dims;
        let n = dims.len();
        let mut conc = vec![0.0_f32; N_SPECIES * n];
        for s in 0..N_SPECIES {
            let base = INDO_PACIFIC_BASELINE[s];
            for i in 0..n {
                conc[s * n + i] = base;
            }
        }
        // Start with modest live-sand / live-rock microbial seed (matures over 2-4 weeks)
        let mut guilds = vec![0.0_f32; N_GUILDS * n];
        for (guild, share) in LIVE_SAND_BACTERIA {
            guilds[guild * n..(guild + 1) * n].fill(share);
        }

        let carb0 = solve_carbonate_system(
            INDO_PACIFIC_BASELINE[SP_DIC],
            INDO_PACIFIC_BASELINE[SP_TA],
            INDO_PACIFIC_BASELINE[SP_CA],
            initial_temp_c,
            initial_salinity_ppt,
        );

        Self {
            dims,
            conc,
            guilds,
            ph: vec![carb0.ph; n],
            omega_arag: vec![carb0.omega_arag; n],
            bioturbation_diff: vec![0.0; n],
            burrow_flow: vec![0.0; n],
            rock: vec![false; n],
            shape: BedShape::default(),
            landing: (0..dims.columns()).collect(),
            buried_detritus_g: vec![0.0; n],
            aged_organic_c_mol: vec![0.0; n],
            po4_on_grains: Vec::new(),
            cumulative_arag_dissolved_mol: 0.0,
        }
    }

    /// Note which cells the rocks fill.
    pub fn lay_rocks(&mut self, baked: &BakedAquascape, bed: &JaubertBedConfig) {
        self.rock = rock_cells(baked, bed, &self.shape);
        self.landing = landing_columns(self.dims, &baked.sand_open_fraction);
    }

    /// The rocks have been moved. Sand with tank water (`water`, mol/m^3) falls in where one stood; waste
    /// where one stands now is pushed aside. Returns the height (m) that opened in each column.
    pub(crate) fn rearranged(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        water: [f32; N_SPECIES],
    ) -> Vec<f32> {
        let was = std::mem::take(&mut self.rock);
        self.lay_rocks(baked, bed);
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let grains = PhosphateOnGrains::new(solver_porosity(bed.porosity));
        let mut opened = vec![0.0; cols];
        for i in 0..n {
            if was[i] && !self.rock[i] {
                opened[i % cols] += self.shape.layer_m(bed, i % cols);
                for (s, c) in water.into_iter().enumerate() {
                    self.conc[s * n + i] = c;
                }
                if let Some(held) = self.po4_on_grains.get_mut(i) {
                    *held = grains.settled(water[SP_PO4], self.ph[i]);
                }
            } else if self.rock[i] && !was[i] {
                let to = i / cols * cols + self.landing[i % cols];
                for stock in [&mut self.buried_detritus_g, &mut self.aged_organic_c_mol] {
                    let pushed = std::mem::take(&mut stock[i]);
                    stock[to] += pushed;
                }
            }
        }
        opened
    }

    /// Dry sand: no bacteria in it.
    pub fn sterilize(&mut self) {
        self.guilds.fill(0.0);
    }

    /// Bacteria that drift in with the water settle on the grains. `drifting`: share of a mature
    /// population that each guild has where they come from, the skin of the rock.
    pub fn settle_bacteria(
        &mut self,
        bed: &JaubertBedConfig,
        drifting: [f32; N_GUILDS],
        dt_s: f32,
    ) {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let layers = self.dims.total_layers();
        for i in 0..n {
            let (k, col) = (i / cols, i % cols);
            let depth = ((layers - 1 - k) as f32 + 0.5) * self.shape.layer_m(bed, col);
            let settling =
                SETTLING_PER_DAY * (-depth / SETTLING_DEPTH_M).exp() * dt_s / SECONDS_PER_DAY;
            for (g, from) in drifting.into_iter().enumerate() {
                let share = &mut self.guilds[g * n + i];
                *share += settling * from * (1.0 - *share).max(0.0);
            }
        }
    }

    /// Mean share of a mature population that each guild has reached in the sand.
    pub fn mean_bacteria(&self) -> [f32; N_GUILDS] {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let sand: Vec<usize> = (cols..n).filter(|&i| !self.rock[i]).collect();
        std::array::from_fn(|g| {
            let all: f32 = sand.iter().map(|i| self.guilds[g * n + i]).sum();
            all / sand.len().max(1) as f32
        })
    }

    /// Worms carry food and waste through the bed: what they swallow or drag along ends up anywhere
    /// in the layers they live in. `density`: of the small animals of the sand, 1 for a full stock.
    pub fn carry_by_worms(
        &mut self,
        bed: &JaubertBedConfig,
        column: usize,
        density: f32,
        dt_days: f32,
    ) {
        let (cols, layers) = (self.dims.columns(), self.dims.total_layers());
        let dy = self.shape.layer_m(bed, column);
        let dug = ((WORM_DEPTH_M / dy).round() as usize).clamp(1, layers - 1);
        let carried = 1.0 - (-WORM_CARRYING_PER_DAY * density * dt_days).exp();
        for stock in [&mut self.buried_detritus_g, &mut self.aged_organic_c_mol] {
            let cells = (layers - dug..layers)
                .map(|k| k * cols + column)
                .filter(|&i| !self.rock[i]);
            let mean = cells.clone().map(|i| stock[i]).sum::<f32>() / cells.clone().count() as f32;
            for i in cells {
                stock[i] += carried * (mean - stock[i]);
            }
        }
    }

    /// Stock the sand with the aged organic matter that comes with live sand.
    pub fn stock_live_sand(&mut self, bed: &JaubertBedConfig) {
        let per_layer = self.dims.columns();
        let bulk =
            self.dims.dx_horiz.powi(2) * bed.sand_mean_depth_m / self.dims.n_sand_layers as f32;
        for i in (per_layer..self.dims.len()).filter(|&i| !self.rock[i]) {
            self.aged_organic_c_mol[i] = LIVE_SAND_ORGANIC_C * bulk;
        }
    }

    #[inline]
    /// Pore volume (`m^3`) of cell `i` (layer 0 = plenum void).
    pub fn pore_volume(&self, bed: &JaubertBedConfig, i: usize) -> f32 {
        let col_area = self.dims.dx_horiz * self.dims.dx_horiz;
        let cols = self.dims.columns();
        if i < cols {
            col_area * solver_plenum_m(bed) * PLENUM_POROSITY
        } else {
            let dy_sand = self.shape.layer_m(bed, i % cols);
            col_area * dy_sand * solver_porosity(bed.porosity)
        }
    }

    /// Total moles of species `sp` held in sand and plenum porewater.
    pub fn total_mol(&self, bed: &JaubertBedConfig, sp: usize) -> f64 {
        let n = self.dims.len();
        (0..n)
            .filter(|&i| !self.rock[i])
            .map(|i| self.conc[sp * n + i] as f64 * self.pore_volume(bed, i) as f64)
            .sum()
    }

    pub fn species_slice(&self, sp: usize) -> &[f32] {
        let n = self.dims.len();
        &self.conc[sp * n..(sp + 1) * n]
    }

    /// Mixing of porewater on top of the Darcy flow: mechanical dispersion, turbulence reaching
    /// into the top of the bed, and burrowing animals.
    pub fn porewater_mixing(
        &self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        darcy: &DarcyFlowCache,
        bed_shear_pa: &[f32],
    ) -> PorewaterMixing {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n_layers = self.dims.total_layers();
        let dx = self.dims.dx_horiz;
        let cols = self.dims.columns();
        let dy_sand: Vec<f32> = (0..cols).map(|c| self.shape.layer_m(bed, c)).collect();
        let grain = bed.grain_diameter_mm * 1e-3;
        // Upwind advection already spreads solutes like a dispersivity of half a cell, so only add
        // what that lacks along the flow.
        let along = |cell: f32| (DISPERSIVITY_ALONG * grain - 0.5 * cell).max(0.0);
        let across = DISPERSIVITY_ACROSS * grain;
        let d_ref = D_MOL[SP_O2];
        let mut vertical = vec![0.0_f32; self.dims.len()];
        let mut horizontal = vertical.clone();
        for k in 0..n_layers {
            for iz in 0..nz {
                for ix in 0..nx {
                    let col = idx_2d(ix, iz, nx);
                    let i = idx_sand(ix, k, iz, nx, nz);
                    let dy_sand = dy_sand[col];
                    let depth = if k == 0 {
                        (n_layers - 1) as f32 * dy_sand + 0.5 * bed.plenum_height_m
                    } else {
                        ((n_layers - 1 - k) as f32 + 0.5) * dy_sand
                    };
                    let reach = (-depth / TURBULENT_MIXING_DEPTH_M).exp();
                    let u_star = (bed_shear_pa[col].max(0.0) / DENSITY).sqrt();
                    let turbulent = baked.sand_open_fraction[col]
                        * (interfacial_mixing_ratio(
                            u_star,
                            grain,
                            darcy.k_sand_m2,
                            d_ref,
                            KINEMATIC_VISCOSITY,
                        ) - 1.0)
                        * d_ref
                        * reach;
                    // Small burrowers pass the screen in the bed
                    let animals = self.bioturbation_diff[i];
                    let v = darcy.vp_mag[i].max(1e-12);
                    let vy2 = (darcy.vp_y[i] / v).powi(2);
                    let vh2 = 1.0 - vy2;
                    vertical[i] = v * (along(dy_sand) * vy2 + across * vh2) + turbulent + animals;
                    horizontal[i] = v * (along(dx) * vh2 + across * (0.5 + 0.5 * vy2)) + animals;
                }
            }
        }
        PorewaterMixing {
            vertical,
            horizontal,
            dx,
            dy_sand,
            dy_plenum: solver_plenum_m(bed),
            porosity: solver_porosity(bed.porosity),
            rock: self.rock.clone(),
        }
    }

    /// Burrowing animals work buried particles up and down through the sand layers.
    fn mix_solids(&mut self, bed: &JaubertBedConfig, dt_s: f32) {
        let cols = self.dims.columns();
        let n_layers = self.dims.total_layers();
        for k in 1..n_layers - 1 {
            for col in 0..cols {
                let dy = self.shape.layer_m(bed, col);
                let (a, b) = (k * cols + col, (k + 1) * cols + col);
                if self.rock[a] || self.rock[b] {
                    continue;
                }
                let d = SOLID_BIOMIXING_RATIO
                    * 0.5
                    * (self.bioturbation_diff[a] + self.bioturbation_diff[b]);
                let f = 0.5 * (1.0 - (-2.0 * d * dt_s / (dy * dy)).exp());
                for stock in [&mut self.buried_detritus_g, &mut self.aged_organic_c_mol] {
                    let moved = f * (stock[b] - stock[a]);
                    stock[a] += moved;
                    stock[b] -= moved;
                }
            }
        }
    }

    /// Local redox ladder, spontaneous aragonite dissolution and benthic organic input in every
    /// sand and plenum cell (transport is solved jointly with the water column in
    /// `BulkChemState::step`).
    #[allow(clippy::too_many_arguments)]
    pub fn react(
        &mut self,
        bed: &JaubertBedConfig,
        sand_temp_c: &[f32],
        salinity_ppt: f32,
        reaction_params: &PoreReactionParams,
        dt_s: f32,
    ) {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n_sand = self.dims.len();

        self.mix_solids(bed, dt_s);

        // Local redox ladder + spontaneous aragonite dissolution in every sand & plenum cell,
        // integrated in sub-steps of at most `MAX_REACTION_SUBSTEP_S` (cells are independent).
        let n_sub = ((dt_s / MAX_REACTION_SUBSTEP_S).ceil() as usize).max(1);
        let sub_dt = dt_s / n_sub as f32;
        let grains = PhosphateOnGrains::new(solver_porosity(bed.porosity));
        // The plenum has no grains
        if self.po4_on_grains.len() != n_sand {
            self.po4_on_grains = (0..n_sand)
                .map(|i| match i / (nx * nz) {
                    0 => 0.0,
                    _ => grains.settled(self.conc[SP_PO4 * n_sand + i], self.ph[i]),
                })
                .collect();
        }
        let conc = &self.conc;
        let guilds = &self.guilds;
        let dp = DetritusParams::default();
        let rock = &self.rock;
        let results: Vec<_> = (0..n_sand)
            .into_par_iter()
            .filter(|&i| !rock[i])
            .map(|sidx| {
                let k = sidx / (nx * nz);
                let mut rp = *reaction_params;
                // Plenum void has less aragonite surface area than packed sand grains, still buffers gently
                if k == 0 {
                    rp.k_arag_diss *= PLENUM_DISSOLUTION;
                    rp.v_aero_max *= PLENUM_BREATHING;
                }
                let mut c = [0.0_f32; N_SPECIES];
                let mut g = [0.0_f32; N_GUILDS];
                for s in 0..N_SPECIES {
                    c[s] = conc[s * n_sand + sidx];
                }
                for gi in 0..N_GUILDS {
                    g[gi] = guilds[gi * n_sand + sidx];
                }
                let ca_before = c[SP_CA];
                let vol = self.pore_volume(bed, sidx).max(1e-12);
                let mut fresh = self.buried_detritus_g[sidx];
                let mut aged = self.aged_organic_c_mol[sidx];
                let mut held = self.po4_on_grains[sidx];
                let mut carb = None;
                for _ in 0..n_sub {
                    // Solid organic matter dissolves slowly; only then can bacteria use it
                    let f_t = q10_rate(sand_temp_c[sidx]);
                    let dissolved_g = fresh * (1.0 - (-K_LABILE_PER_S * f_t * sub_dt).exp());
                    fresh -= dissolved_g;
                    let o2 = c[SP_O2].max(0.0);
                    let oxic =
                        AGED_ANOXIC_FACTOR + (1.0 - AGED_ANOXIC_FACTOR) * o2 / (K_O2_AERO + o2);
                    let a = aged * (1.0 - (-K_AGED_PER_S * f_t * oxic * sub_dt).exp());
                    aged -= a;
                    let slow = AGING_SHARE * dissolved_g * dp.mol_c_per_g;
                    aged += slow;
                    c[SP_DOC] += (dissolved_g * dp.mol_c_per_g - slow + a) / vol;
                    c[SP_TAN] += dissolved_g * dp.mol_n_per_g / vol;
                    c[SP_PO4] += dissolved_g * dp.mol_p_per_g / vol;
                    c[SP_TA] += dissolved_g * (dp.mol_n_per_g - dp.mol_p_per_g) / vol;
                    let now = step_pore_reactions_cell(
                        &mut c,
                        &mut g,
                        sand_temp_c[sidx],
                        salinity_ppt,
                        &rp,
                        sub_dt,
                    );
                    if k > 0 {
                        grains.exchange(&mut c[SP_PO4], &mut held, now.ph, sub_dt);
                    }
                    carb = Some(now);
                }
                let carb = carb.expect("at least one reaction sub-step");
                let dissolved =
                    (c[SP_CA] - ca_before).max(0.0) as f64 * self.pore_volume(bed, sidx) as f64;
                (
                    sidx,
                    (c, g, carb.ph, carb.omega_arag, dissolved, fresh, aged, held),
                )
            })
            .collect();
        for (sidx, (c, g, ph, omega, dissolved, fresh, aged, held)) in results {
            for s in 0..N_SPECIES {
                self.conc[s * n_sand + sidx] = c[s];
            }
            for gi in 0..N_GUILDS {
                self.guilds[gi * n_sand + sidx] = g[gi];
            }
            self.ph[sidx] = ph;
            self.buried_detritus_g[sidx] = fresh;
            self.aged_organic_c_mol[sidx] = aged;
            self.po4_on_grains[sidx] = held;
            self.omega_arag[sidx] = omega;
            self.cumulative_arag_dissolved_mol += dissolved;
        }
    }

    /// Mean oxygen, pH and nitrate in the plenum, or at the bottom of the sand without one, and the highest
    /// and the mean sulfide of the bed.
    pub fn summary_stats(&self) -> (f32, f32, f32, f32, f32) {
        let n_cols = self.dims.columns();
        let n_sand = self.dims.len();
        let mut plenum_o2 = 0.0_f64;
        let mut plenum_ph = 0.0_f64;
        let mut plenum_no3 = 0.0_f64;
        let mut max_h2s = 0.0_f32;
        let mut mean_h2s = 0.0_f64;

        let deepest: Vec<usize> = (0..n_sand.div_ceil(n_cols.max(1)))
            .map(|k| k * n_cols..(k + 1) * n_cols)
            .map(|layer| layer.filter(|&i| !self.rock[i]).collect::<Vec<_>>())
            .find(|cells| !cells.is_empty())
            .unwrap_or_default();
        for &i in &deepest {
            plenum_o2 += self.conc[SP_O2 * n_sand + i] as f64;
            plenum_ph += self.ph[i] as f64;
            plenum_no3 += self.conc[SP_NO3 * n_sand + i] as f64;
        }
        let n_cols = deepest.len();
        for i in 0..n_sand {
            let h = self.conc[SP_H2S * n_sand + i];
            mean_h2s += h as f64;
            if h > max_h2s {
                max_h2s = h;
            }
        }
        (
            (plenum_o2 / n_cols.max(1) as f64) as f32,
            (plenum_ph / n_cols.max(1) as f64) as f32,
            (plenum_no3 / n_cols.max(1) as f64) as f32,
            max_h2s,
            (mean_h2s / n_sand.max(1) as f64) as f32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permeability_matches_measured_carbonate_sands() {
        // Rasheed et al. 2004, table of permeability at porosity 0.42
        for (grain_mm, measured) in [(0.829, 3.75e-10_f32), (0.221, 1.37e-11)] {
            let ratio = kozeny_carman_permeability(grain_mm, 0.42) / measured;
            assert!((0.6..1.7).contains(&ratio), "{grain_mm} mm: ratio {ratio}");
        }
    }
}
