//! Moves the mesh of [`crate::shrimp`]: feet that stay put until they step, a body carried over
//! them, the rocking dance of a cleaner, and antennae that trail behind and keep off the ground.

use crate::proc_mesh::{
    add, cross, dot, length, lerp, lerp3, mat_mul, mat_vec, normalize, rot_x, rot_y, rot_z, scale3,
    smoothstep, sub,
};
use crate::rigid::{own_time, transpose, Bone, M3};
use crate::shrimp::{
    jaw_joints, leg_joints, swimmeret, tail_joint, whip, BONES, JAW_BONES, LEGS, LEG_BONES, LINKS,
    SWIMMERETS, SWIM_BONES, TAIL_BONES, WHIPS, WHIP_BONES,
};
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];

// Lengths are in body lengths, speeds in body lengths per second and angles in rad, unless noted. The slow sines
// that let limbs, whips and body stir all the time have periods that do not fit together, so that the motion never
// repeats; their sizes are by eye.

/// Height of the bases of the legs over the ground, in body lengths.
const STAND: f32 = 0.145;
const FEET: usize = 6;
/// Pairs of legs before the walking ones.
const FIRST_FOOT: usize = LEGS - FEET;
/// The dance, estimated from films: a bit more than one sway a second.
const SWAYS_PER_S: f32 = 1.15;
const SWAY: f32 = 0.13;
/// Back and forth of the front limbs in the dance (by eye).
const ROCKS_PER_S: f32 = 3.0;
/// Beats of the swimmerets per second: 6-9 in a swimming *Palaemon vulgaris*; fewer when they fan.
const BEATS_PER_S: f32 = 7.0;
const FANS_PER_S: f32 = 1.4;
/// How far they swing to either side, fanning and swimming (by eye).
const BEAT: [f32; 2] = [0.42, 0.72];
/// It counts as standing below this speed, and as walking briskly at this one.
const STANDS: f32 = 0.02;
const WALK: f32 = 0.3;
/// A foot stands at most this far above or below the ground under the body.
const FOOT_HIGH: f32 = 0.12;
/// A dead shrimp lies nearly on its side, its bases of the legs this high.
const FALLEN: f32 = 1.32;
const FALLEN_Y: f32 = 0.060;
/// Step to feel the slope of the ground (m).
const SLOPE_M: f32 = 0.0015;

/// How quickly the drawn shrimp follows what it is told (1/s), by eye.
mod follow {
    /// It starts anew after a jump of so many body lengths, swimming or not.
    pub const JUMPS_SWIMMING: f32 = 4.0;
    pub const JUMPS: f32 = 0.5;
    pub const VELOCITY: f32 = 10.0;
    /// The slope of the ground, and its height under the feet.
    pub const UP: f32 = 5.0;
    pub const LIFT: f32 = 6.0;
    pub const SWIM: f32 = 8.0;
    pub const DANCE: f32 = 1.8;
    pub const TUCKED: f32 = 9.0;
}

/// Steps of the walking legs, by eye.
mod step {
    /// How long a foot is in the air (s), and how high.
    pub const STEP_S: f32 = 0.17;
    pub const HIGH: f32 = 0.055;
    /// It steps when it is this far from its place, sooner above the speed `WALKS`, and beyond `OFF_MOST` whatever
    /// its neighbours do.
    pub const WALKS: f32 = 0.03;
    pub const OFF_WALKING: f32 = 0.045;
    pub const OFF: f32 = 0.06;
    pub const OFF_MOST: f32 = 0.22;
    /// It sets down ahead of its place by this much, at low speed by so many seconds of the way.
    pub const AHEAD: f32 = 0.075;
    pub const AHEAD_FROM: f32 = 0.25;
    pub const AHEAD_S: f32 = 0.25;
    /// and beside it by up to this.
    pub const VARIES: f32 = 0.012;
    /// Feeling for the ground: this near is touching it, this far down at most, and the longest move up and down.
    pub const TOUCHES: f32 = 0.006;
    pub const FEELS_DOWN: f32 = 0.27;
    pub const FEELS_BACK: f32 = 0.05;
    pub const FEELS_ON: f32 = 0.08;
    /// Over an edge it tries these shares of the way from the body to its place, each time going most of the
    /// distance to the nearest side.
    pub const CLASPS_AT: [f32; 3] = [1.0, 0.7, 0.45];
    pub const GOES: f32 = 0.9;
    /// A hold is good within this reach of the body and this near to touching.
    pub const REACHES: f32 = 0.34;
    pub const NEARLY: f32 = 0.02;
}

