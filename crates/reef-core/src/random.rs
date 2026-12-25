//! Reproducible chance for the animals and plants: each carries its own state, saved with the tank.

use reef_kernels::sdf_math::hash_u32;

/// The next number in `0..1` from `state`.
pub(crate) fn roll(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(0x9e37_79b9));
    (*state >> 8) as f32 / (1u32 << 24) as f32
}
