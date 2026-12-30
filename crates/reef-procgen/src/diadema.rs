//! Render mesh of a long-spined urchin (*Diadema setosum*), and the way its spines point: a small black ball under
//! needles two to four times as long as it is wide, with a bubble on top whose rim is orange, five white spots
//! and rows of blue dots.
//!
//! The test is 1 across and the mouth side rests at `y = 0`. Channels:
//! - `uv2s`: `(part, place along the organ 0..1)`, `part` = one of `PART_*`.
//! - `uvs`: on a spine `(angle around it, its radius)`; on the test `(ray 0..5, angle from the top)`; else the
//!   random number of the organ.
//! - `colors`: on a spine, its number (low byte, high byte), its random number and 1. All other spines are drawn
//!   as part of the mesh: `vertex` of `diadema.gdshader` stretches them along the way that [`Spines`] tells.

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{
    add, cross, dot, grid_indices, icosphere, length, lerp, normalize, scale3, smoothstep, sub,
    ProcMesh,
};
use crate::rigid::own_time;
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];

pub const PART_TEST: u32 = 0;
/// The long spines, and the thin short ones between them.
pub const PART_SPINE: u32 = 1;
pub const PART_BRISTLE: u32 = 2;
pub const PART_FOOT: u32 = 3;
/// The bubble on top through which it empties its gut.
pub const PART_BUBBLE: u32 = 4;

// All measures are relative to the test and by eye, after photos, unless noted.

/// Height of the test's middle, and how far it reaches above and below that.
const WAIST: f32 = 0.26;
const DOME: f32 = 0.27;
const UNDERSIDE: f32 = 0.20;
/// Rows of long spines from the top to the rim of the mouth (angle from the top, rad), and how many stand in the
/// widest one.
const ROWS: usize = 11;
const FROM: f32 = 0.38;
const TO: f32 = 2.45;
const WIDEST: f32 = 29.0;
/// Radius of a long spine at its root.
const SPINE_R: f32 = 0.0125;
/// Its length in a grown animal: on top, around the waist and under the test; and how much they differ.
const LONG: [f32; 3] = [2.3, 2.5, 0.75];
const DIFFERS: [f32; 2] = [0.62, 1.08];
/// Short spines: how many, and their length and radius.
const BRISTLES: usize = 420;
const BRISTLE: [f32; 2] = [0.10, 0.34];
const BRISTLE_R: f32 = 0.0045;
/// Tube feet: how many, their length and radius.
const FEET: usize = 110;
const FOOT: [f32; 2] = [0.18, 0.42];
const FOOT_R: f32 = 0.0055;
/// The bubble: its radius and how far its middle stands over the top.
const BUBBLE_R: f32 = 0.095;
const BUBBLE_UP: f32 = 0.055;

/// Point and outward normal of the test at angle `phi` from the top and azimuth `az`.
fn test_at(phi: f32, az: f32) -> (V3, V3) {
    let (s, c) = phi.sin_cos();
    let high = if c > 0.0 { DOME } else { UNDERSIDE };
    let p = [0.5 * s * az.cos(), WAIST + high * c, 0.5 * s * az.sin()];
    let n = normalize([s * az.cos() / 0.5, c / high, s * az.sin() / 0.5]);
    (p, n)
}

/// A long spine at rest.
#[derive(Clone, Copy, Debug)]
pub struct Spine {
    pub root: V3,
    pub way: V3,
    /// In a grown animal.
    pub len: f32,
    /// Its own random number.
    pub own: f32,
}

