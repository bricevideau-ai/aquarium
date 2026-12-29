//! Generic conservative 3D scalar advection-diffusion kernels on the `2 cm` bulk grid.
//!
//! Advection uses **face-centred volumetric fluxes** (`m^3/s`) that the flow solver has
//! projected to be exactly divergence-free on this grid (see `reef_core::flow`). With
//! discretely solenoidal fluxes the upwind finite-volume scheme below is both
//! conservative *and* preserves a spatially uniform field exactly, so no global
//! "mass correction" is needed.
//!
//! Provides:
//! - `step_scalar_cell_3d`: explicit conservative upwind advection-diffusion (small `dt`).
//! - `solve_scalar_implicit_3d` (`std`): Backward Euler upwind advection-diffusion solved by
//!   preconditioned BiCGSTAB to a residual tolerance. Unconditionally stable and
//!   positivity-preserving (M-matrix) for large ecological timesteps.

use crate::grid::{idx_3d, GridDims3D};
#[cfg(feature = "std")]
use crate::sparse::{grid_blocks, solve_sparse_m_matrix, SolveStats, SparseSystem, MAX_OFFDIAG};

/// Face-centred volumetric fluxes (`m^3/s`, `f64` so that discrete divergence-freeness survives
/// storage even for very long implicit steps), one value per cell for its `+x`, `+y` and `+z`
/// face: `x[i]` is the flux leaving cell `i` towards its `+x` neighbour (negative = entering).
/// Faces on the domain boundary, or touching a closed cell, carry zero flux.
#[derive(Clone, Copy, Debug)]
pub struct FaceFluxes<'a> {
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub z: &'a [f64],
}

/// Cells with fluid fraction at or below this value are treated as closed.
pub const MIN_FLUID_FRAC: f32 = 0.01;
/// Cells with more water than this count as open water: in means, at the surface and at the glass.
pub const OPEN_WATER_FRAC: f32 = 0.05;

/// Visit the open faces of cell `(ix, iy, iz)`, calling `f(neighbour_idx, q_out, diff_coeff)` where
/// `q_out` is the volumetric flux leaving the cell through that face (`m^3/s`) and `diff_coeff`
/// is the diffusive conductance `A_face * D_face / dx` (`m^3/s`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn for_each_face<F: FnMut(usize, f64, f64)>(
    ix: usize,
    iy: usize,
    iz: usize,
    dims: &GridDims3D,
    fluid_frac: &[f32],
    flux: &FaceFluxes,
    diffusivity: &[f32],
    mut f: F,
) {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let idx = idx_3d(ix, iy, iz, nx, ny);
    let ff = fluid_frac[idx];
    let d0 = diffusivity[idx].max(0.0);
    let dx = dims.dx;

    let mut face = |n: usize, q_out: f64| {
        let ff_n = fluid_frac[n];
        if ff_n <= MIN_FLUID_FRAC {
            return;
        }
        let area = ff.min(ff_n) * dx * dx;
        let d_face = 0.5 * (d0 + diffusivity[n].max(0.0));
        f(n, q_out, (area * d_face / dx) as f64);
    };

    if ix + 1 < nx {
        face(idx_3d(ix + 1, iy, iz, nx, ny), flux.x[idx]);
    }
    if ix > 0 {
        let n = idx_3d(ix - 1, iy, iz, nx, ny);
        face(n, -flux.x[n]);
    }
    if iy + 1 < ny {
        face(idx_3d(ix, iy + 1, iz, nx, ny), flux.y[idx]);
    }
    if iy > 0 {
        let n = idx_3d(ix, iy - 1, iz, nx, ny);
        face(n, -flux.y[n]);
    }
    if iz + 1 < nz {
        face(idx_3d(ix, iy, iz + 1, nx, ny), flux.z[idx]);
    }
    if iz > 0 {
        let n = idx_3d(ix, iy, iz - 1, nx, ny);
        face(n, -flux.z[n]);
    }
}

/// Share of the longest stable step that is taken.
const CFL: f32 = 0.9;

