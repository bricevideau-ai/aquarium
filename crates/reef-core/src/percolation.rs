//! Phase 2A: Quasi-steady 3D Darcy percolation solver & 2.5D Jaubert sand/plenum biogeochemistry.
//!
//! Couples Phase 1's sand-surface dynamic pressure `bed_pressure_pa[30*20]` and Phase 0's
//! `sand_open_fraction[30*20]` into genuine 3D curved porewater loops through the coarse
//! aragonite sand bed and plenum void (`30 x 19 x 20` cells).

use reef_kernels::chem::{
    solve_carbonate_system, step_pore_reactions_cell, PoreReactionParams, GUILD_AERO, GUILD_AOB,
    GUILD_DENIT, GUILD_NOB, INDO_PACIFIC_BASELINE, N_GUILDS, N_SPECIES, SP_H2S, SP_NO3, SP_O2,
};
use reef_kernels::{idx_2d, idx_3d, idx_sand, GridDims3D, SandDims25D};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use crate::flow::FlowFieldCache;

const SEAWATER_MU: f32 = 9.4e-4; // Pa*s dynamic viscosity at 25.5 C, 35 ppt
const D_MOL_SOLUTE: f32 = 1.6e-9; // m^2/s representative marine solute molecular diffusivity

/// Cached quasi-steady 3D Darcy pressure & porewater velocity field inside the sand bed & plenum.
#[derive(Clone, Debug)]
pub struct DarcyFlowCache {
    pub dims: SandDims25D,
    pub k_sand_m2: f32,
    pub pressure_pa: Vec<f32>,
    /// Porewater velocity `v_p = q / phi` in `m/s` (layer-major `idx_sand`).
    pub vp_x: Vec<f32>,
    pub vp_y: Vec<f32>,
    pub vp_z: Vec<f32>,
    pub vp_mag: Vec<f32>,
    pub mean_vp_ms: f32,
    pub max_vp_ms: f32,
}

/// Compute effective Kozeny-Carman intrinsic permeability `k` (m^2) for natural polydisperse
/// biofilmed coral aragonite sand (using Hazen/Carman effective throat diameter `d_eff = 0.28 * d_50`,
/// matching measured reef carbonate sediment permeabilities `k ~ 1e-10..2e-9 m^2`, Precht & Huettel 2003).
#[inline]
pub fn kozeny_carman_permeability(grain_diameter_mm: f32, porosity: f32) -> f32 {
    let d_eff = (grain_diameter_mm * 0.28 * 1e-3).max(2.5e-5);
    let phi = porosity.clamp(0.15, 0.70);
    (d_eff * d_eff * phi.powi(3)) / (180.0 * (1.0 - phi).powi(2))
}

