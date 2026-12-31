//! Where a fish hides, and the places where it spends the day ([`crate::fish_swim`]). The numbers are
//! assumed: they were chosen by how the places look in the viewer.

use reef_kernels::sdf_math::hash_u32;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::fish_chart::{all_ways, current, Chart, STEPS};
use crate::fish_swim::{Habit, Perch, Shelter, ROOM_M};
use crate::flow::FlowFieldCache;
use crate::random::Dice;
use crate::vec3::{add_scaled, dist, normalize, V3};

/// A hole must be this wide (m from its middle line to the rock).
pub(crate) const HOLE_ROOM_M: f32 = 0.0065;
/// How far around the hole a firefish feeds (m).
const RANGE_M: f32 = Habit::FIREFISH.range_m;

/// Its hole in the rock and the places over it where it feeds.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Territory {
    pub hole: V3,
    /// From the hole outwards, and a point in open water before it.
    pub out: V3,
    pub mouth: V3,
    pub places: Vec<V3>,
}

/// How much of the surroundings is `closed`, 0 to 1.
fn cover(closed: &[V3]) -> f32 {
    closed.len() as f32 / (STEPS - 1) as f32
}

/// The bed of a clownfish in the crown of a coral. Lengths without a unit are in body lengths.
mod bed {
    pub const SEED: u32 = 0x2f8e_91c3;
    /// It lies on the upper side (least y of the way to it from the middle of the crown). Beds that point up, and
    /// to the front, count more, and chance adds up to this.
    pub const UP: f32 = 0.2;
    pub const FRONT: f32 = 0.4;
    pub const CHANCE: f32 = 0.5;
    /// Looked for from this share of the radius of the crown outwards, in so many steps (m).
    pub const FROM: f32 = 0.7;
    pub const STEPS: i32 = 8;
    pub const STEP_M: f32 = 0.006;
    /// Room in it and before it, relative to what the fish keeps on its way.
    pub const ROOM: f32 = 0.8;
    pub const MOUTH_ROOM: f32 = 1.05;
    /// How far fishes lie apart.
    pub const APART: f32 = 0.35;
    /// The open water before it is looked for in these steps.
    pub const MOUTH_STEPS: std::ops::Range<i32> = 4..14;
    pub const MOUTH_STEP: f32 = 0.12;
    /// It looks to the front rather than straight out.
    pub const FACES_FRONT: f32 = 0.3;
    /// Room at the places where it spends the day, relative to what it keeps on its way.
    pub const PLACE_ROOM: f32 = 1.15;
}

/// A place to hide between the rocks. Lengths without a unit are in body lengths.
mod crevice {
    pub const SEED: u32 = 0x51ed_270b;
    /// Random places looked at, and no more than so many times the open cells there are.
    pub const LOOKS: usize = 2500;
    pub const LOOKS_PER_CELL: usize = 4;
    /// Those that live together hide within this distance (m), and all fishes this far apart.
    pub const TOGETHER_M: f32 = 0.20;
    pub const APART: f32 = 0.9;
    /// Half of its thickness: it lies there on edge, thinner than it is deep.
    pub const SNUG: f32 = 0.13;
    /// A side is closed if there is rock at one of these distances.
    pub const CLOSED: [f32; 3] = [0.25, 0.45, 0.65];
    /// How places compare. Closed sides count up to 1; a roof (y of the way to it) and being low in the water
    /// count this much, and chance adds up to the last.
    pub const ROOF_UP: f32 = 0.7;
    pub const ROOF: f32 = 0.25;
    pub const HIGH: f32 = 0.5;
    pub const CHANCE: f32 = 0.1;
    /// With this many found, those that are worse than the best by this much are not looked at closely.
    pub const ENOUGH: usize = 40;
    pub const WORSE: f32 = 0.2;
    /// The way out is about level (y), and the fish fits in along it, from tail to snout.
    pub const LEVEL: f32 = 0.6;
    pub const TAIL: f32 = 0.45;
    pub const SNOUT: f32 = 0.4;
    /// Room for its body, and on the way out, relative to `SNUG`.
    pub const BODY_ROOM: f32 = 0.7;
    pub const EXIT_ROOM: f32 = 0.9;
    /// The open water before it is looked for at these distances, with this much room relative to what the fish
    /// keeps on its way.
    pub const MOUTH: [f32; 4] = [0.5, 0.8, 1.1, 1.5];
    /// Rock is no nearer to the way out than this, looked at in such steps (m).
    pub const EXIT_ROCK_M: f32 = 0.005;
    pub const EDGE_M: f32 = 0.001;
    pub const MOUTH_ROOM: f32 = 1.05;
    /// So many are kept, and so many of the best looked at for how much of the open water they lead to.
    pub const KEPT: usize = 60;
    pub const TRIED: usize = 12;
    /// Room at the places where it spends the day, relative to what it keeps on its way.
    pub const PLACE_ROOM: f32 = 1.3;
}

