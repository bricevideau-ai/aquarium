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
        assert_eq!(monod(3.0, 3.0), 0.5);
        assert_eq!(monod(3.0, 5.0) + inhibition(3.0, 5.0), 1.0);
    }
}
