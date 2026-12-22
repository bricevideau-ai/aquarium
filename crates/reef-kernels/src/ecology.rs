//! Pure `no_std`-friendly Phase 3 ecological kernels:
//! - Shear-governed detritus settling, resuspension & stoichiometric mineralization
//! - 3-guild lower algae succession (Diatoms, Green Film/Turf, Red Cyanobacteria)
//! - Meiofauna & snail bioturbation diffusivity profile for the Jaubert sand bed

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

/// Dimensionless local settling affinity in `[0, 1]` from patch upward normal and wall shear stress.
/// Upward-facing low-shear crevices and quiet sand pockets trap particulates; steep overhangs and
/// high-shear pump jets sweep detritus away.
#[inline]
pub fn detritus_settling_factor(norm_y: f32, wall_shear_pa: f32, tau_deposit_pa: f32) -> f32 {
    if norm_y <= 0.12 {
        return 0.0;
    }
    let up_w = ((norm_y - 0.12) / 0.88).clamp(0.0, 1.0);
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
    (excess * 1.8).min(8.0)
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
    let dt_t = (temp_c - 25.5) / 5.0;
    let f_temp = (-dt_t * dt_t).exp();
    let f_dbl = 0.40 + 0.60 / (1.0 + dbl_m / 0.0020);

    // 1. Golden-brown Diatoms (Navicula / Nitzschia-like): moderate light, silicate-gated
    let f_si = silicate_umol_l.max(0.0) / (4.5 + silicate_umol_l.max(0.0));
    let f_diat_light = (peak_par / (28.0 + peak_par)).clamp(0.0, 1.0);
    let f_diat_nut = (din_mol_m3 / (0.004 + din_mol_m3)) * (po4_mol_m3 / (0.00012 + po4_mol_m3));
    let diat_sub = if is_sand {
        1.25
    } else if is_glass {
        0.70
    } else {
        0.95
    };
    let g_diat = if peak_par > 4.0 {
        0.58 * f_si * f_diat_light * (0.35 + 0.65 * f_diat_nut) * f_temp * f_dbl * diat_sub
    } else {
        0.0
    };
    // Diatoms wash off slightly under strong shear and senesce once silicate drops low
    let l_diat = 0.065 + 0.055 * (1.0 - f_si) + (wall_shear_pa / 0.06).min(0.18);

    // 2. Green Film / Hair Turf Algae (Derbesia / Ulva-like): high PAR + red spectrum + NO3/PO4
    let f_turf_light = (peak_par / (70.0 + peak_par)).clamp(0.0, 1.0)
        * (0.78 + 0.35 * red_blue_ratio.clamp(0.0, 1.0));
    let f_turf_din = din_mol_m3 / (0.018 + din_mol_m3); // responds strongly when NO3 > ~1-2 mg/L
    let f_turf_po4 = po4_mol_m3 / (0.00045 + po4_mol_m3); // responds strongly when PO4 > ~0.04 mg/L
    let turf_sub = if is_sand {
        0.18
    } else if is_glass {
        0.55
    } else {
        1.15
    };
    let g_turf = if peak_par > 12.0 {
        0.46 * f_turf_light * f_turf_din * f_turf_po4 * f_temp * f_dbl * turf_sub
    } else {
        0.0
    };
    let l_turf = 0.028 + 0.020 * (1.0 - f_turf_din * f_turf_po4);

    // 3. Red Cyanobacteria Mat (Oscillatoria / Spirulina-like): low shear + benthic detritus + PO4
    //    Can fix N2, so thrives even when DIN is low if PO4 + organic detritus accumulate in dead zones!
    let f_stagnant = 1.0 / (1.0 + (wall_shear_pa / 0.0032).powi(2));
    let f_det = detritus_g_m2 / (1.8 + detritus_g_m2);
    let f_cy_po4 = po4_mol_m3 / (0.00028 + po4_mol_m3);
    // Low N:P ratio gives N2-fixing cyano a competitive edge
    let np_ratio = din_mol_m3 / po4_mol_m3.max(1e-5);
    let f_low_np = 0.60 + 0.55 / (1.0 + (np_ratio / 12.0).powi(2));
    let f_cy_light = (peak_par / (18.0 + peak_par)).clamp(0.0, 1.0);
    let cy_sub = if is_glass { 0.35 } else { 1.0 };
    let g_cyano = if peak_par > 3.0 {
        0.52 * f_stagnant
            * (0.20 + 0.80 * f_det)
            * f_cy_po4
            * f_low_np
            * f_cy_light
            * f_temp
            * cy_sub
    } else {
        0.0
    };
    // High flow peels cyanobacteria mats away rapidly
    let l_cyano = 0.055 + 0.45 * (1.0 - f_stagnant);

    // Instantaneous diurnal photosynthesis - dark respiration (mol O2 / m^2 / day at 100% cover)
    let inst_par = peak_par * light_mult;
    let p_diat = (0.14 * (inst_par / (28.0 + inst_par)) - 0.028) * f_temp * f_dbl;
    let p_turf = (0.26 * (inst_par / (65.0 + inst_par)) - 0.042) * f_temp * f_dbl;
    let p_cyano = (0.18 * (inst_par / (22.0 + inst_par)) - 0.035) * f_temp;

    PatchAlgaeRates {
        growth_per_day: [g_diat, g_turf, g_cyano],
        loss_per_day: [l_diat, l_turf, l_cyano],
        net_o2_mol_m2_day: [p_diat, p_turf, p_cyano],
    }
}

/// Compute vertical bioturbation diffusivity (`m^2/s`) in the Jaubert sand bed from local
/// meiofauna density (`0..1`), depth below the sand surface (`m`), and transient sand-snail
/// burrowing activity (`0..1`).
///
/// Decays exponentially with depth (`tau_z = 2.0 cm`) so healthy meiofauna & Cerith/Nassarius
/// snails gently aerate and turn over the upper `0-4 cm` while preserving the deep hypoxic
/// denitrification zone and plenum below!
#[inline]
pub fn bioturbation_diffusivity_m2_s(
    infauna_density: f32,
    depth_below_top_m: f32,
    snail_stir: f32,
) -> f32 {
    if !(0.0..=0.075).contains(&depth_below_top_m) {
        return 0.0;
    }
    let atten_infauna = (-depth_below_top_m / 0.022).exp();
    let atten_snail = (-depth_below_top_m / 0.012).exp();
    // Typical coral-sand meiofauna biodiffusion D_b ~ 1-5e-9 m^2/s in upper oxic horizon
    let d_inf = infauna_density.clamp(0.0, 1.5) * 3.2e-9 * atten_infauna;
    let d_snl = snail_stir.clamp(0.0, 2.0) * 4.5e-9 * atten_snail;
    d_inf + d_snl
}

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
    let x = re * pe.max(0.0).powf(1.2);
    if x < 2000.0 {
        1.0
    } else {
        5.0e-4 * x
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
