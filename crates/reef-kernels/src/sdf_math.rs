//! Pure deterministic 2D/3D procedural noise and SDF primitives (`no_std`-friendly).

#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub fn hash3(ix: i32, iy: i32, iz: i32, seed: u32) -> u32 {
    let h = (ix as u32).wrapping_mul(374_761_393)
        ^ (iy as u32).wrapping_mul(668_265_263)
        ^ (iz as u32).wrapping_mul(2_147_483_647)
        ^ seed.wrapping_mul(1_597_334_677);
    hash_u32(h)
}

#[inline]
pub fn hash_f32(h: u32) -> f32 {
    (h & 0x00ff_ffff) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth 2D value noise in `[-1, 1]`.
pub fn value_noise_2d(x: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fz = z - iz as f32;
    let u = fade(fx);
    let v = fade(fz);

    let n00 = hash_f32(hash3(ix, 0, iz, seed));
    let n10 = hash_f32(hash3(ix + 1, 0, iz, seed));
    let n01 = hash_f32(hash3(ix, 0, iz + 1, seed));
    let n11 = hash_f32(hash3(ix + 1, 0, iz + 1, seed));

    let nx0 = lerp(n00, n10, u);
    let nx1 = lerp(n01, n11, u);
    lerp(nx0, nx1, v) * 2.0 - 1.0
}

/// 2D fractional Brownian motion in roughly `[-1, 1]`.
pub fn fbm_2d(x: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += amp * value_noise_2d(x * freq, z * freq, seed.wrapping_add(o * 97));
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}

/// Smooth 3D value noise in `[-1, 1]`.
#[inline(always)]
fn value_noise_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let u = fade(x - ix as f32);
    let v = fade(y - iy as f32);
    let w = fade(z - iz as f32);

    // Values at the corners of the cell: x goes fastest, then y, then z
    let mut corner = [0.0f32; 8];
    for (i, c) in corner.iter_mut().enumerate() {
        let i = i as i32;
        let [dx, dy, dz] = [i & 1, (i >> 1) & 1, i >> 2];
        *c = hash_f32(hash3(ix + dx, iy + dy, iz + dz, seed));
    }
    let along_x: [f32; 4] = core::array::from_fn(|i| lerp(corner[2 * i], corner[2 * i + 1], u));
    let y0 = lerp(along_x[0], along_x[1], v);
    let y1 = lerp(along_x[2], along_x[3], v);
    lerp(y0, y1, w) * 2.0 - 1.0
}

crate::for_this_processor! {
/// 3D fractional Brownian motion in roughly `[-1, 1]`.
pub fn fbm_3d(x: f32, y: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += amp * value_noise_3d(x * freq, y * freq, z * freq, seed.wrapping_add(o * 131));
        norm += amp;
        amp *= 0.5;
        freq *= 2.02;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}
}

/// Cells around the one a point is in, itself included, along each axis from first to last.
const NEIGHBOURS: usize = 27;

crate::for_this_processor! {
/// 3D Worley (cellular) nearest-feature distance in `[0, ~1.5]`.
/// Used inverted to carve porous reef limestone pits, ledges, and cryptic crevices.
pub fn worley_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let at = [x, y, z];
    let corner = at.map(|v| v.floor() as i32);
    // The feature points of all neighbours at once: these loops become a few wide instructions
    let mut cell = [[0i32; NEIGHBOURS]; 3];
    for i in 0..NEIGHBOURS {
        cell[0][i] = corner[0] + OFFSETS[0][i];
        cell[1][i] = corner[1] + OFFSETS[1][i];
        cell[2][i] = corner[2] + OFFSETS[2][i];
    }
    let mut squared = [0.0f32; NEIGHBOURS];
    for i in 0..NEIGHBOURS {
        let h0 = hash3(cell[0][i], cell[1][i], cell[2][i], seed);
        let h1 = hash_u32(h0 ^ 0x9e37_79b9);
        let h2 = hash_u32(h1 ^ 0x85eb_ca6b);
        let vx = cell[0][i] as f32 + hash_f32(h0) - x;
        let vy = cell[1][i] as f32 + hash_f32(h1) - y;
        let vz = cell[2][i] as f32 + hash_f32(h2) - z;
        squared[i] = vx * vx + vy * vy + vz * vz;
    }
    // Numbers that are not negative sort like their bits, which can be compared in any order
    let nearest = squared.into_iter().fold(u32::MAX, |least, d| least.min(d.to_bits()));
    f32::from_bits(nearest).sqrt()
}
}

