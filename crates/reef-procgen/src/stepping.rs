//! Walking on many legs: feet that stay where they are until the body has moved on, and legs of three pieces
//! that reach from the body to them.

use crate::proc_mesh::{
    add, cross, dot, length, lerp3, mat_mul, mat_vec, normalize, scale3, smoothstep, sub,
};
use crate::rigid::{transpose, Bone, M3};
use std::f32::consts::PI;

type V3 = [f32; 3];

// Lengths are in body lengths and speeds in body lengths per second, unless noted. All by eye.

/// A foot stands at most this far above or below the ground under the body.
pub(crate) const FOOT_HIGH: f32 = 0.12;
/// Step to feel the slope of the ground (m).
const SLOPE_M: f32 = 0.0015;

/// How an animal steps.
pub(crate) struct Gait {
    /// How long a foot is in the air (s), and how high.
    pub step_s: f32,
    pub high: f32,
    /// It steps when it is this far from its place, sooner when it walks, and beyond the most whatever its
    /// neighbours do.
    pub off_walking: f32,
    pub off: f32,
    pub off_most: f32,
    /// It sets down ahead of its place by this much, less below this speed.
    pub ahead: f32,
    pub ahead_from: f32,
    /// A hold is good within this reach of the body.
    pub reaches: f32,
}

/// What an animal stands on: the distance (m) to the nearest solid thing, the point under its body and the
/// direction away from the ground there.
pub(crate) struct Footing<'a> {
    pub ground: &'a dyn Fn(V3) -> f32,
    pub body: V3,
    pub up: V3,
    /// Length of the body (m).
    pub len: f32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Foot {
    pub at: V3,
    pub from: V3,
    pub to: V3,
    /// Part of the step done; 1 = standing.
    pub step: f32,
}

impl Foot {
    /// Standing at `at`.
    pub fn planted(at: V3) -> Self {
        Self {
            at,
            from: at,
            to: at,
            step: 1.0,
        }
    }
}

impl Footing<'_> {
    /// Something to stand on near `p`, at most `reaches` from the body.
    fn find(&self, p: V3, reaches: f32) -> V3 {
        /// This near is touching the ground, this far down it feels for it at most, and the longest move up and
        /// down.
        const TOUCHES: f32 = 0.006;
        const FEELS_DOWN: f32 = 0.27;
        const FEELS_BACK: f32 = 0.05;
        const FEELS_ON: f32 = 0.08;
        /// Over an edge it tries these shares of the way from the body to its place, each time going most of the
        /// distance to the nearest side.
        const CLASPS_AT: [f32; 3] = [1.0, 0.7, 0.45];
        const GOES: f32 = 0.9;
        /// This near to touching is a hold.
        const NEARLY: f32 = 0.02;
        let Footing {
            ground,
            body,
            up,
            len,
        } = *self;
        // Feel downwards for something to stand on
        let mut found = false;
        let mut q = add(p, scale3(up, FOOT_HIGH * len));
        let mut gone = 0.0;
        for _ in 0..10 {
            let gap = ground(q);
            found = gap.abs() < TOUCHES * len;
            if found || gone > FEELS_DOWN * len {
                break;
            }
            let go = gap.clamp(-FEELS_BACK * len, FEELS_ON * len);
            q = sub(q, scale3(up, go));
            gone += go;
        }
        if found {
            return q;
        }
        // Over an edge: clasp the nearest side of what the body stands on
        for near in CLASPS_AT {
            let mut q = lerp3(body, p, near);
            for _ in 0..8 {
                let gap = ground(q);
                if gap.abs() < TOUCHES * len {
                    break;
                }
                let slope: V3 = std::array::from_fn(|a| {
                    let mut b = q;
                    b[a] += SLOPE_M;
                    ground(b) - gap
                });
                q = sub(q, scale3(normalize(slope), GOES * gap));
            }
            if length(sub(q, body)) < reaches * len && ground(q).abs() < NEARLY * len {
                return q;
            }
        }
        q
    }
}

