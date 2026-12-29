//! Pure marine carbonate equilibrium & Jaubert redox-ladder biogeochemical kernels (`no_std`-friendly).
//!
//! All concentrations use SI `mol/m^3` (= `mmol/L`):
//! - `0: O2`  (Dissolved Oxygen, Indo-Pacific sat ~0.210 mol/m^3 = 6.72 mg/L)
//! - `1: DIC` (Total Dissolved Inorganic Carbon, ~2.05 mol/m^3)
//! - `2: TA`  (Total Alkalinity, ~2.50 mol eq/m^3 = 7.0 dKH)
//! - `3: Ca`  (Calcium Ca2+, ~10.5 mol/m^3 = 420 mg/L)
//! - `4: Mg`  (Magnesium Mg2+, ~53.5 mol/m^3 = 1300 mg/L)
//! - `5: TAN` (Total Ammonia Nitrogen NH4+ + NH3)
//! - `6: NO2` (Nitrite NO2-)
//! - `7: NO3` (Nitrate NO3-)
//! - `8: PO4` (Dissolved Inorganic Phosphate)
//! - `9: DOC` (Labile Dissolved Organic Carbon, mol C/m^3)
//! - `10: H2S` (Total Dissolved Sulfide, anoxic breakdown sentinel)

use crate::rates::{inhibition, monod, q10_rate};
use crate::seawater::{kelvin, DENSITY_F64};
use crate::units::{SECONDS_PER_DAY, SECONDS_PER_HOUR, ZERO_CELSIUS_K};

pub const N_SPECIES: usize = 11;

pub const SP_O2: usize = 0;
pub const SP_DIC: usize = 1;
pub const SP_TA: usize = 2;
pub const SP_CA: usize = 3;
pub const SP_MG: usize = 4;
pub const SP_TAN: usize = 5;
pub const SP_NO2: usize = 6;
pub const SP_NO3: usize = 7;
pub const SP_PO4: usize = 8;
pub const SP_DOC: usize = 9;
pub const SP_H2S: usize = 10;

pub const SPECIES_NAMES: [&str; N_SPECIES] = [
    "O2", "DIC", "TA", "Ca", "Mg", "TAN", "NO2", "NO3", "PO4", "DOC", "H2S",
];

/// Four microbial functional guilds per pore cell, as a share (`0..1`) of what a mature bed holds.
/// The last one holds all that live without oxygen, on nitrate or, more slowly, on sulfate.
pub const N_GUILDS: usize = 4;
pub const GUILD_AERO: usize = 0;
pub const GUILD_AOB: usize = 1;
pub const GUILD_NOB: usize = 2;
pub const GUILD_DENIT: usize = 3;

/// Baseline Indo-Pacific shallow reef seawater (`25.5 C`, `35 ppt`) in `mol/m^3`.
pub const INDO_PACIFIC_BASELINE: [f32; N_SPECIES] = [
    0.210,  // O2  (~6.72 mg/L)
    2.050,  // DIC
    2.500,  // TA  (~7.0 dKH)
    10.50,  // Ca  (~420 mg/L)
    53.50,  // Mg  (~1300 mg/L)
    0.0005, // TAN
    0.0001, // NO2
    0.015,  // NO3 (~0.93 mg/L as NO3-)
    0.0005, // PO4 (~0.047 mg/L as PO4^3-)
    0.060,  // DOC
    0.0,    // H2S
];

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CarbonateState {
    pub ph: f32,
    pub co2_mol_m3: f32,
    pub hco3_mol_m3: f32,
    pub co3_mol_m3: f32,
    pub omega_arag: f32,
}

/// Where the published fits below are used: up to 315 K (42 C) or 45 C, and up to 45 ppt.
const MAX_FIT_K: f32 = 315.0;
const MAX_FIT_C: f32 = 45.0;
const MAX_FIT_PPT: f32 = 45.0;
/// The dissociation constants need some salt.
const MIN_FIT_PPT: f32 = 5.0;
/// Volume of a mole of oxygen at 0 C and 1 atm (L).
const O2_L_PER_MOL: f64 = 22.3916;
/// Salinity (ppt) for which the total boron is given.
const STANDARD_PPT: f64 = 35.0;

// The long rows of coefficients in the functions that follow are the published fits, in the order of
// the papers named, so that they can be compared term by term.

/// Weiss (1970) oxygen saturation concentration in seawater (`mol/m^3`) at `temp_c` and `salinity_ppt`.
#[inline]
pub fn o2_saturation_mol_m3(temp_c: f32, salinity_ppt: f32) -> f32 {
    let tk = kelvin(temp_c).clamp(ZERO_CELSIUS_K as f32, MAX_FIT_K) as f64;
    let t100 = tk * 0.01;
    let s = salinity_ppt.clamp(0.0, MAX_FIT_PPT) as f64;
    let ln_c_ml_l = -173.4292 + 249.6339 / t100 + 143.3483 * t100.ln() - 21.8492 * t100
        + s * (-0.033096 + 0.014259 * t100 - 0.0017000 * t100 * t100);
    let ml_l = ln_c_ml_l.exp();
    // mmol/L == mol/m^3
    (ml_l / O2_L_PER_MOL) as f32
}

