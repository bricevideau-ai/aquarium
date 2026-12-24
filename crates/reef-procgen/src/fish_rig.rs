//! Moves the mesh of [`crate::fish`]: a hovering firefish holds its place with its pectoral fins and
//! ripples along the long fins, beats its tail when it swims, folds its fins when it darts, and
//! flicks its white pennant.

use crate::fish::{
    pectoral_joints, pelvic_joints, pennant, spine_joint, BONES, PECTORAL_BONES, PELVIC_BONES,
    PENNANT, PENNANT_BONES, SPINE,
};
use crate::proc_mesh::{
    add, cross, dot, length, lerp, mat_mul, mat_vec, normalize, rot_x, rot_y, rot_z, scale3,
    smoothstep, sub,
};
use crate::rigid::{transpose, Bone, M3};
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];

/// Distance covered per beat of the tail, in body lengths (0.6 to 0.8 is usual for fishes).
const STRIDE: f32 = 0.65;
/// Strokes of the pectoral fins of a hovering fish and breaths per second (by eye from films).
const SCULLS_PER_S: f32 = 2.4;
const BREATHS_PER_S: f32 = 1.6;
/// One flick of the pennant takes this long (s, by eye).
const FLICK_S: f32 = 0.26;

/// What the animal is doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    /// Its middle, the way its snout points, and how far it leans over to its right side (rad).
    pub pos: V3,
    pub nose: V3,
    pub lean: f32,
    pub length_m: f32,
    /// How far the fins are spread, 0..1.
    pub fins: f32,
    /// Flicks of the pennant so far: one more starts another.
    pub flicks: u32,
    /// How far the mouth is open, 0..1.
    pub gape: f32,
    pub dead: bool,
}

/// What the shader needs.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// A quaternion and a shift per bone.
    pub bones: [[f32; 8]; BONES],
    /// Phase of the ripple along the long fins and its height.
    pub ripple: [f32; 2],
    pub fins: f32,
    pub gape: f32,
    /// How far the gill covers stand off, 0..1.
    pub breath: f32,
    /// Where the pupils look: forwards and up, -1..1.
    pub gaze: [f32; 2],
}

pub struct Rig {
    pub time: f32,
    known: bool,
    last_pos: V3,
    last_nose: V3,
    /// Speed (body lengths per second), turning sideways and up (rad/s), all smoothed.
    speed: f32,
    yaw: f32,
    pitch: f32,
    /// The bend of a turn runs down the back.
    turn: [f32; SPINE],
    beat: f32,
    ripple: f32,
    fins: f32,
    flicks: u32,
    flick_s: f32,
    /// Sideways swing of each link of the pennant.
    sway: [f32; PENNANT],
}

/// Right, up and ahead of an animal that points its nose along `nose`, as columns.
pub fn frame(nose: V3, lean: f32) -> M3 {
    let ahead = normalize(nose);
    let side = cross([0.0, 1.0, 0.0], ahead);
    let right = if length(side) > 1e-3 {
        normalize(side)
    } else {
        [1.0, 0.0, 0.0]
    };
    let turn = transpose([right, cross(ahead, right), ahead]);
    mat_mul(turn, rot_z(-lean))
}

impl Rig {
    /// `seed` keeps animals from moving in step.
    pub fn new(seed: u32) -> Self {
        Self {
            time: (seed.wrapping_mul(2_654_435_761) >> 16) as f32 * 0.01,
            known: false,
            last_pos: [0.0; 3],
            last_nose: [0.0, 0.0, 1.0],
            speed: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            turn: [0.0; SPINE],
            beat: 0.0,
            ripple: 0.0,
            fins: 1.0,
            flicks: 0,
            flick_s: 1.0,
            sway: [0.0; PENNANT],
        }
    }

    /// Move on by `dt` seconds.
    pub fn advance(&mut self, d: &Drive, dt: f32) -> Pose {
        let len = d.length_m;
        let stand = frame(d.nose, d.lean);
        if !self.known || length(sub(d.pos, self.last_pos)) > 1.5 * len {
            self.known = true;
            self.speed = 0.0;
            self.last_pos = d.pos;
            self.last_nose = d.nose;
            self.flicks = d.flicks;
        }
        if dt > 0.0 && !d.dead {
            self.time += dt;
            let soft = |rate: f32| 1.0 - (-rate * dt).exp();
            let moved = scale3(sub(d.pos, self.last_pos), 1.0 / (dt * len));
            self.speed = lerp(self.speed, length(moved), soft(14.0));
            // How fast the nose turns, seen from the fish
            let was: V3 =
                std::array::from_fn(|k| (0..3).map(|i| stand[i][k] * self.last_nose[i]).sum());
            let rate = |x: f32| (x.atan2(was[2]) / dt).clamp(-12.0, 12.0);
            self.yaw = lerp(self.yaw, rate(-was[0]), soft(12.0));
            self.pitch = lerp(self.pitch, rate(-was[1]), soft(8.0));
            self.turn[0] = self.yaw;
            for k in 1..SPINE {
                self.turn[k] = lerp(self.turn[k], self.turn[k - 1], soft(60.0));
            }
            let beats = (self.speed / STRIDE).clamp(0.9, 11.0);
            self.beat = (self.beat + TAU * beats * dt) % (4.0 * TAU);
            self.ripple = (self.ripple + TAU * lerp(1.5, 3.0, self.cruise()) * dt) % (8.0 * TAU);
            self.fins = lerp(
                self.fins,
                d.fins * (1.0 - 0.85 * smoothstep(2.0, 5.0, self.speed)),
                soft(9.0),
            );
            self.flick_s = (self.flick_s + dt).min(1.0);
            if self.flick_s > FLICK_S && self.flicks != d.flicks {
                self.flicks = d.flicks;
                self.flick_s = 0.0;
            }
            for k in 0..PENNANT {
                let push =
                    -0.10 * self.yaw - 0.05 * (self.beat - 0.5 * k as f32).sin() * self.cruise();
                let idle = 0.05 * (self.time * 0.9 - 0.7 * k as f32).sin();
                self.sway[k] = lerp(
                    self.sway[k],
                    push.clamp(-0.35, 0.35) + idle,
                    soft(14.0 - 1.6 * k as f32),
                );
            }
        }
        self.last_pos = d.pos;
        self.last_nose = d.nose;
        self.pose(d, stand)
    }