/// How the antennae and antennules trail, by eye.
mod whips {
    /// Bend from link to link, outwards, up and ahead: antennae, outer and inner branch of the antennules.
    pub const BOW: [[f32; 3]; 3] = [
        [0.050, -0.012, -0.115],
        [0.045, 0.010, -0.060],
        [0.060, 0.020, -0.035],
    ];
    /// How much more they bow when it swims.
    pub const SWEPT: f32 = 0.8;
    /// How much further each link of a dead one sinks.
    pub const SINKS: f32 = 0.30;
    /// How quickly the first link comes along (1/s), and how much later each further one does.
    pub const RATE: f32 = 40.0;
    pub const LATER: f32 = 0.7;
    /// Distance they keep from the ground, and a dead one.
    pub const GAP: f32 = 0.05;
    pub const GAP_LIMP: f32 = 0.008;
    /// The most that one link bends against the one before, and in a dead one.
    pub const FOLDS: f32 = 0.30;
    pub const FOLDS_LIMP: f32 = 0.9;
}

/// What the animal is doing.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    /// Point on the ground under it, the normal there and where it heads.
    pub pos: V3,
    pub normal: V3,
    pub heading: V3,
    pub length_m: f32,
    pub dancing: bool,
    /// Fans the eggs under its tail.
    pub brooding: bool,
    /// Off the ground, driven by its swimmerets.
    pub swimming: bool,
    /// How far the tail is folded under the body in an escape, 0..1.
    pub fold: f32,
}

#[derive(Clone, Copy, Default)]
struct Foot {
    at: V3,
    from: V3,
    to: V3,
    /// Part of the step done; 1 = standing.
    step: f32,
}

/// Columns: `dir`, and `side` made square to it.
fn basis(dir: V3, side: V3) -> M3 {
    let d = normalize(dir);
    let s = normalize(sub(side, scale3(d, dot(side, d))));
    transpose([d, s, cross(d, s)])
}

/// The shortest turn that brings the unit vector `a` to `b`.
fn turn_to(a: V3, b: V3) -> M3 {
    let axis = cross(a, b);
    let s = length(axis);
    if s < 1e-6 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    mat_mul(basis(b, axis), transpose(basis(a, axis)))
}

pub struct Rig {
    pub time: f32,
    known: bool,
    feet: [Foot; FEET],
    up: V3,
    last_pos: V3,
    velocity: V3,
    /// Of the body over where the ground was said to be.
    lift: f32,
    dance: f32,
    sway_phase: f32,
    /// How much it swims, 0..1.
    swim: f32,
    beat: f32,
    /// Whips sink to the ground.
    limp: bool,
    /// Points along each whip.
    whips: [[V3; LINKS + 1]; WHIPS],
}

impl Rig {
    /// `seed` keeps animals from moving in step.
    pub fn new(seed: u32) -> Self {
        Self {
            time: own_time(seed),
            known: false,
            feet: [Foot::default(); FEET],
            up: [0.0, 1.0, 0.0],
            last_pos: [0.0; 3],
            velocity: [0.0; 3],
            lift: 0.0,
            dance: 0.0,
            sway_phase: 0.0,
            swim: 0.0,
            beat: 0.0,
            limp: false,
            whips: [[[0.0; 3]; LINKS + 1]; WHIPS],
        }
    }

    /// Where the feet stand (or swing) now.
    pub fn feet(&self) -> [V3; FEET] {
        self.feet.map(|f| f.at)
    }

