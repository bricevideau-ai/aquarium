//! Render mesh of a collector urchin (*Tripneustes gratilla*): a low dome of five-fold symmetry
//! under a coat of short, blunt spines that stand in ten bands with bare dark lanes between them,
//! and long tube feet reaching out past the spines.
//!
//! The test (the shell without spines) is 1 across; the mouth side rests at `y = 0`. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: `(random number of the organ, height on the test 0..1)`.
//! - `colors`: direction the organ points (0.5 + 0.5 xyz); alpha = darkness of the lane it is in.

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{
    across, add, cross, grid_indices, lerp, normalize, scale3, smoothstep, ProcMesh,
};
use std::f32::consts::{PI, TAU};

pub const PART_TEST: u32 = 0;
pub const PART_SPINE: u32 = 1;
pub const PART_FOOT: u32 = 2;

/// Spine length and spacing relative to the test (short and dense in this genus).
const SPINE: f32 = 0.125;
const SPACING: f32 = 0.036;
/// Radius of a spine, and how far under the skin it is rooted.
const SPINE_R: f32 = 0.0080;
const ROOTED: f32 = 0.003;
/// Radius of the spines and tube feet along their length, against that at the base of the shaft, and place along
/// it. A tube foot also bows aside (third number, against its greatest bow) and ends in a sucker.
const SPINE_SHAPE: [[f32; 2]; 5] = [
    [0.0, 1.5],
    [0.07, 1.05],
    [0.6, 0.85],
    [0.95, 0.5],
    [1.0, 0.05],
];
const FOOT_SHAPE: [[f32; 3]; 6] = [
    [0.0, 1.4, 0.0],
    [0.3, 1.0, 0.6],
    [0.6, 0.9, 1.0],
    [0.95, 0.9, 0.5],
    [0.97, 2.3, 0.45],
    [1.0, 2.0, 0.4],
];
/// Rows of spines run from the ring around the anus to the rim of the mouth (angle from the top, rad).
const SPINES_FROM: f32 = 0.11;
const SPINES_TO: f32 = 2.55;
/// Length of the way over the test for each rad of that angle.
const WAY_PER_RAD: f32 = 0.44;
/// Bands of spines, two to each of the five rays of the animal, and the share of a band that they cover.
const BANDS: usize = 10;
const COVERED: f32 = 0.80;
/// Half width of the bare lane between two bands (share of a band), sharp and at its faint edge.
const LANE: [f32; 2] = [0.05, 0.16];
/// Tube feet: to either side of the middle of a ray (rad), in each of these ten columns, over this range from the
/// top, shortest and longest, radius, and most that one bows aside.
const FEET_ASIDE: f32 = 0.17;
const FEET_PER_COLUMN: usize = 24;
const FEET_FROM: f32 = 0.45;
const FEET_OVER: f32 = 2.0;
const FOOT_LEN: [f32; 2] = [0.13, 0.24];
const FOOT_R: f32 = 0.0030;
const FOOT_BOW: f32 = 0.03;
/// Height of the widest part of the test, how far the dome rises above it and the mouth side is below it, and the
/// height of the top.
const WAIST: f32 = 0.23;
const DOME: f32 = 0.33;
const UNDERSIDE: f32 = 0.15;
const HEIGHT: f32 = WAIST + DOME;
/// How round the outline is seen from the side (1 = an ellipse), and how much it bulges at the five rays.
const ROUND: f32 = 0.88;
const FIVE_SIDED: f32 = 0.018;
/// Organs keep this far from the ground, and are at least so long.
const OFF_GROUND: f32 = 0.004;
const FEET_OFF_GROUND: f32 = 0.003;
const SHORTEST: f32 = 0.02;

/// Point and outward normal of the test at polar angle `phi` (0 = top) and azimuth `az`.
fn test_at(phi: f32, az: f32) -> ([f32; 3], [f32; 3]) {
    let at = |phi: f32, az: f32| {
        let (s, c) = (phi.sin().max(0.0), phi.cos());
        // Domed above, flat below, faintly five-sided
        let r = 0.5 * s.powf(ROUND) * (1.0 + FIVE_SIDED * (5.0 * az).cos() * s);
        let y = WAIST + if c > 0.0 { DOME } else { UNDERSIDE } * c;
        [r * az.cos(), y, r * az.sin()]
    };
    /// So near the poles it faces straight up or down (rad), and step for the slope elsewhere.
    const POLE: f32 = 0.03;
    const STEP: f32 = 0.01;
    let p = at(phi, az);
    let n = if !(POLE..PI - POLE).contains(&phi) {
        [0.0, phi.cos().signum(), 0.0]
    } else {
        let d = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let n = cross(
            d(at(phi, az + STEP), at(phi, az - STEP)),
            d(at(phi + STEP, az), at(phi - STEP, az)),
        );
        let out = n[0] * p[0] + n[1] * (p[1] - WAIST) + n[2] * p[2];
        normalize(if out < 0.0 { scale3(n, -1.0) } else { n })
    };
    (p, n)
}

