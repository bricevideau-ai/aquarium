//! Pure `no_std`-friendly Phase 3 ecological kernels:
//! - Shear-governed detritus settling, resuspension & stoichiometric mineralization
//! - 3-guild lower algae succession (Diatoms, Green Film/Turf, Red Cyanobacteria)
//! - Meiofauna & snail bioturbation diffusivity profile for the Jaubert sand bed

use crate::granular::{ANIMAL_REACH_M, SNAIL_REACH_M};
use crate::rates::monod;
use crate::seawater::REFERENCE_TEMP_C;

pub const N_ALGAE_TYPES: usize = 3;
pub const ALGAE_DIATOM: usize = 0;
pub const ALGAE_TURF: usize = 1;
pub const ALGAE_CYANO: usize = 2;

/// `#[repr(C)]` parameters for shear-driven detritus deposition, resuspension, and decay.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DetritusParams {
    /// Critical bed/rock wall shear stress below which suspended particulates settle (`Pa`).
    pub tau_deposit_pa: f32,
    /// Critical wall shear stress above which loose settled detritus resuspends (`Pa`).
    pub tau_resuspend_pa: f32,
    /// First-order aerobic bacterial mineralization rate of settled detritus (`1/day`).
    pub k_mineral_per_day: f32,
    /// Molar carbon content per gram dry organic detritus (`mol C / g`, ~42% C).
    pub mol_c_per_g: f32,
    /// Molar nitrogen content per gram dry organic detritus (`mol N / g`, ~7.4% N, Redfield ~106:16).
    pub mol_n_per_g: f32,
    /// Molar phosphorus content per gram dry organic detritus (`mol P / g`, ~1.0% P, Redfield ~106:1).
    pub mol_p_per_g: f32,
    /// Fraction of mineralized detritus carbon released as labile DOC (remainder respired directly to DIC).
    pub doc_yield_frac: f32,
}

impl Default for DetritusParams {
    fn default() -> Self {
        Self {
            tau_deposit_pa: 0.008,
            tau_resuspend_pa: 0.024,
            k_mineral_per_day: 0.20,
            mol_c_per_g: 0.035,
            mol_n_per_g: 0.0053,
            mol_p_per_g: 0.00033,
            doc_yield_frac: 0.35,
        }
    }
}

/// Surfaces that lean more than this (upward part of the normal) hold no waste, and one that faces
/// straight up is this much further on.
const LEAST_UPWARD: f32 = 0.12;
const UPWARD_RANGE: f32 = 0.88;
/// Waste that comes loose per day where the shear is twice the critical one, and the most (assumed).
const RESUSPENSION_PER_DAY: f32 = 1.8;
const MAX_RESUSPENSION_PER_DAY: f32 = 8.0;

/// Dimensionless local settling affinity in `[0, 1]` from patch upward normal and wall shear stress.
/// Upward-facing low-shear crevices and quiet sand pockets trap particulates; steep overhangs and
/// high-shear pump jets sweep detritus away.
#[inline]
pub fn detritus_settling_factor(norm_y: f32, wall_shear_pa: f32, tau_deposit_pa: f32) -> f32 {
    if norm_y <= LEAST_UPWARD {
        return 0.0;
    }
    let up_w = ((norm_y - LEAST_UPWARD) / UPWARD_RANGE).clamp(0.0, 1.0);
    let shear_ratio = (wall_shear_pa / tau_deposit_pa.max(1e-5)).max(0.0);
    let quiet_w = (1.0 - shear_ratio).clamp(0.0, 1.0);
    up_w * quiet_w * quiet_w
}

/// First-order resuspension rate (`1/day`) when local wall shear exceeds `tau_resuspend_pa`.
#[inline]
pub fn detritus_resuspension_per_day(wall_shear_pa: f32, tau_resuspend_pa: f32) -> f32 {
    if wall_shear_pa <= tau_resuspend_pa {
        return 0.0;
    }
    let excess = (wall_shear_pa - tau_resuspend_pa) / tau_resuspend_pa.max(1e-5);
    (excess * RESUSPENSION_PER_DAY).min(MAX_RESUSPENSION_PER_DAY)
}