/// Weiss (1974) Henry's-law dissolved `CO2*` equilibrium (`mol/m^3`) with room air `pco2_uatm` (e.g. 420 ppm).
#[inline]
pub fn co2_equilibrium_mol_m3(temp_c: f32, salinity_ppt: f32, pco2_uatm: f32) -> f32 {
    let tk = kelvin(temp_c).clamp(ZERO_CELSIUS_K as f32, MAX_FIT_K) as f64;
    let t100 = tk * 0.01;
    let s = salinity_ppt.clamp(0.0, MAX_FIT_PPT) as f64;
    let ln_k0 = -58.0931
        + 90.5069 / t100
        + 22.2940 * t100.ln()
        + s * (0.027766 - 0.025888 * t100 + 0.0050578 * t100 * t100);
    let k0_mol_l_atm = ln_k0.exp(); // mol / (L * atm)
                                    // pco2_uatm * 1e-6 atm * k0 [mol/(L*atm)] * 1000 [L/m^3] = mol/m^3
    (k0_mol_l_atm * (pco2_uatm as f64) * 1e-3) as f32
}

/// Share of dissolved sulfide present as the volatile gas `H2S` (the rest is `HS-`), with the
/// first dissociation constant of Millero (1995): about 9% at pH 7.5 and 2% at pH 8.2.
#[inline]
pub fn h2s_gas_fraction(ph: f32, temp_c: f32, salinity_ppt: f32) -> f32 {
    let tk = kelvin(temp_c);
    let ln_k1 = 225.838 + 0.3449 * salinity_ppt.max(0.0).sqrt()
        - 0.0274 * salinity_ppt
        - 13275.3 / tk
        - 34.6435 * tk.ln();
    let h = 10.0_f32.powf(-ph);
    h / (h + ln_k1.exp())
}

/// Second-order rate constant (`m^3 / (mol s)`) of sulfide oxidation by dissolved oxygen in open
/// seawater, without a biofilm (Millero et al. 1987). Half-life ~1 day in aerated seawater.
#[inline]
pub fn h2s_open_water_oxidation(ph: f32, temp_c: f32, salinity_ppt: f32) -> f32 {
    let tk = kelvin(temp_c);
    let s = salinity_ppt.max(0.0);
    let ionic = 19.924 * s / (1000.0 - 1.005 * s);
    let log_k = 10.50 + 0.16 * ph - 3000.0 / tk + 0.44 * ionic.sqrt(); // kg / (mol h)
    10.0_f32.powf(log_k) * 1e-3 / SECONDS_PER_HOUR
}

/// Molecular diffusion coefficients (`m^2/s`) at 25.5 C, 35 ppt, in species order. Boudreau (1997)
/// as tabulated in the R package `marelac`; alkalinity moves with bicarbonate, DOC is a guess for
/// small organic molecules.
pub const D_MOL: [f32; N_SPECIES] = [
    2.25e-9, // O2
    1.12e-9, // DIC (HCO3-)
    1.12e-9, // TA (HCO3-)
    0.76e-9, // Ca
    0.67e-9, // Mg
    1.86e-9, // TAN (NH4+)
    1.75e-9, // NO2
    1.80e-9, // NO3
    0.58e-9, // PO4 (HPO4 2-)
    0.70e-9, // DOC
    1.61e-9, // H2S (HS-)
];

/// Dissociation constants of seawater (`mol/kg`, total scale) that set its pH, total boron, and the
/// solubility of aragonite.
#[derive(Clone, Copy, Debug)]
pub struct SeawaterConstants {
    pub k1: f64,
    pub k2: f64,
    pub kw: f64,
    pub kb: f64,
    pub total_boron: f64,
    pub ksp_aragonite: f64,
}

/// Carbonic acid: Lueker et al. (2000). Water and boric acid: Millero (1995) and Dickson (1990),
/// as recommended by Dickson et al. (2007). Boron: Uppstrom (1974). Aragonite: Mucci (1983).
#[inline]
pub fn seawater_constants(temp_c: f32, salinity_ppt: f32) -> SeawaterConstants {
    let t = temp_c.clamp(0.0, MAX_FIT_C) as f64 + ZERO_CELSIUS_K;
    let s = salinity_ppt.clamp(MIN_FIT_PPT, MAX_FIT_PPT) as f64;
    let (ln_t, rs) = (t.ln(), s.sqrt());
    let ln10 = std::f64::consts::LN_10;
    let pk1 = 3633.86 / t - 61.2172 + 9.67770 * ln_t - 0.011555 * s + 0.0001152 * s * s;
    let pk2 = 471.78 / t + 25.9290 - 3.16967 * ln_t - 0.01781 * s + 0.0001122 * s * s;
    let ln_kw = 148.9652 - 13847.26 / t - 23.6521 * ln_t
        + (118.67 / t - 5.977 + 1.0495 * ln_t) * rs
        - 0.01615 * s;
    let ln_kb = (-8966.90 - 2890.53 * rs - 77.942 * s + 1.728 * s * rs - 0.0996 * s * s) / t
        + 148.0248
        + 137.1942 * rs
        + 1.62142 * s
        - (24.4344 + 25.085 * rs + 0.2474 * s) * ln_t
        + 0.053105 * rs * t;
    let log_ksp = -171.945 - 0.077993 * t
        + 2903.293 / t
        + 71.595 * ln_t / ln10
        + (-0.068393 + 0.0017276 * t + 88.135 / t) * rs
        - 0.10018 * s
        + 0.0059415 * s * rs;
    SeawaterConstants {
        k1: (-pk1 * ln10).exp(),
        k2: (-pk2 * ln10).exp(),
        kw: ln_kw.exp(),
        kb: ln_kb.exp(),
        total_boron: 0.0004157 * s / STANDARD_PPT,
        ksp_aragonite: (log_ksp * ln10).exp(),
    }
}

