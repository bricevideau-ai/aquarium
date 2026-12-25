//! Render mesh of a firefish, *Nemateleotris magnifica*: a slender body with a blunt face and an
//! upturned mouth, large eyes, the tall white pennant of the first dorsal fin, the long low second
//! dorsal and anal fins, a rounded tail, see-through pectorals and thread-like pelvics.
//! [`crate::fish_rig`] moves it.
//!
//! Proportions are measured on two side views (R. Zerpe, Lembeh, and D. Delso, Madagascar; both on
//! Wikimedia Commons); fin rays are counted in Tea & Larson 2023 (Raffles Bull. Zool.).
//!
//! The animal is 1 long from the snout to the end of the tail and stands straight: head towards
//! `+z`, up `+y`. Channels:
//! - `uv2s`: `(part, -)`, `part` = one of `PART_*`; on the second dorsal and the anal fin the second
//!   value is how high the fin stands there, on the eye the way it faces (1 = outwards).
//! - `uvs`: on the body `(place from snout to tail 0..1, side: 0 = back .. 1 = belly)`, signed by
//!   side; on fins `(place among the rays, front to back or top to bottom 0..1, from base to edge
//!   0..1)`; on the eye the place on its disc -1..1.
//! - `colors`: `(bone / 255, second bone / 255, weight of the second, share in the lower jaw)`.

use crate::proc_mesh::{
    add, cross, grid_indices, grid_normals, icosphere, lerp, lerp3, normalize, scale3, smoothstep,
    sub, ProcMesh,
};
use std::f32::consts::PI;

type V3 = [f32; 3];

pub const PART_BODY: u32 = 0;
pub const PART_EYE: u32 = 1;
/// The pennant and the low part behind it.
pub const PART_DORSAL1: u32 = 2;
pub const PART_DORSAL2: u32 = 3;
pub const PART_ANAL: u32 = 4;
pub const PART_CAUDAL: u32 = 5;
pub const PART_PECTORAL: u32 = 6;
pub const PART_PELVIC: u32 = 7;

/// Bones: the head, then one per link of the back; the pennant; two per paired fin.
pub const SPINE: usize = 12;
pub const PENNANT_BONES: usize = SPINE;
pub const PENNANT: usize = 6;
pub const PECTORAL_BONES: usize = PENNANT_BONES + PENNANT;
pub const PELVIC_BONES: usize = PECTORAL_BONES + 4;
pub const BONES: usize = PELVIC_BONES + 4;

/// The middle of the animal, about which it turns, is this far from the snout.
pub const FRONT: f32 = 0.40;
/// The head is stiff up to here; then come the links.
const NECK: f32 = 0.18;
const LINK: f32 = 0.075;
/// Where the scales end and the tail fin begins.
const BODY_END: f32 = 0.845;

/// Where the pennant stands, how long it is, and how far it leans back at its foot and tip (rad).
const PENNANT_AT: f32 = 0.285;
const PENNANT_LEN: f32 = 0.47;
const PENNANT_LEAN: [f32; 2] = [0.45, 1.12];

/// Point about which link `k` (1..SPINE) of the back turns.
pub fn spine_joint(k: usize) -> V3 {
    [0.0, 0.0, FRONT - (NECK + LINK * (k as f32 - 1.0))]
}

/// Point of the leading edge of the pennant at `h` (0..1) of its length.
pub fn pennant(h: f32) -> V3 {
    let mut p = [0.0, top(PENNANT_AT) - 0.004, FRONT - PENNANT_AT];
    const N: usize = 24;
    for i in 0..N {
        let step = (h * N as f32 - i as f32).clamp(0.0, 1.0) / N as f32 * PENNANT_LEN;
        let lean = lerp(
            PENNANT_LEAN[0],
            PENNANT_LEAN[1],
            (i as f32 + 0.5) / N as f32,
        );
        p = add(p, [0.0, step * lean.cos(), -step * lean.sin()]);
    }
    p
}

/// Root and half-way joint of a pectoral fin.
pub fn pectoral_joints(right: bool) -> [V3; 2] {
    let side = if right { 1.0 } else { -1.0 };
    let root = [side * (width(0.215) - 0.004), -0.018, FRONT - 0.215];
    [root, add(root, [side * 0.030, -0.004, -0.062])]
}

/// Root and half-way joint of a pelvic fin.
pub fn pelvic_joints(right: bool) -> [V3; 2] {
    let side = if right { 1.0 } else { -1.0 };
    let root = [side * 0.013, bottom(0.165) + 0.006, FRONT - 0.165];
    [root, add(root, [side * 0.010, -0.052, -0.052])]
}

