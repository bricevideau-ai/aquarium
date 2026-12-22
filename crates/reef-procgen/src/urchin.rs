//! Render mesh of a collector urchin (*Tripneustes gratilla*): a low dome of five-fold symmetry
//! under a coat of short, blunt spines that stand in ten bands with bare dark lanes between them,
//! and long tube feet reaching out past the spines.
//!
//! The test (the shell without spines) is 1 across; the mouth side rests at `y = 0`. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: `(random number of the organ, height on the test 0..1)`.
//! - `colors`: direction the organ points (0.5 + 0.5 xyz); alpha = darkness of the lane it is in.

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{add, cross, grid_indices, lerp, normalize, scale3, smoothstep, ProcMesh};
use std::f32::consts::{PI, TAU};

pub const PART_TEST: u32 = 0;
pub const PART_SPINE: u32 = 1;
pub const PART_FOOT: u32 = 2;

/// Spine length and spacing relative to the test (short and dense in this genus).
const SPINE: f32 = 0.125;
const SPACING: f32 = 0.036;

/// Point and outward normal of the test at polar angle `phi` (0 = top) and azimuth `az`.
fn test_at(phi: f32, az: f32) -> ([f32; 3], [f32; 3]) {
    let at = |phi: f32, az: f32| {
        let (s, c) = (phi.sin().max(0.0), phi.cos());
        // Domed above, flat below, faintly five-sided
        let r = 0.5 * s.powf(0.88) * (1.0 + 0.018 * (5.0 * az).cos() * s);
        let y = 0.23 + if c > 0.0 { 0.33 } else { 0.15 } * c;
        [r * az.cos(), y, r * az.sin()]
    };
    let p = at(phi, az);
    let n = if !(0.03..PI - 0.03).contains(&phi) {
        [0.0, phi.cos().signum(), 0.0]
    } else {
        let d = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let n = cross(
            d(at(phi, az + 0.01), at(phi, az - 0.01)),
            d(at(phi + 0.01, az), at(phi - 0.01, az)),
        );
        let out = n[0] * p[0] + n[1] * (p[1] - 0.23) + n[2] * p[2];
        normalize(if out < 0.0 { scale3(n, -1.0) } else { n })
    };
    (p, n)
}

/// Bare lanes (1) run between the ten bands of spines.
fn lane(az: f32) -> f32 {
    let x = (az / TAU * 10.0).rem_euclid(1.0);
    1.0 - smoothstep(0.05, 0.16, x.min(1.0 - x))
}

/// Round organ standing at `base`: `rings` = (place 0..1, radius, sideways shift).
#[allow(clippy::too_many_arguments)]
fn organ(
    m: &mut ProcMesh,
    base: [f32; 3],
    dir: [f32; 3],
    len: f32,
    rings: &[(f32, f32, f32)],
    sides: usize,
    part: u32,
    uv: [f32; 2],
    dark: f32,
) {
    let a = normalize(cross(
        dir,
        if dir[1].abs() < 0.8 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        },
    ));
    let b = cross(dir, a);
    let start = m.vertex_count() as u32;
    for &(t, r, shift) in rings {
        let c = add(add(base, scale3(dir, t * len)), scale3(a, shift));
        for k in 0..sides {
            let ang = k as f32 / sides as f32 * TAU;
            let n = add(scale3(a, ang.cos()), scale3(b, ang.sin()));
            m.push_vertex(
                add(c, scale3(n, r)),
                normalize(add(n, scale3(dir, 0.25))),
                uv,
                [part as f32, t],
                [
                    0.5 + 0.5 * dir[0],
                    0.5 + 0.5 * dir[1],
                    0.5 + 0.5 * dir[2],
                    dark,
                ],
            );
        }
    }
    grid_indices(m, start, rings.len(), sides, true);
}

