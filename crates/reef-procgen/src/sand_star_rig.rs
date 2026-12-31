//! Moves the mesh of [`crate::sand_star`]. It glides on hundreds of small feet under its arms, whichever arm is in front,
//! and does not turn. The arms lie along the ground, trail a little, and feel their way with their tips. To hide it sinks
//! into the sand where it lies, its arms first.

use crate::proc_mesh::{
    add, cross, dot, length, lerp3, mat_vec, normalize, scale3, smoothstep, sub, uphill,
};
use crate::rigid::{transpose, Bone};
use crate::sand_star::{arm_dir, ARMS, ARM_FROM, BONES, LINK, LINKS};
use crate::stepping::{eased, hang, Gone, Place};
use std::f32::consts::TAU;

type V3 = [f32; 3];

// Lengths are in lengths of an arm, angles in rad. Sizes and rates are by eye.

/// Its back lies this deep once it is quite buried: just under the surface.
pub const DEEP: f32 = 0.135;
/// Coarse sand has to lie thicker on it before it is out of sight: this much more (m), about one grain. Assumed.
pub const COARSE_M: f32 = 0.009;
/// The arms go down before the middle: at this part of the way they are under.
const ARMS_FIRST: f32 = 0.88;
/// Swaying of an arm from its root to its tip, and how fast (rad/s).
const SWAYS: f32 = 0.16;
const SWAY_RATE: f32 = 0.10;
/// Arms beside the way trail by this, from this speed on (arm lengths a second).
const TRAILS: f32 = 0.22;
const WALKS: f32 = 0.002;
/// Tips lift by this while it goes, those in front more.
const FEELS: f32 = 0.05;
/// How quickly the arms come to their places (1/s).
const EASES: f32 = 2.0;

/// What the star is doing.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    /// Its mouth on the sand; the length is that of an arm.
    pub place: Place,
    /// 0 = on the sand, 1 = quite buried.
    pub buried: f32,
    /// How much deeper than in fine sand it goes (m).
    pub deeper_m: f32,
}

pub struct Rig {
    gone: Gone,
    /// Time by which its arms sway (s): it stands still in the sand.
    sways: f32,
    /// Where arm 0 points.
    front: V3,
    arms: [[V3; LINKS + 1]; ARMS],
}

impl Rig {
    pub fn new(seed: u32) -> Self {
        let gone = Gone::new(seed);
        let a = gone.time;
        Self {
            gone,
            sways: a,
            front: [a.sin(), 0.0, a.cos()],
            arms: [[[0.0; 3]; LINKS + 1]; ARMS],
        }
    }

    /// Points along the undersides of the arms.
    pub fn arms(&self) -> &[[V3; LINKS + 1]; ARMS] {
        &self.arms
    }

    /// Move on by `dt` seconds and return a quaternion and a shift per bone. `ground` is the height (m) over the sand, or
    /// the distance to rock or glass if those are nearer.
    pub fn advance(&mut self, d: &Drive, ground: &dyn Fn(V3) -> f32, dt: f32) -> [[f32; 8]; BONES] {
        let len = d.place.length_m;
        let fresh = self.gone.follow(&d.place, dt);
        self.sways += dt * (1.0 - d.buried);
        let up = self.gone.up;
        let level = sub(self.front, scale3(up, dot(self.front, up)));
        self.front = normalize(level);
        let stand = transpose([cross(up, self.front), up, self.front]);
        let deep = DEEP + d.deeper_m / len;
        let sinks = smoothstep(1.0 - ARMS_FIRST, 1.0, d.buried) * deep;
        let disk = Bone {
            turn: stand,
            shift: sub(d.place.pos, scale3(up, sinks * len)),
        };
        let ease = if fresh { 1.0 } else { eased(EASES, dt) };
        let moved = scale3(self.gone.velocity, dt);
        let mut out = [disk; BONES];
        for i in 0..ARMS {
            let to = self.laid(i, &disk, [d.buried, deep], ground, len);
            for (k, place) in to.into_iter().enumerate() {
                // Carried along, and eased into the rest; the root goes with the middle
                let ease = if k == 0 { 1.0 } else { ease };
                self.arms[i][k] = lerp3(add(self.arms[i][k], moved), place, ease);
            }
            let links = &mut out[1 + i * LINKS..][..LINKS];
            hang(links, &self.arms[i], arm_dir(i), [ARM_FROM, LINK], up, len);
        }
        out.map(|b| b.packed())
    }

