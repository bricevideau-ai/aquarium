//! Phase 2A: Quasi-steady 3D Darcy percolation solver & 2.5D Jaubert sand/plenum biogeochemistry.
//!
//! Couples Phase 1's sand-surface dynamic pressure `bed_pressure_pa[30*20]` and Phase 0's
//! `sand_open_fraction[30*20]` into genuine 3D curved porewater loops through the coarse
//! aragonite sand bed and plenum void (`30 x 19 x 20` cells).

use rayon::prelude::*;
use reef_kernels::chem::{
    solve_carbonate_system, step_pore_reactions_cell, PoreReactionParams, GUILD_AERO, GUILD_AOB,
    GUILD_DENIT, GUILD_NOB, INDO_PACIFIC_BASELINE, MAX_REACTION_SUBSTEP_S, N_GUILDS, N_SPECIES,
    SP_CA, SP_DOC, SP_H2S, SP_NO3, SP_O2,
};
use reef_kernels::{idx_2d, idx_3d, idx_sand, SandDims25D};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use crate::flow::FlowFieldCache;

const SEAWATER_MU: f32 = 9.4e-4; // Pa*s dynamic viscosity at 25.5 C, 35 ppt
/// Porosity of the open plenum void beneath the bottom screen.
const PLENUM_POROSITY: f32 = 0.95;
const D_MOL_SOLUTE: f32 = 1.6e-9; // m^2/s representative marine solute molecular diffusivity

/// Cached quasi-steady 3D Darcy pressure & porewater velocity field inside the sand bed & plenum.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DarcyFlowCache {
    pub dims: SandDims25D,
    pub k_sand_m2: f32,
    pub pressure_pa: Vec<f32>,
    /// Top Dirichlet bed pressure boundary condition (30 x 20, Pa) used during SOR.
    pub top_bed_pressure_pa: Vec<f32>,
    /// Volumetric Darcy discharge (`m^3/s`) through each cell's `+x`, `+z` and upward face
    /// (layer-major `idx_sand`), and out of the top open-sand face into the water (`30 x 20`).
    /// These are exactly divergence-free and drive the conservative porewater transport.
    pub q_x: Vec<f32>,
    pub q_z: Vec<f32>,
    pub q_up: Vec<f32>,
    pub q_top: Vec<f32>,
    /// Max cell divergence of the face discharges relative to the max face discharge.
    pub divergence_rel: f32,
    /// Bulk water cell directly above each sand column (`30 x 20`), where porewater exchanges.
    pub top_bulk_idx: Vec<usize>,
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
    let d_eff = (grain_diameter_mm * 0.20 * 1e-3).max(2.0e-5);
    let phi = porosity.clamp(0.15, 0.70);
    (d_eff * d_eff * phi.powi(3)) / (180.0 * (1.0 - phi).powi(2))
}

/// Bottom-most open bulk water cell above each `(ix, iz)` sand column (`30 x 20`).
pub fn sand_top_bulk_cells(baked: &BakedAquascape, bulk_fluid_frac: &[f32]) -> Vec<usize> {
    let bulk_dims = baked.bulk_dims;
    let bnx = bulk_dims.nx as usize;
    let bny = bulk_dims.ny as usize;
    let bnz = bulk_dims.nz as usize;
    let mut top_bulk_idx = vec![0usize; bnx * bnz];
    for iz in 0..bnz {
        for ix in 0..bnx {
            let col = idx_2d(ix, iz, bnx);
            let ys = baked.sand_height_2d[col];
            let mut iy = (((ys - bulk_dims.origin[1]) / bulk_dims.dx).ceil() as isize)
                .clamp(0, bny as isize - 1) as usize;
            while iy + 1 < bny && bulk_fluid_frac[idx_3d(ix, iy, iz, bnx, bny)] <= 0.05 {
                iy += 1;
            }
            top_bulk_idx[col] = idx_3d(ix, iy, iz, bnx, bny);
        }
    }
    top_bulk_idx
}