/// Per-patch lower algae growth & respiration evaluation output (`#[repr(C)]` POD).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PatchAlgaeRates {
    /// Potential intrinsic growth rates (`1/day`) for `[Diatom, Turf, Cyano]`.
    pub growth_per_day: [f32; N_ALGAE_TYPES],
    /// Natural senescence / washout loss rates (`1/day`) for `[Diatom, Turf, Cyano]`.
    pub loss_per_day: [f32; N_ALGAE_TYPES],
    /// Instantaneous net O2 production rate (`mol O2 / m^2 / day`) per unit fractional cover.
    pub net_o2_mol_m2_day: [f32; N_ALGAE_TYPES],
}

/// How far from the reference temperature (C) films and turf grow at `1/e` of their best (assumed).
const TEMP_WIDTH_C: f32 = 5.0;
/// Growth through the still layer of water on a surface: the part that does not need the water to
/// move, the part that does, and the thickness (m) of the layer that halves the second (assumed).
const DBL_FREE: f32 = 0.40;
const DBL_BOUND: f32 = 0.60;
const DBL_HALF_M: f32 = 0.0020;

/// What the three guilds need, and how fast they come and go. All of it is assumed, except the growth
/// of diatoms: see `docs/sources/algae.md`. Light in `umol/m^2/s`, nutrients in `mol/m^3`, shear in Pa.
mod diatoms {
    pub const GROWTH_PER_DAY: f32 = 1.25;
    pub const LEAST_LIGHT: f32 = 4.0;
    /// For growth and for photosynthesis.
    pub const HALF_LIGHT: f32 = 28.0;
    /// `umol/L`.
    pub const HALF_SILICATE: f32 = 4.5;
    pub const HALF_N: f32 = 0.004;
    pub const HALF_P: f32 = 0.00012;
    /// Growth without nitrogen and phosphorus, and what these add.
    pub const UNFED: f32 = 0.35;
    pub const FED: f32 = 0.65;
    /// Growth on sand, glass and rock.
    pub const ON: [f32; 3] = [1.25, 0.70, 0.95];
    /// Loss per day, what a lack of silicate adds, and what shear adds: 1 per day at `SHEAR_PA`, up
    /// to `MOST_WASHED_OFF`.
    pub const LOSS_PER_DAY: f32 = 0.065;
    pub const LOSS_STARVED: f32 = 0.055;
    pub const SHEAR_PA: f32 = 0.06;
    pub const MOST_WASHED_OFF: f32 = 0.18;
    /// Photosynthesis and respiration at full cover (`mol O2/m^2/day`).
    pub const PHOTOSYNTHESIS: f32 = 0.14;
    pub const RESPIRATION: f32 = 0.028;
}
mod turf {
    pub const GROWTH_PER_DAY: f32 = 0.46;
    pub const LEAST_LIGHT: f32 = 12.0;
    /// For growth and for photosynthesis, which feeds it. Small green algae grow best at 18 to 175
    /// (Taylor et al. 2001).
    pub const HALF_LIGHT: f32 = 70.0;
    /// Growth in light without red, and what red light adds.
    pub const WITHOUT_RED: f32 = 0.78;
    pub const RED: f32 = 0.35;
    /// Responds strongly when NO3 is over 1 to 2 mg/L, and PO4 over about 0.04 mg/L.
    pub const HALF_N: f32 = 0.018;
    pub const HALF_P: f32 = 0.00045;
    /// Growth on sand, glass and rock.
    pub const ON: [f32; 3] = [0.18, 0.55, 1.15];
    /// Loss per day, and what a lack of nutrients adds.
    pub const LOSS_PER_DAY: f32 = 0.028;
    pub const LOSS_STARVED: f32 = 0.020;
    /// Photosynthesis and respiration at full cover (`mol O2/m^2/day`).
    pub const PHOTOSYNTHESIS: f32 = 0.26;
    pub const RESPIRATION: f32 = 0.042;
}
mod cyano {
    pub const GROWTH_PER_DAY: f32 = 0.52;
    pub const LEAST_LIGHT: f32 = 3.0;
    /// For growth and for photosynthesis, which feeds it. *Phormidium* from corals makes the most from 28
    /// up (Richardson & Kuta 2003), and *Lyngbya* grows best at 20 to 45.
    pub const HALF_LIGHT: f32 = 18.0;
    /// Shear that halves growth.
    pub const HALF_SHEAR_PA: f32 = 0.0032;
    /// Growth without waste, what waste adds, and the waste (`g/m^2`) that gives half of that.
    pub const CLEAN: f32 = 0.20;
    pub const DIRTY: f32 = 0.80;
    pub const HALF_WASTE: f32 = 1.8;
    pub const HALF_P: f32 = 0.00028;
    /// Growth where nitrogen abounds, what a lack of it adds over the others, which cannot fix their
    /// own, and the N:P ratio that halves the advantage.
    pub const MUCH_N: f32 = 0.60;
    pub const LITTLE_N: f32 = 0.55;
    pub const HALF_NP_RATIO: f32 = 12.0;
    /// Growth on glass relative to that on sand and rock.
    pub const ON_GLASS: f32 = 0.35;
    /// Loss per day, and what a strong current adds.
    pub const LOSS_PER_DAY: f32 = 0.055;
    pub const LOSS_PEELED: f32 = 0.45;
    /// Photosynthesis and respiration at full cover (`mol O2/m^2/day`).
    pub const PHOTOSYNTHESIS: f32 = 0.18;
    pub const RESPIRATION: f32 = 0.035;
}

