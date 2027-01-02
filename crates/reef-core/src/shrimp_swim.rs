//! How the viewer's shrimps leave the ground: short swims from one place to another, driven by the
//! swimmerets, and the backwards tail flick of a frightened one.
//!
//! Only the viewer moves shrimps at this pace; in the simulation's own steps they get about on
//! foot. A shrimp in the water already counts as being where it will land.
//!
//! Sources: about 7 cm/s for a 31 mm *Palaemon vulgaris* swimming steadily (Lou et al. 2024, marsh
//! grass shrimp); tail flicks of 0.4-1.1 m/s on average in *Crangon crangon* of 11-69 mm
//! (Arnott, Neil & Ansell 1998) and some 15 cm covered with the glide in *Pandalus danae*
//! (Daniel & Meyhofer 1989). None of these measured *Lysmata*.

use reef_procgen::BakedAquascape;

use crate::vec3::{closing, cross, dist, normalize, tangent, V3};

/// Swimming speed (body lengths per second; the shrimp above did 2.2) and how soon it is reached.
const LENGTHS_S: f32 = 1.7;
const PICK_UP: f32 = 5.0;
/// Room (m) it keeps to rock, sand and glass on the way.
const ROOM_M: f32 = 0.014;
/// It comes down over this distance (m), and slows down over the last `SLOWS_M`, to this share of its speed.
const LANDING_M: f32 = 0.04;
const SLOWS_M: f32 = 0.03;
const LANDS: f32 = 0.3;
/// How fast it tilts (1/s) and turns (rad/s), and how much less it turns as it lands. Its nose follows this share
/// of the slope of its way.
const TILT: f32 = 6.0;
const TURN: f32 = 5.0;
const TURN_LESS: f32 = 0.7;
const PITCH: f32 = 0.5;
/// The water counts as this much shallower (m).
const SURFACE_M: f32 = 0.015;
/// It keeps this far from corals, which count as this high (m). One that stands among them may leave them, but not
/// go deeper in: nearer than this share of the distance it starts or lands at.
const CORAL_M: f32 = 0.025;
const CORAL_HIGH_M: f32 = 0.12;
const CORAL_KEEP: f32 = 0.95;
/// Its way is an arch, away from the ground it leaves and lands on and a little up. How high arches are, for each
/// metre between their ends, the lowest first, and at least (m).
const ARCHES: [f32; 4] = [0.35, 0.6, 0.9, 1.3];
const LEAST_ARCH_M: f32 = 0.015;
const UPWARD: f32 = 0.35;
/// Near its ends the room may be less: this share of the distance to them.
const NEAR_ENDS: f32 = 0.6;
/// Pieces that a way is divided into to look at it and to measure it.
const PIECES: usize = 32;
/// Where the middle points of a straight way are.
const THIRDS: [f32; 2] = [0.33, 0.67];
/// Where its way hardly gets on, it counts as this steep, relative to its length.
const LEAST_SLOPE: f32 = 0.2;
/// It has landed when this much of its way is behind it.
const THERE: f32 = 0.999;
/// Furthest swim (m).
pub(crate) const FAR_M: f32 = 0.35;

/// A flick carries it this far (m), slowing down with this time constant (s): 1.2 m/s at first.
const FLICK_M: f32 = 0.12;
const FLICK_S: f32 = 0.10;
const GLIDE_S: f32 = 0.35;
mod flick {
    /// Where it goes: away from what frightened it, backwards, and up.
    pub const AWAY: f32 = 0.5;
    pub const BACKWARDS: f32 = 0.7;
    pub const UP: f32 = 0.7;
    /// Points on the way at which it looks for room; near the start less is enough: this share of the distance.
    pub const LOOKS: usize = 24;
    pub const NEAR_START: f32 = 0.5;
    /// The tail is folded after this time, starts to open at the next, and takes this long to open (s).
    pub const FOLDS_S: f32 = 0.035;
    pub const OPENS_S: f32 = 0.06;
    pub const OPENING_S: f32 = 0.16;
}

