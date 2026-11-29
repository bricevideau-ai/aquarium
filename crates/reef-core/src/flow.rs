//! Phase 1A: Quasi-steady D3Q19 Regularized LBM + Smagorinsky LES water flow solver.
//!
//! Exports all physical couplings required by Phase 1B/1C and Phase 2:
//! - Fine `1 cm` 3D velocity, dynamic pressure, and eddy viscosity (`X -> Y -> Z`).
//! - Coarsened `2 cm` bulk velocity, eddy viscosity, and fluid fraction (`X -> Y -> Z`).
//! - `30 x 20` sand-water interface `bed_pressure_pa`, `bed_shear_pa`, and `surface_agitation_ms`.
//! - Per-surface-patch tangential flow speed, wall shear stress, and DBL thickness `delta_bl`.

use rayon::prelude::*;
use reef_kernels::lbm::{lbm_init_cell, lbm_step_cell, LbmParams, CS2, Q};
use reef_kernels::{idx_2d, idx_3d, CellKind, GridDims2D, GridDims3D};
use reef_procgen::BakedAquascape;

use crate::config::PumpConfig;

const SEAWATER_RHO: f32 = 1023.3; // kg/m^3 at 25.5 C, 35 ppt
const SEAWATER_NU: f32 = 9.2e-7; // m^2/s kinematic viscosity

#[derive(Clone, Copy, Debug)]
pub struct FlowSolveOptions {
    pub warmup_steps: usize,
    pub average_steps: usize,
    pub smagorinsky_cs: f32,
}

impl Default for FlowSolveOptions {
    fn default() -> Self {
        Self {
            warmup_steps: 900,
            average_steps: 250,
            smagorinsky_cs: 0.14,
        }
    }
}

/// Quasi-steady cached flow state spanning the `1 cm` LBM grid, `2 cm` bulk grid,
/// `30 x 20` sand/surface interfaces, and 2D surface patches.
#[derive(Clone, Debug)]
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

    // 2D interface fields (30 x 20) for Phase 1B/1C and Phase 2 Darcy percolation
    pub bed_pressure_pa: Vec<f32>,
    pub bed_shear_pa: Vec<f32>,
    pub surface_agitation_ms: Vec<f32>,

    // Per-surface-patch cached hydrodynamics
    pub patch_flow_speed_ms: Vec<f32>,
    pub patch_wall_shear_pa: Vec<f32>,
    pub patch_dbl_thickness_m: Vec<f32>,

    // Summary diagnostics
    pub mean_speed_ms: f32,
    pub max_speed_ms: f32,
    pub bed_pressure_std_pa: f32,
    pub mass_drift_rel: f32,
}

