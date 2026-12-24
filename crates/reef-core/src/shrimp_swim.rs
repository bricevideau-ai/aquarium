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

use crate::urchin::{cross, dist, normalize, tangent};

type V3 = [f32; 3];

/// Swimming speed (body lengths per second; the shrimp above did 2.2) and how soon it is reached.
const LENGTHS_S: f32 = 1.7;
const PICK_UP: f32 = 5.0;
/// Room (m) it keeps to rock, sand and glass on the way.
const ROOM_M: f32 = 0.014;
/// It comes down over this distance (m).
const LANDING_M: f32 = 0.04;
/// Furthest swim (m).
pub(crate) const FAR_M: f32 = 0.35;

/// A flick carries it this far (m), slowing down with this time constant (s): 1.2 m/s at first.
const FLICK_M: f32 = 0.12;
const FLICK_S: f32 = 0.10;
const GLIDE_S: f32 = 0.35;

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
        let surface = tank.water_surface_y - 0.015 - q[1];
        let open = field.eval_rock_sdf(q).min(sand).min(surface).min(walls);
        let among = self.corals.iter().any(|c| {
            let up = q[1] - c[1];
            let aside = |p: V3| (p[0] - c[0]).hypot(p[2] - c[2]);
            // One that stands among corals may leave them, but not go deeper in
            let keep = ends.iter().fold(0.025_f32, |m, e| m.min(0.95 * aside(*e)));
            (0.0..0.12).contains(&up) && aside(q) < keep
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
        [0.35, 0.6, 0.9, 1.3].into_iter().find_map(|arch| {
            let h = 0.015 + arch * gap;
            // Away from the rock, and a little up
            let lift = |n: V3| normalize([n[0], n[1] + 0.35, n[2]]);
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
            let clear = (1..32).all(|i| {
                let q = swim.at(i as f32 / 32.0);
                self.room(q, [from, to]) > ROOM_M.min(0.6 * dist(q, from)).min(0.6 * dist(q, to))
            });
            clear.then_some(swim)
        })
    }

    /// Backwards, away from `fright`, as far as there is room.
    pub(crate) fn flick(&self, from: V3, up: V3, heading: V3, fright: V3, home: V3) -> Swim {
        let away = tangent(up, std::array::from_fn(|k| from[k] - fright[k]));
        let way = normalize(std::array::from_fn(|k| {
            0.5 * away[k] - 0.7 * heading[k] + 0.7 * up[k]
        }));
        let mut reach = 0.0;
        for i in 1..=24 {
            let r = FLICK_M * i as f32 / 24.0;
            let q = std::array::from_fn(|k| from[k] + r * way[k]);
            if self.room(q, [from, home]) < ROOM_M.min(0.5 * r) {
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
        let mut swim = Self {
            course,
            u: 0.0,
            length_m: 0.0,
            speed: 0.0,
            landing,
            flick: None,
            from: course[0],
        };
        swim.length_m = (0..32)
            .map(|i| dist(swim.at(i as f32 / 32.0), swim.at((i + 1) as f32 / 32.0)))
            .sum::<f32>()
            .max(1e-4);
        swim
    }

    /// The straight way down, when nothing better is open.
    pub(crate) fn straight(from: V3, to: V3, landing: V3) -> Self {
        let part = |t: f32| std::array::from_fn(|k| from[k] + t * (to[k] - from[k]));
        Self::new([from, part(0.33), part(0.67), to], landing)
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

    /// How far the tail is folded under the body, 0..1: shut in 35 ms, then open again.
    pub fn fold(&self) -> f32 {
        let Some((_, _, t)) = self.flick else {
            return 0.0;
        };
        let open = ((t - 0.06) / 0.16).clamp(0.0, 1.0);
        (t / 0.035).min(1.0) * (1.0 - open * open * (3.0 - 2.0 * open))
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
        let want = LENGTHS_S * length_m * (0.3 + left / 0.03).min(1.0);
        self.speed += (want - self.speed) * (1.0 - (-PICK_UP * dt).exp());
        let slope = self.slope(self.u);
        let steep = dist(slope, [0.0; 3]).max(0.2 * self.length_m);
        self.u = (self.u + self.speed * dt / steep).min(1.0);
        *pos = self.at(self.u);

        // Level in the water, nose a little up or down the slope; square to the ground at the end
        let level = tangent([0.0, 1.0, 0.0], slope);
        let pitch = normalize(std::array::from_fn(|k| {
            level[k] + if k == 1 { 0.5 * slope[1] / steep } else { 0.0 }
        }));
        let right = cross([0.0, 1.0, 0.0], pitch);
        let level_up = normalize(cross(pitch, right));
        let near = (1.0 - left / LANDING_M).clamp(0.0, 1.0);
        let ease = 1.0 - (-6.0 * dt).exp();
        *up = normalize(std::array::from_fn(|k| {
            let to = level_up[k] + near * (self.landing[k] - level_up[k]);
            up[k] + ease * (to - up[k])
        }));
        // Turn round the shorter way, also from dead astern
        let side = cross(*up, *heading);
        let ahead = tangent(*up, pitch);
        let cos: f32 = (0..3).map(|k| ahead[k] * heading[k]).sum();
        let sin: f32 = (0..3).map(|k| ahead[k] * side[k]).sum();
        let turn = sin.atan2(cos).clamp(-5.0 * dt, 5.0 * dt) * (1.0 - 0.7 * near);
        *heading = tangent(
            *up,
            std::array::from_fn(|k| heading[k] * turn.cos() + side[k] * turn.sin()),
        );
        self.u < 0.999
    }
}
