//! Finds the mean flow of the tank: a quick run on a coarse grid, then a fine one, whose average is brought to real
//! units and read off at the sand, the surface and in the cells of the chemistry.

use super::*;

/// The run that is asked for, and the units of its lattice.
#[derive(Clone, Copy)]
struct Run<'a> {
    baked: &'a BakedAquascape,
    pumps: &'a [PumpConfig],
    shape: &'a WaterShape,
    opts: FlowSolveOptions,
    pace: &'a Pace,
    /// Kind of each cell of the fine grid.
    cell_kind_fine: &'a [u8],
    /// Step of the fine grid (s), and m/s per lattice unit (same on both coarse & fine grids since dt_c = 2*dt_f!).
    dt_lbm: f32,
    u_scale: f32,
    /// Time in which pulsing pumps come back to where they were.
    cycle_s: Option<f32>,
}

/// Velocity and density in lattice units.
type Lattice = (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>);

/// The mean flow on the fine grid, in SI units.
struct FineFlow {
    vel_x: Vec<f32>,
    vel_y: Vec<f32>,
    vel_z: Vec<f32>,
    vel_mag: Vec<f32>,
    pressure_pa: Vec<f32>,
    nu_turb: Vec<f32>,
    tke_m2s2: Vec<f32>,
    mean_speed_ms: f32,
    max_speed_ms: f32,
}

/// The same in the cells of the chemistry.
struct BulkFlow {
    vel_x: Vec<f32>,
    vel_y: Vec<f32>,
    vel_z: Vec<f32>,
    nu_turb: Vec<f32>,
    fluid_frac: Vec<f32>,
}

/// What the water does at the sand and at its surface, per column.
struct Interfaces {
    bed_pressure_pa: Vec<f32>,
    bed_shear_pa: Vec<f32>,
    bed_open: Vec<bool>,
    surface_agitation_ms: Vec<f32>,
}