    /// Move on by `dt` seconds and return a quaternion and a shift per bone. `ground` is the
    /// distance (m) to the nearest solid thing.
    pub fn advance(&mut self, d: &Drive, ground: &dyn Fn(V3) -> f32, dt: f32) -> [[f32; 8]; BONES] {
        let len = d.length_m;
        let jumped = length(sub(d.pos, self.last_pos))
            > if d.swimming {
                follow::JUMPS_SWIMMING
            } else {
                follow::JUMPS
            } * len;
        let fresh = !self.known || jumped;
        self.known = true;
        self.time += dt;
        let t = self.time;
        if fresh {
            self.up = d.normal;
            self.velocity = [0.0; 3];
            self.lift = 0.0;
        } else if dt > 0.0 {
            let v = scale3(sub(d.pos, self.last_pos), 1.0 / dt);
            self.velocity = lerp3(self.velocity, v, 1.0 - (-follow::VELOCITY * dt).exp());
        }
        self.last_pos = d.pos;
        let soft = |rate: f32| if fresh { 1.0 } else { 1.0 - (-rate * dt).exp() };
        self.up = normalize(lerp3(self.up, d.normal, soft(follow::UP)));
        self.beat = (self.beat + TAU * lerp(FANS_PER_S, BEATS_PER_S, self.swim) * dt) % TAU;
        let afloat = if d.swimming { 1.0 } else { 0.0 };
        self.swim = lerp(self.swim, afloat, soft(follow::SWIM));
        let pace = length(self.velocity) / len;
        let dance = if d.dancing && pace < STANDS { 1.0 } else { 0.0 };
        self.dance = lerp(self.dance, dance, soft(follow::DANCE));
        self.sway_phase = (self.sway_phase + TAU * SWAYS_PER_S * dt) % (8.0 * PI);

        // Frame on the ground: columns right, up, ahead
        let up = self.up;
        let ahead = normalize(sub(d.heading, scale3(up, dot(d.heading, up))));
        let stand = transpose([cross(up, ahead), up, ahead]);
        self.walk(d, stand, ground, dt, fresh);

        // Its height follows the feet
        let height = (0..FEET)
            .map(|i| dot(sub(self.feet[i].at, d.pos), up).clamp(-FOOT_HIGH * len, FOOT_HIGH * len))
            .sum::<f32>()
            / FEET as f32;
        let height = if d.swimming { 0.0 } else { height };
        self.lift = lerp(self.lift, height, soft(follow::LIFT));

        // The dance: the body sways and leans over planted feet, the head a little ahead of the
        // tail, now wide, now narrow
        let wide = self.dance * (0.80 + 0.20 * (0.25 * self.sway_phase).sin());
        let sway = wide * self.sway_phase.sin();
        // Up and down, idly and in the dance, and the hurry of its steps
        let breath = 0.006 * (t * 1.7).sin() + 0.008 * (t * 0.43).sin();
        let bob = 0.014 * wide * (2.0 * self.sway_phase).cos();
        let waddle = (1.0 - self.swim) * (pace / WALK).min(1.0) * 0.010 * (t * 9.0).sin();
        let shift = [
            SWAY * sway + waddle + 0.006 * (t * 0.31).sin(),
            STAND + breath + bob - 0.012 * wide,
            0.008 * (t * 0.27).sin(),
        ];
        // Rolled a little and tipped over by the folding tail
        let fold = d.fold;
        let lean = mat_mul(
            rot_z(-0.24 * sway + 0.5 * fold),
            mat_mul(
                rot_y(0.16 * wide * (self.sway_phase + 0.6).sin()),
                rot_x(0.03 * (t * 0.37).sin() + 0.7 * fold),
            ),
        );
        let body = Bone {
            turn: mat_mul(stand, lean),
            shift: add(
                add(d.pos, scale3(up, self.lift)),
                mat_vec(stand, scale3(shift, len)),
            ),
        };

        let mut out = [body; BONES];
        self.bend_tail(&mut out, wide, d.brooding, fold, len);
        if d.swimming {
            self.tuck_feet(&body, len, soft(follow::TUCKED));
        }
        for i in 0..FEET {
            let k = i + FIRST_FOOT;
            let seg = plant_leg(&body, k, self.feet[i].at, up, len);
            out[LEG_BONES + 3 * k..LEG_BONES + 3 * k + 3].copy_from_slice(&seg);
        }
        self.busy_limbs(&mut out, wide, len);
        self.trail_whips(&mut out, wide, ground, dt, fresh, len);
        out.map(|b| b.packed())
    }