/// A place to dive into the sand. Lengths without a unit are in body lengths.
mod bury {
    pub const SEED: u32 = 0x1b87_3593;
    pub const LOOKS: usize = 1500;
    /// How deep its middle lies: half of its height, and grains on top of that (m). As much sand is below it.
    pub const DEEP: f32 = 0.13;
    pub const COVER_M: f32 = 0.006;
    /// How far from the panes, so that it does not show through them: this and half of its length (m).
    pub const FROM_PANE_M: f32 = 0.015;
    /// Room to the rock under the sand and on the way down, and the least of it (m).
    pub const FROM_ROCK: f32 = 0.35;
    pub const SHAFT_M: f32 = 0.020;
    pub const SHAFT_STEPS: usize = 6;
    /// Rather near a rock: each metre from it counts this much, those beyond this distance all the same (m).
    pub const FAR_PER_M: f32 = 6.0;
    pub const FAR_M: f32 = 0.25;
    pub const CHANCE: f32 = 0.5;
    /// The open water over it is looked for in these steps.
    pub const MOUTH_STEPS: std::ops::Range<i32> = 2..14;
    pub const MOUTH_STEP: f32 = 0.10;
    pub const MOUTH_ROOM: f32 = 1.05;
    pub const PLACE_ROOM: f32 = 1.2;
    /// So many of the best are looked at for how much of the open water they lead to.
    pub const TRIED: usize = 12;
}

/// Where a fish spends the day. What each species likes ([`Habit::likes`]) counts up to 1 before its weight.
mod place {
    /// Random places looked at, and how many are kept.
    pub const LOOKS: usize = 1500;
    pub const MOST: usize = 12;
    /// A current is good from this speed on, and too strong from the next; it is worth nothing any more when it is
    /// faster by the last (m/s).
    pub const DRIFT_M_S: f32 = 0.03;
    pub const STRONG_M_S: f32 = 0.12;
    pub const TOO_STRONG_M_S: f32 = 0.10;
    /// Plenty of room (m).
    pub const OPEN_M: f32 = 0.10;
    /// What chance adds.
    pub const CHANCE: f32 = 0.6;
    /// How far they are apart, relative to the range of the species, and at most (m).
    pub const APART: f32 = 0.3;
    pub const APART_M: f32 = 0.07;
    /// The ground for one that rests on it is looked for this far below (m), and it starts this much higher than
    /// the room it needs.
    pub const DOWN_M: f32 = 0.15;
    pub const OVER: f32 = 1.05;
    /// The ground goes on to this many of four sides, no lower than this share of the room it needs.
    pub const HELD: f32 = 0.35;
    pub const HELD_SIDES: usize = 3;
    /// One that turns its belly to the rock stays this near to it, relative to the room it needs, with nothing else
    /// nearer than the rock by more than this (m).
    pub const BY_ROCK: f32 = 1.8;
    pub const ROCK_M: f32 = 0.002;
}

