//! Phase 2C: 3-Morphotype Indo-Pacific Crustose Coralline Algae (CCA) on the 2D Surface Patch Graph.
//!
//! Morphotypes:
//! - `0`: Sun-tolerant Pink (`Porolithon onkodes`-like): upper rock shelves, `opt PAR ~140`
//! - `1`: Mid-light Purple (`Lithophyllum / Titanoderma`-like): vertical rock faces & back glass, `opt PAR ~65`
//! - `2`: Cryptic Burgundy (`Mesophyllum / Peyssonnelia`-like): shaded overhangs & arch undersides, `opt PAR ~22`

use reef_kernels::chem::{SP_CA, SP_DIC, SP_DOC, SP_MG, SP_NO3, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::rates::monod;
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::seawater::REFERENCE_TEMP_C;
use reef_kernels::units::{SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;

use crate::chemistry::BulkChemState;
use crate::config::{GlassAlgaePolicy, LightFixtureConfig, PanePolicy};
use crate::flow::FlowFieldCache;
use crate::light::{LightFieldCache, N_BANDS};
use crate::matter::{BulkFlux, Cnp};
use crate::random::{unit_16, unit_8};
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
/// Lime that a living crust lays on top of itself for each mole it photosynthesizes, in daylight only. At
/// noon crusts precipitate 2.0 to 9.6 mmol/m^2/h (Chisholm 2000) and photosynthesize 12.8 to 22.8 (Chisholm
/// 2003): 0.16 to 0.42. By night they gain or lose about as much, which is left out.
const LIME_PER_PHOTO: f32 = 0.3;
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
/// Phosphate that halves growth (`mol/m^3`, assumed).
const K_PO4: f32 = 0.00008;
/// How far from the reference temperature (C) crusts grow at `1/e` of their best (assumed).
const TEMP_WIDTH_C: f32 = 4.2;
/// Growth through the still layer of water on a crust: the part that does not need the water to move,
/// the part that does, and the thickness (m) of the layer that halves the second (assumed).
const DBL_FREE: f32 = 0.35;
const DBL_BOUND: f32 = 0.65;
const DBL_HALF_M: f32 = 0.0018;
/// Aragonite saturation at which crusts stop growing: 100 umol/kg carbonate and 1000 bicarbonate (Comeau
/// et al. 2013). How much more it takes for full growth, and the most growth (both assumed).
const OMEGA_ONSET: f32 = 1.6;
const OMEGA_RANGE: f32 = 1.75;
const OMEGA_MOST: f32 = 1.15;
/// Phosphate (`mol/m^3`) that halves calcification: about 0.5 mg/L (assumed).
const PO4_HALVES_LIME: f32 = 0.0055;

/// What film algae on a crust take: its light, down to the least that is left, and the room it could
/// spread to, as shares at full cover of algae (assumed).
const SHADE_OF_ALGAE: f32 = 0.72;
const LEAST_LIT: f32 = 0.12;
const ROOM_OF_ALGAE: f32 = 0.65;
/// Cover of algae above which they harm the crust below, and how much (assumed).
const SMOTHERED_ABOVE: f32 = 0.65;
const SMOTHERING: f32 = 0.45;

/// Light, weighted by colour, below which nothing grows (`umol/m^2/s`).
const LEAST_PUR: f32 = 1.5;
/// Edges spread where there is this much room, the crust grows this fast (per day), and the neighbours
/// have this much cover together.
const SPREAD_ROOM: f32 = 0.01;
const SPREAD_GROWTH: f32 = 0.002;
const SPREAD_COVER: f32 = 0.05;
/// Spores: how many come from a square metre of crust, relative to the most that count, and the part of
/// a day's growth that a patch gains from them. They settle on patches with less cover than this, more
/// room, and faster growth (per day), and only on this share of all patches (all assumed).
const SPORES_PER_M2: f32 = 6.0;
const SPORE_GAIN: f32 = 0.032;
const SPORES_BELOW_COVER: f32 = 0.02;
const SPORES_ABOVE_ROOM: f32 = 0.5;
const SPORES_ABOVE_GROWTH: f32 = 0.006;
const LEAST_SPORES: f32 = 0.01;
const SPORE_PATCHES: f32 = 0.22;
/// Cover too thin to follow: for photosynthesis, for bleaching and thickness, and for whether growth has
/// to wait for sugars.
const LEAST_LIVING: f32 = 0.005;
const LEAST_CRUST: f32 = 0.01;
const LEAST_PAYING: f32 = 0.05;

/// Thickness (mm) that a mole of lime per m2 adds, and the most.
const MM_PER_MOL_M2: f32 = 0.04;
const MAX_THICKNESS_MM: f32 = 2.5;
/// Stress per day (assumed): where the aragonite saturation is below this, where it is colder or warmer
/// than this (C), and the weight of bleaching. Stress under `LEAST_STRESS` lets health recover instead.
const CORROSIVE_OMEGA: f32 = 1.1;
const CORROSION: f32 = 0.35;
const COMFORT_C: [f32; 2] = [20.5, 29.0];
const HEAT_STRESS: f32 = 0.4;
const BLEACHING: f32 = 0.6;
const LEAST_STRESS: f32 = 0.05;
const RECOVERY_PER_DAY: f32 = 0.15;
const LEAST_HEALTH: f32 = 0.05;

/// Calcium and magnesium in a mole of lime: the usual high-magnesium calcite.
const CA_PER_LIME: f32 = 0.88;
const MG_PER_LIME: f32 = 0.12;
/// Alkalinity that lime takes, and nitrogen and phosphorus in new crust per mole of it (Redfield). Taking up
/// nitrate and phosphate gives some alkalinity back. A crust that only thickens needs neither: its living
/// skin stays as it is.
const TA_PER_LIME: f32 = 2.0;
const N_PER_LIME: f32 = 0.04;
const P_PER_LIME: f32 = 0.0025;

/// Crust on the rock of a new tank: this percentage of patches have flecks, whose cover is at least the
/// first of these and varies by the second. Pink ones above the first light (`umol/m^2/s`), purple ones above the second, else burgundy.
const FLECKED_PCT: u32 = 5;
const FLECK_COVER: [f32; 2] = [0.04, 0.06];
const FLECK_LIGHT: [f32; 2] = [95.0, 32.0];
const FLECK_MM: f32 = 0.08;
const FLECK_HEALTH: f32 = 0.95;
/// Cover of rock that has been in a tank for years: the least, and by how much it varies.
const OLD_COVER: [f32; 2] = [0.70, 0.20];
const OLD_MM: f32 = 1.0;
/// Tells the random numbers of one patch from those of the next.
const PATCH_SALT: u32 = 1_664_525;
const SPORE_SALT: u32 = 2_654_435_761;
const MORPH_SALT: u32 = 97;

/// Photosynthesis at `x` times the best light, relative to that at the best light (Steele 1962).
fn steele(x: f32) -> f32 {
    (x * (1.0 - x).exp()).clamp(0.0, 1.0)
}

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
            let h = hash_u32((i as u32).wrapping_mul(PATCH_SALT) ^ (seed as u32));
            let all = OLD_COVER[0] + OLD_COVER[1] * (h & 0xff) as f32 / 255.0;
            for m in 0..N_CCA_MORPHS {
                self.cover[m * n + i] = all * suits(m) / sum.max(1e-6);
            }
            self.total_cover[i] = all;
            self.thickness_mm[i] = OLD_MM;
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
            let h = hash_u32((i as u32).wrapping_mul(PATCH_SALT) ^ (seed as u32));
            if h % 100 < FLECKED_PCT {
                let par = light.peak_patch_par[i];
                let morph = if par > FLECK_LIGHT[0] {
                    CCA_PINK
                } else if par > FLECK_LIGHT[1] {
                    CCA_PURPLE
                } else {
                    CCA_BURGUNDY
                };
                let c0 = FLECK_COVER[0] + unit_8(h >> 8) * FLECK_COVER[1];
                cover[morph * n + i] = c0;
                total_cover[i] = c0;
                thickness_mm[i] = FLECK_MM;
                health[i] = FLECK_HEALTH;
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
        let mut out = BulkFlux::new(out_bulk_flux_mol, n_bulk);
        let dt_days = dt_s / SECONDS_PER_DAY;
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / SECONDS_PER_HOUR);

        // Compute current tank-wide spore source strength per morphotype
        let mut spore_pool = [0.0_f32; N_CCA_MORPHS];
        for m in 0..N_CCA_MORPHS {
            let mut acc = 0.0_f64;
            for i in 0..n {
                acc += (self.cover[m * n + i] * self.health[i] * baked.patches.area_m2[i]) as f64;
            }
            spore_pool[m] = (acc as f32 * SPORES_PER_M2).min(1.0);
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
            let dt_opt = (temp - REFERENCE_TEMP_C) / TEMP_WIDTH_C;
            let f_temp = (-dt_opt * dt_opt).exp();

            // Flow / DBL mass transfer limitation: gentle Jaubert circulation still supports
            // steady CCA growth while moderate flow accelerates calcification further.
            let f_flow = DBL_FREE + DBL_BOUND / (1.0 + dbl / DBL_HALF_M);

            // Calcification saturation + real-world phosphate inhibition
            let f_omega = ((omega - OMEGA_ONSET) / OMEGA_RANGE).clamp(0.0, OMEGA_MOST);
            let f_po4_inhib = 1.0 / (1.0 + (po4 / PO4_HALVES_LIME).powi(2));
            let f_calc = f_omega * f_po4_inhib;

            // Monod nutrient uptake (needs trace DIN & PO4)
            let f_nut = monod(din, K_DIN) * monod(po4, K_PO4);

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
            let algal_shade = (1.0 - SHADE_OF_ALGAE * algae_cov).clamp(LEAST_LIT, 1.0);
            let free_space = (1.0 - tot_prev - ROOM_OF_ALGAE * algae_cov).clamp(0.0, 1.0);
            let is_glass = mat != PatchMaterial::LiveRock;

            let mut patch_calc_mol = 0.0_f32;
            // Photosynthesis and respiration over the step (`mol C`)
            let (mut fixed, mut burnt) = (0.0_f32, 0.0_f32);
            let mut growth = [0.0_f32; N_CCA_MORPHS];
            let mut bleach_stress = if algae_cov > SMOTHERED_ABOVE {
                (algae_cov - SMOTHERED_ABOVE) * SMOTHERING
            } else {
                0.0
            };

            for m in 0..N_CCA_MORPHS {
                let spec = &MORPH_SPECS[m];
                let c_m = prev_cover[m * n + i];
                let pur_peak = peak_pur[m];

                let x = (pur_peak / spec.opt_pur.max(1.0)).clamp(0.0, 5.0);
                let f_light = if pur_peak < LEAST_PUR { 0.0 } else { steele(x) };

                if c_m > LEAST_CRUST && pur_peak > spec.bleach_pur {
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
                if free_space > SPREAD_ROOM && g_rate > SPREAD_GROWTH {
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
                    if nbr_cnt > 0 && nbr_cover_sum > SPREAD_COVER {
                        let nbr_mean = nbr_cover_sum / nbr_cnt as f32;
                        dc += spec.spread_rate * nbr_mean * g_rate * free_space * dt_days;
                    }
                }

                // C. Waterborne spore settlement onto bare suitable patches (including natural back glass!)
                if c_m < SPORES_BELOW_COVER
                    && free_space > SPORES_ABOVE_ROOM
                    && g_rate > SPORES_ABOVE_GROWTH
                    && spore_pool[m] > LEAST_SPORES
                {
                    let h = hash_u32((i as u32).wrapping_mul(SPORE_SALT) ^ (m as u32 * MORPH_SALT));
                    let patch_bias = unit_16(h);
                    if patch_bias < SPORE_PATCHES {
                        dc += SPORE_GAIN * spore_pool[m] * g_rate * dt_days;
                    }
                }

                growth[m] = dc.min(1.0 - c_m);

                if c_m > LEAST_LIVING {
                    let inst_x = ((pur_peak * light_mult) / spec.opt_pur.max(1.0)).clamp(0.0, 4.0);
                    let f_inst = steele(inst_x);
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
            let paid = if wanted > budget && tot_prev > LEAST_PAYING {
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
            // Crust that is there already grows thicker
            let new_film_mol = patch_calc_mol;
            patch_calc_mol += LIME_PER_PHOTO * fixed * f_calc * algal_shade;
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
            if clamped_sum > LEAST_CRUST {
                self.thickness_mm[i] = (self.thickness_mm[i]
                    + patch_calc_mol / area.max(1e-6) * MM_PER_MOL_M2)
                    .min(MAX_THICKNESS_MM);
                let [too_cold, too_warm] = COMFORT_C;
                let chem_stress = if omega < CORROSIVE_OMEGA {
                    CORROSION
                } else {
                    0.0
                } + if temp > too_warm || temp < too_cold {
                    HEAT_STRESS
                } else {
                    0.0
                };
                let total_stress = bleach_stress * BLEACHING + chem_stress;
                if total_stress > LEAST_STRESS {
                    self.health[i] =
                        (self.health[i] - total_stress * dt_days).clamp(LEAST_HEALTH, 1.0);
                } else {
                    self.health[i] =
                        (self.health[i] + RECOVERY_PER_DAY * dt_days).clamp(LEAST_HEALTH, 1.0);
                }
            }

            // Two-way biogeochemical coupling to adjacent bulk water cell
            if patch_calc_mol > 0.0 {
                self.cumulative_calcification_mol += patch_calc_mol as f64;
                // Lime takes 1 DIC and 2 TA per mol
                out.take(SP_CA, bidx, CA_PER_LIME * patch_calc_mol);
                out.take(SP_MG, bidx, MG_PER_LIME * patch_calc_mol);
                out.take(SP_DIC, bidx, patch_calc_mol);
                let (n, p) = (N_PER_LIME * new_film_mol, P_PER_LIME * new_film_mol);
                out.take(SP_TA, bidx, TA_PER_LIME * patch_calc_mol - n - p);
                out.take(SP_NO3, bidx, n);
                out.take(SP_PO4, bidx, p);
            }
            if patch_photo_mol.abs() > 1e-12 {
                // Photosynthesis: +O2, -DIC (night respiration: -O2, +DIC) -> drives diurnal pH & O2 swings!
                out.fix_carbon(bidx, patch_photo_mol);
                out.give(SP_DOC, bidx, leaked);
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
            if tot > LEAST_CRUST as f64 {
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
