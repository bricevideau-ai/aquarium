//! Phase 2C: 3-Morphotype Indo-Pacific Crustose Coralline Algae (CCA) on the 2D Surface Patch Graph.
//!
//! Morphotypes:
//! - `0`: Sun-tolerant Pink (`Porolithon onkodes`-like): upper rock shelves, `opt PAR ~140`
//! - `1`: Mid-light Purple (`Lithophyllum / Titanoderma`-like): vertical rock faces & back glass, `opt PAR ~65`
//! - `2`: Cryptic Burgundy (`Mesophyllum / Peyssonnelia`-like): shaded overhangs & arch undersides, `opt PAR ~22`

use reef_kernels::chem::{SP_CA, SP_DIC, SP_DOC, SP_MG, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;

use crate::chemistry::BulkChemState;
use crate::config::{GlassAlgaePolicy, LightFixtureConfig, PanePolicy};
use crate::flow::FlowFieldCache;
use crate::light::{LightFieldCache, N_BANDS};
use crate::matter::Cnp;
use crate::rockwork::Moves;

pub const N_CCA_MORPHS: usize = 3;
pub const CCA_PINK: usize = 0;
pub const CCA_PURPLE: usize = 1;
pub const CCA_BURGUNDY: usize = 2;

/// Living tissue in a coralline film (`mol/m^2` at full cover); carbon at C:N 10 (assumed).
pub(crate) const TISSUE: Cnp = Cnp {
    c: 0.152,
    n: 0.0152,
    p: 0.00095,
};
/// Calcite in that film, thin (~0.08 mm), young and porous (`mol/m^2`).
pub(crate) const FILM_CACO3: f32 = 0.38;
/// Gross photosynthesis at full cover and best light (`mol O2/m^2/day`), 12 mmol/m^2/h: between 6
/// (Briggs & Carpenter 2019) and 12.8 to 22.8 (Chisholm 2003). With the respiration below, a crust
/// in full light gains 0.03 mol/m^2 in 24 h under our lamp; 0.025 was measured (Haas et al. 2013).
const PHOTOSYNTHESIS: f32 = 0.29;
/// Respiration in full light (`mol O2/m^2/day`), 2.7 to 4.5 mmol/m^2/h (Chisholm 2003). A crust used
/// to less light respires less, in proportion (assumed), but at least `LEAST_RESPIRATION` of this.
const RESPIRATION: f32 = 0.086;
const LEAST_RESPIRATION: f32 = 0.1;
/// Share of gross photosynthesis that leaks out as dissolved organic carbon: gives the
/// 2.3 mmol/m^2/day of Haas et al. (2013), 9.4% of the net gain over a day.
const LEAK: f32 = 0.02;
/// Sugars a crust can hold (`mol C/m^2`), enough for a night (assumed). It respires what is over.
const RESERVE_MAX: f32 = 0.06;
/// Inorganic nitrogen that halves growth (`mol/m^3`). Lime growth rose 1.9 and 2.3 times when 7 umol/L
/// was raised to 20 and 23 (Johnson & Carpenter 2018), which gives 19 and 27.
const K_DIN: f32 = 0.019;

struct CcaMorphSpec {
    /// Optimal daily-peak PUR (`umol/m^2/s`) for Steele P-I curve.
    opt_pur: f32,
    /// Photoinhibition threshold multiplier (bleaches above `bleach_pur`).
    bleach_pur: f32,
    /// Spectral absorption weights across `[Violet, RoyalBlue, Cyan, Green/Yellow, Red]`.
    band_weights: [f32; N_BANDS],
    /// Intrinsic maximum fractional cover growth rate (`1/day`) under ideal conditions.
    max_growth_per_day: f32,
    /// Relative radial spread rate across CSR surface patch neighbors.
    spread_rate: f32,
    /// Affinity for glass colonization relative to porous live rock.
    glass_factor: f32,
}

const MORPH_SPECS: [CcaMorphSpec; N_CCA_MORPHS] = [
    // 0: Sun-tolerant Pink (Porolithon-like)
    CcaMorphSpec {
        opt_pur: 135.0,
        bleach_pur: 340.0,
        band_weights: [0.85, 1.15, 1.05, 0.90, 0.70],
        max_growth_per_day: 0.16,
        spread_rate: 0.55,
        glass_factor: 0.45,
    },
    // 1: Mid-light Purple (Lithophyllum / Titanoderma-like — iconic rock sides & back glass!)
    CcaMorphSpec {
        opt_pur: 65.0,
        bleach_pur: 190.0,
        band_weights: [0.95, 1.30, 1.15, 0.70, 0.35],
        max_growth_per_day: 0.18,
        spread_rate: 0.65,
        glass_factor: 0.85,
    },
    // 2: Cryptic Burgundy (Mesophyllum / Peyssonnelia-like — overhangs & sand-bounce crevices!)
    CcaMorphSpec {
        opt_pur: 24.0,
        bleach_pur: 85.0,
        band_weights: [0.80, 1.25, 1.25, 0.85, 0.20],
        max_growth_per_day: 0.15,
        spread_rate: 0.50,
        glass_factor: 0.25,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct CcaTelemetry {
    pub rock_total_cover_pct: f32,
    pub rock_pink_pct: f32,
    pub rock_purple_pct: f32,
    pub rock_burgundy_pct: f32,
    pub back_glass_cover_pct: f32,
    pub mean_health: f32,
    pub cumulative_calcification_mol: f64,
}

/// Flat SoA per-patch Crustose Coralline Algae state on the 2D `SurfacePatchGraph`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CcaState {
    pub n_patches: usize,
    /// Fractional area cover per morphotype (`morph * n_patches + patch_idx`, sum <= 1.0).
    pub cover: Vec<f32>,
    /// Calcified crust thickness in mm.
    pub thickness_mm: Vec<f32>,
    /// Physiological vigor (`0.0` = chalky white bleached skeleton, `1.0` = vibrant living crust).
    pub health: Vec<f32>,
    /// Cached total cover (`sum_m cover[m]`) for fast visualization.
    pub total_cover: Vec<f32>,
    /// Cumulative high-Mg calcite deposited (`mol CaCO3`).
    pub cumulative_calcification_mol: f64,
    /// Sugars held for the night and for growth (`mol C` per patch); saved apart, since version 19.
    #[serde(skip)]
    pub reserve_mol: Vec<f32>,
}

impl CcaState {
    /// The rocks were moved: take the crusts along. `fresh`: those of a new tank with this rock.
    pub(crate) fn rearranged(&mut self, fresh: Self, moves: &Moves) {
        self.cover = moves.carry(&self.cover, &fresh.cover);
        self.thickness_mm = moves.carry(&self.thickness_mm, &fresh.thickness_mm);
        self.health = moves.carry(&self.health, &fresh.health);
        self.total_cover = moves.carry(&self.total_cover, &fresh.total_cover);
        self.reserve_mol = moves.carry(&self.reserve_mol, &fresh.reserve_mol);
        self.n_patches = fresh.n_patches;
    }

    /// Rock that has been in the tank for years: each stone wears the coralline that likes its light.
    pub(crate) fn overgrow(&mut self, baked: &BakedAquascape, light: &LightFieldCache, seed: u64) {
        let n = self.n_patches;
        for i in 0..n {
            if PatchMaterial::from_u8(baked.patches.material[i]) != PatchMaterial::LiveRock {
                continue;
            }
            let pur = light.peak_patch_par[i].max(1.0);
            let suits = |m: usize| (-(pur / MORPH_SPECS[m].opt_pur).ln().powi(2)).exp();
            let sum: f32 = (0..N_CCA_MORPHS).map(suits).sum();
            let h = hash_u32((i as u32).wrapping_mul(1_664_525) ^ (seed as u32));
            let all = 0.70 + 0.20 * (h & 0xff) as f32 / 255.0;
            for m in 0..N_CCA_MORPHS {
                self.cover[m * n + i] = all * suits(m) / sum.max(1e-6);
            }
            self.total_cover[i] = all;
            self.thickness_mm[i] = 1.0;
            self.health[i] = 1.0;
        }
    }

    /// Initialize with realistic tiny dormant live-rock CCA inocula matched to local PAR niches.
    pub fn new(baked: &BakedAquascape, light: &LightFieldCache, seed: u64) -> Self {
        let n = baked.patches.len();
        let mut cover = vec![0.0_f32; N_CCA_MORPHS * n];
        let mut thickness_mm = vec![0.0_f32; n];
        let mut health = vec![1.0_f32; n];
        let mut total_cover = vec![0.0_f32; n];

        for i in 0..n {
            if PatchMaterial::from_u8(baked.patches.material[i]) != PatchMaterial::LiveRock {
                continue;
            }
            let h = hash_u32((i as u32).wrapping_mul(1_664_525) ^ (seed as u32));
            // ~5% of live rock patches start with tiny dormant coralline starter flecks
            if (h % 100) < 5 {
                let par = light.peak_patch_par[i];
                let morph = if par > 95.0 {
                    CCA_PINK
                } else if par > 32.0 {
                    CCA_PURPLE
                } else {
                    CCA_BURGUNDY
                };
                let c0 = 0.04 + ((h >> 8) & 0xff) as f32 / 255.0 * 0.06;
                cover[morph * n + i] = c0;
                total_cover[i] = c0;
                thickness_mm[i] = 0.08;
                health[i] = 0.95;
            }
        }

        Self {
            n_patches: n,
            cover,
            thickness_mm,
            health,
            total_cover,
            cumulative_calcification_mol: 0.0,
            reserve_mol: vec![0.0; n],
        }
    }

    #[inline]
    pub fn morph_slice(&self, morph: usize) -> &[f32] {
        &self.cover[morph * self.n_patches..(morph + 1) * self.n_patches]
    }

    #[inline]
    fn is_patch_allowed(mat: PatchMaterial, policy: GlassAlgaePolicy) -> bool {
        match mat {
            PatchMaterial::LiveRock => true,
            PatchMaterial::SandTop => false,
            PatchMaterial::GlassFront => policy.front == PanePolicy::Natural,
            PatchMaterial::GlassBack => policy.back == PanePolicy::Natural,
            PatchMaterial::GlassLeft => policy.left == PanePolicy::Natural,
            PatchMaterial::GlassRight => policy.right == PanePolicy::Natural,
        }
    }

    /// Advance CCA physiology, radial vegetative spread, spore settlement, bleaching, and
    /// two-way biogeochemical coupling (calcification + diurnal photosynthesis/respiration).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        light: &LightFieldCache,
        light_cfg: &LightFixtureConfig,
        chem: &BulkChemState,
        bulk_temp_c: &[f32],
        lower_algae_total: &[f32],
        glass_policy: GlassAlgaePolicy,
        hour_of_day: f32,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        let n = self.n_patches;
        let n_bulk = chem.bulk_dims.len();
        let dt_days = dt_s / 86_400.0;
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / 3600.0);

        // Compute current tank-wide spore source strength per morphotype
        let mut spore_pool = [0.0_f32; N_CCA_MORPHS];
        for m in 0..N_CCA_MORPHS {
            let mut acc = 0.0_f64;
            for i in 0..n {
                acc += (self.cover[m * n + i] * self.health[i] * baked.patches.area_m2[i]) as f64;
            }
            spore_pool[m] = (acc as f32 * 6.0).min(1.0);
        }

        let prev_cover = self.cover.clone();
        let mut next_cover = self.cover.clone();

        for i in 0..n {
            let mat = PatchMaterial::from_u8(baked.patches.material[i]);
            if !Self::is_patch_allowed(mat, glass_policy) {
                // Cleaned glass pane (or sand): kept completely bare
                for m in 0..N_CCA_MORPHS {
                    next_cover[m * n + i] = 0.0;
                }
                self.total_cover[i] = 0.0;
                self.thickness_mm[i] = 0.0;
                self.reserve_mol[i] = 0.0;
                continue;
            }

            let bidx = baked.patches.bulk_cell_idx[i] as usize;
            let area = baked.patches.area_m2[i];
            let temp = bulk_temp_c[bidx];
            let omega = chem.omega_arag[bidx];
            let din = chem.conc[SP_TAN * n_bulk + bidx] + chem.conc[SP_NO3 * n_bulk + bidx];
            let po4 = chem.conc[SP_PO4 * n_bulk + bidx];
            let dbl = flow.patch_dbl_thickness_m[i];

            // 1. Environmental growth factors shared across morphotypes
            // Temperature: Gaussian peak around 25.5 C (Indo-Pacific)
            let dt_opt = (temp - 25.5) / 4.2;
            let f_temp = (-dt_opt * dt_opt).exp();

            // Flow / DBL mass transfer limitation: gentle Jaubert circulation still supports
            // steady CCA growth while moderate flow accelerates calcification further.
            let f_flow = 0.35 + 0.65 / (1.0 + dbl / 0.0018);

            // Calcification saturation + real-world phosphate inhibition above ~0.4 mg/L.
            // No net growth at 100 umol/kg carbonate and 1000 bicarbonate, an aragonite saturation
            // of 1.6 (Comeau et al. 2013)
            let f_omega = ((omega - 1.6) / 1.75).clamp(0.0, 1.15);
            let f_po4_inhib = 1.0 / (1.0 + (po4 / 0.0055).powi(2));
            let f_calc = f_omega * f_po4_inhib;

            // Monod nutrient uptake (needs trace DIN & PO4)
            let f_nut = (din / (K_DIN + din)) * (po4 / (0.00008 + po4));

            // Compute peak-day PUR per morphotype (for growth niche) and instantaneous PUR (for diurnal O2/DIC)
            let mut peak_pur = [0.0_f32; N_CCA_MORPHS];
            for m in 0..N_CCA_MORPHS {
                let mut pur = 0.0_f32;
                for b in 0..N_BANDS {
                    pur += light.peak_patch_band[b * n + i] * MORPH_SPECS[m].band_weights[b];
                }
                peak_pur[m] = pur;
            }

            let tot_prev: f32 = (0..N_CCA_MORPHS).map(|m| prev_cover[m * n + i]).sum();
            let algae_cov = lower_algae_total
                .get(i)
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            // Lower algae (turf / cyano mats) compete for benthic space & shade calcifying CCA
            let algal_shade = (1.0 - 0.72 * algae_cov).clamp(0.12, 1.0);
            let free_space = (1.0 - tot_prev - 0.65 * algae_cov).clamp(0.0, 1.0);
            let is_glass = mat != PatchMaterial::LiveRock;

            let mut patch_calc_mol = 0.0_f32;
            // Photosynthesis and respiration over the step (`mol C`)
            let (mut fixed, mut burnt) = (0.0_f32, 0.0_f32);
            let mut growth = [0.0_f32; N_CCA_MORPHS];
            let mut bleach_stress = if algae_cov > 0.65 {
                (algae_cov - 0.65) * 0.45
            } else {
                0.0
            };

            for m in 0..N_CCA_MORPHS {
                let spec = &MORPH_SPECS[m];
                let c_m = prev_cover[m * n + i];
                let pur_peak = peak_pur[m];

                // Steele P-I curve with photoinhibition: (I/I_opt) * exp(1 - I/I_opt)
                let x = (pur_peak / spec.opt_pur.max(1.0)).clamp(0.0, 5.0);
                let f_light = if pur_peak < 1.5 {
                    0.0
                } else {
                    (x * (1.0 - x).exp()).clamp(0.0, 1.0)
                };

                if c_m > 0.01 && pur_peak > spec.bleach_pur {
                    bleach_stress += ((pur_peak - spec.bleach_pur) / spec.bleach_pur) * c_m;
                }

                let substrate_mult = if is_glass { spec.glass_factor } else { 1.0 };
                let g_rate = spec.max_growth_per_day
                    * f_light
                    * algal_shade
                    * f_flow
                    * f_calc
                    * f_nut
                    * f_temp
                    * substrate_mult;

                // A. Local logistic expansion
                let mut dc = c_m * g_rate * free_space * dt_days;

                // B. Radial vegetative margin spread from CSR neighbors
                if free_space > 0.01 && g_rate > 0.002 {
                    let mut nbr_cover_sum = 0.0_f32;
                    let mut nbr_cnt = 0u32;
                    for &nb in baked.patches.neighbors(i) {
                        let nb_i = nb as usize;
                        let nb_mat = PatchMaterial::from_u8(baked.patches.material[nb_i]);
                        if nb_mat == mat {
                            nbr_cover_sum += prev_cover[m * n + nb_i] * self.health[nb_i];
                            nbr_cnt += 1;
                        }
                    }
                    if nbr_cnt > 0 && nbr_cover_sum > 0.05 {
                        let nbr_mean = nbr_cover_sum / nbr_cnt as f32;
                        dc += spec.spread_rate * nbr_mean * g_rate * free_space * dt_days;
                    }
                }

                // C. Waterborne spore settlement onto bare suitable patches (including natural back glass!)
                if c_m < 0.02 && free_space > 0.5 && g_rate > 0.006 && spore_pool[m] > 0.01 {
                    let h = hash_u32((i as u32).wrapping_mul(265_443_5761) ^ (m as u32 * 97));
                    let patch_bias = (h & 0xffff) as f32 / 65535.0;
                    if patch_bias < 0.22 {
                        dc += 0.032 * spore_pool[m] * g_rate * dt_days;
                    }
                }

                growth[m] = dc.min(1.0 - c_m);

                if c_m > 0.005 {
                    let inst_x = ((pur_peak * light_mult) / spec.opt_pur.max(1.0)).clamp(0.0, 4.0);
                    let f_inst = (inst_x * (1.0 - inst_x).exp()).clamp(0.0, 1.0);
                    let living = c_m * area * f_flow * f_temp * self.health[i] * dt_days;
                    fixed += PHOTOSYNTHESIS * f_inst * living;
                    burnt += RESPIRATION * f_light.max(LEAST_RESPIRATION) * living;
                }
            }

            // Photosynthesis pays for respiration, leaked carbon and new tissue, in this order. A
            // crust that has nothing left stops growing, and one that has too much respires it.
            // Spores and the thin edge spreading from next door are not held back
            let leaked = LEAK * fixed;
            let held = self.reserve_mol[i];
            let budget = (held + fixed - leaked - burnt).max(0.0);
            let tissue = TISSUE.c as f32 * area;
            let wanted = growth.iter().sum::<f32>() * tissue;
            let paid = if wanted > budget && tot_prev > 0.05 {
                budget / wanted
            } else {
                1.0
            };
            for m in 0..N_CCA_MORPHS {
                let dc = growth[m] * paid;
                next_cover[m * n + i] = prev_cover[m * n + i] + dc;
                patch_calc_mol += dc * area * FILM_CACO3;
            }
            let grown = wanted * paid;
            self.reserve_mol[i] = (budget - grown)
                .max(0.0)
                .min(RESERVE_MAX * area * tot_prev.min(1.0));
            // What the crust took from the water for good, or gave back
            let patch_photo_mol = self.reserve_mol[i] - held + grown + leaked;

            // Renormalize if total cover slightly exceeded 1.0
            let sum_c: f32 = (0..N_CCA_MORPHS).map(|m| next_cover[m * n + i]).sum();
            if sum_c > 1.0 {
                let inv = 1.0 / sum_c;
                for m in 0..N_CCA_MORPHS {
                    next_cover[m * n + i] *= inv;
                }
            }
            let clamped_sum = sum_c.min(1.0);
            self.total_cover[i] = clamped_sum;

            // Update crust thickness & physiological health (bleaching under high PAR / low Omega / high temp)
            if clamped_sum > 0.01 {
                self.thickness_mm[i] =
                    (self.thickness_mm[i] + patch_calc_mol / area.max(1e-6) * 0.04).min(2.5);
                let chem_stress = if omega < 1.1 { 0.35 } else { 0.0 }
                    + if temp > 29.0 || temp < 20.5 { 0.4 } else { 0.0 };
                let total_stress = bleach_stress * 0.6 + chem_stress;
                if total_stress > 0.05 {
                    self.health[i] = (self.health[i] - total_stress * dt_days).clamp(0.05, 1.0);
                } else {
                    self.health[i] = (self.health[i] + 0.15 * dt_days).clamp(0.05, 1.0);
                }
            }

            // Two-way biogeochemical coupling to adjacent bulk water cell
            if patch_calc_mol > 0.0 {
                self.cumulative_calcification_mol += patch_calc_mol as f64;
                // High-Mg calcite (~88% Ca, 12% Mg): consumes 1 DIC and 2 TA per mol CaCO3
                out_bulk_flux_mol[SP_CA * n_bulk + bidx] -= 0.88 * patch_calc_mol;
                out_bulk_flux_mol[SP_MG * n_bulk + bidx] -= 0.12 * patch_calc_mol;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] -= 1.00 * patch_calc_mol;
                // (and the nitrate and phosphate taken up below give 1 TA per mol)
                out_bulk_flux_mol[SP_TA * n_bulk + bidx] -= (2.00 - 0.04 - 0.0025) * patch_calc_mol;
                // Redfield tissue N & P assimilation
                out_bulk_flux_mol[SP_NO3 * n_bulk + bidx] -= 0.04 * patch_calc_mol;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] -= 0.0025 * patch_calc_mol;
            }
            if patch_photo_mol.abs() > 1e-12 {
                // Photosynthesis: +O2, -DIC (night respiration: -O2, +DIC) -> drives diurnal pH & O2 swings!
                out_bulk_flux_mol[SP_O2 * n_bulk + bidx] += patch_photo_mol;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] -= patch_photo_mol;
                out_bulk_flux_mol[SP_DOC * n_bulk + bidx] += leaked;
            }
        }

        self.cover = next_cover;
    }

    /// Take the crust off patch `i` and return its living tissue (`mol`) and lime (`mol CaCO3`).
    pub(crate) fn scrape(&mut self, i: usize, area: f32) -> (Cnp, f64) {
        let mut off = 0.0;
        for m in 0..N_CCA_MORPHS {
            off += std::mem::take(&mut self.cover[m * self.n_patches + i]);
        }
        self.total_cover[i] = 0.0;
        self.thickness_mm[i] = 0.0;
        let mut tissue = TISSUE.scaled((off * area) as f64);
        tissue.c += std::mem::take(&mut self.reserve_mol[i]) as f64;
        (tissue, (off * area * FILM_CACO3) as f64)
    }

    pub fn telemetry(&self, baked: &BakedAquascape) -> CcaTelemetry {
        let n = self.n_patches;
        let mut rock_area = 0.0_f64;
        let mut rock_m = [0.0_f64; N_CCA_MORPHS];
        let mut back_area = 0.0_f64;
        let mut back_cov = 0.0_f64;
        let mut health_w = 0.0_f64;
        let mut health_sum = 0.0_f64;

        for i in 0..n {
            let area = baked.patches.area_m2[i] as f64;
            let tot = self.total_cover[i] as f64;
            if tot > 0.01 {
                health_sum += self.health[i] as f64 * tot * area;
                health_w += tot * area;
            }
            match PatchMaterial::from_u8(baked.patches.material[i]) {
                PatchMaterial::LiveRock => {
                    rock_area += area;
                    for m in 0..N_CCA_MORPHS {
                        rock_m[m] += self.cover[m * n + i] as f64 * area;
                    }
                }
                PatchMaterial::GlassBack => {
                    back_area += area;
                    back_cov += tot * area;
                }
                _ => {}
            }
        }

        let ra = rock_area.max(1e-6);
        let ba = back_area.max(1e-6);
        let pink = (rock_m[CCA_PINK] / ra * 100.0) as f32;
        let purple = (rock_m[CCA_PURPLE] / ra * 100.0) as f32;
        let burgundy = (rock_m[CCA_BURGUNDY] / ra * 100.0) as f32;

        CcaTelemetry {
            rock_total_cover_pct: pink + purple + burgundy,
            rock_pink_pct: pink,
            rock_purple_pct: purple,
            rock_burgundy_pct: burgundy,
            back_glass_cover_pct: (back_cov / ba * 100.0) as f32,
            mean_health: if health_w > 1e-8 {
                (health_sum / health_w) as f32
            } else {
                1.0
            },
            cumulative_calcification_mol: self.cumulative_calcification_mol,
        }
    }
}