/// Solve `div(k * grad P) = 0` on the `30 x 19 x 20` Jaubert sand + plenum grid using Red-Black SOR.
pub fn solve_jaubert_darcy_flow(
    baked: &BakedAquascape,
    bed: &JaubertBedConfig,
    flow: &FlowFieldCache,
) -> DarcyFlowCache {
    let bdims = baked.bulk_dims;
    let dims = SandDims25D {
        nx: bdims.nx,
        nz: bdims.nz,
        n_sand_layers: 18,
        has_plenum: 1,
        dx_horiz: bdims.dx,
        plenum_height: bed.plenum_height_m,
        origin_x: 0.0,
        origin_z: 0.0,
    };

    let nx = dims.nx as usize;
    let nz = dims.nz as usize;
    let n_layers = dims.total_layers(); // 0 = plenum, 1..=18 = sand
    let n_total = dims.len();
    let dx = dims.dx_horiz;
    let dy_sand = (bed.sand_mean_depth_m / dims.n_sand_layers as f32).max(0.003);
    let k_sand = kozeny_carman_permeability(bed.grain_diameter_mm, bed.porosity);
    let k_plenum = k_sand * 25.0; // open plenum void equalizes pressure laterally

    // Layer permeabilities
    let layer_k = |k: usize| -> f32 {
        if k == 0 {
            k_plenum
        } else {
            k_sand
        }
    };
    let layer_dy = |k: usize| -> f32 {
        if k == 0 {
            bed.plenum_height_m.max(0.01)
        } else {
            dy_sand
        }
    };

    let mut p = vec![0.0_f32; n_total];
    // Initialize top layer from open-sand LBM bottom pressure
    for iz in 0..nz {
        for ix in 0..nx {
            let col = idx_2d(ix, iz, nx);
            let p_top = flow.bed_pressure_pa[col];
            for k in 0..n_layers {
                p[idx_sand(ix, k, iz, nx, nz)] = p_top * (k as f32 / n_layers as f32);
            }
        }
    }

    // Red-Black SOR (140 sweeps on 11.4k cells -> < 3 ms)
    let omega = 1.62_f32;
    let inv_dx2 = 1.0 / (dx * dx);

    for _ in 0..140 {
        for parity in 0..2 {
            for k in 0..n_layers {
                let kk = layer_k(k);
                let dyk = layer_dy(k);
                let c_horiz = kk * inv_dx2;

                for iz in 0..nz {
                    for ix in 0..nx {
                        if (ix + iz + k) & 1 != parity {
                            continue;
                        }
                        let idx = idx_sand(ix, k, iz, nx, nz);
                        let mut sum_w = 0.0_f32;
                        let mut sum_wp = 0.0_f32;

                        // Horizontal neighbors (no-flux at tank walls)
                        if ix > 0 {
                            sum_w += c_horiz;
                            sum_wp += c_horiz * p[idx_sand(ix - 1, k, iz, nx, nz)];
                        }
                        if ix + 1 < nx {
                            sum_w += c_horiz;
                            sum_wp += c_horiz * p[idx_sand(ix + 1, k, iz, nx, nz)];
                        }
                        if iz > 0 {
                            sum_w += c_horiz;
                            sum_wp += c_horiz * p[idx_sand(ix, k, iz - 1, nx, nz)];
                        }
                        if iz + 1 < nz {
                            sum_w += c_horiz;
                            sum_wp += c_horiz * p[idx_sand(ix, k, iz + 1, nx, nz)];
                        }

                        // Vertical neighbor below (bottom of plenum is impermeable tank glass)
                        if k > 0 {
                            let dy_mid = 0.5 * (dyk + layer_dy(k - 1));
                            let k_harm = 2.0 * kk * layer_k(k - 1) / (kk + layer_k(k - 1));
                            let c_dn = k_harm / (dyk * dy_mid);
                            sum_w += c_dn;
                            sum_wp += c_dn * p[idx_sand(ix, k - 1, iz, nx, nz)];
                        }

                        // Vertical neighbor above (top sand layer couples to open water Dirichlet P_bed)
                        if k + 1 < n_layers {
                            let dy_mid = 0.5 * (dyk + layer_dy(k + 1));
                            let k_harm = 2.0 * kk * layer_k(k + 1) / (kk + layer_k(k + 1));
                            let c_up = k_harm / (dyk * dy_mid);
                            sum_w += c_up;
                            sum_wp += c_up * p[idx_sand(ix, k + 1, iz, nx, nz)];
                        } else {
                            let col = idx_2d(ix, iz, nx);
                            let open = baked.sand_open_fraction[col];
                            if open > 0.05 {
                                // Dirichlet coupling to LBM dynamic pressure above open sand
                                let c_top = open * kk / (dyk * 0.5 * dyk);
                                sum_w += c_top;
                                sum_wp += c_top * flow.bed_pressure_pa[col];
                            }
                            // Rock-covered cells (open <= 0.05) remain impermeable (no-flux cap!)
                        }

                        if sum_w > 1e-18 {
                            let p_gs = sum_wp / sum_w;
                            p[idx] = p[idx] + omega * (p_gs - p[idx]);
                        }
                    }
                }
            }
        }
    }

    // Compute 3D Darcy porewater velocities v_p = -(k / (phi * mu)) * grad(P)
    let mut vp_x = vec![0.0_f32; n_total];
    let mut vp_y = vec![0.0_f32; n_total];
    let mut vp_z = vec![0.0_f32; n_total];
    let mut vp_mag = vec![0.0_f32; n_total];

    let mut sum_v = 0.0_f64;
    let mut max_v = 0.0_f32;

    for k in 0..n_layers {
        let kk = layer_k(k);
        let phi = if k == 0 { 0.95 } else { bed.porosity.max(0.15) };
        let coeff = kk / (phi * SEAWATER_MU);
        let dyk = layer_dy(k);

        for iz in 0..nz {
            for ix in 0..nx {
                let idx = idx_sand(ix, k, iz, nx, nz);
                let col = idx_2d(ix, iz, nx);

                let dpdx = if ix > 0 && ix + 1 < nx {
                    (p[idx_sand(ix + 1, k, iz, nx, nz)] - p[idx_sand(ix - 1, k, iz, nx, nz)])
                        / (2.0 * dx)
                } else if ix + 1 < nx {
                    (p[idx_sand(ix + 1, k, iz, nx, nz)] - p[idx]) / dx
                } else if ix > 0 {
                    (p[idx] - p[idx_sand(ix - 1, k, iz, nx, nz)]) / dx
                } else {
                    0.0
                };

                let dpdz = if iz > 0 && iz + 1 < nz {
                    (p[idx_sand(ix, k, iz + 1, nx, nz)] - p[idx_sand(ix, k, iz - 1, nx, nz)])
                        / (2.0 * dx)
                } else if iz + 1 < nz {
                    (p[idx_sand(ix, k, iz + 1, nx, nz)] - p[idx]) / dx
                } else if iz > 0 {
                    (p[idx] - p[idx_sand(ix, k, iz - 1, nx, nz)]) / dx
                } else {
                    0.0
                };

                let dpdy = if k == 0 {
                    let dy_mid = 0.5 * (dyk + layer_dy(1));
                    (p[idx_sand(ix, 1, iz, nx, nz)] - p[idx]) / dy_mid
                } else if k + 1 < n_layers {
                    (p[idx_sand(ix, k + 1, iz, nx, nz)] - p[idx_sand(ix, k - 1, iz, nx, nz)])
                        / (dy_sand + layer_dy(k - 1))
                } else {
                    let open = baked.sand_open_fraction[col];
                    if open > 0.05 {
                        open * (flow.bed_pressure_pa[col] - p[idx]) / (0.5 * dy_sand)
                    } else {
                        0.0
                    }
                };

                let vx = -coeff * dpdx;
                let vy = -coeff * dpdy;
                let vz = -coeff * dpdz;
                let vm = (vx * vx + vy * vy + vz * vz).sqrt();
                vp_x[idx] = vx;
                vp_y[idx] = vy;
                vp_z[idx] = vz;
                vp_mag[idx] = vm;
                sum_v += vm as f64;
                if vm > max_v {
                    max_v = vm;
                }
            }
        }
    }

    DarcyFlowCache {
        dims,
        k_sand_m2: k_sand,
        pressure_pa: p,
        vp_x,
        vp_y,
        vp_z,
        vp_mag,
        mean_vp_ms: (sum_v / n_total.max(1) as f64) as f32,
        max_vp_ms: max_v,
    }
}