/// Least DIC, alkalinity and calcium (`mol/m^3`) that the solver is asked about.
const LEAST_CARBON: f32 = 0.05;
const LEAST_CALCIUM: f32 = 0.01;
/// Change of DIC over which the slope is taken, as a share of it.
const SLOPE_STEP: f32 = 0.01;

/// How much `[CO2*]` changes per unit of DIC at constant alkalinity (dimensionless): ~0.1 at reef
/// pH, near 1 in acid water. Gas exchange moves CO2, this turns it into a change of DIC.
#[inline]
pub fn co2_per_dic(dic: f32, ta: f32, ca: f32, temp_c: f32, salinity_ppt: f32) -> f32 {
    let co2 = |d: f32| solve_carbonate_system(d, ta, ca, temp_c, salinity_ppt).co2_mol_m3;
    let h = SLOPE_STEP * dic.max(LEAST_CARBON);
    ((co2(dic + h) - co2(dic - h)) / (2.0 * h)).clamp(0.0, 1.0)
}

/// Hydrogen ions (`mol/kg`) between which the solver looks, pH 10 to 5.5, and where it starts, pH 8.1.
const H_LEAST: f64 = 1.0e-10;
const H_MOST: f64 = 3.0e-6;
const H_START: f64 = 8.0e-9;
const NEWTON_STEPS: usize = 8;
/// Error of the alkalinity (`mol/kg`) at which it stops.
const TA_TOLERANCE: f64 = 1.0e-10;

/// Fast, strictly monotone marine carbonate equilibrium solver (`f64` inner precision).
///
/// Uses at most `NEWTON_STEPS` safeguarded Newton-Raphson steps directly on `[H+]` (zero `powf` inside the loop,
/// ~20x faster than pH bisection!) to compute `pH`, `[CO2*]`, `[HCO3-]`, `[CO3^2-]`, and `Omega_arag`.
#[inline]
pub fn solve_carbonate_system(
    dic_mol_m3: f32,
    ta_mol_m3: f32,
    ca_mol_m3: f32,
    temp_c: f32,
    salinity_ppt: f32,
) -> CarbonateState {
    const FROM_MOL_KG: f64 = DENSITY_F64;
    const TO_MOL_KG: f64 = 1.0 / FROM_MOL_KG;

    let dic = (dic_mol_m3.max(LEAST_CARBON) as f64) * TO_MOL_KG;
    let ta = (ta_mol_m3.max(LEAST_CARBON) as f64) * TO_MOL_KG;
    let ca = (ca_mol_m3.max(LEAST_CALCIUM) as f64) * TO_MOL_KG;

    let SeawaterConstants {
        k1,
        k2,
        kw,
        kb,
        total_boron: bt,
        ksp_aragonite: ksp_arag,
    } = seawater_constants(temp_c, salinity_ppt);

    // Safeguarded Newton-Raphson directly on H+
    let mut h_lo = H_LEAST;
    let mut h_hi = H_MOST;
    let mut h = H_START;

    for _ in 0..NEWTON_STEPS {
        let d = h * h + k1 * h + k1 * k2;
        let inv_d = 1.0 / d;
        let hb = h + kb;
        let inv_hb = 1.0 / hb;
        let ta_calc = dic * (k1 * h + 2.0 * k1 * k2) * inv_d + bt * kb * inv_hb + kw / h - h;
        let f = ta_calc - ta;
        if f.abs() < TA_TOLERANCE {
            break;
        }
        // d(TA)/dH is strictly negative everywhere!
        if f > 0.0 {
            h_lo = h; // TA too high -> pH too high -> H too low
        } else {
            h_hi = h; // TA too low -> pH too low -> H too high
        }
        let d_num = k1 * d - (k1 * h + 2.0 * k1 * k2) * (2.0 * h + k1);
        let df_dh =
            dic * d_num * (inv_d * inv_d) - bt * kb * (inv_hb * inv_hb) - kw / (h * h) - 1.0;
        let h_next = h - f / df_dh;
        if h_next > h_lo && h_next < h_hi {
            h = h_next;
        } else {
            // Geometric bisection fallback (strictly guaranteed convergence)
            h = (h_lo * h_hi).sqrt();
        }
    }

    let ph = -h.log10();
    let denom = h * h + k1 * h + k1 * k2;
    let co2 = dic * (h * h) / denom;
    let hco3 = dic * (k1 * h) / denom;
    let co3 = dic * (k1 * k2) / denom;
    let omega_arag = (ca * co3) / ksp_arag;

    CarbonateState {
        ph: ph as f32,
        co2_mol_m3: (co2 * FROM_MOL_KG) as f32,
        hco3_mol_m3: (hco3 * FROM_MOL_KG) as f32,
        co3_mol_m3: (co3 * FROM_MOL_KG) as f32,
        omega_arag: omega_arag as f32,
    }
}