/// [`solve_flow`] with as many threads as `pace` allows. They make no difference to the result.
pub(crate) fn solve_flow_at(
    baked: &BakedAquascape,
    pumps: &[PumpConfig],
    shape: &WaterShape,
    start: Option<&FlowFieldCache>,
    opts: FlowSolveOptions,
    pace: &Pace,
) -> FlowFieldCache {
    let dims = baked.lbm_dims;
    let bdims = baked.bulk_dims;
    let dx = dims.dx;

    // 1. Adaptive acoustic scaling across 50..2500+ L/h
    let dt_lbm = JET_CELLS_PER_STEP * dx / peak_jet_ms(pumps, dx);
    let u_scale = dx / dt_lbm; // m/s per lattice unit (same on both coarse & fine grids since dt_c = 2*dt_f!)

    // 2. Stage 1 (Coarse 2 cm multigrid spin-up): rapidly establish full tank recirculation
    let (cell_kind_fine, drag_fine) = classify_grid(baked, shape, dims);
    let cycle_s = common_cycle_s(pumps);
    let last_time = start
        .and_then(|s| s.swing.as_ref())
        .filter(|_| cycle_s.is_some());
    let run = Run {
        baked,
        pumps,
        shape,
        opts,
        pace,
        cell_kind_fine: &cell_kind_fine,
        dt_lbm,
        u_scale,
        cycle_s,
    };
    let (warmup_steps, average_steps) = run.steps(last_time.is_some());
    let fine_steps = warmup_steps + average_steps;

    let init_fine = if let Some(swing) = last_time {
        // Goes on from where the last solve ended
        let [x, y, z] = &swing.start;
        let lattice = |v: &[f32]| -> Vec<f32> { v.iter().map(|v| v / u_scale).collect() };
        Some((lattice(x), lattice(y), lattice(z), vec![1.0; dims.len()]))
    } else if pumps.iter().any(|p| p.flow_rate_lph > 0.0) && opts.coarse_steps > 0 {
        Some(run.spin_up(start, fine_steps))
    } else {
        None
    };

    // 3. Stage 2 (Fine 1 cm refinement & time-averaging)
    let nu_lat0 = (SEAWATER_NU * dt_lbm / (dx * dx)).max(LEAST_NU_LAT);
    let params_fine = LbmParams {
        dims,
        tau0: 3.0 * nu_lat0 + 0.5,
        smagorinsky_cs: opts.smagorinsky_cs,
        nu_lat0,
        _pad: 0.0,
    };
    let canopy_fine = shape.lattice_drag(dims, 1, dims, u_scale);
    let act_fine = build_pump_actuators(dims, &cell_kind_fine, pumps, u_scale);

    let averages = run_lbm_grid(
        dims,
        &cell_kind_fine,
        &drag_fine,
        &canopy_fine,
        &act_fine,
        &params_fine,
        init_fine
            .as_ref()
            .map(|(x, y, z, r)| (x.as_slice(), y.as_slice(), z.as_slice(), r.as_slice())),
        warmup_steps,
        average_steps,
        run.clock(dt_lbm, fine_steps).as_ref(),
        pace,
    );

    // 4. Real units, and what follows from them
    let nu_floor_lat = ((MIN_TAU - params_fine.tau0).max(0.0)) * CS2;
    let fine = run.in_si_units(&averages, nu_floor_lat);
    let swing = cycle_s.map(|_| PumpSwing {
        rms_ms: averages
            .tke
            .iter()
            .map(|k| (2.0 * k).sqrt() * u_scale)
            .collect(),
        start: averages
            .last
            .map(|v| v.into_iter().map(|v| v * u_scale).collect()),
    });

    let bulk = coarsen(&fine, &cell_kind_fine, dims, bdims);

    // 5b. Divergence-free 2 cm face fluxes for conservative scalar transport (heat & solutes)
    let (
        [bulk_face_flux_x, bulk_face_flux_y, bulk_face_flux_z],
        bulk_face_weight,
        bulk_flux_divergence_rel,
    ) = build_bulk_face_fluxes(
        dims,
        bdims,
        &cell_kind_fine,
        &fine.vel_x,
        &fine.vel_y,
        &fine.vel_z,
        &bulk.fluid_frac,
    );

    let bulk_main_water = main_water_mask(bdims, &bulk.fluid_frac, &bulk_face_weight);

    // Pockets of water sealed by rock and sand keep whatever density they started with (plus
    // rounding drift), so their pressure must not drive porewater flow.
    let fine_main = fine_main_water(dims, &cell_kind_fine);

    // 5. Sand and surface
    let mut at = run.interfaces(&fine, swing.as_ref(), &fine_main);
    smooth_bed_pressure(&mut at.bed_pressure_pa, &at.bed_open, bdims);
    let bed_pressure_std_pa = centre_bed_pressure(&mut at.bed_pressure_pa, &at.bed_open);

    let n_patches = baked.patches.len();
    let surface_agitation_flow_ms = at.surface_agitation_ms.clone();

    let mut cache = FlowFieldCache {
        lbm_dims: dims,
        bulk_dims: bdims,
        col_dims: baked.col_dims,
        dt_lbm_s: dt_lbm,
        cell_kind: cell_kind_fine,
        vel_x: fine.vel_x,
        vel_y: fine.vel_y,
        vel_z: fine.vel_z,
        vel_mag: fine.vel_mag,
        pressure_pa: fine.pressure_pa,
        nu_turb: fine.nu_turb,
        bulk_vel_x: bulk.vel_x,
        bulk_vel_y: bulk.vel_y,
        bulk_vel_z: bulk.vel_z,
        bulk_nu_turb: bulk.nu_turb,
        bulk_fluid_frac: bulk.fluid_frac,
        bulk_flux_divergence_rel,
        chem_flux_mismatch_rel: 0.0,
        bulk_main_water,
        chem_face_flux: [
            bulk_face_flux_x.clone(),
            bulk_face_flux_y.clone(),
            bulk_face_flux_z.clone(),
        ],
        bulk_face_flux_x,
        bulk_face_flux_y,
        bulk_face_flux_z,
        bulk_face_weight,
        bed_pressure_pa: at.bed_pressure_pa,
        bed_open: at.bed_open,
        bed_shear_pa: at.bed_shear_pa,
        surface_agitation_ms: at.surface_agitation_ms,
        surface_agitation_flow_ms,
        tke_m2s2: fine.tke_m2s2,
        patch_flow_speed_ms: vec![0.0; n_patches],
        patch_turb_rms_ms: vec![0.0; n_patches],
        patch_wave_rms_ms: vec![0.0; n_patches],
        patch_wall_shear_pa: vec![0.0; n_patches],
        patch_dbl_thickness_m: vec![DBL_LIMITS_M[1]; n_patches],
        wave: None,
        swing,
        mean_speed_ms: fine.mean_speed_ms,
        max_speed_ms: fine.max_speed_ms,
        bed_pressure_std_pa,
        mass_drift_rel: averages.mass_drift_rel,
    };
    cache.update_patch_hydrodynamics(baked);
    cache
}

