//! Moves the mesh of [`crate::crab`]: eight walking legs whose feet stay put until they step, a low body carried
//! over them, and claws that pick at the ground and pass the food to the mouth in turn.

use crate::crab::{claw_joints, leg_joints, BONES, CLAW_BONES, LEGS, LEG_BONES, STAND};
use crate::proc_mesh::{
    add, dot, length, lerp, mat_mul, mat_vec, rot_x, rot_y, rot_z, scale3, smoothstep, sub,
};
use crate::rigid::Bone;
use crate::stepping::{eased, plant_leg, Foot, Footing, Gait, Gone, Place, FOOT_HIGH};
use std::f32::consts::TAU;

type V3 = [f32; 3];

// Lengths are in lengths of the carapace, angles in rad. All motion is by eye.

/// Heavier and slower on its feet than a shrimp.
const GAIT: Gait = Gait {
    step_s: 0.24,
    high: 0.10,
    off_walking: 0.09,
    off: 0.12,
    off_most: 0.34,
    ahead: 0.12,
    ahead_from: 0.25,
    reaches: 1.0,
};
/// Every foot sets down beside its place by up to this.
const VARIES: f32 = 0.03;
/// How quickly its height follows the feet (1/s).
const LIFTS: f32 = 6.0;
/// A bite: seconds from the ground to the mouth and back.
const BITE_S: f32 = 1.9;
/// It feeds in bouts: seconds from one to the next, and share of the time.
const BOUT_S: f32 = 14.0;
const FEEDS: f32 = 0.6;
/// An empty shell lies with the bases of its legs this high.
const FALLEN_Y: f32 = 0.10;
/// Room between level ground and its belly as it walks.
pub const ROOM_UNDER: f32 = 0.08;

/// What the crab is doing.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub place: Place,
    /// Out for food, rather than tucked away.
    pub about: bool,
    /// Grains under its belly carry it: then it does not sink to where its feet are.
    pub carried: bool,
}

pub struct Rig {
    gone: Gone,
    feet: [Foot; LEGS],
    /// Of the body over where the ground was said to be (m).
    lift: f32,
    /// How much it feeds, 0..1.
    feeds: f32,
}

impl Rig {
    pub fn new(seed: u32) -> Self {
        Self {
            gone: Gone::new(seed),
            feet: [Foot::default(); LEGS],
            lift: 0.0,
            feeds: 0.0,
        }
    }

    /// Where the feet stand (or swing) now.
    pub fn feet(&self) -> [V3; LEGS] {
        self.feet.map(|f| f.at)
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
        let stand = self.gone.stand(heading);

        let homes = std::array::from_fn(|i| {
            let rest = leg_joints(i)[3];
            let vary = |k: f32| VARIES * ((t * 0.7 + 2.4 * i as f32) * k).sin();
            let rest = [rest[0] + vary(1.0), 0.0, rest[2] + vary(1.7)];
            add(pos, mat_vec(stand, scale3(rest, len)))
        });
        let on = Footing {
            ground,
            body: pos,
            up,
            len,
        };
        GAIT.walk(
            &mut self.feet,
            homes,
            self.gone.velocity,
            &on,
            Some(dt),
            fresh,
        );
        let height = self
            .feet
            .iter()
            .map(|f| dot(sub(f.at, pos), up).clamp(-FOOT_HIGH * len, FOOT_HIGH * len))
            .sum::<f32>()
            / LEGS as f32;
        let height = if d.carried { height.max(0.0) } else { height };
        let soft = if fresh { 1.0 } else { eased(LIFTS, dt) };
        self.lift = lerp(self.lift, height, soft);

        // Hidden, it squats
        let low = if d.about { 0.0 } else { 0.05 };
        let breath = 0.006 * (t * 1.3).sin();
        let shift = [0.010 * (t * 0.31).sin(), STAND + breath - low, 0.0];
        let lean = mat_mul(
            rot_z(0.02 * (t * 0.47).sin()),
            rot_x(0.03 * (t * 0.37).sin()),
        );
        let body = Bone {
            turn: mat_mul(stand, lean),
            shift: add(
                add(pos, scale3(up, self.lift)),
                mat_vec(stand, scale3(shift, len)),
            ),
        };
        let mut out = [body; BONES];
        for i in 0..LEGS {
            let seg = plant_leg(&body, leg_joints(i), self.feet[i].at, up, len);
            out[LEG_BONES + 3 * i..LEG_BONES + 3 * i + 3].copy_from_slice(&seg);
        }

        let bout = d.about && (t / BOUT_S).fract() < FEEDS;
        self.feeds = lerp(
            self.feeds,
            if bout { 1.0 } else { 0.0 },
            if fresh { 1.0 } else { eased(2.0, dt) },
        );
        let pace = length(self.gone.velocity) / len;
        for right in [true, false] {
            // One claw picks while the other is at the mouth
            let turn = (t / BITE_S + if right { 0.0 } else { 0.5 }).fract();
            self.claw(&mut out, right, turn, pace, len);
        }
        out.map(|b| b.packed())
    }

