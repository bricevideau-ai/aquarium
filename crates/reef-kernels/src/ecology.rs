//! Pure `no_std`-friendly Phase 3 ecological kernels:
//! - Shear-governed detritus settling, resuspension & stoichiometric mineralization
//! - 3-guild lower algae succession (Diatoms, Green Film/Turf, Red Cyanobacteria)
//! - Meiofauna & snail bioturbation diffusivity profile for the Jaubert sand bed

use crate::chem::{D_MOL, SP_NO3, SP_O2, SP_PO4};
use crate::granular::{ANIMAL_REACH_M, SNAIL_REACH_M};
use crate::rates::monod;
use crate::seawater::REFERENCE_TEMP_C;
use crate::units::SECONDS_PER_DAY;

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
    /// Part of the nitrogen of new cyanobacteria that they take from the air.
    pub fixed_n: f32,
    /// Organic carbon that a full cover of cyanobacteria leaks (`mol C/m^2/day`).
    pub leaked_c: f32,
}

/// What the algae on a patch find to eat, and how much of it is in them.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlgaeFood {
    /// Ammonium, nitrate and phosphate in the water (`mol/m^3`).
    pub tan: f32,
    pub no3: f32,
    pub po4: f32,
    /// Oxygen in the water (`mol/m^3`).
    pub o2: f32,
    /// Nitrogen (as ammonium) and phosphate that waste on the patch gives off (`mol/m^2/day`).
    pub rotting: [f32; 2],
    /// Iron that reaches the patch from the sand and the water (`umol/m^2/day`).
    pub iron: f32,
    /// Nitrogen and phosphorus (`mol/m^2`) in a full cover of each guild.
    pub held: [[f32; 2]; N_ALGAE_TYPES],
    /// Cover of each guild.
    pub cover: [f32; N_ALGAE_TYPES],
}

/// How much faster algae exchange nutrients with the water than a smooth wall does: with it, water at
/// 5 cm/s brings the 1.6e-5 m/s measured on reef rubble (`docs/sources/algae.md`).
const ROUGH: f32 = 8.0;
/// Carbon per nitrogen in algae.
const C_TO_N: f32 = 6.6;
/// Thinnest still layer (m).
const THINNEST_M: f32 = 1e-4;

/// Concentration (`mol/m^3`) at a surface that gets `v` (m/day) from water at `water`, on which waste
/// gives off `rotting` and algae take up at most `demand` (`mol/m^2/day`), half of it at `half`.
#[inline]
fn at_surface(water: f32, v: f32, rotting: f32, demand: f32, half: f32) -> f32 {
    let supply = v * water.max(0.0) + rotting;
    let b = v * half + demand - supply;
    let root = (b * b + 4.0 * v * half * supply).sqrt();
    // Of the two forms of the root, the one that does not subtract like numbers
    if b > 0.0 {
        2.0 * half * supply / (b + root)
    } else {
        (root - b) / (2.0 * v)
    }
}

