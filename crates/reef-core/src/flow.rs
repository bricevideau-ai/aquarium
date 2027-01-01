//! Phase 1A: Quasi-steady D3Q19 Regularized LBM + Smagorinsky LES water flow solver.
//!
//! Uses a **two-level coarse-to-fine multigrid spin-up**:
//! 1. Runs `coarse_steps` on the `2 cm` grid (`30 x 15 x 20 = 9k` cells) so the pump jet
//!    completes multiple full tank-wide recirculation turnovers around the live rock in ~100 ms.
//! 2. Prolongates the converged 3D gyre onto the `1 cm` fine grid (`60 x 30 x 40 = 72k` cells)
//!    and refines with `warmup_steps + average_steps` to resolve rock wakes, boundary layers,
//!    and sand-bed dynamic pressure gradients `P_bed(x, z)`.

use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use reef_kernels::granular::log_law_drag;
use reef_kernels::lbm::{
    feq, lbm_init_cell, lbm_step_row, population, row_scratch, LbmCells, LbmParams, LbmRow, CS2,
    MIN_TAU, Q,
};
use reef_kernels::scalar::{FaceFluxes, MIN_FLUID_FRAC};
use reef_kernels::seawater::DENSITY;
pub(crate) use reef_kernels::seawater::KINEMATIC_VISCOSITY as SEAWATER_NU;
use reef_kernels::units::LPH_PER_M3_S;
use reef_kernels::{idx_2d, idx_3d, CellKind, GridDims2D, GridDims3D};
use reef_procgen::BakedAquascape;

use crate::obstruction::WaterShape;
use crate::pumps::{common_cycle_s, PumpConfig};

mod solve;
pub(crate) use solve::solve_flow_at;

/// Drag of the sand on the water between its grains, per step: at the surface, what each metre of depth
/// adds, and the most.
const SAND_DRAG_TOP: f32 = 0.35;
const SAND_DRAG_PER_M: f32 = 60.0;
const SAND_DRAG_MOST: f32 = 0.96;
/// Least size of a pump's outlet on the grid, and how far from a surface its flow is read, in cells.
const LEAST_RESOLVED_CELLS: f32 = 1.2;
/// Weight below which a cell gets none of a pump's thrust.
const LEAST_THRUST: f32 = 1e-3;
/// Fastest jet on the grid, in cells per step, and the least it is taken for (m/s).
const JET_CELLS_PER_STEP: f32 = 0.085;
const LEAST_JET_M_S: f32 = 0.05;
/// Speeds and densities (lattice units) that a solve may start from.
const START_SPEED: f32 = 0.12;
const START_DENSITY: [f32; 2] = [0.9, 1.1];
/// The same for the flow that the viewer runs.
const LIVE_START_SPEED: f32 = 0.1;
/// Least viscosity on the grid (lattice units).
const LEAST_NU_LAT: f32 = 1e-4;
/// Steps averaged at the end of the coarse solve.
const COARSE_AVERAGE_STEPS: usize = 40;
/// A run may end this share of a cycle early.
const CYCLE_SLACK: f32 = 0.1;

/// Laminar boundary layer over an element of this length (m): `1.6 sqrt(nu L / U) Sc^-1/3`, and the
/// Schmidt number of the solutes.
const ELEMENT_M: f32 = 0.04;
const DBL_FACTOR: f32 = 1.6;
const SCHMIDT: f32 = 500.0;
/// Thinnest and thickest diffusive boundary layer (m).
const DBL_LIMITS_M: [f32; 2] = [5.0e-5, 3.0e-3];
/// Friction coefficient of the water over glass and rock, for the speed 1 to 2 cm from them. With the
/// viscous stress added, it stays within 30% of the law of the wall for a smooth surface from 1 to
/// 20 cm/s (see the tests). Sand has the drag of its grains instead (`granular::log_law_drag`).
const FRICTION: f32 = 0.0035;
/// Columns whose sand is open to the water by no more than this count as covered by rock.
pub(crate) const OPEN_SAND_FRAC: f32 = 0.05;
/// Yoshizawa constant relating Smagorinsky eddy viscosity to sub-grid TKE.
const SGS_CK: f32 = 0.094;
/// Mass-transfer gain of purely oscillatory flow over steady flow of the same speed
/// (Falter et al. 2004 used 1.3-1.4 for a wave-driven reef flat; Reidenbach et al. 2006 measured
/// 1.6-2.9 inside branching corals at 1-5 s periods). The conservative end is used.
const WAVE_MASS_TRANSFER_GAIN: f32 = 0.4;
/// Time on the fine grid before and during the average with pulsing pumps, relative to that on the
/// coarse grid. At the default 31 s and ten seconds a turn: see `examples/pump_turns.rs`.
const RUN_UP: f32 = 1.2;
const AVERAGED: f32 = 1.2;
/// Cells of the fine grid in a tank of 60 x 40 x 40 cm.
const USUAL_CELLS: f32 = 96_000.0;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct FlowSolveOptions {
    /// Steps on the `2 cm` coarse grid to establish full tank recirculation rapidly.
    pub coarse_steps: usize,
    /// Fine `1 cm` grid refinement steps after prolongation.
    pub warmup_steps: usize,
    /// Final averaging window on the `1 cm` grid.
    pub average_steps: usize,
    pub smagorinsky_cs: f32,
}

impl FlowSolveOptions {
    /// The usual flow with so many steps; few of them for tests.
    pub fn steps(coarse: usize, warmup: usize, average: usize) -> Self {
        Self {
            coarse_steps: coarse,
            warmup_steps: warmup,
            average_steps: average,
            ..Default::default()
        }
    }
}

impl Default for FlowSolveOptions {
    fn default() -> Self {
        Self {
            // Enough for the slow tank-wide gyre to settle: the pressure it puts on the sand
            // needs ~10x longer than the jets (checked against 20000 steps)
            coarse_steps: 9000,
            warmup_steps: 450,
            average_steps: 300,
            smagorinsky_cs: 0.10,
        }
    }
}