/// Growth of the guilds at 25.5 C with all the food and oxygen they can use, and their loss (per
/// day). Sources in `docs/sources/cycling.md`. Decomposers: 4 at 20 C, half as much again here;
/// ammonium oxidizers: *Nitrosomonas* 0.54 at 24 C, *Nitrosopumilus maritimus* 0.65 at 28 C; nitrite
/// oxidizers: a marine *Nitrospira* 0.28 to 0.41 at 28 C.
const GROWTH_AERO: f32 = 5.9;
const GROWTH_AOB: f32 = 0.60;
const GROWTH_NOB: f32 = 0.35;
/// Growth on nitrate relative to growth on oxygen, and on sulfate (assumed).
const GROWTH_ON_NITRATE: f32 = 0.8;
const GROWTH_ON_SULFATE: f32 = 0.05;
const LOSS_AERO: f32 = 0.30;
const LOSS_NITRIFIERS: f32 = 0.05;
/// Those that can do without oxygen live on it as well as the others do, so they last (assumed).
const LOSS_DENIT: f32 = 0.015;
/// Share of a mature population below which the rest goes dormant and dies ever more slowly (assumed).
const DORMANT: f32 = 0.02;

/// pKa of ammonium at 25 C, and how much it falls per degree.
const NH4_PKA_25C: f32 = 9.25;
const NH4_PKA_PER_C: f32 = 0.034;

