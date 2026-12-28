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

/// Maximum off-diagonal entries per row accepted by `solve_sparse_m_matrix` (six grid faces
/// plus coupling to another domain, e.g. the sand column under a water cell).
pub const MAX_OFFDIAG: usize = 8;

/// Cells with fluid fraction at or below this value are treated as closed.
pub const MIN_FLUID_FRAC: f32 = 0.01;
/// Cells with more water than this count as open water: in means, at the surface and at the glass.
pub const OPEN_WATER_FRAC: f32 = 0.05;

/// Result of an implicit solve.
#[derive(Clone, Copy, Debug)]
pub struct ImplicitSolveStats {
    /// Krylov iterations used.
    pub sweeps: usize,
    /// Final residual norm relative to the right-hand-side norm.
    pub rel_update: f32,
}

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
/// conserves mass to the solver tolerance. It is solved in `f64` with BiCGSTAB preconditioned by
/// two symmetric Gauss-Seidel sweeps, until the residual norm falls below `tol` times the
/// right-hand-side norm (or `max_iters` iterations). `dst` holds the initial guess (usually `src`).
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
) -> ImplicitSolveStats {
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
    let stats = solve_sparse_m_matrix(
        &diag, &off_idx, &off_val, &rhs, &mut x, max_iters, tol as f64,
    );
    for i in 0..n {
        dst[i] = if fluid_frac[i] > MIN_FLUID_FRAC {
            x[i] as f32
        } else {
            src[i]
        };
    }
    stats
}

/// Incomplete LU factorisation with zero fill-in, ILU(0), of a sparse matrix stored as
/// `A_ii = diag[i]`, `A_ij = -off_val[i][k]` for `j = off_idx[i][k]` (list ends at `u32::MAX`).
/// Used as the preconditioner of `solve_sparse_m_matrix`; for M-matrices it always exists.
#[cfg(feature = "std")]
#[derive(Clone, Debug)]
pub struct Ilu0 {
    /// Per row: column indices sorted ascending (diagonal excluded) and their L or U values.
    cols: std::vec::Vec<[u32; MAX_OFFDIAG]>,
    vals: std::vec::Vec<[f64; MAX_OFFDIAG]>,
    /// Number of entries left of the diagonal in each sorted row.
    n_lower: std::vec::Vec<u8>,
    udiag: std::vec::Vec<f64>,
}

#[cfg(feature = "std")]
impl Ilu0 {
    pub fn new(
        diag: &[f64],
        off_idx: &[[u32; MAX_OFFDIAG]],
        off_val: &[[f64; MAX_OFFDIAG]],
    ) -> Self {
        use std::vec;
        let n = diag.len();
        let mut cols = vec![[u32::MAX; MAX_OFFDIAG]; n];
        let mut vals = vec![[0.0_f64; MAX_OFFDIAG]; n];
        let mut n_lower = vec![0u8; n];
        let mut udiag = diag.to_vec();
        for i in 0..n {
            let mut row: [(u32, f64); MAX_OFFDIAG] = [(u32::MAX, 0.0); MAX_OFFDIAG];
            let mut m = 0;
            for k in 0..MAX_OFFDIAG {
                if off_idx[i][k] == u32::MAX {
                    break;
                }
                row[m] = (off_idx[i][k], -off_val[i][k]);
                m += 1;
            }
            row[..m].sort_unstable_by_key(|e| e.0);
            for (k, e) in row[..m].iter().enumerate() {
                cols[i][k] = e.0;
                vals[i][k] = e.1;
            }
            n_lower[i] = row[..m].iter().filter(|e| (e.0 as usize) < i).count() as u8;
        }
        // IKJ variant: for each row i and each lower entry k (ascending), eliminate with row k
        for i in 0..n {
            for a in 0..n_lower[i] as usize {
                let k = cols[i][a] as usize;
                let l = vals[i][a] / udiag[k];
                vals[i][a] = l;
                // subtract l * U_k,j for j > k present in row i's pattern (or the diagonal)
                for b in n_lower[k] as usize..MAX_OFFDIAG {
                    let j = cols[k][b];
                    if j == u32::MAX {
                        break;
                    }
                    let ukj = vals[k][b];
                    if j as usize == i {
                        udiag[i] -= l * ukj;
                    } else {
                        for c in (a + 1)..MAX_OFFDIAG {
                            if cols[i][c] == u32::MAX {
                                break;
                            }
                            if cols[i][c] == j {
                                vals[i][c] -= l * ukj;
                                break;
                            }
                        }
                    }
                }
            }
        }
        Self {
            cols,
            vals,
            n_lower,
            udiag,
        }
    }