/// Solve `div(k * grad P) = 0` on the `30 x 19 x 20` Jaubert sand + plenum grid (finite volume,
/// conjugate gradient) and derive exactly divergence-free face discharges.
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

    let top_bulk_idx = sand_top_bulk_cells(baked, &flow.bulk_fluid_frac);

    // Face conductances g = k_face * A_face / (mu * L) (m^3 / (Pa s)); one per cell for its
    // +x / +z / upward face, plus the open top face to the water column.
    let mut g_x = vec![0.0_f64; n_total];
    let mut g_z = vec![0.0_f64; n_total];
    let mut g_up = vec![0.0_f64; n_total];
    let mut g_top = vec![0.0_f64; nx * nz];
    for k in 0..n_layers {
        let kk = layer_k(k) as f64;
        let dyk = layer_dy(k) as f64;
        let dxd = dx as f64;
        for iz in 0..nz {
            for ix in 0..nx {
                let idx = idx_sand(ix, k, iz, nx, nz);
                // Horizontal faces: area dx * dyk, length dx
                if ix + 1 < nx {
                    g_x[idx] = kk * dyk / SEAWATER_MU as f64;
                }
                if iz + 1 < nz {
                    g_z[idx] = kk * dyk / SEAWATER_MU as f64;
                }
                if k + 1 < n_layers {
                    let dy_mid = 0.5 * (dyk + layer_dy(k + 1) as f64);
                    let k_up = layer_k(k + 1) as f64;
                    let k_harm = 2.0 * kk * k_up / (kk + k_up);
                    g_up[idx] = k_harm * dxd * dxd / (SEAWATER_MU as f64 * dy_mid);
                } else {
                    let col = idx_2d(ix, iz, nx);
                    let open = baked.sand_open_fraction[col];
                    // Rock-covered columns (open <= 0.05) stay impermeable (no-flux cap), and so
                    // do columns under an enclosed water pocket that cannot exchange with the tank.
                    if open > 0.05 && flow.bulk_main_water[top_bulk_idx[col]] {
                        g_top[col] =
                            open as f64 * kk * dxd * dxd / (SEAWATER_MU as f64 * 0.5 * dyk);
                    }
                }
            }
        }
    }

    // Matrix-free operator A p = sum_f g_f (p_i - p_j) + g_top p_i, rhs b = g_top * P_bed.
    let apply = |x: &[f64], y: &mut [f64]| {
        for k in 0..n_layers {
            for iz in 0..nz {
                for ix in 0..nx {
                    let i = idx_sand(ix, k, iz, nx, nz);
                    let mut acc = 0.0;
                    if ix + 1 < nx {
                        acc += g_x[i] * (x[i] - x[idx_sand(ix + 1, k, iz, nx, nz)]);
                    }
                    if ix > 0 {
                        let j = idx_sand(ix - 1, k, iz, nx, nz);
                        acc += g_x[j] * (x[i] - x[j]);
                    }
                    if iz + 1 < nz {
                        acc += g_z[i] * (x[i] - x[idx_sand(ix, k, iz + 1, nx, nz)]);
                    }
                    if iz > 0 {
                        let j = idx_sand(ix, k, iz - 1, nx, nz);
                        acc += g_z[j] * (x[i] - x[j]);
                    }
                    if k + 1 < n_layers {
                        acc += g_up[i] * (x[i] - x[idx_sand(ix, k + 1, iz, nx, nz)]);
                    } else {
                        acc += g_top[idx_2d(ix, iz, nx)] * x[i];
                    }
                    if k > 0 {
                        let j = idx_sand(ix, k - 1, iz, nx, nz);
                        acc += g_up[j] * (x[i] - x[j]);
                    }
                    y[i] = acc;
                }
            }
        }
    };
    let mut b = vec![0.0_f64; n_total];
    for iz in 0..nz {
        for ix in 0..nx {
            let col = idx_2d(ix, iz, nx);
            b[idx_sand(ix, n_layers - 1, iz, nx, nz)] =
                g_top[col] * flow.bed_pressure_pa[col] as f64;
        }
    }

    // Conjugate gradient to a tight residual (SPD whenever any sand column is open)
    let mut pd = vec![0.0_f64; n_total];
    let mut r = b.clone();
    let mut d = r.clone();
    let mut ad = vec![0.0_f64; n_total];
    let mut rr: f64 = r.iter().map(|v| v * v).sum();
    let rr0 = rr;
    if rr0 > 0.0 {
        for _ in 0..5000 {
            if rr <= rr0 * 1e-24 {
                break;
            }
            apply(&d, &mut ad);
            let dad: f64 = d.iter().zip(&ad).map(|(a, b)| a * b).sum();
            if dad <= 0.0 {
                break;
            }
            let alpha = rr / dad;
            for i in 0..n_total {
                pd[i] += alpha * d[i];
                r[i] -= alpha * ad[i];
            }
            let rr_new: f64 = r.iter().map(|v| v * v).sum();
            let beta = rr_new / rr;
            for i in 0..n_total {
                d[i] = r[i] + beta * d[i];
            }
            rr = rr_new;
        }
    }

    // Discharge through every face (m^3/s, positive towards +x / +z / up / out of the bed)
    let mut q_x = vec![0.0_f32; n_total];
    let mut q_z = vec![0.0_f32; n_total];
    let mut q_up = vec![0.0_f32; n_total];
    let mut q_top = vec![0.0_f32; nx * nz];
    for k in 0..n_layers {
        for iz in 0..nz {
            for ix in 0..nx {
                let i = idx_sand(ix, k, iz, nx, nz);
                if ix + 1 < nx {
                    q_x[i] = (g_x[i] * (pd[i] - pd[idx_sand(ix + 1, k, iz, nx, nz)])) as f32;
                }
                if iz + 1 < nz {
                    q_z[i] = (g_z[i] * (pd[i] - pd[idx_sand(ix, k, iz + 1, nx, nz)])) as f32;
                }
                if k + 1 < n_layers {
                    q_up[i] = (g_up[i] * (pd[i] - pd[idx_sand(ix, k + 1, iz, nx, nz)])) as f32;
                } else {
                    let col = idx_2d(ix, iz, nx);
                    q_top[col] = (g_top[col] * (pd[i] - flow.bed_pressure_pa[col] as f64)) as f32;
                }
            }
        }
    }

    // Porewater velocities v_p = q / (A phi) from the average of opposite face discharges
    let mut vp_x = vec![0.0_f32; n_total];
    let mut vp_y = vec![0.0_f32; n_total];
    let mut vp_z = vec![0.0_f32; n_total];
    let mut vp_mag = vec![0.0_f32; n_total];
    let mut sum_v = 0.0_f64;
    let mut max_v = 0.0_f32;
    let mut max_div = 0.0_f64;
    let mut max_q = 1e-30_f64;
    for k in 0..n_layers {
        let phi = if k == 0 {
            PLENUM_POROSITY
        } else {
            bed.porosity.clamp(0.15, 0.70)
        };
        let dyk = layer_dy(k);
        for iz in 0..nz {
            for ix in 0..nx {
                let i = idx_sand(ix, k, iz, nx, nz);
                let col = idx_2d(ix, iz, nx);
                let qxm = if ix > 0 {
                    q_x[idx_sand(ix - 1, k, iz, nx, nz)]
                } else {
                    0.0
                };
                let qzm = if iz > 0 {
                    q_z[idx_sand(ix, k, iz - 1, nx, nz)]
                } else {
                    0.0
                };
                let qym = if k > 0 {
                    q_up[idx_sand(ix, k - 1, iz, nx, nz)]
                } else {
                    0.0
                };
                let qyp = if k + 1 < n_layers {
                    q_up[i]
                } else {
                    q_top[col]
                };
                let vx = 0.5 * (qxm + q_x[i]) / (dx * dyk * phi);
                let vz = 0.5 * (qzm + q_z[i]) / (dx * dyk * phi);
                let vy = 0.5 * (qym + qyp) / (dx * dx * phi);
                let vm = (vx * vx + vy * vy + vz * vz).sqrt();
                vp_x[i] = vx;
                vp_y[i] = vy;
                vp_z[i] = vz;
                vp_mag[i] = vm;
                sum_v += vm as f64;
                max_v = max_v.max(vm);
                let div = (q_x[i] - qxm + q_z[i] - qzm + qyp - qym) as f64;
                max_div = max_div.max(div.abs());
                max_q = max_q.max((q_x[i].abs()).max(q_z[i].abs()).max(qyp.abs()) as f64);
            }
        }
    }

    DarcyFlowCache {
        dims,
        k_sand_m2: k_sand,
        pressure_pa: pd.iter().map(|&v| v as f32).collect(),
        top_bed_pressure_pa: flow.bed_pressure_pa.clone(),
        q_x,
        q_z,
        q_up,
        q_top,
        divergence_rel: (max_div / max_q) as f32,
        top_bulk_idx,
        vp_x,
        vp_y,
        vp_z,
        vp_mag,
        mean_vp_ms: (sum_v / n_total.max(1) as f64) as f32,
        max_vp_ms: max_v,
    }
}