/// All long spines, the same for every animal.
pub fn spines() -> Vec<Spine> {
    let mut rng = SplitMix64::new(0x0d1a_de3a);
    let mut out = Vec::new();
    for row in 0..ROWS {
        let phi = lerp(FROM, TO, row as f32 / (ROWS - 1) as f32);
        let n = ((WIDEST * phi.sin()).round() as usize).max(5);
        for k in 0..n {
            let az = TAU * (k as f32 + 0.5 * (row % 2) as f32 + rng.range(-0.2, 0.2)) / n as f32;
            let (root, normal) = test_at(phi + rng.range(-0.06, 0.06), az);
            let mut lean = || rng.range(-0.16, 0.16);
            let way = normalize(add(normal, [lean(), lean(), lean()]));
            let up = way[1];
            let long = if up > 0.0 {
                lerp(LONG[1], LONG[0], up)
            } else {
                lerp(LONG[1], LONG[2], smoothstep(0.0, 0.55, -up))
            };
            out.push(Spine {
                root,
                way,
                len: long * rng.range(DIFFERS[0], DIFFERS[1]),
                own: rng.next_f32(),
            });
        }
    }
    out
}

/// Length of the spines relative to those of a grown one, at this test diameter: young ones have the longest,
/// 4.5 times the test at 9.5 mm (Aminur Rahman et al. 2015, see `docs/sources/urchin-and-cucumber.md`).
pub fn spine_scale(diameter_m: f32) -> f32 {
    const YOUNG: f32 = 1.8;
    const OVER_M: [f32; 2] = [0.010, 0.050];
    lerp(YOUNG, 1.0, smoothstep(OVER_M[0], OVER_M[1], diameter_m))
}

pub fn diadema_mesh() -> ProcMesh {
    const TEST_ROWS: usize = 28;
    const COLS: usize = 60;
    let mut rng = SplitMix64::new(7);
    let mut m = ProcMesh::default();
    for i in 0..TEST_ROWS {
        let phi = PI * i as f32 / (TEST_ROWS - 1) as f32;
        for k in 0..COLS {
            let around = k as f32 / COLS as f32;
            let (p, n) = test_at(phi, TAU * around);
            m.push_vertex(p, n, [5.0 * around, phi], [0.0, 0.0], [0.0; 4]);
        }
    }
    grid_indices(&mut m, 0, TEST_ROWS, COLS, true);

    // The shader builds a long spine around the way it points: only its place in it is told here
    for (id, s) in spines().iter().enumerate() {
        const SIDES: usize = 5;
        /// Place along the spine, and its radius there.
        const SHAPE: [[f32; 2]; 5] = [
            [0.0, 1.5],
            [0.02, 1.0],
            [0.45, 0.80],
            [0.85, 0.48],
            [1.0, 0.10],
        ];
        let start = m.vertex_count() as u32;
        for [t, thick] in SHAPE {
            for k in 0..SIDES {
                m.push_vertex(
                    s.root,
                    s.way,
                    [TAU * k as f32 / SIDES as f32, thick * SPINE_R],
                    [PART_SPINE as f32, t],
                    [
                        (id % 256) as f32 / 255.0,
                        (id / 256) as f32 / 255.0,
                        s.own,
                        1.0,
                    ],
                );
            }
        }
        grid_indices(&mut m, start, SHAPE.len(), SIDES, true);
    }

    // Even over the ball: the height is spread evenly
    let mut thin = |count: usize, part: u32, len: [f32; 2], r: f32, tip: f32, lean: f32| {
        for _ in 0..count {
            let phi = rng.range(-0.75, 0.97).acos();
            let (root, normal) = test_at(phi, rng.range(0.0, TAU));
            let mut off = || rng.range(-lean, lean);
            let way = normalize(add(normal, [off(), off(), off()]));
            let mut long = rng.range(len[0], len[1]);
            if way[1] < -0.05 {
                long = long.min((root[1] - 0.01) / -way[1]);
            }
            let id = rng.next_f32();
            let a = normalize(cross(way, [0.36, 0.80, 0.48]));
            let b = cross(way, a);
            let start = m.vertex_count() as u32;
            for (t, thick) in [(0.0, 1.3), (0.5, 0.9), (0.94, tip), (1.0, tip * 0.7)] {
                for k in 0..4 {
                    let (sin, cos) = (0.5 * PI * k as f32).sin_cos();
                    let out = add(scale3(a, cos), scale3(b, sin));
                    let at = add(add(root, scale3(way, t * long)), scale3(out, r * thick));
                    m.push_vertex(at, out, [id, 0.0], [part as f32, t], [0.0; 4]);
                }
            }
            grid_indices(&mut m, start, 4, 4, true);
        }
    };
    thin(BRISTLES, PART_BRISTLE, BRISTLE, BRISTLE_R, 0.3, 0.45);
    thin(FEET, PART_FOOT, FOOT, FOOT_R, 1.4, 0.70);

    let mut bubble = icosphere(3);
    for (n, u2) in bubble.normals.iter().zip(&mut bubble.uv2s) {
        // Angle from its opening on top
        *u2 = [PART_BUBBLE as f32, n[1].clamp(-1.0, 1.0).acos() / PI];
    }
    let still = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    bubble.transform(still, BUBBLE_R, [0.0, WAIST + DOME + BUBBLE_UP, 0.0]);
    m.append(&bubble);
    m
}

