//! Render mesh of a black sea cucumber (*Holothuria atra*): a soft, wrinkled sausage with a coat
//! of sand grains that leaves two rows of round bare spots along the back, tube feet under the
//! belly and a ring of twenty mop-like tentacles around a mouth that faces the ground. Also the
//! pellets of sand it leaves behind.
//!
//! Lengths are in body lengths and angles in rad. The numbers left in the formulas draw the folds, the sag of the
//! sides and the pads of the tentacles, by eye.
//!
//! The body is 1 long and lies straight: the head at `z = 0`, the tail at `z = -1`, the sole at
//! `y = 0`. The shader bends it along the animal's path. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: `(random number of the organ, how bare the skin is of sand)`.
//! - `colors`: point the organ grows from, `(x + 0.5, y, -z, 1)`, so that grains stay whole and
//!   tentacles can reach out.

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{
    across, add, grid_indices, grid_normals, icosphere, normalize, scale3, smoothstep, ProcMesh,
};
use std::f32::consts::{PI, TAU};

pub const PART_SKIN: u32 = 0;
pub const PART_GRAIN: u32 = 1;
pub const PART_FOOT: u32 = 2;
pub const PART_TENTACLE: u32 = 3;

/// Greatest radius; `reef_core::cucumber::BODY_RADIUS` keeps the same distance from rock.
const RADIUS: f32 = 0.125;
const TENTACLES: usize = 20;
/// Lobes on the pad of each; how far the pads of every other tentacle reach, and the lobes of a pad.
const LOBES: usize = 11;
const PADS_REACH: [f32; 2] = [0.092, 0.066];
const LOBES_REACH: [f32; 2] = [0.019, 0.012];
/// Radii of a tentacle at root, knee and pad, and of a lobe along its length.
const TENTACLE_R: [f32; 3] = [0.0085, 0.0062, 0.0070];
const LOBE_R: [f32; 4] = [0.0045, 0.0034, 0.0026, 0.0002];
/// How far behind the front end the mouth is, and its height against the greatest radius.
const MOUTH_BACK: f32 = 0.035;
const MOUTH_HIGH: f32 = 0.45;
/// The head and the tail are rounded over these lengths.
const HEAD_ROUND: f32 = 0.12;
const TAIL_ROUND: f32 = 0.16;
/// Bare spots along each side of the back: how many, where the first is and how far on the last, how far down the
/// side (angle from the top), and their radius.
const SPOTS: usize = 7;
const SPOTS_FROM: f32 = 0.13;
const SPOTS_OVER: f32 = 0.76;
const SPOTS_ANGLE: f32 = 0.62;
const SPOT_R: f32 = 0.030;
/// Angle from the top at which the coat of sand thins out, and where the bare sole begins.
const SOLE_FROM: [f32; 2] = [1.9, 2.4];
/// Places where a grain may stick, and radius of the smallest; the few coarsest are three times as large.
const GRAINS: usize = 8200;
const GRAIN_R: f32 = 0.0019;
const COARSER: f32 = 2.0;
/// Papillae on the back and tube feet under the belly: how many, shortest and longest, and radius.
const PAPILLAE: usize = 200;
const PAPILLA_LEN: [f32; 2] = [0.004, 0.009];
const PAPILLA_R: f32 = 0.0032;
const FEET: usize = 440;
const FOOT_LEN: [f32; 2] = [0.012, 0.024];
const FOOT_R: f32 = 0.0030;

/// Radius of the body at `s` (0 = head, 1 = tail) relative to the greatest.
fn girth(s: f32) -> f32 {
    let end = |d: f32, len: f32| {
        let t = (d / len).clamp(0.0, 1.0);
        (1.0 - (1.0 - t).powi(2)).sqrt()
    };
    end(s, HEAD_ROUND)
        * end(1.0 - s, TAIL_ROUND)
        * (0.90 + 0.10 * (PI * (s * 1.1 - 0.05)).sin().max(0.0))
}

