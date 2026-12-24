//! How the viewer's fishes move from moment to moment: holding a place in the current, snapping at
//! drifting food, darting into their hole, and holding still for a cleaner shrimp.
//!
//! Only the viewer moves fishes at this pace. The simulation's own steps put them at their hole or
//! at their feeding place, by the light.
//!
//! From descriptions (FishBase; aquarium keepers): a firefish hovers a
//! short way over its hole, facing the current, feeds on what drifts by, flicks its first dorsal
//! fin, and darts into the hole at any threat and at dusk. Speeds and times are assumed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use reef_kernels::sdf_math::hash_u32;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::flow::FlowFieldCache;
use crate::shrimp_swim::Water;
use crate::urchin::{cross, dist, normalize};

type V3 = [f32; 3];

/// Cells of the map of open water (m), and the room (m) a fish keeps to solid things on its way.
const CELL_M: f32 = 0.015;
const ROOM_M: f32 = 0.013;
/// A hole must be this wide (m from its middle line to the rock).
const HOLE_ROOM_M: f32 = 0.0065;
/// How far around the hole it feeds (m).
const RANGE_M: f32 = 0.17;

/// Speeds in body lengths per second: from place to place, after food, in a fright, backing into
/// the hole.
const CRUISE: f32 = 1.3;
const SNAP: f32 = 4.0;
const DART: f32 = 11.0;
const BACK_IN: f32 = 0.6;
/// How close a large animal has to come to frighten it (m).
const FRIGHT_M: f32 = 0.045;
/// Light relative to midday below which it stays in its hole.
const DUSK: f32 = 0.06;

fn add(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + k * b[i])
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Open water and what is in the way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chart {
    n: [usize; 3],
    /// Room (m) at the middle of each cell.
    room: Vec<f32>,
    /// Corals, as balls.
    balls: Vec<(V3, f32)>,
}

impl Chart {
    pub(crate) fn is_drawn(&self) -> bool {
        !self.room.is_empty()
    }