    /// 0 when it hovers, 1 when it swims with its tail.
    fn cruise(&self) -> f32 {
        smoothstep(0.15, 1.6, self.speed)
    }

    fn pose(&self, d: &Drive, stand: M3) -> Pose {
        let len = d.length_m;
        let t = self.time;
        let cruise = self.cruise();
        let hover = 1.0 - cruise;
        let live = if d.dead { 0.0 } else { 1.0 };
        // The head swings a little against the tail
        let wag = live * lerp(0.012, 0.085, cruise) * (self.beat + 0.6).sin();
        let body = Bone {
            turn: mat_mul(stand, rot_y(wag)),
            shift: d.pos,
        };
        let mut out = [body; BONES];
        for k in 1..SPINE {
            let far = k as f32 / (SPINE - 1) as f32;
            // A wave runs down the back, growing towards the tail
            let wave = lerp(0.016, 0.34, cruise) * (0.25 + 0.95 * far * far);
            let swim = wave * (self.beat - 0.50 * k as f32).sin();
            let lazy = 0.018 * hover * far * (t * 0.53 - 0.25 * k as f32).sin();
            let turn = (-0.035 * self.turn[k]).clamp(-0.16, 0.16);
            // The hind part hangs a little in a hovering fish
            let hang = -hover * (0.020 + 0.006 * (t * 0.41).sin())
                + (0.010 * self.pitch).clamp(-0.05, 0.05);
            let (side, down) = if d.dead {
                (0.0, -0.010)
            } else {
                (swim + lazy + turn, hang)
            };
            let r = mat_mul(rot_y(side), rot_x(down));
            out[k] = out[k - 1].bent(r, spine_joint(k), len);
        }

        // The pennant: laid back when it folds its fins, down and up again in a flick
        let f = (self.flick_s / FLICK_S).min(1.0);
        let dip = (PI * f).sin().powi(2) * live;
        let laid = (1.0 - self.fins) * 0.95 + 0.62 * dip;
        let mut bone = out[2];
        for k in 0..PENNANT {
            let whip = if k == 0 {
                -laid.min(1.0)
            } else {
                // The tip follows late
                let late = ((self.flick_s - 0.028 * k as f32) / FLICK_S).clamp(0.0, 1.0);
                0.22 * (TAU * late).sin() * live - 0.05 * cruise + 0.02 * (t * 1.3 - k as f32).sin()
            };
            let joint = pennant(k as f32 / PENNANT as f32);
            let r = mat_mul(rot_z(self.sway[k] * live), rot_x(whip));
            bone = bone.bent(r, joint, len);
            out[PENNANT_BONES + k] = bone;
        }

        for i in 0..2 {
            let right = i == 0;
            let side = if right { 1.0 } else { -1.0 };
            // They scull by turns; pressed to the body at speed
            let phase = TAU * SCULLS_PER_S * t + if right { 0.0 } else { 0.55 * TAU };
            let work = live * (0.35 + 0.65 * hover);
            let open = lerp(-0.22, 0.50, self.fins) + work * 0.42 * phase.sin();
            let twist = work * 0.40 * (phase + 1.4).sin();
            let bow = work * 0.42 * (phase - 0.9).sin();
            let joints = pectoral_joints(right);
            // `+y` turns the right fin's tip inwards
            let a = out[0].bent(
                mat_mul(rot_y(-side * open), rot_z(side * twist)),
                joints[0],
                len,
            );
            let b = a.bent(rot_y(-side * bow), joints[1], len);
            out[PECTORAL_BONES + 2 * i] = a;
            out[PECTORAL_BONES + 2 * i + 1] = b;

            let own = t * 0.8 + 1.9 * i as f32;
            let down = lerp(0.68, 0.0, self.fins) + 0.06 * own.sin() * live + 0.12 * cruise;
            let joints = pelvic_joints(right);
            let spread = side * (0.10 * self.fins + 0.03 * (own * 1.3).sin() * live);
            let a = out[0].bent(mat_mul(rot_z(spread), rot_x(down)), joints[0], len);
            let b = a.bent(
                rot_x(0.10 * (own - 0.8).sin() * live + 0.15 * cruise),
                joints[1],
                len,
            );
            out[PELVIC_BONES + 2 * i] = a;
            out[PELVIC_BONES + 2 * i + 1] = b;
        }

        let look = |a: f32, b: f32| {
            // Eyes hold still and jump
            let x = (t * a).floor();
            let r = ((x * 12.9898 + b).sin() * 43_758.547).fract();
            r * live
        };
        Pose {
            bones: out.map(|b| b.packed()),
            ripple: [self.ripple, live * lerp(0.16, 0.05, cruise)],
            fins: if d.dead { 0.25 } else { self.fins },
            gape: if d.dead { 0.35 } else { d.gape },
            breath: live * (0.5 + 0.5 * (TAU * BREATHS_PER_S * t).sin()),
            gaze: [look(0.9, 1.0), 0.6 * look(0.7, 5.0)],
        }
    }
}