    /// Where the points of arm `i` belong now.
    fn laid(
        &self,
        i: usize,
        disk: &Bone,
        [buried, deep]: [f32; 2],
        ground: &dyn Fn(V3) -> f32,
        len: f32,
    ) -> [V3; LINKS + 1] {
        /// It bends up or down by at most this for each link.
        const BENDS: f32 = 0.35;
        /// How far up follows the ground from link to link.
        const TIPS: f32 = 0.4;
        let t = self.sways;
        let rest = arm_dir(i);
        let mut dir = mat_vec(disk.turn, rest);
        let mut over = self.gone.up;
        let pace = length(self.gone.velocity) / len;
        let walks = smoothstep(0.3 * WALKS, WALKS, pace) * (1.0 - buried);
        let way = scale3(self.gone.velocity, 1.0 / (pace * len).max(1e-9));
        let (ahead, aside) = (dot(dir, way), dot(cross(over, dir), way));
        let own = 2.4 * i as f32 + t * SWAY_RATE;
        let bend = SWAYS * own.sin() - TRAILS * walks * aside;
        let curl = SWAYS * (1.7 * own + 1.0).sin();
        let deep = smoothstep(0.0, ARMS_FIRST, buried) * deep;
        let mut at = disk.at(scale3(rest, ARM_FROM), len);
        let mut points = [at; LINKS + 1];
        for k in 0..LINKS {
            let s = (k as f32 + 1.0) / LINKS as f32;
            let turn = (bend + curl * (TAU * 0.5 * s).cos()) / LINKS as f32;
            dir = normalize(sub(dir, scale3(over, dot(dir, over))));
            let side = cross(over, dir);
            dir = add(scale3(dir, turn.cos()), scale3(side, turn.sin()));
            let next = add(at, scale3(dir, LINK * len));
            let feels = FEELS * walks * (0.35 + 0.65 * ahead.max(0.0)) * s.powi(4);
            let feels = feels * (1.0 + 0.5 * (0.9 * t + own).sin());
            let gap = ground(next) - (feels - deep) * len;
            let next = sub(
                next,
                scale3(over, gap.clamp(-BENDS * LINK * len, BENDS * LINK * len)),
            );
            let step = normalize(sub(next, at));
            at = add(at, scale3(step, LINK * len));
            points[k + 1] = at;
            dir = step;
            let slope = uphill(ground, at);
            if length(slope) > 1e-9 {
                over = normalize(lerp3(over, normalize(slope), TIPS));
            }
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: f32 = 0.035;
    const DT: f32 = 1.0 / 60.0;

    /// Creep over `height` for `s` seconds, then stay there and be `buried`.
    fn creep(rig: &mut Rig, height: &dyn Fn(f32) -> f32, s: f32, buried: f32) {
        const SPEED: f32 = 0.00025;
        let ground = |p: V3| p[1] - height(p[0]);
        for f in 0..(s / DT) as usize {
            let x = SPEED * DT * f as f32;
            let place = Place {
                pos: [x, height(x), 0.0],
                normal: [0.0, 1.0, 0.0],
                heading: [1.0, 0.0, 0.0],
                length_m: LEN,
            };
            for b in rig.advance(
                &Drive {
                    place,
                    buried,
                    deeper_m: 0.0,
                },
                &ground,
                DT,
            ) {
                assert!(b.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn arms_lie_on_the_sand() {
        let mut rig = Rig::new(3);
        let height = |x: f32| 0.0015 * (x * 90.0).sin();
        creep(&mut rig, &height, 20.0, 0.0);
        for (k, p) in rig.arms().iter().flat_map(|a| a.iter().enumerate()) {
            let gap = (p[1] - height(p[0])) / LEN;
            assert!((-0.04..0.10).contains(&gap), "{gap} over the sand at {k}");
        }
    }

    #[test]
    fn it_sinks_into_the_sand_and_comes_out() {
        let mut rig = Rig::new(3);
        creep(&mut rig, &|_| 0.0, 5.0, 1.0);
        let lowest = |rig: &Rig| {
            let all = rig.arms().iter().flatten();
            all.fold(f32::MIN, |m, p| m.max(p[1])) / LEN
        };
        assert!(lowest(&rig) < -0.11, "{}", lowest(&rig));
        creep(&mut rig, &|_| 0.0, 8.0, 0.0);
        assert!(lowest(&rig) > -0.01, "{}", lowest(&rig));
    }

    /// The solid blocks lie where the arms are drawn.
    #[test]
    fn blocks_follow_the_arms() {
        let mut rig = Rig::new(3);
        let place = Place {
            pos: [0.1, 0.02, 0.3],
            normal: [0.0, 1.0, 0.0],
            heading: [1.0, 0.0, 0.0],
            length_m: LEN,
        };
        let drive = Drive {
            place,
            buried: 0.0,
            deeper_m: 0.0,
        };
        let bones = rig.advance(&drive, &|p| p[1] - 0.02, DT);
        let blocks = crate::sand_star::blocks(&bones, LEN);
        assert_eq!(blocks.len(), ARMS * (LINKS + 1));
        for p in rig.arms().iter().flatten() {
            assert!(crate::loose_sand::beside(*p, &blocks) < 0.0);
        }
        for b in blocks {
            let bottom = b.at[1] - b.half[1] - 0.02;
            assert!(bottom.abs() < 0.05 * LEN, "{bottom}");
        }
    }
}