/// Smooth curve through `at` (cubic Hermite).
pub(crate) fn profile(s: f32, at: &[(f32, f32)]) -> f32 {
    let k = at
        .iter()
        .rposition(|p| p.0 <= s)
        .unwrap_or(0)
        .min(at.len() - 2);
    let (a, b) = (at[k], at[k + 1]);
    let slope = |i: usize| {
        let (lo, hi) = (at[i.saturating_sub(1)], at[(i + 1).min(at.len() - 1)]);
        (hi.1 - lo.1) / (hi.0 - lo.0)
    };
    let h = b.0 - a.0;
    let t = ((s - a.0) / h).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
        + (t3 - 2.0 * t2 + t) * h * slope(k)
        + (3.0 * t2 - 2.0 * t3) * b.1
        + (t3 - t2) * h * slope(k + 1)
}

/// Back, belly and half width at `s` from the snout.
pub fn top(s: f32) -> f32 {
    // The blunt snout starts like a ball
    let round = (1.0 - (1.0 - (s / 0.03).min(1.0)).powi(2)).sqrt();
    let line = [
        (0.0, 0.026),
        (0.03, 0.044),
        (0.07, 0.058),
        (0.12, 0.066),
        (0.20, 0.073),
        (0.30, 0.077),
        (0.45, 0.074),
        (0.60, 0.065),
        (0.72, 0.054),
        (0.86, 0.046),
    ];
    0.006 + (profile(s, &line) - 0.006) * round
}

pub fn bottom(s: f32) -> f32 {
    let round = (1.0 - (1.0 - (s / 0.03).min(1.0)).powi(2)).sqrt();
    let line = [
        (0.0, -0.016),
        (0.03, -0.033),
        (0.07, -0.050),
        (0.12, -0.062),
        (0.20, -0.073),
        (0.30, -0.078),
        (0.45, -0.073),
        (0.60, -0.063),
        (0.72, -0.052),
        (0.86, -0.045),
    ];
    0.006 + (profile(s, &line) - 0.006) * round
}

pub fn width(s: f32) -> f32 {
    let round = (1.0 - (1.0 - (s / 0.03).min(1.0)).powi(2)).sqrt();
    let line = [
        (0.0, 0.020),
        (0.03, 0.034),
        (0.07, 0.045),
        (0.12, 0.051),
        (0.20, 0.054),
        (0.30, 0.053),
        (0.45, 0.047),
        (0.60, 0.036),
        (0.72, 0.024),
        (0.80, 0.014),
        (0.86, 0.006),
    ];
    profile(s, &line) * round
}

/// Distance (in body lengths) from the skin of a straight fish to `p`, near enough for something
/// to stand on it.
pub fn body_distance(p: V3) -> f32 {
    let s = FRONT - p[2];
    let near = s.clamp(0.02, BODY_END);
    let (hi, lo, w) = (top(near), bottom(near), width(near).max(0.004));
    let (mid, half) = (0.5 * (hi + lo), 0.5 * (hi - lo));
    let y = p[1] - mid;
    let r = (p[0] / w).hypot(y / half).max(1e-3);
    let across = p[0].hypot(y) * (1.0 - 1.0 / r);
    if s == near {
        across
    } else {
        across.max(0.0).hypot(s - near)
    }
}

/// Bones that move what sits at `s` on the back.
fn spine_bones(s: f32, jaw: f32) -> [f32; 4] {
    let x = (s - NECK) / LINK + 1.0;
    if x < 0.5 {
        return bones(0, 0, 0.0, jaw);
    }
    let k = (x as usize).min(SPINE - 1);
    let t = (x - k as f32).clamp(0.0, 1.0);
    if t < 0.5 {
        bones(k, k.saturating_sub(1), 0.5 - t, jaw)
    } else {
        bones(k, (k + 1).min(SPINE - 1), t - 0.5, jaw)
    }
}

pub(crate) fn bones(a: usize, b: usize, w: f32, jaw: f32) -> [f32; 4] {
    [a as f32 / 255.0, b as f32 / 255.0, w, jaw]
}