/// Compute local physiological growth, loss, and instantaneous photosynthesis rates for
/// the 3 benthic lower algae guilds on a single surface patch.
///
/// - **Diatoms**: rapid pioneer colonizers requiring dissolved silicate (`silicate_umol_l`) + light;
///   bloom during early cycling and subside naturally when silicate is drawn down.
/// - **Green Film / Hair Turf**: high-PAR opportunists fueled by elevated `NO3` & `PO4`; outcompete
///   CCA when nutrients are high and herbivores are absent.
/// - **Red Cyanobacteria**: low-flow (`tau_w`), high-detritus / high-PO4 nitrogen-fixing mats that
///   emerge in stagnant dead zones and low `N:P` regimes.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn eval_patch_algae_rates(
    peak_par: f32,
    red_blue_ratio: f32,
    light_mult: f32,
    din_mol_m3: f32,
    po4_mol_m3: f32,
    silicate_umol_l: f32,
    detritus_g_m2: f32,
    wall_shear_pa: f32,
    dbl_m: f32,
    temp_c: f32,
    is_sand: bool,
    is_glass: bool,
) -> PatchAlgaeRates {
    let dt_t = (temp_c - REFERENCE_TEMP_C) / TEMP_WIDTH_C;
    let f_temp = (-dt_t * dt_t).exp();
    let f_dbl = DBL_FREE + DBL_BOUND / (1.0 + dbl_m / DBL_HALF_M);
    let ground = |[sand, glass, rock]: [f32; 3]| match (is_sand, is_glass) {
        (true, _) => sand,
        (_, true) => glass,
        _ => rock,
    };
    let light = |half: f32| monod(peak_par, half).clamp(0.0, 1.0);

    // 1. Golden-brown Diatoms (Navicula / Nitzschia-like): moderate light, silicate-gated
    let f_si = monod(silicate_umol_l.max(0.0), diatoms::HALF_SILICATE);
    let f_diat_light = light(diatoms::HALF_LIGHT);
    let f_diat_nut = monod(din_mol_m3, diatoms::HALF_N) * monod(po4_mol_m3, diatoms::HALF_P);
    let g_diat = if peak_par > diatoms::LEAST_LIGHT {
        diatoms::GROWTH_PER_DAY
            * f_si
            * f_diat_light
            * (diatoms::UNFED + diatoms::FED * f_diat_nut)
            * f_temp
            * f_dbl
            * ground(diatoms::ON)
    } else {
        0.0
    };
    // Diatoms wash off slightly under strong shear and senesce once silicate drops low
    let l_diat = diatoms::LOSS_PER_DAY
        + diatoms::LOSS_STARVED * (1.0 - f_si)
        + (wall_shear_pa / diatoms::SHEAR_PA).min(diatoms::MOST_WASHED_OFF);

    // 2. Green Film / Hair Turf Algae (Derbesia / Ulva-like): high PAR + red spectrum + NO3/PO4
    let f_turf_light =
        light(turf::HALF_LIGHT) * (turf::WITHOUT_RED + turf::RED * red_blue_ratio.clamp(0.0, 1.0));
    let f_turf_din = monod(din_mol_m3, turf::HALF_N);
    let f_turf_po4 = monod(po4_mol_m3, turf::HALF_P);
    let g_turf = if peak_par > turf::LEAST_LIGHT {
        turf::GROWTH_PER_DAY
            * f_turf_light
            * f_turf_din
            * f_turf_po4
            * f_temp
            * f_dbl
            * ground(turf::ON)
    } else {
        0.0
    };
    let l_turf = turf::LOSS_PER_DAY + turf::LOSS_STARVED * (1.0 - f_turf_din * f_turf_po4);

    // 3. Red Cyanobacteria Mat (Oscillatoria / Spirulina-like): low shear + benthic detritus + PO4
    //    Can fix N2, so thrives even when DIN is low if PO4 + organic detritus accumulate in dead zones!
    let f_stagnant = 1.0 / (1.0 + (wall_shear_pa / cyano::HALF_SHEAR_PA).powi(2));
    let f_det = monod(detritus_g_m2, cyano::HALF_WASTE);
    let f_cy_po4 = monod(po4_mol_m3, cyano::HALF_P);
    // Low N:P ratio gives N2-fixing cyano a competitive edge
    let np_ratio = din_mol_m3 / po4_mol_m3.max(1e-5);
    let f_low_np =
        cyano::MUCH_N + cyano::LITTLE_N / (1.0 + (np_ratio / cyano::HALF_NP_RATIO).powi(2));
    let f_cy_light = light(cyano::HALF_LIGHT);
    let cy_sub = if is_glass { cyano::ON_GLASS } else { 1.0 };
    let g_cyano = if peak_par > cyano::LEAST_LIGHT {
        cyano::GROWTH_PER_DAY
            * f_stagnant
            * (cyano::CLEAN + cyano::DIRTY * f_det)
            * f_cy_po4
            * f_low_np
            * f_cy_light
            * f_temp
            * cy_sub
    } else {
        0.0
    };
    // High flow peels cyanobacteria mats away rapidly
    let l_cyano = cyano::LOSS_PER_DAY + cyano::LOSS_PEELED * (1.0 - f_stagnant);

    // Instantaneous diurnal photosynthesis - dark respiration (mol O2 / m^2 / day at 100% cover)
    let inst_par = peak_par * light_mult;
    let net_o2 = |fastest: f32, half: f32, burnt: f32| fastest * monod(inst_par, half) - burnt;
    let p_diat = net_o2(
        diatoms::PHOTOSYNTHESIS,
        diatoms::HALF_LIGHT,
        diatoms::RESPIRATION,
    ) * f_temp
        * f_dbl;
    let p_turf = net_o2(turf::PHOTOSYNTHESIS, turf::HALF_LIGHT, turf::RESPIRATION) * f_temp * f_dbl;
    let p_cyano = net_o2(cyano::PHOTOSYNTHESIS, cyano::HALF_LIGHT, cyano::RESPIRATION) * f_temp;

    PatchAlgaeRates {
        growth_per_day: [g_diat, g_turf, g_cyano],
        loss_per_day: [l_diat, l_turf, l_cyano],
        net_o2_mol_m2_day: [p_diat, p_turf, p_cyano],
    }
}