/// How far from the reference temperature (C) films and turf grow at `1/e` of their best (assumed).
const TEMP_WIDTH_C: f32 = 5.0;
/// Breathing through the still layer of water on a surface: the part that does not need the water to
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
    /// Thin seaweeds grow at half speed with 0.36 to 0.75 umol/L of ammonium, or 0.13 to 1.45 of
    /// nitrate (Pedersen & Borum 1997).
    pub const HALF_N: f32 = 0.0006;
    /// *Ceramium* grows at its fullest from 0.42 umol/L (Pedersen et al. 2010); half speed at a
    /// quarter of that is assumed.
    pub const HALF_P: f32 = 0.0001;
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
    /// *Roseofilum* from reef corals gains 0.21 a day in half a day of light (Buerger et al. 2016),
    /// *Lyngbya* 0.42 in constant light (Franco et al.).
    pub const GROWTH_PER_DAY: f32 = 0.25;
    pub const LEAST_LIGHT: f32 = 3.0;
    /// For growth and for photosynthesis, which feeds it. *Phormidium* from corals makes the most from 28
    /// up (Richardson & Kuta 2003), and *Lyngbya* grows best at 20 to 45.
    pub const HALF_LIGHT: f32 = 18.0;
    /// *Lyngbya* grows no faster above 0.18 umol/L (Elmetri & Bell 2004); a third of that is taken as
    /// the half.
    pub const HALF_P: f32 = 0.00006;
    /// Nitrogen in the water that already replaces half of what it can of the fixed (at most: 0.5
    /// umol/L replaced all it could in *Crocosphaera*, Garcia & Hutchins 2014).
    pub const HALF_N: f32 = 0.0002;
    /// Part of the need that nitrate covers at most (0.40 in bright light, 0.61 in dim light, same).
    /// Ammonium covers all of it (assumed).
    pub const NITRATE_COVERS: f32 = 0.5;
    /// Growth on nitrogen from the air alone, relative to growth with nitrate: 0.68 against 0.87 a day
    /// (same).
    pub const ON_AIR: f32 = 0.78;
    /// Growth with only the iron of reef water, relative to growth with plenty: mats in the sea gained 9%
    /// a day, and 18% with iron added (Ahern et al. 2007), losses added back.
    pub const WITHOUT_IRON: f32 = 0.58;
    /// Iron they need (`umol` per `mol C`) on ammonium, and what fixing nitrogen adds (Kustka et al. 2003).
    pub const IRON: f32 = 8.0;
    pub const IRON_TO_FIX: f32 = 30.0;
    /// Oxygen that a closed mat and what lies in it use at night (`mol/m^2/day`): 3.3 mmol an hour on a
    /// reef (Brocke et al. 2015).
    pub const NIGHT_O2: f32 = 0.079;
    /// Part of the day without light.
    pub const NIGHT: f32 = 0.5;
    /// Iron in waste (`umol` per `mol C`), as in fish feed.
    pub const WASTE_IRON: f32 = 54.0;
    /// Growth on glass relative to that on sand and rock.
    pub const ON_GLASS: f32 = 0.35;
    /// Loss per day, what a strong current tears off, and the shear that tears off half of that.
    pub const LOSS_PER_DAY: f32 = 0.055;
    pub const LOSS_PEELED: f32 = 0.45;
    pub const HALF_SHEAR_PA: f32 = 0.17;
    /// Photosynthesis and respiration at full cover (`mol O2/m^2/day`).
    pub const PHOTOSYNTHESIS: f32 = 0.18;
    /// Part of it that leaks out as dissolved carbon: mats on a reef gave off 1.4 mmol C/m^2/h by day and
    /// 3.5 by night, and made 8.8 of oxygen by day and used 3.3 by night (Brocke et al. 2015).
    pub const LEAKS: f32 = 0.40;
    pub const RESPIRATION: f32 = 0.035;
}