    /// `z = (LU)^-1 r`
    pub fn apply(&self, r: &[f64], z: &mut [f64]) {
        let n = r.len();
        for i in 0..n {
            let mut acc = r[i];
            for a in 0..self.n_lower[i] as usize {
                acc -= self.vals[i][a] * z[self.cols[i][a] as usize];
            }
            z[i] = acc;
        }
        for i in (0..n).rev() {
            let mut acc = z[i];
            for b in self.n_lower[i] as usize..MAX_OFFDIAG {
                let j = self.cols[i][b];
                if j == u32::MAX {
                    break;
                }
                acc -= self.vals[i][b] * z[j as usize];
            }
            z[i] = acc / self.udiag[i];
        }
    }
}

/// How much worse than the best residual the solver lets things get before it starts again.
#[cfg(feature = "std")]
const RESTART_AT: f32 = 100.0;

/// Solve `A x = rhs` for a sparse matrix with at most `MAX_OFFDIAG` off-diagonal entries per row,
/// stored as `A_ii = diag[i]` and `A_ij = -off_val[i][k]` for `j = off_idx[i][k]` (list ends at
/// `u32::MAX`). Intended for upwind / diffusion M-matrices. BiCGSTAB in `f64`, preconditioned by
/// ILU(0) of the same matrix, stopping when `|r| < tol |rhs|`. `x` holds the initial guess.
#[cfg(feature = "std")]
pub fn solve_sparse_m_matrix(
    diag: &[f64],
    off_idx: &[[u32; MAX_OFFDIAG]],
    off_val: &[[f64; MAX_OFFDIAG]],
    rhs: &[f64],
    x: &mut [f64],
    max_iters: usize,
    tol: f64,
) -> ImplicitSolveStats {
    let ilu = Ilu0::new(diag, off_idx, off_val);
    solve_sparse_m_matrix_with(&ilu, diag, off_idx, off_val, rhs, x, max_iters, tol)
}