/// Steps from a cell to its neighbours along x, y and z.
const OFFSETS: [[i32; NEIGHBOURS]; 3] = {
    let mut out = [[0; NEIGHBOURS]; 3];
    let mut i = 0;
    while i < NEIGHBOURS {
        out[0][i] = (i % 3) as i32 - 1;
        out[1][i] = (i / 3 % 3) as i32 - 1;
        out[2][i] = (i / 9) as i32 - 1;
        i += 1;
    }
    out
};

/// Polynomial smooth minimum for blending touching rock pieces in the same cluster.
#[inline]
pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return a.min(b);
    }
    let h = ((k - (a - b).abs()).max(0.0)) / k;
    a.min(b) - h * h * k * 0.25
}

/// Rotate vector `v` by unit quaternion `q = [x, y, z, w]`.
#[inline]
pub fn quat_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let qv = [q[0], q[1], q[2]];
    let qw = q[3];
    let t = [
        2.0 * (qv[1] * v[2] - qv[2] * v[1]),
        2.0 * (qv[2] * v[0] - qv[0] * v[2]),
        2.0 * (qv[0] * v[1] - qv[1] * v[0]),
    ];
    [
        v[0] + qw * t[0] + (qv[1] * t[2] - qv[2] * t[1]),
        v[1] + qw * t[1] + (qv[2] * t[0] - qv[0] * t[2]),
        v[2] + qw * t[2] + (qv[0] * t[1] - qv[1] * t[0]),
    ]
}

/// Inverse-rotate vector `v` by unit quaternion `q = [x, y, z, w]`.
#[inline]
pub fn quat_inv_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    quat_rotate([-q[0], -q[1], -q[2], q[3]], v)
}

/// Approximate ellipsoid SDF (exact enough for raymarching & Surface Nets).
#[inline]
pub fn sd_ellipsoid(p: [f32; 3], r: [f32; 3]) -> f32 {
    let rx = r[0].max(1e-4);
    let ry = r[1].max(1e-4);
    let rz = r[2].max(1e-4);
    let k0 = ((p[0] / rx).powi(2) + (p[1] / ry).powi(2) + (p[2] / rz).powi(2)).sqrt();
    if k0 < 1e-6 {
        return -rx.min(ry).min(rz);
    }
    let k1 = ((p[0] / (rx * rx)).powi(2) + (p[1] / (ry * ry)).powi(2) + (p[2] / (rz * rz)).powi(2))
        .sqrt();
    k0 * (k0 - 1.0) / k1
}

/// Rounded box SDF (for flat limestone shelf / overhang ledges).
#[inline]
pub fn sd_round_box(p: [f32; 3], b: [f32; 3], r: f32) -> f32 {
    let qx = p[0].abs() - b[0];
    let qy = p[1].abs() - b[1];
    let qz = p[2].abs() - b[2];
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let oz = qz.max(0.0);
    (ox * ox + oy * oy + oz * oz).sqrt() + qx.max(qy.max(qz)).min(0.0) - r
}

/// Capsule SDF from segment `a` to `b` with radius `r`.
#[inline]
pub fn sd_capsule(p: [f32; 3], a: [f32; 3], b: [f32; 3], r: f32) -> f32 {
    let pa = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let baba = ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2];
    let h = if baba > 1e-8 {
        ((pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2]) / baba).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = pa[0] - ba[0] * h;
    let dy = pa[1] - ba[1] * h;
    let dz = pa[2] - ba[2] * h;
    (dx * dx + dy * dy + dz * dz).sqrt() - r
}

/// Upper-half torus arch SDF in the XY plane (spans X, rises in +Y).
#[inline]
pub fn sd_arch(p: [f32; 3], major_r: f32, minor_r: f32) -> f32 {
    let py = p[1].max(0.0);
    let len_xy = (p[0] * p[0] + py * py).sqrt();
    let qx = len_xy - major_r;
    let qy = p[2];
    let d_arc = (qx * qx + qy * qy).sqrt() - minor_r;
    if p[1] < 0.0 {
        // Extend feet gently downward so arch anchors into rock/sand
        let foot_x = (p[0].abs() - major_r).abs();
        let d_foot = (foot_x * foot_x + p[2] * p[2]).sqrt() - minor_r * 1.1;
        d_foot.max(-p[1] - minor_r)
    } else {
        d_arc
    }
}