/// Growth, loss and photosynthesis of the three guilds of low algae on a patch.
///
/// Each grows as fast as light, warmth, the ground and the scarcer of nitrogen and phosphate let it.
/// All find the same water at the surface: what comes from the tank through the still layer, and what
/// waste gives off there, less what they take up together. They differ in how much they need of each,
/// in how well they hold on, and in that cyanobacteria can take nitrogen from the air, at a price.
/// Who wins is not set anywhere.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn eval_patch_algae_rates(
    peak_par: f32,
    red_blue_ratio: f32,
    light_mult: f32,
    food: &AlgaeFood,
    silicate_umol_l: f32,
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
    let lit = |least: f32| if peak_par > least { f_temp } else { 0.0 };

    // Growth with all the nitrogen and phosphate they can use
    let f_si = monod(silicate_umol_l.max(0.0), diatoms::HALF_SILICATE);
    let red = turf::WITHOUT_RED + turf::RED * red_blue_ratio.clamp(0.0, 1.0);
    let fed = [
        diatoms::GROWTH_PER_DAY
            * f_si
            * light(diatoms::HALF_LIGHT)
            * lit(diatoms::LEAST_LIGHT)
            * ground(diatoms::ON),
        turf::GROWTH_PER_DAY
            * light(turf::HALF_LIGHT)
            * red
            * lit(turf::LEAST_LIGHT)
            * ground(turf::ON),
        cyano::GROWTH_PER_DAY
            * light(cyano::HALF_LIGHT)
            * lit(cyano::LEAST_LIGHT)
            * ground([1.0, cyano::ON_GLASS, 1.0]),
    ];

    // What reaches them of each
    let brought = |sp: usize| ROUGH * D_MOL[sp] / dbl_m.max(THINNEST_M) * SECONDS_PER_DAY;
    let find = |x: usize, sp: usize, water: f32, halves: [f32; N_ALGAE_TYPES]| {
        let mut demand = 0.0;
        let mut half = 0.0;
        for a in 0..N_ALGAE_TYPES {
            let d = food.held[a][x] * food.cover[a] * fed[a];
            demand += d;
            half += d * halves[a];
        }
        let half = if demand > 0.0 {
            half / demand
        } else {
            halves[0]
        };
        at_surface(water, brought(sp), food.rotting[x], demand, half)
    };
    let din = find(
        0,
        SP_NO3,
        food.tan + food.no3,
        [diatoms::HALF_N, turf::HALF_N, cyano::HALF_N],
    );
    let po4 = find(
        1,
        SP_PO4,
        food.po4,
        [diatoms::HALF_P, turf::HALF_P, cyano::HALF_P],
    );

    // Diatoms wash off under strong shear and die once silicate runs low
    let f_diat = monod(din, diatoms::HALF_N).min(monod(po4, diatoms::HALF_P));
    let l_diat = diatoms::LOSS_PER_DAY
        + diatoms::LOSS_STARVED * (1.0 - f_si)
        + (wall_shear_pa / diatoms::SHEAR_PA).min(diatoms::MOST_WASHED_OFF);

    let f_turf = monod(din, turf::HALF_N).min(monod(po4, turf::HALF_P));
    let l_turf = turf::LOSS_PER_DAY + turf::LOSS_STARVED * (1.0 - f_turf);

    // Cyanobacteria take what nitrogen the water has and fix the rest, which slows them down
    let from_waste = food.rotting[0] / brought(SP_NO3);
    let tan = din * (food.tan + from_waste) / (food.tan + food.no3 + from_waste).max(1e-9);
    let on_tan = monod(tan, cyano::HALF_N);
    let on_no3 = cyano::NITRATE_COVERS * monod(din - tan, cyano::HALF_N);
    let fixed_n = (1.0 - on_tan) * (1.0 - on_no3);
    let iron_need = food.cover[ALGAE_CYANO]
        * fed[ALGAE_CYANO]
        * food.held[ALGAE_CYANO][0]
        * C_TO_N
        * (cyano::IRON + cyano::IRON_TO_FIX * fixed_n);
    // Where less oxygen gets through the still layer at night than a mat uses, there is none left below
    // it, and the waste there gives up its iron. A mat is smooth, so without `ROUGH`
    let night_o2 = D_MOL[SP_O2] / dbl_m.max(THINNEST_M) * SECONDS_PER_DAY * food.o2;
    let airless = (1.0 - night_o2 / cyano::NIGHT_O2).clamp(0.0, 1.0);
    let iron = food.iron
        + food.cover[ALGAE_CYANO]
            * food.rotting[0]
            * C_TO_N
            * cyano::WASTE_IRON
            * cyano::NIGHT
            * airless;
    let f_iron =
        cyano::WITHOUT_IRON + (1.0 - cyano::WITHOUT_IRON) * (iron / iron_need.max(1e-9)).min(1.0);
    let f_cyano = (1.0 - (1.0 - cyano::ON_AIR) * fixed_n) * monod(po4, cyano::HALF_P) * f_iron;
    let l_cyano = cyano::LOSS_PER_DAY
        + cyano::LOSS_PEELED * monod(wall_shear_pa.powi(2), cyano::HALF_SHEAR_PA.powi(2));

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
        leaked_c: cyano::LEAKS
            * cyano::PHOTOSYNTHESIS
            * monod(inst_par, cyano::HALF_LIGHT)
            * f_temp
            * f_dbl,
        growth_per_day: [fed[0] * f_diat, fed[1] * f_turf, fed[2] * f_cyano],
        loss_per_day: [l_diat, l_turf, l_cyano],
        net_o2_mol_m2_day: [p_diat, p_turf, p_cyano],
        fixed_n,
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

    /// Growth less loss of turf and cyanobacteria on a rock with a little of each.
    fn gains(tan: f32, no3: f32, po4: f32, waste_g_m2: f32, shear_pa: f32) -> [f32; 2] {
        gains_with_iron(tan, no3, po4, waste_g_m2, shear_pa, 10.0)
    }

    fn gains_with_iron(
        tan: f32,
        no3: f32,
        po4: f32,
        waste_g_m2: f32,
        shear_pa: f32,
        iron: f32,
    ) -> [f32; 2] {
        let dp = DetritusParams::default();
        let rots = waste_g_m2 * dp.k_mineral_per_day;
        let held = [7e-3, 4.6e-4].map(|x: f32| x);
        let food = AlgaeFood {
            tan,
            no3,
            po4,
            iron,
            o2: 0.2,
            rotting: [rots * dp.mol_n_per_g, rots * dp.mol_p_per_g],
            held: [held, held.map(|x| 4.0 * x), held.map(|x| 2.3 * x)],
            cover: [0.0, 0.1, 0.1],
        };
        let r = eval_patch_algae_rates(
            85.0, 0.25, 1.0, &food, 6.0, shear_pa, 0.0015, 25.5, false, false,
        );
        [ALGAE_TURF, ALGAE_CYANO].map(|a| r.growth_per_day[a] - r.loss_per_day[a])
    }

    #[test]
    fn cyanobacteria_outgrow_turf_without_nitrogen_and_not_with_plenty() {
        let [turf, cyano] = gains(0.0, 0.0002, 0.001, 0.0, 0.0005);
        assert!(turf < 0.0 && cyano > 0.05, "poor: {turf} {cyano}");
        let [turf_rich, cyano_rich] = gains(0.003, 0.08, 0.001, 0.0, 0.0005);
        assert!(
            turf_rich > 0.05 && turf_rich - turf > 2.0 * (cyano_rich - cyano),
            "rich: {turf_rich} {cyano_rich}, poor: {turf} {cyano}"
        );
    }

    #[test]
    fn a_current_tears_mats_off_and_waste_feeds_them() {
        let calm = gains(0.0, 0.0002, 0.00002, 0.0, 0.0005)[1];
        assert!(gains(0.0, 0.0002, 0.00002, 4.0, 0.0005)[1] > calm + 0.03);
        assert!(gains(0.0, 0.0002, 0.001, 0.0, 0.2)[1] < 0.0);
    }

    #[test]
    fn iron_makes_mats_grow_faster() {
        let gain = |iron: f32| gains_with_iron(0.0, 0.0002, 0.001, 0.0, 0.0005, iron);
        let ([turf_poor, poor], [turf, rich]) = (gain(0.0), gain(10.0));
        assert_eq!(turf_poor, turf);
        assert!(poor < 0.6 * rich && poor < gain(0.05)[1], "{poor} {rich}");
    }

    #[test]
    fn waste_under_a_mat_gives_up_iron_only_in_still_water() {
        let food = AlgaeFood {
            o2: 0.2,
            no3: 0.01,
            po4: 0.002,
            rotting: [2e-3, 1e-4],
            held: [[0.022, 1e-3]; 3],
            cover: [0.0, 0.0, 0.5],
            ..Default::default()
        };
        let grows = |dbl: f32, food: &AlgaeFood| {
            eval_patch_algae_rates(85.0, 0.25, 1.0, food, 6.0, 0.0005, dbl, 25.5, false, false)
                .growth_per_day[ALGAE_CYANO]
        };
        let with_iron = AlgaeFood { iron: 10.0, ..food };
        assert!((grows(3e-4, &with_iron) / grows(3e-4, &food) - 1.0 / 0.58).abs() < 0.01);
        assert!(grows(3e-3, &with_iron) / grows(3e-3, &food) < 1.3);
    }

    #[test]
    fn what_reaches_a_surface_is_what_leaves_it() {
        for (water, rotting, demand) in [(1e-3, 0.0, 1e-3), (0.0, 1e-4, 1e-3), (0.05, 1e-4, 1e-5)] {
            let (v, half) = (0.5, 2e-4);
            let c = at_surface(water, v, rotting, demand, half);
            let left = v * (water - c) + rotting - demand * c / (half + c);
            assert!(
                c > 0.0 && left.abs() < 1e-3 * (v * water + rotting),
                "{c} {left}"
            );
        }
    }
}
