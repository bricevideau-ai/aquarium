//! How the viewer's fishes move from moment to moment: holding a place in the current, snapping at
//! drifting food, picking at the rock, darting into their hole, and holding still for a cleaner
//! shrimp. What each species does is in its [`Habit`].
//!
//! Only the viewer moves fishes at this pace. The simulation's own steps put them at their hole or
//! at their feeding place, by the light.
//!
//! From descriptions (FishBase; aquarium keepers): a firefish hovers a
//! short way over its hole, facing the current, feeds on what drifts by, flicks its first dorsal
//! fin, and darts into the hole at any threat and at dusk. A tang roams the whole reef by day, stops
//! every few seconds to pick at rock and glass, and wedges itself into a crevice at night. Speeds and
//! times are assumed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::flow::FlowFieldCache;
use crate::shrimp_swim::Water;
use crate::vec3::{cross, dist, dot, normalize};

type V3 = [f32; 3];

/// Cells of the map of open water (m), and the room (m) a fish keeps to solid things on its way.
const CELL_M: f32 = 0.015;
const ROOM_M: f32 = 0.013;
/// A hole must be this wide (m from its middle line to the rock).
const HOLE_ROOM_M: f32 = 0.0065;
/// How far around the hole a firefish feeds (m).
const RANGE_M: f32 = Habit::FIREFISH.range_m;

/// Speeds in body lengths per second: after food, in a fright, backing into the hole.
const SNAP: f32 = 4.0;
const DART: f32 = 11.0;
const BACK_IN: f32 = 0.6;
/// How close a large animal has to come to frighten it (m).
const FRIGHT_M: f32 = 0.045;
/// Light relative to midday below which it stays in its hole.
const DUSK: f32 = 0.06;

/// Where a species hides and sleeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shelter {
    /// A hole of its own, over which it spends the day.
    Hole,
    /// The best covered place between the rocks.
    Crevice,
    /// The soft crown of a coral that stands in for an anemone, or a crevice where there is none.
    Host,
}

/// What a species spends its day with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Habit {
    pub shelter: Shelter,
    /// Room it keeps to solid things on its way, in body lengths (a firefish: [`ROOM_M`]).
    pub room: f32,
    /// How far from its shelter it goes (m).
    pub range_m: f32,
    /// Speed from place to place (body lengths per second), and how fast it turns then (rad/s).
    pub cruise: f32,
    pub turn: f32,
    /// How long it stays at a place (s), and the share of its moves that take it to rock or glass
    /// to pick at them instead.
    pub stay_s: (f32, f32),
    pub picks: f32,
    /// It snaps at specks in the water even when nobody feeds.
    pub plankton: bool,
    /// What it looks for in a place: a current, room around it, height, the front of the tank.
    pub likes: [f32; 4],
    /// How far up the snout of a hovering one points.
    pub snout_up: f32,
    /// It flees from large animals that come close.
    pub shy: bool,
    /// It hides near others of its species.
    pub shoals: bool,
    /// How far a hovering one bobs (a firefish: 1).
    pub bob: f32,
}

impl Habit {
    pub const FIREFISH: Self = Self {
        shelter: Shelter::Hole,
        room: 0.0,
        range_m: 0.17,
        cruise: 1.3,
        turn: 2.6,
        stay_s: (12.0, 45.0),
        picks: 0.0,
        plankton: true,
        likes: [1.0, 0.4, 0.0, 1.2],
        snout_up: 0.24,
        shy: true,
        shoals: true,
        bob: 1.0,
    };
    pub const TANG: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.26,
        range_m: 3.0,
        cruise: 1.1,
        turn: 2.0,
        stay_s: (0.2, 2.5),
        picks: 0.35,
        plankton: false,
        likes: [0.0, 0.5, 0.2, 0.6],
        snout_up: 0.0,
        shy: false,
        shoals: false,
        bob: 1.0,
    };
    pub const CLOWNFISH: Self = Self {
        shelter: Shelter::Host,
        room: 0.20,
        range_m: 0.16,
        cruise: 1.3,
        turn: 3.5,
        stay_s: (1.0, 8.0),
        picks: 0.0,
        plankton: true,
        likes: [0.2, 0.2, 0.3, 0.8],
        snout_up: 0.12,
        shy: false,
        shoals: true,
        bob: 2.5,
    };
    pub const ANTHIAS: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.24,
        range_m: 0.30,
        cruise: 1.6,
        turn: 3.2,
        stay_s: (2.0, 9.0),
        picks: 0.0,
        plankton: true,
        likes: [1.1, 0.5, 0.9, 0.8],
        snout_up: 0.05,
        shy: false,
        shoals: true,
        bob: 1.6,
    };

    pub const CARDINALFISH: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.26,
        range_m: 0.13,
        cruise: 0.8,
        turn: 2.2,
        stay_s: (6.0, 25.0),
        picks: 0.0,
        plankton: true,
        likes: [0.1, 0.5, 0.0, 1.0],
        snout_up: 0.0,
        shy: true,
        shoals: true,
        bob: 0.8,
    };
    pub const WRASSE: Self = Self {
        shelter: Shelter::Crevice,
        room: 0.20,
        range_m: 3.0,
        cruise: 1.7,
        turn: 4.0,
        stay_s: (0.2, 1.6),
        picks: 0.55,
        plankton: true,
        likes: [0.0, -0.6, 0.0, 0.5],
        snout_up: 0.0,
        shy: false,
        shoals: false,
        bob: 1.0,
    };

    /// Room (m) that one of this length keeps on its way.
    fn room_m(&self, length_m: f32) -> f32 {
        (self.room * length_m).clamp(ROOM_M, 0.05)
    }
}

fn add(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + k * b[i])
}

/// Open water and what is in the way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chart {
    n: [usize; 3],
    /// Room (m) at the middle of each cell.
    room: Vec<f32>,
    /// Corals, as balls.
    balls: Vec<(V3, f32)>,
    /// Soft crowns that a clownfish may live in, the best first.
    hosts: Vec<(V3, f32)>,
}

impl Chart {
    pub(crate) fn is_drawn(&self) -> bool {
        !self.room.is_empty()
    }