/// Skin at `s` along the body and angle `a` (0 = top, pi = sole), with its folds.
fn skin_at(s: f32, a: f32) -> [f32; 3] {
    let r = RADIUS * girth(s);
    // Folds run around the body, deeper towards the contracted ends
    let ends = 1.0 - smoothstep(0.0, 0.25, s.min(1.0 - s));
    let wave = |f: f32, p: f32| (s * f + 0.9 * (a * 2.0 + p).sin() + p).sin();
    let fold = 0.5 * wave(95.0, 0.3) + 0.35 * wave(161.0, 1.9) + 0.25 * wave(47.0, 4.0);
    // Shallow bumps where papillae sit
    let lumps = (a * 7.0 + 2.0 * (s * 31.0).sin()).sin() * (s * 78.0).cos();
    let r = r * (1.0 + 0.022 * fold * (0.6 + ends) + 0.012 * lumps);
    let (sin, cos) = a.sin_cos();
    // Flat sole, sagging sides
    let y = if cos >= 0.0 {
        0.86 * cos
    } else {
        -0.72 * (1.0 - (1.0 + cos).powf(1.7))
    };
    // The ends taper down to the ground
    let axis = 0.72 * RADIUS * (0.3 + 0.7 * girth(s));
    [r * 1.06 * sin, (axis + r * y).max(0.001), -s]
}

/// How bare of sand the skin is there: round spots in two rows, and the sole.
fn bare(s: f32, a: f32) -> f32 {
    let mut b = smoothstep(SOLE_FROM[0], SOLE_FROM[1], a.abs());
    for k in 0..SPOTS {
        let c = SPOTS_FROM + SPOTS_OVER * k as f32 / (SPOTS - 1) as f32;
        let d = ((s - c) / SPOT_R).hypot((a.abs() - SPOTS_ANGLE) * RADIUS / SPOT_R);
        b = b.max(1.0 - smoothstep(0.75, 1.15, d));
    }
    // And both ends
    b.max(1.0 - smoothstep(0.02, 0.07, s))
        .max(1.0 - smoothstep(0.0, 0.03, 1.0 - s))
}

fn seat(p: [f32; 3]) -> [f32; 4] {
    [p[0] + 0.5, p[1], -p[2], 1.0]
}

/// A chipped grain of about unit radius.
fn push_grain(
    m: &mut ProcMesh,
    rng: &mut SplitMix64,
    at: [f32; 3],
    r: f32,
    seated: [f32; 4],
    bare: f32,
) {
    let mut g = icosphere(0);
    let axis: [f32; 3] = std::array::from_fn(|_| rng.range(0.65, 1.15));
    let twist = crate::proc_mesh::mat_mul(
        crate::proc_mesh::rot_x(rng.range(0.0, TAU)),
        crate::proc_mesh::rot_y(rng.range(0.0, TAU)),
    );
    for p in &mut g.positions {
        let k = rng.range(0.8, 1.15);
        *p = std::array::from_fn(|i| p[i] * axis[i] * k);
    }
    g.transform(twist, r, at);
    let id = rng.next_f32();
    g.uvs.iter_mut().for_each(|u| *u = [id, bare]);
    g.uv2s
        .iter_mut()
        .for_each(|u| *u = [PART_GRAIN as f32, 0.5]);
    g.colors.iter_mut().for_each(|c| *c = seated);
    m.append(&g);
}

/// Round organ through `rings` = (centre, radius).
fn organ(
    m: &mut ProcMesh,
    rings: &[([f32; 3], f32)],
    sides: usize,
    part: u32,
    id: f32,
    seated: [f32; 4],
) {
    let dir = normalize(std::array::from_fn(|k| {
        rings[rings.len() - 1].0[k] - rings[0].0[k]
    }));
    let [a, b] = across(dir);
    let start = m.vertex_count() as u32;
    for (i, &(c, r)) in rings.iter().enumerate() {
        for k in 0..sides {
            let ang = k as f32 / sides as f32 * TAU;
            let n = add(scale3(a, ang.cos()), scale3(b, ang.sin()));
            m.push_vertex(
                add(c, scale3(n, r)),
                normalize(add(n, scale3(dir, 0.3))),
                [id, 1.0],
                [part as f32, i as f32 / (rings.len() - 1) as f32],
                seated,
            );
        }
    }
    grid_indices(m, start, rings.len(), sides, true);
}