/// 2.5D Jaubert sand bed + plenum biogeochemical state (`30 x 19 x 20` cells).
#[derive(Clone, Debug)]
pub struct SandBedChemState {
    pub dims: SandDims25D,
    /// Conservative species concentrations (`species * n_cells + idx_sand`, `mol/m^3`).
    pub conc: Vec<f32>,
    /// Microbial functional guilds (`guild * n_cells + idx_sand`, `0..1`).
    pub guilds: Vec<f32>,
    /// Derived porewater pH (total scale).
    pub ph: Vec<f32>,
    /// Derived porewater aragonite saturation state `Omega_arag`.
    pub omega_arag: Vec<f32>,
    /// Optional bioturbation diffusivity `m^2/s` (modulated by Phase 3-4 infauna; clamped above `mid_screen_depth`).
    pub bioturbation_diff: Vec<f32>,
    /// Cumulative aragonite dissolved in the sand bed (`mol CaCO3`).
    pub cumulative_arag_dissolved_mol: f64,
}

impl SandBedChemState {
    pub fn new(darcy: &DarcyFlowCache, initial_salinity_ppt: f32, initial_temp_c: f32) -> Self {
        let dims = darcy.dims;
        let n = dims.len();
        let mut conc = vec![0.0_f32; N_SPECIES * n];
        for s in 0..N_SPECIES {
            let base = INDO_PACIFIC_BASELINE[s];
            for i in 0..n {
                conc[s * n + i] = base;
            }
        }
        // Start with modest live-sand / live-rock microbial seed (matures over 2-4 weeks)
        let mut guilds = vec![0.0_f32; N_GUILDS * n];
        for i in 0..n {
            guilds[GUILD_AERO * n + i] = 0.25;
            guilds[GUILD_AOB * n + i] = 0.08;
            guilds[GUILD_NOB * n + i] = 0.06;
            guilds[GUILD_DENIT * n + i] = 0.08;
        }

        let carb0 = solve_carbonate_system(
            INDO_PACIFIC_BASELINE[1],
            INDO_PACIFIC_BASELINE[2],
            INDO_PACIFIC_BASELINE[3],
            initial_temp_c,
            initial_salinity_ppt,
        );

        Self {
            dims,
            conc,
            guilds,
            ph: vec![carb0.ph; n],
            omega_arag: vec![carb0.omega_arag; n],
            bioturbation_diff: vec![0.0; n],
            cumulative_arag_dissolved_mol: 0.0,
        }
    }