    pub(crate) fn draw(
        baked: &BakedAquascape,
        balls: Vec<(V3, f32)>,
        hosts: Vec<(V3, f32)>,
    ) -> Self {
        let tank = &baked.field.tank;
        let n = [tank.length_x, tank.water_surface_y, tank.depth_z]
            .map(|l| (l / CELL_M).ceil() as usize);
        let mut chart = Self {
            n,
            room: Vec::new(),
            balls,
            hosts,
        };
        let room = (0..n[0] * n[1] * n[2])
            .map(|c| chart.room_at(baked, chart.middle(c)))
            .collect();
        chart.room = room;
        chart
    }

    fn middle(&self, c: usize) -> V3 {
        let (x, y, z) = (
            c % self.n[0],
            c / self.n[0] % self.n[1],
            c / (self.n[0] * self.n[1]),
        );
        [x, y, z].map(|i| (i as f32 + 0.5) * CELL_M)
    }

    fn cell(&self, p: V3) -> usize {
        let i: [usize; 3] =
            std::array::from_fn(|k| ((p[k] / CELL_M).max(0.0) as usize).min(self.n[k] - 1));
        i[0] + self.n[0] * (i[1] + self.n[1] * i[2])
    }

    /// Distance (m) from `q` to the nearest solid thing, or to a little below the surface.
    pub(crate) fn room_at(&self, baked: &BakedAquascape, q: V3) -> f32 {
        let field = &baked.field;
        let tank = &field.tank;
        let walls = (q[0].min(tank.length_x - q[0])).min(q[2].min(tank.depth_z - q[2])) - 0.004;
        let sand = q[1] - field.sand_height(q[0], q[2]);
        let surface = tank.water_surface_y - 0.02 - q[1];
        let open = field.eval_rock_sdf(q).min(sand).min(surface).min(walls);
        self.balls
            .iter()
            .fold(open, |o, (c, r)| o.min(dist(*c, q) - r))
    }

    /// Away from the nearest solid thing.
    fn away(&self, baked: &BakedAquascape, q: V3) -> V3 {
        const E: f32 = 0.003;
        normalize(std::array::from_fn(|k| {
            let (mut a, mut b) = (q, q);
            a[k] += E;
            b[k] -= E;
            self.room_at(baked, a) - self.room_at(baked, b)
        }))
    }

    /// Whether the straight way keeps `room` to everything.
    fn clear(&self, baked: &BakedAquascape, a: V3, b: V3, room: f32) -> bool {
        let steps = (dist(a, b) / 0.006).ceil().max(1.0) as usize;
        (0..=steps).all(|i| {
            let t = i as f32 / steps as f32;
            let q = std::array::from_fn(|k| a[k] + t * (b[k] - a[k]));
            self.room_at(baked, q) >= room
        })
    }

    /// Corners of a way through open water from `a` to `b`, the next one last. `None` if there is
    /// no way.
    fn way(&self, baked: &BakedAquascape, a: V3, b: V3, wide: f32) -> Option<Vec<V3>> {
        let near_ends = wide
            .min(0.9 * self.room_at(baked, a))
            .min(0.9 * self.room_at(baked, b));
        if self.clear(baked, a, b, near_ends) {
            return Some(vec![b]);
        }
        let (start, goal) = (self.cell(a), self.cell(b));
        let mut best = vec![u32::MAX; self.room.len()];
        let mut came = vec![usize::MAX; self.room.len()];
        let mut open = BinaryHeap::from([(Reverse(0_u32), start)]);
        best[start] = 0;
        while let Some((Reverse(d), c)) = open.pop() {
            if c == goal {
                break;
            }
            if d > best[c] {
                continue;
            }
            let at = [
                (c % self.n[0]) as i32,
                (c / self.n[0] % self.n[1]) as i32,
                (c / (self.n[0] * self.n[1])) as i32,
            ];
            for k in 0..27 {
                let step = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
                let to: [i32; 3] = std::array::from_fn(|i| at[i] + step[i]);
                if k == 13 || (0..3).any(|i| to[i] < 0 || to[i] >= self.n[i] as i32) {
                    continue;
                }
                let t = to[0] as usize + self.n[0] * (to[1] as usize + self.n[1] * to[2] as usize);
                let room = self.room[t];
                if room < wide && t != goal && dist(self.middle(t), a) > 0.03_f32.max(1.5 * wide) {
                    continue;
                }
                let far = (step.iter().map(|s| s * s).sum::<i32>() as f32).sqrt();
                // Rather around than tight along the rock
                let tight = 1.0 + 1.5 * (1.0 - (room / 0.035_f32.max(1.5 * wide)).clamp(0.0, 1.0));
                let to_d = d + (1000.0 * far * tight) as u32;
                if to_d < best[t] {
                    best[t] = to_d;
                    came[t] = c;
                    open.push((Reverse(to_d), t));
                }
            }
        }
        if came[goal] == usize::MAX {
            return None;
        }
        let mut cells = vec![b];
        let mut c = came[goal];
        while c != start {
            cells.push(self.middle(c));
            c = came[c];
        }
        cells.push(a);
        cells.reverse();
        // Cut the corners
        let mut way = Vec::new();
        let mut i = 0;
        while i + 1 < cells.len() {
            let next = (i + 1..cells.len())
                .rev()
                .find(|&j| self.clear(baked, cells[i], cells[j], 0.85 * wide))
                .unwrap_or(i + 1);
            way.push(cells[next]);
            i = next;
        }
        way.reverse();
        Some(way)
    }

    /// The cells that a fish which needs `wide` (m) of room can swim to from `from`.
    fn reach(&self, from: V3, wide: f32) -> Vec<bool> {
        let mut there = vec![false; self.room.len()];
        let start = self.cell(from);
        there[start] = true;
        let mut open = vec![start];
        while let Some(c) = open.pop() {
            let at = [
                c % self.n[0],
                c / self.n[0] % self.n[1],
                c / (self.n[0] * self.n[1]),
            ];
            let mut stride = 1;
            for k in 0..3 {
                for up in [false, true] {
                    if (up && at[k] + 1 == self.n[k]) || (!up && at[k] == 0) {
                        continue;
                    }
                    let t = if up { c + stride } else { c - stride };
                    if !there[t] && self.room[t] >= wide {
                        there[t] = true;
                        open.push(t);
                    }
                }
                stride *= self.n[k];
            }
        }
        there
    }

    /// Whether a fish can get its mouth to a patch of the surface at `p` that faces along `n`.
    pub(crate) fn mouth_reaches(&self, p: V3, n: V3) -> bool {
        self.room[self.cell(add(p, n, 0.030))] > 0.012
    }
}