pub fn cucumber_mesh(seed: u64) -> ProcMesh {
    const ROWS: usize = 200;
    const COLS: usize = 72;
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    let mut points = Vec::with_capacity(ROWS * COLS);
    let mut angles = Vec::with_capacity(ROWS * COLS);
    for i in 0..ROWS {
        // Rows close up towards the rounded ends
        let u = i as f32 / (ROWS - 1) as f32;
        let s = 0.5 - 0.5 * ((PI * u).cos() * 0.6 + (1.0 - 2.0 * u) * 0.4);
        for k in 0..COLS {
            let a = (k as f32 / COLS as f32 - 0.5) * TAU;
            points.push(skin_at(s, a));
            angles.push((s, a));
        }
    }
    let mut normals = grid_normals(&points, ROWS, COLS, true, -1.0);
    // The ends close in a point each
    normals[..COLS].fill([0.0, 0.0, 1.0]);
    normals[(ROWS - 1) * COLS..].fill([0.0, 0.0, -1.0]);
    for ((p, n), (s, a)) in points.iter().zip(&normals).zip(&angles) {
        m.push_vertex(
            *p,
            *n,
            [0.0, bare(*s, *a)],
            [PART_SKIN as f32, *s],
            seat(*p),
        );
    }
    grid_indices(&mut m, 0, ROWS, COLS, true);

    // The coat of sand, patchy as mucus holds it
    for _ in 0..GRAINS {
        let s = rng.range(0.03, 0.985);
        let a = rng.range(-2.25, 2.25);
        let patchy =
            0.74 + 0.22 * (s * 23.0 + 3.0 * a.sin()).sin() + 0.18 * (s * 61.0 + a * 4.0).sin();
        if rng.next_f32() > patchy * (1.0 - bare(s, a)) {
            continue;
        }
        let p = skin_at(s, a);
        // Mostly fine sand, some coarser bits
        let r = GRAIN_R * (1.0 + COARSER * rng.next_f32().powi(5));
        push_grain(&mut m, &mut rng, p, r, seat(p), bare(s, a));
    }

    // Papillae scattered over the back, tube feet crowded under the belly
    for i in 0..PAPILLAE + FEET {
        let sole = i >= PAPILLAE;
        let s = rng.range(0.06, 0.96);
        let side = if rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        let a = side
            * if sole {
                rng.range(1.75, 2.7)
            } else {
                rng.range(0.0, 1.7)
            };
        let p = skin_at(s, a);
        let out = normalize([a.sin(), a.cos().max(-0.35), rng.range(-0.3, 0.3)]);
        let (len, w) = if sole {
            (rng.range(FOOT_LEN[0], FOOT_LEN[1]), FOOT_R)
        } else {
            (rng.range(PAPILLA_LEN[0], PAPILLA_LEN[1]), PAPILLA_R)
        };
        let tip = add(p, scale3(out, len));
        let tip = [tip[0], if sole { 0.0015 } else { tip[1] }, tip[2]];
        let half: [f32; 3] = std::array::from_fn(|k| 0.5 * (p[k] + tip[k]) + 0.15 * len * out[k]);
        // Tube feet end in a sucker, papillae in a point
        let foot = if sole { 1.5 } else { 0.5 };
        organ(
            &mut m,
            &[
                (p, w * 1.3),
                (half, w * 0.9),
                (tip, w * foot),
                (add(tip, scale3(out, 0.0004)), w * 0.1),
            ],
            5,
            PART_FOOT,
            rng.next_f32(),
            seat(p),
        );
    }

    // Tentacles: a stalk each, spreading into a lobed pad that dabs at the sand
    let mouth = [0.0, MOUTH_HIGH * RADIUS, -MOUTH_BACK];
    for i in 0..TENTACLES {
        let ang = TAU * (i as f32 + rng.range(-0.2, 0.2)) / TENTACLES as f32;
        let reach = PADS_REACH[i % 2] * rng.range(0.88, 1.12);
        let pad = [
            mouth[0] + 1.05 * reach * ang.sin(),
            0.009 + rng.range(0.0, 0.004),
            mouth[2] + 0.030 + 0.85 * reach * ang.cos(),
        ];
        let root = [0.030 * ang.sin(), mouth[1], mouth[2] + 0.018 * ang.cos()];
        let knee: [f32; 3] = [
            0.45 * root[0] + 0.55 * pad[0],
            0.034,
            0.45 * root[2] + 0.55 * pad[2],
        ];
        let id = rng.next_f32();
        organ(
            &mut m,
            &[
                (root, TENTACLE_R[0]),
                (knee, TENTACLE_R[1]),
                (pad, TENTACLE_R[2]),
            ],
            7,
            PART_TENTACLE,
            id,
            seat(root),
        );
        for l in 0..LOBES {
            let la = TAU * l as f32 / LOBES as f32 + rng.range(-0.2, 0.2);
            let far = LOBES_REACH[l % 2] * rng.range(0.85, 1.15);
            let tip = [
                pad[0] + far * la.sin(),
                rng.range(0.001, 0.006),
                pad[2] + far * la.cos(),
            ];
            let mid = [
                pad[0] + 0.55 * far * la.sin(),
                pad[1] + 0.003,
                pad[2] + 0.55 * far * la.cos(),
            ];
            organ(
                &mut m,
                &[
                    (pad, LOBE_R[0]),
                    (mid, LOBE_R[1]),
                    (tip, LOBE_R[2]),
                    (tip, LOBE_R[3]),
                ],
                5,
                PART_TENTACLE,
                id,
                seat(root),
            );
        }
    }
    m
}

