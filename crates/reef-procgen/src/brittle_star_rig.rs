//! Moves the mesh of [`crate::brittle_star`]. The disk is carried off the ground and never turns: the animal goes
//! where it wants with whichever arm points there in front, and the arms on either side of that one row, back
//! along the ground and forward through the water, while the others trail (Astley 2012, *Ophiocoma echinata*).
//! The arms lie along whatever they meet.

use crate::brittle_star::{arm_dir, arm_radii, ARMS, ARM_FROM, BONES, LINK, LINKS};
use crate::proc_mesh::{
    add, cross, dot, length, lerp, lerp3, mat_mul, mat_vec, normalize, scale3, smoothstep, sub,
    uphill,
};
use crate::rigid::{transpose, Bone};
use crate::stepping::{basis, eased, Gone, Place};
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];

// Lengths are in widths of the disk, angles in rad. Sizes and rates are by eye, unless noted.

/// Height of the middle of the disk over the ground, walking and at rest.
const STAND: [f32; 2] = [0.26, 0.19];
/// It goes on by this in one stroke of the rowing arms and their way back.
const STRIDE: f32 = 1.3;
/// The rowing arms swing by this to either side, and lift so high on their way forward.
const SWING: f32 = 0.42;
const LIFTS: f32 = 0.45;
/// It counts as walking from this speed (widths of the disk a second).
const WALKS: f32 = 0.08;
/// Another arm leads once it points this much better (cosine).
const BETTER: f32 = 0.12;
/// How quickly arms take up a new part, and the points along them come to their places (1/s).
const CHANGES: f32 = 2.5;
const EASES: f32 = 7.0;
/// Waves along an arm that lies still: how much it winds, waves along its length, and how fast they creep (rad/s).
const WINDS: f32 = 0.55;
const WAVES: f32 = 0.85;
const CREEPS: f32 = 0.10;
/// An arm that fishes in the water stands up by this at its end.
const FISHES: f32 = 1.6;
/// It fishes in rounds of so many seconds, for this share of each, every arm this much later than the one before.
const FISHES_EVERY_S: f32 = 20.0;
const FISHES_FOR: f32 = 0.4;
const FISHES_LATER: f32 = 0.37;
/// The points of an arm lie so many radii off the ground.
const CLEAR: f32 = 1.05;

/// What the brittle star is doing.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub place: Place,
    /// Out for food, rather than tucked away.
    pub about: bool,
}

/// The part an arm plays, each 0..1.
#[derive(Clone, Copy, Default)]
struct Part {
    /// Rows to the right (+) or left (-) of the leading arm.
    rows: f32,
    leads: f32,
    fishes: f32,
}

pub struct Rig {
    gone: Gone,
    /// Where arm 0 points.
    front: V3,
    leader: usize,
    stroke: f32,
    parts: [Part; ARMS],
    /// Points along each arm, from the disk outwards.
    arms: [[V3; LINKS + 1]; ARMS],
    high: f32,
}

impl Rig {
    pub fn new(seed: u32) -> Self {
        let gone = Gone::new(seed);
        let a = gone.time;
        Self {
            gone,
            front: [a.sin(), 0.0, a.cos()],
            leader: 0,
            stroke: 0.0,
            parts: [Part::default(); ARMS],
            arms: [[[0.0; 3]; LINKS + 1]; ARMS],
            high: STAND[1],
        }
    }

    /// Points along the arms, from the disk outwards.
    pub fn arms(&self) -> &[[V3; LINKS + 1]; ARMS] {
        &self.arms
    }