/// Depth (m) below which nothing burrows.
const DEEPEST_BURROW_M: f32 = 0.075;
/// Mixing of porewater at the top of the sand (`m^2/s`) by a full stock of small animals, and by snails.
/// Typical for coral sand: 1 to 5e-9.
const MIXING_BY_ANIMALS: f32 = 3.2e-9;
const MIXING_BY_SNAILS: f32 = 4.5e-9;
/// The most small animals and stirring by snails that count, relative to a full stock.
pub(crate) const MOST_ANIMALS: f32 = 1.5;
pub(crate) const MOST_SNAILS: f32 = 2.0;

/// Compute vertical bioturbation diffusivity (`m^2/s`) in the Jaubert sand bed from local
/// meiofauna density (`0..1`), depth below the sand surface (`m`), and transient sand-snail
/// burrowing activity (`0..1`).
///
/// Decays exponentially with depth (`ANIMAL_REACH_M`, `SNAIL_REACH_M`) so healthy meiofauna & Cerith/Nassarius
/// snails gently aerate and turn over the upper `0-4 cm` while preserving the deep hypoxic
/// denitrification zone and plenum below!
#[inline]
pub fn bioturbation_diffusivity_m2_s(
    infauna_density: f32,
    depth_below_top_m: f32,
    snail_stir: f32,
) -> f32 {
    if !(0.0..=DEEPEST_BURROW_M).contains(&depth_below_top_m) {
        return 0.0;
    }
    let atten_infauna = (-depth_below_top_m / ANIMAL_REACH_M).exp();
    let atten_snail = (-depth_below_top_m / SNAIL_REACH_M).exp();
    let d_inf = infauna_density.clamp(0.0, MOST_ANIMALS) * MIXING_BY_ANIMALS * atten_infauna;
    let d_snl = snail_stir.clamp(0.0, MOST_SNAILS) * MIXING_BY_SNAILS * atten_snail;
    d_inf + d_snl
}

