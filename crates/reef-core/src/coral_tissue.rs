//! What the living tissue of all corals has in common, stony ([`crate::coral`]) and soft
//! ([`crate::mat_coral`]). Numbers without a source are assumed.

use reef_kernels::units::SECONDS_PER_HOUR;

use crate::matter::Cnp;

/// `umol/cm^2/h` in `mol/m^2/s`.
pub(crate) const UMOL_CM2_H: f32 = 1.0e-2 / SECONDS_PER_HOUR;

/// Saturation light relative to the midday light that the tissue lives in.
pub(crate) const IK_RATIO: f32 = 0.8;
/// Respiration doubles every 10 C; it is given at this temperature (C).
pub(crate) const RESP_Q10: f32 = 2.0;
pub(crate) const RESP_AT_C: f32 = 25.0;
/// Photosynthesis is best at this temperature (C).
pub(crate) const BEST_C: f32 = 27.0;

/// Share of the food caught that is absorbed; the rest is dropped as waste.
pub(crate) const ABSORBED: f64 = 0.70;
/// Most carbon, nitrogen or phosphorus that tissue holds, relative to healthy tissue. What it has beyond
/// that leaves at this pace (per day).
const FULL: f64 = 1.25;
const SURPLUS_PER_DAY: f32 = 4.0;
/// Uptake slows down over the last part of the way to `FULL`: over half of it.
const SLOWS: f64 = 2.0;

/// How strongly the pigment of the symbionts saturates: twice as many hardly catch more light.
const PIGMENT: f32 = 2.5;
/// Symbionts follow the nitrogen of the tissue between these limits (1 = healthy), and are never fewer or more
/// than the second pair.
const SYMBIONTS_FED: [f64; 2] = [0.3, 1.1];
const SYMBIONTS: [f32; 2] = [0.02, 1.2];

/// Light caught with this many symbionts, relative to the healthy number (1).
pub(crate) fn pigment(symbionts: f32) -> f32 {
    (1.0 - (-PIGMENT * symbionts).exp()) / (1.0 - (-PIGMENT).exp())
}

/// How much room there is for more of a nutrient, 0 to 1, in `area` (m^2) of tissue that has `have` (mol) of
/// it, `per_m2` when healthy.
pub(crate) fn room(have: f64, per_m2: f64, area: f64) -> f32 {
    (SLOWS * (FULL - have / (per_m2 * area)) / FULL).clamp(0.0, 1.0) as f32
}

/// What leaves `area` (m^2) of tissue that has more than it can hold.
pub(crate) fn surplus(tissue: &Cnp, per_m2: &Cnp, area: f64, days: f32) -> Cnp {
    let drain = 1.0 - (-(SURPLUS_PER_DAY * days) as f64).exp();
    let spare = |have: f64, per_m2: f64| (have - FULL * per_m2 * area).max(0.0) * drain;
    Cnp {
        c: spare(tissue.c, per_m2.c),
        n: spare(tissue.n, per_m2.n),
        p: spare(tissue.p, per_m2.p),
    }
}

/// Symbionts after `days`: kept up by the nitrogen of the tissue (`fed`, relative to healthy tissue) within about
/// `recovery_days`, and lost to `stress` (1/day).
pub(crate) fn symbionts(now: f32, fed: f64, recovery_days: f32, stress: f32, days: f32) -> f32 {
    let fed = fed.clamp(SYMBIONTS_FED[0], SYMBIONTS_FED[1]) as f32;
    let mut s = now;
    s += (fed - s) * (1.0 - (-days / recovery_days).exp()) - s * stress * days;
    s.clamp(SYMBIONTS[0], SYMBIONTS[1])
}