/// Water velocity (m/s) at `p` in the tank's mean flow.
pub(crate) fn current(flow: &FlowFieldCache, p: V3) -> V3 {
    let (x, y, z) = flow.bulk_dims.world_to_clamped_cell(p);
    let i = x + flow.bulk_dims.nx as usize * (y + flow.bulk_dims.ny as usize * z);
    [flow.bulk_vel_x[i], flow.bulk_vel_y[i], flow.bulk_vel_z[i]]
}

/// Its hole in the rock and the places over it where it feeds.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Territory {
    pub hole: V3,
    /// From the hole outwards, and a point in open water before it.
    pub out: V3,
    pub mouth: V3,
    pub places: Vec<V3>,
}

/// 26 directions.
fn all_ways() -> impl Iterator<Item = V3> {
    (0..27).filter(|k| *k != 13).map(|k| {
        normalize([
            (k % 3 - 1) as f32,
            (k / 3 % 3 - 1) as f32,
            (k / 9 - 1) as f32,
        ])
    })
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
        let mut dice = Dice(seed ^ 0x2f8e_91c3);
        let mut hosts = chart.hosts.clone();
        if let Some(kin) = kin {
            let from = |h: &(V3, f32)| dist(h.0, kin) - h.1;
            hosts.sort_by(|a, b| from(a).total_cmp(&from(b)));
        }
        for (c, r) in hosts {
            let mut beds: Vec<(f32, V3, V3)> = Vec::new();
            for w in all_ways().filter(|w| w[1] > 0.2) {
                let bed = (0..8)
                    .map(|k| add(c, w, 0.7 * r + 0.006 * k as f32))
                    .find(|b| chart.room_at(baked, *b) > 0.8 * wide);
                let score = w[1] + 0.4 * w[2] + 0.5 * dice.roll();
                let free = |b: &V3| taken.iter().all(|t| dist(*t, *b) > 0.35 * length_m);
                beds.extend(bed.filter(free).map(|b| (score, b, w)));
            }
            beds.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, hole, w) in beds {
                let mouth = (4..14)
                    .map(|k| add(hole, w, 0.12 * length_m * k as f32))
                    .find(|m| chart.room_at(baked, *m) > 1.05 * wide);
                let Some(mouth) = mouth else {
                    continue;
                };
                let there = chart.reach(mouth, wide);
                let mut t = Self {
                    hole,
                    out: normalize([w[0], 0.0, w[2] + 0.3]),
                    mouth,
                    places: Vec::new(),
                };
                t.spread_places(habit, baked, flow, chart, &there, 1.15 * wide, &mut dice);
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
        const LOOKS: usize = 2500;
        /// Those that live together hide within this distance (m).
        const TOGETHER_M: f32 = 0.20;
        let kin = kin.filter(|_| habit.shoals);
        let wide = habit.room_m(length_m);
        // It lies there on edge, thinner than it is deep
        let snug = (0.13 * length_m).max(HOLE_ROOM_M);
        let open: Vec<usize> = (0..chart.room.len())
            .filter(|&c| chart.room[c] >= snug)
            .collect();
        let roomy = open.iter().filter(|&&c| chart.room[c] >= wide).count();
        let mut dice = Dice(seed ^ 0x51ed_270b);
        let mut found: Vec<(f32, V3, V3, V3)> = Vec::new();
        for _ in 0..LOOKS.min(4 * open.len()) {
            let c = open[((dice.roll() * open.len() as f32) as usize).min(open.len() - 1)];
            let q = chart.middle(c);
            if taken.iter().any(|t| dist(*t, q) < 0.9 * length_m)
                || kin.is_some_and(|k| dist(k, q) > TOGETHER_M)
            {
                continue;
            }
            let shut = |w: &V3| {
                [0.25, 0.45, 0.65]
                    .iter()
                    .any(|r| baked.field.eval_rock_sdf(add(q, *w, *r * length_m)) < 0.0)
            };
            let (closed, ways): (Vec<V3>, Vec<V3>) = all_ways().partition(shut);
            let cover = closed.len() as f32 / 26.0;
            let score = cover
                + if closed.iter().any(|w| w[1] > 0.7) {
                    0.25
                } else {
                    0.0
                }
                - 0.5 * q[1] / baked.field.tank.water_surface_y
                + 0.1 * dice.roll();
            if found.len() > 40 && score < found[0].0 - 0.2 {
                continue;
            }
            let level = ways.into_iter().filter(|w| w[1].abs() < 0.6);
            let exit = level
                .filter(|w| {
                    let (tail, snout) = (add(q, *w, -0.45 * length_m), add(q, *w, 0.4 * length_m));
                    chart.clear(baked, tail, snout, 0.7 * snug)
                })
                .find_map(|w| {
                    let mouth = [0.5, 0.8, 1.1, 1.5]
                        .iter()
                        .map(|r| add(q, w, *r * length_m))
                        .find(|m| chart.room_at(baked, *m) >= 1.05 * wide)?;
                    chart
                        .clear(baked, q, mouth, 0.9 * snug)
                        .then_some((w, mouth))
                });
            if let Some((out, mouth)) = exit {
                found.push((score, q, out, mouth));
                found.sort_by(|a, b| b.0.total_cmp(&a.0));
                found.truncate(60);
            }
        }
        found
            .into_iter()
            .take(12)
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
                t.spread_places(habit, baked, flow, chart, &there, 1.3 * wide, &mut dice);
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
        for _ in 0..1500 {
            let size = [tank.length_x, tank.water_surface_y, tank.depth_z];
            let p: V3 = std::array::from_fn(|k| {
                let from = (self.mouth[k] - habit.range_m).max(0.0);
                let to = (self.mouth[k] + habit.range_m).min(size[k]);
                dice.between(from, to)
            });
            let room = chart.room_at(baked, p);
            if !there[chart.cell(p)] || room < wide || dist(p, self.mouth) > habit.range_m {
                continue;
            }
            let v = dist(current(flow, p), [0.0; 3]);
            let drift = (v / 0.03).min(1.0) - ((v - 0.12) / 0.10).max(0.0);
            let score = current_ * drift
                + open * (room / 0.10).min(1.0)
                + high * p[1] / size[1]
                + front * p[2] / size[2]
                + 0.6 * dice.roll();
            found.push((score, p));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let apart = (0.3 * habit.range_m).min(0.07);
        for (_, p) in found {
            if self.places.iter().all(|q| dist(*q, p) > apart) {
                self.places.push(p);
            }
            if self.places.len() == 12 {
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
        const STEP: f32 = 0.008;
        let n = [tank.length_x, 0.24, tank.depth_z].map(|l| (l / STEP) as usize);
        let mut best: Option<(f32, V3, V3, V3)> = None;
        for c in 0..n[0] * n[1] * n[2] {
            let q = [
                (c % n[0]) as f32 * STEP,
                (c / n[0] % n[1]) as f32 * STEP,
                (c / (n[0] * n[1])) as f32 * STEP,
            ];
            let near = kin.map_or(0.08, |k| dist(k, q));
            if !(0.028..0.13).contains(&near) {
                continue;
            }
            // Cheap look first: snug, but not too tight
            if !(0.004..0.022).contains(&chart.room[chart.cell(q)]) {
                continue;
            }
            let room = chart.room_at(baked, q);
            if !(1.2 * HOLE_ROOM_M..0.018).contains(&room) {
                continue;
            }
            let shut = |w: &V3| {
                [0.012, 0.022, 0.034]
                    .iter()
                    .any(|r| baked.field.eval_rock_sdf(add(q, *w, *r)) < 0.002)
            };
            let (closed, open): (Vec<V3>, Vec<V3>) = all_ways().partition(shut);
            let cover = closed.len() as f32 / 26.0;
            let roofed = closed.iter().any(|w| w[1] > 0.9);
            if cover < 0.35 || open.is_empty() {
                continue;
            }
            // The way out with the most room
            for out in open {
                let score = 1.6 * cover + if roofed { 0.4 } else { 0.0 }
                    // In sight of the front, the snout not pointing at the sand
                    + 0.35 * out[2] + 0.45 * q[2] / tank.depth_z
                    - 0.5 * (-out[1]).max(0.0)
                    - 0.3 * (out[1] - 0.6).max(0.0)
                    + 0.1 * (hash_u32(seed ^ c as u32) & 0xff) as f32 / 255.0;
                if best.as_ref().is_some_and(|b| b.0 >= score) {
                    continue;
                }
                let tail = add(q, out, -0.35 * length_m);
                let snout = add(q, out, 0.5 * length_m);
                if !chart.clear(baked, tail, snout, HOLE_ROOM_M) {
                    continue;
                }
                let mouth = [0.05, 0.065, 0.08]
                    .iter()
                    .map(|r| add(q, out, *r))
                    .find(|m| {
                        chart.room_at(baked, *m) > 1.15 * ROOM_M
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
                    true => baked.field.eval_rock_sdf(self.hole) < 0.65 * length_m,
                    false => chart.hosts.iter().any(near),
                };
                if !covered {
                    return false;
                }
            }
            let wide = habit.room_m(length_m);
            let mut all = self.places.iter().chain([&self.mouth]);
            return all.all(|p| chart.room_at(baked, *p) > wide)
                && chart.clear(baked, self.hole, self.mouth, 0.7 * HOLE_ROOM_M);
        }
        chart.clear(baked, self.hole, self.mouth, 0.7 * HOLE_ROOM_M)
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
        let mut rng = Dice(seed ^ 0x3c6e_f372);
        let mut found: Vec<(f32, V3)> = Vec::new();
        for _ in 0..600 {
            let off: V3 = std::array::from_fn(|_| RANGE_M * (2.0 * rng.roll() - 1.0));
            let p = add(self.mouth, off, 1.0);
            let far = dist(off, [0.0; 3]);
            let room = chart.room_at(baked, p);
            if !(0.02..RANGE_M).contains(&far) || off[1] < -0.01 || room < 0.026 {
                continue;
            }
            let v = dist(current(flow, p), [0.0; 3]);
            // It likes a current, but not to work hard against it
            let drift = (v / 0.03).min(1.0) - ((v - 0.07) / 0.05).max(0.0);
            let score = drift + 0.4 * (room / 0.05).min(1.0) - 3.0 * far
                + 1.2 * p[2] / baked.field.tank.depth_z
                + 0.4 * rng.roll();
            found.push((score, p));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p) in found {
            if self.places.iter().all(|q| dist(*q, p) > 0.028)
                && chart.way(baked, self.mouth, p, ROOM_M).is_some()
            {
                self.places.push(p);
            }
            if self.places.len() == 5 {
                break;
            }
        }
    }
}

/// Random numbers 0..1.
#[derive(Clone, Copy, Debug, Default)]
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = hash_u32(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Act {
    /// Holds its place in the current.
    #[default]
    Hover,
    /// Shoots at something to eat, and has it.
    Snap,
    /// To a patch of rock or glass, and picking at it.
    Pick,
    /// To the hole and into it, frightened.
    Flee,
    /// To the hole, slowly, and in with the tail first.
    Retire,
    InHole,
    /// To a cleaner shrimp, and holding still for it.
    Visit,
}

/// What a fish is about in the viewer. Not saved.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    started: bool,
    act: Act,
    vel: V3,
    /// Corners still to pass, the next one last.
    way: Vec<V3>,
    place: V3,
    /// Seconds until it moves to another place, snaps, flicks its pennant, comes out of its hole,
    /// and seeks a cleaner.
    stay_s: f32,
    snap_s: f32,
    flick_s: f32,
    hide_s: f32,
    clean_s: f32,
    /// Flicks still to come in this bout.
    bout: u32,
    clock: f32,
    /// The shrimp it visits, how long it has waited for it, and whether that is on it.
    host: Option<u32>,
    waited: f32,
    served: bool,
    /// The way into the surface it picks at, and the bites left there.
    into: V3,
    bites: f32,
    /// For how long it has got nowhere on its way (s).
    stuck_s: f32,
    dice: Dice,
    pub(crate) gape: f32,
    pub(crate) fins: f32,
    pub(crate) flicks: u32,
    pub(crate) lean: f32,
}

/// A cleaner shrimp a fish can go to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Station {
    pub id: u32,
    pub pos: V3,
    pub normal: V3,
    /// Free to clean, and on which fish it is now.
    pub free: bool,
    pub on: Option<u32>,
}

/// Everything around a fish that bears on what it does.
pub(crate) struct Sea<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub chart: &'a Chart,
    /// Light relative to midday, and food drifting in the water (g).
    pub light: f32,
    pub food_g: f32,
    /// Large animals (place, radius).
    pub threats: &'a [(V3, f32)],
    pub cleaners: &'a [Station],
    /// Cleaners that other fishes are with or on their way to.
    pub taken: &'a [u32],
    /// What the cleaners have to swim through.
    pub water: &'a Water<'a>,
    /// Fishes (middle, length) that it makes way for.
    pub others: &'a [(V3, f32)],
}

/// The body that is moved.
pub(crate) struct Swimmer<'a> {
    pub id: u32,
    pub length_m: f32,
    pub itch: f32,
    /// It is short of oxygen.
    pub gasps: bool,
    pub habit: &'static Habit,
    pub home: &'a Territory,
    pub pos: &'a mut V3,
    pub nose: &'a mut V3,
}

impl Motion {
    /// The shrimp that it holds still for now.
    pub(crate) fn asks(&self) -> Option<u32> {
        let still = self.act == Act::Visit && self.way.is_empty() && self.waited > 0.0;
        self.host.filter(|_| still)
    }

    /// The shrimp it is with or on its way to.
    pub(crate) fn host(&self) -> Option<u32> {
        self.host
    }

    pub fn in_hole(&self) -> bool {
        self.act == Act::InHole
    }

    /// Something scares it: into the hole.
    pub(crate) fn startle(&mut self) {
        if !matches!(self.act, Act::Flee | Act::InHole) {
            self.act = Act::Flee;
            self.way.clear();
            self.host = None;
        }
    }

    /// Go to `host` to be cleaned as soon as it can.
    pub(crate) fn seek_cleaner(&mut self) {
        self.clean_s = 0.0;
    }

    pub(crate) fn advance(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        if !self.started {
            self.begin(me, sea);
        }
        self.clock += dt;
        self.flick_pennant(sea, dt);
        self.gape = (self.gape - 5.0 * dt).max(0.0);
        if me.gasps {
            // Two or three deep breaths a second, by eye
            let breath = 0.5 + 0.5 * (std::f32::consts::TAU * 2.5 * self.clock).sin();
            self.gape = self.gape.max(0.7 * breath);
        }
        let near = |t: &(V3, f32)| dist(t.0, *me.pos) < t.1 + FRIGHT_M;
        if me.habit.shy && sea.threats.iter().any(near) {
            self.startle();
        }
        match self.act {
            Act::Hover => self.hover(me, sea, dt),
            Act::Snap => {
                let to = self.way.last().copied().unwrap_or(self.place);
                if self.swim_to(me, sea, to, SNAP, dt) < 0.12 * me.length_m {
                    self.gape = 1.0;
                    self.act = Act::Hover;
                    self.way.clear();
                }
            }
            Act::Flee | Act::Retire => self.go_in(me, sea, dt),
            Act::InHole => self.lie(me, sea, dt),
            Act::Visit => self.visit(me, sea, dt),
            Act::Pick => self.pick(me, sea, dt),
        }
        let spread = match self.act {
            Act::Hover | Act::Visit => 1.0,
            Act::Pick => 0.8,
            Act::Snap => 0.7,
            Act::Retire => 0.6,
            Act::Flee => 0.0,
            Act::InHole => 0.12,
        };
        self.fins += (spread - self.fins) * (1.0 - (-8.0 * dt).exp());
        // A posing fish leans a little
        let lean = if self.asks().is_some() { 0.22 } else { 0.0 };
        self.lean += (lean - self.lean) * (1.0 - (-2.0 * dt).exp());
    }

    fn begin(&mut self, me: &mut Swimmer, sea: &Sea) {
        self.started = true;
        self.dice = Dice(hash_u32(me.id ^ 0x71c9_a3b5) ^ (me.pos[0] * 1e6) as u32);
        self.snap_s = self.dice.between(1.0, 4.0);
        self.flick_s = self.dice.between(1.0, 4.0);
        self.clean_s = self.dice.between(20.0, 90.0);
        self.fins = 1.0;
        self.place = *me.pos;
        if dist(*me.pos, me.home.hole) < 0.01 || sea.light < DUSK {
            self.act = Act::InHole;
            self.hide_s = self.dice.between(1.0, 5.0);
            if dist(*me.pos, me.home.hole) > 0.01 {
                self.act = Act::Retire;
            }
        }
        self.stay_s = self.dice.between(5.0, 30.0);
    }

    fn flick_pennant(&mut self, sea: &Sea, dt: f32) {
        self.flick_s -= dt;
        if self.flick_s > 0.0 || self.act == Act::InHole && sea.light < DUSK {
            return;
        }
        self.flicks += 1;
        if self.bout > 0 {
            self.bout -= 1;
            self.flick_s = 0.33;
        } else {
            self.bout = 1 + (self.dice.roll() * 3.0) as u32;
            self.flick_s = self.dice.between(1.8, 7.0);
        }
    }

    fn hover(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        if sea.light < DUSK {
            self.act = Act::Retire;
            self.way.clear();
            return;
        }
        self.stay_s -= dt;
        self.snap_s -= dt;
        self.clean_s -= dt * (0.3 + me.itch);
        if let Some(&next) = self.way.last() {
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            if left < 0.25 * me.length_m && (self.way.len() > 1 || left < 0.004) {
                self.way.pop();
            }
            return;
        }
        if self.clean_s <= 0.0 && self.find_cleaner(me, sea) {
            return;
        }
        if self.stay_s <= 0.0 {
            self.stay_s = self.dice.between(me.habit.stay_s.0, me.habit.stay_s.1);
            if me.habit.picks > 0.0 && self.dice.roll() < me.habit.picks && self.find_pick(me, sea)
            {
                return;
            }
            let n = me.home.places.len();
            let to = me.home.places[((self.dice.roll() * n as f32) as usize).min(n - 1)];
            let wide = me.habit.room_m(me.length_m);
            if let Some(way) = sea.chart.way(sea.baked, *me.pos, to, wide) {
                self.place = to;
                self.way = way;
            }
            return;
        }
        if self.snap_s <= 0.0 && (me.habit.plankton || sea.food_g > 0.004) {
            // Something drifts by, upstream more often than not
            let keen = 1.0 / (0.25 + (sea.food_g / 0.02).min(1.0));
            self.snap_s = self.dice.between(1.0, 3.5) * keen;
            let aside: V3 = std::array::from_fn(|_| self.dice.between(-1.0, 1.0));
            let dir = normalize(add(aside, *me.nose, 0.9));
            let to = add(*me.pos, dir, self.dice.between(0.35, 0.9) * me.length_m);
            if sea
                .chart
                .clear(sea.baked, *me.pos, to, me.habit.room_m(me.length_m))
            {
                self.way = vec![to];
                self.act = Act::Snap;
                return;
            }
        }
        // It rides up and down with the water, a few millimetres
        let t = self.clock + 40.0 * (me.id % 7) as f32;
        let ride = [
            0.0030 * (0.61 * t).sin() + 0.0015 * (1.7 * t).sin(),
            0.0035 * (0.47 * t).sin(),
            0.0025 * (0.53 * t + 1.0).sin(),
        ];
        let ride = ride.map(|r| me.habit.bob * r);
        if me.habit.shelter != Shelter::Hole && dist(self.place, *me.pos) > me.length_m {
            // Pushed off, or it gave up on its way
            self.place = *me.pos;
        }
        let to = add(self.place, ride, 1.0);
        self.swim_to(me, sea, to, 0.9, dt);
    }

    /// Swim towards `to` at up to `lengths` body lengths per second, slowing down before it.
    /// Returns how far it is (m).
    fn swim_to(&mut self, me: &mut Swimmer, sea: &Sea, to: V3, lengths: f32, dt: f32) -> f32 {
        let l = me.length_m;
        let left = dist(to, *me.pos);
        let last = self.way.len() <= 1;
        let top = lengths * l;
        let pace = if last && self.act != Act::Flee {
            top.min(2.5 * left)
        } else {
            top
        };
        let ahead = normalize(std::array::from_fn(|k| to[k] - me.pos[k]));
        let quick = if lengths > 2.0 { 14.0 } else { 3.5 };
        let ease = 1.0 - (-quick * dt).exp();
        for k in 0..3 {
            self.vel[k] += (pace * ahead[k] - self.vel[k]) * ease;
        }
        if me.habit.shelter != Shelter::Hole {
            self.make_way(me, sea, dt);
        }
        // Closer than its way was planned, or the two would work against each other
        let slack = if me.habit.shelter == Shelter::Hole {
            1.0
        } else {
            0.7
        };
        let was = *me.pos;
        self.move_by(me, sea, slack * me.habit.room_m(l), dt);

        // One that gets nowhere looks for another way
        if me.habit.shelter != Shelter::Hole && !self.way.is_empty() {
            let got_on = dist(was, *me.pos) > 0.15 * l * dt;
            self.stuck_s = if got_on { 0.0 } else { self.stuck_s + dt };
            if self.stuck_s > 1.5 {
                self.stuck_s = 0.0;
                self.way.clear();
                self.stay_s = 0.0;
                if self.act == Act::Pick {
                    self.act = Act::Hover;
                }
            }
        }

        let speed = dist(self.vel, [0.0; 3]);
        let into = into_current(sea.flow, *me.pos, *me.nose, me.habit.snout_up);
        let mut going = normalize(self.vel);
        if me.habit.shelter != Shelter::Hole {
            // Up and down it swims at a slant, not on its head
            going = slanted(going, *me.nose);
        }
        let w = ((speed / l - 0.35) / 0.5).clamp(0.0, 1.0);
        let want = normalize(std::array::from_fn(|k| w * going[k] + (1.0 - w) * into[k]));
        let most = if lengths > 2.0 { 11.0 } else { me.habit.turn } * dt;
        if me.habit.shelter == Shelter::Hole {
            turn(me.nose, want, most);
        } else {
            turn_level(me.nose, slanted(want, *me.nose), most);
        }
        left
    }

    /// Drift off from other fishes that come too close.
    fn make_way(&mut self, me: &Swimmer, sea: &Sea, dt: f32) {
        for (p, l) in sea.others {
            let near = 0.45 * (l + me.length_m);
            let gap = dist(*p, *me.pos);
            if gap < near {
                let off = normalize(std::array::from_fn(|k| me.pos[k] - p[k]));
                self.vel = add(self.vel, off, 4.0 * me.length_m * (1.0 - gap / near) * dt);
            }
        }
    }

    /// Choose a patch of rock or glass near by to pick at. Returns whether it found one.
    fn find_pick(&mut self, me: &Swimmer, sea: &Sea) -> bool {
        let p = &sea.baked.patches;
        let wide = 0.8 * me.habit.room_m(me.length_m);
        let mut best: Option<(f32, V3, V3)> = None;
        for _ in 0..80 {
            let i = ((self.dice.roll() * p.len() as f32) as usize).min(p.len() - 1);
            let n = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let grows = PatchMaterial::from_u8(p.material[i]) != PatchMaterial::SandTop;
            // Not from right above or below
            if !grows || n[1].abs() > 0.85 {
                continue;
            }
            let at = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            let stand = add(at, n, (0.40 + 0.03) * me.length_m);
            let far = dist(stand, *me.pos) + 0.25 * self.dice.roll();
            if best.is_some_and(|b| b.0 <= far)
                || dist(stand, me.home.mouth) > me.habit.range_m
                || sea.chart.room_at(sea.baked, stand) < wide
                || sea.chart.room_at(sea.baked, add(at, n, 0.15 * me.length_m)) < 0.08 * me.length_m
            {
                continue;
            }
            best = Some((far, stand, n));
        }
        let Some((_, stand, n)) = best else {
            return false;
        };
        let wide = me.habit.room_m(me.length_m);
        let Some(way) = sea.chart.way(sea.baked, *me.pos, stand, wide) else {
            return false;
        };
        self.way = way;
        self.place = stand;
        self.into = n.map(|x| -x);
        self.bites = (2.0 + 5.0 * self.dice.roll()).floor();
        self.act = Act::Pick;
        true
    }

    /// Swim up to the patch and pick at it, a bite or two a second.
    fn pick(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        const BITES_PER_S: f32 = 1.8;
        if sea.light < DUSK {
            self.act = Act::Retire;
            self.way.clear();
            return;
        }
        if let Some(&next) = self.way.last() {
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            let near = if self.way.len() > 1 { 0.25 } else { 0.10 };
            if left < near * me.length_m {
                self.way.pop();
            }
            return;
        }
        turn(me.nose, self.into, 1.2 * me.habit.turn * dt);
        let ready = dot(*me.nose, self.into) > 0.97;
        let mut dip = 0.0;
        if ready {
            let was = self.bites;
            self.bites -= BITES_PER_S * dt;
            dip = (std::f32::consts::PI * self.bites.rem_euclid(1.0)).sin();
            self.gape = self.gape.max(0.9 * dip);
            if was.ceil() != self.bites.ceil() {
                // Along a little with every bite
                let aside = cross([0.0, 1.0, 0.0], self.into);
                let step = self.dice.between(-0.05, 0.05) * me.length_m;
                self.place = add(self.place, aside, step);
            }
        }
        let to = add(self.place, self.into, 0.035 * dip * me.length_m);
        let was = *me.pos;
        let ease = 1.0 - (-9.0 * dt).exp();
        *me.pos = std::array::from_fn(|k| was[k] + (to[k] - was[k]) * ease);
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(1e-4));
        if self.bites <= 0.0 {
            self.act = Act::Hover;
            self.vel = me.nose.map(|x| -0.5 * me.length_m * x);
            self.stay_s = self.dice.between(0.0, 0.6);
            self.place = add(*me.pos, *me.nose, -0.25 * me.length_m);
        }
    }

    /// Take the step, but not into anything.
    fn move_by(&mut self, me: &mut Swimmer, sea: &Sea, room: f32, dt: f32) {
        let to = add(*me.pos, self.vel, dt);
        let have = sea.chart.room_at(sea.baked, to);
        *me.pos = to;
        if have < room {
            // Along the wall instead, and gently off it
            let off = sea.chart.away(sea.baked, to);
            let push = ((room - have) * 6.0 * dt).min(0.1 * dt);
            *me.pos = add(to, off, push + (-dot(self.vel, off)).max(0.0) * dt);
        }
    }

    fn go_in(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let fleeing = self.act == Act::Flee;
        let home = me.home;
        // Into the crown of a coral from above, into a hole straight on
        let up = match me.habit.shelter {
            Shelter::Host => normalize(std::array::from_fn(|k| home.mouth[k] - home.hole[k])),
            _ => home.out,
        };
        let depth = dot(std::array::from_fn(|k| me.pos[k] - home.hole[k]), up);
        let aside = dist(*me.pos, add(home.hole, up, depth));
        let size = if me.habit.shelter == Shelter::Hole {
            1.0
        } else {
            (me.length_m / 0.06).max(1.0)
        };
        let before = dist(*me.pos, home.mouth);
        let inside = aside < 0.012 * size && depth < dist(home.mouth, home.hole) + 0.008;
        if !inside && before > 0.006 {
            if self.way.is_empty() {
                let wide = me.habit.room_m(me.length_m);
                let way = sea.chart.way(sea.baked, *me.pos, home.mouth, wide);
                self.way = way.unwrap_or_else(|| vec![home.mouth]);
            }
            let next = *self.way.last().expect("not empty");
            let left = self.swim_to(
                me,
                sea,
                next,
                if fleeing { DART } else { me.habit.cruise },
                dt,
            );
            if left < if fleeing { 0.02 } else { 0.012 } * size && self.way.len() > 1 {
                self.way.pop();
            }
            // Too fast to stop at the mouth: straight on in
            if !(fleeing && left < 0.014 * size && self.way.len() <= 1) {
                return;
            }
        }
        self.way.clear();
        // Head first in a fright, else turned round and backwards
        let want = if fleeing {
            home.out.map(|x| -x)
        } else {
            home.out
        };
        let facing = dot(*me.nose, want);
        turn(me.nose, want, if fleeing { 16.0 } else { 2.6 } * dt);
        let pace = if fleeing {
            DART * 0.7
        } else {
            BACK_IN * ((facing - 0.80) / 0.15).clamp(0.0, 1.0)
        } * me.length_m;
        let left = dist(*me.pos, home.hole);
        // Back to the middle of the way in first, or a larger fish hangs on its edge
        let aim = match me.habit.shelter {
            Shelter::Hole => home.hole,
            _ => add(home.hole, up, (depth - 0.012 + 3.0 * aside).max(0.0)),
        };
        let ahead = normalize(std::array::from_fn(|k| aim[k] - me.pos[k]));
        let v = pace.min(6.0 * left);
        let ease = 1.0 - (-10.0 * dt).exp();
        for k in 0..3 {
            self.vel[k] += (v * ahead[k] - self.vel[k]) * ease;
        }
        self.move_by(me, sea, 0.6 * HOLE_ROOM_M, dt);
        if left < 0.004 {
            self.act = Act::InHole;
            self.hide_s = self.dice.between(6.0, 20.0);
        }
    }

    fn lie(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        // Turned round, it looks out
        turn(me.nose, me.home.out, 5.0 * dt);
        let ease = 1.0 - (-4.0 * dt).exp();
        let breath = 0.0006 * (1.3 * self.clock).sin();
        let to = add(me.home.hole, me.home.out, breath);
        *me.pos = std::array::from_fn(|k| me.pos[k] + (to[k] - me.pos[k]) * ease);
        self.vel = [0.0; 3];
        if sea.light < DUSK {
            self.hide_s = self.hide_s.max(3.0);
            return;
        }
        self.hide_s -= dt;
        if self.hide_s <= 0.0 && dot(*me.nose, me.home.out) > 0.95 {
            self.act = Act::Hover;
            let n = me.home.places.len();
            self.place = me.home.places[((self.dice.roll() * n as f32) as usize).min(n - 1)];
            self.way = sea
                .chart
                .way(
                    sea.baked,
                    me.home.mouth,
                    self.place,
                    me.habit.room_m(me.length_m),
                )
                .unwrap_or_else(|| vec![self.place]);
            self.way.push(me.home.mouth);
            self.stay_s = self.dice.between(me.habit.stay_s.0, me.habit.stay_s.1);
        }
    }

    fn find_cleaner(&mut self, me: &Swimmer, sea: &Sea) -> bool {
        self.clean_s = 20.0;
        let mut free: Vec<&Station> = sea.cleaners.iter().collect();
        free.retain(|c| c.free && !sea.taken.contains(&c.id));
        // A larger fish stops further off
        let wide = me.habit.room_m(me.length_m);
        let more = (0.4 * (me.length_m - 0.07)).max(0.0);
        free.sort_by(|a, b| dist(a.pos, *me.pos).total_cmp(&dist(b.pos, *me.pos)));
        for c in free {
            // A place a few centimetres off, in the open, in plain sight of it, where it can come
            let spot = all_ways()
                .filter(|w| dot(*w, c.normal) > 0.25)
                .flat_map(|w| [0.055, 0.07, 0.09].map(|r| add(c.pos, w, r + more)))
                .filter(|p| {
                    let from = add(c.pos, c.normal, 0.016);
                    sea.chart.room_at(sea.baked, *p) > 0.028_f32.max(wide)
                        && sea.chart.clear(sea.baked, from, *p, 0.006)
                        && sea
                            .water
                            .course(c.pos, c.normal, *p, towards(*p, c.pos))
                            .is_some()
                })
                .max_by(|a, b| {
                    let like = |p: V3| p[2] - 0.5 * dist(p, c.pos);
                    like(*a).total_cmp(&like(*b))
                });
            let way = spot.and_then(|p| Some((p, sea.chart.way(sea.baked, *me.pos, p, wide)?)));
            if let Some((p, way)) = way {
                self.act = Act::Visit;
                self.host = Some(c.id);
                self.place = p;
                self.way = way;
                self.waited = 0.0;
                self.served = false;
                return true;
            }
        }
        false
    }

    fn visit(&mut self, me: &mut Swimmer, sea: &Sea, dt: f32) {
        let host = sea.cleaners.iter().find(|c| Some(c.id) == self.host);
        let on_me = host.is_some_and(|c| c.on == Some(me.id));
        self.served |= on_me;
        let done = match host {
            None => true,
            // It has left again, or never came
            Some(_) => (self.served && !on_me) || (!self.served && self.waited > 30.0),
        };
        if done || sea.light < DUSK {
            self.act = Act::Hover;
            self.host = None;
            self.way.clear();
            self.stay_s = 0.5;
            let again = if self.served {
                (240.0, 600.0)
            } else {
                (40.0, 120.0)
            };
            self.clean_s = self.dice.between(again.0, again.1);
            // Shakes itself, and off
            self.bout = 2;
            self.flick_s = 0.0;
            return;
        }
        if let Some(&next) = self.way.last() {
            let left = self.swim_to(me, sea, next, me.habit.cruise, dt);
            if left < 0.012 && (self.way.len() > 1 || left < 0.005) {
                self.way.pop();
            }
            return;
        }
        // Side on to the shrimp, snout a little up, mouth ajar, still but for its breath
        self.waited += dt;
        let host = host.expect("not done").pos;
        let to: V3 = std::array::from_fn(|k| host[k] - self.place[k]);
        let mut across = normalize(cross([0.0, 1.0, 0.0], to));
        if !on_me && dot(across, *me.nose) < 0.0 {
            across = across.map(|x| -x);
        }
        if !on_me {
            let want = normalize(add(across, [0.0, 0.30, 0.0], 1.0));
            turn(me.nose, want, 1.8 * dt);
        }
        self.gape = self.gape.max(0.35);
        let ride = [0.0, 0.0012 * (0.7 * self.clock).sin(), 0.0];
        let ease = 1.0 - (-2.0 * dt).exp();
        let place = add(self.place, ride, 1.0);
        let was = *me.pos;
        *me.pos = std::array::from_fn(|k| was[k] + (place[k] - was[k]) * ease);
        self.vel = std::array::from_fn(|k| (me.pos[k] - was[k]) / dt.max(1e-4));
    }
}

