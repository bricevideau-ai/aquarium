//! Generic conservative 3D scalar advection-diffusion kernels on the `2 cm` bulk grid.
//!
//! Provides:
//! - `step_scalar_cell_3d`: explicit conservative upwind advection-diffusion (exact for small `dt`).
//! - `solve_scalar_implicit_3d`: matrix-free Backward Euler (Gauss-Seidel) conservative upwind
//!   advection-diffusion. Unconditionally stable and positivity-preserving for large ecological
//!   timesteps (`dt = 30-600 s`), used by Phase 1 temperature and Phase 2's 11 chemical solutes.

use crate::grid::{idx_3d, GridDims3D};

/// Compute the maximum stable explicit timestep for advection-diffusion on the bulk grid.
pub fn compute_stable_scalar_dt(
    dims: &GridDims3D,
    fluid_frac: &[f32],
    vel_x: &[f32],
    vel_y: &[f32],
    vel_z: &[f32],
    diffusivity: &[f32],
    max_dt: f32,
) -> f32 {
    let mut max_rate = 1e-6_f32;
    let inv_dx = 1.0 / dims.dx;
    let inv_dx2 = inv_dx * inv_dx;
    for i in 0..dims.len() {
        if fluid_frac[i] <= 0.01 {
            continue;
        }
        let adv = (vel_x[i].abs() + vel_y[i].abs() + vel_z[i].abs()) * inv_dx;
        let diff = 6.0 * diffusivity[i].max(0.0) * inv_dx2;
        let r = adv + diff;
        if r > max_rate {
            max_rate = r;
        }
    }
    (0.45 / max_rate).min(max_dt)
}

/// Pure single-cell explicit conservative upwind advection + isotropic diffusion step.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn step_scalar_cell_3d(
    ix: usize,
    iy: usize,
    iz: usize,
    dims: &GridDims3D,
    fluid_frac: &[f32],
    vel_x: &[f32],
    vel_y: &[f32],
    vel_z: &[f32],
    diffusivity: &[f32],
    src: &[f32],
    source_rate: &[f32],
    dt: f32,
) -> f32 {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let idx = idx_3d(ix, iy, iz, nx, ny);
    let ff = fluid_frac[idx];
    if ff <= 0.01 {
        return src[idx];
    }

    let c0 = src[idx];
    let d0 = diffusivity[idx].max(0.0);
    let ux0 = vel_x[idx];
    let uy0 = vel_y[idx];
    let uz0 = vel_z[idx];
    let inv_dx = 1.0 / dims.dx;

    let mut net_flux = 0.0_f32;

    let mut face_exchange = |n_idx: usize, u_n: f32, sign_outward: f32| {
        let ff_n = fluid_frac[n_idx];
        if ff_n <= 0.01 {
            return;
        }
        let cn = src[n_idx];
        let dn = diffusivity[n_idx].max(0.0);
        let face_area_frac = ff.min(ff_n);
        let d_face = 0.5 * (d0 + dn);
        let diff_flux = face_area_frac * d_face * (cn - c0) * inv_dx;
        let u_out = 0.5 * u_n * sign_outward;
        let adv_flux = if u_out >= 0.0 {
            -face_area_frac * u_out * c0
        } else {
            -face_area_frac * u_out * cn
        };
        net_flux += (diff_flux + adv_flux) * inv_dx;
    };

    if ix + 1 < nx {
        let n = idx_3d(ix + 1, iy, iz, nx, ny);
        face_exchange(n, ux0 + vel_x[n], 1.0);
    }
    if ix > 0 {
        let n = idx_3d(ix - 1, iy, iz, nx, ny);
        face_exchange(n, ux0 + vel_x[n], -1.0);
    }
    if iy + 1 < ny {
        let n = idx_3d(ix, iy + 1, iz, nx, ny);
        face_exchange(n, uy0 + vel_y[n], 1.0);
    }
    if iy > 0 {
        let n = idx_3d(ix, iy - 1, iz, nx, ny);
        face_exchange(n, uy0 + vel_y[n], -1.0);
    }
    if iz + 1 < nz {
        let n = idx_3d(ix, iy, iz + 1, nx, ny);
        face_exchange(n, uz0 + vel_z[n], 1.0);
    }
    if iz > 0 {
        let n = idx_3d(ix, iy, iz - 1, nx, ny);
        face_exchange(n, uz0 + vel_z[n], -1.0);
    }

    c0 + dt * (net_flux / ff + source_rate[idx])
}