/// Fastest speed (m/s) the grid carries: the jet once spread over the resolved outlet disc.
fn peak_jet_ms(pumps: &[PumpConfig], dx: f32) -> f32 {
    let mut peak_jet_u = LEAST_JET_M_S;
    for p in pumps {
        if p.flow_rate_lph <= 0.0 {
            continue;
        }
        // Fastest speed the grid carries: the jet once spread over the resolved outlet disc
        let r = p.nozzle_radius_m.max(LEAST_RESOLVED_CELLS * dx);
        let q = p.flow_rate_lph / LPH_PER_M3_S;
        let u_disc = (q * p.outlet_speed_ms() / (std::f32::consts::PI * r * r)).sqrt();
        peak_jet_u = peak_jet_u.max(u_disc);
    }
    peak_jet_u
}

impl<'a> Run<'a> {
    /// Steps on the fine grid before the average, and those that it is taken over.
    ///
    /// Pumps that pulse: average over whole cycles, and end at the start of one. The large eddies that
    /// each turn throws off are only resolved on the fine grid, so it needs a run-up as well.
    fn steps(&self, goes_on: bool) -> (usize, usize) {
        let Run { opts, dt_lbm, .. } = *self;
        let Some(cycle) = self.cycle_s else {
            return (opts.warmup_steps, opts.average_steps);
        };
        let n_cells = self.baked.lbm_dims.len();
        // Each step costs more in a tank larger than the usual one, which is followed for less long
        let larger = (n_cells as f32 / USUAL_CELLS).max(1.0);
        let patience = opts.coarse_steps as f32 * 2.0 * dt_lbm / larger;
        let whole =
            |s: f32| ((s / cycle - CYCLE_SLACK).ceil().max(1.0) * cycle / dt_lbm).round() as usize;
        let run_up = if goes_on { 0.5 * RUN_UP } else { RUN_UP };
        let run_up = (run_up * patience / dt_lbm).round() as usize;
        (run_up, whole(AVERAGED * patience))
    }