/// Quasi-steady cached flow state spanning the `1 cm` LBM grid, `2 cm` bulk grid,
/// `30 x 20` sand/surface interfaces, and 2D surface patches.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FlowFieldCache {
    pub lbm_dims: GridDims3D,
    pub bulk_dims: GridDims3D,
    pub col_dims: GridDims2D,
    pub dt_lbm_s: f32,
    pub cell_kind: Vec<u8>,

    // Fine 1 cm time-averaged fields (X -> Y -> Z)
    pub vel_x: Vec<f32>,
    pub vel_y: Vec<f32>,
    pub vel_z: Vec<f32>,
    pub vel_mag: Vec<f32>,
    pub pressure_pa: Vec<f32>,
    pub nu_turb: Vec<f32>,

    // Coarsened 2 cm bulk grid fields (X -> Y -> Z) for Phase 1C heat & Phase 2 chemistry
    pub bulk_vel_x: Vec<f32>,
    pub bulk_vel_y: Vec<f32>,
    pub bulk_vel_z: Vec<f32>,
    pub bulk_nu_turb: Vec<f32>,
    pub bulk_fluid_frac: Vec<f32>,
    /// Divergence-free volumetric face fluxes (`m^3/s`) on the `2 cm` grid: one value per cell
    /// for its `+x` / `+y` / `+z` face (see `reef_kernels::scalar::FaceFluxes`).
    pub bulk_face_flux_x: Vec<f64>,
    pub bulk_face_flux_y: Vec<f64>,
    pub bulk_face_flux_z: Vec<f64>,
    /// Max cell divergence of the projected face fluxes, relative to the max face flux.
    pub bulk_flux_divergence_rel: f32,
    /// Number of open `1 cm` faces on each `2 cm` face (projection conductance), `[x, y, z]`.
    pub bulk_face_weight: [Vec<f64>; 3],
    /// Face fluxes used for solute transport: the closed-tank fluxes re-projected so that water
    /// drawn down into the sand bed by Darcy percolation, and returned elsewhere, is balanced by
    /// the bulk circulation (`[x, y, z]`, `m^3/s`). Set by `couple_bed_exchange`.
    pub chem_face_flux: [Vec<f64>; 3],
    /// `true` for `2 cm` cells connected (through open faces) to the main body of tank water;
    /// small enclosed pockets (e.g. a cave sealed by rock and sand) are `false`.
    pub bulk_main_water: Vec<bool>,
    /// Remaining mismatch of `chem_face_flux` against its bed-exchange target (relative).
    pub chem_flux_mismatch_rel: f32,

    // 2D interface fields (30 x 20) for Phase 1B/1C and Phase 2 Darcy percolation
    pub bed_pressure_pa: Vec<f32>,
    /// `true` for sand columns whose surface touches the main body of tank water, so
    /// `bed_pressure_pa` is meaningful. Water sealed under rock has no defined pressure.
    pub bed_open: Vec<bool>,
    pub bed_shear_pa: Vec<f32>,
    /// Near-surface water speed driving gas exchange and evaporation: the mean flow under the
    /// lid combined (in quadrature) with the wave box's surface orbital velocity, if any.
    pub surface_agitation_ms: Vec<f32>,
    /// The mean-flow part of `surface_agitation_ms`.
    pub surface_agitation_flow_ms: Vec<f32>,

    /// Turbulent kinetic energy (m^2/s^2) on the `1 cm` grid: velocity variance resolved over the
    /// averaging window plus the Smagorinsky sub-grid part.
    pub tke_m2s2: Vec<f32>,

    // Per-surface-patch cached hydrodynamics
    /// Mean tangential speed beside the patch.
    pub patch_flow_speed_ms: Vec<f32>,
    /// RMS of the turbulent velocity fluctuations along the patch.
    pub patch_turb_rms_ms: Vec<f32>,
    /// RMS of the wave box's oscillatory velocity along the patch.
    pub patch_wave_rms_ms: Vec<f32>,
    pub patch_wall_shear_pa: Vec<f32>,
    pub patch_dbl_thickness_m: Vec<f32>,
    /// Wave box standing wave the patch statistics include.
    pub wave: Option<crate::wavebox::StandingWave>,
    /// How the flow swings with pumps that pulse or take turns; `None` if they run steadily. Saves keep
    /// it apart.
    #[serde(skip)]
    pub swing: Option<PumpSwing>,

    // Summary diagnostics
    pub mean_speed_ms: f32,
    pub max_speed_ms: f32,
    pub bed_pressure_std_pa: f32,
    pub mass_drift_rel: f32,
}

/// Flow of pumps that pulse or take turns, on the `1 cm` grid. All other fields of a
/// [`FlowFieldCache`] are means over whole cycles, `tke_m2s2` includes this swing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PumpSwing {
    /// Root mean square of what the velocity departs from its mean (m/s).
    pub rms_ms: Vec<f32>,
    /// Velocity at the start of a cycle, x, y and z (m/s).
    pub start: [Vec<f32>; 3],
}

fn classify_grid(
    baked: &BakedAquascape,
    shape: &WaterShape,
    dims: GridDims3D,
) -> (Vec<u8>, Vec<f32>) {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let n_cells = dims.len();
    let mut cell_kind = vec![CellKind::Fluid as u8; n_cells];
    let mut brinkman_drag = vec![0.0_f32; n_cells];

    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let idx = idx_3d(ix, iy, iz, nx, ny);
                let c = dims.cell_center(ix, iy, iz);
                let ys = baked.field.sand_height(c[0], c[2])
                    + shape.sand_shift(c[0], c[2], baked.lbm_dims.dx);

                if baked.field.eval_rock_sdf(c) <= 0.0 {
                    cell_kind[idx] = CellKind::SolidRockOrGlass as u8;
                } else if c[1] < ys {
                    cell_kind[idx] = CellKind::PorousSand as u8;
                    let depth = (ys - c[1]).max(0.0);
                    brinkman_drag[idx] = (SAND_DRAG_TOP + depth * SAND_DRAG_PER_M)
                        .clamp(SAND_DRAG_TOP, SAND_DRAG_MOST);
                } else if iy == ny - 1 {
                    cell_kind[idx] = CellKind::TopFreeSlip as u8;
                } else {
                    cell_kind[idx] = CellKind::Fluid as u8;
                }
            }
        }
    }
    (cell_kind, brinkman_drag)
}

/// Share of a pump's thrust applied to one cell.
struct PumpActuatorCell {
    idx: usize,
    /// Index of the pump.
    pump: usize,
    /// Body force on the cell (lattice units).
    force_lat: [f32; 3],
}

/// Pump jets as momentum sources. A jet is defined by its momentum flux `rho Q u0`, with
/// `u0 = Q / A` the mean speed through the outlet: entrainment multiplies the flow the jet moves
/// but conserves that momentum (Hussein, Capp & George 1994). The thrust is spread over a compact
/// Gaussian disc at the outlet, about as wide as the nozzle, and drives whatever water is there.
fn build_pump_actuators(
    dims: GridDims3D,
    cell_kind: &[u8],
    pumps: &[PumpConfig],
    u_scale: f32,
) -> Vec<PumpActuatorCell> {
    let (nx, ny, nz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
    let dx = dims.dx;
    let mut out = Vec::new();

    for (pi, pump) in pumps.iter().enumerate() {
        if pump.flow_rate_lph <= 0.0 {
            continue;
        }
        let dir = pump.normalized_dir();
        // Kinematic thrust Q u0 (m^4/s^2), then in lattice units
        let thrust = pump.flow_rate_lph / LPH_PER_M3_S * pump.outlet_speed_ms();
        let thrust_lat = thrust / (u_scale * u_scale * dx * dx);
        let rad = pump.nozzle_radius_m.max(LEAST_RESOLVED_CELLS * dx);
        let half_len = LEAST_RESOLVED_CELLS * dx;
        let start = out.len();
        let mut w_sum = 0.0_f32;
        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    if CellKind::from_u8(cell_kind[idx]) != CellKind::Fluid {
                        continue;
                    }
                    let c = dims.cell_center(ix, iy, iz);
                    let r = [
                        c[0] - pump.position[0],
                        c[1] - pump.position[1],
                        c[2] - pump.position[2],
                    ];
                    let axial = r[0] * dir[0] + r[1] * dir[1] + r[2] * dir[2];
                    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2] - axial * axial;
                    let w = (-r2 / (rad * rad) - (axial / half_len).powi(2)).exp();
                    if w > LEAST_THRUST {
                        w_sum += w;
                        out.push(PumpActuatorCell {
                            idx,
                            pump: pi,
                            force_lat: [dir[0] * w, dir[1] * w, dir[2] * w],
                        });
                    }
                }
            }
        }
        for cell in &mut out[start..] {
            for f in &mut cell.force_lat {
                *f *= thrust_lat / w_sum;
            }
        }
    }
    out
}