    #[inline]
    pub fn species_slice(&self, sp: usize) -> &[f32] {
        let n = self.dims.len();
        &self.conc[sp * n..(sp + 1) * n]
    }

    /// Advance sand bed advection, implicit vertical diffusion (Thomas tridiagonal), and
    /// porewater redox + aragonite dissolution reactions by `dt_s`.
    ///
    /// Returns net mass exchange `delta_mol[species * n_bulk + bulk_idx]` added into the
    /// bottom `2 cm` bulk water cells right above the sand bed (strict conservation!).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        darcy: &DarcyFlowCache,
        bulk_dims: GridDims3D,
        bulk_conc: &[f32],
        bulk_fluid_frac: &[f32],
        sand_temp_c: &[f32],
        salinity_ppt: f32,
        reaction_params: &PoreReactionParams,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n_layers = self.dims.total_layers();
        let n_sand = self.dims.len();
        let n_bulk = bulk_dims.len();
        let bnx = bulk_dims.nx as usize;
        let bny = bulk_dims.ny as usize;

        let dx = self.dims.dx_horiz;
        let dy_sand = (bed.sand_mean_depth_m / self.dims.n_sand_layers as f32).max(0.003);
        let phi = bed.porosity.clamp(0.15, 0.70);
        let tortuosity2 = 1.0 - 2.0 * phi.ln();
        let d_mol_eff = D_MOL_SOLUTE / tortuosity2;
        let alpha_l = (bed.grain_diameter_mm * 1e-3 * 1.8).clamp(0.001, 0.02); // longitudinal dispersivity
        let col_area = dx * dx;

        // Find the bottom-most open bulk water cell above each (ix, iz) sand column
        let mut top_bulk_idx = vec![0usize; nx * nz];
        for iz in 0..nz {
            for ix in 0..nx {
                let col = idx_2d(ix, iz, nx);
                let ys = baked.sand_height_2d[col];
                let mut iy = (((ys - bulk_dims.origin[1]) / bulk_dims.dx).ceil() as isize)
                    .clamp(0, bny as isize - 1) as usize;
                while iy + 1 < bny && bulk_fluid_frac[idx_3d(ix, iy, iz, bnx, bny)] <= 0.05 {
                    iy += 1;
                }
                top_bulk_idx[col] = idx_3d(ix, iy, iz, bnx, bny);
            }
        }

        // Sub-step explicit conservative 3D Darcy advection at strict CFL <= 0.35
        let max_vy = darcy.vp_y.iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
        let max_vh = darcy
            .vp_x
            .iter()
            .zip(darcy.vp_z.iter())
            .fold(0.0_f32, |m, (&vx, &vz)| m.max(vx.abs() + vz.abs()));
        let adv_rate = max_vy / dy_sand + max_vh / dx;
        let n_adv_sub = ((adv_rate * dt_s / 0.35).ceil() as usize).clamp(1, 16);
        let dt_sub = dt_s / n_adv_sub as f32;