    fn clock(&self, dt_s: f32, steps: usize) -> Option<PumpClock<'a>> {
        let pumps = self.pumps;
        self.cycle_s.map(|_| PumpClock { pumps, dt_s, steps })
    }

    /// Coarse 2 cm run from the flow `start` or from rest, for a fine one of `fine_steps` to begin with.
    fn spin_up(&self, start: Option<&FlowFieldCache>, fine_steps: usize) -> Lattice {
        let Run {
            baked,
            pumps,
            shape,
            opts,
            pace,
            cell_kind_fine,
            dt_lbm,
            u_scale,
            ..
        } = *self;
        let (dims, bdims) = (baked.lbm_dims, baked.bulk_dims);
        let (cell_kind_c, drag_c) = classify_grid(baked, shape, bdims);
        let dt_c = dt_lbm * 2.0; // same acoustic velocity u_scale = dx_c / dt_c = dx_f / dt_f!
        let nu_lat_c = (SEAWATER_NU * dt_c / (bdims.dx * bdims.dx)).max(LEAST_NU_LAT);
        let params_c = LbmParams {
            dims: bdims,
            tau0: 3.0 * nu_lat_c + 0.5,
            smagorinsky_cs: opts.smagorinsky_cs,
            nu_lat0: nu_lat_c,
            _pad: 0.0,
        };
        let canopy_c = shape.lattice_drag(dims, 0, bdims, u_scale);
        let start_c = start.map(|s| {
            let lattice = |v: &[f32]| -> Vec<f32> { v.iter().map(|v| v / u_scale).collect() };
            let still = vec![1.0_f32; bdims.len()];
            [
                lattice(&s.bulk_vel_x),
                lattice(&s.bulk_vel_y),
                lattice(&s.bulk_vel_z),
                still,
            ]
        });
        let act_c = build_pump_actuators(bdims, &cell_kind_c, pumps, u_scale);
        let LbmAverages {
            ux: c_ux,
            uy: c_uy,
            uz: c_uz,
            rho: c_rho,
            ..
        } = run_lbm_grid(
            bdims,
            &cell_kind_c,
            &drag_c,
            &canopy_c,
            &act_c,
            &params_c,
            start_c
                .as_ref()
                .map(|[x, y, z, r]| (&x[..], &y[..], &z[..], &r[..])),
            opts.coarse_steps,
            COARSE_AVERAGE_STEPS,
            self.clock(
                dt_c,
                opts.coarse_steps + COARSE_AVERAGE_STEPS + fine_steps / 2,
            )
            .as_ref(),
            pace,
        );

        prolongate(
            [&c_ux, &c_uy, &c_uz, &c_rho],
            &cell_kind_c,
            cell_kind_fine,
            baked,
        )
    }

    /// Convert time-averaged lattice quantities into SI physical units. `nu_floor_lat` is the eddy viscosity that
    /// comes from the stability floor.
    fn in_si_units(&self, averages: &LbmAverages, nu_floor_lat: f32) -> FineFlow {
        let Run {
            baked,
            cell_kind_fine,
            dt_lbm,
            u_scale,
            ..
        } = *self;
        let n_cells = baked.lbm_dims.len();
        let dx = baked.lbm_dims.dx;
        let LbmAverages {
            ux: avg_ux,
            uy: avg_uy,
            uz: avg_uz,
            rho: avg_rho,
            nu_turb: avg_nut,
            tke: avg_tke,
            ..
        } = averages;
        let p_scale = DENSITY * CS2 * u_scale * u_scale;
        let nu_scale = dx * dx / dt_lbm;

        let mut vel_x = vec![0.0_f32; n_cells];
        let mut vel_y = vec![0.0_f32; n_cells];
        let mut vel_z = vec![0.0_f32; n_cells];
        let mut vel_mag = vec![0.0_f32; n_cells];
        let mut pressure_pa = vec![0.0_f32; n_cells];
        let mut nu_turb = vec![0.0_f32; n_cells];
        let mut tke_m2s2 = vec![0.0_f32; n_cells];

        let mut speed_sum = 0.0_f64;
        let mut fluid_open_count = 0usize;
        let mut max_speed_ms = 0.0_f32;

        for i in 0..n_cells {
            let kind = CellKind::from_u8(cell_kind_fine[i]);
            if kind == CellKind::SolidRockOrGlass {
                continue;
            }
            let vx = avg_ux[i] * u_scale;
            let vy = avg_uy[i] * u_scale;
            let vz = avg_uz[i] * u_scale;
            let vm = (vx * vx + vy * vy + vz * vz).sqrt();
            vel_x[i] = vx;
            vel_y[i] = vy;
            vel_z[i] = vz;
            vel_mag[i] = vm;
            pressure_pa[i] = (avg_rho[i] - 1.0) * p_scale;
            nu_turb[i] = avg_nut[i] * nu_scale;
            // Resolved TKE over the window + sub-grid TKE from the Smagorinsky eddy viscosity,
            // nu_t = C_k dx sqrt(k_sgs) (Yoshizawa, C_k = 0.094); in lattice units dx = 1.
            // The kernel's eddy viscosity includes the stability floor (tau >= 0.5025), which is
            // numerical viscosity, not turbulence: only the excess counts.
            let k_sgs_lat = ((avg_nut[i] - nu_floor_lat).max(0.0) / SGS_CK).powi(2);
            tke_m2s2[i] = (avg_tke[i] + k_sgs_lat) * u_scale * u_scale;

            if kind == CellKind::Fluid || kind == CellKind::TopFreeSlip {
                speed_sum += vm as f64;
                fluid_open_count += 1;
                if vm > max_speed_ms {
                    max_speed_ms = vm;
                }
            }
        }
        let mean_speed_ms = (speed_sum / fluid_open_count.max(1) as f64) as f32;

        FineFlow {
            vel_x,
            vel_y,
            vel_z,
            vel_mag,
            pressure_pa,
            nu_turb,
            tke_m2s2,
            mean_speed_ms,
            max_speed_ms,
        }
    }

    /// Extract 2D sand-bed interface pressure/shear & top surface agitation. `fine_main` marks the cells of open water.
    fn interfaces(
        &self,
        fine: &FineFlow,
        swing: Option<&PumpSwing>,
        fine_main: &[bool],
    ) -> Interfaces {
        let Run {
            baked,
            shape,
            cell_kind_fine,
            ..
        } = *self;
        let FineFlow {
            vel_x,
            vel_z,
            pressure_pa,
            ..
        } = fine;
        let (dims, bdims) = (baked.lbm_dims, baked.bulk_dims);
        let (nx, ny, dx) = (dims.nx as usize, dims.ny as usize, dims.dx);
        let (bnx, bnz) = (bdims.nx as usize, bdims.nz as usize);
        // Mean square of the swing in a cell, for what follows the speed and not the mean flow
        let swing2 = |i: usize| swing.map_or(0.0, |s| s.rms_ms[i].powi(2));
        let n_cols = baked.col_dims.len();
        let mut bed_pressure_pa = vec![0.0_f32; n_cols];
        let mut bed_shear_pa = vec![0.0_f32; n_cols];
        let mut bed_open = vec![false; n_cols];
        let mut surface_agitation_ms = vec![0.0_f32; n_cols];
        let grain_m = baked.field.bed.grain_diameter_mm * 1e-3;

        for cz in 0..bnz {
            for cx in 0..bnx {
                let col = idx_2d(cx, cz, bnx);
                let c = [(cx as f32 + 0.5) * bdims.dx, (cz as f32 + 0.5) * bdims.dx];
                let ys = baked.sand_height_2d[col] + shape.sand_shift(c[0], c[1], dx);
                let iy_bed = (((ys - dims.origin[1]) / dx).ceil() as isize)
                    .clamp(0, ny as isize - 1) as usize;

                // The water is read in the first cell whose floor is on or above the sand
                let above_bed = dims.origin[1] + (iy_bed as f32 + 0.5) * dx - ys;

                let mut p_acc = 0.0_f32;
                let mut u_bed_acc = 0.0_f32;
                let mut p_cnt = 0u32;
                let mut surf_u_acc = 0.0_f32;
                let mut surf_cnt = 0u32;

                for sz in 0..2 {
                    for sx in 0..2 {
                        let fx = cx * 2 + sx;
                        let fz = cz * 2 + sz;
                        let fi = idx_3d(fx, iy_bed, fz, nx, ny);
                        if fine_main[fi] {
                            p_acc += pressure_pa[fi];
                            let uh =
                                (vel_x[fi] * vel_x[fi] + vel_z[fi] * vel_z[fi] + swing2(fi)).sqrt();
                            u_bed_acc += uh;
                            p_cnt += 1;
                        }
                        let ti = idx_3d(fx, ny - 1, fz, nx, ny);
                        if CellKind::from_u8(cell_kind_fine[ti]) != CellKind::SolidRockOrGlass {
                            surf_u_acc +=
                                (vel_x[ti] * vel_x[ti] + vel_z[ti] * vel_z[ti] + swing2(ti)).sqrt();
                            surf_cnt += 1;
                        }
                    }
                }

                if p_cnt > 0 && baked.sand_open_fraction[col] > OPEN_SAND_FRAC {
                    let p_mean = p_acc / p_cnt as f32;
                    let u_mean = u_bed_acc / p_cnt as f32;
                    bed_pressure_pa[col] = p_mean;
                    bed_open[col] = true;
                    bed_shear_pa[col] =
                        DENSITY * log_law_drag(above_bed, grain_m) * u_mean * u_mean;
                }
                if surf_cnt > 0 {
                    surface_agitation_ms[col] = surf_u_acc / surf_cnt as f32;
                }
            }
        }

        Interfaces {
            bed_pressure_pa,
            bed_shear_pa,
            bed_open,
            surface_agitation_ms,
        }
    }
}

