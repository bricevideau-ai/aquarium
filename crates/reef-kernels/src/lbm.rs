//! Pure D3Q19 Regularized Lattice Boltzmann + Smagorinsky LES compute kernels.
//!
//! Layout:
//! - Population arrays `f_curr` / `f_next` are cell-major: `f[idx * Q + q]` (one cell's 19
//!   populations are contiguous, so each step writes them in place without a transpose)
//!   where `idx = idx_3d(ix, iy, iz, nx, ny)` (`X -> Y -> Z`).
//! - Uses Regularized collision (Latt & Chopard) + analytical Smagorinsky LES eddy
//!   viscosity computed directly from the non-equilibrium stress tensor `Pi^(1)`,
//!   keeping the solver stable from gentle Jaubert nano flows (`50-450 L/h`) up to
//!   turbulent wavemaker breakdown tests (`2500+ L/h`).

use crate::grid::{idx_3d, CellKind, GridDims3D};

pub const Q: usize = 19;
pub const CS2: f32 = 1.0 / 3.0;
pub const INV_CS2: f32 = 3.0;

pub const CX: [i32; Q] = [0, 1, -1, 0, 0, 0, 0, 1, -1, 1, -1, 1, -1, 1, -1, 0, 0, 0, 0];
pub const CY: [i32; Q] = [0, 0, 0, 1, -1, 0, 0, 1, -1, -1, 1, 0, 0, 0, 0, 1, -1, 1, -1];
pub const CZ: [i32; Q] = [0, 0, 0, 0, 0, 1, -1, 0, 0, 0, 0, 1, -1, -1, 1, 1, -1, -1, 1];

const fn to_f32(c: [i32; Q]) -> [f32; Q] {
    let mut out = [0.0; Q];
    let mut q = 0;
    while q < Q {
        out[q] = c[q] as f32;
        q += 1;
    }
    out
}
const CXF: [f32; Q] = to_f32(CX);
const CYF: [f32; Q] = to_f32(CY);
const CZF: [f32; Q] = to_f32(CZ);

pub const W: [f32; Q] = [
    1.0 / 3.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 18.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
];

/// Opposite lattice direction for half-way bounce-back.
pub const OPP: [usize; Q] = [
    0, 2, 1, 4, 3, 6, 5, 8, 7, 10, 9, 12, 11, 14, 13, 16, 15, 18, 17,
];

/// Y-mirror direction for top free-slip water surface reflection (`cy -> -cy`).
pub const REFL_Y: [usize; Q] = [
    0, 1, 2, 4, 3, 5, 6, 9, 10, 7, 8, 11, 12, 13, 14, 18, 17, 16, 15,
];

/// Least relaxation time: at 0.5 the viscosity is zero and the scheme unstable.
pub const MIN_TAU: f32 = 0.5025;
/// Fastest water the scheme is let to carry, in cells per step (the speed of sound is 0.577).
const MAX_SPEED: f32 = 0.2;
const MAX_SPEED_SQUARED: f32 = 0.04;
/// Limits of the density, against start-up shocks, and of the drag of the sand per step.
const DENSITY_LIMITS: [f32; 2] = [0.5, 1.5];
const MAX_SAND_DRAG: f32 = 0.99;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LbmParams {
    pub dims: GridDims3D,
    pub tau0: f32,
    pub smagorinsky_cs: f32,
    pub nu_lat0: f32,
    pub _pad: f32,
}

/// Equilibrium of population `q`: the Maxwell distribution to second order in the speed, whose factors 3,
/// 9/2 and 3/2 are `1/cs^2`, `1/(2 cs^4)` and `1/(2 cs^2)`.
#[inline]
pub fn feq(q: usize, rho: f32, ux: f32, uy: f32, uz: f32) -> f32 {
    let cu = CXF[q] * ux + CYF[q] * uy + CZF[q] * uz;
    let u2 = ux * ux + uy * uy + uz * uz;
    W[q] * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * u2)
}

/// Initialize a single cell `idx` to quiescent equilibrium (`rho = 1, u = 0`).
#[inline]
pub fn lbm_init_cell(idx: usize, f: &mut [f32]) {
    f[idx * Q..(idx + 1) * Q].copy_from_slice(&W);
}