/// Pumps that pulse or take turns, on the clock of an LBM run.
struct PumpClock<'a> {
    pumps: &'a [PumpConfig],
    dt_s: f32,
    /// The run ends at the start of a cycle.
    steps: usize,
}

impl PumpClock<'_> {
    /// Thrust of each pump at `step`, relative to that at full flow: it goes with the square of the flow.
    fn thrust(&self, step: usize) -> Vec<f32> {
        let t = (step as f64 - self.steps as f64) * self.dt_s as f64;
        self.pumps
            .iter()
            .map(|p| p.schedule.flow_at(t).powi(2))
            .collect()
    }
}

/// How much of the computer a flow may take while it is solved.
#[derive(Debug, Default)]
pub(crate) struct Pace {
    /// Half of the threads, as long as nobody waits for it, and fewer if a viewer draws.
    in_background: bool,
    awaited: AtomicBool,
}

impl Pace {
    pub(crate) fn in_background() -> Self {
        Self {
            in_background: true,
            ..Self::default()
        }
    }

    /// Somebody waits for the flow from now on.
    pub(crate) fn hurry(&self) {
        self.awaited.store(true, Ordering::Relaxed);
    }

    /// Called between two steps of a solve: one that nobody waits for lets other heavy work go first.
    fn make_way(&self) {
        if self.in_background {
            crate::threads::let_heavy_pass(|| self.awaited.load(Ordering::Relaxed));
        }
    }

    /// Fewest of `n` parts of a step that one thread takes on.
    fn least_share(&self, n: usize) -> usize {
        let share = match (self.in_background, self.awaited.load(Ordering::Relaxed)) {
            (false, _) => return 1,
            // The simulation waits then, but the pictures go on
            _ if crate::threads::is_viewed() => crate::threads::FOR_FLOW,
            (_, true) => return 1,
            _ => 2,
        };
        (n / (rayon::current_num_threads() / share).max(1)).max(1)
    }
}

/// Run LBM iterations on an arbitrary 3D grid with optional initial velocity/density seed.
#[allow(clippy::too_many_arguments)]
fn run_lbm_grid(
    dims: GridDims3D,
    cell_kind: &[u8],
    brinkman_drag: &[f32],
    canopy: &[[f32; 4]],
    actuators: &[PumpActuatorCell],
    params: &LbmParams,
    init_vel_rho: Option<(&[f32], &[f32], &[f32], &[f32])>,
    warmup_steps: usize,
    average_steps: usize,
    clock: Option<&PumpClock>,
    pace: &Pace,
) -> LbmAverages {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let n_cells = dims.len();

    let mut f_curr = vec![0.0_f32; Q * n_cells];
    let mut f_next = vec![0.0_f32; Q * n_cells];
    let mut rho_buf = vec![1.0_f32; n_cells];
    let mut ux_buf = vec![0.0_f32; n_cells];
    let mut uy_buf = vec![0.0_f32; n_cells];
    let mut uz_buf = vec![0.0_f32; n_cells];
    let mut nut_buf = vec![0.0_f32; n_cells];

    if let Some((ivx, ivy, ivz, irho)) = init_vel_rho {
        for idx in 0..n_cells {
            if CellKind::from_u8(cell_kind[idx]) == CellKind::SolidRockOrGlass {
                lbm_init_cell(idx, nx, &mut f_curr);
            } else {
                let r = irho[idx].clamp(START_DENSITY[0], START_DENSITY[1]);
                let ux = ivx[idx].clamp(-START_SPEED, START_SPEED);
                let uy = ivy[idx].clamp(-START_SPEED, START_SPEED);
                let uz = ivz[idx].clamp(-START_SPEED, START_SPEED);
                rho_buf[idx] = r;
                ux_buf[idx] = ux;
                uy_buf[idx] = uy;
                uz_buf[idx] = uz;
                for q in 0..Q {
                    f_curr[population(idx, q, nx)] = feq(q, r, ux, uy, uz);
                }
            }
        }
    } else {
        for idx in 0..n_cells {
            lbm_init_cell(idx, nx, &mut f_curr);
        }
    }

    let mut force_x = vec![0.0_f32; n_cells];
    let mut force_y = vec![0.0_f32; n_cells];
    let mut force_z = vec![0.0_f32; n_cells];
    for act in actuators {
        force_x[act.idx] += act.force_lat[0];
        force_y[act.idx] += act.force_lat[1];
        force_z[act.idx] += act.force_lat[2];
    }

    /// Velocity, density, eddy viscosity and square of the speed of a cell, added up over the steps.
    const SUMS: usize = 6;
    let mut sums = vec![[0.0_f32; SUMS]; n_cells];
    // Rounding errors of a long sum near 1 would drown the pressure: sum the small differences
    let rho_base = if clock.is_some() { 1.0 } else { 0.0 };

    let total_steps = warmup_steps + average_steps.max(1);
    let slab_size = nx * ny;

    let initial_mass: f64 = rho_buf
        .iter()
        .enumerate()
        .filter(|&(i, _)| CellKind::from_u8(cell_kind[i]) != CellKind::SolidRockOrGlass)
        .map(|(_, &r)| r as f64)
        .sum::<f64>()
        .max(1.0);

    for step in 0..total_steps {
        pace.make_way();
        if let Some(clock) = clock {
            let thrust = clock.thrust(step);
            for act in actuators {
                for f in [&mut force_x, &mut force_y, &mut force_z] {
                    f[act.idx] = 0.0;
                }
            }
            for act in actuators {
                let s = thrust[act.pump];
                force_x[act.idx] += s * act.force_lat[0];
                force_y[act.idx] += s * act.force_lat[1];
                force_z[act.idx] += s * act.force_lat[2];
            }
        }
        let cells = LbmCells {
            kind: cell_kind,
            brinkman_drag,
            canopy,
            force: [&force_x, &force_y, &force_z],
        };
        f_next
            .par_chunks_mut(slab_size * Q)
            .zip(rho_buf.par_chunks_mut(slab_size))
            .zip(ux_buf.par_chunks_mut(slab_size))
            .zip(uy_buf.par_chunks_mut(slab_size))
            .zip(uz_buf.par_chunks_mut(slab_size))
            .zip(nut_buf.par_chunks_mut(slab_size))
            .zip(sums.par_chunks_mut(slab_size))
            .enumerate()
            .with_min_len(pace.least_share(dims.nz as usize))
            .for_each_init(
                || vec![0.0_f32; row_scratch(nx)],
                |scratch, (iz, ((((((f_slab, rho_s), ux_s), uy_s), uz_s), nut_s), sums))| {
                    for iy in 0..ny {
                        let row = nx * iy..nx * (iy + 1);
                        let mut out = LbmRow {
                            f: &mut f_slab[row.start * Q..row.end * Q],
                            rho: &mut rho_s[row.clone()],
                            u: [
                                &mut ux_s[row.clone()],
                                &mut uy_s[row.clone()],
                                &mut uz_s[row.clone()],
                            ],
                            nu_turb: &mut nut_s[row],
                        };
                        lbm_step_row([iy, iz], params, &cells, &f_curr, scratch, &mut out);
                    }
                    if step < warmup_steps {
                        return;
                    }
                    for (i, sum) in sums.iter_mut().enumerate() {
                        let u = [ux_s[i], uy_s[i], uz_s[i]];
                        let u2 = u[0] * u[0] + u[1] * u[1] + u[2] * u[2];
                        let now = [u[0], u[1], u[2], rho_s[i] - rho_base, nut_s[i], u2];
                        for (sum, x) in sum.iter_mut().zip(now) {
                            *sum += x;
                        }
                    }
                },
            );

        std::mem::swap(&mut f_curr, &mut f_next);
    }

    let final_mass: f64 = rho_buf
        .iter()
        .enumerate()
        .filter(|&(i, _)| CellKind::from_u8(cell_kind[i]) != CellKind::SolidRockOrGlass)
        .map(|(_, &r)| r as f64)
        .sum();
    let mass_drift_rel = ((final_mass - initial_mass).abs() / initial_mass) as f32;

    let inv_avg = 1.0 / average_steps.max(1) as f32;
    let mean = |k: usize| -> Vec<f32> { sums.iter().map(|s| s[k] * inv_avg).collect() };
    let [acc_ux, acc_uy, acc_uz, mut acc_rho, acc_nut, acc_u2]: [_; SUMS] =
        std::array::from_fn(mean);
    for rho in &mut acc_rho {
        *rho += rho_base;
    }
    // Resolved turbulent kinetic energy over the window: (<|u|^2> - |<u>|^2) / 2
    let acc_tke: Vec<f32> = (0..n_cells)
        .map(|i| {
            let m2 = acc_ux[i] * acc_ux[i] + acc_uy[i] * acc_uy[i] + acc_uz[i] * acc_uz[i];
            (0.5 * (acc_u2[i] - m2)).max(0.0)
        })
        .collect();

    LbmAverages {
        ux: acc_ux,
        uy: acc_uy,
        uz: acc_uz,
        rho: acc_rho,
        nu_turb: acc_nut,
        tke: acc_tke,
        last: [ux_buf, uy_buf, uz_buf],
        mass_drift_rel,
    }
}