/// The hole of a firefish.
mod hole {
    /// The grid of places looked at (m), and up to which height.
    pub const STEP_M: f32 = 0.008;
    pub const HIGHEST_M: f32 = 0.24;
    /// How far from the hole of its mate (m). One without a mate looks everywhere.
    pub const FROM_KIN_M: std::ops::Range<f32> = 0.028..0.13;
    pub const NO_KIN_M: f32 = 0.08;
    /// Snug, but not too tight (m): a rough look at the cells of the chart first. The least is relative to
    /// `HOLE_ROOM_M`.
    pub const ROUGHLY_M: std::ops::Range<f32> = 0.004..0.022;
    pub const LEAST: f32 = 1.2;
    pub const WIDEST_M: f32 = 0.018;
    /// A side is closed if the rock is this near (m) at one of these distances (m).
    pub const CLOSED_M: [f32; 3] = [0.012, 0.022, 0.034];
    pub const CLOSED_NEAR_M: f32 = 0.002;
    /// At least this much of it is closed. A roof is rock right above it (y of the way to it).
    pub const LEAST_COVER: f32 = 0.35;
    pub const ROOF_UP: f32 = 0.9;
    /// How holes and their ways out compare: closed sides, a roof, looking to the front, being near the front.
    pub const COVER: f32 = 1.6;
    pub const ROOF: f32 = 0.4;
    pub const FACES_FRONT: f32 = 0.35;
    pub const FRONT: f32 = 0.45;
    /// The snout should not point at the sand, nor up steeper than this (y).
    pub const DOWN: f32 = 0.5;
    pub const UP: f32 = 0.3;
    pub const STEEP: f32 = 0.6;
    /// What chance adds.
    pub const CHANCE: f32 = 0.1;
    /// Tail and snout from its middle, in body lengths.
    pub const TAIL: f32 = 0.35;
    pub const SNOUT: f32 = 0.5;
    /// The open water before it is looked for at these distances (m), with this much of `ROOM_M`.
    pub const MOUTH_M: [f32; 3] = [0.05, 0.065, 0.08];
    pub const MOUTH_ROOM: f32 = 1.15;
    /// It has grown shut when less than this share of `HOLE_ROOM_M` is left on the way in.
    pub const SHUT: f32 = 0.7;
}
/// A clownfish without a coral is at home where the rock is this near, in body lengths.
const NEAR_ROCK: f32 = 0.65;

/// Where a firefish feeds, over its hole.
mod over_hole {
    pub const SEED: u32 = 0x3c6e_f372;
    pub const LOOKS: usize = 600;
    pub const MOST: usize = 5;
    /// How far from the mouth of the hole at least, how far below it at most, and the room around it (m).
    pub const LEAST_M: f32 = 0.02;
    pub const BELOW_M: f32 = 0.01;
    pub const ROOM_M: f32 = 0.026;
    /// It likes a current, but not to work hard against it: see `place`.
    pub const DRIFT_M_S: f32 = 0.03;
    pub const STRONG_M_S: f32 = 0.07;
    pub const TOO_STRONG_M_S: f32 = 0.05;
    /// How places compare, next to the current, which counts up to 1: room up to so much (m), each metre from
    /// the hole, the front of the tank, and chance.
    pub const OPEN: f32 = 0.4;
    pub const OPEN_M: f32 = 0.05;
    pub const FAR_PER_M: f32 = 3.0;
    pub const FRONT: f32 = 1.2;
    pub const CHANCE: f32 = 0.4;
    /// How far they are apart (m).
    pub const APART_M: f32 = 0.028;
}

/// How good a current of `v` is for catching what drifts by, 1 at best: from `good` on, less again beyond `strong`,
/// and nothing when it is faster by `too_strong` (m/s).
fn drift(v: f32, good: f32, strong: f32, too_strong: f32) -> f32 {
    (v / good).min(1.0) - ((v - strong) / too_strong).max(0.0)
}