/// Pure single-cell D3Q19 pull-stream + Regularized Smagorinsky LES collision kernel.
///
/// Using a pull scheme (reading incoming populations from neighbors in `f_curr` and
/// writing post-collision populations to `f_next[idx * Q + q]`) guarantees
/// race-free parallel execution across every fluid cell `idx` on CPU or GPU (`claspr`).
///
/// `canopy` holds the drag of thin branches in each cell (empty = none): the water loses
/// `b_k (|u| + creep) u_k` per step along axis `k`, given as `[b_x, b_y, b_z, creep]`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn lbm_step_cell(
    ix: usize,
    iy: usize,
    iz: usize,
    params: &LbmParams,
    cell_kind: &[u8],
    brinkman_drag: &[f32],
    canopy: &[[f32; 4]],
    force_x: &[f32],
    force_y: &[f32],
    force_z: &[f32],
    f_curr: &[f32],
    out_f: &mut [f32; Q],
    out_rho: &mut f32,
    out_ux: &mut f32,
    out_uy: &mut f32,
    out_uz: &mut f32,
    out_nu_turb_lat: &mut f32,
) {
    let nx = params.dims.nx as usize;
    let ny = params.dims.ny as usize;
    let nz = params.dims.nz as usize;
    let idx = idx_3d(ix, iy, iz, nx, ny);
    let kind = CellKind::from_u8(cell_kind[idx]);

    if kind == CellKind::SolidRockOrGlass {
        out_f[..Q].copy_from_slice(&W[..Q]);
        *out_rho = 1.0;
        *out_ux = 0.0;
        *out_uy = 0.0;
        *out_uz = 0.0;
        *out_nu_turb_lat = 0.0;
        return;
    }

    // 1. Pull streaming with half-way bounce-back on solids/walls and free-slip on top lid.
    let mut f_in = [0.0_f32; Q];
    let interior = ix > 0 && iy > 0 && iz > 0 && ix + 1 < nx && iy + 1 < ny && iz + 1 < nz;
    for q in 0..Q {
        if interior {
            let shift =
                CX[q] as isize + nx as isize * (CY[q] as isize + ny as isize * CZ[q] as isize);
            let n_idx = (idx as isize - shift) as usize;
            f_in[q] = if cell_kind[n_idx] == CellKind::SolidRockOrGlass as u8 {
                f_curr[idx * Q + OPP[q]]
            } else {
                f_curr[n_idx * Q + q]
            };
            continue;
        }
        let sx = ix as i32 - CX[q];
        let sy = iy as i32 - CY[q];
        let sz = iz as i32 - CZ[q];

        if sy >= ny as i32 {
            // Pulling from above the free-slip water surface: reflect Y component.
            let rq = REFL_Y[q];
            let rx = (ix as i32 - CX[rq]).clamp(0, nx as i32 - 1) as usize;
            let rz = (iz as i32 - CZ[rq]).clamp(0, nz as i32 - 1) as usize;
            let r_idx = idx_3d(rx, iy, rz, nx, ny);
            if CellKind::from_u8(cell_kind[r_idx]) == CellKind::SolidRockOrGlass {
                f_in[q] = f_curr[idx * Q + OPP[q]];
            } else {
                f_in[q] = f_curr[r_idx * Q + rq];
            }
        } else if sx < 0 || sx >= nx as i32 || sy < 0 || sz < 0 || sz >= nz as i32 {
            // Tank wall bounce-back
            f_in[q] = f_curr[idx * Q + OPP[q]];
        } else {
            let n_idx = idx_3d(sx as usize, sy as usize, sz as usize, nx, ny);
            if CellKind::from_u8(cell_kind[n_idx]) == CellKind::SolidRockOrGlass {
                f_in[q] = f_curr[idx * Q + OPP[q]];
            } else {
                f_in[q] = f_curr[n_idx * Q + q];
            }
        }
    }

    // 2. Macroscopic moments with Guo body force + Brinkman porous sand resistance.
    let mut rho = 0.0_f32;
    let mut jx = 0.0_f32;
    let mut jy = 0.0_f32;
    let mut jz = 0.0_f32;
    for q in 0..Q {
        let fq = f_in[q];
        rho += fq;
        jx += CXF[q] * fq;
        jy += CYF[q] * fq;
        jz += CZF[q] * fq;
    }

    rho = rho.clamp(DENSITY_LIMITS[0], DENSITY_LIMITS[1]);
    let inv_rho = 1.0 / rho;

    let mut fx = force_x[idx];
    let mut fy = force_y[idx];
    let mut fz = force_z[idx];

    let mut ux = (jx + 0.5 * fx) * inv_rho;
    let mut uy = (jy + 0.5 * fy) * inv_rho;
    let mut uz = (jz + 0.5 * fz) * inv_rho;

    // Porous Brinkman damping in upper sand interface cells
    if kind == CellKind::PorousSand {
        let drag = brinkman_drag[idx].clamp(0.0, MAX_SAND_DRAG);
        let damp = 1.0 / (1.0 + drag);
        fx -= rho * (1.0 - damp) * ux;
        fy -= rho * (1.0 - damp) * uy;
        fz -= rho * (1.0 - damp) * uz;
        ux *= damp;
        uy *= damp;
        uz *= damp;
    }

    if let Some(&[bx, by, bz, creep]) = canopy.get(idx).filter(|c| c[0] + c[1] + c[2] > 0.0) {
        // Taken at the end of the step, so that any drag is stable
        let m = [
            (jx + fx) * inv_rho,
            (jy + fy) * inv_rho,
            (jz + fz) * inv_rho,
        ];
        let speed = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
        let left = |b: f32| {
            let q = 1.0 + b * creep;
            2.0 / (q + (q * q + 4.0 * b * speed).sqrt())
        };
        let w = [m[0] * left(bx), m[1] * left(by), m[2] * left(bz)];
        fx = rho * w[0] - jx;
        fy = rho * w[1] - jy;
        fz = rho * w[2] - jz;
        ux = 0.5 * (jx * inv_rho + w[0]);
        uy = 0.5 * (jy * inv_rho + w[1]);
        uz = 0.5 * (jz * inv_rho + w[2]);
    }

    // Enforce zero vertical velocity on top free-slip surface
    if kind == CellKind::TopFreeSlip {
        uy = 0.0;
        fy = 0.0;
    }

    // Soft Mach limiter for absolute numerical robustness during startup transients
    let u_mag2 = ux * ux + uy * uy + uz * uz;
    if u_mag2 > MAX_SPEED_SQUARED {
        let scale = MAX_SPEED / u_mag2.sqrt();
        ux *= scale;
        uy *= scale;
        uz *= scale;
    }

    // 3. Non-equilibrium stress tensor Pi^(1) for Regularized LBM + Smagorinsky LES.
    let mut pxx = 0.0_f32;
    let mut pyy = 0.0_f32;
    let mut pzz = 0.0_f32;
    let mut pxy = 0.0_f32;
    let mut pxz = 0.0_f32;
    let mut pyz = 0.0_f32;

    let mut f_eq = [0.0_f32; Q];
    for q in 0..Q {
        let eq = feq(q, rho, ux, uy, uz);
        f_eq[q] = eq;
        let fneq = f_in[q] - eq;
        let cx = CXF[q];
        let cy = CYF[q];
        let cz = CZF[q];
        pxx += cx * cx * fneq;
        pyy += cy * cy * fneq;
        pzz += cz * cz * fneq;
        pxy += cx * cy * fneq;
        pxz += cx * cz * fneq;
        pyz += cy * cz * fneq;
    }

    let pi_norm =
        (pxx * pxx + pyy * pyy + pzz * pzz + 2.0 * (pxy * pxy + pxz * pxz + pyz * pyz)).sqrt();
    let cs = params.smagorinsky_cs;
    let tau0 = params.tau0;
    let disc = (tau0 * tau0 + 18.0 * core::f32::consts::SQRT_2 * cs * cs * pi_norm * inv_rho)
        .max(tau0 * tau0);
    let tau_eff = (0.5 * (tau0 + disc.sqrt())).max(MIN_TAU);
    let omega = 1.0 / tau_eff;
    let nu_turb_lat = ((tau_eff - tau0) * CS2).max(0.0);

    // 4. Regularized collision + Guo forcing source term
    let factor_guo = 1.0 - 0.5 * omega;
    let one_minus_omega = 1.0 - omega;
    let inv_2cs4 = 4.5; // 1 / (2 * cs^4)

    for q in 0..Q {
        let cx = CXF[q];
        let cy = CYF[q];
        let cz = CZF[q];

        // Regularized f_q^(1) = (w_q / 2 cs^4) * Q_q : Pi^(1)
        let q_dot_pi = (cx * cx - CS2) * pxx
            + (cy * cy - CS2) * pyy
            + (cz * cz - CS2) * pzz
            + 2.0 * (cx * cy * pxy + cx * cz * pxz + cy * cz * pyz);
        let f1_reg = W[q] * inv_2cs4 * q_dot_pi;

        // Guo forcing term. The regularized collision keeps only the stress part of f - f_eq, so
        // the -F/2 momentum carried by f - f_eq is dropped: the first-order part of the source
        // must then add exactly F/2 (not (1 - omega/2) F) for the cell to gain F per step.
        let cu = cx * ux + cy * uy + cz * uz;
        let cf = cx * fx + cy * fy + cz * fz;
        let uf = ux * fx + uy * fy + uz * fz;
        let force_term = W[q] * (1.5 * cf + factor_guo * (9.0 * cu * cf - 3.0 * uf));

        out_f[q] = f_eq[q] + one_minus_omega * f1_reg + force_term;
    }

    *out_rho = rho;
    *out_ux = ux;
    *out_uy = uy;
    *out_uz = uz;
    *out_nu_turb_lat = nu_turb_lat;
}
