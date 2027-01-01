//! Live granular sand surface of the Jaubert bed.
//!
//! The top of the sand is a `2.5 mm` heightfield that evolves by the Exner equation
//! (`(1 - lambda) dh/dt = -div q`) under four processes:
//!
//! 1. **Bed load** from the near-bed flow, per size class (coarse aragonite + fines), with the
//!    Wilcock & Crowe (2003) surface-based model and a bed-slope correction.
//! 2. **Bioturbation creep**, Roering et al. (1999) nonlinear diffusion with a diffusivity set
//!    by the local meiofauna and sand-snail activity.
//! 3. **Avalanching**: any neighbour pair steeper than the failure angle (38 deg) exchanges sand
//!    until it stands at the angle of repose (34 deg).
//! 4. **Animals**: volume-conserving plough / excavate / sift / convey operations for diggers.
//!
//! Every cell carries a Hirano active layer (top `2 d_coarse`) with its own fines fraction over a
//! substrate with another. The columns against the four glass walls also keep a layered record in
//! `2 mm` slices (fines fraction and time since the slice was last at the surface), mixed by
//! particle biodiffusion and sorted by kinetic sieving, which the viewer shows through the glass.
//!
//! Once a day the layers of the bed and the water in it ([`crate::bed_shape`]) and the flow
//! ([`crate::obstruction`]) follow it. Only the light grid stays baked from the initial bed: changes here
//! are millimetres except where animals dig.

use reef_kernels::granular::{
    log_law_drag, nonlinear_creep_factor, particle_biodiffusivity, slope_critical_factor,
    TwoClassBed, ANIMAL_REACH_M, RHO_W,
};
use reef_kernels::units::{SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::{cell_2d, idx_2d, idx_3d, CellKind};
use reef_procgen::config::JaubertBedConfig;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::flow::FlowFieldCache;
use crate::obstruction::WaterShape;

/// Heightfield cell size (m).
pub const SAND_DX_M: f32 = 0.0025;
/// Stratigraphy slice thickness of the wall columns (m).
pub const WALL_BIN_M: f32 = 0.002;
/// Fines grain size (m): broken and dissolving aragonite, fecal pellets.
pub const FINES_D_M: f32 = 0.0004;
/// Initial fines fraction of the bed.
pub const INITIAL_FINES: f32 = 0.03;
/// Fines fraction at which the coarse pores are full and sieving stops.
pub const FINES_PORE_FULL: f32 = 0.35;
/// Lowest the sand may be dug or eroded to: this far above the plenum screen (m).
const SCREEN_COVER_M: f32 = 0.005;
/// Gap kept under rock overhangs (m).
const CEILING_GAP_M: f32 = 0.002;
/// Cells with less clearance than this under rock are part of the rock footing (m).
const MIN_CLEARANCE_M: f32 = 0.006;
/// Largest bed-height change per transport substep (m).
const MAX_DH_PER_SUBSTEP_M: f32 = 0.0003;
/// e-folding time for diatom films to recolonise freshly turned grains (s).
pub const BIOFILM_REGROWTH_S: f32 = 1.5 * SECONDS_PER_DAY;
/// Bed thickness turned over that counts as fully fresh (m).
const FRESH_DH_M: f32 = 0.0005;
/// Sand slides where it is steeper than the first angle, until it stands at the second (degrees).
const FAILURE_DEG: f32 = 38.0;
const REPOSE_DEG: f32 = 34.0;
/// Thickness of the active layer in coarse grains.
const ACTIVE_GRAINS: f32 = 2.0;
/// The search for rock above the sand (m): where it starts, how far it goes, and its shortest step.
const CEILING_START_M: f32 = 0.0005;
const CEILING_REACH_M: f32 = 0.06;
const CEILING_STEP_M: f32 = 0.0015;
/// Room for the sand at the glass to pile up (m).
const WALL_HEADROOM_M: f32 = 0.05;
/// Height (m) above the sand at which the current is taken where the grid has none, the least such
/// height, and the height at which the wave box moves the water over it.
const USUAL_SAMPLE_M: f32 = 0.005;
const LEAST_SAMPLE_M: f32 = 0.002;
const WAVE_SAMPLE_M: f32 = 0.003;
/// Shear (Pa) below which no grain moves.
const LEAST_MOVING_PA: f32 = 0.05;
/// Creep goes at most this much faster on a steep slope than on a gentle one.
const MOST_CREEP: f32 = 10.0;
/// Share of the longest stable step for the creep, and for mixing between the slices at the glass.
const CREEP_STABILITY: f32 = 0.2;
const MIXING_STABILITY: f32 = 0.25;
const MAX_MIXING_STEPS: usize = 64;
/// Passes of the avalanche: after a transport substep, and after rock was moved.
const SLIDES_PER_SUBSTEP: usize = 200;
const SLIDES_AFTER_ROCK: usize = 4000;
/// Slides thinner than this (m) are left out, and substrate thinner than this is not sieved into.
const LEAST_SLIDE_M: f32 = 1e-7;
const LEAST_SUBSTRATE_M: f32 = 1e-4;
/// Animals: how far out the berms of a furrow lie, in widths; the cloud of fines that a sifter spits
/// out and the heap of a deposit feeder, in radii of the feeding spot, and the least weight of a
/// cell in that heap.
const BERM_WIDTHS: f32 = 1.5;
const CLOUD_RADII: f32 = 1.5;
const HEAP_RADII: f32 = 0.4;
const LEAST_HEAP_WEIGHT: f32 = 0.05;
/// Sand that comes back is spread until no more than this share is left, or this far (m).
const LEFT_OVER: f32 = 1e-4;
const WIDEST_CAST_M: f32 = 0.5;
/// Bed load that counts as moving: 1 mm^2 of grains per hour (m^2/s).
const MOBILE_M2_S: f32 = 1e-6 / SECONDS_PER_HOUR;
/// Most transport substeps per call to [`SandSurface::step`].
const MAX_SUBSTEPS: usize = 240;

/// Running totals for diagnostics and tests.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SandCounters {
    /// Bed volume (incl. pores, m^3) moved across cell faces by the flow.
    pub bedload_m3: f64,
    /// Bed volume moved by bioturbation creep.
    pub creep_m3: f64,
    /// Bed volume moved by avalanches.
    pub avalanche_m3: f64,
    /// Bed volume moved by animals.
    pub animals_m3: f64,
}

/// Summary of the sand surface for telemetry.
#[derive(Clone, Copy, Debug, Default)]
pub struct SandSurfaceStats {
    /// RMS change of the bed height from the initial bed over open sand (mm).
    pub change_rms_mm: f32,
    /// Largest absolute change from the initial bed (mm).
    pub change_max_mm: f32,
    /// Mean fines fraction of the surface (active layer), %.
    pub surface_fines_pct: f32,
    /// Mean fines fraction of the substrate, %.
    pub substrate_fines_pct: f32,
    /// Steepest neighbour slope on open sand (deg).
    pub max_slope_deg: f32,
    /// Peak bed shear stress over open sand (Pa).
    pub max_bed_shear_pa: f32,
    /// Open sand cells where the bed load is above 1 mm^2/hour of grains.
    pub mobile_pct: f32,
    /// Total sand volume above the plenum screen (L, incl. pores).
    pub volume_l: f64,
}

/// Layered record of the sand in the columns against the glass.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WallStrata {
    /// Heightfield cell of each wall column.
    pub cells: Vec<u32>,
    /// Slices per column (bottom = plenum screen).
    pub n_bins: usize,
    /// Fines fraction per slice (`column * n_bins + slice`).
    pub fines: Vec<f32>,
    /// Seconds since the slice was last in the active layer.
    pub age_s: Vec<f32>,
}

/// The live sand surface (see the module docs).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SandSurface {
    pub nx: usize,
    pub nz: usize,
    pub dx: f32,
    /// Plenum screen height (bottom of the sand), m.
    pub base_y: f32,
    pub d_coarse_m: f32,
    pub porosity: f32,
    /// `tan` of the failure angle (38 deg) and of the angle of repose (34 deg).
    pub tan_fail: f32,
    pub tan_rest: f32,
    /// Hirano active-layer thickness (m).
    pub active_m: f32,
    /// Sand surface height (m).
    pub h: Vec<f32>,
    /// Initial sand surface height (m).
    pub h0: Vec<f32>,
    /// Rock overhang above the cell (m), `f32::MAX` if none within reach.
    pub ceiling: Vec<f32>,
    /// `false` under rock footings: the sand there is held by the rock.
    pub open: Vec<bool>,
    /// Fines fraction of the active layer.
    pub fines_active: Vec<f32>,
    /// Fines fraction of the substrate below it.
    pub fines_sub: Vec<f32>,
    /// Mean near-bed velocity `[u_x, u_z]` (m/s) from the LBM.
    pub bed_u: Vec<[f32; 2]>,
    /// Height of that velocity sample above the bed the flow was solved for (m).
    pub bed_z: Vec<f32>,
    /// How much higher than the initial bed the flow was solved for (m); empty: not at all.
    #[serde(skip)]
    pub(crate) level: Vec<f32>,
    /// Animals that dig are stopped here by a screen in the sand (m); 0: there is none.
    #[serde(skip)]
    pub(crate) stopped_y: f32,
    /// RMS near-bed velocity of the wave box and of pulsing pumps (m/s).
    pub wave_urms: Vec<f32>,
    /// Surface particle biodiffusivity of the last step (m^2/s).
    pub db_surface: Vec<f32>,
    /// How freshly the surface grains were turned over (`1` = just now, decays as biofilms
    /// regrow over about [`BIOFILM_REGROWTH_S`]).
    pub fresh: Vec<f32>,
    /// Index into `wall.cells` per cell, `u32::MAX` for interior cells.
    pub wall_of_cell: Vec<u32>,
    pub wall: WallStrata,
    pub counters: SandCounters,
}