fn towards(from: V3, to: V3) -> V3 {
    normalize(std::array::from_fn(|k| to[k] - from[k]))
}

/// Which way a hovering fish points: into the current, its snout `up`.
fn into_current(flow: &FlowFieldCache, p: V3, nose: V3, up: f32) -> V3 {
    let v = current(flow, p);
    let speed = v[0].hypot(v[2]);
    // In still water it stays as it is
    let w = (speed / 0.015).min(1.0);
    let level = normalize([nose[0], 0.0, nose[2]]);
    let against = [-v[0] / speed.max(1e-5), 0.0, -v[2] / speed.max(1e-5)];
    let dir = normalize(std::array::from_fn(|k| {
        w * against[k] + (1.0 - w) * level[k]
    }));
    normalize([dir[0], up, dir[2]])
}

/// `v` at a slant of 30 degrees at most; one that points straight up or down gets the heading of `to`.
fn slanted(v: V3, to: V3) -> V3 {
    let far = |v: V3| v[0].hypot(v[2]);
    let slant = v[1].clamp(-0.5, 0.5);
    let level = if far(v) > 0.3 { v } else { to };
    let k = (1.0 - slant * slant).sqrt() / far(level).max(1e-3);
    normalize([k * level[0], slant, k * level[2]])
}

