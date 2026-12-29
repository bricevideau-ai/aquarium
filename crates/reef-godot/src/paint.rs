//! Colours and vectors that several meshes need.

use godot::prelude::*;
use reef_kernels::sdf_math::hash_u32;

/// Added to a changing number before it is hashed, and used to keep numbered rolls apart: 2^32 over the golden
/// ratio, also Knuth's multiplier for spreading small numbers.
pub(crate) const SPREAD: u32 = 0x9e37_79b9;

/// The `k`th random number (0..=1) of a thing with this `seed`.
pub(crate) fn numbered(seed: u32, k: u32) -> f32 {
    unit_16(hash_u32(seed ^ k.wrapping_mul(SPREAD)))
}

/// A number in `0..=1` from the lowest 16 bits of a hash, and from its lowest 8.
pub(crate) fn unit_16(hash: u32) -> f32 {
    (hash & 0xffff) as f32 / 65535.0
}
pub(crate) fn unit_8(hash: u32) -> f32 {
    (hash & 0xff) as f32 / 255.0
}

/// A number of its own (0..1) for an animal, for the shaders, from the upper 12 bits.
pub(crate) fn own_number(id: u32) -> f32 {
    /// Knuth's multiplier, a prime near [`SPREAD`].
    const KNUTH: u32 = 2_654_435_761;
    (id.wrapping_mul(KNUTH) >> 20) as f32 / (1 << 12) as f32
}

/// The rigs of fishes and shrimps move on by no more than this between two frames (s), however slow the drawing.
pub(crate) const LONGEST_FRAME_S: f32 = 0.08;

/// Adds `value` to a number that tells whether something should be drawn again.
pub(crate) fn mixed(revision: i64, value: i64) -> i64 {
    /// A prime, so that changes of two values hardly ever cancel.
    const PRIME: i64 = 1_000_003;
    revision.wrapping_mul(PRIME).wrapping_add(value)
}

/// Meshes with several materials carry `PatchMaterial / MATERIALS` in `UV.x` for the shaders. Rock whose relief is
/// in its mesh has a number of its own there, which tells the shader not to displace it.
pub(crate) const MATERIALS: f32 = 5.0;
pub(crate) const FINE_ROCK: f32 = 0.6;

/// The burial depth of sand goes into `UV2.x` in shares of this (m), and fines are shown up to this share of the sand.
pub(crate) const DEPTH_UV_M: f32 = 0.1;
pub(crate) const FINES_FULL: f32 = 0.08;

/// `0..1` as a byte, for vertex colours and images.
pub(crate) fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A direction that is not along the unit vector `d`, to start a frame from.
pub(crate) fn beside(d: [f32; 3]) -> [f32; 3] {
    const UPRIGHT: f32 = 0.85;
    if d[1].abs() < UPRIGHT {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    }
}

pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-8 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// The sRGB transfer curve (IEC 61966-2-1).
pub(crate) fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// The viridis colour map of matplotlib between five of its colours, for `t` from 0 to 1.
pub(crate) fn colormap_viridis(t: f32) -> Color {
    /// sRGB.
    const STOPS: [[f32; 3]; 5] = [
        [0.267, 0.005, 0.329],
        [0.230, 0.322, 0.546],
        [0.128, 0.567, 0.551],
        [0.369, 0.789, 0.383],
        [0.993, 0.906, 0.144],
    ];
    let s = t.clamp(0.0, 1.0) * 4.0;
    let i = (s.floor() as usize).min(3);
    let f = s - i as f32;
    let a = STOPS[i];
    let b = STOPS[i + 1];
    Color::from_rgb(
        srgb_to_linear(a[0] + (b[0] - a[0]) * f),
        srgb_to_linear(a[1] + (b[1] - a[1]) * f),
        srgb_to_linear(a[2] + (b[2] - a[2]) * f),
    )
}