/// Time averages of one LBM run (lattice units).
struct LbmAverages {
    ux: Vec<f32>,
    uy: Vec<f32>,
    uz: Vec<f32>,
    rho: Vec<f32>,
    nu_turb: Vec<f32>,
    /// Resolved turbulent kinetic energy (velocity variance / 2) over the averaging window.
    tke: Vec<f32>,
    /// Velocity at the end of the run.
    last: [Vec<f32>; 3],
    mass_drift_rel: f32,
}

/// Borrow the projected `2 cm` face fluxes in the form the scalar transport kernels expect.
impl FlowFieldCache {
    pub fn bulk_face_fluxes(&self) -> FaceFluxes<'_> {
        FaceFluxes {
            x: &self.bulk_face_flux_x,
            y: &self.bulk_face_flux_y,
            z: &self.bulk_face_flux_z,
        }
    }

    /// Face fluxes for solute transport, including the sand-bed exchange (see `chem_face_flux`).
    pub fn chem_face_fluxes(&self) -> FaceFluxes<'_> {
        FaceFluxes {
            x: &self.chem_face_flux[0],
            y: &self.chem_face_flux[1],
            z: &self.chem_face_flux[2],
        }
    }

    /// Couple the bulk circulation to the Darcy porewater exchange through the open sand surface.
    ///
    /// `top_bulk_idx[col]` is the bulk cell above sand column `col` and `q_top[col]` the discharge
    /// out of the bed into that cell (`m^3/s`, negative = water drawn down into the bed). Each bulk
    /// cell must then send `sum q_top` more water to its neighbours than it receives, so the
    /// solute face fluxes are re-projected to that target: with it, a uniform concentration
    /// stays uniform while water and solutes circulate through the bed.
    /// Include (or remove) a wave box's standing wave in the patch statistics and surface
    /// agitation. The mean flow is unchanged: a linear standing wave has no mean.
    pub fn apply_wave_box(
        &mut self,
        baked: &BakedAquascape,
        wave: Option<&crate::wavebox::StandingWave>,
    ) {
        self.wave = wave.copied();
        let n_cols = self.surface_agitation_flow_ms.len();
        let cd = baked.col_dims;
        for col in 0..n_cols {
            let base = self.surface_agitation_flow_ms[col];
            let wave_rms = match wave {
                Some(w) => {
                    let cx = col % cd.nx as usize;
                    let cz = col / cd.nx as usize;
                    let p = [
                        (cx as f32 + 0.5) * cd.dx,
                        w.surface_y - 1e-4,
                        (cz as f32 + 0.5) * cd.dx,
                    ];
                    let a = w.velocity_amplitude(p);
                    (a[0] * a[0] + a[2] * a[2]).sqrt() * std::f32::consts::FRAC_1_SQRT_2
                }
                None => 0.0,
            };
            self.surface_agitation_ms[col] = (base * base + wave_rms * wave_rms).sqrt();
        }
        self.update_patch_hydrodynamics(baked);
    }

    /// Near-wall speed, turbulence, wave motion, wall shear and diffusive boundary layer (DBL)
    /// thickness for every surface patch.
    ///
    /// The DBL follows a laminar boundary layer over a ~4 cm element (`ELEMENT_M`),
    /// with `U` the RMS speed seen by the surface: the mean tangential flow, the turbulent
    /// fluctuations and the wave's oscillatory velocity combined in quadrature (mass transfer
    /// scales with the time-averaged speed, Falter et al. 2004). Oscillatory flow thins the DBL
    /// further at the same speed (`WAVE_MASS_TRANSFER_GAIN`, weighted by the wave's share of the
    /// kinetic energy).
    pub fn update_patch_hydrodynamics(&mut self, baked: &BakedAquascape) {
        let dims = self.lbm_dims;
        let (nx, ny) = (dims.nx as usize, dims.ny as usize);
        let dx = dims.dx;
        let wave = self.wave;
        let sc_factor = SCHMIDT.powf(-1.0 / 3.0);
        let n_patches = baked.patches.len();
        self.patch_flow_speed_ms.resize(n_patches, 0.0);
        self.patch_turb_rms_ms.resize(n_patches, 0.0);
        self.patch_wave_rms_ms.resize(n_patches, 0.0);
        self.patch_wall_shear_pa.resize(n_patches, 0.0);
        self.patch_dbl_thickness_m
            .resize(n_patches, DBL_LIMITS_M[1]);

        for i in 0..n_patches {
            let n = baked.patches.normal(i);
            let sp = [
                baked.patches.pos_x[i] + n[0] * (LEAST_RESOLVED_CELLS * dx),
                baked.patches.pos_y[i] + n[1] * (LEAST_RESOLVED_CELLS * dx),
                baked.patches.pos_z[i] + n[2] * (LEAST_RESOLVED_CELLS * dx),
            ];
            let (ix, iy, iz) = dims.world_to_clamped_cell(sp);
            let fi = idx_3d(ix, iy, iz, nx, ny);
            let tangential = |v: [f32; 3]| -> f32 {
                let vn = v[0] * n[0] + v[1] * n[1] + v[2] * n[2];
                let t = [v[0] - vn * n[0], v[1] - vn * n[1], v[2] - vn * n[2]];
                (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt()
            };
            let ut = tangential([self.vel_x[fi], self.vel_y[fi], self.vel_z[fi]]);
            // Isotropic fluctuations: two tangential components of variance 2k/3 each.
            let u_turb = (4.0 / 3.0 * self.tke_m2s2[fi]).sqrt();
            let u_wave = wave
                .map(|w| tangential(w.velocity_amplitude(sp)) * std::f32::consts::FRAC_1_SQRT_2)
                .unwrap_or(0.0);
            let u_eff = (ut * ut + u_turb * u_turb + u_wave * u_wave).sqrt();
            let wave_share = if u_eff > 1e-6 {
                (u_wave * u_wave) / (u_eff * u_eff)
            } else {
                0.0
            };
            let gain = 1.0 + WAVE_MASS_TRANSFER_GAIN * wave_share;

            self.patch_flow_speed_ms[i] = ut;
            self.patch_turb_rms_ms[i] = u_turb;
            self.patch_wave_rms_ms[i] = u_wave;
            self.patch_wall_shear_pa[i] = DENSITY
                * (FRICTION * u_eff * u_eff + (SEAWATER_NU + self.nu_turb[fi]) * u_eff / dx);
            self.patch_dbl_thickness_m[i] =
                (DBL_FACTOR * (SEAWATER_NU * ELEMENT_M / u_eff.max(1e-4)).sqrt() * sc_factor
                    / gain)
                    .clamp(DBL_LIMITS_M[0], DBL_LIMITS_M[1]);
        }
    }

    pub fn couple_bed_exchange(&mut self, top_bulk_idx: &[usize], q_top: &[f32]) {
        let bn = self.bulk_dims.len();
        let mut target = vec![0.0_f64; bn];
        for (col, &bi) in top_bulk_idx.iter().enumerate() {
            target[bi] += q_top[col] as f64;
        }
        let mut flux = [
            self.bulk_face_flux_x.clone(),
            self.bulk_face_flux_y.clone(),
            self.bulk_face_flux_z.clone(),
        ];
        self.chem_flux_mismatch_rel = project_face_fluxes(
            self.bulk_dims,
            &self.bulk_fluid_frac,
            &mut flux,
            &self.bulk_face_weight,
            &target,
        );
        self.chem_face_flux = flux;
    }
}