/// On the way through the water.
#[derive(Clone, Debug)]
pub struct Swim {
    /// Bezier curve from where it leaves to where it lands, how far along it is (0..1), and the
    /// curve's length (m).
    course: [V3; 4],
    u: f32,
    length_m: f32,
    speed: f32,
    landing: V3,
    /// Set while it still shoots backwards: which way, how far, and for how long already.
    flick: Option<(V3, f32, f32)>,
    from: V3,
}

/// What is in the way.
pub(crate) struct Water<'a> {
    pub baked: &'a BakedAquascape,
    /// Ground that corals stand on.
    pub corals: &'a [V3],
}

impl Water<'_> {
    /// Room (m) around `q` on the way between `ends`.
    fn room(&self, q: V3, ends: [V3; 2]) -> f32 {
        let field = &self.baked.field;
        let tank = &field.tank;
        let walls = q[0]
            .min(tank.length_x - q[0])
            .min(q[2])
            .min(tank.depth_z - q[2]);
        let sand = q[1] - field.sand_height(q[0], q[2]);
        let surface = tank.water_surface_y - SURFACE_M - q[1];
        let open = field.eval_rock_sdf(q).min(sand).min(surface).min(walls);
        let among = self.corals.iter().any(|c| {
            let up = q[1] - c[1];
            let aside = |p: V3| (p[0] - c[0]).hypot(p[2] - c[2]);
            // One that stands among corals may leave them, but not go deeper in
            let keep = ends
                .iter()
                .fold(CORAL_M, |m, e| m.min(CORAL_KEEP * aside(*e)));
            (0.0..CORAL_HIGH_M).contains(&up) && aside(q) < keep
        });
        if among {
            0.0
        } else {
            open
        }
    }

    /// A way through open water, arching over what lies between.
    pub(crate) fn course(&self, from: V3, off: V3, to: V3, landing: V3) -> Option<Swim> {
        let gap = dist(from, to);
        if gap > FAR_M {
            return None;
        }
        // One that sets out from open water comes no nearer to the rock than this
        let leaves = NEAR_ENDS * self.room(from, [from, to]);
        ARCHES.into_iter().find_map(|arch| {
            let h = LEAST_ARCH_M + arch * gap;
            let lift = |n: V3| normalize([n[0], n[1] + UPWARD, n[2]]);
            let (a, b) = (lift(off), lift(landing));
            let swim = Swim::new(
                [
                    from,
                    std::array::from_fn(|k| from[k] + h * a[k]),
                    std::array::from_fn(|k| to[k] + h * b[k]),
                    to,
                ],
                landing,
            );
            let clear = (1..PIECES).all(|i| {
                let q = swim.at(i as f32 / PIECES as f32);
                self.room(q, [from, to])
                    > ROOM_M
                        .min(leaves.max(NEAR_ENDS * dist(q, from)))
                        .min(NEAR_ENDS * dist(q, to))
            });
            clear.then_some(swim)
        })
    }

    /// Backwards, away from `fright`, as far as there is room.
    pub(crate) fn flick(&self, from: V3, up: V3, heading: V3, fright: V3, home: V3) -> Swim {
        let away = tangent(up, std::array::from_fn(|k| from[k] - fright[k]));
        let way = normalize(std::array::from_fn(|k| {
            flick::AWAY * away[k] - flick::BACKWARDS * heading[k] + flick::UP * up[k]
        }));
        let mut reach = 0.0;
        for i in 1..=flick::LOOKS {
            let r = FLICK_M * i as f32 / flick::LOOKS as f32;
            let q = std::array::from_fn(|k| from[k] + r * way[k]);
            if self.room(q, [from, home]) < ROOM_M.min(flick::NEAR_START * r) {
                break;
            }
            reach = r;
        }
        let mut swim = Swim::new([from, from, home, home], up);
        swim.flick = Some((way, reach, 0.0));
        swim
    }
}

impl Swim {
    fn new(course: [V3; 4], landing: V3) -> Self {
        // Never no length at all
        const LEAST_M: f32 = 1e-4;
        let mut swim = Self {
            course,
            u: 0.0,
            length_m: 0.0,
            speed: 0.0,
            landing,
            flick: None,
            from: course[0],
        };
        swim.length_m = (0..PIECES)
            .map(|i| {
                dist(
                    swim.at(i as f32 / PIECES as f32),
                    swim.at((i + 1) as f32 / PIECES as f32),
                )
            })
            .sum::<f32>()
            .max(LEAST_M);
        swim
    }