impl Gait {
    /// Move `feet` on by `dt` seconds, or leave them if that is none. Each has a place under the body in `homes`,
    /// which moves at `velocity` (m/s). Feet come in pairs, right and left, from the front to the back.
    /// `fresh`: put them all down anew.
    pub fn walk<const N: usize>(
        &self,
        feet: &mut [Foot; N],
        homes: [V3; N],
        velocity: V3,
        on: &Footing,
        dt: Option<f32>,
        fresh: bool,
    ) {
        /// Speed from which it counts as walking, and the most of the way ahead (s) that it reaches out.
        const WALKS: f32 = 0.03;
        const AHEAD_S: f32 = 0.25;
        let (up, len) = (on.up, on.len);
        let pace = length(velocity) / len;
        let lead = scale3(
            velocity,
            (self.ahead / pace.max(self.ahead_from)).min(AHEAD_S),
        );
        for (i, home) in homes.into_iter().enumerate() {
            if fresh {
                feet[i] = Foot::planted(on.find(home, self.reaches));
                continue;
            }
            let Some(dt) = dt else {
                continue;
            };
            let foot = feet[i];
            if foot.step < 1.0 {
                let step = (foot.step + dt / self.step_s).min(1.0);
                let s = smoothstep(0.0, 1.0, step);
                let high = self.high * len * (PI * step).sin();
                feet[i].step = step;
                feet[i].at = add(lerp3(foot.from, foot.to, s), scale3(up, high));
                continue;
            }
            let off = sub(home, foot.at);
            let off = length(sub(off, scale3(up, dot(off, up)))) / len;
            // Neighbours wait for each other: the one across, and those before and behind
            let up_now = |k: usize| feet[k].step < 1.0;
            let wait = up_now(i ^ 1) || (i >= 2 && up_now(i - 2)) || (i + 2 < N && up_now(i + 2));
            let limit = if pace > WALKS {
                self.off_walking
            } else {
                self.off
            };
            if (off > limit && !wait) || off > self.off_most {
                feet[i].from = foot.at;
                feet[i].to = on.find(add(home, lead), self.reaches);
                feet[i].step = 0.0;
            }
        }
    }
}

/// Columns: `dir`, and `side` made square to it.
pub(crate) fn basis(dir: V3, side: V3) -> M3 {
    let d = normalize(dir);
    let s = normalize(sub(side, scale3(d, dot(side, d))));
    transpose([d, s, cross(d, s)])
}

/// Bones of walking leg `i`, from its base on the body to a foot on the ground.
pub(crate) fn plant_leg(body: &Bone, joints: [V3; 4], foot: V3, up: V3, len: f32) -> [Bone; 3] {
    /// How far out the last segment leans, and the knee, against upright.
    const SLANT: f32 = 0.33;
    const KNEE_OUT: f32 = 0.35;
    /// The leg is never quite straight (share of the length of its first two segments).
    const STRAIGHT: f32 = 0.985;
    let rest = joints.map(|p| scale3(p, len));
    let seg = |k: usize| length(sub(rest[k + 1], rest[k]));
    let (a, b, c) = (seg(0), seg(1), seg(2));
    let base = add(mat_vec(body.turn, rest[0]), body.shift);
    let out = normalize(sub(foot, add(base, scale3(up, dot(sub(foot, base), up)))));
    // The last segment comes down steeply, less so when the foot is far out
    let mut down = normalize(add(scale3(up, -1.0), scale3(out, SLANT)));
    let reach = STRAIGHT * (a + b);
    for _ in 0..6 {
        let wrist = sub(foot, scale3(down, c));
        if length(sub(wrist, base)) <= reach {
            break;
        }
        down = normalize(lerp3(down, normalize(sub(foot, base)), 0.35));
    }
    let mut wrist = sub(foot, scale3(down, c));
    let to = sub(wrist, base);
    let d = length(to).clamp(1.02 * (a - b).abs(), reach);
    let dir = normalize(to);
    wrist = add(base, scale3(dir, d));
    // The knee stands up and out
    let x = (a * a - b * b + d * d) / (2.0 * d);
    let h = (a * a - x * x).max(0.0).sqrt();
    let pole = add(up, scale3(out, KNEE_OUT));
    let pole = normalize(sub(pole, scale3(dir, dot(pole, dir))));
    let knee = add(base, add(scale3(dir, x), scale3(pole, h)));
    let now = [base, knee, wrist, foot];

    let plane = |p: &[V3; 4]| cross(sub(p[1], p[0]), sub(p[2], p[0]));
    let (n0, n1) = (plane(&rest), cross(pole, dir));
    // Same hand at rest and now
    let out0 = [rest[3][0] - rest[0][0], 0.0, rest[3][2] - rest[0][2]];
    let up_out = cross([0.0, 1.0, 0.0], out0);
    let n0 = if dot(n0, up_out) < 0.0 {
        scale3(n0, -1.0)
    } else {
        n0
    };
    std::array::from_fn(|k| {
        let was = basis(sub(rest[k + 1], rest[k]), n0);
        let is = basis(sub(now[k + 1], now[k]), n1);
        let turn = mat_mul(is, transpose(was));
        Bone {
            turn,
            shift: sub(now[k], mat_vec(turn, rest[k])),
        }
    })
}