/// Compute the maximum stable explicit timestep for advection-diffusion on the bulk grid.
pub fn compute_stable_scalar_dt(
    dims: &GridDims3D,
    fluid_frac: &[f32],
    flux: &FaceFluxes,
    diffusivity: &[f32],
    max_dt: f32,
) -> f32 {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let cell_vol = dims.dx * dims.dx * dims.dx;
    let mut max_rate = 1e-6_f32;
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let idx = idx_3d(ix, iy, iz, nx, ny);
                let ff = fluid_frac[idx];
                if ff <= MIN_FLUID_FRAC {
                    continue;
                }
                let mut out = 0.0_f64;
                for_each_face(
                    ix,
                    iy,
                    iz,
                    dims,
                    fluid_frac,
                    flux,
                    diffusivity,
                    |_, q, d| {
                        out += q.max(0.0) + d;
                    },
                );
                let r = (out / (ff * cell_vol) as f64) as f32;
                if r > max_rate {
                    max_rate = r;
                }
            }
        }
    }
    (CFL / max_rate).min(max_dt)
}

/// Pure single-cell explicit conservative upwind advection + isotropic diffusion step.
/// Returns the new concentration of the cell. `source_rate` is in concentration units per second.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn step_scalar_cell_3d(
    ix: usize,
    iy: usize,
    iz: usize,
    dims: &GridDims3D,
    fluid_frac: &[f32],
    flux: &FaceFluxes,
    diffusivity: &[f32],
    out_q: &[f32],
    src: &[f32],
    source_rate: &[f32],
    dt: f32,
) -> f32 {
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let idx = idx_3d(ix, iy, iz, nx, ny);
    let ff = fluid_frac[idx];
    if ff <= MIN_FLUID_FRAC {
        return src[idx];
    }
    let c0 = src[idx] as f64;
    let vol = (ff * dims.dx * dims.dx * dims.dx) as f64;
    let mut net = -(out_q[idx] as f64) * c0; // mol/s (or K m^3/s) entering the cell
    for_each_face(
        ix,
        iy,
        iz,
        dims,
        fluid_frac,
        flux,
        diffusivity,
        |n, q, d| {
            let cn = src[n] as f64;
            let upwind = if q >= 0.0 { c0 } else { cn };
            net += -q * upwind + d * (cn - c0);
        },
    );
    (c0 + dt as f64 * (net / vol + source_rate[idx] as f64)) as f32
}