/// As `solve_sparse_m_matrix`, with a caller-supplied preconditioner (e.g. one ILU(0) shared by
/// several right-hand sides whose matrices differ only slightly).
#[cfg(feature = "std")]
#[allow(clippy::too_many_arguments)]
pub fn solve_sparse_m_matrix_with(
    ilu: &Ilu0,
    diag: &[f64],
    off_idx: &[[u32; MAX_OFFDIAG]],
    off_val: &[[f64; MAX_OFFDIAG]],
    rhs: &[f64],
    x: &mut [f64],
    max_iters: usize,
    tol: f64,
) -> ImplicitSolveStats {
    use std::vec;

    let n = diag.len();
    let apply = |x: &[f64], y: &mut [f64]| {
        for i in 0..n {
            let mut acc = diag[i] * x[i];
            for k in 0..MAX_OFFDIAG {
                let j = off_idx[i][k];
                if j == u32::MAX {
                    break;
                }
                acc -= off_val[i][k] * x[j as usize];
            }
            y[i] = acc;
        }
    };
    let precond = |r: &[f64], z: &mut [f64]| ilu.apply(r, z);

    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let mut r = vec![0.0_f64; n];
    apply(x, &mut r);
    for i in 0..n {
        r[i] = rhs[i] - r[i];
    }
    let b_norm = dot(rhs, rhs).sqrt().max(1e-300);
    let mut r_hat = r.clone();
    let (mut rho, mut alpha, mut omega) = (1.0_f64, 1.0_f64, 1.0_f64);
    let mut v = vec![0.0_f64; n];
    let mut p = vec![0.0_f64; n];
    let mut y = vec![0.0_f64; n];
    let mut z = vec![0.0_f64; n];
    let mut sv = vec![0.0_f64; n];
    let mut t = vec![0.0_f64; n];
    let mut stats = ImplicitSolveStats {
        sweeps: 0,
        rel_update: (dot(&r, &r).sqrt() / b_norm) as f32,
    };
    // The method can break down and run away from a guess that was nearly right, so keep the best
    let (mut best, mut best_x) = (stats.rel_update, x.to_vec());
    for it in 0..max_iters {
        if (stats.rel_update as f64) < tol {
            break;
        }
        let mut rho_new = dot(&r_hat, &r);
        let lost = stats.rel_update.is_nan() || stats.rel_update > RESTART_AT * best;
        if lost
            || omega == 0.0
            || rho_new.abs() <= 1e-12 * dot(&r_hat, &r_hat).sqrt() * dot(&r, &r).sqrt()
        {
            // Start again from the best solution so far
            x.copy_from_slice(&best_x);
            apply(x, &mut r);
            for i in 0..n {
                r[i] = rhs[i] - r[i];
            }
            r_hat.copy_from_slice(&r);
            p.fill(0.0);
            v.fill(0.0);
            (rho, alpha, omega) = (1.0, 1.0, 1.0);
            rho_new = dot(&r_hat, &r);
            if rho_new < 1e-300 {
                stats.rel_update = best;
                break;
            }
        }
        let beta = (rho_new / rho) * (alpha / omega);
        rho = rho_new;
        for i in 0..n {
            p[i] = r[i] + beta * (p[i] - omega * v[i]);
        }
        precond(&p, &mut y);
        apply(&y, &mut v);
        alpha = rho / dot(&r_hat, &v);
        for i in 0..n {
            sv[i] = r[i] - alpha * v[i];
        }
        if dot(&sv, &sv).sqrt() / b_norm < tol {
            for i in 0..n {
                x[i] += alpha * y[i];
            }
            stats.sweeps = it + 1;
            stats.rel_update = (dot(&sv, &sv).sqrt() / b_norm) as f32;
            break;
        }
        precond(&sv, &mut z);
        apply(&z, &mut t);
        let tt = dot(&t, &t);
        omega = if tt > 0.0 { dot(&t, &sv) / tt } else { 0.0 };
        for i in 0..n {
            x[i] += alpha * y[i] + omega * z[i];
            r[i] = sv[i] - omega * t[i];
        }
        stats.sweeps = it + 1;
        stats.rel_update = (dot(&r, &r).sqrt() / b_norm) as f32;
        if stats.rel_update < best {
            best = stats.rel_update;
            best_x.copy_from_slice(x);
        }
    }
    if stats.rel_update.is_nan() || stats.rel_update > best {
        x.copy_from_slice(&best_x);
        stats.rel_update = best;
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

    /// Water going round in rings with hardly any mixing, from guesses that are almost right: the
    /// solver may never hand back something worse than what it was given.
    #[test]
    fn solver_never_runs_away_from_a_good_guess() {
        let n = 600;
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f64 / (1u32 << 24) as f64 - 0.5
        };
        for case in 0..200 {
            let mut idx = std::vec![[u32::MAX; MAX_OFFDIAG]; n];
            let mut val = std::vec![[0.0; MAX_OFFDIAG]; n];
            let mut diag = std::vec![0.0; n];
            for i in 0..n {
                let q = 10f64.powf(3.0 * noise());
                let ring = i / 20 * 20;
                idx[i][0] = (ring + (i - ring + 19) % 20) as u32;
                idx[i][1] = ((i + 20) % n) as u32;
                (val[i][0], val[i][1]) = (1e3 * q, 1e-3 * q);
                diag[i] = 1e-3 + val[i][0] + val[i][1];
            }
            let rhs = std::vec![10.5 * 1e-3; n];
            let wrong = 10f64.powi(-(case % 12));
            let mut x: std::vec::Vec<f64> = (0..n).map(|_| 10.5 + wrong * noise()).collect();
            solve_sparse_m_matrix(&diag, &idx, &val, &rhs, &mut x, 200, 1e-10);
            let off = x.iter().fold(0.0f64, |m, v| m.max((v - 10.5).abs()));
            assert!(
                off <= wrong.max(1e-3),
                "case {case}: off by {off}, was {wrong}"
            );
        }
    }
}