#[inline]
fn is_open_fine(kind: u8) -> bool {
    let k = CellKind::from_u8(kind);
    k == CellKind::Fluid || k == CellKind::TopFreeSlip
}

/// Build volumetric face fluxes on the `2 cm` bulk grid from the time-averaged `1 cm` LBM field,
/// then remove their discrete divergence with a weighted pressure projection so that every
/// open `2 cm` cell has exactly zero net volumetric flux.
///
/// 1. Each coarse face flux is the sum of the four fine-face fluxes `0.5 (u_a + u_b) dx_f^2`
///    between open fine cells (a closed fine face carries nothing).
/// 2. Solve `sum_f w_f (phi_i - phi_j) = div_i` (conjugate gradient, per connected fluid
///    component, `w_f` = open fine-face count) and correct `q_f += w_f (phi_j - phi_i)`.
///
/// Returns the `[x, y, z]` flux arrays and the remaining max relative divergence.
#[allow(clippy::too_many_arguments)]
fn build_bulk_face_fluxes(
    fdims: GridDims3D,
    bdims: GridDims3D,
    kind_fine: &[u8],
    vel_x: &[f32],
    vel_y: &[f32],
    vel_z: &[f32],
    bulk_fluid_frac: &[f32],
) -> ([Vec<f64>; 3], [Vec<f64>; 3], f32) {
    let fnx = fdims.nx as usize;
    let fny = fdims.ny as usize;
    let fnz = fdims.nz as usize;
    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bnz = bdims.nz as usize;
    let bn = bdims.len();
    let dxf2 = fdims.dx * fdims.dx;
    let open_c = |i: usize| bulk_fluid_frac[i] > MIN_FLUID_FRAC;

    // flux[axis][cell] and conductance weight[axis][cell] (open fine faces on that coarse face)
    let mut flux = [vec![0.0_f64; bn], vec![0.0_f64; bn], vec![0.0_f64; bn]];
    let mut weight = [vec![0.0_f64; bn], vec![0.0_f64; bn], vec![0.0_f64; bn]];

    for bz in 0..bnz {
        for by in 0..bny {
            for bx in 0..bnx {
                let bi = idx_3d(bx, by, bz, bnx, bny);
                if !open_c(bi) {
                    continue;
                }
                for axis in 0..3 {
                    let (nbx, nby, nbz) = match axis {
                        0 => (bx + 1, by, bz),
                        1 => (bx, by + 1, bz),
                        _ => (bx, by, bz + 1),
                    };
                    if nbx >= bnx || nby >= bny || nbz >= bnz {
                        continue;
                    }
                    if !open_c(idx_3d(nbx, nby, nbz, bnx, bny)) {
                        continue;
                    }
                    let mut q = 0.0_f64;
                    let mut w = 0.0_f64;
                    for a in 0..2 {
                        for b in 0..2 {
                            // fine cell on the low side of the coarse face, and its neighbour across it
                            let (fx, fy, fz) = match axis {
                                0 => (2 * bx + 1, 2 * by + a, 2 * bz + b),
                                1 => (2 * bx + a, 2 * by + 1, 2 * bz + b),
                                _ => (2 * bx + a, 2 * by + b, 2 * bz + 1),
                            };
                            let (gx, gy, gz) = match axis {
                                0 => (fx + 1, fy, fz),
                                1 => (fx, fy + 1, fz),
                                _ => (fx, fy, fz + 1),
                            };
                            if gx >= fnx || gy >= fny || gz >= fnz {
                                continue;
                            }
                            let fa = idx_3d(fx, fy, fz, fnx, fny);
                            let fb = idx_3d(gx, gy, gz, fnx, fny);
                            if !is_open_fine(kind_fine[fa]) || !is_open_fine(kind_fine[fb]) {
                                continue;
                            }
                            let u = match axis {
                                0 => 0.5 * (vel_x[fa] + vel_x[fb]),
                                1 => 0.5 * (vel_y[fa] + vel_y[fb]),
                                _ => 0.5 * (vel_z[fa] + vel_z[fb]),
                            };
                            q += (u * dxf2) as f64;
                            w += 1.0;
                        }
                    }
                    flux[axis][bi] = q;
                    weight[axis][bi] = w;
                }
            }
        }
    }

    let zero_target = vec![0.0_f64; bn];
    let div_rel = project_face_fluxes(bdims, bulk_fluid_frac, &mut flux, &weight, &zero_target);
    (flux, weight, div_rel)
}

