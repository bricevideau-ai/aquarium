//! Pure D3Q19 Regularized Lattice Boltzmann + Smagorinsky LES compute kernels.
//!
//! Layout:
//! - Population arrays `f_curr` / `f_next` go row by row along `x`: for each row all cells of
//!   population 0, then all of population 1, and so on (see `population`), so that several cells
//!   are worked on at once. Rows follow in the order of `idx_3d(ix, iy, iz, nx, ny)`.
//! - `lbm_step_cell` is the scheme written out for one cell. `lbm_step_row` does the same sums for
//!   a row and is what the solver runs; a test holds the two together to the last bit.
//! - Uses Regularized collision (Latt & Chopard) + analytical Smagorinsky LES eddy
//!   viscosity computed directly from the non-equilibrium stress tensor `Pi^(1)`,
//!   keeping the solver stable from gentle Jaubert nano flows (`50-450 L/h`) up to
//!   turbulent wavemaker breakdown tests (`2500+ L/h`).

use crate::grid::{idx_3d, CellKind, GridDims3D};
use crate::wide::Wide;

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

/// Place of population `q` of cell `idx` in the population arrays, for rows of `nx` cells.
#[inline]
pub fn population(idx: usize, q: usize, nx: usize) -> usize {
    let along = idx % nx;
    (idx - along) * Q + q * nx + along
}

/// Initialize a single cell `idx` to quiescent equilibrium (`rho = 1, u = 0`).
#[inline]
pub fn lbm_init_cell(idx: usize, nx: usize, f: &mut [f32]) {
    for (q, w) in W.into_iter().enumerate() {
        f[population(idx, q, nx)] = w;
    }
}

