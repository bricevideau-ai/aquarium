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
pub fn value_noise_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let fz = z - iz as f32;
    let u = fade(fx);
    let v = fade(fy);
    let w = fade(fz);

    let c000 = hash_f32(hash3(ix, iy, iz, seed));
    let c100 = hash_f32(hash3(ix + 1, iy, iz, seed));
    let c010 = hash_f32(hash3(ix, iy + 1, iz, seed));
    let c110 = hash_f32(hash3(ix + 1, iy + 1, iz, seed));
    let c001 = hash_f32(hash3(ix, iy, iz + 1, seed));
    let c101 = hash_f32(hash3(ix + 1, iy, iz + 1, seed));
    let c011 = hash_f32(hash3(ix, iy + 1, iz + 1, seed));
    let c111 = hash_f32(hash3(ix + 1, iy + 1, iz + 1, seed));

    let x00 = lerp(c000, c100, u);
    let x10 = lerp(c010, c110, u);
    let x01 = lerp(c001, c101, u);
    let x11 = lerp(c011, c111, u);
    let y0 = lerp(x00, x10, v);
    let y1 = lerp(x01, x11, v);
    lerp(y0, y1, w) * 2.0 - 1.0
}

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

/// 3D Worley (cellular) nearest-feature distance in `[0, ~1.5]`.
/// Used inverted to carve porous reef limestone pits, ledges, and cryptic crevices.
pub fn worley_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let mut min_d2 = 1e9_f32;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cx = ix + dx;
                let cy = iy + dy;
                let cz = iz + dz;
                let h0 = hash3(cx, cy, cz, seed);
                let h1 = hash_u32(h0 ^ 0x9e37_79b9);
                let h2 = hash_u32(h1 ^ 0x85eb_ca6b);
                let px = cx as f32 + hash_f32(h0);
                let py = cy as f32 + hash_f32(h1);
                let pz = cz as f32 + hash_f32(h2);
                let vx = px - x;
                let vy = py - y;
                let vz = pz - z;
                let d2 = vx * vx + vy * vy + vz * vz;
                if d2 < min_d2 {
                    min_d2 = d2;
                }
            }
        }
    }
    min_d2.sqrt()
}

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