pub fn urchin_mesh(seed: u64) -> ProcMesh {
    const ROWS: usize = 40;
    const COLS: usize = 80;
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    for i in 0..ROWS {
        let phi = PI * i as f32 / (ROWS - 1) as f32;
        for k in 0..COLS {
            let az = TAU * k as f32 / COLS as f32;
            let (p, n) = test_at(phi, az);
            m.push_vertex(
                p,
                n,
                [k as f32 / COLS as f32, p[1] / 0.56],
                [PART_TEST as f32, 0.0],
                [
                    0.5 + 0.5 * n[0],
                    0.5 + 0.5 * n[1],
                    0.5 + 0.5 * n[2],
                    lane(az),
                ],
            );
        }
    }
    grid_indices(&mut m, 0, ROWS, COLS, true);

    // Rows of spines from just around the anus to the rim of the mouth
    let mut phi = 0.11_f32;
    let mut row = 0;
    while phi < 2.55 {
        let r = 0.5 * phi.sin().powf(0.88);
        for band in 0..10 {
            // Bands on the plates with tube feet are narrower than those between them
            let arc = r * TAU / 10.0;
            let n = ((arc * 0.80 / SPACING).round() as usize).max(usize::from(row % 2 == 0));
            for k in 0..n {
                let x = 0.5 + 0.80 * ((k as f32 + 0.5) / n as f32 - 0.5);
                let x = x + rng.range(-0.10, 0.10) / n as f32;
                let az = (band as f32 + x) / 10.0 * TAU;
                let (p, nrm) = test_at(phi + rng.range(-0.02, 0.02), az);
                let dir = normalize(add(
                    nrm,
                    [
                        rng.range(-0.22, 0.22),
                        rng.range(-0.16, 0.16),
                        rng.range(-0.22, 0.22),
                    ],
                ));
                let side = smoothstep(0.1, 1.2, phi) * (1.0 - 0.35 * smoothstep(1.7, 2.5, phi));
                let mut len = SPINE * lerp(0.65, 1.0, side) * rng.range(0.78, 1.15);
                // Under the test they stop at the ground
                if dir[1] < -0.05 {
                    len = len.min((p[1] - 0.004) / -dir[1]);
                }
                let w = 0.0080 * rng.range(0.85, 1.15);
                organ(
                    &mut m,
                    add(p, scale3(nrm, -0.003)),
                    dir,
                    len.max(0.02),
                    &[
                        (0.0, w * 1.5, 0.0),
                        (0.07, w * 1.05, 0.0),
                        (0.6, w * 0.85, 0.0),
                        (0.95, w * 0.5, 0.0),
                        (1.0, w * 0.05, 0.0),
                    ],
                    5,
                    PART_SPINE,
                    [rng.next_f32(), p[1] / 0.56],
                    lane(az),
                );
            }
        }
        row += 1;
        phi += SPACING / 0.44;
    }

    // Tube feet along the edges of the five ambulacra
    for col in 0..10 {
        let edge = (col / 2) as f32 * TAU / 5.0 + if col % 2 == 0 { -0.17 } else { 0.17 };
        for i in 0..24 {
            let phi = 0.45 + 2.0 * (i as f32 + rng.next_f32() * 0.7) / 24.0;
            let (p, nrm) = test_at(phi, edge + rng.range(-0.05, 0.05));
            let dir = normalize(add(
                nrm,
                [
                    rng.range(-0.35, 0.35),
                    rng.range(-0.5, 0.15),
                    rng.range(-0.35, 0.35),
                ],
            ));
            let mut len = rng.range(0.13, 0.24);
            if dir[1] < -0.05 {
                len = len.min((p[1] - 0.003) / -dir[1]);
            }
            let (w, bow) = (0.0030, rng.range(-0.03, 0.03));
            organ(
                &mut m,
                p,
                dir,
                len.max(0.02),
                &[
                    (0.0, w * 1.4, 0.0),
                    (0.3, w, bow * 0.6),
                    (0.6, w * 0.9, bow),
                    (0.95, w * 0.9, bow * 0.5),
                    (0.97, w * 2.3, bow * 0.45),
                    (1.0, w * 2.0, bow * 0.4),
                ],
                5,
                PART_FOOT,
                [rng.next_f32(), p[1] / 0.56],
                0.0,
            );
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urchin_is_a_valid_low_dome_with_short_spines() {
        let m = urchin_mesh(1);
        m.validate().unwrap();
        assert!(m.vertex_count() < 60_000, "{}", m.vertex_count());
        let (lo, hi) = m.bounds();
        assert!(lo[1] > -0.02 && hi[1] > 0.55 && hi[1] < 0.85);
        assert!(hi[0] - lo[0] > 1.1 && hi[0] - lo[0] < 1.5);
        // Outward-facing test
        for i in 0..40 * 80 {
            let (p, n) = (m.positions[i], m.normals[i]);
            assert!(p[0] * n[0] + (p[1] - 0.23) * n[1] + p[2] * n[2] > 0.0);
        }
    }
}
