//! Reproducible chance for the animals and plants: each carries its own state, saved with the tank.

use reef_kernels::sdf_math::hash_u32;

/// The next number in `0..1` from `state`.
pub(crate) fn roll(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(0x9e37_79b9));
    unit_24(*state)
}

/// A number in `0..=1` from the lowest 16 bits of a hash, and from its lowest 8.
pub(crate) fn unit_16(hash: u32) -> f32 {
    (hash & 0xffff) as f32 / 65535.0
}
pub(crate) fn unit_8(hash: u32) -> f32 {
    (hash & 0xff) as f32 / 255.0
}

/// A number in `0..1` from the upper 24 bits of a hash.
pub(crate) fn unit_24(hash: u32) -> f32 {
    (hash >> 8) as f32 / (1u32 << 24) as f32
}
