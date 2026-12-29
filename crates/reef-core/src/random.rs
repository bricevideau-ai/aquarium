//! Reproducible chance for the animals and plants: each carries its own state, saved with the tank.

use reef_kernels::sdf_math::hash_u32;

/// Added to the state before each roll: 2^32 over the golden ratio.
const DICE_STEP: u32 = 0x9e37_79b9;

/// The next number in `0..1` from `state`.
pub(crate) fn roll(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(DICE_STEP));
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

/// Random numbers one after the other.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Dice(pub(crate) u32);

impl Dice {
    pub(crate) fn roll(&mut self) -> f32 {
        roll(&mut self.0)
    }

    /// One of `n` things.
    pub(crate) fn pick(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }

    pub(crate) fn within(&mut self, (a, b): (f32, f32)) -> f32 {
        self.between(a, b)
    }

    pub(crate) fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}