#[inline]
pub(crate) fn bilinear(field: &[f32], nx: usize, nz: usize, dx: f32, x: f32, z: f32) -> f32 {
    let fx = (x / dx - 0.5).clamp(0.0, (nx - 1) as f32);
    let fz = (z / dx - 0.5).clamp(0.0, (nz - 1) as f32);
    let i0 = (fx.floor() as usize).min(nx - 1);
    let k0 = (fz.floor() as usize).min(nz - 1);
    let i1 = (i0 + 1).min(nx - 1);
    let k1 = (k0 + 1).min(nz - 1);
    let tx = fx - i0 as f32;
    let tz = fz - k0 as f32;
    let a = field[idx_2d(i0, k0, nx)] * (1.0 - tx) + field[idx_2d(i1, k0, nx)] * tx;
    let b = field[idx_2d(i0, k1, nx)] * (1.0 - tx) + field[idx_2d(i1, k1, nx)] * tx;
    a * (1.0 - tz) + b * tz
}

impl SandSurface {
    /// The rocks were moved: `fresh` is the surface of a new tank with this rock, which gets the relief
    /// and the grains that are there. `opened`: height (m) in each 2 cm column (`columns` along x) that rock filled within the bed and
    /// no longer does. Sand slides into it from all around.
    pub(crate) fn rearranged(&mut self, fresh: Self, opened: &[f32], columns: usize) {
        let was = std::mem::replace(self, fresh);
        for c in 0..self.len() {
            // Sand under an overhang or a footing lies below the rock
            self.h[c] = was.h[c].min(self.ceiling[c].max(self.h0[c]));
        }
        self.fines_active = was.fines_active;
        self.fines_sub = was.fines_sub;
        self.db_surface = was.db_surface;
        self.fresh = was.fresh;
        self.wall = was.wall;
        self.counters = was.counters;
        if opened.iter().any(|&h| h > 0.0) {
            let (rows, floor) = (opened.len() / columns, self.floor_y());
            for c in 0..self.len() {
                let (i, k) = (
                    c % self.nx * columns / self.nx,
                    c / self.nx * rows / self.nz,
                );
                self.h[c] = (self.h[c] - opened[k * columns + i]).max(floor);
            }
            self.avalanche(SLIDES_AFTER_ROCK);
        }
    }