/// O'Connor & Harvey (2008), for [`interfacial_mixing_ratio`]: factor, exponent of the Peclet number,
/// and the least `Re* Pe_K^(6/5)` at which the current mixes better than diffusion.
const MIXING_FACTOR: f32 = 5.0e-4;
const MIXING_EXPONENT: f32 = 1.2;
const MIXING_ONSET: f32 = 2000.0;

/// Effective interfacial diffusivity relative to molecular diffusion, `D_e / D_m`, where flow over
/// a permeable bed mixes the top of its porewater (O'Connor & Harvey 2008):
/// `5e-4 Re* Pe_K^(6/5)`, molecular below `Re* Pe_K^(6/5) = 2000`.
#[inline]
pub fn interfacial_mixing_ratio(
    shear_velocity_ms: f32,
    roughness_m: f32,
    permeability_m2: f32,
    d_mol_m2_s: f32,
    nu_m2_s: f32,
) -> f32 {
    let re = shear_velocity_ms * roughness_m / nu_m2_s;
    let pe = shear_velocity_ms * permeability_m2.sqrt() / d_mol_m2_s;
    let x = re * pe.max(0.0).powf(MIXING_EXPONENT);
    if x < MIXING_ONSET {
        1.0
    } else {
        MIXING_FACTOR * x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detritus_traps_in_low_shear_and_resuspends_in_high_shear() {
        let low = detritus_settling_factor(0.9, 0.001, 0.008);
        let high = detritus_settling_factor(0.9, 0.015, 0.008);
        let overhang = detritus_settling_factor(-0.5, 0.001, 0.008);
        assert!(low > 0.5 && high == 0.0 && overhang == 0.0);
        assert_eq!(detritus_resuspension_per_day(0.010, 0.024), 0.0);
        assert!(detritus_resuspension_per_day(0.060, 0.024) > 1.0);
    }

    #[test]
    fn cyano_prefers_low_flow_detrital_dead_zones() {
        let dead_zone = eval_patch_algae_rates(
            85.0, 0.25, 1.0, 0.01, 0.0015, 6.0, 4.0, 0.0005, 0.003, 25.5, false, false,
        );
        let brisk_flow = eval_patch_algae_rates(
            85.0, 0.25, 1.0, 0.01, 0.0015, 6.0, 4.0, 0.018, 0.0005, 25.5, false, false,
        );
        assert!(
            dead_zone.growth_per_day[ALGAE_CYANO] > brisk_flow.growth_per_day[ALGAE_CYANO] * 5.0
        );
        assert!(brisk_flow.loss_per_day[ALGAE_CYANO] > dead_zone.loss_per_day[ALGAE_CYANO] * 3.0);
    }
}