    /// The straight way down, when nothing better is open.
    pub(crate) fn straight(from: V3, to: V3, landing: V3) -> Self {
        let part = |t: f32| std::array::from_fn(|k| from[k] + t * (to[k] - from[k]));
        Self::new([from, part(THIRDS[0]), part(THIRDS[1]), to], landing)
    }

    fn at(&self, u: f32) -> V3 {
        let v = 1.0 - u;
        let w = [v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u];
        std::array::from_fn(|k| (0..4).map(|i| w[i] * self.course[i][k]).sum())
    }

    fn slope(&self, u: f32) -> V3 {
        let v = 1.0 - u;
        let w = [3.0 * v * v, 6.0 * v * u, 3.0 * u * u];
        std::array::from_fn(|k| {
            (0..3)
                .map(|i| w[i] * (self.course[i + 1][k] - self.course[i][k]))
                .sum()
        })
    }

    pub fn flicking(&self) -> bool {
        self.flick.is_some()
    }

    /// How far the tail is folded under the body, 0..1: shut soon after it starts, then open again.
    pub fn fold(&self) -> f32 {
        let Some((_, _, t)) = self.flick else {
            return 0.0;
        };
        let open = ((t - flick::OPENS_S) / flick::OPENING_S).clamp(0.0, 1.0);
        (t / flick::FOLDS_S).min(1.0) * (1.0 - open * open * (3.0 - 2.0 * open))
    }

    /// Move on by `dt` seconds. Returns whether it is still in the water; for one whose flick is
    /// spent, a new course is due.
    pub(crate) fn advance(
        &mut self,
        pos: &mut V3,
        up: &mut V3,
        heading: &mut V3,
        length_m: f32,
        dt: f32,
    ) -> bool {
        if let Some((way, reach, t)) = &mut self.flick {
            *t += dt;
            let gone = *reach * (1.0 - (-*t / FLICK_S).exp());
            *pos = std::array::from_fn(|k| self.from[k] + gone * way[k]);
            return *t < GLIDE_S;
        }
        let left = (1.0 - self.u) * self.length_m;
        let want = LENGTHS_S * length_m * (LANDS + left / SLOWS_M).min(1.0);
        self.speed += (want - self.speed) * closing(PICK_UP, dt);
        let slope = self.slope(self.u);
        let steep = dist(slope, [0.0; 3]).max(LEAST_SLOPE * self.length_m);
        self.u = (self.u + self.speed * dt / steep).min(1.0);
        *pos = self.at(self.u);

        // Level in the water, nose a little up or down the slope; square to the ground at the end
        let level = tangent([0.0, 1.0, 0.0], slope);
        let pitch = normalize(std::array::from_fn(|k| {
            level[k]
                + if k == 1 {
                    PITCH * slope[1] / steep
                } else {
                    0.0
                }
        }));
        let right = cross([0.0, 1.0, 0.0], pitch);
        let level_up = normalize(cross(pitch, right));
        let near = (1.0 - left / LANDING_M).clamp(0.0, 1.0);
        let ease = closing(TILT, dt);
        *up = normalize(std::array::from_fn(|k| {
            let to = level_up[k] + near * (self.landing[k] - level_up[k]);
            up[k] + ease * (to - up[k])
        }));
        // Turn round the shorter way, also from dead astern
        let side = cross(*up, *heading);
        let ahead = tangent(*up, pitch);
        let cos: f32 = (0..3).map(|k| ahead[k] * heading[k]).sum();
        let sin: f32 = (0..3).map(|k| ahead[k] * side[k]).sum();
        let turn = sin.atan2(cos).clamp(-TURN * dt, TURN * dt) * (1.0 - TURN_LESS * near);
        *heading = tangent(
            *up,
            std::array::from_fn(|k| heading[k] * turn.cos() + side[k] * turn.sin()),
        );
        self.u < THERE
    }
}