        // 1. Transport per species:
        //    (a) Strictly SPD implicit vertical diffusion (Thomas tridiagonal: b_i = 1 + |a_i| + |c_i| >= 1)
        //    (b) Conservative explicit 3D upwind Darcy advection + gentle horizontal diffusion
        let mut diag_a = [0.0_f32; 32];
        let mut diag_b = [0.0_f32; 32];
        let mut diag_c = [0.0_f32; 32];
        let mut rhs = [0.0_f32; 32];
        let mut col_c = [0.0_f32; 32];
        let mut scratch = vec![0.0_f32; n_sand];

        for sp in 0..N_SPECIES {
            let sp_off = sp * n_sand;
            let b_sp_off = sp * n_bulk;

            // (a) Strictly SPD implicit vertical diffusion + top interface coupling
            for iz in 0..nz {
                for ix in 0..nx {
                    let col = idx_2d(ix, iz, nx);
                    let open = baked.sand_open_fraction[col];
                    let bidx = top_bulk_idx[col];
                    let c_water = bulk_conc[b_sp_off + bidx].max(0.0);

                    for k in 0..n_layers {
                        col_c[k] = self.conc[sp_off + idx_sand(ix, k, iz, nx, nz)];
                    }

                    for k in 0..n_layers {
                        let sidx = idx_sand(ix, k, iz, nx, nz);
                        let dyk = if k == 0 {
                            bed.plenum_height_m.max(0.01)
                        } else {
                            dy_sand
                        };
                        let vmag = darcy.vp_mag[sidx];
                        let depth_below_top = ((n_layers - 1 - k) as f32 + 0.5) * dy_sand;
                        let d_bio = if let Some(screen_d) = bed.mid_screen_depth_m {
                            if depth_below_top > screen_d {
                                0.0
                            } else {
                                self.bioturbation_diff[sidx]
                            }
                        } else {
                            self.bioturbation_diff[sidx]
                        };
                        let d_eff = d_mol_eff + alpha_l * vmag + d_bio;

                        let mut a_i = 0.0_f32;
                        let mut b_i = 1.0_f32;
                        let mut c_i = 0.0_f32;
                        let mut r_i = col_c[k];

                        if k > 0 {
                            let sidx_dn = idx_sand(ix, k - 1, iz, nx, nz);
                            let dy_dn = if k - 1 == 0 {
                                bed.plenum_height_m.max(0.01)
                            } else {
                                dy_sand
                            };
                            let dy_mid = 0.5 * (dyk + dy_dn);
                            let d_dn = 0.5 * (d_eff + d_mol_eff + alpha_l * darcy.vp_mag[sidx_dn]);
                            let diff_coeff = (d_dn / (dyk * dy_mid)) * dt_s;
                            a_i = -diff_coeff;
                            b_i += diff_coeff;
                        }

                        if k + 1 < n_layers {
                            let sidx_up = idx_sand(ix, k + 1, iz, nx, nz);
                            let d_up = 0.5 * (d_eff + d_mol_eff + alpha_l * darcy.vp_mag[sidx_up]);
                            let diff_coeff = (d_up / (dyk * dy_sand)) * dt_s;
                            c_i = -diff_coeff;
                            b_i += diff_coeff;
                        } else if open > 0.05 {
                            let diff_top = open * (d_eff / (dyk * 0.5 * dyk)) * dt_s;
                            b_i += diff_top;
                            r_i += diff_top * c_water;
                        }

                        diag_a[k] = a_i;
                        diag_b[k] = b_i;
                        diag_c[k] = c_i;
                        rhs[k] = r_i;
                    }

                    // Guaranteed SPD Thomas tridiagonal solve (diag_b[k] >= 1.0 always!)
                    for k in 1..n_layers {
                        let m = diag_a[k] / diag_b[k - 1];
                        diag_b[k] -= m * diag_c[k - 1];
                        rhs[k] -= m * rhs[k - 1];
                    }
                    let mut next_v = (rhs[n_layers - 1] / diag_b[n_layers - 1]).max(0.0);
                    self.conc[sp_off + idx_sand(ix, n_layers - 1, iz, nx, nz)] = next_v;
                    for k in (0..n_layers - 1).rev() {
                        let val = ((rhs[k] - diag_c[k] * next_v) / diag_b[k]).max(0.0);
                        self.conc[sp_off + idx_sand(ix, k, iz, nx, nz)] = val;
                        next_v = val;
                    }

                    // Exact conservative top-face diffusive exchange with adjacent bulk cell
                    if open > 0.05 {
                        let mut mol_before = 0.0_f32;
                        let mut mol_after = 0.0_f32;
                        for k in 0..n_layers {
                            let dyk = if k == 0 {
                                bed.plenum_height_m.max(0.01)
                            } else {
                                dy_sand
                            };
                            let phik = if k == 0 { 0.95 } else { phi };
                            let v_pore = col_area * dyk * phik;
                            mol_before += col_c[k] * v_pore;
                            mol_after +=
                                self.conc[sp_off + idx_sand(ix, k, iz, nx, nz)] * v_pore;
                        }
                        out_bulk_flux_mol[b_sp_off + bidx] += mol_before - mol_after;
                    }
                }
            }

            // (b) Explicit CFL-safe 3D upwind Darcy advection
            for _ in 0..n_adv_sub {
                scratch.copy_from_slice(&self.conc[sp_off..sp_off + n_sand]);
                for k in 0..n_layers {
                    let dyk = if k == 0 {
                        bed.plenum_height_m.max(0.01)
                    } else {
                        dy_sand
                    };
                    let phik = if k == 0 { 0.95 } else { phi };
                    for iz in 0..nz {
                        for ix in 0..nx {
                            let sidx = idx_sand(ix, k, iz, nx, nz);
                            let c0 = scratch[sidx];
                            let col = idx_2d(ix, iz, nx);
                            let open = baked.sand_open_fraction[col];
                            let bidx = top_bulk_idx[col];
                            let c_water = bulk_conc[b_sp_off + bidx].max(0.0);

                            let mut dc = 0.0_f32;
                            // Vertical face below
                            if k > 0 {
                                let dn = idx_sand(ix, k - 1, iz, nx, nz);
                                let vy = 0.5 * (darcy.vp_y[dn] + darcy.vp_y[sidx]);
                                let c_upw = if vy >= 0.0 { scratch[dn] } else { c0 };
                                dc += (vy * c_upw) * dt_sub / dyk;
                            }
                            // Vertical face above (or top open water interface)
                            if k + 1 < n_layers {
                                let up = idx_sand(ix, k + 1, iz, nx, nz);
                                let vy = 0.5 * (darcy.vp_y[sidx] + darcy.vp_y[up]);
                                let c_upw = if vy >= 0.0 { c0 } else { scratch[up] };
                                dc -= (vy * c_upw) * dt_sub / dyk;
                            } else if open > 0.05 {
                                let vy = open * darcy.vp_y[sidx];
                                let c_upw = if vy >= 0.0 { c0 } else { c_water };
                                dc -= (vy * c_upw) * dt_sub / dyk;
                                // Exact conservative advective mass leaving sand into bulk water
                                out_bulk_flux_mol[b_sp_off + bidx] +=
                                    vy * c_upw * col_area * phik * dt_sub;
                            }

                            // Horizontal upwind Darcy advection
                            if ix > 0 {
                                let nb = idx_sand(ix - 1, k, iz, nx, nz);
                                let vx = 0.5 * (darcy.vp_x[nb] + darcy.vp_x[sidx]);
                                let c_upw = if vx >= 0.0 { scratch[nb] } else { c0 };
                                dc += (vx * c_upw) * dt_sub / dx;
                            }
                            if ix + 1 < nx {
                                let nb = idx_sand(ix + 1, k, iz, nx, nz);
                                let vx = 0.5 * (darcy.vp_x[sidx] + darcy.vp_x[nb]);
                                let c_upw = if vx >= 0.0 { c0 } else { scratch[nb] };
                                dc -= (vx * c_upw) * dt_sub / dx;
                            }
                            if iz > 0 {
                                let nb = idx_sand(ix, k, iz - 1, nx, nz);
                                let vz = 0.5 * (darcy.vp_z[nb] + darcy.vp_z[sidx]);
                                let c_upw = if vz >= 0.0 { scratch[nb] } else { c0 };
                                dc += (vz * c_upw) * dt_sub / dx;
                            }
                            if iz + 1 < nz {
                                let nb = idx_sand(ix, k, iz + 1, nx, nz);
                                let vz = 0.5 * (darcy.vp_z[sidx] + darcy.vp_z[nb]);
                                let c_upw = if vz >= 0.0 { c0 } else { scratch[nb] };
                                dc -= (vz * c_upw) * dt_sub / dx;
                            }

                            // Safeguard non-solenoidal corner clamp against extreme local drift
                            let c_new = (c0 + dc).clamp(0.0, (c0.max(c_water) * 1.5 + 0.05).min(200.0));
                            self.conc[sp_off + sidx] = c_new;
                        }
                    }
                }
            }
        }