    /// Build the live surface from the baked aquascape and its flow.
    pub fn new(baked: &BakedAquascape, flow: &FlowFieldCache) -> Self {
        let field = &baked.field;
        let tank = field.tank;
        let bed = &field.bed;
        let nx = (tank.length_x / SAND_DX_M).round() as usize;
        let nz = (tank.depth_z / SAND_DX_M).round() as usize;
        let dx = tank.length_x / nx as f32;
        let n = nx * nz;
        let base_y = bed.plenum_height_m;
        let mut h0 = vec![0.0f32; n];
        let mut ceiling = vec![f32::MAX; n];
        let mut open = vec![true; n];
        for k in 0..nz {
            for i in 0..nx {
                let c = idx_2d(i, k, nx);
                let x = (i as f32 + 0.5) * dx;
                let z = (k as f32 + 0.5) * dx;
                let y0 = field.sand_height(x, z);
                h0[c] = y0;
                // March up (sphere tracing) to the first rock above the sand
                let mut y = y0 + CEILING_START_M;
                while y < y0 + CEILING_REACH_M {
                    let d = field.eval_rock_sdf([x, y, z]);
                    if d < 0.0 {
                        ceiling[c] = y;
                        break;
                    }
                    y += d.max(CEILING_STEP_M);
                }
                if ceiling[c] - y0 < MIN_CLEARANCE_M {
                    open[c] = false;
                }
            }
        }

        // Wall columns: every cell touching the glass
        let mut wall_cells = Vec::new();
        let mut wall_of_cell = vec![u32::MAX; n];
        for k in 0..nz {
            for i in 0..nx {
                if i == 0 || k == 0 || i == nx - 1 || k == nz - 1 {
                    let c = idx_2d(i, k, nx);
                    wall_of_cell[c] = wall_cells.len() as u32;
                    wall_cells.push(c as u32);
                }
            }
        }
        let max_h = h0.iter().copied().fold(base_y, f32::max);
        let n_bins = ((max_h + WALL_HEADROOM_M - base_y) / WALL_BIN_M).ceil() as usize;
        let n_wall = wall_cells.len();
        let wall = WallStrata {
            cells: wall_cells,
            n_bins,
            fines: vec![INITIAL_FINES; n_wall * n_bins],
            age_s: vec![0.0; n_wall * n_bins],
        };

        let d_coarse_m = bed.grain_diameter_mm * 1e-3;
        let mut s = Self {
            nx,
            nz,
            dx,
            base_y,
            d_coarse_m,
            porosity: bed.porosity,
            tan_fail: FAILURE_DEG.to_radians().tan(),
            tan_rest: REPOSE_DEG.to_radians().tan(),
            active_m: ACTIVE_GRAINS * d_coarse_m,
            h: h0.clone(),
            h0,
            ceiling,
            open,
            fines_active: vec![INITIAL_FINES; n],
            fines_sub: vec![INITIAL_FINES; n],
            bed_u: vec![[0.0; 2]; n],
            bed_z: vec![USUAL_SAMPLE_M; n],
            level: Vec::new(),
            stopped_y: 0.0,
            wave_urms: vec![0.0; n],
            db_surface: vec![0.0; n],
            fresh: vec![0.0; n],
            wall_of_cell,
            wall,
            counters: SandCounters::default(),
        };
        s.mind_screen(bed);
        s.refresh_forcing(baked, flow);
        s
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.nx * self.nz
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn grains(&self) -> TwoClassBed {
        TwoClassBed {
            d_coarse_m: self.d_coarse_m,
            d_fine_m: FINES_D_M,
        }
    }

    #[inline]
    pub(crate) fn floor_y(&self) -> f32 {
        self.base_y + SCREEN_COVER_M
    }

    /// Remember the screen in the sand of `bed`, if it has one.
    pub(crate) fn mind_screen(&mut self, bed: &JaubertBedConfig) {
        /// Grains left lying on it (m).
        const ON_SCREEN_M: f32 = 0.0035;
        self.stopped_y = bed.screen_y().map_or(0.0, |y| y + ON_SCREEN_M);
    }

    /// How far down animals can dig, larger ones than the worms: to the screen, or to the bottom (m).
    #[inline]
    pub fn deepest_y(&self) -> f32 {
        self.floor_y().max(self.stopped_y)
    }

    /// Sand at `(x, z)` that such an animal can sink into (m).
    pub fn room_below(&self, x: f32, z: f32) -> f32 {
        (self.height_at(x, z) - self.deepest_y()).max(0.0)
    }

    /// Centre of cell `(i, k)` in world `(x, z)`.
    #[inline]
    pub fn cell_xz(&self, i: usize, k: usize) -> [f32; 2] {
        [(i as f32 + 0.5) * self.dx, (k as f32 + 0.5) * self.dx]
    }

    /// Cell containing world `(x, z)`.
    #[inline]
    pub fn cell_at(&self, x: f32, z: f32) -> (usize, usize) {
        cell_2d(x, z, self.dx, self.nx, self.nz)
    }

    /// Sand surface height at world `(x, z)` (bilinear).
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.h, self.nx, self.nz, self.dx, x, z)
    }

    /// Change of the sand surface from the initial bed at `(x, z)` (bilinear).
    pub fn change_at(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.h, self.nx, self.nz, self.dx, x, z)
            - bilinear(&self.h0, self.nx, self.nz, self.dx, x, z)
    }

    /// Freshness of the surface grains at `(x, z)` (bilinear, `0..1`).
    pub fn fresh_at(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.fresh, self.nx, self.nz, self.dx, x, z)
    }

    /// Surface fines fraction at `(x, z)` (bilinear).
    pub fn fines_at(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.fines_active, self.nx, self.nz, self.dx, x, z)
    }

    /// Unit surface normal at `(x, z)`.
    pub fn normal_at(&self, x: f32, z: f32) -> [f32; 3] {
        let e = self.dx;
        let hx = self.height_at(x + e, z) - self.height_at(x - e, z);
        let hz = self.height_at(x, z + e) - self.height_at(x, z - e);
        let n = [-hx, 2.0 * e, -hz];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        [n[0] / l, n[1] / l, n[2] / l]
    }

    /// Total sand volume above the plenum screen (m^3, including pores).
    pub fn total_volume_m3(&self) -> f64 {
        let a = (self.dx * self.dx) as f64;
        self.h
            .iter()
            .map(|&y| (y - self.base_y) as f64 * a)
            .sum::<f64>()
    }

    /// Total fines volume (m^3 of bed) in active layers and substrates.
    pub fn total_fines_m3(&self) -> f64 {
        let a = (self.dx * self.dx) as f64;
        let mut s = 0.0f64;
        for c in 0..self.len() {
            let t = self.substrate_thickness(c);
            s += (self.fines_active[c] * self.active_thickness(c) + self.fines_sub[c] * t) as f64;
        }
        s * a
    }

    /// Take the bed the flow was solved for from `shape`; columns of the flow grid are `dx` wide.
    pub(crate) fn follow(&mut self, shape: &WaterShape, dx: f32) {
        self.level.clear();
        if shape.sand.is_empty() {
            return;
        }
        for c in 0..self.len() {
            let [x, z] = self.cell_xz(c % self.nx, c / self.nx);
            self.level.push(shape.sand_shift(x, z, dx));
        }
    }

    /// Height of the bed the flow was solved for (m).
    fn solved_y(&self, c: usize) -> f32 {
        self.h0[c] + self.level.get(c).copied().unwrap_or(0.0)
    }

    /// Sample the near-bed flow and wave box (call after the flow or wave box changes).
    pub fn refresh_forcing(&mut self, baked: &BakedAquascape, flow: &FlowFieldCache) {
        let dims = flow.lbm_dims;
        let (lnx, lny, lnz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
        let ldx = dims.dx;
        let _ = baked;
        // Velocity and height above the bed of the first water cell over a column, and how much the
        // velocity swings with pulsing pumps
        let sample_col = |fx: usize, fz: usize, y_bed: f32| -> Option<([f32; 2], f32, f32)> {
            let iy0 = (((y_bed - dims.origin[1]) / ldx - 0.5).floor() as isize + 1).max(0) as usize;
            for iy in iy0..(iy0 + 3).min(lny) {
                let li = idx_3d(fx, iy, fz, lnx, lny);
                if CellKind::from_u8(flow.cell_kind[li]) == CellKind::Fluid {
                    let yc = dims.origin[1] + (iy as f32 + 0.5) * ldx;
                    let swing = flow.swing.as_ref().map_or(0.0, |s| s.rms_ms[li]);
                    return Some((
                        [flow.vel_x[li], flow.vel_z[li]],
                        (yc - y_bed).max(LEAST_SAMPLE_M),
                        swing,
                    ));
                }
            }
            None
        };
        for k in 0..self.nz {
            for i in 0..self.nx {
                let c = idx_2d(i, k, self.nx);
                let [x, z] = self.cell_xz(i, k);
                let y_bed = self.solved_y(c);
                let fx = ((x - dims.origin[0]) / ldx - 0.5).clamp(0.0, (lnx - 1) as f32);
                let fz = ((z - dims.origin[2]) / ldx - 0.5).clamp(0.0, (lnz - 1) as f32);
                let i0 = fx.floor() as usize;
                let k0 = fz.floor() as usize;
                let tx = fx - i0 as f32;
                let tz = fz - k0 as f32;
                let mut u = [0.0f32; 2];
                let mut zs = 0.0f32;
                let mut swing = 0.0f32;
                let mut wsum = 0.0f32;
                for (di, dk, w) in [
                    (0, 0, (1.0 - tx) * (1.0 - tz)),
                    (1, 0, tx * (1.0 - tz)),
                    (0, 1, (1.0 - tx) * tz),
                    (1, 1, tx * tz),
                ] {
                    let ci = (i0 + di).min(lnx - 1);
                    let ck = (k0 + dk).min(lnz - 1);
                    if w <= 0.0 {
                        continue;
                    }
                    if let Some((v, zz, s)) = sample_col(ci, ck, y_bed) {
                        u[0] += w * v[0];
                        u[1] += w * v[1];
                        zs += w * zz;
                        swing += w * s;
                        wsum += w;
                    }
                }
                if wsum > 1e-6 {
                    self.bed_u[c] = [u[0] / wsum, u[1] / wsum];
                    self.bed_z[c] = zs / wsum;
                } else {
                    self.bed_u[c] = [0.0; 2];
                    self.bed_z[c] = USUAL_SAMPLE_M;
                }
                let wave = flow.wave.map_or(0.0, |w| {
                    let a = w.velocity_amplitude([x, y_bed + WAVE_SAMPLE_M, z]);
                    (a[0] * a[0] + a[2] * a[2]).sqrt() * std::f32::consts::FRAC_1_SQRT_2
                });
                self.wave_urms[c] = if flow.swing.is_some() {
                    wave.hypot(swing / wsum.max(1e-6))
                } else {
                    wave
                };
            }
        }
    }

    /// Bed shear stress (Pa) of cell `c` from the log law over the grain roughness.
    #[inline]
    pub fn bed_shear_pa(&self, c: usize) -> f32 {
        let u = self.bed_u[c];
        let u2 = u[0] * u[0] + u[1] * u[1] + self.wave_urms[c] * self.wave_urms[c];
        // Erosion moves the bed away from the sample point and lowers the shear
        let z = (self.bed_z[c] + (self.solved_y(c) - self.h[c]))
            .clamp(0.5 * self.bed_z[c], 4.0 * self.bed_z[c]);
        RHO_W * log_law_drag(z, self.d_coarse_m) * u2
    }

    #[inline]
    fn active_thickness(&self, c: usize) -> f32 {
        (self.h[c] - self.base_y).clamp(0.0, self.active_m)
    }

    #[inline]
    fn substrate_thickness(&self, c: usize) -> f32 {
        (self.h[c] - self.base_y - self.active_m).max(0.0)
    }

    /// Remove `dh` of bed from the top of cell `c`. `fines_out`, if given, is the fines part of
    /// what leaves the active layer (bed load sorts by size); otherwise the removed sand has the
    /// composition of the layers it comes from. Returns the fines thickness removed.
    fn remove(&mut self, c: usize, dh: f32, fines_out: Option<f32>) -> f32 {
        if dh <= 0.0 {
            return 0.0;
        }
        let la = self.active_m;
        let fa = self.fines_active[c];
        let fs = self.fines_sub[c];
        let removed_f;
        let mut a_f = fa * la;
        if let Some(fo) = fines_out {
            let fo = fo.clamp(0.0, a_f.min(dh));
            removed_f = fo;
            a_f -= fo;
            // The active layer refills from the substrate below
            a_f += fs * dh.min(la);
        } else if dh <= la {
            removed_f = fa * dh;
            a_f = fa * (la - dh) + fs * dh;
        } else {
            removed_f = fa * la + fs * (dh - la);
            a_f = fs * la;
        }
        self.fines_active[c] = (a_f / la).clamp(0.0, 1.0);
        self.h[c] -= dh;
        self.fresh[c] = (self.fresh[c] + dh / FRESH_DH_M).min(1.0);
        removed_f
    }

    /// Deposit `dh` of bed with fines fraction `f_in` on top of cell `c`.
    fn add(&mut self, c: usize, dh: f32, f_in: f32) {
        if dh <= 0.0 {
            return;
        }
        let la = self.active_m;
        let f_in = f_in.clamp(0.0, 1.0);
        let fa = self.fines_active[c];
        let t = self.substrate_thickness(c);
        let fs = self.fines_sub[c];
        if dh >= la {
            let buried_f = fa * la + f_in * (dh - la);
            self.fines_sub[c] = ((fs * t + buried_f) / (t + dh)).clamp(0.0, 1.0);
            self.fines_active[c] = f_in;
        } else {
            self.fines_active[c] = ((f_in * dh + fa * (la - dh)) / la).clamp(0.0, 1.0);
            self.fines_sub[c] = ((fs * t + fa * dh) / (t + dh)).clamp(0.0, 1.0);
        }
        self.h[c] += dh;
        self.fresh[c] = (self.fresh[c] + dh / FRESH_DH_M).min(1.0);
    }

    /// Room left under the rock overhang of cell `c` (m).
    #[inline]
    fn headroom(&self, c: usize) -> f32 {
        if self.ceiling[c] == f32::MAX {
            f32::MAX
        } else {
            (self.ceiling[c] - CEILING_GAP_M - self.h[c]).max(0.0)
        }
    }

    /// Advance the sand surface by `dt_s`. `infauna` and `snail_stir` are the ecology's
    /// per-column fields on the `col_nx x col_nz` grid of size `col_dx`.
    pub fn step(
        &mut self,
        dt_s: f32,
        infauna: &[f32],
        snail_stir: &[f32],
        col_nx: usize,
        col_nz: usize,
        col_dx: f32,
    ) {
        if dt_s <= 0.0 {
            return;
        }
        let regrow = (-dt_s / BIOFILM_REGROWTH_S).exp();
        for f in &mut self.fresh {
            *f *= regrow;
        }
        // Surface particle biodiffusivity
        for k in 0..self.nz {
            for i in 0..self.nx {
                let c = idx_2d(i, k, self.nx);
                let [x, z] = self.cell_xz(i, k);
                let inf = bilinear(infauna, col_nx, col_nz, col_dx, x, z);
                let stir = bilinear(snail_stir, col_nx, col_nz, col_dx, x, z);
                self.db_surface[c] = if self.open[c] {
                    particle_biodiffusivity(inf, stir, 0.0)
                } else {
                    0.0
                };
            }
        }

        let mut t = 0.0f32;
        let mut substeps = 0usize;
        while t < dt_s && substeps < MAX_SUBSTEPS {
            let remaining = dt_s - t;
            let min_dt = dt_s / MAX_SUBSTEPS as f32;
            let used = self.transport_substep(remaining, min_dt);
            t += used;
            substeps += 1;
            self.avalanche(SLIDES_PER_SUBSTEP);
        }
        self.sieve_interior(dt_s);
        self.update_wall_strata(dt_s, infauna, snail_stir, col_nx, col_nz, col_dx);
    }

    /// One explicit transport substep of at most `max_dt` (at least `min_dt`); returns its length.
    fn transport_substep(&mut self, max_dt: f32, min_dt: f32) -> f32 {
        let (nx, nz) = (self.nx, self.nz);
        let n = nx * nz;
        let dx = self.dx;
        let grains = self.grains();
        let solid = 1.0 - self.porosity;

        // Cell-centred bed-load vectors (bed thickness rate per width, m^2/s) per class
        let mut q = vec![[[0.0f32; 2]; 2]; n];
        for k in 0..nz {
            for i in 0..nx {
                let c = idx_2d(i, k, nx);
                if !self.open[c] {
                    continue;
                }
                let tau = self.bed_shear_pa(c);
                if tau < LEAST_MOVING_PA {
                    continue;
                }
                let u = self.bed_u[c];
                let um = (u[0] * u[0] + u[1] * u[1]).sqrt();
                let dir = if um > 1e-5 {
                    [u[0] / um, u[1] / um]
                } else {
                    [0.0, 0.0]
                };
                let g = self.gradient(i, k);
                let tan_s = g[0] * dir[0] + g[1] * dir[1];
                let gn = [g[0] - tan_s * dir[0], g[1] - tan_s * dir[1]];
                let tan_n = (gn[0] * gn[0] + gn[1] * gn[1]).sqrt();
                let cf = slope_critical_factor(tan_s, tan_n, self.tan_fail);
                let mag = grains.bedload_m2_s(tau, self.fines_active[c], cf);
                // Moving grains are also deflected downslope
                let d = [dir[0] - g[0] / self.tan_fail, dir[1] - g[1] / self.tan_fail];
                for cls in 0..2 {
                    let m = mag[cls] / solid;
                    q[c][cls] = [m * d[0], m * d[1]];
                }
            }
        }

        // Face fluxes (bed thickness * width per second): bed load per class (donor cell) and
        // creep (central slope). Faces: x-face between (i,k) and (i+1,k), z-face (i,k)-(i,k+1).
        let mut fx = vec![[0.0f32; 3]; n]; // [coarse, fine, creep]
        let mut fz = vec![[0.0f32; 3]; n];
        let s_c = self.tan_fail;
        let mut max_k = 0.0f32;
        let face =
            |s: &Self, a: usize, b: usize, axis: usize, q: &Vec<[[f32; 2]; 2]>| -> [f32; 3] {
                if !s.open[a] || !s.open[b] {
                    return [0.0; 3];
                }
                let mut out = [0.0f32; 3];
                for cls in 0..2 {
                    out[cls] = q[a][cls][axis].max(0.0) + q[b][cls][axis].min(0.0);
                }
                let slope = (s.h[a] - s.h[b]) / s.dx;
                let kf = 0.5 * (s.db_surface[a] + s.db_surface[b]);
                out[2] = kf * nonlinear_creep_factor(slope.abs(), s_c, MOST_CREEP) * slope;
                out
            };
        for k in 0..nz {
            for i in 0..nx {
                let a = idx_2d(i, k, nx);
                max_k = max_k.max(self.db_surface[a]);
                if i + 1 < nx {
                    fx[a] = face(self, a, idx_2d(i + 1, k, nx), 0, &q);
                }
                if k + 1 < nz {
                    fz[a] = face(self, a, idx_2d(i, k + 1, nx), 1, &q);
                }
            }
        }

        // Substep length: limit the largest height change and keep creep stable
        let mut rate_max = 0.0f32;
        for k in 0..nz {
            for i in 0..nx {
                let c = idx_2d(i, k, nx);
                let mut out = 0.0f32;
                let mut inn = 0.0f32;
                let mut acc = |f: f32, outward: bool| {
                    let f = if outward { f } else { -f };
                    if f > 0.0 {
                        out += f;
                    } else {
                        inn -= f;
                    }
                };
                for cls in 0..3 {
                    acc(fx[c][cls], true);
                    acc(fz[c][cls], true);
                    if i > 0 {
                        acc(fx[idx_2d(i - 1, k, nx)][cls], false);
                    }
                    if k > 0 {
                        acc(fz[idx_2d(i, k - 1, nx)][cls], false);
                    }
                }
                rate_max = rate_max.max(out.max(inn) / dx);
            }
        }
        let mut dt = max_dt;
        if rate_max > 0.0 {
            dt = dt.min(MAX_DH_PER_SUBSTEP_M / rate_max);
        }
        if max_k > 0.0 {
            dt = dt.min(CREEP_STABILITY * dx * dx / (max_k * MOST_CREEP));
        }
        let dt = dt.max(min_dt).min(max_dt);

        // Limit each donor's outflow to what it holds, then apply
        let mut out_tot = vec![0.0f32; n];
        let mut out_f = vec![0.0f32; n];
        let donor_flux = |from: usize,
                          f: &[f32; 3],
                          sign: f32,
                          out_tot: &mut Vec<f32>,
                          out_f: &mut Vec<f32>,
                          s: &Self| {
            let c = (f[0] * sign).max(0.0);
            let fi = (f[1] * sign).max(0.0);
            let cr = (f[2] * sign).max(0.0);
            out_tot[from] += (c + fi + cr) * dt / dx;
            out_f[from] += (fi + cr * s.fines_active[from]) * dt / dx;
        };
        for k in 0..nz {
            for i in 0..nx {
                let a = idx_2d(i, k, nx);
                if i + 1 < nx {
                    let b = idx_2d(i + 1, k, nx);
                    donor_flux(a, &fx[a], 1.0, &mut out_tot, &mut out_f, self);
                    donor_flux(b, &fx[a], -1.0, &mut out_tot, &mut out_f, self);
                }
                if k + 1 < nz {
                    let b = idx_2d(i, k + 1, nx);
                    donor_flux(a, &fz[a], 1.0, &mut out_tot, &mut out_f, self);
                    donor_flux(b, &fz[a], -1.0, &mut out_tot, &mut out_f, self);
                }
            }
        }
        let floor = self.floor_y();
        let mut scale = vec![1.0f32; n];
        for c in 0..n {
            let avail = (self.h[c] - floor).max(0.0);
            if out_tot[c] > avail {
                scale[c] = avail / out_tot[c];
            }
            let fines_avail = self.fines_active[c] * self.active_thickness(c);
            if out_f[c] * scale[c] > fines_avail && out_f[c] > 0.0 {
                scale[c] = scale[c].min(fines_avail / out_f[c]);
            }
        }

        // Exchanges (thickness): per cell, outgoing [total, fines], incoming [total, fines]
        let mut ex_out = vec![[0.0f32; 2]; n];
        let mut ex_in = vec![[0.0f32; 2]; n];
        let mut moved_bed = 0.0f64;
        let mut moved_creep = 0.0f64;
        let mut transfer = |a: usize, b: usize, f: &[f32; 3], s: &Self| {
            // Positive components flow a -> b
            for (cls, &v) in f.iter().enumerate() {
                if v == 0.0 {
                    continue;
                }
                let (from, to) = if v > 0.0 { (a, b) } else { (b, a) };
                if s.headroom(to) <= 0.0 {
                    continue;
                }
                let dh = v.abs() * dt / dx * scale[from];
                let fines = match cls {
                    0 => 0.0,
                    1 => dh,
                    _ => dh * s.fines_active[from],
                };
                ex_out[from][0] += dh;
                ex_out[from][1] += fines;
                ex_in[to][0] += dh;
                ex_in[to][1] += fines;
                if cls == 2 {
                    moved_creep += dh as f64;
                } else {
                    moved_bed += dh as f64;
                }
            }
        };
        for k in 0..nz {
            for i in 0..nx {
                let a = idx_2d(i, k, nx);
                if i + 1 < nx {
                    transfer(a, idx_2d(i + 1, k, nx), &fx[a], self);
                }
                if k + 1 < nz {
                    transfer(a, idx_2d(i, k + 1, nx), &fz[a], self);
                }
            }
        }
        let area = (dx * dx) as f64;
        self.counters.bedload_m3 += moved_bed * area;
        self.counters.creep_m3 += moved_creep * area;
        for c in 0..n {
            let [o, of] = ex_out[c];
            let [inn, inf] = ex_in[c];
            if o > 0.0 {
                self.remove(c, o, Some(of));
            }
            if inn > 0.0 {
                self.add(c, inn, inf / inn);
            }
        }
        dt
    }

    /// Bed gradient `[dh/dx, dh/dz]` at a cell (one-sided next to walls and rock).
    fn gradient(&self, i: usize, k: usize) -> [f32; 2] {
        let nx = self.nx;
        let c = idx_2d(i, k, nx);
        let h = self.h[c];
        let side = |ii: isize, kk: isize| -> Option<f32> {
            if ii < 0 || kk < 0 || ii >= nx as isize || kk >= self.nz as isize {
                return None;
            }
            let cc = idx_2d(ii as usize, kk as usize, nx);
            self.open[cc].then(|| self.h[cc])
        };
        let d = |lo: Option<f32>, hi: Option<f32>| -> f32 {
            match (lo, hi) {
                (Some(a), Some(b)) => (b - a) / (2.0 * self.dx),
                (None, Some(b)) => (b - h) / self.dx,
                (Some(a), None) => (h - a) / self.dx,
                _ => 0.0,
            }
        };
        let (ii, kk) = (i as isize, k as isize);
        [
            d(side(ii - 1, kk), side(ii + 1, kk)),
            d(side(ii, kk - 1), side(ii, kk + 1)),
        ]
    }

    /// Relax every neighbour pair steeper than the failure angle to the angle of repose.
    /// Returns the bed volume moved (m^3).
    pub fn avalanche(&mut self, max_sweeps: usize) -> f64 {
        let (nx, nz) = (self.nx, self.nz);
        let dx = self.dx;
        let diag = dx * std::f32::consts::SQRT_2;
        let mut moved = 0.0f64;
        for _ in 0..max_sweeps {
            let mut changed = false;
            for k in 0..nz {
                for i in 0..nx {
                    let a = idx_2d(i, k, nx);
                    if !self.open[a] {
                        continue;
                    }
                    for (di, dk, dist) in [
                        (1isize, 0isize, dx),
                        (0, 1, dx),
                        (1, 1, diag),
                        (-1, 1, diag),
                    ] {
                        let ii = i as isize + di;
                        let kk = k as isize + dk;
                        if ii < 0 || ii >= nx as isize || kk >= nz as isize {
                            continue;
                        }
                        let b = idx_2d(ii as usize, kk as usize, nx);
                        if !self.open[b] {
                            continue;
                        }
                        let diff = self.h[a] - self.h[b];
                        if diff.abs() <= self.tan_fail * dist {
                            continue;
                        }
                        let (hi, lo) = if diff > 0.0 { (a, b) } else { (b, a) };
                        let mut delta = 0.5 * (diff.abs() - self.tan_rest * dist);
                        delta = delta.min(self.headroom(lo));
                        if delta <= LEAST_SLIDE_M {
                            continue;
                        }
                        let f = self.remove(hi, delta, None);
                        self.add(lo, delta, f / delta);
                        moved += (delta * dx * dx) as f64;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.counters.avalanche_m3 += moved;
        moved
    }

    /// Kinetic sieving of fines from the active layer into the substrate (interior columns;
    /// the wall columns sieve slice by slice in [`Self::update_wall_strata`]).
    fn sieve_interior(&mut self, dt_s: f32) {
        let la = self.active_m;
        for c in 0..self.len() {
            if !self.open[c] || self.wall_of_cell[c] != u32::MAX {
                continue;
            }
            let t = self.substrate_thickness(c);
            if t <= LEAST_SUBSTRATE_M {
                continue;
            }
            let db = self.db_surface[c] * (-la / ANIMAL_REACH_M).exp();
            let v = db / self.d_coarse_m;
            let fa = self.fines_active[c];
            let fs = self.fines_sub[c];
            let room = (1.0 - fs / FINES_PORE_FULL).max(0.0);
            // Fines thickness moved down, swapped with coarse moving up
            let mv = (v * fa * room * dt_s)
                .min(fa * la)
                .min((FINES_PORE_FULL - fs).max(0.0) * t);
            self.fines_active[c] = fa - mv / la;
            self.fines_sub[c] = fs + mv / t;
        }
    }

    /// Bring the wall columns' layered record in line with the surface, then mix and sieve it.
    fn update_wall_strata(
        &mut self,
        dt_s: f32,
        infauna: &[f32],
        snail_stir: &[f32],
        col_nx: usize,
        col_nz: usize,
        col_dx: f32,
    ) {
        let nb = self.wall.n_bins;
        let la = self.active_m;
        for w in 0..self.wall.cells.len() {
            let c = self.wall.cells[w] as usize;
            let off = w * nb;
            let top = ((self.h[c] - self.base_y) / WALL_BIN_M).clamp(0.0, nb as f32);
            let n_full = top.ceil() as usize;
            let act_bins = (la / WALL_BIN_M).round().max(1.0) as usize;
            let act_start = n_full.saturating_sub(act_bins);
            // Slices above the surface are empty; the active layer is well mixed and young
            for b in n_full..nb {
                self.wall.fines[off + b] = self.fines_active[c];
                self.wall.age_s[off + b] = 0.0;
            }
            for b in 0..act_start {
                self.wall.age_s[off + b] += dt_s;
            }
            for b in act_start..n_full {
                self.wall.fines[off + b] = self.fines_active[c];
                self.wall.age_s[off + b] = 0.0;
            }
            if !self.open[c] || n_full < 2 {
                continue;
            }
            // Particle biodiffusion and sieving between slices (explicit, substepped)
            let [x, z] = {
                let i = c % self.nx;
                let k = c / self.nx;
                self.cell_xz(i, k)
            };
            let inf = bilinear(infauna, col_nx, col_nz, col_dx, x, z);
            let stir = bilinear(snail_stir, col_nx, col_nz, col_dx, x, z);
            let surf = self.h[c];
            let iface_db = |b: usize| -> f32 {
                let y = self.base_y + (b as f32 + 1.0) * WALL_BIN_M;
                particle_biodiffusivity(inf, stir, (surf - y).max(0.0))
            };
            let mut db_max = 0.0f32;
            for b in 0..n_full - 1 {
                db_max = db_max.max(iface_db(b));
            }
            if db_max <= 0.0 {
                continue;
            }
            let lim = MIXING_STABILITY * WALL_BIN_M * WALL_BIN_M / db_max;
            let n_sub = ((dt_s / lim).ceil() as usize).clamp(1, MAX_MIXING_STEPS);
            let h_sub = dt_s / n_sub as f32;
            let mut fines: Vec<f32> = self.wall.fines[off..off + n_full].to_vec();
            let mut age: Vec<f32> = self.wall.age_s[off..off + n_full].to_vec();
            for _ in 0..n_sub {
                let f0 = fines.clone();
                let a0 = age.clone();
                for b in 0..n_full - 1 {
                    let d = iface_db(b);
                    let r = (d * h_sub / (WALL_BIN_M * WALL_BIN_M)).min(MIXING_STABILITY);
                    let df = r * (f0[b + 1] - f0[b]);
                    let da = r * (a0[b + 1] - a0[b]);
                    fines[b] += df;
                    fines[b + 1] -= df;
                    age[b] += da;
                    age[b + 1] -= da;
                    // Sieving: fines from slice b+1 fall into slice b
                    let v = d / self.d_coarse_m;
                    let room = (1.0 - f0[b] / FINES_PORE_FULL).max(0.0);
                    let mv = (v * f0[b + 1] * room * h_sub / WALL_BIN_M).min(0.5 * f0[b + 1]);
                    fines[b] += mv;
                    fines[b + 1] -= mv;
                }
            }
            for b in 0..n_full {
                self.wall.fines[off + b] = fines[b].clamp(0.0, 1.0);
                self.wall.age_s[off + b] = age[b].max(0.0);
            }
            // The transport model sees the record's active layer and substrate
            let mut fa = 0.0;
            for b in act_start..n_full {
                fa += self.wall.fines[off + b];
            }
            self.fines_active[c] = fa / (n_full - act_start).max(1) as f32;
            if act_start > 0 {
                let mut fs = 0.0;
                for b in 0..act_start {
                    fs += self.wall.fines[off + b];
                }
                self.fines_sub[c] = fs / act_start as f32;
            }
            for b in act_start..n_full {
                self.wall.fines[off + b] = self.fines_active[c];
            }
        }
    }

    /// Cells of open sand within `r` of world `(x, z)`, with their distance.
    fn cells_within(&self, x: f32, z: f32, r: f32) -> Vec<(usize, f32)> {
        let mut out = Vec::new();
        let (i0, k0) = self.cell_at(x - r, z - r);
        let (i1, k1) = self.cell_at(x + r, z + r);
        for k in k0..=k1 {
            for i in i0..=i1 {
                let [cx, cz] = self.cell_xz(i, k);
                let d = ((cx - x).powi(2) + (cz - z).powi(2)).sqrt();
                let c = idx_2d(i, k, self.nx);
                if d <= r && self.open[c] {
                    out.push((c, d));
                }
            }
        }
        out
    }

    /// Spread `vol` (m^3 of bed) with fines fraction `f` over `cells` by weight.
    fn deposit_weighted(&mut self, cells: &[(usize, f32)], vol: f32, f: f32) -> f32 {
        let wsum: f32 = cells.iter().map(|c| c.1).sum();
        if wsum <= 0.0 || vol <= 0.0 {
            return 0.0;
        }
        let a = self.dx * self.dx;
        let mut placed = 0.0;
        for &(c, w) in cells {
            let dh = (vol * w / wsum / a).min(self.headroom(c));
            self.add(c, dh, f);
            placed += dh * a;
        }
        placed
    }

    /// An animal ploughs through the sand from `p0` to `p1` (world `x, z`): a furrow `depth`
    /// deep and `width` wide, pushed into berms on both sides. Returns the volume moved (m^3).
    pub fn plough(&mut self, p0: [f32; 2], p1: [f32; 2], width: f32, depth: f32) -> f32 {
        let half = 0.5 * width;
        let seg = [p1[0] - p0[0], p1[1] - p0[1]];
        let len2 = (seg[0] * seg[0] + seg[1] * seg[1]).max(1e-12);
        let mid = [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1])];
        let reach = 0.5 * len2.sqrt() + 2.0 * width;
        let near = self.cells_within(mid[0], mid[1], reach);
        let floor = self.deepest_y();
        let a = self.dx * self.dx;
        let mut vol = 0.0f32;
        let mut fines = 0.0f32;
        let mut berm = Vec::new();
        for &(c, _) in &near {
            let i = c % self.nx;
            let k = c / self.nx;
            let [x, z] = self.cell_xz(i, k);
            let t = (((x - p0[0]) * seg[0] + (z - p0[1]) * seg[1]) / len2).clamp(0.0, 1.0);
            let px = p0[0] + t * seg[0];
            let pz = p0[1] + t * seg[1];
            let r = ((x - px).powi(2) + (z - pz).powi(2)).sqrt();
            if r < half {
                let dh = (depth * (1.0 - (r / half).powi(2))).min((self.h[c] - floor).max(0.0));
                fines += self.remove(c, dh, None);
                vol += dh * a;
            } else if r < BERM_WIDTHS * width {
                let s = (r - half) / width;
                berm.push((c, (1.0 - (2.0 * s - 1.0).powi(2)).max(0.0)));
            }
        }
        if vol <= 0.0 {
            return 0.0;
        }
        let f = fines * a / vol;
        let placed = self.deposit_weighted(&berm, vol, f);
        if placed < vol {
            // Nowhere to put it (walls, rock): back into the furrow
            let back = self.cells_within(mid[0], mid[1], half.max(self.dx));
            let w: Vec<(usize, f32)> = back.iter().map(|&(c, _)| (c, 1.0)).collect();
            self.deposit_weighted(&w, vol - placed, f);
        }
        self.counters.animals_m3 += vol as f64;
        vol
    }

    /// Dig a pit of `radius` and `depth` at `center` and drop the spoil as a mound centred
    /// `spoil_offset` away. Returns the volume dug (m^3).
    pub fn excavate(
        &mut self,
        center: [f32; 2],
        radius: f32,
        depth: f32,
        spoil_offset: [f32; 2],
    ) -> f32 {
        let floor = self.deepest_y();
        let a = self.dx * self.dx;
        let mut vol = 0.0;
        let mut fines = 0.0;
        for (c, d) in self.cells_within(center[0], center[1], radius) {
            let dh = (depth * (1.0 - (d / radius).powi(2))).min((self.h[c] - floor).max(0.0));
            fines += self.remove(c, dh, None);
            vol += dh * a;
        }
        if vol <= 0.0 {
            return 0.0;
        }
        let sx = center[0] + spoil_offset[0];
        let sz = center[1] + spoil_offset[1];
        let mound: Vec<(usize, f32)> = self
            .cells_within(sx, sz, radius)
            .into_iter()
            .map(|(c, d)| (c, (1.0 - d / radius).max(0.0)))
            .collect();
        let f = fines * a / vol;
        let placed = self.deposit_weighted(&mound, vol, f);
        if placed < vol {
            let back: Vec<(usize, f32)> = self
                .cells_within(center[0], center[1], radius)
                .into_iter()
                .map(|(c, _)| (c, 1.0))
                .collect();
            self.deposit_weighted(&back, vol - placed, f);
        }
        self.counters.animals_m3 += vol as f64;
        vol
    }

    /// An animal starts to dig below a rock: the sand in cell `c`, held in place by the rock until now, lies up
    /// to `roof` (m), the underside of the rock, and may be taken out.
    pub(crate) fn open_under(&mut self, c: usize, roof: f32) {
        self.open[c] = true;
        self.ceiling[c] = roof;
        self.h[c] = self.h[c].min(roof);
        self.h0[c] = self.h0[c].min(roof);
    }

    /// Whether an animal has dug out the sand of cell `c` from below a rock, so that water gets there.
    pub(crate) fn dug_free(&self, c: usize) -> bool {
        let below = |h: f32| self.ceiling[c] - h;
        self.open[c] && below(self.h0[c]) < MIN_CLEARANCE_M && below(self.h[c]) >= MIN_CLEARANCE_M
    }

    /// An animal carries up to `volume` (m^3 of bed) out of the cells in `goals`, each down to its height (m),
    /// where most is missing the most, and strews it over `heap` (cell, weight). Returns the volume moved.
    pub(crate) fn dig_to(
        &mut self,
        goals: &[(u32, f32)],
        volume: f32,
        heap: &[(usize, f32)],
    ) -> f32 {
        let a = self.dx * self.dx;
        let floor = self.floor_y();
        let left = self.left_to_dig(goals);
        if left <= 0.0 || volume <= 0.0 {
            return 0.0;
        }
        let share = (volume / left).min(1.0);
        let (mut taken, mut fines) = (0.0, 0.0);
        let mut from = Vec::with_capacity(goals.len());
        for &(c, goal) in goals {
            let c = c as usize;
            let dh = share * (self.h[c] - goal.max(floor)).max(0.0);
            fines += self.remove(c, dh, None) * a;
            taken += dh * a;
            from.push((c, dh));
        }
        let f = fines / taken.max(f32::MIN_POSITIVE);
        let placed = self.deposit_weighted(heap, taken, f);
        if placed < taken {
            // The heap is full: the rest goes back to where it came from, as elsewhere there may be no room
            self.deposit_weighted(&from, taken - placed, f);
        }
        self.counters.animals_m3 += placed as f64;
        placed
    }

    /// Sand (m^3 of bed) that lies higher than the `goals` (cell, height in m).
    pub(crate) fn left_to_dig(&self, goals: &[(u32, f32)]) -> f32 {
        let floor = self.floor_y();
        let over = |&(c, goal): &(u32, f32)| (self.h[c as usize] - goal.max(floor)).max(0.0);
        goals.iter().map(over).sum::<f32>() * self.dx * self.dx
    }

    /// A flat animal slides over the sand within `radius` of `center`: the top `depth` is mixed under it, and settles
    /// a little deeper in the hollows than on the humps. Returns the volume moved (m^3).
    pub fn rake(&mut self, center: [f32; 2], radius: f32, depth: f32) -> f32 {
        let floor = self.deepest_y();
        let a = self.dx * self.dx;
        let under = self.cells_within(center[0], center[1], radius);
        let (mut vol, mut fines, mut level) = (0.0, 0.0, 0.0);
        for &(c, _) in &under {
            let dh = depth.min((self.h[c] - floor).max(0.0));
            fines += self.remove(c, dh, None);
            vol += dh * a;
            level += self.h[c] / under.len() as f32;
        }
        if vol <= 0.0 {
            return 0.0;
        }
        let back: Vec<_> = (under.iter())
            .map(|&(c, _)| (c, depth + (level - self.h[c]).clamp(-depth, depth)))
            .collect();
        let f = fines * a / vol;
        let placed = self.deposit_weighted(&back, vol, f);
        if placed < vol {
            self.deposit_weighted(&back, vol - placed, f);
        }
        self.counters.animals_m3 += vol as f64;
        vol
    }

    /// A sand-sifter takes a mouthful (`depth` of surface sand over `radius`), keeps the coarse
    /// grains in place and spits the fines out; they resettle around `center + carry`.
    /// Returns the fines volume moved (m^3 of bed).
    pub fn sift(&mut self, center: [f32; 2], radius: f32, depth: f32, carry: [f32; 2]) -> f32 {
        let floor = self.deepest_y();
        let a = self.dx * self.dx;
        let mut fines_vol = 0.0;
        for (c, _) in self.cells_within(center[0], center[1], radius) {
            let dh = depth.min((self.h[c] - floor).max(0.0));
            let f = self.remove(c, dh, None);
            // Coarse grains fall back where they were
            self.add(c, dh - f, 0.0);
            fines_vol += f * a;
        }
        if fines_vol <= 0.0 {
            return 0.0;
        }
        let r = CLOUD_RADII * radius;
        let cloud: Vec<(usize, f32)> = self
            .cells_within(center[0] + carry[0], center[1] + carry[1], r)
            .into_iter()
            .map(|(c, d)| (c, (1.0 - d / r).max(0.0)))
            .collect();
        let placed = self.deposit_weighted(&cloud, fines_vol, 1.0);
        if placed < fines_vol {
            let back: Vec<(usize, f32)> = self
                .cells_within(center[0], center[1], radius)
                .into_iter()
                .map(|(c, _)| (c, 1.0))
                .collect();
            self.deposit_weighted(&back, fines_vol - placed, 1.0);
        }
        self.counters.animals_m3 += fines_vol as f64;
        fines_vol
    }

    /// A deposit feeder ingests up to `volume` (m^3 of bed) of fines from the substrate under
    /// `radius` around `center` and casts it on the surface at `center`; the sand above the
    /// feeding zone sinks to fill the gap. Returns the volume moved.
    pub fn convey(&mut self, center: [f32; 2], radius: f32, volume: f32) -> f32 {
        let cells = self.cells_within(center[0], center[1], radius);
        if cells.is_empty() {
            return 0.0;
        }
        let a = self.dx * self.dx;
        let floor = self.floor_y();
        let want = volume / (cells.len() as f32 * a);
        let mut taken = 0.0;
        for &(c, _) in &cells {
            let t = self.substrate_thickness(c);
            let avail = (self.fines_sub[c] * t).min((self.h[c] - floor).max(0.0));
            let dh = want.min(avail);
            if dh <= 0.0 || t <= dh {
                continue;
            }
            // Fines leave the substrate and the column above settles by the same thickness
            self.fines_sub[c] = (self.fines_sub[c] * t - dh) / (t - dh);
            self.h[c] -= dh;
            self.fresh[c] = (self.fresh[c] + dh / FRESH_DH_M).min(1.0);
            taken += dh * a;
        }
        if taken <= 0.0 {
            return 0.0;
        }
        let r = (HEAP_RADII * radius).max(self.dx);
        let cast: Vec<(usize, f32)> = self
            .cells_within(center[0], center[1], r)
            .into_iter()
            .map(|(c, d)| (c, (1.0 - d / r).max(LEAST_HEAP_WEIGHT)))
            .collect();
        let placed = self.deposit_weighted(&cast, taken, 1.0);
        if placed < taken {
            let w: Vec<(usize, f32)> = cells.iter().map(|&(c, _)| (c, 1.0)).collect();
            self.deposit_weighted(&w, taken - placed, 1.0);
        }
        self.counters.animals_m3 += taken as f64;
        taken
    }

    /// An animal swallows up to `volume` (m^3 of bed) from the top of the sand within `radius` of
    /// `center`. Returns the volume that left the bed and the fines part of it.
    pub fn ingest(&mut self, center: [f32; 2], radius: f32, volume: f32) -> [f32; 2] {
        let cells = self.spot(center, radius);
        if cells.is_empty() || volume <= 0.0 {
            return [0.0; 2];
        }
        let a = self.dx * self.dx;
        let floor = self.deepest_y();
        let want = volume / (cells.len() as f32 * a);
        let mut taken = [0.0; 2];
        for c in cells {
            let before = self.h[c];
            let dh = want.min((before - floor).max(0.0));
            let fines = self.remove(c, dh, None);
            // What the height really lost, which rounding makes a little different from `dh`
            taken[0] += (before - self.h[c]) * a;
            taken[1] += fines * a;
        }
        self.counters.animals_m3 += taken[0] as f64;
        taken
    }

    /// Sand swallowed before comes back: `volume` (m^3 of bed) with `fines` of it fine, spread
    /// within `radius` of `center`.
    pub fn cast(&mut self, center: [f32; 2], radius: f32, volume: f32, fines: f32) {
        if volume <= 0.0 {
            return;
        }
        let f = fines / volume;
        let mut left = volume;
        let mut r = radius;
        // Under a low rock there may be no room for all of it: spread it wider
        while left > LEFT_OVER * volume && r < WIDEST_CAST_M {
            let cells: Vec<(usize, f32)> =
                self.spot(center, r).into_iter().map(|c| (c, 1.0)).collect();
            left -= self.deposit_weighted(&cells, left, f);
            r *= 2.0;
        }
    }

    /// Open cells within `r` of `center`, or the one it lies in if `r` is smaller than a cell.
    fn spot(&self, center: [f32; 2], r: f32) -> Vec<usize> {
        let near: Vec<usize> = self
            .cells_within(center[0], center[1], r)
            .into_iter()
            .map(|(c, _)| c)
            .collect();
        if !near.is_empty() {
            return near;
        }
        let (i, k) = self.cell_at(center[0], center[1]);
        let c = idx_2d(i, k, self.nx);
        if self.open[c] {
            vec![c]
        } else {
            Vec::new()
        }
    }

    /// Telemetry summary.
    pub fn stats(&self) -> SandSurfaceStats {
        let mut n = 0usize;
        let mut ss = 0.0f64;
        let mut mx = 0.0f32;
        let mut fa = 0.0f64;
        let mut fs = 0.0f64;
        let mut tau_max = 0.0f32;
        let mut mobile = 0usize;
        let grains = self.grains();
        let solid = 1.0 - self.porosity;
        for c in 0..self.len() {
            if !self.open[c] {
                continue;
            }
            n += 1;
            let d = self.h[c] - self.h0[c];
            ss += (d * d) as f64;
            mx = mx.max(d.abs());
            fa += self.fines_active[c] as f64;
            fs += self.fines_sub[c] as f64;
            let tau = self.bed_shear_pa(c);
            tau_max = tau_max.max(tau);
            let q = grains.bedload_m2_s(tau, self.fines_active[c], 1.0);
            if (q[0] + q[1]) / solid > MOBILE_M2_S {
                mobile += 1;
            }
        }
        let mut slope = 0.0f32;
        for k in 0..self.nz {
            for i in 0..self.nx {
                let a = idx_2d(i, k, self.nx);
                if !self.open[a] {
                    continue;
                }
                if i + 1 < self.nx {
                    let b = idx_2d(i + 1, k, self.nx);
                    if self.open[b] {
                        slope = slope.max((self.h[a] - self.h[b]).abs() / self.dx);
                    }
                }
                if k + 1 < self.nz {
                    let b = idx_2d(i, k + 1, self.nx);
                    if self.open[b] {
                        slope = slope.max((self.h[a] - self.h[b]).abs() / self.dx);
                    }
                }
            }
        }
        let nf = n.max(1) as f64;
        SandSurfaceStats {
            change_rms_mm: ((ss / nf).sqrt() * 1e3) as f32,
            change_max_mm: mx * 1e3,
            surface_fines_pct: (fa / nf * 100.0) as f32,
            substrate_fines_pct: (fs / nf * 100.0) as f32,
            max_slope_deg: slope.atan().to_degrees(),
            max_bed_shear_pa: tau_max,
            mobile_pct: (mobile as f64 / nf * 100.0) as f32,
            volume_l: self.total_volume_m3() * 1e3,
        }
    }

    /// The layered record of a wall column at cell `c`, if it is one: `(fines, age_s)` slices
    /// from the plenum screen up.
    pub fn wall_column(&self, c: usize) -> Option<(&[f32], &[f32])> {
        let w = *self.wall_of_cell.get(c)?;
        if w == u32::MAX {
            return None;
        }
        let nb = self.wall.n_bins;
        let off = w as usize * nb;
        Some((
            &self.wall.fines[off..off + nb],
            &self.wall.age_s[off..off + nb],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat open bed with no flow, for testing the granular rules alone.
    fn flat(nx: usize, nz: usize) -> SandSurface {
        let n = nx * nz;
        let nb = 60;
        let mut wall_cells = Vec::new();
        let mut wall_of_cell = vec![u32::MAX; n];
        for k in 0..nz {
            for i in 0..nx {
                if i == 0 || k == 0 || i == nx - 1 || k == nz - 1 {
                    let c = idx_2d(i, k, nx);
                    wall_of_cell[c] = wall_cells.len() as u32;
                    wall_cells.push(c as u32);
                }
            }
        }
        let nw = wall_cells.len();
        SandSurface {
            nx,
            nz,
            dx: SAND_DX_M,
            base_y: 0.02,
            d_coarse_m: 0.0035,
            porosity: 0.42,
            tan_fail: 38f32.to_radians().tan(),
            tan_rest: 34f32.to_radians().tan(),
            active_m: 0.007,
            h: vec![0.11; n],
            h0: vec![0.11; n],
            ceiling: vec![f32::MAX; n],
            open: vec![true; n],
            fines_active: vec![INITIAL_FINES; n],
            fines_sub: vec![INITIAL_FINES; n],
            bed_u: vec![[0.0; 2]; n],
            bed_z: vec![0.005; n],
            level: Vec::new(),
            stopped_y: 0.0,
            wave_urms: vec![0.0; n],
            db_surface: vec![0.0; n],
            fresh: vec![0.0; n],
            wall_of_cell,
            wall: WallStrata {
                cells: wall_cells,
                n_bins: nb,
                fines: vec![INITIAL_FINES; nw * nb],
                age_s: vec![0.0; nw * nb],
            },
            counters: SandCounters::default(),
        }
    }

    fn max_pair_slope(s: &SandSurface) -> f32 {
        let mut m = 0.0f32;
        for k in 0..s.nz {
            for i in 0..s.nx {
                let a = idx_2d(i, k, s.nx);
                if i + 1 < s.nx {
                    m = m.max((s.h[a] - s.h[idx_2d(i + 1, k, s.nx)]).abs() / s.dx);
                }
                if k + 1 < s.nz {
                    m = m.max((s.h[a] - s.h[idx_2d(i, k + 1, s.nx)]).abs() / s.dx);
                }
            }
        }
        m
    }

    #[test]
    fn dug_pit_slumps_to_the_angle_of_repose_and_keeps_its_volume() {
        let mut s = flat(48, 48);
        let v0 = s.total_volume_m3();
        let f0 = s.total_fines_m3();
        let dug = s.excavate([0.06, 0.06], 0.02, 0.03, [0.035, 0.0]);
        assert!(dug > 1.5e-5, "dug {dug}");
        assert!(max_pair_slope(&s) > s.tan_fail * 1.5);
        s.avalanche(1000);
        assert!(
            max_pair_slope(&s) <= s.tan_fail * 1.001,
            "slope {}",
            max_pair_slope(&s).atan().to_degrees()
        );
        let v1 = s.total_volume_m3();
        assert!(((v1 - v0) / v0).abs() < 1e-6, "volume {v0} -> {v1}");
        let f1 = s.total_fines_m3();
        assert!(((f1 - f0) / f0).abs() < 1e-3, "fines {f0} -> {f1}");
        // A pit is still there, a cone not deeper than the repose allows
        let (i, k) = s.cell_at(0.06, 0.06);
        assert!(s.h[idx_2d(i, k, s.nx)] < 0.105);
    }

    #[test]
    fn raking_levels_the_sand_and_loses_none() {
        let mut s = flat(40, 40);
        s.plough([0.02, 0.05], [0.08, 0.05], 0.008, 0.0025);
        let (volume, fines) = (s.total_volume_m3(), s.total_fines_m3());
        let rough = |s: &SandSurface| s.stats().change_max_mm;
        let before = rough(&s);
        for i in 0..200 {
            s.rake([0.02 + 0.003 * (i % 21) as f32, 0.05], 0.015, 0.001);
        }
        assert!(rough(&s) < 0.5 * before, "{before} to {}", rough(&s));
        assert!((s.total_volume_m3() - volume).abs() < 1e-6 * volume);
        assert!((s.total_fines_m3() - fines).abs() < 1e-4 * fines);
    }

    #[test]
    fn creep_smooths_a_furrow_over_weeks_without_losing_sand() {
        let mut s = flat(40, 40);
        let v0 = s.total_volume_m3();
        let moved = s.plough([0.02, 0.05], [0.08, 0.05], 0.008, 0.0025);
        assert!(moved > 0.0);
        let relief = |s: &SandSurface| {
            let (lo, hi) =
                s.h.iter()
                    .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            hi - lo
        };
        let r0 = relief(&s);
        let inf = vec![1.0f32; 9];
        let stir = vec![0.5f32; 9];
        for _ in 0..(24 * 21) {
            s.step(3600.0, &inf, &stir, 3, 3, 0.04);
        }
        let r1 = relief(&s);
        assert!(r1 < 0.5 * r0, "relief {r0} -> {r1}");
        let v1 = s.total_volume_m3();
        assert!(((v1 - v0) / v0).abs() < 1e-6);
    }

    #[test]
    fn strong_flow_winnows_fines_and_moves_coarse_sand() {
        let mut s = flat(40, 20);
        for c in 0..s.len() {
            s.bed_u[c] = [0.12, 0.0];
        }
        let f0 = s.fines_active[idx_2d(20, 10, s.nx)];
        let tau = s.bed_shear_pa(idx_2d(20, 10, s.nx));
        assert!(tau > 0.2 && tau < 0.5, "tau {tau}");
        let v0 = s.total_volume_m3();
        for _ in 0..24 {
            s.step(3600.0, &[0.0; 1], &[0.0; 1], 1, 1, 1.0);
        }
        // Gentle flow: the coarse bed barely moves
        assert!(s.stats().change_max_mm < 0.5, "{:?}", s.stats());
        // A jet core: coarse grains move and pile up against the far glass
        for c in 0..s.len() {
            s.bed_u[c] = [0.5, 0.0];
        }
        for _ in 0..2 {
            s.step(3600.0, &[0.0; 1], &[0.0; 1], 1, 1, 1.0);
        }
        let up = s.h[idx_2d(2, 10, s.nx)];
        let down = s.h[idx_2d(s.nx - 1, 10, s.nx)];
        assert!(down > up + 0.002, "upstream {up} downstream {down}");
        assert!(s.counters.bedload_m3 > 0.0);
        let v1 = s.total_volume_m3();
        assert!(((v1 - v0) / v0).abs() < 1e-6);
        // The jet core carried fines away faster than the gentle flow sieved them
        assert!(s.fines_active[idx_2d(20, 10, s.nx)] < f0);
    }

    #[test]
    fn sieving_moves_fines_below_the_mixed_layer_in_the_wall_record() {
        let mut s = flat(12, 12);
        let inf = vec![1.0f32; 1];
        let stir = vec![0.0f32; 1];
        // A fine-rich cap of fresh deposit on the wall
        let (i, k) = (0usize, 6usize);
        let c = idx_2d(i, k, s.nx);
        s.fines_active[c] = 0.25;
        for _ in 0..(24 * 60) {
            s.step(3600.0, &inf, &stir, 1, 1, 1.0);
        }
        let (fines, age) = s.wall_column(c).unwrap();
        let top = ((s.h[c] - s.base_y) / WALL_BIN_M).ceil() as usize;
        let deep = fines[top.saturating_sub(12)];
        assert!(deep > INITIAL_FINES, "fines at ~2 cm depth {deep}");
        assert!(age[2] > age[top - 5], "deep slices are older");
    }

    #[test]
    fn digging_animals_stop_at_the_screen() {
        let bed = JaubertBedConfig::default();
        let mut s = flat(40, 40);
        s.mind_screen(&bed);
        let screen = bed.screen_y().unwrap();
        // Little sand is left over the screen, as in the burrow of a goby
        s.h.fill(screen + 0.006);
        for _ in 0..50 {
            s.plough([0.03, 0.05], [0.07, 0.05], 0.012, 0.0025);
            s.ingest([0.05, 0.05], 0.01, 1e-6);
            s.sift([0.05, 0.05], 0.01, 0.003, [0.0, 0.0]);
        }
        let lowest = s.h.iter().copied().fold(f32::MAX, f32::min);
        assert!(lowest < screen + 0.005, "nothing was dug: {lowest}");
        assert!(
            lowest > screen,
            "dug to {lowest}, the screen is at {screen}"
        );
        assert!(s.room_below(0.05, 0.05) < 0.0025);
        // Without it they go on
        s.mind_screen(&JaubertBedConfig {
            mid_screen_depth_m: None,
            ..bed
        });
        s.excavate([0.05, 0.05], 0.01, 0.02, [0.03, 0.0]);
        assert!(s.h.iter().any(|h| *h < screen));
    }

    #[test]
    fn sifting_and_conveying_conserve_sand() {
        let mut s = flat(40, 40);
        let v0 = s.total_volume_m3();
        let f0 = s.total_fines_m3();
        let m = s.sift([0.05, 0.05], 0.01, 0.004, [0.03, 0.0]);
        assert!(m > 0.0);
        let (i, k) = s.cell_at(0.08, 0.05);
        assert!(s.fines_active[idx_2d(i, k, s.nx)] > INITIAL_FINES);
        let t = s.convey([0.03, 0.07], 0.01, 2e-7);
        assert!(t > 0.0);
        s.avalanche(200);
        let v1 = s.total_volume_m3();
        assert!(((v1 - v0) / v0).abs() < 1e-6, "{v0} {v1}");
        let f1 = s.total_fines_m3();
        assert!(((f1 - f0) / f0).abs() < 2e-3, "{f0} {f1}");
    }
}
