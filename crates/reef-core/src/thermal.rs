//! Phase 1C: 3D Thermal Transport & Optional-Volume Evaporation Model.
//!
//! Reuses `reef_kernels::scalar::step_scalar_cell_3d` on the `2 cm` bulk grid
//! (same kernel Phase 2 will use for all 11 chemical solutes) and couples to the
//! 2.5D Jaubert sand bed via slow vertical thermal conduction.

use reef_kernels::scalar::{
    compute_stable_scalar_dt, solve_scalar_implicit_3d, step_scalar_cell_3d, OPEN_WATER_FRAC,
};
use reef_kernels::seawater::{
    DENSITY, HEAT_CAPACITY, LATENT_HEAT, THERMAL_DIFFUSIVITY, TURBULENT_PRANDTL,
};
use reef_kernels::units::{LITERS_PER_M3, M3_PER_ML, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::{idx_2d, idx_3d, idx_sand, GridDims3D, SandDims25D};
use reef_procgen::BakedAquascape;

use crate::config::{TankConfig, WaterLevelMode};
use crate::flow::FlowFieldCache;
use crate::percolation::SAND_LAYERS;

/// Thermal diffusivity (`m^2/s`) of aragonite sand full of water.
const SAND_ALPHA_T: f32 = 4.5e-7;
/// Longest step (s) that explicit sub-steps are used for, longest implicit step, and the most of them.
const EXPLICIT_UP_TO_S: f32 = 15.0;
const IMPLICIT_STEP_S: f32 = 1800.0;
const MAX_IMPLICIT_STEPS: usize = 8;
/// Longest explicit sub-step (s).
const EXPLICIT_STEP_S: f32 = 2.0;
/// Iteration limit and relative residual of the implicit solve.
const SOLVER_ITERATIONS: usize = 200;
const SOLVER_TOLERANCE: f32 = 1.0e-9;
/// The heater is a tube about 14 cm long: cells of 2 cm above and below its middle, and the least water
/// in a cell for it to be warmed there.
const HEATER_HALF_CELLS: isize = 3;
const HEATER_CELL_WATER: f32 = 0.15;
/// Steps longer than this (s) do not follow the thermostat switching on and off. The heater then runs
/// for a share of the time that falls from 1 to 0 over `THERMOSTAT_BAND_C`, and is off for good at
/// `THERMOSTAT_ABOVE_C` over the target.
const THERMOSTAT_STEP_S: f32 = 60.0;
const THERMOSTAT_BAND_C: f32 = 0.35;
const THERMOSTAT_ABOVE_C: f32 = 0.15;
/// Share of the time over which the heater is shown as on.
const HEATER_SHOWN_ON: f32 = 0.05;
/// A cell that is mostly rock is warmed and cooled as if it held at least this much water.
const LEAST_HEATED_WATER: f32 = 0.25;
/// Evaporation (`kg/(m^2 s Pa)`) from still water, and what the current at the surface adds (per m/s).
/// Still pool in a room: 0.113 kg/m^2/h at 25.6 C water and air, 50% humidity (measurement-based tables
/// of Shah 2013), i.e. ~0.7 L/day for a 60x40 cm tank.
const EVAPORATION_STILL: f32 = 1.9e-8;
const EVAPORATION_PER_CURRENT: f32 = 4.5;
/// A tank that nobody tops up stops drying out at this level (m) and volume (L).
const LOWEST_SURFACE_M: f32 = 0.20;
const LEAST_VOLUME_L: f64 = 10.0;
/// Water that evaporates is fresh.
const ML_PER_KG: f64 = 1000.0;
/// Room for the layers of a sand column, plenum included.
const MAX_SAND_LAYERS: usize = 32;

#[derive(Clone, Debug)]
pub struct ThermalTelemetry {
    pub sim_time_s: f64,
    pub hour_of_day: f32,
    pub mean_water_temp_c: f32,
    pub min_water_temp_c: f32,
    pub max_water_temp_c: f32,
    pub mean_plenum_temp_c: f32,
    pub heater_on: bool,
    pub heater_duty_cycle: f32,
    pub evap_rate_ml_per_day: f32,
    pub cumulative_evap_ml: f64,
    pub water_surface_y_m: f32,
    pub salinity_ppt: f32,
    pub light_multiplier: f32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ThermalState {
    pub bulk_dims: GridDims3D,
    pub sand_dims: SandDims25D,
    /// Bulk `2 cm` water temperature (`X -> Y -> Z`, °C).
    pub temp_c: Vec<f32>,
    /// Scratch ping-pong buffer.
    temp_scratch: Vec<f32>,
    /// 2.5D Jaubert sand + plenum temperature (`layer 0 = plenum`, `1..=18 = sand`, °C).
    pub sand_temp_c: Vec<f32>,
    pub heater_on: bool,
    pub heater_on_time_s: f64,
    pub total_time_s: f64,
    pub cumulative_evap_ml: f64,
    pub current_water_surface_y_m: f32,
    pub current_salinity_ppt: f32,
    pub last_evap_rate_ml_per_day: f32,
    initial_water_volume_l: f64,
}

/// Cells that hold water only now get the mean of those that had some.
pub(crate) fn fill_opened(values: &mut [f32], was_open: &[f32], open: &[f32]) {
    const SOME: f32 = 1e-3;
    let had = || (0..values.len()).filter(|&i| was_open[i] > SOME);
    let water: f64 = had().map(|i| was_open[i] as f64).sum();
    let held: f64 = had().map(|i| (was_open[i] * values[i]) as f64).sum();
    let mean = (held / water.max(1e-9)) as f32;
    for i in 0..values.len() {
        if was_open[i] <= SOME && open[i] > SOME {
            values[i] = mean;
        }
    }
}

impl ThermalState {
    /// The rocks were moved: water that fills the place of one is as warm as the rest. `was_open`: water
    /// in each cell before (0..1).
    pub(crate) fn fill_opened(&mut self, was_open: &[f32], flow: &FlowFieldCache) {
        fill_opened(&mut self.temp_c, was_open, &flow.bulk_fluid_frac);
    }

    pub fn new(baked: &BakedAquascape, cfg: &TankConfig, flow: &FlowFieldCache) -> Self {
        let bdims = baked.bulk_dims;
        let sand_dims = SandDims25D {
            nx: bdims.nx,
            nz: bdims.nz,
            n_sand_layers: SAND_LAYERS,
            has_plenum: 1,
            dx_horiz: bdims.dx,
            plenum_height: cfg.bed.plenum_height_m,
            origin_x: 0.0,
            origin_z: 0.0,
        };
        let t0 = cfg.thermal.target_temp_c;
        let cell_vol_l = (bdims.dx as f64).powi(3) * LITERS_PER_M3;
        let open_water_l: f64 = flow
            .bulk_fluid_frac
            .iter()
            .map(|&f| f as f64 * cell_vol_l)
            .sum();
        let pore_water_l = (cfg.dimensions.length_x * cfg.dimensions.depth_z) as f64
            * (cfg.bed.plenum_height_m + cfg.bed.sand_mean_depth_m * cfg.bed.porosity) as f64
            * LITERS_PER_M3;

        Self {
            bulk_dims: bdims,
            sand_dims,
            temp_c: vec![t0; bdims.len()],
            temp_scratch: vec![t0; bdims.len()],
            sand_temp_c: vec![t0; sand_dims.len()],
            heater_on: false,
            heater_on_time_s: 0.0,
            total_time_s: 0.0,
            cumulative_evap_ml: 0.0,
            current_water_surface_y_m: cfg.dimensions.water_surface_y,
            current_salinity_ppt: cfg.thermal.initial_salinity_ppt,
            last_evap_rate_ml_per_day: 0.0,
            initial_water_volume_l: (open_water_l + pore_water_l).max(1.0),
        }
    }

    /// Magnus saturation vapor pressure in Pascals for temperature `t_c` (°C).
    #[inline]
    fn sat_vapor_pressure_pa(t_c: f32) -> f32 {
        610.94 * ((17.625 * t_c) / (t_c + 243.04)).exp()
    }

    /// Advance thermal advection-diffusion, thermostat, evaporation, and sand conduction by `dt_total` seconds.
    pub fn step(
        &mut self,
        cfg: &TankConfig,
        flow: &FlowFieldCache,
        hour_of_day: f32,
        dt_total: f32,
        insulated: bool,
    ) -> ThermalTelemetry {
        let dims = self.bulk_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let n_bulk = dims.len();
        let dx = dims.dx;
        let cell_vol = dx * dx * dx;
        let cell_heat_cap = DENSITY * HEAT_CAPACITY * cell_vol; // J/K per full fluid cell
        let face_area = dx * dx;

        // Effective thermal diffusivity = molecular + turbulent
        let diffusivity: Vec<f32> = flow
            .bulk_nu_turb
            .iter()
            .map(|&nt| THERMAL_DIFFUSIVITY + nt / TURBULENT_PRANDTL)
            .collect();
        // Heat transport uses the closed-tank circulation (sand temperatures are modelled separately)
        let no_outlet = vec![0.0_f32; dims.len()];

        // Use exact explicit substeps for short insulated verification runs;
        // use unconditionally stable implicit Backward Euler for long ecological stepping.
        let use_implicit = !insulated && dt_total > EXPLICIT_UP_TO_S;
        let (n_sub, dt) = if use_implicit {
            // Backward Euler is solved to tolerance, so sub-steps only need to resolve the
            // heater thermostat and diurnal light (30 min)
            let n = ((dt_total / IMPLICIT_STEP_S).ceil() as usize).clamp(1, MAX_IMPLICIT_STEPS);
            (n, dt_total / n as f32)
        } else {
            let sub_dt = compute_stable_scalar_dt(
                &dims,
                &flow.bulk_fluid_frac,
                &flow.bulk_face_fluxes(),
                &diffusivity,
                EXPLICIT_STEP_S,
            );
            let n = ((dt_total / sub_dt).ceil() as usize).max(1);
            (n, dt_total / n as f32)
        };

        let (hx, hy, hz) = dims.world_to_clamped_cell(cfg.thermal.heater_pos);
        let heater_idx = idx_3d(hx, hy, hz, nx, ny);
        // Distribute heater watts physically along the vertical submersible heater tube (~14 cm)
        let mut heater_cells = Vec::new();
        for dy in -HEATER_HALF_CELLS..=HEATER_HALF_CELLS {
            let cy = (hy as isize + dy).clamp(0, ny as isize - 1) as usize;
            let idx = idx_3d(hx, cy, hz, nx, ny);
            if flow.bulk_fluid_frac[idx] > HEATER_CELL_WATER {
                heater_cells.push(idx);
            }
        }
        if heater_cells.is_empty() {
            heater_cells.push(heater_idx);
        }
        let light_mult = cfg
            .light
            .photoperiod
            .mean_intensity(hour_of_day, dt_total / SECONDS_PER_HOUR);

        // Identify top open-water fluid cells & pump cells once per macro step
        let mut top_cells = Vec::with_capacity(nx * nz);
        for iz in 0..nz {
            for ix in 0..nx {
                let idx = idx_3d(ix, ny - 1, iz, nx, ny);
                if flow.bulk_fluid_frac[idx] > OPEN_WATER_FRAC {
                    top_cells.push((ix, iz, idx));
                }
            }
        }
        let pump_cells: Vec<(usize, f32)> = cfg
            .pumps
            .iter()
            .map(|p| {
                let (px, py, pz) = dims.world_to_clamped_cell(p.position);
                // The power goes with the cube of the flow
                (
                    idx_3d(px, py, pz, nx, ny),
                    p.power_w * p.schedule.mean_power(),
                )
            })
            .collect();

        let mut source_rate = vec![0.0_f32; n_bulk];
        let mut last_evap_kg_s = 0.0_f32;

        for _ in 0..n_sub {
            source_rate.fill(0.0);

            if !insulated {
                // 1. Thermostat control: bang-bang at fine steps, proportional mean-T control at multi-minute macro steps
                if dt > THERMOSTAT_STEP_S {
                    let mut sum_t = 0.0_f32;
                    let mut sum_w = 0.0_f32;
                    for (i, &t) in self.temp_c.iter().enumerate() {
                        let ff = flow.bulk_fluid_frac[i];
                        if ff > OPEN_WATER_FRAC {
                            sum_t += t * ff;
                            sum_w += ff;
                        }
                    }
                    let mean_t = sum_t / sum_w.max(1e-6);
                    let duty = ((cfg.thermal.target_temp_c - mean_t + THERMOSTAT_ABOVE_C)
                        / THERMOSTAT_BAND_C)
                        .clamp(0.0, 1.0);
                    self.heater_on = duty > HEATER_SHOWN_ON;
                    if duty > 0.0 {
                        self.heater_on_time_s += (dt * duty) as f64;
                        let per_cell_w =
                            (cfg.thermal.heater_power_w * duty) / heater_cells.len() as f32;
                        for &hidx in &heater_cells {
                            let ff = flow.bulk_fluid_frac[hidx].max(LEAST_HEATED_WATER);
                            source_rate[hidx] += per_cell_w / (cell_heat_cap * ff);
                        }
                    }
                } else {
                    let t_sensor = self.temp_c[heater_idx];
                    if t_sensor < cfg.thermal.target_temp_c - cfg.thermal.hysteresis_c {
                        self.heater_on = true;
                    } else if t_sensor > cfg.thermal.target_temp_c + cfg.thermal.hysteresis_c {
                        self.heater_on = false;
                    }
                    if self.heater_on {
                        self.heater_on_time_s += dt as f64;
                        let per_cell_w = cfg.thermal.heater_power_w / heater_cells.len() as f32;
                        for &hidx in &heater_cells {
                            let ff = flow.bulk_fluid_frac[hidx].max(LEAST_HEATED_WATER);
                            source_rate[hidx] += per_cell_w / (cell_heat_cap * ff);
                        }
                    }
                }

                // 2. Pump waste heat
                for &(pidx, pw) in &pump_cells {
                    let ff = flow.bulk_fluid_frac[pidx].max(LEAST_HEATED_WATER);
                    source_rate[pidx] += pw / (cell_heat_cap * ff);
                }

                // 3. Absorbed optical radiation distributed across top water cells
                let light_w = cfg.light.radiant_heat_w_at_peak * light_mult;
                if light_w > 0.0 && !top_cells.is_empty() {
                    let per_cell_w = light_w / top_cells.len() as f32;
                    for &(_, _, tidx) in &top_cells {
                        let ff = flow.bulk_fluid_frac[tidx].max(LEAST_HEATED_WATER);
                        source_rate[tidx] += per_cell_w / (cell_heat_cap * ff);
                    }
                }

                // 4. Conductive/convective heat loss through the 4 exterior glass walls
                let u_glass = cfg.thermal.glass_u_w_m2k;
                let t_room = cfg.thermal.room_temp_c;
                for iz in 0..nz {
                    for iy in 0..ny {
                        for ix in 0..nx {
                            let walls = (ix == 0) as u32
                                + (ix == nx - 1) as u32
                                + (iz == 0) as u32
                                + (iz == nz - 1) as u32;
                            if walls == 0 {
                                continue;
                            }
                            let idx = idx_3d(ix, iy, iz, nx, ny);
                            let ff = flow.bulk_fluid_frac[idx];
                            if ff <= OPEN_WATER_FRAC {
                                continue;
                            }
                            let q_loss_w =
                                (walls as f32) * u_glass * face_area * (self.temp_c[idx] - t_room);
                            source_rate[idx] -= q_loss_w / (cell_heat_cap * ff);
                        }
                    }
                }

                // 5. Dalton evaporative latent heat cooling at air-water interface
                let e_air = cfg.thermal.room_rh * Self::sat_vapor_pressure_pa(t_room);
                let mut step_evap_kg_s = 0.0_f32;
                for &(ix, iz, tidx) in &top_cells {
                    let ff = flow.bulk_fluid_frac[tidx].max(LEAST_HEATED_WATER);
                    let t_s = self.temp_c[tidx];
                    let e_sat = Self::sat_vapor_pressure_pa(t_s);
                    let vpd = (e_sat - e_air).max(0.0);
                    let col = idx_2d(ix, iz, nx);
                    let agit = flow.surface_agitation_ms[col];
                    let k_evap = EVAPORATION_STILL * (1.0 + EVAPORATION_PER_CURRENT * agit); // kg / (m^2 * s * Pa)
                    let m_dot = k_evap * face_area * vpd; // kg/s
                    step_evap_kg_s += m_dot;
                    let q_evap_w = m_dot * LATENT_HEAT;
                    source_rate[tidx] -= q_evap_w / (cell_heat_cap * ff);
                }
                last_evap_kg_s = step_evap_kg_s;

                let evap_ml = (step_evap_kg_s * dt) as f64 * ML_PER_KG;
                self.cumulative_evap_ml += evap_ml;
                if cfg.thermal.water_level_mode == WaterLevelMode::OpenEvaporation {
                    let surf_area = (cfg.dimensions.length_x * cfg.dimensions.depth_z) as f64;
                    let dh = (evap_ml * M3_PER_ML) / surf_area;
                    self.current_water_surface_y_m =
                        (self.current_water_surface_y_m - dh as f32).max(LOWEST_SURFACE_M);
                    let rem_l = (self.initial_water_volume_l - self.cumulative_evap_ml * 1e-3)
                        .max(LEAST_VOLUME_L);
                    self.current_salinity_ppt = (cfg.thermal.initial_salinity_ppt as f64
                        * self.initial_water_volume_l
                        / rem_l) as f32;
                }
            }

            // 6. Advance 3D bulk temperature with generic conservative scalar transport kernel
            if use_implicit {
                self.temp_scratch.copy_from_slice(&self.temp_c);
                solve_scalar_implicit_3d(
                    &dims,
                    &flow.bulk_fluid_frac,
                    &flow.bulk_face_fluxes(),
                    &diffusivity,
                    &no_outlet,
                    &self.temp_c,
                    &source_rate,
                    dt,
                    SOLVER_ITERATIONS,
                    SOLVER_TOLERANCE,
                    &mut self.temp_scratch,
                );
            } else {
                for iz in 0..nz {
                    for iy in 0..ny {
                        for ix in 0..nx {
                            let idx = idx_3d(ix, iy, iz, nx, ny);
                            self.temp_scratch[idx] = step_scalar_cell_3d(
                                ix,
                                iy,
                                iz,
                                &dims,
                                &flow.bulk_fluid_frac,
                                &flow.bulk_face_fluxes(),
                                &diffusivity,
                                &no_outlet,
                                &self.temp_c,
                                &source_rate,
                                dt,
                            );
                        }
                    }
                }
            }
            std::mem::swap(&mut self.temp_c, &mut self.temp_scratch);

            // 7. Vertical thermal conduction into the 2.5D Jaubert sand bed & plenum
            if !insulated {
                let n_layers = self.sand_dims.total_layers();
                let dz_sand = cfg.bed.layer_m(self.sand_dims.n_sand_layers);
                let r = SAND_ALPHA_T * dt / (dz_sand * dz_sand);

                for iz in 0..nz {
                    for ix in 0..nx {
                        let t_water = (0..ny)
                            .map(|iy| idx_3d(ix, iy, iz, nx, ny))
                            .find(|&i| flow.bulk_fluid_frac[i] > OPEN_WATER_FRAC)
                            .map_or(cfg.thermal.target_temp_c, |i| self.temp_c[i]);
                        // Implicit (Thomas): stable at any step, insulated under the plenum
                        let mut c_star = [0.0_f32; MAX_SAND_LAYERS];
                        let mut t = [0.0_f32; MAX_SAND_LAYERS];
                        for k in 0..n_layers {
                            let old = self.sand_temp_c[idx_sand(ix, k, iz, nx, nz)];
                            let below = if k == 0 { 0.0 } else { r };
                            // The water is half a layer above the middle of the top layer
                            let above = if k + 1 == n_layers { 2.0 * r } else { r };
                            let (c_prev, t_prev) = if k == 0 {
                                (0.0, 0.0)
                            } else {
                                (c_star[k - 1], t[k - 1])
                            };
                            let from_water = if k + 1 == n_layers {
                                above * t_water
                            } else {
                                0.0
                            };
                            let inv = 1.0 / (1.0 + below + above - below * c_prev);
                            c_star[k] = above * inv;
                            t[k] = (old + from_water + below * t_prev) * inv;
                        }
                        for k in (0..n_layers).rev() {
                            if k + 1 < n_layers {
                                t[k] += c_star[k] * t[k + 1];
                            }
                            self.sand_temp_c[idx_sand(ix, k, iz, nx, nz)] = t[k];
                        }
                    }
                }
            }

            self.total_time_s += dt as f64;
        }

        self.last_evap_rate_ml_per_day = last_evap_kg_s * SECONDS_PER_DAY * ML_PER_KG as f32;
        self.telemetry(flow, hour_of_day, light_mult)
    }

    pub fn telemetry(
        &self,
        flow: &FlowFieldCache,
        hour_of_day: f32,
        light_multiplier: f32,
    ) -> ThermalTelemetry {
        let mut sum_t = 0.0_f64;
        let mut sum_w = 0.0_f64;
        let mut min_t = f32::INFINITY;
        let mut max_t = f32::NEG_INFINITY;
        for (i, &t) in self.temp_c.iter().enumerate() {
            let ff = flow.bulk_fluid_frac[i];
            if ff > OPEN_WATER_FRAC {
                sum_t += t as f64 * ff as f64;
                sum_w += ff as f64;
                if t < min_t {
                    min_t = t;
                }
                if t > max_t {
                    max_t = t;
                }
            }
        }
        let n_cols = self.sand_dims.columns();
        let plenum_mean =
            self.sand_temp_c[..n_cols].iter().copied().sum::<f32>() / n_cols.max(1) as f32;

        ThermalTelemetry {
            sim_time_s: self.total_time_s,
            hour_of_day,
            mean_water_temp_c: (sum_t / sum_w.max(1e-6)) as f32,
            min_water_temp_c: min_t,
            max_water_temp_c: max_t,
            mean_plenum_temp_c: plenum_mean,
            heater_on: self.heater_on,
            heater_duty_cycle: if self.total_time_s > 0.0 {
                (self.heater_on_time_s / self.total_time_s) as f32
            } else {
                0.0
            },
            evap_rate_ml_per_day: self.last_evap_rate_ml_per_day,
            cumulative_evap_ml: self.cumulative_evap_ml,
            water_surface_y_m: self.current_water_surface_y_m,
            salinity_ppt: self.current_salinity_ppt,
            light_multiplier,
        }
    }

    /// Mean temperature of the open water.
    pub fn mean_water_temp_c(&self, flow: &FlowFieldCache) -> f32 {
        let cells = self.temp_c.iter().zip(&flow.bulk_fluid_frac);
        let (sum, water) = cells.fold((0.0, 0.0), |(sum, water), (&t, &f)| {
            (sum + t as f64 * f as f64, water + f as f64)
        });
        (sum / water.max(1e-9)) as f32
    }

    /// Make the open water warmer by `by` everywhere.
    pub(crate) fn warm(&mut self, by: f32) {
        self.temp_c.iter_mut().for_each(|t| *t += by);
    }

    /// Total fluid thermal energy relative to 0 °C (Joules), used in conservation tests.
    pub fn total_bulk_thermal_energy_j(&self, flow: &FlowFieldCache) -> f64 {
        let cell_cap = DENSITY as f64 * HEAT_CAPACITY as f64 * (self.bulk_dims.dx as f64).powi(3);
        self.temp_c
            .iter()
            .enumerate()
            .map(|(i, &t)| flow.bulk_fluid_frac[i] as f64 * cell_cap * t as f64)
            .sum()
    }
}