    /// Pose a claw at `turn` (0..1) of its bite.
    fn claw(&self, out: &mut [Bone; BONES], right: bool, turn: f32, pace: f32, len: f32) {
        let side = if right { 1.0 } else { -1.0 };
        let j = claw_joints(right);
        let own = if right { 0.0 } else { 2.1 };
        let t = self.gone.time;
        // Down to the ground, and up to the mouth
        let down = self.feeds * (0.5 + 0.5 * (TAU * turn).cos());
        let mouth = self.feeds * (0.5 - 0.5 * (TAU * turn).cos());
        // Walking, it holds them out a little
        let out_wide = 0.25 * smoothstep(0.05, 0.4, pace) + 0.05 * (t * 0.53 + own).sin();
        let arm = mat_mul(
            rot_y(-side * (0.10 * mouth - 0.30 * out_wide)),
            rot_x(0.30 * down - 0.10 * mouth + 0.03 * (t * 0.41 + own).sin()),
        );
        let arm = out[0].bent(arm, j[0], len);
        let hand = mat_mul(
            rot_y(-side * (0.62 * mouth - 0.55 * down - 0.6 * out_wide)),
            rot_x(0.28 * down - 0.35 * mouth),
        );
        let hand = arm.bent(hand, j[1], len);
        // The finger opens on the way down and nips at the ground
        let open = 0.10 + 0.30 * self.feeds * (TAU * (turn + 0.12)).sin().max(0.0);
        let finger = hand.bent(finger_turn(j[2], j[3], open), j[2], len);
        let first = CLAW_BONES + if right { 0 } else { 3 };
        out[first] = arm;
        out[first + 1] = hand;
        out[first + 2] = finger;
    }

    /// Bones of an empty shell on the ground, its legs drawn in.
    pub fn fallen(place: &Place, seed: u32, ground: &dyn Fn(V3) -> f32) -> [[f32; 8]; BONES] {
        /// The feet lie this share of their usual way out.
        const DRAWN_IN: f32 = 0.86;
        let mut gone = Gone::new(seed);
        gone.follow(place, 0.0);
        let (len, up) = (place.length_m, gone.up);
        let stand = gone.stand(place.heading);
        let body = Bone {
            turn: mat_mul(stand, mat_mul(rot_z(0.10), rot_x(-0.12))),
            shift: add(place.pos, scale3(up, FALLEN_Y * len)),
        };
        let mut out = [body; BONES];
        for i in 0..LEGS {
            let own = (1.7 * i as f32 + seed as f32).sin();
            let rest = leg_joints(i)[3];
            let near = DRAWN_IN + 0.06 * own;
            let foot = [rest[0] * near, 0.02, rest[2] * near + 0.05 * own];
            let foot = add(place.pos, mat_vec(stand, scale3(foot, len)));
            let foot = sub(foot, scale3(up, ground(foot).clamp(-0.1 * len, 0.1 * len)));
            let seg = plant_leg(&body, leg_joints(i), foot, up, len);
            out[LEG_BONES + 3 * i..LEG_BONES + 3 * i + 3].copy_from_slice(&seg);
        }
        out.map(|b| b.packed())
    }
}

/// The finger moves away from the other one by `open` (rad), about the axis across the hand.
fn finger_turn(root: V3, tip: V3, open: f32) -> [[f32; 3]; 3] {
    let yaw = (tip[0] - root[0]).atan2(tip[2] - root[2]);
    mat_mul(rot_y(yaw), mat_mul(rot_x(-open), rot_y(-yaw)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(x: f32) -> Drive {
        Drive {
            place: Place {
                pos: [x, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                heading: [1.0, 0.0, 0.0],
                length_m: 0.022,
            },
            about: true,
            carried: false,
        }
    }

    #[test]
    fn feet_stay_put_between_steps_and_keep_up() {
        const DT: f32 = 1.0 / 60.0;
        const SPEED: f32 = 0.006;
        let mut rig = Rig::new(3);
        rig.advance(&drive(0.0), &|p| p[1], 0.0);
        let (mut still, mut all) = (0, 0);
        let mut before = rig.feet();
        for f in 1..900 {
            let x = SPEED * DT * f as f32;
            for b in rig.advance(&drive(x), &|p| p[1], DT) {
                assert!(b.iter().all(|v| v.is_finite()));
            }
            for (a, b) in rig.feet().iter().zip(before) {
                all += 1;
                still += (length(sub(*a, b)) < 1e-7) as usize;
                assert!(a[1] > -0.0005);
                assert!((a[0] - x).abs() < 0.03, "a foot is left behind");
            }
            before = rig.feet();
        }
        assert!(still * 2 > all, "{still} of {all}");
    }
}
