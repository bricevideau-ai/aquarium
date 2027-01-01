//! Vectors for the shapes and paths of what lives in the tank.

pub(crate) use reef_procgen::proc_mesh::{cross, direction as normalize, dot, sub};

pub(crate) type V3 = [f32; 3];

/// `a` and `s` times `b`.
pub(crate) fn add_scaled(a: V3, b: V3, s: f32) -> V3 {
    std::array::from_fn(|k| a[k] + s * b[k])
}

pub(crate) fn dist(a: V3, b: V3) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

/// `v` laid flat on the surface with normal `n`.
pub(crate) fn tangent(n: V3, v: V3) -> V3 {
    let d = dot(n, v);
    let t: V3 = std::array::from_fn(|k| v[k] - d * n[k]);
    if dist(t, [0.0; 3]) > 1e-3 {
        normalize(t)
    } else if n[0].abs() < 0.8 {
        tangent(n, [1.0, 0.0, 0.0])
    } else {
        tangent(n, [0.0, 0.0, 1.0])
    }
}

/// An axis that is not nearly along `v`, to build a frame around it.
pub(crate) fn beside(v: V3) -> V3 {
    if v[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    }
}

/// How much of the way to its goal something covers in `dt` seconds that closes in on it at `rate` (1/s).
pub(crate) fn closing(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}