    /// Move on by `dt` seconds and return a quaternion and a shift per bone. `ground` is the distance (m) to the
    /// nearest solid thing.
    pub fn advance(&mut self, d: &Drive, ground: &dyn Fn(V3) -> f32, dt: f32) -> [[f32; 8]; BONES] {
        let Place {
            pos,
            heading,
            length_m: len,
            ..
        } = d.place;
        let fresh = self.gone.follow(&d.place, dt);
        let (t, up) = (self.gone.time, self.gone.up);
        let soft = |rate: f32| if fresh { 1.0 } else { eased(rate, dt) };
        // It keeps its bearing however it goes; only the slope tips it
        let level = sub(self.front, scale3(up, dot(self.front, up)));
        self.front = if length(level) > 0.05 {
            normalize(level)
        } else {
            self.gone.stand(heading)[2]
        };
        let stand = transpose([cross(up, self.front), up, self.front]);
        let dirs: [V3; ARMS] = std::array::from_fn(|i| mat_vec(stand, arm_dir(i)));

        let pace = length(self.gone.velocity) / len;
        let walks = smoothstep(0.5 * WALKS, WALKS, pace);
        let way = if pace > 0.5 * WALKS {
            normalize(self.gone.velocity)
        } else {
            heading
        };
        let toward = |i: usize| dot(dirs[i], way);
        let best = (0..ARMS)
            .max_by(|a, b| toward(*a).total_cmp(&toward(*b)))
            .unwrap_or(0);
        if fresh || toward(best) > toward(self.leader) + BETTER {
            self.leader = best;
        }
        self.stroke = (self.stroke + pace * dt / STRIDE).fract();

        for i in 0..ARMS {
            let from_leader = (i + ARMS - self.leader) % ARMS;
            let part = Part {
                rows: match from_leader {
                    1 => walks,
                    4 => -walks,
                    _ => 0.0,
                },
                leads: if from_leader == 0 { walks } else { 0.0 },
                // At rest in the dark, two arms fish in the water in turn
                fishes: {
                    let turn = (t / FISHES_EVERY_S + FISHES_LATER * i as f32).fract();
                    if d.about && turn < FISHES_FOR {
                        1.0 - walks
                    } else {
                        0.0
                    }
                },
            };
            let k = soft(CHANGES);
            let mine = &mut self.parts[i];
            mine.rows = lerp(mine.rows, part.rows, k);
            mine.leads = lerp(mine.leads, part.leads, k);
            mine.fishes = lerp(mine.fishes, part.fishes, k);
        }

        let high = lerp(STAND[1], STAND[0], walks) + 0.008 * (t * 0.9).sin();
        self.high = lerp(self.high, high, soft(CHANGES));
        let disk = Bone {
            turn: stand,
            shift: add(pos, scale3(up, self.high * len)),
        };
        let mut out = [disk; BONES];
        for i in 0..ARMS {
            let to = self.laid(i, &disk, up, ground, len);
            let ease = soft(EASES);
            for (k, place) in to.into_iter().enumerate() {
                // The root goes with the disk
                let ease = if k == 0 { 1.0 } else { ease };
                self.arms[i][k] = lerp3(self.arms[i][k], place, ease);
            }
            self.hang(i, &mut out, up, len);
        }
        out.map(|b| b.packed())
    }

    /// Where the points of arm `i` belong now.
    fn laid(
        &self,
        i: usize,
        disk: &Bone,
        up: V3,
        ground: &dyn Fn(V3) -> f32,
        len: f32,
    ) -> [V3; LINKS + 1] {
        /// An arm feels its way down by at most this, and off the ground by this, for each link.
        const DOWN: f32 = 0.75;
        const OFF: f32 = 0.5;
        /// How far up follows the ground from link to link.
        const TIPS: f32 = 0.55;
        let t = self.gone.time;
        let part = self.parts[i];
        // Back along the ground for the first half of the stroke, forward above it for the second
        let (swing, lift) = if self.stroke < 0.5 {
            (1.0 - 4.0 * self.stroke, 0.0)
        } else {
            let back = 2.0 * self.stroke - 1.0;
            (-(PI * back).cos(), (PI * back).sin())
        };
        let rows = part.rows.abs();
        let own = 2.4 * i as f32 + t * CREEPS;
        // Each lies its own way, less so in a rowing or a leading arm
        let winds = WINDS * (1.0 - 0.55 * rows) * (1.0 - 0.4 * part.leads);
        let rest = arm_dir(i);
        // The disk points outwards along the arm; ahead is towards the leader
        let base = -part.rows * SWING * swing + 0.12 * (0.7 * own).sin();
        let mut at = disk.at([ARM_FROM * rest[0], -0.03, ARM_FROM * rest[2]], len);
        let mut dir = mat_vec(disk.turn, rest);
        let mut over = up;
        let mut points = [at; LINKS + 1];
        let mut turned = base;
        for k in 0..LINKS {
            let s = (k as f32 + 0.5) / LINKS as f32;
            // Winding, as the change of direction from link to link; a rowing arm bows backwards towards its end
            let wave = winds * (TAU * (WAVES * s) - own).cos() * (0.3 + s);
            let bow = 0.10 * part.rows * smoothstep(0.2, 0.9, s);
            let turn = turned + wave * TAU * WAVES / LINKS as f32 + bow;
            turned = 0.0;
            dir = sub(dir, scale3(over, dot(dir, over)));
            dir = normalize(dir);
            let side = cross(over, dir);
            dir = add(scale3(dir, turn.cos()), scale3(side, turn.sin()));
            let next = add(at, scale3(dir, LINK * len));
            // Down to the ground, but for what is held up
            let [_, r] = arm_radii((k + 1) as f32 / LINKS as f32);
            let held = rows * lift * LIFTS * (PI * s.powf(0.8)).sin()
                + part.leads * 0.10 * smoothstep(0.5, 1.0, s) * (1.0 + (t * 1.1 + own).sin())
                + part.fishes * FISHES * s.powi(2);
            let gap = ground(next) - (CLEAR * r + held) * len;
            let next = sub(
                next,
                scale3(over, gap.clamp(-OFF * LINK * len, DOWN * LINK * len)),
            );
            let step = normalize(sub(next, at));
            at = add(at, scale3(step, LINK * len));
            points[k + 1] = at;
            dir = step;
            let slope = uphill(ground, at);
            if length(slope) > 1e-9 && held < 0.3 {
                over = normalize(lerp3(over, normalize(slope), TIPS));
            }
        }
        points
    }