/// Pure single-cell D3Q19 pull-stream + Regularized Smagorinsky LES collision kernel.
///
/// Using a pull scheme (reading incoming populations from neighbors in `f_curr` and
/// writing post-collision populations to `f_next`) guarantees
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
                f_curr[population(idx, OPP[q], nx)]
            } else {
                f_curr[population(n_idx, q, nx)]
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
                f_in[q] = f_curr[population(idx, OPP[q], nx)];
            } else {
                f_in[q] = f_curr[population(r_idx, rq, nx)];
            }
        } else if sx < 0 || sx >= nx as i32 || sy < 0 || sz < 0 || sz >= nz as i32 {
            // Tank wall bounce-back
            f_in[q] = f_curr[population(idx, OPP[q], nx)];
        } else {
            let n_idx = idx_3d(sx as usize, sy as usize, sz as usize, nx, ny);
            if CellKind::from_u8(cell_kind[n_idx]) == CellKind::SolidRockOrGlass {
                f_in[q] = f_curr[population(idx, OPP[q], nx)];
            } else {
                f_in[q] = f_curr[population(n_idx, q, nx)];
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

/// What the water of an LBM run flows through, cell by cell.
#[derive(Clone, Copy)]
pub struct LbmCells<'a> {
    pub kind: &'a [u8],
    pub brinkman_drag: &'a [f32],
    /// See `lbm_step_cell`.
    pub canopy: &'a [[f32; 4]],
    /// Body force along x, y and z.
    pub force: [&'a [f32]; 3],
}

/// The cells of one row after a step.
pub struct LbmRow<'a> {
    /// All cells of population 0, then of population 1, and so on.
    pub f: &'a mut [f32],
    pub rho: &'a mut [f32],
    pub u: [&'a mut [f32]; 3],
    pub nu_turb: &'a mut [f32],
}

/// Cells of a row worked on at once.
const LANES: usize = 8;
type Cells = Wide<f32, LANES>;

/// Room `lbm_step_row` needs for rows of `nx` cells.
pub const fn row_scratch(nx: usize) -> usize {
    Q * nx.div_ceil(LANES) * LANES
}

/// `c_q . v`, which only adds and subtracts: the lattice speeds are 0, 1 and -1.
#[inline(always)]
fn along(q: usize, v: &[Cells; 3]) -> Cells {
    let mut sum = Cells::all(0.0);
    for (c, v) in [CX[q], CY[q], CZ[q]].into_iter().zip(v) {
        match c {
            1 => sum = sum + *v,
            -1 => sum = sum - *v,
            _ => {}
        }
    }
    sum
}

/// Populations that stream into the cells of row `(iy, iz)`, `stride` apart from one population to the
/// next: from the cell each comes from, or bounced back by rock and walls, or reflected by the surface.
#[inline(always)]
fn stream_row(
    [iy, iz]: [usize; 2],
    dims: &GridDims3D,
    kind: &[u8],
    f_curr: &[f32],
    f_in: &mut [f32],
    stride: usize,
) {
    const SOLID: u8 = CellKind::SolidRockOrGlass as u8;
    let (nx, ny, nz) = (dims.nx as usize, dims.ny as usize, dims.nz as usize);
    let row_of = |q: usize, y: usize, z: usize| {
        let at = population(idx_3d(0, y, z, nx, ny), q, nx);
        &f_curr[at..at + nx]
    };
    let kind_of = |y: usize, z: usize| {
        let at = idx_3d(0, y, z, nx, ny);
        &kind[at..at + nx]
    };
    for q in 0..Q {
        let into = &mut f_in[q * stride..q * stride + nx];
        let back = row_of(OPP[q], iy, iz);
        let (sy, sz) = (iy as i32 - CY[q], iz as i32 - CZ[q]);
        if sy >= ny as i32 {
            // From above the surface: reflected
            let rq = REFL_Y[q];
            let rz = (iz as i32 - CZ[rq]).clamp(0, nz as i32 - 1) as usize;
            let (from, rock) = (row_of(rq, iy, rz), kind_of(iy, rz));
            for ix in 0..nx {
                let rx = (ix as i32 - CX[rq]).clamp(0, nx as i32 - 1) as usize;
                into[ix] = if rock[rx] == SOLID {
                    back[ix]
                } else {
                    from[rx]
                };
            }
            continue;
        }
        if sy < 0 || sz < 0 || sz >= nz as i32 {
            into.copy_from_slice(back);
            continue;
        }
        let (from, rock) = (
            row_of(q, sy as usize, sz as usize),
            kind_of(sy as usize, sz as usize),
        );
        // Cells `to..to + n` get what cells `at..at + n` send; what is left over touches a wall
        let (to, at) = match CX[q] {
            1 => (1, 0),
            -1 => (0, 1),
            _ => (0, 0),
        };
        let n = nx - to.max(at);
        into[0] = back[0];
        into[nx - 1] = back[nx - 1];
        let (into, back) = (&mut into[to..to + n], &back[to..to + n]);
        let (from, rock) = (&from[at..at + n], &rock[at..at + n]);
        for i in 0..n {
            // Chosen by bits rather than by a branch, which the compiler does for many cells at once
            let bounced = u32::from(rock[i] == SOLID).wrapping_neg();
            let bits = (back[i].to_bits() & bounced) | (from[i].to_bits() & !bounced);
            into[i] = f32::from_bits(bits);
        }
    }
}

crate::for_this_processor! {
/// One step of every cell of row `(iy, iz)`: the same as `lbm_step_cell`, several cells at once.
/// `scratch` holds `row_scratch(nx)` numbers.
pub fn lbm_step_row(
    at: [usize; 2],
    params: &LbmParams,
    cells: &LbmCells,
    f_curr: &[f32],
    scratch: &mut [f32],
    out: &mut LbmRow,
) {
    let all = Cells::all;
    let [iy, iz] = at;
    let (nx, ny) = (params.dims.nx as usize, params.dims.ny as usize);
    let first = idx_3d(0, iy, iz, nx, ny);
    let kind = &cells.kind[first..first + nx];
    let stride = scratch.len() / Q;
    stream_row(at, &params.dims, cells.kind, f_curr, scratch, stride);

    for start in (0..nx).step_by(LANES) {
        let n = LANES.min(nx - start);
        let kind = &kind[start..start + n];
        let kind_at = |l: usize| CellKind::from_u8(kind[l]);
        if (0..n).all(|l| kind_at(l) == CellKind::SolidRockOrGlass) {
            for l in 0..n {
                let ix = start + l;
                for q in 0..Q {
                    out.f[q * nx + ix] = W[q];
                }
                out.rho[ix] = 1.0;
                for u in &mut out.u {
                    u[ix] = 0.0;
                }
                out.nu_turb[ix] = 0.0;
            }
            continue;
        }
        // Lanes past the end of the row repeat its last cell
        let load = |row: &[f32]| {
            if n == LANES {
                Cells::load(row)
            } else {
                Wide(core::array::from_fn(|l| row[l.min(n - 1)]))
            }
        };
        let mut f_in = [all(0.0); Q];
        for q in 0..Q {
            f_in[q] = load(&scratch[q * stride + start..]);
        }

        // Density, momentum and force
        let mut rho = all(0.0);
        let mut j = [all(0.0); 3];
        for q in 0..Q {
            rho = rho + f_in[q];
            for (j, c) in j.iter_mut().zip([CX[q], CY[q], CZ[q]]) {
                match c {
                    1 => *j = *j + f_in[q],
                    -1 => *j = *j - f_in[q],
                    _ => {}
                }
            }
        }
        let rho = rho.map(|r| r.clamp(DENSITY_LIMITS[0], DENSITY_LIMITS[1]));
        let inv_rho = all(1.0) / rho;
        let mut force = {
            let [x, y, z] = cells.force;
            let at = first + start;
            [load(&x[at..]), load(&y[at..]), load(&z[at..])]
        };
        let mut u = [all(0.0); 3];
        for a in 0..3 {
            u[a] = (j[a] + all(0.5) * force[a]) * inv_rho;
        }

        // Sand, branches and the surface, for the few cells that have them
        for l in 0..n {
            let idx = first + start + l;
            if kind_at(l) == CellKind::PorousSand {
                let damp = 1.0 / (1.0 + cells.brinkman_drag[idx].clamp(0.0, MAX_SAND_DRAG));
                for (force, u) in force.iter_mut().zip(&mut u) {
                    force.0[l] -= rho.0[l] * (1.0 - damp) * u.0[l];
                    u.0[l] *= damp;
                }
            }
            if let Some(&[bx, by, bz, creep]) =
                cells.canopy.get(idx).filter(|c| c[0] + c[1] + c[2] > 0.0)
            {
                let (rho, inv_rho) = (rho.0[l], inv_rho.0[l]);
                let m: [f32; 3] =
                    core::array::from_fn(|a| (j[a].0[l] + force[a].0[l]) * inv_rho);
                let speed = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                for (a, b) in [bx, by, bz].into_iter().enumerate() {
                    let q = 1.0 + b * creep;
                    let w = m[a] * (2.0 / (q + (q * q + 4.0 * b * speed).sqrt()));
                    force[a].0[l] = rho * w - j[a].0[l];
                    u[a].0[l] = 0.5 * (j[a].0[l] * inv_rho + w);
                }
            }
            if kind_at(l) == CellKind::TopFreeSlip {
                u[1].0[l] = 0.0;
                force[1].0[l] = 0.0;
            }
        }
        let squared = |u: &[Cells; 3]| u[0] * u[0] + u[1] * u[1] + u[2] * u[2];
        let u_mag2 = squared(&u);
        if u_mag2.0.iter().any(|&m| m > MAX_SPEED_SQUARED) {
            let slowed = u_mag2.map(|m| match m > MAX_SPEED_SQUARED {
                true => MAX_SPEED / m.sqrt(),
                false => 1.0,
            });
            u = u.map(|u| u * slowed);
        }

        // Equilibrium, and the stress of what is out of it
        let u2 = squared(&u);
        let mut stress = [all(0.0); 6];
        let mut cu = [all(0.0); Q];
        let mut f_eq = [all(0.0); Q];
        for q in 0..Q {
            cu[q] = along(q, &u);
            f_eq[q] = all(W[q])
                * rho
                * (all(1.0) + all(3.0) * cu[q] + all(4.5) * cu[q] * cu[q] - all(1.5) * u2);
            let off = f_in[q] - f_eq[q];
            let [x, y, z] = [CX[q], CY[q], CZ[q]];
            for (sum, c) in stress.iter_mut().zip([x * x, y * y, z * z, x * y, x * z, y * z]) {
                match c {
                    1 => *sum = *sum + off,
                    -1 => *sum = *sum - off,
                    _ => {}
                }
            }
        }
        let [pxx, pyy, pzz, pxy, pxz, pyz] = stress;
        let pi_norm = (pxx * pxx
            + pyy * pyy
            + pzz * pzz
            + all(2.0) * (pxy * pxy + pxz * pxz + pyz * pyz))
            .map(f32::sqrt);
        let (cs, tau0) = (params.smagorinsky_cs, params.tau0);
        let disc = (all(tau0 * tau0)
            + all(18.0 * core::f32::consts::SQRT_2 * cs * cs) * pi_norm * inv_rho)
            .map(|d| d.max(tau0 * tau0));
        let tau = (all(0.5) * (all(tau0) + disc.map(f32::sqrt))).map(|t| t.max(MIN_TAU));
        let omega = all(1.0) / tau;
        let nu_turb = ((tau - all(tau0)) * all(CS2)).map(|v| v.max(0.0));

        // Regularized collision and force (see `lbm_step_cell`)
        let guo = all(1.0) - all(0.5) * omega;
        let kept = all(1.0) - omega;
        let pushed = force.iter().any(|f| f.0.iter().any(|&f| f != 0.0));
        let uf = u[0] * force[0] + u[1] * force[1] + u[2] * force[2];
        let [on, across] = [1.0 - CS2, 0.0 - CS2]
            .map(|share| [all(share) * pxx, all(share) * pyy, all(share) * pzz]);
        for q in 0..Q {
            let [x, y, z] = [CX[q], CY[q], CZ[q]];
            let part = |a: usize, c: i32| if c == 0 { across[a] } else { on[a] };
            let mut q_dot_pi = part(0, x) + part(1, y) + part(2, z);
            // At most one of the three products of two speeds is not zero
            for (p, c) in [(pxy, x * y), (pxz, x * z), (pyz, y * z)] {
                match c {
                    1 => q_dot_pi = q_dot_pi + all(2.0) * p,
                    -1 => q_dot_pi = q_dot_pi - all(2.0) * p,
                    _ => {}
                }
            }
            let mut f = f_eq[q] + kept * (all(W[q] * 4.5) * q_dot_pi);
            if pushed {
                let cf = along(q, &force);
                f = f + all(W[q])
                    * (all(1.5) * cf + guo * (all(9.0) * cu[q] * cf - all(3.0) * uf));
            }
            let row = &mut out.f[q * nx + start..q * nx + start + n];
            if n == LANES {
                row.copy_from_slice(&f.0);
            } else {
                row.copy_from_slice(&f.0[..n]);
            }
        }
        out.rho[start..start + n].copy_from_slice(&rho.0[..n]);
        for (out, u) in out.u.iter_mut().zip(&u) {
            out[start..start + n].copy_from_slice(&u.0[..n]);
        }
        out.nu_turb[start..start + n].copy_from_slice(&nu_turb.0[..n]);
        for l in (0..n).filter(|&l| kind_at(l) == CellKind::SolidRockOrGlass) {
            let ix = start + l;
            for q in 0..Q {
                out.f[q * nx + ix] = W[q];
            }
            out.rho[ix] = 1.0;
            for u in &mut out.u {
                u[ix] = 0.0;
            }
            out.nu_turb[ix] = 0.0;
        }
    }
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdf_math::{hash_f32, hash_u32};
    use std::{vec, vec::Vec};

    /// Rock, sand, branches, a pump and fast water strewn about: a step by rows gives the same bits
    /// as a step cell by cell, for rows that do and do not fill whole groups of cells.
    #[test]
    fn rows_give_the_same_bits_as_single_cells() {
        for nx in [1usize, 5, 8, 19, 24] {
            let dims = GridDims3D::new(nx as u32, 7, 6, 0.01, [0.0; 3]);
            let n = dims.len();
            let mut seed = 7u32;
            let mut dice = || {
                seed = hash_u32(seed.wrapping_add(0x9e37_79b9));
                hash_f32(seed)
            };
            let kind: Vec<u8> = (0..n)
                .map(|i| match (dice(), i / nx % 7) {
                    (d, _) if d < 0.2 => CellKind::SolidRockOrGlass as u8,
                    (d, 0..=1) if d < 0.8 => CellKind::PorousSand as u8,
                    (_, 6) => CellKind::TopFreeSlip as u8,
                    _ => CellKind::Fluid as u8,
                })
                .collect();
            let drag: Vec<f32> = (0..n).map(|_| dice()).collect();
            let canopy: Vec<[f32; 4]> = (0..n)
                .map(|_| match dice() < 0.3 {
                    true => [dice(), dice(), dice(), 0.01],
                    false => [0.0; 4],
                })
                .collect();
            let force = [(); 3].map(|_| -> Vec<f32> {
                (0..n)
                    .map(|_| {
                        if dice() < 0.2 {
                            0.01 * (dice() - 0.5)
                        } else {
                            0.0
                        }
                    })
                    .collect()
            });
            let params = LbmParams {
                dims,
                tau0: 0.503,
                smagorinsky_cs: 0.14,
                nu_lat0: 0.001,
                _pad: 0.0,
            };
            let mut f = vec![0.0f32; n * Q];
            for i in 0..n {
                let u = [(); 3].map(|_| 0.3 * (dice() - 0.5));
                let rho = 0.9 + 0.2 * dice();
                for q in 0..Q {
                    f[population(i, q, nx)] = feq(q, rho, u[0], u[1], u[2]) * (0.9 + 0.2 * dice());
                }
            }
            let cells = LbmCells {
                kind: &kind,
                brinkman_drag: &drag,
                canopy: &canopy,
                force: [&force[0], &force[1], &force[2]],
            };
            let mut scratch = vec![0.0; row_scratch(nx)];
            for _ in 0..4 {
                let mut next = f.clone();
                for iz in 0..6 {
                    for iy in 0..7 {
                        let (mut rho, mut nu) = (vec![0.0; nx], vec![0.0; nx]);
                        let mut u = [(); 3].map(|_| vec![0.0; nx]);
                        let first = idx_3d(0, iy, iz, nx, 7);
                        lbm_step_row(
                            [iy, iz],
                            &params,
                            &cells,
                            &f,
                            &mut scratch,
                            &mut LbmRow {
                                f: &mut next[first * Q..(first + nx) * Q],
                                rho: &mut rho,
                                u: u.each_mut().map(|u| &mut u[..]),
                                nu_turb: &mut nu,
                            },
                        );
                        for ix in 0..nx {
                            let mut one = [0.0; Q];
                            let [mut r, mut x, mut y, mut z, mut v] = [0.0; 5];
                            lbm_step_cell(
                                ix, iy, iz, &params, &kind, &drag, &canopy, &force[0], &force[1],
                                &force[2], &f, &mut one, &mut r, &mut x, &mut y, &mut z, &mut v,
                            );
                            let here = [rho[ix], u[0][ix], u[1][ix], u[2][ix], nu[ix]];
                            assert_eq!(here, [r, x, y, z, v], "cell {ix} {iy} {iz}");
                            for q in 0..Q {
                                assert_eq!(next[population(first + ix, q, nx)], one[q]);
                            }
                        }
                    }
                }
                f = next;
            }
        }
    }
}
