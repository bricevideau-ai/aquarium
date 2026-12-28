//! Rate laws shared by the bacteria, algae and animals.

use crate::seawater::REFERENCE_TEMP_C;

/// Limits of [`q10_rate`].
const SLOWEST: f32 = 0.25;
const FASTEST: f32 = 2.5;

/// Rate of a bacterial or chemical process relative to that at `REFERENCE_TEMP_C`: it doubles every
/// 10 C (`Q10 = 2`).
#[inline]
pub fn q10_rate(temp_c: f32) -> f32 {
    2.0_f32
        .powf((temp_c - REFERENCE_TEMP_C) * 0.1)
        .clamp(SLOWEST, FASTEST)
}

/// Rate relative to that at `at_c` of a process that goes `q10` times as fast 10 C warmer.
#[inline]
pub fn q10_from(q10: f32, temp_c: f32, at_c: f32) -> f32 {
    q10.powf((temp_c - at_c) / 10.0)
}

/// Rate relative to the best of a process that runs best at `best_c`, and at `exp(-1)` of that when it is
/// `width_c` colder or warmer.
#[inline]
pub fn best_at(temp_c: f32, best_c: f32, width_c: f32) -> f32 {
    (-((temp_c - best_c) / width_c).powi(2)).exp()
}

/// Limits of [`warmth_rate`]: what each degree adds, and how far from `REFERENCE_TEMP_C` that holds (C).
const PER_DEGREE: f32 = 1.07;
const HOLDS_WITHIN_C: f32 = 10.0;

/// Rate at which waste rots and snails burn their food, relative to that at `REFERENCE_TEMP_C`. Seven
/// percent for each degree is nearly `Q10 = 2`.
#[inline]
pub fn warmth_rate(temp_c: f32) -> f32 {
    PER_DEGREE.powf((temp_c - REFERENCE_TEMP_C).clamp(-HOLDS_WITHIN_C, HOLDS_WITHIN_C))
}

/// Saturation (Monod, Michaelis-Menten): how much of its fastest rate a process reaches with `x` of
/// what it needs, `0..1`. At `half` of it, half.
#[inline]
pub fn monod(x: f32, half: f32) -> f32 {
    x / (half + x)
}

/// The reverse: how much is left of a process that `x` holds back. At `half` of it, half.
#[inline]
pub fn inhibition(x: f32, half: f32) -> f32 {
    half / (half + x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_double_every_ten_degrees_and_saturate() {
        assert_eq!(q10_rate(REFERENCE_TEMP_C), 1.0);
        assert!((q10_rate(REFERENCE_TEMP_C + 10.0) - 2.0).abs() < 1e-6);
        assert_eq!(q10_from(3.0, 35.0, 25.0), 3.0);
        assert!((warmth_rate(REFERENCE_TEMP_C + 10.0) - 2.0).abs() < 0.04);
        assert_eq!(monod(3.0, 3.0), 0.5);
        assert_eq!(monod(3.0, 5.0) + inhibition(3.0, 5.0), 1.0);
    }
}