/// Where an urchin stands: columns right, up and ahead of `turn` turn it into the world.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub pos: V3,
    pub turn: [V3; 3],
    pub diameter_m: f32,
}

impl Stand {
    fn to_world(self, p: V3) -> V3 {
        let [a, b, c] = self.turn;
        std::array::from_fn(|k| a[k] * p[0] + b[k] * p[1] + c[k] * p[2])
    }

    fn to_body(self, p: V3) -> V3 {
        self.turn.map(|axis| dot(axis, p))
    }
}

/// Turns the long spines: each stirs on its joint and leans aside from what is in its way.
pub struct Spines {
    rest: Vec<Spine>,
    /// Way it points (body frame) and share of its length that has room.
    now: Vec<(V3, f32)>,
    time: f32,
    fresh: bool,
}

impl Spines {
    pub fn new(seed: u32) -> Self {
        let rest = spines();
        Self {
            now: rest.iter().map(|s| (s.way, 1.0)).collect(),
            rest,
            time: own_time(seed),
            fresh: true,
        }
    }

    /// Move on by `dt` seconds; returns the way of each (body frame) and its length, in test diameters. `room` is the
    /// distance (m) to the nearest solid thing.
    pub fn advance(&mut self, at: &Stand, room: &dyn Fn(V3) -> f32, dt: f32) -> Vec<[f32; 4]> {
        /// How far they stir (rad), and how quickly they give way (1/s).
        const STIRS: f32 = 0.055;
        const GIVES: f32 = 5.0;
        /// Places along a spine that need room, and how much (m). They look for it this many times.
        const FEELS: [f32; 5] = [1.0, 0.8, 0.6, 0.4, 0.2];
        const GAP_M: f32 = 0.0012;
        const TRIES: usize = 5;
        /// Step to feel the slope (m), and the shortest that a spine is drawn.
        const SLOPE_M: f32 = 0.0015;
        const SHORTEST: f32 = 0.06;
        /// Room between a spine and the drawn surface of things, which has finer bumps, and the shortest step along it
        /// (m).
        const SKIN_M: f32 = 0.0010;
        const LEAST_STEP_M: f32 = 0.0005;
        self.time += dt;
        let t = self.time;
        let d = at.diameter_m;
        let scale = spine_scale(d);
        let ease = if self.fresh {
            1.0
        } else {
            1.0 - (-GIVES * dt).exp()
        };
        self.fresh = false;
        let rows = self.rest.iter().zip(&mut self.now);
        rows.map(|(s, now)| {
            let phase = TAU * s.own;
            let stir = |k: f32, p: f32| (t * (0.35 + 0.5 * s.own) * k + p * phase).sin();
            let way = normalize(add(
                s.way,
                [
                    STIRS * stir(1.0, 1.0),
                    STIRS * stir(0.8, 3.0),
                    STIRS * stir(1.3, 7.0),
                ],
            ));
            let len = s.len * scale * d;
            let root = add(at.pos, scale3(at.to_world(s.root), d));
            let mut way = at.to_world(way);
            for _ in 0..TRIES {
                let mut free = true;
                for share in FEELS {
                    let q = add(root, scale3(way, share * len));
                    let gap = room(q);
                    if gap >= GAP_M {
                        continue;
                    }
                    free = false;
                    let slope: V3 = std::array::from_fn(|a| {
                        let mut b = q;
                        b[a] += SLOPE_M;
                        room(b) - gap
                    });
                    if length(slope) < 1e-9 {
                        continue;
                    }
                    let to = add(q, scale3(normalize(slope), 1.3 * (GAP_M - gap)));
                    way = normalize(sub(to, root));
                }
                if free {
                    break;
                }
            }
            let aim = at.to_body(way);
            now.0 = normalize(add(scale3(now.0, 1.0 - ease), scale3(aim, ease)));
            // Where there is no way round, only as much shows as has room, felt all along the way it points now
            let way = at.to_world(now.0);
            let mut has = SHORTEST * len;
            while has < len {
                let gap = room(add(root, scale3(way, has))) - SKIN_M;
                if gap < 0.0 {
                    break;
                }
                has += gap.max(LEAST_STEP_M);
            }
            let has = (has / len).min(1.0);
            now.1 = has.min(lerp(now.1, has, ease));
            [now.0[0], now.0[1], now.0[2], s.len * scale * now.1]
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_sound_ball_of_needles() {
        let m = diadema_mesh();
        m.validate().unwrap();
        assert!(m.vertex_count() < 25_000, "{}", m.vertex_count());
        // `diadema.gdshader` holds this many
        let n = spines().len();
        assert!((200..=256).contains(&n), "{n} spines");
    }

    /// On the sand before a pane, no spine sticks through either.
    #[test]
    fn spines_give_way_to_what_is_near() {
        let stand = Stand {
            pos: [0.0, 0.0, 0.02],
            turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            diameter_m: 0.03,
        };
        let room = |p: V3| p[1].min(p[2]);
        let mut spines = Spines::new(3);
        for f in 0..120 {
            for (now, rest) in spines
                .advance(&stand, &room, 1.0 / 60.0)
                .iter()
                .zip(super::spines())
            {
                let tip = add(rest.root, scale3([now[0], now[1], now[2]], now[3]));
                let tip = add(stand.pos, scale3(tip, stand.diameter_m));
                assert!(room(tip) > -0.001, "{tip:?} at {f}");
            }
        }
    }

    /// Not even a thin branch among the spines is run through, also while the urchin walks by.
    #[test]
    fn spines_pass_a_branch_by() {
        const BRANCH_R: f32 = 0.002;
        let rod = |p: V3| (p[0] - 0.04).hypot(p[2] - 0.01) - BRANCH_R;
        let room = |p: V3| p[1].min(rod(p));
        let mut spines = Spines::new(3);
        let mut long = 0.0;
        for f in 0..240 {
            let stand = Stand {
                pos: [0.0, 0.003, 0.0001 * f as f32],
                turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                diameter_m: 0.03,
            };
            let now = spines.advance(&stand, &room, 1.0 / 60.0);
            long = now.iter().map(|n| n[3]).sum::<f32>() / now.len() as f32;
            for (n, rest) in now.iter().zip(super::spines()) {
                for k in 0..200 {
                    let along = scale3([n[0], n[1], n[2]], n[3] * k as f32 / 200.0);
                    let q = scale3(add(rest.root, along), stand.diameter_m);
                    assert!(rod(add(stand.pos, q)) > 0.0, "through it at {f}");
                }
            }
        }
        // And they are not just cut short
        let rest = super::spines();
        let full = rest.iter().map(|s| s.len).sum::<f32>() / rest.len() as f32 * spine_scale(0.03);
        assert!(long > 0.75 * full, "{long} of {full}");
    }
}