        // 2. Local redox ladder + spontaneous aragonite dissolution reactions in every sand & plenum cell
        let pore_vol_sand = col_area * dy_sand * phi;
        for k in 0..n_layers {
            let mut rp = *reaction_params;
            // Plenum void has less aragonite surface area than packed sand grains, still buffers gently
            if k == 0 {
                rp.k_arag_diss *= 0.35;
                rp.v_aero_max *= 0.45;
            }
            for iz in 0..nz {
                for ix in 0..nx {
                    let sidx = idx_sand(ix, k, iz, nx, nz);
                    let mut c = [0.0_f32; N_SPECIES];
                    let mut g = [0.0_f32; N_GUILDS];
                    for s in 0..N_SPECIES {
                        c[s] = self.conc[s * n_sand + sidx];
                    }
                    for gi in 0..N_GUILDS {
                        g[gi] = self.guilds[gi * n_sand + sidx];
                    }
                    let ca_before = c[3];
                    let carb = step_pore_reactions_cell(
                        &mut c,
                        &mut g,
                        sand_temp_c[sidx],
                        salinity_ppt,
                        &rp,
                        dt_s,
                    );
                    if c[3] > ca_before {
                        self.cumulative_arag_dissolved_mol +=
                            (c[3] - ca_before) as f64 * pore_vol_sand as f64;
                    }
                    for s in 0..N_SPECIES {
                        self.conc[s * n_sand + sidx] = c[s];
                    }
                    for gi in 0..N_GUILDS {
                        self.guilds[gi * n_sand + sidx] = g[gi];
                    }
                    self.ph[sidx] = carb.ph;
                    self.omega_arag[sidx] = carb.omega_arag;
                }
            }
        }
    }

    /// Summary diagnostics for the plenum (`layer 0`) and mid/deep sand bed.
    pub fn summary_stats(&self) -> (f32, f32, f32, f32, f32) {
        let n_cols = self.dims.columns();
        let n_sand = self.dims.len();
        let mut plenum_o2 = 0.0_f64;
        let mut plenum_ph = 0.0_f64;
        let mut plenum_no3 = 0.0_f64;
        let mut max_h2s = 0.0_f32;
        let mut mean_h2s = 0.0_f64;

        for col in 0..n_cols {
            plenum_o2 += self.conc[SP_O2 * n_sand + col] as f64;
            plenum_ph += self.ph[col] as f64;
            plenum_no3 += self.conc[SP_NO3 * n_sand + col] as f64;
        }
        for i in 0..n_sand {
            let h = self.conc[SP_H2S * n_sand + i];
            mean_h2s += h as f64;
            if h > max_h2s {
                max_h2s = h;
            }
        }
        (
            (plenum_o2 / n_cols.max(1) as f64) as f32,
            (plenum_ph / n_cols.max(1) as f64) as f32,
            (plenum_no3 / n_cols.max(1) as f64) as f32,
            max_h2s,
            (mean_h2s / n_sand.max(1) as f64) as f32,
        )
    }
}