    pub(crate) fn draw(baked: &BakedAquascape, balls: Vec<(V3, f32)>) -> Self {
        let tank = &baked.field.tank;
        let n = [tank.length_x, tank.water_surface_y, tank.depth_z]
            .map(|l| (l / CELL_M).ceil() as usize);
        let mut chart = Self {
            n,
            room: Vec::new(),
            balls,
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
    fn way(&self, baked: &BakedAquascape, a: V3, b: V3) -> Option<Vec<V3>> {
        let near_ends = ROOM_M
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
                if room < ROOM_M && t != goal && dist(self.middle(t), a) > 0.03 {
                    continue;
                }
                let far = (step.iter().map(|s| s * s).sum::<i32>() as f32).sqrt();
                // Rather around than tight along the rock
                let tight = 1.0 + 1.5 * (1.0 - (room / 0.035).clamp(0.0, 1.0));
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
                .find(|&j| self.clear(baked, cells[i], cells[j], 0.85 * ROOM_M))
                .unwrap_or(i + 1);
            way.push(cells[next]);
            i = next;
        }
        way.reverse();
        Some(way)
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
    pub(crate) fn is_open(&self, baked: &BakedAquascape, chart: &Chart) -> bool {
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
                && chart.way(baked, self.mouth, p).is_some()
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
}

/// The body that is moved.
pub(crate) struct Swimmer<'a> {
    pub id: u32,
    pub length_m: f32,
    pub itch: f32,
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
        let near = |t: &(V3, f32)| dist(t.0, *me.pos) < t.1 + FRIGHT_M;
        if sea.threats.iter().any(near) {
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
        }
        let spread = match self.act {
            Act::Hover | Act::Visit => 1.0,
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
            let left = self.swim_to(me, sea, next, CRUISE, dt);
            if left < 0.25 * me.length_m && (self.way.len() > 1 || left < 0.004) {
                self.way.pop();
            }
            return;
        }
        if self.clean_s <= 0.0 && self.find_cleaner(me, sea) {
            return;
        }
        if self.stay_s <= 0.0 {
            self.stay_s = self.dice.between(12.0, 45.0);
            let n = me.home.places.len();
            let to = me.home.places[((self.dice.roll() * n as f32) as usize).min(n - 1)];
            if let Some(way) = sea.chart.way(sea.baked, *me.pos, to) {
                self.place = to;
                self.way = way;
            }
            return;
        }
        if self.snap_s <= 0.0 {
            // Something drifts by, upstream more often than not
            let keen = 1.0 / (0.25 + (sea.food_g / 0.02).min(1.0));
            self.snap_s = self.dice.between(1.0, 3.5) * keen;
            let aside: V3 = std::array::from_fn(|_| self.dice.between(-1.0, 1.0));
            let dir = normalize(add(aside, *me.nose, 0.9));
            let to = add(*me.pos, dir, self.dice.between(0.35, 0.9) * me.length_m);
            if sea.chart.clear(sea.baked, *me.pos, to, ROOM_M) {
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
        self.move_by(me, sea, ROOM_M, dt);

        let speed = dist(self.vel, [0.0; 3]);
        let into = into_current(sea.flow, *me.pos, *me.nose);
        let going = normalize(self.vel);
        let w = ((speed / l - 0.35) / 0.5).clamp(0.0, 1.0);
        let want = normalize(std::array::from_fn(|k| w * going[k] + (1.0 - w) * into[k]));
        turn(me.nose, want, if lengths > 2.0 { 11.0 } else { 2.6 } * dt);
        left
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
        let depth = dot(std::array::from_fn(|k| me.pos[k] - home.hole[k]), home.out);
        let aside = dist(*me.pos, add(home.hole, home.out, depth));
        let before = dist(*me.pos, home.mouth);
        let inside = aside < 0.012 && depth < dist(home.mouth, home.hole) + 0.008;
        if !inside && before > 0.006 {
            if self.way.is_empty() {
                let way = sea.chart.way(sea.baked, *me.pos, home.mouth);
                self.way = way.unwrap_or_else(|| vec![home.mouth]);
            }
            let next = *self.way.last().expect("not empty");
            let left = self.swim_to(me, sea, next, if fleeing { DART } else { CRUISE }, dt);
            if left < if fleeing { 0.02 } else { 0.012 } && self.way.len() > 1 {
                self.way.pop();
            }
            // Too fast to stop at the mouth: straight on in
            if !(fleeing && left < 0.014 && self.way.len() <= 1) {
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
        let ahead = normalize(std::array::from_fn(|k| home.hole[k] - me.pos[k]));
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
                .way(sea.baked, me.home.mouth, self.place)
                .unwrap_or_else(|| vec![self.place]);
            self.way.push(me.home.mouth);
            self.stay_s = self.dice.between(12.0, 45.0);
        }
    }

    fn find_cleaner(&mut self, me: &Swimmer, sea: &Sea) -> bool {
        self.clean_s = 20.0;
        let mut free: Vec<&Station> = sea.cleaners.iter().collect();
        free.retain(|c| c.free && !sea.taken.contains(&c.id));
        free.sort_by(|a, b| dist(a.pos, *me.pos).total_cmp(&dist(b.pos, *me.pos)));
        for c in free {
            // A place a few centimetres off, in the open, in plain sight of it, where it can come
            let spot = all_ways()
                .filter(|w| dot(*w, c.normal) > 0.25)
                .flat_map(|w| [0.055, 0.07, 0.09].map(|r| add(c.pos, w, r)))
                .filter(|p| {
                    let from = add(c.pos, c.normal, 0.016);
                    sea.chart.room_at(sea.baked, *p) > 0.028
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
            let way = spot.and_then(|p| Some((p, sea.chart.way(sea.baked, *me.pos, p)?)));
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
            let left = self.swim_to(me, sea, next, CRUISE, dt);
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

/// Which way a hovering fish points: into the current, snout a little up.
fn into_current(flow: &FlowFieldCache, p: V3, nose: V3) -> V3 {
    let v = current(flow, p);
    let speed = v[0].hypot(v[2]);
    // In still water it stays as it is
    let w = (speed / 0.015).min(1.0);
    let level = normalize([nose[0], 0.0, nose[2]]);
    let against = [-v[0] / speed.max(1e-5), 0.0, -v[2] / speed.max(1e-5)];
    let dir = normalize(std::array::from_fn(|k| {
        w * against[k] + (1.0 - w) * level[k]
    }));
    normalize([dir[0], 0.24, dir[2]])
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