    /// Bones of an empty shell or a dead animal lying on its side.
    pub fn fallen(d: &Drive, seed: u32, ground: &dyn Fn(V3) -> f32) -> [[f32; 8]; BONES] {
        let mut rig = Rig::new(seed);
        let len = d.length_m;
        rig.limp = true;
        rig.up = normalize(d.normal);
        let up = d.normal;
        let ahead = normalize(sub(d.heading, scale3(up, dot(d.heading, up))));
        let stand = transpose([cross(up, ahead), up, ahead]);
        let side = if seed % 2 == 0 { 1.0 } else { -1.0 };
        let body = Bone {
            turn: mat_mul(stand, mat_mul(rot_z(FALLEN * side), rot_x(0.05))),
            shift: add(
                add(d.pos, scale3(up, FALLEN_Y * len)),
                scale3(cross(up, ahead), 0.08 * side * len),
            ),
        };
        let mut out = [body; BONES];
        rig.bend_tail(&mut out, 0.0, false, 0.0, len);
        for i in 0..LEGS {
            let joints = leg_joints(i);
            // Each folded a bit differently
            let own = 1.7 * i as f32 + seed as f32;
            let fold = if i % 2 == 0 { 1.0 } else { -1.0 };
            let turns = [
                rot_z(-fold * (0.35 + 0.15 * own.sin())),
                rot_z(-fold * (0.45 + 0.20 * (own * 1.9).sin())),
                rot_z(-fold * 0.3),
            ];
            let mut bone = body;
            for (k, r) in turns.iter().enumerate() {
                bone = bone.bent(*r, joints[k], len);
                out[LEG_BONES + 3 * i + k] = bone;
            }
        }
        rig.trail_whips(&mut out, 0.0, ground, 0.0, true, len);
        out.map(|b| b.packed())
    }

    /// Legs drawn up under the body and trailing.
    fn tuck_feet(&mut self, body: &Bone, len: f32, ease: f32) {
        /// Height of the feet, how far behind their standing place, and how far they trail at most.
        const TUCKED_Y: f32 = -0.155;
        const TUCKED_BACK: f32 = 0.16;
        const TRAILS: f32 = 0.12;
        for i in 0..FEET {
            let tip = leg_joints(i + FIRST_FOOT)[3];
            let kick = 0.012 * (self.time * 5.0 + 1.3 * i as f32).sin();
            let place = body.at([0.5 * tip[0], TUCKED_Y + kick, tip[2] - TUCKED_BACK], len);
            // It must not lag behind a fast swimmer
            let off = scale3(sub(self.feet[i].at, place), 1.0 - ease);
            let short = (TRAILS * len / length(off).max(1e-9)).min(1.0);
            let at = add(place, scale3(off, short));
            self.feet[i] = Foot {
                at,
                from: at,
                to: at,
                step: 1.0,
            };
        }
    }