/// A pellet: a short, bent sausage of packed sand along x, of radius 1, resting on `y = 0`.
pub fn pellet_mesh(seed: u64) -> ProcMesh {
    let mut rng = SplitMix64::new(seed);
    let mut m = ProcMesh::default();
    /// Half its length, how much it narrows to the ends, and how far these are bent aside, against its radius.
    const HALF: f32 = 1.45;
    const NARROWER: f32 = 0.45;
    const BENT: f32 = 0.35;
    /// Radius of the core in which the grains sit; the ends are closed.
    const CORE_R: f32 = 0.78;
    const RINGS: usize = 9;
    const SIDES: usize = 10;
    /// Grains on it, how far from its middle line they sit, and their radius.
    const PACKED: usize = 330;
    const PACKED_AT: [f32; 2] = [0.72, 0.92];
    const PACKED_R: [f32; 2] = [0.10, 0.24];
    // Grains packed over its surface; a dark core closes the gaps
    let at = |t: f32, a: f32, r: f32| {
        let x = HALF * t;
        let r = r * (1.0 - NARROWER * t.abs().powi(4));
        [x, 1.0 + r * a.cos(), r * a.sin() + BENT * t * t - 0.15]
    };
    let start = m.vertex_count() as u32;
    for i in 0..RINGS {
        let t = 2.0 * i as f32 / (RINGS - 1) as f32 - 1.0;
        for k in 0..SIDES {
            let a = TAU * k as f32 / SIDES as f32;
            let end = i == 0 || i == RINGS - 1;
            let r = if end { 0.05 } else { CORE_R };
            m.push_vertex(
                at(t, a, r),
                [0.0, a.cos(), a.sin()],
                [0.5, 0.0],
                [PART_GRAIN as f32, 0.0],
                [0.5, 0.0, 0.0, 1.0],
            );
        }
    }
    grid_indices(&mut m, start, RINGS, SIDES, true);
    for _ in 0..PACKED {
        let p = at(
            rng.range(-1.0, 1.0),
            rng.range(0.0, TAU),
            rng.range(PACKED_AT[0], PACKED_AT[1]),
        );
        let r = rng.range(PACKED_R[0], PACKED_R[1]);
        push_grain(&mut m, &mut rng, p, r, [0.5, 0.0, 0.0, 1.0], 0.0);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_is_a_valid_sausage_on_the_ground() {
        let m = cucumber_mesh(1);
        m.validate().unwrap();
        assert!(m.vertex_count() < 120_000, "{}", m.vertex_count());
        let (lo, hi) = m.bounds();
        assert!(lo[1] > -0.006 && hi[1] < 0.23, "{lo:?} {hi:?}");
        assert!(hi[2] < 0.12 && lo[2] > -1.02);
        for i in 0..200 * 72 {
            let (p, n) = (m.positions[i], m.normals[i]);
            assert!(p[0] * n[0] + (p[1] - 0.06) * n[1] > -0.03, "{p:?} {n:?}");
        }
    }

    #[test]
    fn pellet_is_a_small_clump() {
        let m = pellet_mesh(1);
        m.validate().unwrap();
        let (lo, hi) = m.bounds();
        assert!(lo[1] > -0.3 && hi[1] < 2.3 && hi[0] - lo[0] < 3.5);
    }
}