/// Vertical porewater conductances for the coupled transport solve (see
/// `SandBedChemState::transport_conductances`).
#[derive(Clone, Debug)]
pub struct SandConductances {
    pub g_up: Vec<f64>,
    pub g_top: Vec<f64>,
}

/// 2.5D Jaubert sand bed + plenum biogeochemical state (`30 x 19 x 20` cells).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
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
    /// Pore volume (`m^3`) of one cell in layer `k` (layer 0 = plenum void).
    pub fn layer_pore_volume(&self, bed: &JaubertBedConfig, k: usize) -> f32 {
        let col_area = self.dims.dx_horiz * self.dims.dx_horiz;
        if k == 0 {
            col_area * bed.plenum_height_m.max(0.01) * PLENUM_POROSITY
        } else {
            let dy_sand = (bed.sand_mean_depth_m / self.dims.n_sand_layers as f32).max(0.003);
            col_area * dy_sand * bed.porosity.clamp(0.15, 0.70)
        }
    }

    /// Total moles of species `sp` held in sand and plenum porewater.
    pub fn total_mol(&self, bed: &JaubertBedConfig, sp: usize) -> f64 {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n = self.dims.len();
        let mut total = 0.0_f64;
        for k in 0..self.dims.total_layers() {
            let v = self.layer_pore_volume(bed, k) as f64;
            for iz in 0..nz {
                for ix in 0..nx {
                    total += self.conc[sp * n + idx_sand(ix, k, iz, nx, nz)] as f64 * v;
                }
            }
        }
        total
    }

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
    /// Porewater transport conductances (`m^3/s`) for the coupled bulk + sand solve:
    /// `g_up[cell]` between each cell and the one above it (vertical effective dispersion:
    /// molecular + Darcy dispersion + benthic pressure pumping + bioturbation), and `g_top[col]`
    /// between the top sand cell and the water cell above an open sand column.
    pub fn transport_conductances(
        &self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        darcy: &DarcyFlowCache,
    ) -> SandConductances {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n_layers = self.dims.total_layers();
        let n_sand = self.dims.len();

        let dx = self.dims.dx_horiz;
        let dy_sand = (bed.sand_mean_depth_m / self.dims.n_sand_layers as f32).max(0.003);
        let phi = bed.porosity.clamp(0.15, 0.70);
        let tortuosity2 = 1.0 - 2.0 * phi.ln();
        let d_mol_eff = D_MOL_SOLUTE / tortuosity2;
        let alpha_l = (bed.grain_diameter_mm * 1e-3 * 1.8).clamp(0.001, 0.02); // longitudinal dispersivity
                                                                               // Coarse-gravel benthic boundary dispersion (Huettel & Rusch): turbulent pressure
                                                                               // fluctuations penetrate ~2-4 cm into 2-5 mm coral sand, scaling strongly with grain^2.
        let grain_scale2 = (bed.grain_diameter_mm / 3.5).clamp(0.05, 3.0).powi(2);
        let col_area = dx * dx;
        let layer_dy = |k: usize| {
            if k == 0 {
                bed.plenum_height_m.max(0.01)
            } else {
                dy_sand
            }
        };
        let layer_phi = |k: usize| if k == 0 { PLENUM_POROSITY } else { phi };

        // Effective vertical diffusivity per sand cell (molecular + Darcy dispersion
        // + coarse-aragonite benthic wave/shear dispersion + bioturbation)
        let mut d_eff_cell = vec![d_mol_eff; n_sand];
        for k in 0..n_layers {
            let depth_below_top = if k == 0 {
                bed.sand_mean_depth_m + 0.5 * bed.plenum_height_m
            } else {
                ((n_layers - 1 - k) as f32 + 0.5) * dy_sand
            };
            let shear_atten = (-depth_below_top / 0.018).exp();
            for iz in 0..nz {
                for ix in 0..nx {
                    let col = idx_2d(ix, iz, nx);
                    let sidx = idx_sand(ix, k, iz, nx, nz);
                    let open = baked.sand_open_fraction[col];
                    let vmag = darcy.vp_mag[sidx];
                    let d_bio = if let Some(screen_d) = bed.mid_screen_depth_m {
                        if depth_below_top > screen_d {
                            0.0
                        } else {
                            self.bioturbation_diff[sidx]
                        }
                    } else {
                        self.bioturbation_diff[sidx]
                    };
                    // Coarse aragonite shear/pressure pumping dispersion (vanishes in fine sand or under rock!)
                    let d_benthic = open
                        * grain_scale2
                        * 7.5e-9
                        * (0.45 + 12.0 * (darcy.mean_vp_ms * 1e4).min(4.0))
                        * shear_atten;
                    d_eff_cell[sidx] = d_mol_eff + alpha_l * vmag + d_benthic + d_bio;
                }
            }
        }

        // Conductance G = phi_face * D_face * A / dy_mid (flux = G * (c_j - c_i), mol/s per mol/m^3)
        let mut g_up = vec![0.0_f64; n_sand];
        let mut g_top = vec![0.0_f64; nx * nz];
        for k in 0..n_layers {
            for iz in 0..nz {
                for ix in 0..nx {
                    let sidx = idx_sand(ix, k, iz, nx, nz);
                    if k + 1 < n_layers {
                        let up = idx_sand(ix, k + 1, iz, nx, nz);
                        let dy_mid = 0.5 * (layer_dy(k) + layer_dy(k + 1));
                        let d_face = 0.5 * (d_eff_cell[sidx] + d_eff_cell[up]);
                        let phi_face = layer_phi(k).min(layer_phi(k + 1));
                        g_up[sidx] = (phi_face * d_face * col_area / dy_mid) as f64;
                    } else {
                        let col = idx_2d(ix, iz, nx);
                        let open = baked.sand_open_fraction[col];
                        if open > 0.05 {
                            g_top[col] = (open * phi * d_eff_cell[sidx] * col_area
                                / (0.5 * layer_dy(k)))
                                as f64;
                        }
                    }
                }
            }
        }
        SandConductances { g_up, g_top }
    }

    /// Local redox ladder, spontaneous aragonite dissolution and benthic organic input in every
    /// sand and plenum cell (transport is solved jointly with the water column in
    /// `BulkChemState::step`).
    #[allow(clippy::too_many_arguments)]
    pub fn react(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        sand_temp_c: &[f32],
        salinity_ppt: f32,
        reaction_params: &PoreReactionParams,
        dt_s: f32,
    ) {
        let nx = self.dims.nx as usize;
        let nz = self.dims.nz as usize;
        let n_layers = self.dims.total_layers();
        let n_sand = self.dims.len();
        let dy_sand = (bed.sand_mean_depth_m / self.dims.n_sand_layers as f32).max(0.003);

        // Local redox ladder + spontaneous aragonite dissolution in every sand & plenum cell,
        // integrated in sub-steps of at most `MAX_REACTION_SUBSTEP_S` (cells are independent).
        let n_sub = ((dt_s / MAX_REACTION_SUBSTEP_S).ceil() as usize).max(1);
        let sub_dt = dt_s / n_sub as f32;
        let conc = &self.conc;
        let guilds = &self.guilds;
        let results: Vec<([f32; N_SPECIES], [f32; N_GUILDS], f32, f32, f64)> = (0..n_sand)
            .into_par_iter()
            .map(|sidx| {
                let k = sidx / (nx * nz);
                let col = sidx % (nx * nz);
                let mut rp = *reaction_params;
                // Plenum void has less aragonite surface area than packed sand grains, still buffers gently
                if k == 0 {
                    rp.k_arag_diss *= 0.35;
                    rp.v_aero_max *= 0.45;
                }
                let mut c = [0.0_f32; N_SPECIES];
                let mut g = [0.0_f32; N_GUILDS];
                for s in 0..N_SPECIES {
                    c[s] = conc[s * n_sand + sidx];
                }
                for gi in 0..N_GUILDS {
                    g[gi] = guilds[gi * n_sand + sidx];
                }
                let ca_before = c[SP_CA];
                let mut carb = None;
                for _ in 0..n_sub {
                    // Gentle in-situ benthic biofilm / settled POM carbon mineralization inside
                    // sand grains (Canfield/Berner oxic-enhanced hydrolysis: labile POM hydrolyzes
                    // ~6x faster under oxic/suboxic conditions than strictly anoxic conditions,
                    // driving a realistic 4-6 cm O2 gradient and CO2 aragonite buffering without
                    // runaway H2S in clean coarse sand, while fine clogged beds still go sulfidic).
                    if k > 0 {
                        let open = baked.sand_open_fraction[col];
                        let depth_m = ((n_layers - 1 - k) as f32 + 0.5) * dy_sand;
                        let o2_local = c[SP_O2].max(0.0);
                        let oxic_hydrolysis = 0.08 + 0.92 * (o2_local / (0.015 + o2_local));
                        let pom_atten = (-depth_m / 0.065).exp();
                        let benthic_doc =
                            1.9e-6 * (0.15 + 0.85 * open) * pom_atten * oxic_hydrolysis * sub_dt;
                        c[SP_DOC] = (c[SP_DOC] + benthic_doc).min(0.40);
                    }
                    carb = Some(step_pore_reactions_cell(
                        &mut c,
                        &mut g,
                        sand_temp_c[sidx],
                        salinity_ppt,
                        &rp,
                        sub_dt,
                    ));
                }
                let carb = carb.expect("at least one reaction sub-step");
                let dissolved =
                    (c[SP_CA] - ca_before).max(0.0) as f64 * self.layer_pore_volume(bed, k) as f64;
                (c, g, carb.ph, carb.omega_arag, dissolved)
            })
            .collect();
        for (sidx, (c, g, ph, omega, dissolved)) in results.into_iter().enumerate() {
            for s in 0..N_SPECIES {
                self.conc[s * n_sand + sidx] = c[s];
            }
            for gi in 0..N_GUILDS {
                self.guilds[gi * n_sand + sidx] = g[gi];
            }
            self.ph[sidx] = ph;
            self.omega_arag[sidx] = omega;
            self.cumulative_arag_dissolved_mol += dissolved;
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