/// Bare lanes (1) run between the ten bands of spines.
fn lane(az: f32) -> f32 {
    let x = (az / TAU * BANDS as f32).rem_euclid(1.0);
    1.0 - smoothstep(LANE[0], LANE[1], x.min(1.0 - x))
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
    let [a, b] = across(dir);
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
                [k as f32 / COLS as f32, p[1] / HEIGHT],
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
    let mut phi = SPINES_FROM;
    let mut row = 0;
    while phi < SPINES_TO {
        let r = 0.5 * phi.sin().powf(ROUND);
        for band in 0..BANDS {
            // Bands on the plates with tube feet are narrower than those between them
            let arc = r * TAU / BANDS as f32;
            let n = ((arc * COVERED / SPACING).round() as usize).max(usize::from(row % 2 == 0));
            for k in 0..n {
                let x = 0.5 + COVERED * ((k as f32 + 0.5) / n as f32 - 0.5);
                let x = x + rng.range(-0.10, 0.10) / n as f32;
                let az = (band as f32 + x) / BANDS as f32 * TAU;
                let (p, nrm) = test_at(phi + rng.range(-0.02, 0.02), az);
                let dir = normalize(add(
                    nrm,
                    [
                        rng.range(-0.22, 0.22),
                        rng.range(-0.16, 0.16),
                        rng.range(-0.22, 0.22),
                    ],
                ));
                // Longest around the waist
                let side = smoothstep(0.1, 1.2, phi) * (1.0 - 0.35 * smoothstep(1.7, 2.5, phi));
                let mut len = SPINE * lerp(0.65, 1.0, side) * rng.range(0.78, 1.15);
                // Under the test they stop at the ground
                if dir[1] < -0.05 {
                    len = len.min((p[1] - OFF_GROUND) / -dir[1]);
                }
                let w = SPINE_R * rng.range(0.85, 1.15);
                organ(
                    &mut m,
                    add(p, scale3(nrm, -ROOTED)),
                    dir,
                    len.max(SHORTEST),
                    &SPINE_SHAPE.map(|[t, thick]| (t, w * thick, 0.0)),
                    5,
                    PART_SPINE,
                    [rng.next_f32(), p[1] / HEIGHT],
                    lane(az),
                );
            }
        }
        row += 1;
        phi += SPACING / WAY_PER_RAD;
    }

    // Tube feet along the edges of the five ambulacra
    for col in 0..BANDS {
        let edge = (col / 2) as f32 * TAU / 5.0
            + if col % 2 == 0 {
                -FEET_ASIDE
            } else {
                FEET_ASIDE
            };
        for i in 0..FEET_PER_COLUMN {
            let phi =
                FEET_FROM + FEET_OVER * (i as f32 + rng.next_f32() * 0.7) / FEET_PER_COLUMN as f32;
            let (p, nrm) = test_at(phi, edge + rng.range(-0.05, 0.05));
            let dir = normalize(add(
                nrm,
                [
                    rng.range(-0.35, 0.35),
                    rng.range(-0.5, 0.15),
                    rng.range(-0.35, 0.35),
                ],
            ));
            let mut len = rng.range(FOOT_LEN[0], FOOT_LEN[1]);
            if dir[1] < -0.05 {
                len = len.min((p[1] - FEET_OFF_GROUND) / -dir[1]);
            }
            let (w, bow) = (FOOT_R, rng.range(-FOOT_BOW, FOOT_BOW));
            organ(
                &mut m,
                p,
                dir,
                len.max(SHORTEST),
                &FOOT_SHAPE.map(|[t, thick, aside]| (t, w * thick, bow * aside)),
                5,
                PART_FOOT,
                [rng.next_f32(), p[1] / HEIGHT],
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