/// Where the point `x` (in body lengths, in the frame of a straight fish) is in the tank.
pub fn place(d: &Drive, x: V3) -> V3 {
    add(d.pos, mat_vec(frame(d.nose, d.lean), scale3(x, d.length_m)))
}

/// The point `p` of the tank in the frame of the fish, in body lengths.
pub fn seen_from(d: &Drive, p: V3) -> V3 {
    let r = transpose(frame(d.nose, d.lean));
    let off = scale3(sub(p, d.pos), 1.0 / d.length_m);
    std::array::from_fn(|k| dot(r[k], off))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(b: &[f32; 8], x: V3, len: f32) -> V3 {
        let (q, w) = ([b[0], b[1], b[2]], b[3]);
        let x = scale3(x, len);
        let c = add(cross(q, x), scale3(x, w));
        add(add(x, scale3(cross(q, c), 2.0)), [b[4], b[5], b[6]])
    }

    fn drive(pos: V3, nose: V3) -> Drive {
        Drive {
            pos,
            nose,
            length_m: 0.06,
            fins: 1.0,
            ..Default::default()
        }
    }

    /// Width of the swing of the tail over the last seconds of swimming at `speed` lengths/s.
    fn tail_swing(speed: f32) -> f32 {
        let mut rig = Rig::new(4);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for f in 0..360 {
            let z = speed * 0.06 * f as f32 / 60.0;
            let p = rig.advance(&drive([0.0, 0.0, z], [0.0, 0.0, 1.0]), 1.0 / 60.0);
            for k in 1..SPINE {
                let j = spine_joint(k);
                let gap = sub(moved(&p.bones[k], j, 0.06), moved(&p.bones[k - 1], j, 0.06));
                assert!(length(gap) < 1e-5, "joint {k} opens by {gap:?}");
            }
            if f > 120 {
                let x = moved(&p.bones[SPINE - 1], [0.0, 0.0, -0.6], 0.06)[0];
                (lo, hi) = (lo.min(x), hi.max(x));
            }
        }
        (hi - lo) / 0.06
    }

    #[test]
    fn the_tail_beats_in_a_swimming_fish_only() {
        let (still, fast) = (tail_swing(0.0), tail_swing(3.0));
        assert!(still < 0.10, "hovers with {still}");
        // Fishes swing their tail over about a fifth of their length
        assert!((0.12..0.32).contains(&fast), "swims with {fast}");
    }

    #[test]
    fn it_points_where_it_should() {
        for nose in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [-0.6, 0.3, -0.7]] {
            let nose = normalize(nose);
            let d = drive([0.1, 0.2, 0.3], nose);
            let snout = place(&d, [0.0, 0.0, 0.4]);
            let off = sub(snout, d.pos);
            assert!(length(sub(off, scale3(nose, 0.024))) < 1e-5);
            assert!(place(&d, [0.0, 0.1, 0.0])[1] > d.pos[1]);
            let x = [0.03, -0.02, 0.2];
            assert!(length(sub(seen_from(&d, place(&d, x)), x)) < 1e-4);
        }
    }

    #[test]
    fn a_flick_lays_the_pennant_down_and_up_again() {
        let mut rig = Rig::new(2);
        let mut d = drive([0.0; 3], [0.0, 0.0, 1.0]);
        let tip = |p: &Pose| moved(&p.bones[PENNANT_BONES + PENNANT - 1], pennant(1.0), 0.06)[1];
        for _ in 0..60 {
            rig.advance(&d, 1.0 / 60.0);
        }
        let before = tip(&rig.advance(&d, 1.0 / 60.0));
        d.flicks = 1;
        let low = (0..30)
            .map(|_| tip(&rig.advance(&d, 1.0 / 60.0)))
            .fold(f32::MAX, f32::min);
        assert!(low < 0.8 * before, "{low} of {before}");
        let after = tip(&rig.advance(&d, 1.0 / 60.0));
        assert!((after - before).abs() < 0.15 * before);
    }
}