    fn walk(&mut self, d: &Drive, stand: M3, ground: &dyn Fn(V3) -> f32, dt: f32, fresh: bool) {
        use step::*;
        let len = d.length_m;
        let up = self.up;
        let find = |p: V3| {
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
                let mut q = lerp3(d.pos, p, near);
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
                if length(sub(q, d.pos)) < REACHES * len && ground(q).abs() < NEARLY * len {
                    return q;
                }
            }
            q
        };
        let pace = length(self.velocity) / len;
        let lead = scale3(self.velocity, (AHEAD / pace.max(AHEAD_FROM)).min(AHEAD_S));
        for i in 0..FEET {
            let mut rest = leg_joints(i + FIRST_FOOT)[3];
            // Every step lands a bit differently
            let vary = |k: f32| VARIES * ((self.time * 0.7 + 2.4 * i as f32) * k).sin();
            rest = [rest[0] + vary(1.0), 0.0, rest[2] + vary(1.7)];
            let home = add(d.pos, mat_vec(stand, scale3(rest, len)));
            if fresh {
                let at = find(home);
                self.feet[i] = Foot {
                    at,
                    from: at,
                    to: at,
                    step: 1.0,
                };
                continue;
            }
            if d.swimming {
                continue;
            }
            let foot = self.feet[i];
            if foot.step < 1.0 {
                let step = (foot.step + dt / STEP_S).min(1.0);
                let s = smoothstep(0.0, 1.0, step);
                let high = HIGH * len * (PI * step).sin();
                self.feet[i].step = step;
                self.feet[i].at = add(lerp3(foot.from, foot.to, s), scale3(up, high));
                continue;
            }
            let off = sub(home, foot.at);
            let off = length(sub(off, scale3(up, dot(off, up)))) / len;
            // Neighbours wait for each other: the one across, and those before and behind
            let up_now = |k: usize| self.feet[k].step < 1.0;
            let wait =
                up_now(i ^ 1) || (i >= 2 && up_now(i - 2)) || (i + 2 < FEET && up_now(i + 2));
            let limit = if pace > WALKS { OFF_WALKING } else { OFF };
            if (off > limit && !wait) || off > OFF_MOST {
                self.feet[i].from = foot.at;
                self.feet[i].to = find(add(home, lead));
                self.feet[i].step = 0.0;
            }
        }
    }

    /// The hump of the tail, and the swimmerets under it.
    fn bend_tail(&self, out: &mut [Bone; BONES], wide: f32, brooding: bool, fold: f32, len: f32) {
        let t = self.time;
        /// Bend of each tail segment at rest, and folded under the body.
        const BEND: [f32; TAIL_BONES] = [0.10, 0.02, -0.26, -0.30, -0.16, 0.02, 0.22];
        const FOLDED: f32 = -0.52;
        /// Share of the bend that goes when it swims.
        const STRETCHED: f32 = 0.55;
        // Held out straight in the water
        let curl = 1.0 - STRETCHED * self.swim
            + 0.10 * (t * 0.33).sin()
            + if brooding { 0.08 } else { 0.0 };
        for k in 1..=TAIL_BONES {
            // The tail lags behind the sway
            let swing = -0.045 * wide * (self.sway_phase - 0.35 * k as f32).sin();
            let r = mat_mul(rot_y(swing), rot_x(lerp(BEND[k - 1] * curl, FOLDED, fold)));
            out[k] = out[k - 1].bent(r, tail_joint(k), len);
        }
        // They beat in a wave from the back forwards, to fan the eggs or now and then
        let pace = (length(self.velocity) / len / WALK).min(1.0);
        let idle = smoothstep(0.5, 0.9, (t * 0.21).sin());
        let fan = (0.7 * idle + pace + if brooding { 0.6 } else { 0.0 }).min(1.0);
        for i in 0..SWIMMERETS {
            let k = i / 2;
            let beat = (self.beat + 1.1 * k as f32).sin();
            // Folded back at rest
            let rest = lerp(0.55 - 0.18 * fan, 0.12, self.swim);
            let r = rot_x(rest + fan * lerp(BEAT[0], BEAT[1], self.swim) * beat);
            out[SWIM_BONES + i] = out[k + 1].bent(r, swimmeret(i).0, len);
        }
    }

    /// Claws pick and wipe, maxillipeds comb.
    fn busy_limbs(&self, out: &mut [Bone; BONES], wide: f32, len: f32) {
        let t = self.time;
        let body = out[0];
        let mut chain = |first: usize, joints: &[V3], turns: &[M3]| {
            let mut bone = body;
            for (k, r) in turns.iter().enumerate() {
                bone = bone.bent(*r, joints[k], len);
                out[first + k] = bone;
            }
        };
        for i in 0..FIRST_FOOT {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let own = t + 1.9 * i as f32;
            // Turns and bends of the three joints, by eye. Bouts of feeling about, the two sides out of step
            let busy = 0.25 + 0.75 * smoothstep(-0.2, 0.6, (own * 0.47).sin());
            let pick = busy * (own * 3.1).sin();
            let reach = busy * (own * 1.3).sin();
            let far = if i / 2 == 0 { 0.6 } else { 1.0 };
            let turns = [
                mat_mul(rot_y(side * 0.22 * far * reach), rot_x(-0.12 * far * pick)),
                rot_x(0.30 * far * (own * 3.1 + 0.8).sin() * busy),
                rot_x(0.45 * (own * 3.1 + 1.6).sin() * busy),
            ];
            chain(LEG_BONES + 3 * i, &leg_joints(i), &turns);
        }
        for i in 0..2 {
            let own = t * 1.1 + 2.3 * i as f32;
            // A dancer also rocks its pale front limbs back and forth, fast
            let rock = TAU * ROCKS_PER_S * t + PI * i as f32;
            let side = if i == 0 { 1.0 } else { -1.0 };
            let turns = [
                mat_mul(
                    rot_y(side * 0.07 * own.sin()),
                    rot_x(0.08 * (own * 1.7).sin() + 0.30 * wide * rock.sin()),
                ),
                rot_x(0.16 * (own * 1.7 + 0.7).sin()),
            ];
            chain(JAW_BONES + 2 * i, &jaw_joints(i == 0), &turns);
        }
    }

    fn trail_whips(
        &mut self,
        out: &mut [Bone; BONES],
        wide: f32,
        ground: &dyn Fn(V3) -> f32,
        dt: f32,
        fresh: bool,
        len: f32,
    ) {
        let t = self.time;
        let body = out[0];
        use whips::*;
        for i in 0..WHIPS {
            let (base, long, dir) = whip(i);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let link = long * len / LINKS as f32;
            let own = t + 2.7 * i as f32;
            // They search about, each on its own; a dancer whips them
            let look = 0.20 * (own * 0.61).sin() + 0.10 * (own * 1.73).sin();
            let nod = 0.14 * (own * 0.47 + 1.0).sin() + 0.08 * (own * 1.31).sin();
            let lash = wide * 0.18 * (2.0 * self.sway_phase + 1.1 * i as f32).sin();
            let aim = mat_mul(rot_y(look + lash), rot_x(nod));
            let mut way = mat_vec(aim, dir);
            // And bow outwards and back under the drag of the water
            let [aside, up, ahead] = BOW[i / 2];
            let bow = [aside * side, up, ahead];
            let old = self.whips[i];
            // Swept back by the swim
            let bow = scale3(bow, 1.0 + SWEPT * self.swim);
            let mut at = body.at(base, len);
            let mut before = mat_vec(body.turn, way);
            self.whips[i][0] = at;
            for k in 0..LINKS {
                let wave = 0.05 * (own * 1.9 - 0.8 * k as f32).sin();
                way = normalize(add(way, add(bow, [wave, 0.6 * wave, 0.0])));
                let mut aim = mat_vec(body.turn, way);
                if self.limp {
                    aim = normalize(sub(aim, scale3(self.up, SINKS * (k + 1) as f32)));
                }
                let mut to = add(at, scale3(aim, link));
                if !fresh {
                    // The tips come last
                    let rate = RATE / (1.0 + LATER * k as f32);
                    to = lerp3(old[k + 1], to, 1.0 - (-rate * dt).exp());
                }
                let gap = if self.limp { GAP_LIMP } else { GAP } * len;
                for _ in 0..2 {
                    let near = ground(to);
                    if near >= gap {
                        break;
                    }
                    let slope: V3 = std::array::from_fn(|a| {
                        let mut q = to;
                        q[a] += SLOPE_M;
                        ground(q) - near
                    });
                    to = add(to, scale3(normalize(slope), gap - near));
                }
                // Stiff bristles: they bow, but never fold
                let along = normalize(sub(to, at));
                let ahead = dot(along, before);
                let limit: f32 = if self.limp { FOLDS_LIMP } else { FOLDS };
                let along = if ahead < limit.cos() {
                    let aside = normalize(sub(along, scale3(before, ahead)));
                    add(scale3(before, limit.cos()), scale3(aside, limit.sin()))
                } else {
                    along
                };
                before = along;
                let next = add(at, scale3(along, link));
                let turn = mat_mul(turn_to(mat_vec(body.turn, dir), along), body.turn);
                let rest = add(base, scale3(dir, long * k as f32 / LINKS as f32));
                out[WHIP_BONES + LINKS * i + k] = Bone {
                    turn,
                    shift: sub(at, mat_vec(turn, scale3(rest, len))),
                };
                at = next;
                self.whips[i][k + 1] = at;
            }
        }
    }
}