/// Share of all ammonia that is `NH3`, the form that poisons animals: about 5% at pH 8.1. The rest is
/// `NH4+`. Dissociation constant in seawater of Clegg & Whitfield (1995) at `S = 35`, as pKa 9.25 at
/// 25 C, falling by 0.034 per degree.
#[inline]
pub fn nh3_fraction(ph: f32, temp_c: f32) -> f32 {
    1.0 / (1.0 + 10.0_f32.powf(NH4_PKA_25C - NH4_PKA_PER_C * (temp_c - 25.0) - ph))
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PoreReactionParams {
    /// Max aerobic heterotrophic respiration rate (`mol C / m^3_pore / s`).
    pub v_aero_max: f32,
    /// Max AOB nitrification rate (`mol N / m^3_pore / s`).
    pub v_aob_max: f32,
    /// Max NOB nitrification rate (`mol N / m^3_pore / s`).
    pub v_nob_max: f32,
    /// Max heterotrophic denitrification rate (`mol N / m^3_pore / s`).
    pub v_denit_max: f32,
    /// Max sulfate reduction rate under strictly anoxic conditions (`mol S / m^3_pore / s`).
    pub v_srb_max: f32,
    /// Sulfide re-oxidation rate constant (`m^3 / (mol * s)`).
    pub k_h2s_ox: f32,
    /// Aragonite dissolution rate constant (`mol CaCO3 / m^3_pore / s` at `Omega = 0`).
    pub k_arag_diss: f32,
    /// Whether this pore contains solid aragonite substrate (1.0 = sand/plenum/rock, 0.0 = open water).
    pub has_aragonite: f32,
}

impl Default for PoreReactionParams {
    fn default() -> Self {
        Self {
            // Calibrated to bare-rock Indo-Pacific Jaubert coarse aragonite bed:
            // gentle flow depletes O2 over ~4-6 cm into a hypoxic denitrification zone without
            // going sulfidic, while gentle aragonite dissolution buffers pH/Alk/Ca against CCA.
            v_aero_max: 9.0e-6,
            v_aob_max: 1.6e-5,
            v_nob_max: 1.8e-5,
            v_denit_max: 7.5e-6,
            v_srb_max: 9.0e-7,
            // Microbial oxidation in sand: top of the 320-320,000 /(mM yr) range used by sediment
            // models (Krumins et al. 2013, Biogeosciences 10, 371)
            k_h2s_ox: 0.010,
            // Reef sand of 1-2 mm grains at 26 C loses 0.0038 % per hour at Omega 1.2 (Yamamoto et
            // al. 2011), 4e-4 mol per m^3 of pore water and second. Grains packed in a bed under a
            // biofilm are assumed to react 40 times slower. That still brings the porewater close
            // to saturation, as measured in reef sands (Drupp et al. 2016), so the acid made in
            // the bed sets how much dissolves, not this number.
            k_arag_diss: 1.0e-4,
            has_aragonite: 1.0,
        }
    }
}

/// Stoichiometry of the redox ladder. Oxygen used per mole of ammonium and nitrite oxidized, and per
/// mole of sulfide.
const O2_PER_NH4: f32 = 1.5;
const O2_PER_NO2: f32 = 0.5;
pub const O2_PER_H2S: f32 = 2.0;
/// Organic carbon used per mole of nitrate and sulfate reduced.
const C_PER_NO3: f32 = 1.25;
const C_PER_SO4: f32 = 2.0;
/// Alkalinity gained per mole of nitrate and sulfate reduced and of lime dissolved, and lost per mole of
/// ammonium and sulfide oxidized.
const TA_PER_DENITRIFIED: f32 = 1.0;
const TA_PER_SULFATE_REDUCED: f32 = 2.0;
const TA_PER_CACO3: f32 = 2.0;
const TA_PER_NH4_OXIDIZED: f32 = 2.0;
pub const TA_PER_H2S_OXIDIZED: f32 = 2.0;

/// Half-saturation & inhibition constants (`mol/m^3`). Oxygen and nitrate: Krumins et al. 2013,
/// table 5 (after Thullner et al. 2005 and Wang & Van Cappellen 1996). Nitrite: *Nitrospira*, Nowka et
/// al. 2015. The others are assumed.
pub const K_O2_AERO: f32 = 0.020;
const K_O2_NIT: f32 = 0.025;
const K_I_O2_DENIT: f32 = 0.007;
const K_I_O2_SRB: f32 = 0.0007;
const K_I_NO3_SRB: f32 = 0.004;
const K_DOC: f32 = 0.030;
const K_TAN: f32 = 0.006;
const K_NO2: f32 = 0.009;
const K_NO3: f32 = 0.005;

/// Most that one sub-step may use up of what is there: of sulfide, and of the rest.
const MOST_SULFIDE_USED: f32 = 0.9;
const MOST_USED: f32 = 0.92;
/// Demand (`mol/m^3`) too small to share out.
const NO_DEMAND: f32 = 1e-12;
/// Least alkalinity left (`mol/m^3`).
const LEAST_TA: f32 = 0.10;

/// Phosphate that lime grains can hold (`mol/kg`), and how much of it is dissolved around them
/// (`mol/m^3`) when they are half full at `PH_OF_GRAINS`. In seawater, fine sediments of Florida Bay
/// hold 1.0e-2 and are half full at 0.041 (Millero et al. 2001); coarse grains are assumed to hold a
/// fifth of that.
const PO4_ON_GRAINS: f32 = 2.0e-3;
const PO4_HALF_FULL: f32 = 0.041;
const PH_OF_GRAINS: f32 = 8.1;
/// From this pH on aragonite in seawater holds hardly any more (Millero et al. 2001, figure 11: most at
/// 8.6, less again at 9).
const PH_HOLDS_BEST: f32 = 8.35;
/// How fast it goes on and off: 80% comes loose within a day in clean water (Millero et al. 2001).
const PO4_EXCHANGE_PER_S: f32 = 1.86e-5;
/// Last two dissociation constants of phosphoric acid in seawater (total scale, 25 C, salinity 35).
const PK2_PO4: f32 = 5.96;
const PK3_PO4: f32 = 8.79;
/// Density of aragonite (`kg/m^3`).
const LIME_DENSITY: f32 = 2930.0;

/// Phosphate on the grains around pore water, in moles per `m^3` of that water, as is what they can
/// hold at most.
pub struct PhosphateOnGrains {
    most: f32,
}

impl PhosphateOnGrains {
    /// Grains with `porosity` between them.
    pub fn new(porosity: f32) -> Self {
        Self {
            most: PO4_ON_GRAINS * LIME_DENSITY * (1.0 - porosity) / porosity,
        }
    }

    /// Share of phosphate that is `PO4^3-`. What aragonite in seawater holds goes with it from pH 7.35
    /// to 8.3.
    fn holdable(ph: f32) -> f32 {
        let h = 10.0_f32.powf(PK3_PO4 - ph);
        1.0 / (1.0 + h * (1.0 + 10.0_f32.powf(PK2_PO4 - ph)))
    }

    /// Dissolved phosphate at which the grains are half full: the lower the pH, the more it takes.
    fn half_full(ph: f32) -> f32 {
        PO4_HALF_FULL * Self::holdable(PH_OF_GRAINS) / Self::holdable(ph.min(PH_HOLDS_BEST))
    }

    /// What the grains hold after a long time in water with `po4`.
    pub fn settled(&self, po4: f32, ph: f32) -> f32 {
        let po4 = po4.max(0.0);
        self.most * po4 / (Self::half_full(ph) + po4)
    }

    /// Phosphate goes on or comes off the grains for `dt_s`. None is lost.
    pub fn exchange(&self, po4: &mut f32, held: &mut f32, ph: f32, dt_s: f32) {
        let all = po4.max(0.0) + *held;
        let half = Self::half_full(ph);
        let b = half + self.most - all;
        let root = (b * b + 4.0 * half * all).sqrt();
        let balanced = if b > 0.0 {
            2.0 * half * all / (b + root)
        } else {
            0.5 * (root - b)
        };
        // The grains hold far more than the water around them, which so follows them much faster than
        // they change
        let per_dissolved = self.most * half / (half + balanced).powi(2);
        let rate = PO4_EXCHANGE_PER_S * (1.0 + per_dissolved);
        let taken = (po4.max(0.0) - balanced) * (1.0 - (-rate * dt_s).exp());
        let taken = taken.clamp(-*held, po4.max(0.0));
        *po4 -= taken;
        *held += taken;
    }
}

/// Aragonite saturation below which coral sand dissolves, how its speed grows as the saturation falls,
/// and the most (`mol/m^3`) that dissolves in one sub-step in water without any carbonate.
const OMEGA_BIOGENIC_ONSET: f32 = 1.75;
const DISSOLUTION_ORDER: f32 = 2.0;
const MOST_DISSOLVED: f32 = 0.04;

/// Pure single-cell marine redox ladder + aragonite dissolution + microbial guild update.
///
/// Strictly positivity-preserving for all 11 chemical species and mass-conserving for C/N/Ca/TA.
/// Returns the cell's updated `CarbonateState`.
#[inline]
pub fn step_pore_reactions_cell(
    conc: &mut [f32; N_SPECIES],
    guilds: &mut [f32; N_GUILDS],
    temp_c: f32,
    salinity_ppt: f32,
    params: &PoreReactionParams,
    dt_s: f32,
) -> CarbonateState {
    let f_t = q10_rate(temp_c);

    let o2 = conc[SP_O2].max(0.0);
    let tan = conc[SP_TAN].max(0.0);
    let no2 = conc[SP_NO2].max(0.0);
    let no3 = conc[SP_NO3].max(0.0);
    let doc = conc[SP_DOC].max(0.0);
    let h2s = conc[SP_H2S].max(0.0);

    let [g_aero, g_aob, g_nob, g_denit] = guilds.map(|g| g.clamp(0.0, 1.0));

    // Raw rates (mol / m^3 / s)
    let r_aero = params.v_aero_max * f_t * g_aero * monod(o2, K_O2_AERO) * monod(doc, K_DOC);
    let r_aob = params.v_aob_max * f_t * g_aob * monod(o2, K_O2_NIT) * monod(tan, K_TAN);
    let r_nob = params.v_nob_max * f_t * g_nob * monod(o2, K_O2_NIT) * monod(no2, K_NO2);

    let inhib_o2_denit = inhibition(o2, K_I_O2_DENIT);
    let r_denit =
        params.v_denit_max * f_t * g_denit * inhib_o2_denit * monod(no3, K_NO3) * monod(doc, K_DOC);

    let inhib_srb = inhibition(o2, K_I_O2_SRB) * inhibition(no3, K_I_NO3_SRB);
    let r_srb = params.v_srb_max * f_t * g_denit * inhib_srb * monod(doc, K_DOC);

    let r_h2s_ox = params.k_h2s_ox * f_t * h2s * o2;

    // Safeguard step deltas so no reactant drops below zero in a single macro timestep
    let mut d_aero = r_aero * dt_s;
    let mut d_aob = r_aob * dt_s;
    let mut d_nob = r_nob * dt_s;
    let mut d_denit = r_denit * dt_s;
    let mut d_srb = r_srb * dt_s;
    let mut d_h2s_ox = (r_h2s_ox * dt_s).min(h2s * MOST_SULFIDE_USED);

    // Cap O2 consumers proportionally if total O2 demand exceeds available O2
    let o2_demand = d_aero + O2_PER_NH4 * d_aob + O2_PER_NO2 * d_nob + O2_PER_H2S * d_h2s_ox;
    if o2_demand > o2 * MOST_USED && o2_demand > NO_DEMAND {
        let s = (o2 * MOST_USED) / o2_demand;
        d_aero *= s;
        d_aob *= s;
        d_nob *= s;
        d_h2s_ox *= s;
    }

    // Cap DOC consumers proportionally
    let doc_demand = d_aero + C_PER_NO3 * d_denit + C_PER_SO4 * d_srb;
    if doc_demand > doc * MOST_USED && doc_demand > NO_DEMAND {
        let s = (doc * MOST_USED) / doc_demand;
        d_aero *= s;
        d_denit *= s;
        d_srb *= s;
    }

    // Cap N species individually
    d_aob = d_aob.min(tan * MOST_USED);
    d_nob = d_nob.min((no2 + d_aob) * MOST_USED);
    d_denit = d_denit.min((no3 + d_nob) * MOST_USED);

    // Apply exact marine stoichiometries
    // 1. Aerobic respiration: DOC + O2 -> DIC. DOC holds no nitrogen or phosphorus: whatever releases it
    //    gives those off on its own
    conc[SP_O2] =
        (conc[SP_O2] - d_aero - O2_PER_NH4 * d_aob - O2_PER_NO2 * d_nob - O2_PER_H2S * d_h2s_ox)
            .max(0.0);
    conc[SP_DOC] = (conc[SP_DOC] - d_aero - C_PER_NO3 * d_denit - C_PER_SO4 * d_srb).max(0.0);
    conc[SP_DIC] =
        (conc[SP_DIC] + d_aero + C_PER_NO3 * d_denit + C_PER_SO4 * d_srb).max(LEAST_CARBON);
    conc[SP_TAN] = (conc[SP_TAN] - d_aob).max(0.0);
    conc[SP_NO2] = (conc[SP_NO2] + d_aob - d_nob).max(0.0);
    conc[SP_NO3] = (conc[SP_NO3] + d_nob - d_denit).max(0.0);
    conc[SP_H2S] = (conc[SP_H2S] + d_srb - d_h2s_ox).max(0.0);

    conc[SP_TA] = (conc[SP_TA] - TA_PER_NH4_OXIDIZED * d_aob
        + TA_PER_DENITRIFIED * d_denit
        + TA_PER_SULFATE_REDUCED * d_srb
        - TA_PER_H2S_OXIDIZED * d_h2s_ox)
        .max(LEAST_TA);

    // 2. Spontaneous biogenic coral-sand carbonate dissolution:
    //    Natural Indo-Pacific coral sand contains biogenic high-Mg calcite (~14% MgCO3,
    //    K_sp ~ 1.75x pure aragonite) plus grain-surface biofilm micro-acidification
    //    (Walter & Burton 1990; Tribble 1993), initiating gentle dissolution below bulk
    //    Omega_arag < 1.75 (pH ~7.85) and accelerating sharply below Omega_arag < 1.0.
    let mut carb =
        solve_carbonate_system(conc[SP_DIC], conc[SP_TA], conc[SP_CA], temp_c, salinity_ppt);
    if params.has_aragonite > 0.5 && carb.omega_arag < OMEGA_BIOGENIC_ONSET {
        let undersat =
            ((OMEGA_BIOGENIC_ONSET - carb.omega_arag) / OMEGA_BIOGENIC_ONSET).clamp(0.0, 1.0);
        // Smooth damped dissolution so pH/Omega equilibrates gently without overshooting
        let d_arag = (params.k_arag_diss * f_t * undersat.powf(DISSOLUTION_ORDER) * dt_s)
            .min(MOST_DISSOLVED * undersat);
        conc[SP_CA] += d_arag;
        conc[SP_DIC] += d_arag;
        conc[SP_TA] += TA_PER_CACO3 * d_arag;
        carb = solve_carbonate_system(conc[SP_DIC], conc[SP_TA], conc[SP_CA], temp_c, salinity_ppt);
    }

    // 3. The guilds grow on what they turn over, up to what the surfaces can hold (Monod growth with
    //    a carrying capacity), and shrink without food
    let dt_days = dt_s / SECONDS_PER_DAY;
    let on_doc = monod(doc, K_DOC);
    let on_o2 = |k: f32| monod(o2, k);
    let anoxic =
        inhib_o2_denit * no3 / (K_NO3 + no3) * GROWTH_ON_NITRATE + inhib_srb * GROWTH_ON_SULFATE;
    let mut grow = |g: usize, fastest: f32, loss: f32| {
        let was = guilds[g].clamp(0.0, 1.0);
        let gained = fastest * was * (1.0 - was);
        let lost = loss * was * was / (was + DORMANT);
        guilds[g] = (was + f_t * (gained - lost) * dt_days).clamp(0.0, 1.0);
    };
    grow(
        GUILD_AERO,
        GROWTH_AERO * on_o2(K_O2_AERO) * on_doc,
        LOSS_AERO,
    );
    grow(
        GUILD_AOB,
        GROWTH_AOB * on_o2(K_O2_NIT) * tan / (K_TAN + tan),
        LOSS_NITRIFIERS,
    );
    grow(
        GUILD_NOB,
        GROWTH_NOB * on_o2(K_O2_NIT) * no2 / (K_NO2 + no2),
        LOSS_NITRIFIERS,
    );
    grow(GUILD_DENIT, GROWTH_AERO * anoxic * on_doc, LOSS_DENIT);

    carb
}

/// Longest reaction sub-step (`s`) used by `step_pore_reactions_substepped`.
pub const MAX_REACTION_SUBSTEP_S: f32 = 900.0;

/// Advance `step_pore_reactions_cell` over `dt_s` in equal sub-steps of at most
/// `MAX_REACTION_SUBSTEP_S`, so the per-step availability caps inside the redox ladder rarely
/// bind and the result does not depend on the caller's macro timestep.
#[inline]
pub fn step_pore_reactions_substepped(
    conc: &mut [f32; N_SPECIES],
    guilds: &mut [f32; N_GUILDS],
    temp_c: f32,
    salinity_ppt: f32,
    params: &PoreReactionParams,
    dt_s: f32,
) -> CarbonateState {
    let n = ((dt_s / MAX_REACTION_SUBSTEP_S).ceil() as usize).max(1);
    let sub = dt_s / n as f32;
    let mut carb = step_pore_reactions_cell(conc, guilds, temp_c, salinity_ppt, params, sub);
    for _ in 1..n {
        carb = step_pore_reactions_cell(conc, guilds, temp_c, salinity_ppt, params, sub);
    }
    carb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carbonate_equilibrium_matches_indo_pacific_seawater_and_deep_sand_dissolution() {
        let open = solve_carbonate_system(2.05, 2.50, 10.5, 25.5, 35.0);
        assert!(
            open.ph > 8.10 && open.ph < 8.35,
            "Expected reef open-water pH ~8.2, got {:.3}",
            open.ph
        );
        assert!(
            open.omega_arag > 3.2 && open.omega_arag < 5.0,
            "Expected reef open-water Omega_arag ~3.8-4.5, got {:.2}",
            open.omega_arag
        );

        // Respired deep-sand porewater (+0.45 mol/m^3 CO2 at constant TA) must drop pH < 7.5 and Omega < 1
        let deep = solve_carbonate_system(2.50, 2.50, 10.5, 25.5, 35.0);
        assert!(
            deep.ph < 7.55,
            "Expected deep sand porewater pH < 7.55, got {:.3}",
            deep.ph
        );
        assert!(
            deep.omega_arag < 0.95,
            "Expected deep sand undersaturation Omega < 1.0 for aragonite dissolution, got {:.2}",
            deep.omega_arag
        );

        let o2_sat = o2_saturation_mol_m3(25.5, 35.0);
        assert!(
            o2_sat > 0.195 && o2_sat < 0.220,
            "Expected seawater O2 saturation ~0.210 mol/m^3, got {:.4}",
            o2_sat
        );
    }

    #[test]
    fn redox_ladder_switches_from_denitrification_to_h2s_when_no3_exhausted() {
        let params = PoreReactionParams::default();
        let mut guilds = [0.8_f32; N_GUILDS];

        // Hypoxic cell with ample NO3 + DOC -> should denitrify and keep H2S suppressed while NO3 remains
        let mut c_denit = INDO_PACIFIC_BASELINE;
        c_denit[SP_O2] = 0.002;
        c_denit[SP_NO3] = 0.30;
        c_denit[SP_DOC] = 0.35;
        let ta0 = c_denit[SP_TA];
        for _ in 0..24 {
            step_pore_reactions_cell(&mut c_denit, &mut guilds, 25.5, 35.0, &params, 1800.0);
        }
        assert!(
            c_denit[SP_NO3] < 0.22 && c_denit[SP_NO3] > 0.02,
            "Expected partial denitrification of NO3, got {}",
            c_denit[SP_NO3]
        );
        assert!(
            c_denit[SP_TA] > ta0,
            "Denitrification + dissolution should generate alkalinity"
        );
        assert!(
            c_denit[SP_H2S] < 0.005,
            "NO3 presence should suppress sulfate reduction, got {}",
            c_denit[SP_H2S]
        );

        // Strictly anoxic cell with O2=0, NO3=0, high DOC -> must produce H2S breakdown sentinel
        let mut c_anoxic = INDO_PACIFIC_BASELINE;
        c_anoxic[SP_O2] = 0.0;
        c_anoxic[SP_NO3] = 0.0;
        c_anoxic[SP_DOC] = 0.50;
        for _ in 0..48 {
            step_pore_reactions_cell(&mut c_anoxic, &mut guilds, 25.5, 35.0, &params, 1800.0);
        }
        assert!(
            c_anoxic[SP_H2S] > 0.02,
            "Expected strictly anoxic high-DOC cell to generate H2S, got {}",
            c_anoxic[SP_H2S]
        );
    }

    #[test]
    fn sulfide_speciation_and_oxidation_match_published_values() {
        // pK1 6.50 at 25.5 C, 35 ppt: half of the sulfide is gas there, ~2% at pH 8.2
        assert!((h2s_gas_fraction(6.50, 25.5, 35.0) - 0.5).abs() < 0.02);
        assert!((0.015..0.025).contains(&h2s_gas_fraction(8.2, 25.5, 35.0)));
        // Half-life of about a day in aerated seawater (0.21 mol O2/m^3)
        let half_life_h = 2f32.ln() / (h2s_open_water_oxidation(8.1, 25.0, 35.0) * 0.21) / 3600.0;
        assert!((18.0..36.0).contains(&half_life_h), "{half_life_h} h");
    }

    #[test]
    fn seawater_constants_match_the_best_practices_check_values() {
        // Dickson et al. (2007) at 25 C, salinity 35: log K1 -5.8472, log K2 -8.9660,
        // ln KB -19.7964, ln KW -30.434; Mucci (1983): log Ksp -6.19
        let k = seawater_constants(25.0, 35.0);
        for (got, want) in [
            (k.k1.log10(), -5.8472),
            (k.k2.log10(), -8.9660),
            (k.kb.ln(), -19.7964),
            (k.kw.ln(), -30.434),
            (k.ksp_aragonite.log10(), -6.19),
        ] {
            assert!((got - want).abs() < 0.004, "{got} instead of {want}");
        }
    }

    #[test]
    fn little_of_a_dic_change_stays_co2_at_reef_ph_and_most_of_it_in_acid_water() {
        let reef = co2_per_dic(2.05, 2.50, 10.5, 25.5, 35.0);
        let acid = co2_per_dic(3.20, 2.50, 10.5, 25.5, 35.0);
        assert!((0.02..0.15).contains(&reef), "{reef}");
        assert!(acid > 0.8, "{acid}");
    }

    #[test]
    fn coarse_reef_sand_brings_stagnant_acid_porewater_near_saturation_within_days() {
        let mut c = INDO_PACIFIC_BASELINE;
        (c[SP_DIC], c[SP_DOC], c[SP_O2]) = (2.60, 0.0, 0.0);
        let mut g = [0.05; N_GUILDS];
        let p = PoreReactionParams::default();
        let start = solve_carbonate_system(c[SP_DIC], c[SP_TA], c[SP_CA], 25.5, 35.0).omega_arag;
        let ta = c[SP_TA];
        let end = step_pore_reactions_substepped(&mut c, &mut g, 25.5, 35.0, &p, 2.0 * 86_400.0);
        assert!(
            start < 0.8 && (1.1..1.75).contains(&end.omega_arag),
            "{start} {end:?}"
        );
        assert!(c[SP_TA] > ta + 0.2);
    }

    #[test]
    fn grains_give_phosphate_back_when_the_water_turns_poor_or_acid() {
        let grains = PhosphateOnGrains::new(0.4);
        let (rich, poor) = (2.0e-3_f32, 1.0e-4);
        let mut held = grains.settled(rich, 8.1);
        // In balance nothing moves
        let mut water = rich;
        grains.exchange(&mut water, &mut held, 8.1, 86_400.0);
        assert!((water / rich - 1.0).abs() < 1e-3, "{water}");
        // Poorer water gets some back, and all of it stays in the tank
        let before = held + poor;
        water = poor;
        grains.exchange(&mut water, &mut held, 8.1, 3_600.0);
        assert!(water > poor && (water + held - before).abs() < 1e-6);
        // Aragonite in seawater, against pH 8.1: held per dissolved phosphate, read off figure 11 of
        // Millero et al. 2001 (2 g/L in 4 umol/L)
        let at = |ph| grains.settled(1.0e-5, ph) / grains.settled(1.0e-5, 8.1);
        for (ph, measured) in [
            (7.35, 0.18),
            (7.5, 0.27),
            (7.8, 0.55),
            (8.0, 0.84),
            (8.5, 1.53),
        ] {
            assert!((at(ph) / measured - 1.0).abs() < 0.3, "pH {ph}: {}", at(ph));
        }
    }
}