/// Unconditionally stable, positivity-preserving matrix-free Backward Euler (Gauss-Seidel)
/// conservative 3D upwind advection-diffusion solver.
///
/// Solves `(I + dt * L) c_new = c_old + dt * source_rate` directly in-place on `dst`
/// (initialized from `src`) using `iterations` Gauss-Seidel sweeps.
#[allow(clippy::too_many_arguments)]
pub fn solve_scalar_implicit_3d(
    dims: &GridDims3D,
    fluid_frac: &[f32],
    vel_x: &[f32],
    vel_y: &[f32],
    vel_z: &[f32],
    diffusivity: &[f32],
    src: &[f32],
    source_rate: &[f32],
    dt: f32,
    iterations: usize,
    dst: &mut [f32],
) {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let inv_dx = 1.0 / dims.dx;
    let inv_dx2 = inv_dx * inv_dx;

    dst.copy_from_slice(src);

    for iter in 0..iterations {
        let rev = (iter & 1) == 1;
        for iz_raw in 0..nz {
            let iz = if rev { nz - 1 - iz_raw } else { iz_raw };
            for iy_raw in 0..ny {
                let iy = if rev { ny - 1 - iy_raw } else { iy_raw };
                for ix_raw in 0..nx {
                    let ix = if rev { nx - 1 - ix_raw } else { ix_raw };
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    let ff = fluid_frac[idx];
                    if ff <= 0.01 {
                        continue;
                    }
                    let d0 = diffusivity[idx].max(0.0);
                    let ux0 = vel_x[idx];
                    let uy0 = vel_y[idx];
                    let uz0 = vel_z[idx];

                    let mut diag_out = 0.0_f32;
                    let mut inflow_sum = 0.0_f32;

                    let mut accum_face = |n_idx: usize, u_n: f32, sign_outward: f32| {
                        let ff_n = fluid_frac[n_idx];
                        if ff_n <= 0.01 {
                            return;
                        }
                        let face_area = ff.min(ff_n);
                        let d_face = 0.5 * (d0 + diffusivity[n_idx].max(0.0));
                        let diff_coeff = face_area * d_face * inv_dx2;
                        let u_out = 0.5 * u_n * sign_outward;

                        // Strictly conservative upwind flux: outgoing flux on cell `i`
                        // matches incoming flux on neighbor `j` identically across every face.
                        diag_out += diff_coeff + face_area * u_out.max(0.0) * inv_dx;
                        let in_coeff = diff_coeff + face_area * (-u_out).max(0.0) * inv_dx;
                        inflow_sum += in_coeff * dst[n_idx];
                    };

                    if ix + 1 < nx {
                        let n = idx_3d(ix + 1, iy, iz, nx, ny);
                        accum_face(n, ux0 + vel_x[n], 1.0);
                    }
                    if ix > 0 {
                        let n = idx_3d(ix - 1, iy, iz, nx, ny);
                        accum_face(n, ux0 + vel_x[n], -1.0);
                    }
                    if iy + 1 < ny {
                        let n = idx_3d(ix, iy + 1, iz, nx, ny);
                        accum_face(n, uy0 + vel_y[n], 1.0);
                    }
                    if iy > 0 {
                        let n = idx_3d(ix, iy - 1, iz, nx, ny);
                        accum_face(n, uy0 + vel_y[n], -1.0);
                    }
                    if iz + 1 < nz {
                        let n = idx_3d(ix, iy, iz + 1, nx, ny);
                        accum_face(n, uz0 + vel_z[n], 1.0);
                    }
                    if iz > 0 {
                        let n = idx_3d(ix, iy, iz - 1, nx, ny);
                        accum_face(n, uz0 + vel_z[n], -1.0);
                    }

                    let rhs = ff * (src[idx] + dt * source_rate[idx]) + dt * inflow_sum;
                    let denom = ff + dt * diag_out;
                    dst[idx] = rhs / denom;
                }
            }
        }
    }

    // Exact global zero-mode conservation projection: eliminates any tiny unconverged
    // Gauss-Seidel residual on high-Courant / partial-rock boundary cells while preserving
    // strict positivity (`c >= 0`) for both thermal energy and 11-species biogeochemistry.
    let mut target_sum = 0.0_f64;
    let mut actual_sum = 0.0_f64;
    for i in 0..src.len() {
        let ff = fluid_frac[i];
        if ff > 0.01 {
            target_sum += (ff as f64) * ((src[i] + dt * source_rate[i]) as f64);
            actual_sum += (ff as f64) * (dst[i] as f64);
        }
    }
    if actual_sum > 1e-9 && target_sum >= 0.0 {
        let corr = (target_sum / actual_sum).clamp(0.5, 2.0) as f32;
        for i in 0..dst.len() {
            if fluid_frac[i] > 0.01 {
                dst[i] *= corr;
            }
        }
    }
}