pub fn solve_quasi_steady_flow(
    baked: &BakedAquascape,
    pumps: &[PumpConfig],
    opts: FlowSolveOptions,
) -> FlowFieldCache {
    let dims = baked.lbm_dims;
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let n_cells = dims.len();
    let dx = dims.dx;

    // 1. Classify every 1 cm cell (Fluid / SolidRockOrGlass / PorousSand / TopFreeSlip)
    let mut cell_kind = vec![CellKind::Fluid as u8; n_cells];
    let mut brinkman_drag = vec![0.0_f32; n_cells];

    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let idx = idx_3d(ix, iy, iz, nx, ny);
                let c = dims.cell_center(ix, iy, iz);
                let ys = baked.field.sand_height(c[0], c[2]);

                if baked.field.eval_rock_sdf(c) <= 0.0 {
                    cell_kind[idx] = CellKind::SolidRockOrGlass as u8;
                } else if c[1] < ys {
                    cell_kind[idx] = CellKind::PorousSand as u8;
                    // Coarse aragonite top layer allows gentle seepage; deeper sand resists strongly
                    let depth = (ys - c[1]).max(0.0);
                    brinkman_drag[idx] = (0.35 + depth * 60.0).clamp(0.35, 0.96);
                } else if iy == ny - 1 {
                    cell_kind[idx] = CellKind::TopFreeSlip as u8;
                } else {
                    cell_kind[idx] = CellKind::Fluid as u8;
                }
            }
        }
    }

    // 2. Adaptive acoustic scaling across 50..2500+ L/h (Phase 0-1 spec §4)
    let mut peak_jet_u = 0.05_f32;
    for p in pumps {
        if p.flow_rate_lph <= 0.0 {
            continue;
        }
        let q_m3s = p.flow_rate_lph / 3_600_000.0;
        let area = std::f32::consts::PI * p.nozzle_radius_m.max(0.005).powi(2);
        let u_jet = q_m3s / area;
        if u_jet > peak_jet_u {
            peak_jet_u = u_jet;
        }
    }
    let dt_lbm = 0.06 * dx / peak_jet_u;
    let u_scale = dx / dt_lbm; // physical m/s per lattice velocity unit
    let nu_lat0 = (SEAWATER_NU * dt_lbm / (dx * dx)).max(1e-4);
    let tau0 = 3.0 * nu_lat0 + 0.5;
    let params = LbmParams {
        dims,
        tau0,
        smagorinsky_cs: opts.smagorinsky_cs,
        nu_lat0,
        _pad: 0.0,
    };

    // 3. Build Guo pump body-force field in lattice units
    let mut force_x = vec![0.0_f32; n_cells];
    let mut force_y = vec![0.0_f32; n_cells];
    let mut force_z = vec![0.0_f32; n_cells];

    for pump in pumps {
        if pump.flow_rate_lph <= 0.0 {
            continue;
        }
        let dir = pump.normalized_dir();
        let q_m3s = pump.flow_rate_lph / 3_600_000.0;
        let area = std::f32::consts::PI * pump.nozzle_radius_m.max(0.005).powi(2);
        let u_jet = q_m3s / area;
        // Total physical thrust = rho * Q * u_jet (Newtons), distributed over actuator cells
        let thrust_n = SEAWATER_RHO * q_m3s * u_jet;

        let jet_len = 0.045_f32;
        let jet_rad = (pump.nozzle_radius_m * 1.9).max(dx * 1.4);
        let mut weights = Vec::new();
        let mut w_sum = 0.0_f32;

        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    if CellKind::from_u8(cell_kind[idx]) != CellKind::Fluid {
                        continue;
                    }
                    let c = dims.cell_center(ix, iy, iz);
                    let rx = c[0] - pump.position[0];
                    let ry = c[1] - pump.position[1];
                    let rz = c[2] - pump.position[2];
                    let axial = rx * dir[0] + ry * dir[1] + rz * dir[2];
                    if axial < -0.01 || axial > jet_len {
                        continue;
                    }
                    let px = rx - axial * dir[0];
                    let py = ry - axial * dir[1];
                    let pz = rz - axial * dir[2];
                    let rad = (px * px + py * py + pz * pz).sqrt();
                    if rad > jet_rad {
                        continue;
                    }
                    let w = (1.0 - (rad / jet_rad).powi(2)).max(0.0)
                        * (1.0 - (axial / jet_len).clamp(0.0, 1.0) * 0.5);
                    if w > 0.0 {
                        weights.push((idx, w));
                        w_sum += w;
                    }
                }
            }
        }

        if w_sum > 0.0 {
            // Convert physical force per cell (N) -> lattice acceleration (dx/dt^2)
            let cell_mass = SEAWATER_RHO * dx * dx * dx;
            let acc_to_lat = (dt_lbm * dt_lbm) / dx;
            for (idx, w) in weights {
                let f_phys = thrust_n * (w / w_sum);
                // Cap per-cell lattice forcing for gentle startup stability
                let a_lat = ((f_phys / cell_mass) * acc_to_lat).min(0.004);
                force_x[idx] += a_lat * dir[0];
                force_y[idx] += a_lat * dir[1];
                force_z[idx] += a_lat * dir[2];
            }
        }
    }

    // 4. Initialize ping-pong LBM buffers & run warmup + time-averaging
    let mut f_curr = vec![0.0_f32; Q * n_cells];
    let mut f_next = vec![0.0_f32; Q * n_cells];
    for idx in 0..n_cells {
        lbm_init_cell(idx, n_cells, &mut f_curr);
    }

    let mut rho_buf = vec![1.0_f32; n_cells];
    let mut ux_buf = vec![0.0_f32; n_cells];
    let mut uy_buf = vec![0.0_f32; n_cells];
    let mut uz_buf = vec![0.0_f32; n_cells];
    let mut nut_buf = vec![0.0_f32; n_cells];

    let mut acc_ux = vec![0.0_f32; n_cells];
    let mut acc_uy = vec![0.0_f32; n_cells];
    let mut acc_uz = vec![0.0_f32; n_cells];
    let mut acc_rho = vec![0.0_f32; n_cells];
    let mut acc_nut = vec![0.0_f32; n_cells];

    let total_steps = opts.warmup_steps + opts.average_steps.max(1);
    let n_fluid_cells = cell_kind
        .iter()
        .filter(|&&k| CellKind::from_u8(k) != CellKind::SolidRockOrGlass)
        .count()
        .max(1);
    let initial_mass = n_fluid_cells as f64;

    // Parallelize across Z slabs (`iz`) so every slab writes disjoint contiguous ranges
    // into `f_next[q * n_cells + slab_start..slab_end]`.
    let slab_size = nx * ny;
    let mut slab_f_out = vec![0.0_f32; n_cells * Q]; // temporary AoS per step before scatter

    for step in 0..total_steps {
        slab_f_out
            .par_chunks_mut(slab_size * Q)
            .zip(rho_buf.par_chunks_mut(slab_size))
            .zip(ux_buf.par_chunks_mut(slab_size))
            .zip(uy_buf.par_chunks_mut(slab_size))
            .zip(uz_buf.par_chunks_mut(slab_size))
            .zip(nut_buf.par_chunks_mut(slab_size))
            .enumerate()
            .for_each(
                |(iz, (((((f_slab, rho_s), ux_s), uy_s), uz_s), nut_s))| {
                    for iy in 0..ny {
                        for ix in 0..nx {
                            let local = ix + nx * iy;
                            let mut out_f = [0.0_f32; Q];
                            lbm_step_cell(
                                ix,
                                iy,
                                iz,
                                &params,
                                &cell_kind,
                                &brinkman_drag,
                                &force_x,
                                &force_y,
                                &force_z,
                                &f_curr,
                                &mut out_f,
                                &mut rho_s[local],
                                &mut ux_s[local],
                                &mut uy_s[local],
                                &mut uz_s[local],
                                &mut nut_s[local],
                            );
                            let dst = &mut f_slab[local * Q..(local + 1) * Q];
                            dst.copy_from_slice(&out_f);
                        }
                    }
                },
            );

        // Scatter direction-major into `f_next`
        f_next
            .par_chunks_mut(n_cells)
            .enumerate()
            .for_each(|(q, q_slice)| {
                for idx in 0..n_cells {
                    q_slice[idx] = slab_f_out[idx * Q + q];
                }
            });
        std::mem::swap(&mut f_curr, &mut f_next);

        if step >= opts.warmup_steps {
            for i in 0..n_cells {
                acc_ux[i] += ux_buf[i];
                acc_uy[i] += uy_buf[i];
                acc_uz[i] += uz_buf[i];
                acc_rho[i] += rho_buf[i];
                acc_nut[i] += nut_buf[i];
            }
        }
    }

    let final_mass: f64 = rho_buf
        .iter()
        .enumerate()
        .filter(|&(i, _)| CellKind::from_u8(cell_kind[i]) != CellKind::SolidRockOrGlass)
        .map(|(_, &r)| r as f64)
        .sum();
    let mass_drift_rel = ((final_mass - initial_mass).abs() / initial_mass) as f32;

    // 5. Convert time-averaged lattice quantities into SI physical units
    let inv_avg = 1.0 / opts.average_steps.max(1) as f32;
    let p_scale = SEAWATER_RHO * CS2 * u_scale * u_scale;
    let nu_scale = dx * dx / dt_lbm;

    let mut vel_x = vec![0.0_f32; n_cells];
    let mut vel_y = vec![0.0_f32; n_cells];
    let mut vel_z = vec![0.0_f32; n_cells];
    let mut vel_mag = vec![0.0_f32; n_cells];
    let mut pressure_pa = vec![0.0_f32; n_cells];
    let mut nu_turb = vec![0.0_f32; n_cells];

    let mut speed_sum = 0.0_f64;
    let mut fluid_open_count = 0usize;
    let mut max_speed_ms = 0.0_f32;

    for i in 0..n_cells {
        let kind = CellKind::from_u8(cell_kind[i]);
        if kind == CellKind::SolidRockOrGlass {
            continue;
        }
        let vx = acc_ux[i] * inv_avg * u_scale;
        let vy = acc_uy[i] * inv_avg * u_scale;
        let vz = acc_uz[i] * inv_avg * u_scale;
        let vm = (vx * vx + vy * vy + vz * vz).sqrt();
        vel_x[i] = vx;
        vel_y[i] = vy;
        vel_z[i] = vz;
        vel_mag[i] = vm;
        pressure_pa[i] = (acc_rho[i] * inv_avg - 1.0) * p_scale;
        nu_turb[i] = acc_nut[i] * inv_avg * nu_scale;

        if kind == CellKind::Fluid || kind == CellKind::TopFreeSlip {
            speed_sum += vm as f64;
            fluid_open_count += 1;
            if vm > max_speed_ms {
                max_speed_ms = vm;
            }
        }
    }
    let mean_speed_ms = (speed_sum / fluid_open_count.max(1) as f64) as f32;

    // 6. Exact 2x2x2 coarsening onto the 2 cm bulk grid (Phase 2 contract #1 & #4)
    let bdims = baked.bulk_dims;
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
                            let k = CellKind::from_u8(cell_kind[fi]);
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

    // 7. Extract 2D sand-bed interface pressure/shear & top surface agitation (30 x 20)
    let col_dims = baked.col_dims;
    let n_cols = col_dims.len();
    let mut bed_pressure_pa = vec![0.0_f32; n_cols];
    let mut bed_shear_pa = vec![0.0_f32; n_cols];
    let mut surface_agitation_ms = vec![0.0_f32; n_cols];
    let mut open_bed_p = Vec::with_capacity(n_cols);

    for cz in 0..bnz {
        for cx in 0..bnx {
            let col = idx_2d(cx, cz, bnx);
            let ys = baked.sand_height_2d[col];
            // Sample just above the sand bed across the 2x2 fine sub-columns
            let iy_bed = (((ys - dims.origin[1]) / dx).ceil() as isize).clamp(0, ny as isize - 1)
                as usize;

            let mut p_acc = 0.0_f32;
            let mut u_bed_acc = 0.0_f32;
            let mut p_cnt = 0u32;
            let mut surf_u_acc = 0.0_f32;
            let mut surf_cnt = 0u32;

            for sz in 0..2 {
                for sx in 0..2 {
                    let fx = cx * 2 + sx;
                    let fz = cz * 2 + sz;
                    // Bed cell
                    let fi = idx_3d(fx, iy_bed, fz, nx, ny);
                    if CellKind::from_u8(cell_kind[fi]) == CellKind::Fluid {
                        p_acc += pressure_pa[fi];
                        let uh = (vel_x[fi] * vel_x[fi] + vel_z[fi] * vel_z[fi]).sqrt();
                        u_bed_acc += uh;
                        p_cnt += 1;
                    }
                    // Top surface cell
                    let ti = idx_3d(fx, ny - 1, fz, nx, ny);
                    if CellKind::from_u8(cell_kind[ti]) != CellKind::SolidRockOrGlass {
                        surf_u_acc += (vel_x[ti] * vel_x[ti] + vel_z[ti] * vel_z[ti]).sqrt();
                        surf_cnt += 1;
                    }
                }
            }

            if p_cnt > 0 && baked.sand_open_fraction[col] > 0.05 {
                let p_mean = p_acc / p_cnt as f32;
                let u_mean = u_bed_acc / p_cnt as f32;
                bed_pressure_pa[col] = p_mean;
                // Quadratic + viscous bed shear estimate (Pa)
                bed_shear_pa[col] =
                    SEAWATER_RHO * (0.004 * u_mean * u_mean + SEAWATER_NU * u_mean / (0.5 * dx));
                open_bed_p.push(p_mean);
            }
            if surf_cnt > 0 {
                surface_agitation_ms[col] = surf_u_acc / surf_cnt as f32;
            }
        }
    }

    let bed_pressure_std_pa = if open_bed_p.len() > 1 {
        let mean = open_bed_p.iter().copied().sum::<f32>() / open_bed_p.len() as f32;
        let var = open_bed_p
            .iter()
            .map(|&p| (p - mean) * (p - mean))
            .sum::<f32>()
            / open_bed_p.len() as f32;
        var.sqrt()
    } else {
        0.0
    };

    // 8. Sample near-wall tangential speed, wall shear, and DBL thickness onto every surface patch
    let n_patches = baked.patches.len();
    let mut patch_flow_speed_ms = vec![0.0_f32; n_patches];
    let mut patch_wall_shear_pa = vec![0.0_f32; n_patches];
    let mut patch_dbl_thickness_m = vec![0.003_f32; n_patches];

    // Schmidt number for dissolved bicarbonate/O2 in seawater (~500) -> Sc^(-1/3) ~ 0.126
    let sc_factor = 500.0_f32.powf(-1.0 / 3.0);
    let l_char = 0.04_f32; // characteristic reef roughness scale (4 cm)

    for i in 0..n_patches {
        let px = baked.patches.pos_x[i];
        let py = baked.patches.pos_y[i];
        let pz = baked.patches.pos_z[i];
        let nx_p = baked.patches.norm_x[i];
        let ny_p = baked.patches.norm_y[i];
        let nz_p = baked.patches.norm_z[i];

        // Sample 1.2 * dx outward along surface normal into the adjacent water cell
        let sp = [
            px + nx_p * (1.2 * dx),
            py + ny_p * (1.2 * dx),
            pz + nz_p * (1.2 * dx),
        ];
        let (ix, iy, iz) = dims.world_to_clamped_cell(sp);
        let fi = idx_3d(ix, iy, iz, nx, ny);
        let vx = vel_x[fi];
        let vy = vel_y[fi];
        let vz = vel_z[fi];
        let vn = vx * nx_p + vy * ny_p + vz * nz_p;
        let tx = vx - vn * nx_p;
        let ty = vy - vn * ny_p;
        let tz = vz - vn * nz_p;
        let ut = (tx * tx + ty * ty + tz * tz).sqrt();

        patch_flow_speed_ms[i] = ut;
        patch_wall_shear_pa[i] =
            SEAWATER_RHO * (0.0035 * ut * ut + (SEAWATER_NU + nu_turb[fi]) * ut / dx);
        let dbl = (1.6 * (SEAWATER_NU * l_char / ut.max(1e-4)).sqrt() * sc_factor)
            .clamp(5.0e-5, 3.0e-3);
        patch_dbl_thickness_m[i] = dbl;
    }

    FlowFieldCache {
        lbm_dims: dims,
        bulk_dims: bdims,
        col_dims,
        dt_lbm_s: dt_lbm,
        cell_kind,
        vel_x,
        vel_y,
        vel_z,
        vel_mag,
        pressure_pa,
        nu_turb,
        bulk_vel_x,
        bulk_vel_y,
        bulk_vel_z,
        bulk_nu_turb,
        bulk_fluid_frac,
        bed_pressure_pa,
        bed_shear_pa,
        surface_agitation_ms,
        patch_flow_speed_ms,
        patch_wall_shear_pa,
        patch_dbl_thickness_m,
        mean_speed_ms,
        max_speed_ms,
        bed_pressure_std_pa,
        mass_drift_rel,
    }
}