/// Prolongate coarse 2 cm velocity & density field onto the fine 1 cm grid.
fn prolongate(
    coarse: [&[f32]; 4],
    cell_kind_c: &[u8],
    cell_kind_fine: &[u8],
    baked: &BakedAquascape,
) -> Lattice {
    let [c_ux, c_uy, c_uz, c_rho] = coarse;
    let (dims, bdims) = (baked.lbm_dims, baked.bulk_dims);
    let n_cells = dims.len();
    let (nx, ny, nz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
    let mut f_ux = vec![0.0_f32; n_cells];
    let mut f_uy = vec![0.0_f32; n_cells];
    let mut f_uz = vec![0.0_f32; n_cells];
    let mut f_rho = vec![1.0_f32; n_cells];

    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bnz = bdims.nz as usize;
    for iz in 0..nz {
        let cz = (iz / 2).min(bnz - 1);
        for iy in 0..ny {
            let cy = (iy / 2).min(bny - 1);
            for ix in 0..nx {
                let cx = (ix / 2).min(bnx - 1);
                let fi = idx_3d(ix, iy, iz, nx, ny);
                if CellKind::from_u8(cell_kind_fine[fi]) == CellKind::SolidRockOrGlass {
                    continue;
                }
                let ci = idx_3d(cx, cy, cz, bnx, bny);
                if CellKind::from_u8(cell_kind_c[ci]) != CellKind::SolidRockOrGlass {
                    f_ux[fi] = c_ux[ci];
                    f_uy[fi] = c_uy[ci];
                    f_uz[fi] = c_uz[ci];
                    f_rho[fi] = c_rho[ci];
                }
            }
        }
    }
    (f_ux, f_uy, f_uz, f_rho)
}

/// Exact 2x2x2 coarsening onto the 2 cm bulk grid (Phase 2 contract #1 & #4).
fn coarsen(
    fine: &FineFlow,
    cell_kind_fine: &[u8],
    dims: GridDims3D,
    bdims: GridDims3D,
) -> BulkFlow {
    let FineFlow {
        vel_x,
        vel_y,
        vel_z,
        nu_turb,
        ..
    } = fine;
    let (nx, ny) = (dims.nx as usize, dims.ny as usize);
    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bnz = bdims.nz as usize;
    let bn = bdims.len();
    let mut bulk_vel_x = vec![0.0_f32; bn];
    let mut bulk_vel_y = vec![0.0_f32; bn];
    let mut bulk_vel_z = vec![0.0_f32; bn];
    let mut bulk_nu_turb = vec![0.0_f32; bn];
    let mut bulk_fluid_frac = vec![0.0_f32; bn];

    for bz in 0..bnz {
        for by in 0..bny {
            for bx in 0..bnx {
                let mut open = 0u32;
                let mut vx = 0.0;
                let mut vy = 0.0;
                let mut vz = 0.0;
                let mut nt = 0.0;
                for dz in 0..2 {
                    for dy in 0..2 {
                        for dx_i in 0..2 {
                            let fi = idx_3d(bx * 2 + dx_i, by * 2 + dy, bz * 2 + dz, nx, ny);
                            let k = CellKind::from_u8(cell_kind_fine[fi]);
                            if k == CellKind::Fluid || k == CellKind::TopFreeSlip {
                                open += 1;
                                vx += vel_x[fi];
                                vy += vel_y[fi];
                                vz += vel_z[fi];
                                nt += nu_turb[fi];
                            }
                        }
                    }
                }
                let bi = idx_3d(bx, by, bz, bnx, bny);
                bulk_fluid_frac[bi] = open as f32 / 8.0;
                if open > 0 {
                    let inv = 1.0 / open as f32;
                    bulk_vel_x[bi] = vx * inv;
                    bulk_vel_y[bi] = vy * inv;
                    bulk_vel_z[bi] = vz * inv;
                    bulk_nu_turb[bi] = nt * inv;
                }
            }
        }
    }
    BulkFlow {
        vel_x: bulk_vel_x,
        vel_y: bulk_vel_y,
        vel_z: bulk_vel_z,
        nu_turb: bulk_nu_turb,
        fluid_frac: bulk_fluid_frac,
    }
}

/// Remove LBM grid-scale Nyquist (-1)^ix checkerboard from bottom pressure via 2 binomial
/// smoothing passes over open-sand columns, preserving macroscopic jet/rock pressure hills.
fn smooth_bed_pressure(bed_pressure_pa: &mut [f32], bed_open: &[bool], bdims: GridDims3D) {
    let (bnx, bnz) = (bdims.nx as usize, bdims.nz as usize);
    for _ in 0..2 {
        let prev = bed_pressure_pa.to_vec();
        for cz in 0..bnz {
            for cx in 0..bnx {
                let col = idx_2d(cx, cz, bnx);
                if !bed_open[col] {
                    continue;
                }
                let mut sum = prev[col] * 4.0;
                let mut w = 4.0_f32;
                for (dx_n, dz_n) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                    let nx_i = cx as isize + dx_n;
                    let nz_i = cz as isize + dz_n;
                    if nx_i >= 0 && nx_i < bnx as isize && nz_i >= 0 && nz_i < bnz as isize {
                        let ncol = idx_2d(nx_i as usize, nz_i as usize, bnx);
                        if bed_open[ncol] {
                            sum += prev[ncol];
                            w += 1.0;
                        }
                    }
                }
                bed_pressure_pa[col] = sum / w;
            }
        }
    }
}

/// Takes the mean over open sand columns off the dynamic bottom pressure, and returns what is left of it on average.
fn centre_bed_pressure(bed_pressure_pa: &mut [f32], bed_open: &[bool]) -> f32 {
    let mut open_bed_p = Vec::with_capacity(bed_open.len());
    for col in 0..bed_open.len() {
        if bed_open[col] {
            open_bed_p.push(bed_pressure_pa[col]);
        }
    }
    if open_bed_p.len() > 1 {
        let mean = open_bed_p.iter().copied().sum::<f32>() / open_bed_p.len() as f32;
        for col in 0..bed_open.len() {
            if bed_open[col] {
                bed_pressure_pa[col] -= mean;
            }
        }
        let var = open_bed_p
            .iter()
            .map(|&p| (p - mean) * (p - mean))
            .sum::<f32>()
            / open_bed_p.len() as f32;
        var.sqrt()
    } else {
        0.0
    }
}