/// How quickly a drawn animal follows what it is told (1/s), by eye: its speed, and the slope of the ground.
const FOLLOWS_VELOCITY: f32 = 10.0;
const FOLLOWS_UP: f32 = 5.0;
/// It starts anew after a jump of so many body lengths.
const JUMPS: f32 = 0.8;

/// Where an animal that keeps to the ground is told to be.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// Point on the ground under it, the normal there and where it heads.
    pub pos: V3,
    pub normal: V3,
    pub heading: V3,
    pub length_m: f32,
}

/// How an animal gets about: its own clock, what is up for it, and how fast it goes (m/s).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gone {
    known: bool,
    pub time: f32,
    pub up: V3,
    pub velocity: V3,
    last: V3,
}

impl Gone {
    /// `seed` keeps animals from moving in step.
    pub fn new(seed: u32) -> Self {
        Self {
            known: false,
            time: crate::rigid::own_time(seed),
            up: [0.0, 1.0, 0.0],
            velocity: [0.0; 3],
            last: [0.0; 3],
        }
    }

    /// Follow to `to` in `dt` seconds. Returns whether it starts anew there.
    pub fn follow(&mut self, to: &Place, dt: f32) -> bool {
        let fresh = !self.known || length(sub(to.pos, self.last)) > JUMPS * to.length_m;
        self.known = true;
        self.time += dt;
        if fresh {
            self.up = to.normal;
            self.velocity = [0.0; 3];
        } else if dt > 0.0 {
            let v = scale3(sub(to.pos, self.last), 1.0 / dt);
            self.velocity = lerp3(self.velocity, v, eased(FOLLOWS_VELOCITY, dt));
            self.up = normalize(lerp3(self.up, to.normal, eased(FOLLOWS_UP, dt)));
        }
        self.last = to.pos;
        fresh
    }

    /// Frame on the ground, turned to `heading`: columns right, up, ahead.
    pub fn stand(&self, heading: V3) -> M3 {
        let up = self.up;
        let ahead = normalize(sub(heading, scale3(up, dot(heading, up))));
        transpose([cross(up, ahead), up, ahead])
    }
}

/// Turn the `links` of an arm along its `points` (m), one more than there are links. At rest it lies straight along
/// `rest`, from so far from the middle on, in links of such a length: `lies`, in body lengths of `len` m.
pub(crate) fn hang(links: &mut [Bone], points: &[V3], rest: V3, lies: [f32; 2], up: V3, len: f32) {
    let was = basis(rest, [0.0, 1.0, 0.0]);
    let mut over = up;
    for (k, link) in links.iter_mut().enumerate() {
        let (a, b) = (points[k], points[k + 1]);
        let along = normalize(sub(b, a));
        let flat = sub(over, scale3(along, dot(over, along)));
        if length(flat) > 1e-3 {
            over = normalize(flat);
        }
        let turn = mat_mul(basis(along, over), transpose(was));
        let root = scale3(rest, (lies[0] + lies[1] * k as f32) * len);
        *link = Bone {
            turn,
            shift: sub(a, mat_vec(turn, root)),
        };
    }
}

/// Share of the way that something gone after at `rate` (1/s) comes in `dt` seconds.
pub(crate) fn eased(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}