impl Territory {
    /// A shelter and places to be for a fish `length_m` long. `kin` is where another of its species
    /// hides, `taken` where all other fishes do.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn settle(
        habit: &Habit,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        length_m: f32,
        kin: Option<V3>,
        taken: &[V3],
        seed: u32,
    ) -> Option<Self> {
        match habit.shelter {
            Shelter::Hole => Self::find(baked, flow, chart, length_m, kin, seed),
            Shelter::Crevice => {
                Self::crevice(habit, baked, flow, chart, length_m, kin, taken, seed)
            }
            Shelter::Host => Self::host(habit, baked, flow, chart, length_m, kin, taken, seed)
                .or_else(|| Self::crevice(habit, baked, flow, chart, length_m, kin, taken, seed)),
            Shelter::Sand | Shelter::Burrow => {
                Self::bury(habit, baked, flow, chart, length_m, kin, taken, seed).or_else(|| {
                    Self::crevice(habit, baked, flow, chart, length_m, kin, taken, seed)
                })
            }
        }
    }

    /// A bed among the soft tentacles of a coral, with that of its kin if there is one.
    #[allow(clippy::too_many_arguments)]
    fn host(
        habit: &Habit,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        length_m: f32,
        kin: Option<V3>,
        taken: &[V3],
        seed: u32,
    ) -> Option<Self> {
        let wide = habit.room_m(length_m);
        let mut dice = Dice(seed ^ bed::SEED);
        let mut hosts = chart.hosts.clone();
        if let Some(kin) = kin {
            let from = |h: &(V3, f32)| dist(h.0, kin) - h.1;
            hosts.sort_by(|a, b| from(a).total_cmp(&from(b)));
        }
        for (c, r) in hosts {
            let mut beds: Vec<(f32, V3, V3)> = Vec::new();
            for w in all_ways().filter(|w| w[1] > bed::UP) {
                let bed = (0..bed::STEPS)
                    .map(|k| add_scaled(c, w, bed::FROM * r + bed::STEP_M * k as f32))
                    .find(|b| chart.room_at(baked, *b) > bed::ROOM * wide);
                let score = w[1] + bed::FRONT * w[2] + bed::CHANCE * dice.roll();
                let free = |b: &V3| taken.iter().all(|t| dist(*t, *b) > bed::APART * length_m);
                beds.extend(bed.filter(free).map(|b| (score, b, w)));
            }
            beds.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, hole, w) in beds {
                let mouth = bed::MOUTH_STEPS
                    .map(|k| add_scaled(hole, w, bed::MOUTH_STEP * length_m * k as f32))
                    .find(|m| chart.room_at(baked, *m) > bed::MOUTH_ROOM * wide);
                let Some(mouth) = mouth else {
                    continue;
                };
                let there = chart.reach(mouth, wide);
                let mut t = Self {
                    hole,
                    out: normalize([w[0], 0.0, w[2] + bed::FACES_FRONT]),
                    mouth,
                    places: Vec::new(),
                };
                t.spread_places(
                    habit,
                    baked,
                    flow,
                    chart,
                    &there,
                    bed::PLACE_ROOM * wide,
                    &mut dice,
                );
                if t.places.is_empty() {
                    continue;
                }
                // It keeps coming back to the tentacles
                for place in t.places.iter_mut().skip(1).step_by(2) {
                    *place = mouth;
                }
                return Some(t);
            }
        }
        None
    }

    /// Whether it lies under the sand.
    pub(crate) fn is_buried(&self, baked: &BakedAquascape, chart: &Chart) -> bool {
        self.hole[1] < chart.sand_y(baked, self.hole[0], self.hole[2])
    }

    /// A place in the sand near the rocks, under open water.
    #[allow(clippy::too_many_arguments)]
    fn bury(
        habit: &Habit,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        length_m: f32,
        kin: Option<V3>,
        taken: &[V3],
        seed: u32,
    ) -> Option<Self> {
        let kin = kin.filter(|_| habit.shoals);
        let wide = habit.room_m(length_m);
        let field = &baked.field;
        let deep = bury::DEEP * length_m + bury::COVER_M;
        let edge = bury::FROM_PANE_M + 0.5 * length_m;
        let mut dice = Dice(seed ^ bury::SEED);
        let mut found: Vec<(f32, V3, V3)> = Vec::new();
        for _ in 0..bury::LOOKS {
            let x = dice.between(edge, field.tank.length_x - edge);
            let z = dice.between(edge, field.tank.depth_z - edge);
            let top = chart.sand_y(baked, x, z);
            let hole = [x, top - deep, z];
            if hole[1] - deep < field.bed.plenum_height_m
                || (taken.iter()).any(|t| dist(*t, hole) < crevice::APART * length_m)
                || kin.is_some_and(|k| dist(k, hole) > crevice::TOGETHER_M)
            {
                continue;
            }
            let mouth = bury::MOUTH_STEPS
                .map(|k| [x, top + bury::MOUTH_STEP * length_m * k as f32, z])
                .find(|m| chart.room_at(baked, *m) > bury::MOUTH_ROOM * wide);
            let Some(mouth) = mouth else {
                continue;
            };
            // Nothing sticks out over it
            let shaft = (0..=bury::SHAFT_STEPS).any(|k| {
                let t = k as f32 / bury::SHAFT_STEPS as f32;
                let q = [x, hole[1] + t * (mouth[1] - hole[1]), z];
                field.eval_rock_sdf(q) < bury::SHAFT_M.max(bury::FROM_ROCK * length_m)
            });
            if shaft {
                continue;
            }
            let far = field.eval_rock_sdf(mouth).min(bury::FAR_M);
            let score = bury::CHANCE * dice.roll() - bury::FAR_PER_M * far;
            found.push((score, hole, mouth));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let roomy = chart.room.iter().filter(|r| **r >= wide).count();
        found
            .into_iter()
            .take(bury::TRIED)
            .find_map(|(_, hole, mouth)| {
                let there = chart.reach(mouth, wide);
                if 2 * there.iter().filter(|t| **t).count() < roomy {
                    return None;
                }
                let turn = std::f32::consts::TAU * dice.roll();
                let mut t = Self {
                    hole,
                    out: [turn.sin(), 0.0, turn.cos()],
                    mouth,
                    places: Vec::new(),
                };
                t.spread_places(
                    habit,
                    baked,
                    flow,
                    chart,
                    &there,
                    bury::PLACE_ROOM * wide,
                    &mut dice,
                );
                (!t.places.is_empty()).then_some(t)
            })
    }

    /// The best covered place between the rocks from which a fish `length_m` long can reach most of
    /// the open water; in a tank without any, a quiet corner.
    #[allow(clippy::too_many_arguments)]
    fn crevice(
        habit: &Habit,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        length_m: f32,
        kin: Option<V3>,
        taken: &[V3],
        seed: u32,
    ) -> Option<Self> {
        let kin = kin.filter(|_| habit.shoals);
        let wide = habit.room_m(length_m);
        let snug = (crevice::SNUG * length_m).max(HOLE_ROOM_M);
        let open: Vec<usize> = (0..chart.room.len())
            .filter(|&c| chart.room[c] >= snug)
            .collect();
        let roomy = open.iter().filter(|&&c| chart.room[c] >= wide).count();
        let mut dice = Dice(seed ^ crevice::SEED);
        let mut found: Vec<(f32, V3, V3, V3)> = Vec::new();
        for _ in 0..crevice::LOOKS.min(crevice::LOOKS_PER_CELL * open.len()) {
            let c = open[dice.pick(open.len())];
            let q = chart.middle(c);
            if taken
                .iter()
                .any(|t| dist(*t, q) < crevice::APART * length_m)
                || kin.is_some_and(|k| dist(k, q) > crevice::TOGETHER_M)
            {
                continue;
            }
            let shut = |w: &V3| {
                crevice::CLOSED
                    .iter()
                    .any(|r| baked.field.eval_rock_sdf(add_scaled(q, *w, *r * length_m)) < 0.0)
            };
            let (closed, ways): (Vec<V3>, Vec<V3>) = all_ways().partition(shut);
            let cover = cover(&closed);
            let score = cover
                + if closed.iter().any(|w| w[1] > crevice::ROOF_UP) {
                    crevice::ROOF
                } else {
                    0.0
                }
                - crevice::HIGH * q[1] / baked.field.tank.water_surface_y
                + crevice::CHANCE * dice.roll();
            if found.len() > crevice::ENOUGH && score < found[0].0 - crevice::WORSE {
                continue;
            }
            let level = ways.into_iter().filter(|w| w[1].abs() < crevice::LEVEL);
            let exit = level
                .filter(|w| {
                    let tail = add_scaled(q, *w, -crevice::TAIL * length_m);
                    let snout = add_scaled(q, *w, crevice::SNOUT * length_m);
                    chart.clear(baked, tail, snout, crevice::BODY_ROOM * snug)
                })
                .find_map(|w| {
                    let mouth = crevice::MOUTH
                        .iter()
                        .map(|r| add_scaled(q, w, *r * length_m))
                        .find(|m| chart.room_at(baked, *m) >= crevice::MOUTH_ROOM * wide)?;
                    let clear = chart.clear(baked, q, mouth, crevice::EXIT_ROOM * snug);
                    // Edges of the rock can be too thin for the steps of that
                    let steps = (dist(q, mouth) / crevice::EDGE_M).ceil().max(1.0);
                    let edge = (0..=steps as usize).any(|k| {
                        let p = add_scaled(q, w, k as f32 / steps * dist(q, mouth));
                        baked.field.eval_rock_sdf(p) < crevice::EXIT_ROCK_M
                    });
                    (clear && !edge).then_some((w, mouth))
                });
            if let Some((out, mouth)) = exit {
                found.push((score, q, out, mouth));
                found.sort_by(|a, b| b.0.total_cmp(&a.0));
                found.truncate(crevice::KEPT);
            }
        }
        found
            .into_iter()
            .take(crevice::TRIED)
            .find_map(|(_, hole, out, mouth)| {
                let there = chart.reach(mouth, wide);
                if 2 * there.iter().filter(|t| **t).count() < roomy {
                    return None;
                }
                let mut t = Self {
                    hole,
                    out,
                    mouth,
                    places: Vec::new(),
                };
                t.spread_places(
                    habit,
                    baked,
                    flow,
                    chart,
                    &there,
                    crevice::PLACE_ROOM * wide,
                    &mut dice,
                );
                (!t.places.is_empty()).then_some(t)
            })
    }

    /// Up to a dozen places over the water within its range, the ones it likes best first.
    #[allow(clippy::too_many_arguments)]
    fn spread_places(
        &mut self,
        habit: &Habit,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        there: &[bool],
        wide: f32,
        dice: &mut Dice,
    ) {
        let tank = &baked.field.tank;
        let [current_, open, high, front] = habit.likes;
        let mut found: Vec<(f32, V3)> = Vec::new();
        for _ in 0..place::LOOKS {
            let size = [tank.length_x, tank.water_surface_y, tank.depth_z];
            let mut p: V3 = std::array::from_fn(|k| {
                let from = (self.mouth[k] - habit.range_m).max(0.0);
                let to = (self.mouth[k] + habit.range_m).min(size[k]);
                dice.between(from, to)
            });
            if let Some(perch) = habit.perch {
                // Right over ground that it rests on
                let Some((ground, up)) = chart.seat(baked, p, place::DOWN_M) else {
                    continue;
                };
                let sand = ground[1] - chart.sand_y(baked, ground[0], ground[2]);
                let on = match baked.field.eval_rock_sdf(ground) < sand {
                    true => Perch::Rock,
                    false => Perch::Sand,
                };
                // With ground under most of the body, whichever way it lies
                let held = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]]
                    .iter()
                    .filter(|w| {
                        let side = [ground[0] + w[0] * wide, ground[1], ground[2] + w[1] * wide];
                        chart.room_at(baked, side) < place::HELD * wide
                    })
                    .count();
                if on != perch || held < place::HELD_SIDES {
                    continue;
                }
                p = add_scaled(ground, up, place::OVER * wide);
            }
            let room = chart.room_at(baked, p);
            if !there[chart.cell(p)] || room < wide || dist(p, self.mouth) > habit.range_m {
                continue;
            }
            if habit.belly_to_rock {
                let rock = baked.field.eval_rock_sdf(p);
                if rock > place::BY_ROCK * wide || rock > room + place::ROCK_M {
                    continue;
                }
            }
            let v = dist(current(flow, p), [0.0; 3]);
            let drift = drift(
                v,
                place::DRIFT_M_S,
                place::STRONG_M_S,
                place::TOO_STRONG_M_S,
            );
            let score = current_ * drift
                + open * (room / place::OPEN_M).min(1.0)
                + high * p[1] / size[1]
                + front * p[2] / size[2]
                + place::CHANCE * dice.roll();
            found.push((score, p));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let apart = (place::APART * habit.range_m).min(place::APART_M);
        for (_, p) in found {
            if self.places.iter().all(|q| dist(*q, p) > apart) {
                self.places.push(p);
            }
            if self.places.len() == place::MOST {
                break;
            }
        }
    }

    /// The most sheltered hole that a fish `length_m` long can lie in, near `kin` (the hole of its
    /// mate) but not the same.
    pub(crate) fn find(
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        length_m: f32,
        kin: Option<V3>,
        seed: u32,
    ) -> Option<Self> {
        let tank = &baked.field.tank;
        let n = [tank.length_x, hole::HIGHEST_M, tank.depth_z].map(|l| (l / hole::STEP_M) as usize);
        let mut best: Option<(f32, V3, V3, V3)> = None;
        for c in 0..n[0] * n[1] * n[2] {
            let q = [
                (c % n[0]) as f32 * hole::STEP_M,
                (c / n[0] % n[1]) as f32 * hole::STEP_M,
                (c / (n[0] * n[1])) as f32 * hole::STEP_M,
            ];
            let near = kin.map_or(hole::NO_KIN_M, |k| dist(k, q));
            if !hole::FROM_KIN_M.contains(&near) {
                continue;
            }
            if !hole::ROUGHLY_M.contains(&chart.room[chart.cell(q)]) {
                continue;
            }
            let room = chart.room_at(baked, q);
            if !(hole::LEAST * HOLE_ROOM_M..hole::WIDEST_M).contains(&room) {
                continue;
            }
            let shut = |w: &V3| {
                hole::CLOSED_M
                    .iter()
                    .any(|r| baked.field.eval_rock_sdf(add_scaled(q, *w, *r)) < hole::CLOSED_NEAR_M)
            };
            let (closed, open): (Vec<V3>, Vec<V3>) = all_ways().partition(shut);
            let cover = cover(&closed);
            let roofed = closed.iter().any(|w| w[1] > hole::ROOF_UP);
            if cover < hole::LEAST_COVER || open.is_empty() {
                continue;
            }
            // The way out with the most room
            for out in open {
                let score = hole::COVER * cover
                    + if roofed { hole::ROOF } else { 0.0 }
                    + hole::FACES_FRONT * out[2]
                    + hole::FRONT * q[2] / tank.depth_z
                    - hole::DOWN * (-out[1]).max(0.0)
                    - hole::UP * (out[1] - hole::STEEP).max(0.0)
                    + hole::CHANCE * (hash_u32(seed ^ c as u32) & 0xff) as f32 / 255.0;
                if best.as_ref().is_some_and(|b| b.0 >= score) {
                    continue;
                }
                let tail = add_scaled(q, out, -hole::TAIL * length_m);
                let snout = add_scaled(q, out, hole::SNOUT * length_m);
                if !chart.clear(baked, tail, snout, HOLE_ROOM_M) {
                    continue;
                }
                let mouth = hole::MOUTH_M
                    .iter()
                    .map(|r| add_scaled(q, out, *r))
                    .find(|m| {
                        chart.room_at(baked, *m) > hole::MOUTH_ROOM * ROOM_M
                            && chart.clear(baked, snout, *m, HOLE_ROOM_M)
                    });
                if let Some(mouth) = mouth {
                    best = Some((score, q, out, mouth));
                }
            }
        }
        let (_, hole, out, mouth) = best?;
        let mut t = Self {
            hole,
            out,
            mouth,
            places: Vec::new(),
        };
        t.find_places(baked, flow, chart, seed);
        (!t.places.is_empty()).then_some(t)
    }

    /// Whether nothing has grown into it.
    pub(crate) fn is_open(
        &self,
        habit: &Habit,
        length_m: f32,
        baked: &BakedAquascape,
        chart: &Chart,
    ) -> bool {
        if habit.shelter != Shelter::Hole {
            let near = |h: &(V3, f32)| dist(h.0, self.hole) < h.1 + length_m;
            // The coral it lived in is gone, or there is one at last
            if habit.shelter == Shelter::Host {
                let covered = match chart.hosts.is_empty() {
                    true => baked.field.eval_rock_sdf(self.hole) < NEAR_ROCK * length_m,
                    false => chart.hosts.iter().any(near),
                };
                if !covered {
                    return false;
                }
            }
            let wide = habit.room_m(length_m);
            let mut all = self.places.iter().chain([&self.mouth]);
            return all.all(|p| chart.room_at(baked, *p) > wide)
                && (self.is_buried(baked, chart)
                    || chart.clear(baked, self.hole, self.mouth, hole::SHUT * HOLE_ROOM_M));
        }
        chart.clear(baked, self.hole, self.mouth, hole::SHUT * HOLE_ROOM_M)
            && self
                .places
                .iter()
                .all(|p| chart.room_at(baked, *p) > ROOM_M)
    }

    /// Up to five places in open water around the mouth where the current brings food.
    fn find_places(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        chart: &Chart,
        seed: u32,
    ) {
        let mut rng = Dice(seed ^ over_hole::SEED);
        let mut found: Vec<(f32, V3)> = Vec::new();
        for _ in 0..over_hole::LOOKS {
            let off: V3 = std::array::from_fn(|_| RANGE_M * (2.0 * rng.roll() - 1.0));
            let p = add_scaled(self.mouth, off, 1.0);
            let far = dist(off, [0.0; 3]);
            let room = chart.room_at(baked, p);
            if !(over_hole::LEAST_M..RANGE_M).contains(&far)
                || off[1] < -over_hole::BELOW_M
                || room < over_hole::ROOM_M
            {
                continue;
            }
            let v = dist(current(flow, p), [0.0; 3]);
            let drift = drift(
                v,
                over_hole::DRIFT_M_S,
                over_hole::STRONG_M_S,
                over_hole::TOO_STRONG_M_S,
            );
            let score = drift + over_hole::OPEN * (room / over_hole::OPEN_M).min(1.0)
                - over_hole::FAR_PER_M * far
                + over_hole::FRONT * p[2] / baked.field.tank.depth_z
                + over_hole::CHANCE * rng.roll();
            found.push((score, p));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p) in found {
            if self.places.iter().all(|q| dist(*q, p) > over_hole::APART_M)
                && chart.way(baked, self.mouth, p, ROOM_M).is_some()
            {
                self.places.push(p);
            }
            if self.places.len() == over_hole::MOST {
                break;
            }
        }
    }
}