/// Backward Euler conservative 3D upwind advection-diffusion solve.
///
/// Solves `V_i (c_i - c_i^old) / dt + sum_f [q_f^+ c_i - q_f^- c_j] - sum_f G_f (c_j - c_i) + Q_i c_i = V_i S_i`
/// where `Q_i = out_q[i]` is water leaving the cell through a non-face outlet (e.g. into the sand
/// bed; `m^3/s`). The matrix is a non-symmetric M-matrix, so the exact solution is positive and
/// conserves mass to the solver tolerance. It is solved in `f64` (see `sparse`) until the residual norm
/// falls below `tol` times the right-hand-side norm (or `max_iters` iterations). `dst` holds the initial
/// guess (usually `src`).
#[cfg(feature = "std")]
#[allow(clippy::too_many_arguments)]
pub fn solve_scalar_implicit_3d(
    dims: &GridDims3D,
    fluid_frac: &[f32],
    flux: &FaceFluxes,
    diffusivity: &[f32],
    out_q: &[f32],
    src: &[f32],
    source_rate: &[f32],
    dt: f32,
    max_iters: usize,
    tol: f32,
    dst: &mut [f32],
) -> SolveStats {
    use std::vec;
    use std::vec::Vec;

    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    let nz = dims.nz as usize;
    let n = dims.len();
    let cell_vol = (dims.dx * dims.dx * dims.dx) as f64;
    let dt = dt as f64;

    // Assemble the 7-point matrix once: diag[i], and (neighbour, -coeff) entries.
    let mut diag = vec![1.0_f64; n];
    let mut off_idx: Vec<[u32; MAX_OFFDIAG]> = vec![[u32::MAX; MAX_OFFDIAG]; n];
    let mut off_val: Vec<[f64; MAX_OFFDIAG]> = vec![[0.0; MAX_OFFDIAG]; n];
    let mut rhs = vec![0.0_f64; n];
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let i = idx_3d(ix, iy, iz, nx, ny);
                let ff = fluid_frac[i];
                if ff <= MIN_FLUID_FRAC {
                    // Closed cell: identity row with zero rhs (keeps it out of the residual norm);
                    // its value is restored from `src` after the solve.
                    continue;
                }
                let vol = ff as f64 * cell_vol;
                let mut d = vol / dt + out_q[i] as f64;
                let mut k = 0;
                for_each_face(
                    ix,
                    iy,
                    iz,
                    dims,
                    fluid_frac,
                    flux,
                    diffusivity,
                    |nb, q, g| {
                        d += q.max(0.0) + g;
                        off_idx[i][k] = nb as u32;
                        off_val[i][k] = (-q).max(0.0) + g;
                        k += 1;
                    },
                );
                diag[i] = d;
                rhs[i] = vol * (src[i] as f64 / dt + source_rate[i] as f64);
            }
        }
    }

    let mut x: Vec<f64> = (0..n)
        .map(|i| {
            if fluid_frac[i] > MIN_FLUID_FRAC {
                dst[i] as f64
            } else {
                0.0
            }
        })
        .collect();
    let system = SparseSystem {
        diag: &diag,
        off_idx: &off_idx,
        off_val: &off_val,
        blocks: &grid_blocks(dims),
        rhs: &rhs,
        x: &mut x,
    };
    let stats = solve_sparse_m_matrix(system, max_iters, tol as f64);
    for i in 0..n {
        dst[i] = if fluid_frac[i] > MIN_FLUID_FRAC {
            x[i] as f32
        } else {
            src[i]
        };
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed 4x3x2 box with a divergence-free recirculating loop in the x-y plane.
    fn loop_case() -> (GridDims3D, std::vec::Vec<f32>, [std::vec::Vec<f64>; 3]) {
        let dims = GridDims3D::new(4, 3, 2, 0.02, [0.0; 3]);
        let n = dims.len();
        let ff = std::vec![1.0_f32; n];
        let mut fx = std::vec![0.0_f64; n];
        let mut fy = std::vec![0.0_f64; n];
        let fz = std::vec![0.0_f64; n];
        let q = 2.0e-5;
        for iz in 0..2 {
            // bottom row flows +x, top row flows -x, ends connect vertically
            for ix in 0..3 {
                fx[dims.idx(ix, 0, iz)] = q;
                fx[dims.idx(ix, 2, iz)] = -q;
            }
            fy[dims.idx(3, 0, iz)] = q;
            fy[dims.idx(3, 1, iz)] = q;
            fy[dims.idx(0, 0, iz)] = -q;
            fy[dims.idx(0, 1, iz)] = -q;
        }
        (dims, ff, [fx, fy, fz])
    }

    #[test]
    fn implicit_solver_preserves_uniform_field_and_mass() {
        let (dims, ff, [fx, fy, fz]) = loop_case();
        let n = dims.len();
        let flux = FaceFluxes {
            x: &fx,
            y: &fy,
            z: &fz,
        };
        let diff = std::vec![1e-6_f32; n];
        let zero = std::vec![0.0_f32; n];

        let src = std::vec![1.0_f32; n];
        let mut dst = src.clone();
        solve_scalar_implicit_3d(
            &dims, &ff, &flux, &diff, &zero, &src, &zero, 10_800.0, 500, 1e-10, &mut dst,
        );
        for v in &dst {
            assert!(
                (v - 1.0).abs() < 1e-5,
                "uniform field must stay uniform, got {v}"
            );
        }

        let mut blob = std::vec![0.0_f32; n];
        blob[0] = 8.0;
        let mut out = blob.clone();
        solve_scalar_implicit_3d(
            &dims, &ff, &flux, &diff, &zero, &blob, &zero, 600.0, 2000, 1e-10, &mut out,
        );
        let m0: f32 = blob.iter().sum();
        let m1: f32 = out.iter().sum();
        assert!((m1 - m0).abs() / m0 < 1e-5, "mass {m0} -> {m1}");
        assert!(out.iter().all(|&v| v >= 0.0));
    }

    #[test]
    fn explicit_step_preserves_uniform_field() {
        let (dims, ff, [fx, fy, fz]) = loop_case();
        let n = dims.len();
        let flux = FaceFluxes {
            x: &fx,
            y: &fy,
            z: &fz,
        };
        let diff = std::vec![1e-6_f32; n];
        let zero = std::vec![0.0_f32; n];
        let src = std::vec![3.0_f32; n];
        let dt = compute_stable_scalar_dt(&dims, &ff, &flux, &diff, 600.0);
        for iz in 0..2 {
            for iy in 0..3 {
                for ix in 0..4 {
                    let v = step_scalar_cell_3d(
                        ix, iy, iz, &dims, &ff, &flux, &diff, &zero, &src, &zero, dt,
                    );
                    assert!((v - 3.0).abs() < 1e-5);
                }
            }
        }
    }
}
