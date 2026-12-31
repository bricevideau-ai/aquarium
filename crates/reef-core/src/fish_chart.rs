//! A chart of the open water, and ways through it for the fishes ([`crate::fish_swim`]).
//! The numbers are assumed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rayon::prelude::*;
use reef_procgen::BakedAquascape;

use crate::fish_swim::rest;
use crate::flow::FlowFieldCache;
use crate::nearby::Nearby;
use crate::sandbed::SandSurface;
use crate::vec3::{add_scaled, dist, normalize, V3};

/// Cells of the map of open water (m).
const CELL_M: f32 = 0.015;
/// The panes count as this much thicker, and the water as this much shallower (m).
const PANE_M: f32 = 0.004;
const SURFACE_M: f32 = 0.02;
/// How far apart the room is looked up along a straight way, and to either side to find the way out of a
/// tight place (m).
const STEP_M: f32 = 0.006;
const LOOK_M: f32 = 0.003;
/// The step from a cell to each of its neighbours has a number below `STEPS`; number `STILL` is no step.
pub(crate) const STEPS: i32 = 27;
const STILL: i32 = 13;

/// Which way `room` grows fastest at `q`.
fn uphill(q: V3, room: impl Fn(V3) -> f32) -> V3 {
    normalize(std::array::from_fn(|k| {
        let (mut a, mut b) = (q, q);
        a[k] += LOOK_M;
        b[k] -= LOOK_M;
        room(a) - room(b)
    }))
}

/// How a way through open water is chosen.
mod way {
    /// Where it starts and ends in a tight place, it asks for this share of the room there.
    pub const ENDS: f32 = 0.9;
    /// Tight cells are allowed this close to the start: so many times the room it needs, and at least so far (m).
    pub const START: f32 = 1.5;
    pub const START_M: f32 = 0.03;
    /// Rather around than tight along the rock: cells right at it count this much more than open water, less and
    /// less up to so many times the room it needs, or this far (m).
    pub const TIGHT: f32 = 1.5;
    pub const OPEN: f32 = 1.5;
    pub const OPEN_M: f32 = 0.035;
    /// Lengths are counted in whole parts, this many to a cell.
    pub const PARTS: f32 = 1000.0;
    /// Corners are cut where this share of the room is left.
    pub const CUT: f32 = 0.85;
}
/// To feed on a surface it needs this much room (m) at this distance from it (m).
const MOUTH_ROOM_M: f32 = 0.012;
const MOUTH_OFF_M: f32 = 0.030;

/// Open water and what is in the way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chart {
    n: [usize; 3],
    /// Room (m) at the middle of each cell.
    pub(crate) room: Vec<f32>,
    /// Corals, as balls.
    balls: Nearby,
    /// Soft crowns that a clownfish may live in, the best first.
    pub(crate) hosts: Vec<(V3, f32)>,
    /// The sand as it lies now, where an animal digs; otherwise that of the new tank counts, from which it differs
    /// by millimetres.
    ground: Option<Ground>,
}