/// The mouth runs from the tip of the snout steeply down and back: distance from it and which side
/// of it a point `(s, y)` is on (positive below).
fn from_mouth(s: f32, y: f32) -> (f32, f32) {
    let (a, b) = ([0.0, 0.014], [0.027, -0.010]);
    let d = [b[0] - a[0], b[1] - a[1]];
    let q = [s - a[0], y - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = ((q[0] * d[0] + q[1] * d[1]) / l2).clamp(0.0, 1.0);
    let off = (q[0] - t * d[0]).hypot(q[1] - t * d[1]);
    (off, (q[0] * d[1] - q[1] * d[0]) / l2.sqrt())
}

fn body(m: &mut ProcMesh) {
    const COLS: usize = 96;
    let mut rows: Vec<f32> = (1..=36)
        .map(|i| 0.054 * (i as f32 / 36.0).powf(1.5))
        .collect();
    rows.extend((1..=68).map(|i| 0.054 + 0.196 * i as f32 / 68.0));
    rows.extend((1..=60).map(|i| 0.25 + (BODY_END - 0.25) * i as f32 / 60.0));
    let mut pos = Vec::new();
    for &s in &rows {
        let (hi, lo, w) = (top(s), bottom(s), width(s));
        let (mid, half) = (0.5 * (hi + lo), 0.5 * (hi - lo));
        for c in 0..COLS {
            let u = 2.0 * c as f32 / COLS as f32 - 1.0;
            let (sin, cos) = (u * PI).sin_cos();
            // A little flatter on the sides than an ellipse
            let x = w * sin.signum() * sin.abs().powf(0.88);
            let y = mid + half * cos;
            // Pinched in at the lips, behind the gill cover and around the eye
            let (off, below) = from_mouth(s, y);
            let lips = 0.0045 * (-(off / 0.0024).powi(2)).exp()
                - 0.0016 * (-((off - 0.0058) / 0.0032).powi(2)).exp();
            let edge = 0.205 - 6.0 * (y + 0.012).powi(2);
            let back = s - edge;
            let gill = if back > 0.0 {
                0.0036 * (-back / 0.014).exp()
            } else {
                0.0036 * (back / 0.0022).exp() - 0.0012 * (back / 0.03).exp()
            } * (1.0 - smoothstep(0.022, 0.046, y));
            let r = ((s - 0.068) / 0.0295).hypot((y - 0.020) / 0.0295);
            let socket =
                -0.0022 * (-((r - 1.12) / 0.16).powi(2)).exp() * smoothstep(0.3, 0.7, sin.abs());
            let inward = lips + gill + socket;
            let d = normalize([x / w.max(1e-4), 0.7 * (y - mid) / half.max(1e-4), 0.0]);
            let p = [x - inward * d[0], y - inward * d[1], FRONT - s];
            pos.push(p);
            let jaw = if below > 0.0 {
                (1.0 - smoothstep(0.018, 0.044, s)) * smoothstep(0.0, 0.0015, below)
            } else {
                0.0
            };
            m.push_vertex(
                p,
                [0.0, 1.0, 0.0],
                [s, u],
                [PART_BODY as f32, 0.0],
                spine_bones(s, jaw),
            );
        }
    }
    let normals = grid_normals(&pos, rows.len(), COLS, true, 1.0);
    let probe = 90 * COLS + COLS / 4;
    let sign = if normals[probe][0] * pos[probe][0] < 0.0 {
        -1.0
    } else {
        1.0
    };
    for (i, n) in normals.iter().enumerate() {
        m.normals[i] = scale3(*n, sign);
    }
    grid_indices(m, 0, rows.len(), COLS, true);
    let tip = m.push_vertex(
        [0.0, 0.006, FRONT],
        [0.0, 0.0, 1.0],
        [0.0, 0.5],
        [PART_BODY as f32, 0.0],
        bones(0, 0, 0.0, 0.5),
    );
    for c in 0..COLS {
        m.push_tri_oriented(tip, c as u32, ((c + 1) % COLS) as u32);
    }
}

fn eyes(m: &mut ProcMesh) {
    for side in [1.0_f32, -1.0] {
        let mut ball = icosphere(4);
        let r = [0.0135, 0.0285, 0.0285];
        let at = [side * (width(0.068) - 0.0065), 0.020, FRONT - 0.068];
        ball.colors.fill(bones(0, 0, 0.0, 0.0));
        for i in 0..ball.vertex_count() {
            let n = ball.positions[i];
            // It looks a little forwards and up
            ball.uvs[i] = [n[2], n[1]];
            ball.uv2s[i] = [PART_EYE as f32, side * n[0]];
            ball.positions[i] = add(at, [r[0] * n[0], r[1] * n[1], r[2] * n[2]]);
            ball.normals[i] = normalize([n[0] / r[0], n[1] / r[1], n[2] / r[2]]);
        }
        m.append(&ball);
    }
}

/// A fin: `cols` lines from base to edge with `rows` steps each. `at(u, h)` gives the point, its
/// bones and the second value of `uv2s`.
pub(crate) fn fin(
    m: &mut ProcMesh,
    part: u32,
    cols: usize,
    rows: usize,
    at: impl Fn(f32, f32) -> (V3, [f32; 4], f32),
) {
    let base = m.vertex_count() as u32;
    let mut pos = Vec::new();
    for r in 0..=rows {
        for c in 0..=cols {
            let (u, h) = (c as f32 / cols as f32, r as f32 / rows as f32);
            let (p, b, extra) = at(u, h);
            pos.push(p);
            m.push_vertex(p, [1.0, 0.0, 0.0], [u, h], [part as f32, extra], b);
        }
    }
    let normals = grid_normals(&pos, rows + 1, cols + 1, false, 1.0);
    m.normals[base as usize..].copy_from_slice(&normals);
    grid_indices(m, base, rows + 1, cols + 1, false);
}

fn fins(m: &mut ProcMesh) {
    // The pennant: broad at its foot, soon a narrow ribbon
    fin(m, PART_DORSAL1, 8, 42, |u, h| {
        let lead = pennant(h);
        let chord = lerp(0.092, 0.036, smoothstep(0.0, 0.28, h)) * (1.0 - h.powf(1.6)).max(0.02);
        let lean = lerp(PENNANT_LEAN[0], PENNANT_LEAN[1], h);
        // At the foot along the back, higher up square to the leading edge
        let square = [0.0, -lean.sin(), -lean.cos()];
        let back = normalize(lerp3([0.0, -0.02, -1.0], square, smoothstep(0.0, 0.35, h)));
        let x = h * PENNANT as f32;
        let k = (x as usize).min(PENNANT - 1);
        let t = x - k as f32;
        let (other, w) = if t < 0.5 {
            (k.saturating_sub(1), 0.5 - t)
        } else {
            ((k + 1).min(PENNANT - 1), t - 0.5)
        };
        let b = bones(PENNANT_BONES + k, PENNANT_BONES + other, w, 0.0);
        (add(lead, scale3(back, chord * u)), b, 0.0)
    });
    // Its low hind part, down to the second dorsal
    fin(m, PART_DORSAL1, 14, 5, |u, h| {
        let s = lerp(PENNANT_AT + 0.045, 0.452, u);
        let high = lerp(0.052, 0.022, u.powf(0.7));
        let p = [0.0, top(s) - 0.004 + h * high, FRONT - s - 0.55 * h * high];
        (p, spine_bones(s, 0.0), 1.0)
    });
    // Second dorsal and anal: low in front, highest and drawn out behind
    for (part, from, sign) in [(PART_DORSAL2, 0.446, 1.0), (PART_ANAL, 0.475, -1.0)] {
        fin(m, part, 92, 8, |u, h| {
            let s = lerp(from, 0.825, u);
            let high = lerp(0.046, 0.078, smoothstep(0.0, 0.85, u))
                * (1.0 - 0.42 * u.powi(7))
                * lerp(0.22, 1.0, smoothstep(-0.03, 0.15, u));
            let foot = if sign > 0.0 {
                top(s) - 0.004
            } else {
                bottom(s) + 0.004
            };
            let lean = lerp(0.55, 1.02, u);
            let long = h * high / 0.80;
            let p = [
                0.0,
                foot + sign * long * lean.cos() * 1.15,
                FRONT - s - long * lean.sin(),
            ];
            (p, spine_bones(s, 0.0), high)
        });
    }
    // Rounded tail
    fin(m, PART_CAUDAL, 68, 18, |u, h| {
        let v = 1.0 - 2.0 * u;
        let s0 = 0.800;
        let foot = if v > 0.0 {
            v * top(s0)
        } else {
            -v * bottom(s0)
        };
        let turn = 0.60 * v;
        let long = 0.200 * (1.0 - 0.20 * v.abs().powi(3));
        let s = s0 + h * long * turn.cos();
        let p = [
            0.0,
            foot * 0.96 + long * turn.sin() * (0.35 * (PI * 0.5 * h).sin() + 0.65 * h),
            FRONT - s,
        ];
        (p, spine_bones(s, 0.0), v)
    });
    for right in [true, false] {
        let side = if right { 1.0 } else { -1.0 };
        let half = if right { 0 } else { 2 };
        let paired = |first: usize, h: f32| {
            let w = 0.5 - 0.5 * smoothstep(0.0, 0.30, (h - 0.45).abs());
            let (a, b) = if h < 0.45 { (0, 1) } else { (1, 0) };
            bones(first + half + a, first + half + b, w, 0.0)
        };
        let root = pectoral_joints(right)[0];
        fin(m, PART_PECTORAL, 40, 14, |u, h| {
            let v = 1.0 - 2.0 * u;
            let turn = 0.72 * v - 0.06;
            let long = 0.155 * (1.0 - 0.20 * v * v - 0.10 * v);
            let out = 0.42 * h - 0.10 * h * h;
            let p = add(
                root,
                [
                    side * long * out,
                    0.017 * v + h * long * turn.sin(),
                    -h * long * turn.cos(),
                ],
            );
            (p, paired(PECTORAL_BONES, h), side)
        });
        let root = pelvic_joints(right)[0];
        fin(m, PART_PELVIC, 12, 20, |u, h| {
            // One spine and five rays, the inner ones the longest
            let long = 0.165 * (0.62 + 0.38 * smoothstep(0.0, 0.75, u)) * (1.0 - 0.10 * u.powi(6));
            let along = normalize([side * 0.14, -0.72, -0.70]);
            let across = normalize([side * 0.35, 0.55, -0.62]);
            let wide = (0.013 + 0.030 * (PI * h.powf(0.8)).sin()) * (u - 0.5);
            let p = add(root, add(scale3(along, h * long), scale3(across, wide)));
            (p, paired(PELVIC_BONES, h), side)
        });
    }
}

pub fn fish_mesh() -> ProcMesh {
    let mut m = ProcMesh::default();
    body(&mut m);
    eyes(&mut m);
    m
}

/// The fins, which let light through: drawn after the body.
pub fn fish_fins() -> ProcMesh {
    let mut m = ProcMesh::default();
    fins(&mut m);
    // A sheet must not lie exactly on the line between its two sides
    debug_assert!(m.validate().is_ok());
    m
}

/// Whichever way a point on the flank faces, in the frame of the fish: a place to hold on to, `s`
/// from the snout, on its right side (+1) or left (-1).
pub fn flank(s: f32, side: f32) -> (V3, V3) {
    let at = |s: f32, y: f32| {
        let (hi, lo) = (top(s), bottom(s));
        let (mid, half) = (0.5 * (hi + lo), 0.5 * (hi - lo));
        let c = ((y - mid) / half).clamp(-1.0, 1.0);
        [
            side * width(s) * (1.0 - c * c).sqrt().powf(0.88),
            y,
            FRONT - s,
        ]
    };
    let y = 0.022;
    let along = sub(at(s + 0.01, y), at(s - 0.01, y));
    let up = sub(at(s, y + 0.01), at(s, y - 0.01));
    let n = normalize(cross(up, along));
    let n = if n[0] * side < 0.0 {
        scale3(n, -1.0)
    } else {
        n
    };
    (at(s, y), n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proc_mesh::length;

    #[test]
    fn fish_mesh_is_sound() {
        for m in [fish_mesh(), fish_fins()] {
            m.validate().unwrap();
            assert!(m.vertex_count() < 30_000, "{}", m.vertex_count());
            for c in &m.colors {
                let bone = |v: f32| (v * 255.0).round() as usize;
                assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
                assert!((0.0..=0.5).contains(&c[2]), "{c:?}");
            }
        }
        let (lo, hi) = fish_mesh().bounds();
        assert!((hi[2] - FRONT).abs() < 0.01 && lo[2] > FRONT - 0.86);
        // The pennant stands about half a body length tall, the tail ends the animal
        let (lo, hi) = fish_fins().bounds();
        assert!((lo[2] - (FRONT - 1.0)).abs() < 0.015, "{}", FRONT - lo[2]);
        assert!((0.33..0.50).contains(&hi[1]), "{}", hi[1]);
    }

    #[test]
    fn skin_faces_outwards() {
        let m = fish_mesh();
        for i in 0..m.vertex_count() {
            let s = m.uvs[i][0];
            if m.uv2s[i][0] == PART_BODY as f32 && (0.23..0.8).contains(&s) {
                let (p, n) = (m.positions[i], m.normals[i]);
                assert!(n[0] * p[0] + n[1] * p[1] > 0.0, "{p:?} {n:?}");
            }
        }
    }

    #[test]
    fn flanks_lie_on_the_skin() {
        for s in [0.25, 0.35, 0.5] {
            for side in [-1.0, 1.0] {
                let (p, n) = flank(s, side);
                assert!(body_distance(p).abs() < 0.006, "{}", body_distance(p));
                assert!(n[0] * side > 0.8 && (length(n) - 1.0).abs() < 1e-3);
                assert!(body_distance(add(p, scale3(n, 0.05))) > 0.03);
            }
        }
    }
}