/// Largest face-connected component of open `1 cm` cells (the main tank water).
fn fine_main_water(dims: GridDims3D, kind: &[u8]) -> Vec<bool> {
    let (nx, ny, nz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
    let mut comp = vec![0u32; kind.len()]; // 0 = not visited
    let mut sizes = vec![0usize];
    let mut stack = Vec::new();
    for start in 0..kind.len() {
        if comp[start] != 0 || !is_open_fine(kind[start]) {
            continue;
        }
        let id = sizes.len() as u32;
        let mut size = 0usize;
        comp[start] = id;
        stack.push(start);
        while let Some(c) = stack.pop() {
            size += 1;
            let (x, y, z) = (c % nx, (c / nx) % ny, c / (nx * ny));
            let mut visit = |inside: bool, n: usize| {
                if inside && comp[n] == 0 && is_open_fine(kind[n]) {
                    comp[n] = id;
                    stack.push(n);
                }
            };
            visit(x > 0, c.wrapping_sub(1));
            visit(x + 1 < nx, c + 1);
            visit(y > 0, c.wrapping_sub(nx));
            visit(y + 1 < ny, c + nx);
            visit(z > 0, c.wrapping_sub(nx * ny));
            visit(z + 1 < nz, c + nx * ny);
        }
        sizes.push(size);
    }
    let main = (1..sizes.len()).max_by_key(|&i| sizes[i]).unwrap_or(0) as u32;
    comp.iter().map(|&c| c != 0 && c == main).collect()
}

/// Label the largest face-connected component of open `2 cm` cells (the main tank water).
fn main_water_mask(
    bdims: GridDims3D,
    bulk_fluid_frac: &[f32],
    weight: &[Vec<f64>; 3],
) -> Vec<bool> {
    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bn = bdims.len();
    let strides = [1usize, bnx, bnx * bny];
    let mut comp = vec![usize::MAX; bn];
    let mut sizes = Vec::new();
    let mut stack = Vec::new();
    for start in 0..bn {
        if bulk_fluid_frac[start] <= MIN_FLUID_FRAC || comp[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let mut size = 0usize;
        comp[start] = id;
        stack.push(start);
        while let Some(c) = stack.pop() {
            size += 1;
            for axis in 0..3 {
                let st = strides[axis];
                if weight[axis][c] > 0.0 && comp[c + st] == usize::MAX {
                    comp[c + st] = id;
                    stack.push(c + st);
                }
                if c >= st && weight[axis][c - st] > 0.0 && comp[c - st] == usize::MAX {
                    comp[c - st] = id;
                    stack.push(c - st);
                }
            }
        }
        sizes.push(size);
    }
    let main = (0..sizes.len()).max_by_key(|&i| sizes[i]);
    comp.iter()
        .map(|&c| Some(c) == main && c != usize::MAX)
        .collect()
}

/// Weighted pressure projection of `2 cm` face fluxes: adjust `flux` so that every open cell's
/// net outflow to its bulk neighbours equals `target[i]` (`m^3/s`; zero for a closed tank, or the
/// net porewater discharge the sand bed returns into that cell). The target is made consistent
/// by removing its mean over each connected fluid component. Returns the remaining max
/// mismatch relative to the max face flux.
fn project_face_fluxes(
    bdims: GridDims3D,
    bulk_fluid_frac: &[f32],
    flux: &mut [Vec<f64>; 3],
    weight: &[Vec<f64>; 3],
    target: &[f64],
) -> f32 {
    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bnz = bdims.nz as usize;
    let bn = bdims.len();
    let open_c = |i: usize| bulk_fluid_frac[i] > MIN_FLUID_FRAC;

    // Neighbour iteration helper over weighted faces: (neighbour, weight, outward flux)
    let neighbours = |bi: usize, flux: &[Vec<f64>; 3], out: &mut [(usize, f64, f64); 6]| -> usize {
        let bx = bi % bnx;
        let by = (bi / bnx) % bny;
        let bz = bi / (bnx * bny);
        let mut k = 0;
        let mut push = |n: usize, w: f64, q: f64, k: &mut usize| {
            if w > 0.0 {
                out[*k] = (n, w, q);
                *k += 1;
            }
        };
        if bx + 1 < bnx {
            push(bi + 1, weight[0][bi], flux[0][bi], &mut k);
        }
        if bx > 0 {
            push(bi - 1, weight[0][bi - 1], -flux[0][bi - 1], &mut k);
        }
        if by + 1 < bny {
            push(bi + bnx, weight[1][bi], flux[1][bi], &mut k);
        }
        if by > 0 {
            push(bi - bnx, weight[1][bi - bnx], -flux[1][bi - bnx], &mut k);
        }
        if bz + 1 < bnz {
            push(bi + bnx * bny, weight[2][bi], flux[2][bi], &mut k);
        }
        if bz > 0 {
            push(
                bi - bnx * bny,
                weight[2][bi - bnx * bny],
                -flux[2][bi - bnx * bny],
                &mut k,
            );
        }
        k
    };

    // Mismatch between the current net outflow and the target, per open cell
    let mut nb = [(0usize, 0.0_f64, 0.0_f64); 6];
    let mut div = vec![0.0_f64; bn];
    for bi in 0..bn {
        if open_c(bi) {
            let k = neighbours(bi, flux, &mut nb);
            div[bi] = nb[..k].iter().map(|e| e.2).sum::<f64>() - target[bi];
        }
    }

    // Connected components (closed boundaries => each component's divergence sums to zero);
    // remove any round-off mean per component so the singular system stays consistent.
    let mut comp = vec![usize::MAX; bn];
    let mut n_comp = 0;
    let mut stack = Vec::new();
    for start in 0..bn {
        if !open_c(start) || comp[start] != usize::MAX {
            continue;
        }
        comp[start] = n_comp;
        stack.push(start);
        while let Some(c) = stack.pop() {
            let k = neighbours(c, flux, &mut nb);
            for e in &nb[..k] {
                if comp[e.0] == usize::MAX {
                    comp[e.0] = n_comp;
                    stack.push(e.0);
                }
            }
        }
        n_comp += 1;
    }
    let mut comp_sum = vec![0.0_f64; n_comp];
    let mut comp_cnt = vec![0usize; n_comp];
    for bi in 0..bn {
        if comp[bi] != usize::MAX {
            comp_sum[comp[bi]] += div[bi];
            comp_cnt[comp[bi]] += 1;
        }
    }
    for bi in 0..bn {
        if comp[bi] != usize::MAX {
            div[bi] -= comp_sum[comp[bi]] / comp_cnt[comp[bi]] as f64;
        }
    }

    // Conjugate gradient on L phi = div, with (L phi)_i = sum_f w_f (phi_i - phi_j)
    let apply = |x: &[f64], y: &mut [f64], nb: &mut [(usize, f64, f64); 6]| {
        for bi in 0..bn {
            if comp[bi] == usize::MAX {
                y[bi] = 0.0;
                continue;
            }
            let k = neighbours(bi, flux, nb);
            let mut acc = 0.0;
            for e in &nb[..k] {
                acc += e.1 * (x[bi] - x[e.0]);
            }
            y[bi] = acc;
        }
    };
    let mut phi = vec![0.0_f64; bn];
    let mut r = div.clone();
    let mut p = r.clone();
    let mut ap = vec![0.0_f64; bn];
    let mut rr: f64 = r.iter().map(|v| v * v).sum();
    // Absolute stopping criterion tied to the face-flux scale, so a tiny correction (e.g. the
    // bed-exchange target) is still resolved to round-off relative to the circulation.
    let q_scale = flux
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0_f64, |a, &v| a.max(v.abs()))
        .max(1e-30);
    let rr_stop = (1e-13 * q_scale).powi(2) * bn as f64;
    for _ in 0..20000 {
        if rr <= rr_stop {
            break;
        }
        apply(&p, &mut ap, &mut nb);
        let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
        if pap <= 0.0 {
            break;
        }
        let alpha = rr / pap;
        for i in 0..bn {
            phi[i] += alpha * p[i];
            r[i] -= alpha * ap[i];
        }
        let rr_new: f64 = r.iter().map(|v| v * v).sum();
        let beta = rr_new / rr;
        for i in 0..bn {
            p[i] = r[i] + beta * p[i];
        }
        rr = rr_new;
    }

    // Correct fluxes: q_f += w_f (phi_j - phi_i) on the face from i to its + neighbour j. Each cell's
    // net outflow then changes by -(L phi)_i, so the corrected divergence is div - L phi = 0.
    let strides = [1usize, bnx, bnx * bny];
    for axis in 0..3 {
        for bi in 0..bn {
            let w = weight[axis][bi];
            if w > 0.0 {
                let j = bi + strides[axis];
                flux[axis][bi] += w * (phi[j] - phi[bi]);
            }
        }
    }

    // Report the remaining divergence
    let mut max_q = 1e-30_f64;
    for axis in 0..3 {
        for v in &flux[axis] {
            max_q = max_q.max(v.abs());
        }
    }
    let mut max_div = 0.0_f64;
    for bi in 0..bn {
        if open_c(bi) {
            let k = neighbours(bi, flux, &mut nb);
            let d: f64 = nb[..k].iter().map(|e| e.2).sum::<f64>() - target[bi];
            max_div = max_div.max(d.abs());
        }
    }

    (max_div / max_q) as f32
}

/// The flow in a tank as baked, from water at rest.
pub fn solve_quasi_steady_flow(
    baked: &BakedAquascape,
    pumps: &[PumpConfig],
    opts: FlowSolveOptions,
) -> FlowFieldCache {
    solve_flow(baked, pumps, &WaterShape::default(), None, opts)
}

/// The flow around corals and moved sand (`shape`), found from the flow `start` or from water at rest.
pub fn solve_flow(
    baked: &BakedAquascape,
    pumps: &[PumpConfig],
    shape: &WaterShape,
    start: Option<&FlowFieldCache>,
    opts: FlowSolveOptions,
) -> FlowFieldCache {
    solve_flow_at(baked, pumps, shape, start, opts, &Pace::default())
}

/// Everything a time-resolved (live) LBM run needs, on a grid `refine` times finer than the
/// simulation's `1 cm` lattice. Used by the viewer to run the same regularized Smagorinsky LES
/// continuously (on the GPU) instead of freezing a time average.
///
/// The lattice velocity scale is the same as in [`solve_quasi_steady_flow`] (acoustic scaling:
/// the time step shrinks with the cell size), so jets keep the same lattice Mach number.
#[derive(Clone, Debug)]
pub struct LiveFlowSetup {
    pub dims: GridDims3D,
    pub dt_s: f32,
    /// Metres per second per lattice velocity unit.
    pub u_scale: f32,
    pub tau0: f32,
    pub smagorinsky_cs: f32,
    /// [`CellKind`] per cell, `X -> Y -> Z`.
    pub cell_kind: Vec<u8>,
    pub brinkman_drag: Vec<f32>,
    /// Pump thrust per cell: lattice body force `xyz` at full flow, `w` = 1 where it acts.
    pub actuator: Vec<[f32; 4]>,
    /// Index into `pumps` of the actuator in each cell (`u8::MAX` = none).
    pub actuator_pump: Vec<u8>,
    /// Drag of the corals per cell, in lattice units: along x, y and z, and the creeping speed (see
    /// `reef_kernels::lbm::lbm_step_cell`).
    pub canopy: Vec<[f32; 4]>,
    /// Initial lattice velocity, trilinearly resampled: the cached mean flow, or that at the start of a
    /// cycle of pulsing pumps.
    pub init_velocity: Vec<[f32; 3]>,
}

/// Build a [`LiveFlowSetup`] for `refine` (1 = the simulation grid, 2 = `5 mm`, ...).
pub fn live_flow_setup(
    baked: &BakedAquascape,
    pumps: &[PumpConfig],
    shape: &WaterShape,
    cache: &FlowFieldCache,
    smagorinsky_cs: f32,
    refine: u32,
) -> LiveFlowSetup {
    let refine = refine.max(1);
    let base = cache.lbm_dims;
    let dims = GridDims3D::new(
        base.nx * refine,
        base.ny * refine,
        base.nz * refine,
        base.dx / refine as f32,
        base.origin,
    );
    let dt_s = cache.dt_lbm_s / refine as f32;
    let u_scale = dims.dx / dt_s;
    let nu_lat0 = (SEAWATER_NU * dt_s / (dims.dx * dims.dx)).max(LEAST_NU_LAT);
    let tau0 = 3.0 * nu_lat0 + 0.5;

    let (cell_kind, brinkman_drag) = classify_grid(baked, shape, dims);
    let mut canopy = shape.lattice_drag(base, refine as usize, dims, u_scale);
    canopy.resize(dims.len(), [0.0; 4]);
    let mut actuator = vec![[0.0_f32; 4]; dims.len()];
    let mut actuator_pump = vec![u8::MAX; dims.len()];
    for (pi, pump) in pumps.iter().enumerate() {
        for act in build_pump_actuators(dims, &cell_kind, std::slice::from_ref(pump), u_scale) {
            let f = act.force_lat;
            actuator[act.idx] = [f[0], f[1], f[2], 1.0];
            actuator_pump[act.idx] = pi.min(254) as u8;
        }
    }

    let (bnx, bny, bnz) = (base.nx as usize, base.ny as usize, base.nz as usize);
    let [from_x, from_y, from_z] = match &cache.swing {
        Some(s) => [&s.start[0], &s.start[1], &s.start[2]],
        None => [&cache.vel_x, &cache.vel_y, &cache.vel_z],
    };
    let sample = |field: &[f32], p: [f32; 3]| -> f32 {
        let fx = ((p[0] - base.origin[0]) / base.dx - 0.5).clamp(0.0, (bnx - 1) as f32);
        let fy = ((p[1] - base.origin[1]) / base.dx - 0.5).clamp(0.0, (bny - 1) as f32);
        let fz = ((p[2] - base.origin[2]) / base.dx - 0.5).clamp(0.0, (bnz - 1) as f32);
        let (x0, y0, z0) = (fx as usize, fy as usize, fz as usize);
        let (x1, y1, z1) = (
            (x0 + 1).min(bnx - 1),
            (y0 + 1).min(bny - 1),
            (z0 + 1).min(bnz - 1),
        );
        let (tx, ty, tz) = (fx - x0 as f32, fy - y0 as f32, fz - z0 as f32);
        let v = |x, y, z| field[idx_3d(x, y, z, bnx, bny)];
        let lx = |y, z| v(x0, y, z) * (1.0 - tx) + v(x1, y, z) * tx;
        let ly = |z| lx(y0, z) * (1.0 - ty) + lx(y1, z) * ty;
        ly(z0) * (1.0 - tz) + ly(z1) * tz
    };
    let (nx, ny, nz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
    let mut init_velocity = vec![[0.0_f32; 3]; dims.len()];
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let i = idx_3d(ix, iy, iz, nx, ny);
                if CellKind::from_u8(cell_kind[i]) == CellKind::SolidRockOrGlass {
                    continue;
                }
                let c = dims.cell_center(ix, iy, iz);
                init_velocity[i] = [
                    (sample(from_x, c) / u_scale).clamp(-LIVE_START_SPEED, LIVE_START_SPEED),
                    (sample(from_y, c) / u_scale).clamp(-LIVE_START_SPEED, LIVE_START_SPEED),
                    (sample(from_z, c) / u_scale).clamp(-LIVE_START_SPEED, LIVE_START_SPEED),
                ];
            }
        }
    }

    LiveFlowSetup {
        dims,
        dt_s,
        u_scale,
        tau0,
        smagorinsky_cs,
        cell_kind,
        brinkman_drag,
        actuator,
        actuator_pump,
        canopy,
        init_velocity,
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    /// Speed over friction speed at `y_plus` from a smooth wall: Reichardt's curve, which is `y+` at the
    /// wall and the usual `ln(y+) / 0.41 + 5.1` away from it.
    fn smooth_wall(y_plus: f32) -> f32 {
        (1.0 + 0.41 * y_plus).ln() / 0.41
            + 7.3 * (1.0 - (-y_plus / 11.0).exp() - y_plus / 11.0 * (-y_plus / 3.0).exp())
    }

    #[test]
    fn drag_on_glass_follows_the_law_of_the_wall() {
        let dx = 0.01;
        for u in [0.01_f32, 0.02, 0.05, 0.1, 0.2] {
            let model = FRICTION + SEAWATER_NU / (u * dx);
            let mut u_star = 0.05 * u;
            for _ in 0..100 {
                let y_plus = u_star * LEAST_RESOLVED_CELLS * dx / SEAWATER_NU;
                u_star = 0.5 * (u_star + u / smooth_wall(y_plus));
            }
            let law = (u_star / u).powi(2);
            assert!(
                (model / law - 1.0).abs() < 0.3,
                "{u} m/s: {model}, law {law}"
            );
        }
    }

    #[test]
    fn live_setup_keeps_lattice_velocity_scale() {
        let config = crate::config::TankConfig::default();
        let field = reef_procgen::AquascapeField::from_config(
            config.dimensions,
            config.bed.clone(),
            &config.aquascape,
        );
        let baked = reef_procgen::bake_aquascape(field);
        let opts = FlowSolveOptions {
            coarse_steps: 0,
            warmup_steps: 2,
            average_steps: 2,
            smagorinsky_cs: 0.1,
        };
        let cache = solve_quasi_steady_flow(&baked, &config.pumps, opts);
        let s1 = live_flow_setup(
            &baked,
            &config.pumps,
            &WaterShape::default(),
            &cache,
            0.1,
            1,
        );
        let s2 = live_flow_setup(
            &baked,
            &config.pumps,
            &WaterShape::default(),
            &cache,
            0.1,
            2,
        );
        assert_eq!(s1.cell_kind, cache.cell_kind);
        assert_eq!(s2.dims.len(), 8 * s1.dims.len());
        assert!((s1.u_scale - s2.u_scale).abs() < 1e-4 * s1.u_scale);
        assert!(s1.actuator.iter().any(|a| a[3] > 0.0));
        assert!(s2.actuator.iter().any(|a| a[3] > 0.0));
        assert!(s2.tau0 > 0.5);
    }

    #[test]
    fn wave_box_thins_boundary_layers_and_is_reversible() {
        let config = crate::config::TankConfig::default();
        let field = reef_procgen::AquascapeField::from_config(
            config.dimensions,
            config.bed.clone(),
            &config.aquascape,
        );
        let baked = reef_procgen::bake_aquascape(field);
        let opts = FlowSolveOptions {
            coarse_steps: 200,
            warmup_steps: 20,
            average_steps: 20,
            smagorinsky_cs: 0.1,
        };
        let mut cache = solve_quasi_steady_flow(&baked, &config.pumps, opts);
        assert!(cache.tke_m2s2.iter().all(|k| k.is_finite() && *k >= 0.0));
        let dbl0 = cache.patch_dbl_thickness_m.clone();
        let agit0 = cache.surface_agitation_ms.clone();
        let n = baked.sand_height_2d.len() as f32;
        let bed_y = baked.sand_height_2d.iter().sum::<f32>() / n;
        let wave = crate::wavebox::StandingWave::new(
            &crate::wavebox::WaveBoxConfig::default(),
            &config.dimensions,
            bed_y,
        );
        cache.apply_wave_box(&baked, Some(&wave));
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        assert!(mean(&cache.patch_dbl_thickness_m) < 0.9 * mean(&dbl0));
        assert!(mean(&cache.surface_agitation_ms) > mean(&agit0));
        assert!(cache.patch_wave_rms_ms.iter().cloned().fold(0.0, f32::max) > 0.005);
        cache.apply_wave_box(&baked, None);
        assert_eq!(cache.patch_dbl_thickness_m, dbl0);
        assert_eq!(cache.surface_agitation_ms, agit0);
    }
}