/// Heights of the sand (m) on a grid `nx` wide, of cells `dx` (m).
#[derive(Clone, Debug, Default)]
struct Ground {
    h: Vec<f32>,
    nx: usize,
    dx: f32,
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
            balls: Nearby::new(balls),
            hosts,
            ground: None,
        };
        let room = (0..n[0] * n[1] * n[2])
            .into_par_iter()
            .map(|c| chart.room_at(baked, chart.middle(c)))
            .collect();
        chart.room = room;
        chart
    }

    /// Height of the sand at `(x, z)` (m).
    pub(crate) fn sand_y(&self, baked: &BakedAquascape, x: f32, z: f32) -> f32 {
        match &self.ground {
            Some(g) => crate::sandbed::bilinear(&g.h, g.nx, g.h.len() / g.nx, g.dx, x, z),
            None => baked.field.sand_height(x, z),
        }
    }

    /// An animal digs: take the sand as it lies now, and map the water over it again where `moved` says so.
    pub(crate) fn follow_ground(
        &mut self,
        baked: &BakedAquascape,
        sand: &SandSurface,
        moved: impl Fn(f32, f32) -> bool + Sync,
    ) {
        /// It has to have moved by this much (m).
        const MOVED_M: f32 = 0.003;
        /// The water up to this far over the sand is mapped again (m).
        const OVER_M: f32 = 0.08;
        if let Some(g) = &self.ground {
            let same = |(a, b): (&f32, &f32)| (a - b).abs() < MOVED_M;
            if g.h.iter().zip(&sand.h).all(same) {
                return;
            }
        }
        self.ground = Some(Ground {
            h: sand.h.clone(),
            nx: sand.nx,
            dx: sand.dx,
        });
        let room: Vec<f32> = (0..self.room.len())
            .into_par_iter()
            .map(|c| {
                let q = self.middle(c);
                let near = moved(q[0], q[2]) && q[1] < self.sand_y(baked, q[0], q[2]) + OVER_M;
                if near {
                    self.room_at(baked, q)
                } else {
                    self.room[c]
                }
            })
            .collect();
        self.room = room;
    }

    pub(crate) fn middle(&self, c: usize) -> V3 {
        self.steps_to(c).map(|i| (i as f32 + 0.5) * CELL_M)
    }

    /// Where cell `c` is, counted along each axis.
    fn steps_to(&self, c: usize) -> [usize; 3] {
        [
            c % self.n[0],
            c / self.n[0] % self.n[1],
            c / (self.n[0] * self.n[1]),
        ]
    }

    pub(crate) fn cell(&self, p: V3) -> usize {
        let i: [usize; 3] =
            std::array::from_fn(|k| ((p[k] / CELL_M).max(0.0) as usize).min(self.n[k] - 1));
        i[0] + self.n[0] * (i[1] + self.n[1] * i[2])
    }

    /// Distance (m) from `q` to the nearest solid thing, or to a little below the surface.
    pub(crate) fn room_at(&self, baked: &BakedAquascape, q: V3) -> f32 {
        let field = &baked.field;
        let tank = &field.tank;
        let walls = (q[0].min(tank.length_x - q[0])).min(q[2].min(tank.depth_z - q[2])) - PANE_M;
        let sand = q[1] - self.sand_y(baked, q[0], q[2]);
        let surface = tank.water_surface_y - SURFACE_M - q[1];
        let open = field.eval_rock_sdf(q).min(sand).min(surface).min(walls);
        self.balls.room(q, open)
    }

    /// Away from the nearest solid thing.
    pub(crate) fn away(&self, baked: &BakedAquascape, q: V3) -> V3 {
        uphill(q, |p| self.room_at(baked, p))
    }

    /// Distance (m) to rock, sand and glass; corals give way.
    pub(crate) fn solid_at(&self, baked: &BakedAquascape, q: V3) -> f32 {
        let field = &baked.field;
        let tank = &field.tank;
        let walls = (q[0].min(tank.length_x - q[0])).min(q[2].min(tank.depth_z - q[2]));
        let sand = q[1] - self.sand_y(baked, q[0], q[2]);
        field.eval_rock_sdf(q).min(sand).min(walls)
    }

    pub(crate) fn away_from_solid(&self, baked: &BakedAquascape, q: V3) -> V3 {
        uphill(q, |p| self.solid_at(baked, p))
    }

    /// The ground at most `down` (m) below `q` that a fish can rest on, and the way up from it. `None` if
    /// it is too steep, or a coral.
    pub(crate) fn seat(&self, baked: &BakedAquascape, q: V3, down: f32) -> Option<(V3, V3)> {
        let field = &baked.field;
        let mut p = q;
        for _ in 0..rest::LOOKS {
            let room = self.room_at(baked, p);
            if room < rest::TOUCH_M {
                // At the ground the field of its own, not a pane or a coral, is what is near
                let bare = field
                    .eval_rock_sdf(p)
                    .min(p[1] - self.sand_y(baked, p[0], p[2]));
                let up = self.away(baked, p);
                return (bare < 2.0 * rest::TOUCH_M && up[1] > rest::LEVEL).then_some((p, up));
            }
            p[1] -= room;
            if q[1] - p[1] > down {
                return None;
            }
        }
        None
    }

    /// Whether the straight way keeps `room` to everything.
    pub(crate) fn clear(&self, baked: &BakedAquascape, a: V3, b: V3, room: f32) -> bool {
        let steps = (dist(a, b) / STEP_M).ceil().max(1.0) as usize;
        (0..=steps).all(|i| {
            let t = i as f32 / steps as f32;
            let q = std::array::from_fn(|k| a[k] + t * (b[k] - a[k]));
            self.room_at(baked, q) >= room
        })
    }

    /// Corners of a way through open water from `a` to `b`, the next one last. `None` if there is
    /// no way.
    pub(crate) fn way(&self, baked: &BakedAquascape, a: V3, b: V3, wide: f32) -> Option<Vec<V3>> {
        let near_ends = wide
            .min(way::ENDS * self.room_at(baked, a))
            .min(way::ENDS * self.room_at(baked, b));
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
            let at = self.steps_to(c).map(|i| i as i32);
            for k in 0..STEPS {
                let step = step(k);
                let to: [i32; 3] = std::array::from_fn(|i| at[i] + step[i]);
                if k == STILL || (0..3).any(|i| to[i] < 0 || to[i] >= self.n[i] as i32) {
                    continue;
                }
                let t = to[0] as usize + self.n[0] * (to[1] as usize + self.n[1] * to[2] as usize);
                let room = self.room[t];
                if room < wide
                    && t != goal
                    && dist(self.middle(t), a) > way::START_M.max(way::START * wide)
                {
                    continue;
                }
                let far = (step.iter().map(|s| s * s).sum::<i32>() as f32).sqrt();
                let plenty = way::OPEN_M.max(way::OPEN * wide);
                let tight = 1.0 + way::TIGHT * (1.0 - (room / plenty).clamp(0.0, 1.0));
                let to_d = d + (way::PARTS * far * tight) as u32;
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
                .find(|&j| self.clear(baked, cells[i], cells[j], way::CUT * wide))
                .unwrap_or(i + 1);
            way.push(cells[next]);
            i = next;
        }
        way.reverse();
        Some(way)
    }

    /// The cells that a fish which needs `wide` (m) of room can swim to from `from`.
    pub(crate) fn reach(&self, from: V3, wide: f32) -> Vec<bool> {
        let mut there = vec![false; self.room.len()];
        let start = self.cell(from);
        there[start] = true;
        let mut open = vec![start];
        while let Some(c) = open.pop() {
            let at = self.steps_to(c);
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
        self.room[self.cell(add_scaled(p, n, MOUTH_OFF_M))] > MOUTH_ROOM_M
    }
}

/// Water velocity (m/s) at `p` in the tank's mean flow.
pub(crate) fn current(flow: &FlowFieldCache, p: V3) -> V3 {
    let (x, y, z) = flow.bulk_dims.world_to_clamped_cell(p);
    let i = x + flow.bulk_dims.nx as usize * (y + flow.bulk_dims.ny as usize * z);
    [flow.bulk_vel_x[i], flow.bulk_vel_y[i], flow.bulk_vel_z[i]]
}

/// Step number `k` of `STEPS`, along each axis.
fn step(k: i32) -> [i32; 3] {
    [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1]
}

/// The directions of all steps.
pub(crate) fn all_ways() -> impl Iterator<Item = V3> {
    (0..STEPS)
        .filter(|k| *k != STILL)
        .map(|k| normalize(step(k).map(|s| s as f32)))
}