/// Bones of walking leg `i`, from its base on the body to a foot on the ground.
fn plant_leg(body: &Bone, i: usize, foot: V3, up: V3, len: f32) -> [Bone; 3] {
    /// How far out the last segment leans, and the knee, against upright.
    const SLANT: f32 = 0.33;
    const KNEE_OUT: f32 = 0.35;
    /// The leg is never quite straight (share of the length of its first two segments).
    const STRAIGHT: f32 = 0.985;
    let rest = leg_joints(i).map(|p| scale3(p, len));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(b: &[f32; 8], x: V3, len: f32) -> V3 {
        let (q, w) = ([b[0], b[1], b[2]], b[3]);
        let x = scale3(x, len);
        let c = add(cross(q, x), scale3(x, w));
        add(add(x, scale3(cross(q, c), 2.0)), [b[4], b[5], b[6]])
    }

    fn drive(x: f32, dancing: bool) -> Drive {
        Drive {
            pos: [x, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            heading: [1.0, 0.0, 0.0],
            length_m: 0.045,
            dancing,
            brooding: false,
            swimming: false,
            fold: 0.0,
        }
    }

    /// Legs and whips hold together at their joints, wherever the animal walks.
    #[test]
    fn joints_stay_joined_while_it_walks() {
        let ground = |p: V3| p[1] - 0.002 * (p[0] * 300.0).sin() * (p[2] * 250.0).cos();
        let mut rig = Rig::new(3);
        let (len, dt) = (0.045, 1.0 / 60.0);
        for f in 0..900 {
            let x = 0.35 * len * dt * f.min(600) as f32;
            let bones = rig.advance(&drive(x, f > 600), &ground, dt);
            assert!(bones.iter().flatten().all(|v| v.is_finite()));
            for i in 0..LEGS {
                let j = leg_joints(i);
                let b = LEG_BONES + 3 * i;
                for (k, before) in [(0, 0), (1, b), (2, b + 1)] {
                    let gap = sub(
                        moved(&bones[b + k], j[k], len),
                        moved(&bones[before], j[k], len),
                    );
                    assert!(
                        length(gap) < 0.02 * len,
                        "leg {i} joint {k} at {f}: {gap:?}"
                    );
                }
            }
            for i in 0..FEET {
                let tip = leg_joints(i + FIRST_FOOT)[3];
                let at = moved(&bones[LEG_BONES + 3 * (i + FIRST_FOOT) + 2], tip, len);
                assert!(length(sub(at, rig.feet[i].at)) < 0.05 * len);
                assert!(ground(at) > -0.02 * len);
            }
            for i in 0..WHIPS {
                let (at, long, dir) = whip(i);
                for k in 1..LINKS {
                    let j = add(at, scale3(dir, long * k as f32 / LINKS as f32));
                    let b = WHIP_BONES + LINKS * i + k;
                    let gap = sub(moved(&bones[b], j, len), moved(&bones[b - 1], j, len));
                    assert!(length(gap) < 0.01 * len);
                }
            }
        }
    }

    /// On a knob smaller than its stance it clasps the sides, and no foot hangs in the water.
    #[test]
    fn feet_find_the_sides_of_a_knob() {
        let len = 0.045;
        let knob = |p: V3| length([p[0], p[1] + 0.012, p[2]]) - 0.012;
        let mut rig = Rig::new(5);
        for _ in 0..120 {
            rig.advance(&drive(0.0, false), &knob, 1.0 / 60.0);
        }
        for f in rig.feet.iter().filter(|f| f.step >= 1.0) {
            assert!(
                knob(f.at).abs() < 0.03 * len,
                "{:?} is {} m off",
                f.at,
                knob(f.at)
            );
        }
    }

    /// Feet do not slide: a standing foot keeps its place, walking or dancing.
    #[test]
    fn feet_stay_planted_and_the_dancer_sways() {
        let mut rig = Rig::new(1);
        let (len, dt) = (0.045, 1.0 / 60.0);
        let mut steps = 0;
        for f in 0..600 {
            let before = rig.feet;
            rig.advance(&drive(0.35 * len * dt * f as f32, false), &|p| p[1], dt);
            for (a, b) in before.iter().zip(&rig.feet) {
                if f > 0 && a.step >= 1.0 && b.step >= 1.0 {
                    assert_eq!(a.at, b.at);
                }
                steps += (a.step >= 1.0 && b.step < 1.0) as u32;
            }
        }
        assert!((60..260).contains(&steps), "{steps} steps in 10 s");
        let stop = 0.35 * len * dt * 600.0;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for f in 0..600 {
            let b = rig.advance(&drive(stop, true), &|p| p[1], dt);
            if f > 240 {
                // It heads along x: sideways is z
                let z = moved(&b[0], [0.0; 3], len)[2];
                (lo, hi) = (lo.min(z), hi.max(z));
            }
        }
        assert!(hi - lo > 0.15 * len, "sway {}", (hi - lo) / len);
    }
}