    /// Turn the links of arm `i` along its points.
    fn hang(&self, i: usize, out: &mut [Bone; BONES], up: V3, len: f32) {
        let rest = arm_dir(i);
        let was = basis(rest, [0.0, 1.0, 0.0]);
        let mut over = up;
        for k in 0..LINKS {
            let (a, b) = (self.arms[i][k], self.arms[i][k + 1]);
            let along = normalize(sub(b, a));
            let flat = sub(over, scale3(along, dot(over, along)));
            if length(flat) > 1e-3 {
                over = normalize(flat);
            }
            let turn = mat_mul(basis(along, over), transpose(was));
            let root = scale3(rest, (ARM_FROM + LINK * k as f32) * len);
            out[1 + i * LINKS + k] = Bone {
                turn,
                shift: sub(a, mat_vec(turn, root)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: f32 = 0.018;

    fn walk(ground: &dyn Fn(V3) -> f32, height: &dyn Fn(f32) -> f32) -> Rig {
        const DT: f32 = 1.0 / 60.0;
        const SPEED: f32 = 0.012;
        let mut rig = Rig::new(3);
        for f in 0..900 {
            let x = SPEED * DT * f as f32;
            let place = Place {
                pos: [x, height(x), 0.0],
                normal: [0.0, 1.0, 0.0],
                heading: [1.0, 0.0, 0.0],
                length_m: LEN,
            };
            for b in rig.advance(&Drive { place, about: true }, ground, DT) {
                assert!(b.iter().all(|v| v.is_finite()));
            }
            if f < 60 {
                continue;
            }
            for arm in rig.arms() {
                for (k, p) in arm.iter().enumerate() {
                    assert!(ground(*p) > -0.0025, "in the ground at {k}: {p:?}");
                    if k > 0 {
                        let l = length(sub(*p, arm[k - 1])) / (LINK * LEN);
                        assert!((0.6..1.4).contains(&l), "link {k} is {l} long");
                    }
                }
            }
        }
        rig
    }

    #[test]
    fn arms_lie_on_a_floor() {
        let rig = walk(&|p| p[1], &|_| 0.0);
        let low = rig.arms().iter().flatten().filter(|p| p[1] < 0.004);
        assert!(low.count() > ARMS * LINKS / 3);
    }

    #[test]
    fn it_rows_forward() {
        const DT: f32 = 1.0 / 60.0;
        const SPEED: f32 = 0.012;
        const MID: usize = LINKS / 2;
        let mut rig = Rig::new(3);
        let mut before = [[0.0; 3]; ARMS];
        // Way and height of the arms as they swing forward, and as they sweep back
        let mut high = [0.0; 2];
        let mut n = [0; 2];
        for f in 0..900 {
            let x = SPEED * DT * f as f32;
            let place = Place {
                pos: [x, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                heading: [1.0, 0.0, 0.0],
                length_m: LEN,
            };
            rig.advance(&Drive { place, about: true }, &|p| p[1], DT);
            for (i, arm) in rig.arms().iter().enumerate() {
                let now = [arm[MID][0] - x, arm[MID][1], arm[MID][2]];
                let on = now[0] - before[i][0];
                if f > 120 && rig.parts[i].rows.abs() > 0.9 && on.abs() > 0.3 * SPEED * DT {
                    let k = (on < 0.0) as usize;
                    high[k] += now[1];
                    n[k] += 1;
                }
                before[i] = now;
            }
        }
        let [forward, back] = [high[0] / n[0] as f32, high[1] / n[1] as f32];
        assert!(forward > 1.5 * back, "{forward} forward, {back} back");
    }

    #[test]
    fn arms_follow_humps() {
        let h = |x: f32| 0.006 * (x * 60.0).sin();
        // A distance, about
        walk(&|p| (p[1] - h(p[0])) / 1.06, &h);
    }
}