/// Like [`turn`], but round sideways and never over its head.
fn turn_level(nose: &mut V3, want: V3, most: f32) {
    use std::f32::consts::{PI, TAU};
    let yaw = nose[0].atan2(nose[2]);
    let left = (want[0].atan2(want[2]) - yaw + PI).rem_euclid(TAU) - PI;
    // The last of it slowly
    let ease = 1.0 - (-most * 3.0 / left.abs().max(0.15)).exp();
    let yaw = yaw + left.signum() * most.min(left.abs() * ease);
    let slant = nose[1] + (want[1] - nose[1]).clamp(-most, most) * ease.max(0.02);
    let level = (1.0 - slant * slant).max(0.0).sqrt();
    *nose = [level * yaw.sin(), slant, level * yaw.cos()];
}

/// Turn `nose` towards `want` by at most `most` (rad).
fn turn(nose: &mut V3, want: V3, most: f32) {
    let cos = dot(*nose, want).clamp(-1.0, 1.0);
    let angle = cos.acos();
    if angle < 1e-4 {
        return;
    }
    let mut aside: V3 = std::array::from_fn(|k| want[k] - cos * nose[k]);
    if dist(aside, [0.0; 3]) < 1e-3 {
        // Dead astern: round sideways
        aside = cross([0.0, 1.0, 0.0], *nose);
        if dist(aside, [0.0; 3]) < 1e-3 {
            aside = [1.0, 0.0, 0.0];
        }
    }
    let aside = normalize(aside);
    // The last of it slowly
    let a = most.min(angle * (1.0 - (-most * 3.0 / angle.max(0.15)).exp()).max(0.02));
    *nose = normalize(std::array::from_fn(|k| {
        nose[k] * a.cos() + aside[k] * a.sin()
    }));
}
