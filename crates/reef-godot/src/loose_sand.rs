//! The grains around animals that dig, moved by Godot's own physics engine (Jolt).
//!
//! The drawn grains lie still until a digging animal comes near. Then they, and grains that fill the sand under them, get
//! solid bodies: those within reach of the animal move freely, a ring around them and the lowest layer hold the rest in
//! place. Behind the animal they come to rest where they are. The simulation knows nothing of this: its sand is a surface
//! (`reef_core::sandbed`).
//!
//! On a fast graphics card that does the work instead (`grain_card`), for all animals that are heavy enough.
//!
//! The engine is made for things of 0.1 to 10 units ([Jolt's manual](https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md),
//! "in the order [0.1, 10] meters long"), so lengths are multiplied by `UNITS` in a space of their own.

use std::collections::{HashMap, HashSet};

use godot::classes::physics_server_3d::{AreaParameter, BodyMode, BodyParameter, BodyState};
use godot::classes::{MultiMesh, PhysicsServer3D};
use godot::prelude::*;
use std::f32::consts::TAU;

use crate::flowvis::next_rand;
use crate::grain_card::Card;
use reef_kernels::granular::{settling_m_s, sinks_off_m_s2};
use reef_procgen::loose_sand::{self as grains, Block, Work};
use reef_procgen::proc_mesh::cross;
use reef_procgen::sand_cover::SEEN_M;
use reef_procgen::stepping::Place;

type V3 = [f32; 3];

/// Units of the engine in a metre: a grain is 1 to 4 units wide.
const UNITS: f32 = 400.0;
/// Rubbing between grains, and between grains and the smooth skin of an animal. Assumed.
const ROUGH: f32 = 0.5;
const SMOOTH: f32 = 0.2;
/// Water slows the turning of a grain by this (1/s). Assumed.
const TURN_DRAG: f32 = 4.0;
/// Grains move this far from an animal (m); around them so wide a ring holds still, and grains are let go this much
/// further out.
const LOOSE_M: f32 = 0.011;
const RING_M: f32 = 0.007;
const LETS_GO_M: f32 = 0.004;
/// Grains are looked up again once an animal has moved this far, and all is laid afresh if it jumps (m).
const LOOK_AGAIN_M: f32 = 0.001;
const JUMP_M: f32 = 0.010;
/// An animal that moves less than this in a frame lets the grains sleep (units).
const STILL: f32 = 1e-4;
/// Under the deepest place it reaches there is at least this much sand to push away (m).
const BELOW_M: f32 = 0.006;
/// Drawn grains under the sand that are kept for this, at most.
pub const SPARE: usize = 3000;

/// Sand that rises or sinks by less than this (m) leaves the grains where the graphics card has them.
const SAME_M: f32 = 1e-4;

/// The sand stays ready for thrown grains for so long (s).
const LANDS_S: f32 = 6.0;

/// An animal in the sand, or on it and heavy enough to push grains about.
#[derive(Clone)]
pub struct Digger {
    pub key: u64,
    /// Its middle, and a circle around it that holds all of it (m).
    pub at: V3,
    pub radius: f32,
    /// How deep it gets (m); 0 for one that does not dig.
    pub deepest: f32,
    pub blocks: Vec<Block>,
    /// Radius of the edges around the blocks (m), for the graphics card.
    pub round: f32,
    pub work: Work,
}

/// A mouthful of sand on its way.
pub struct Throw {
    /// Where it leaves the mouth (m), and how fast (m/s).
    pub from: V3,
    pub speed: V3,
    /// The grains leave within this of it, and differ in speed by this share.
    pub spread_m: f32,
    pub spread: f32,
    pub grains: usize,
    /// Half the height of the smallest and largest grain (m).
    pub size_m: [f32; 2],
    pub seed: u32,
}

/// Sand that an animal carries in its claws.
pub struct Load {
    pub key: u64,
    /// Middle of the load (m), and the ways ahead and up.
    pub at: V3,
    pub ahead: V3,
    pub up: V3,
    /// Radius of the heap (m), grains in it, and half the height of the smallest and largest (m).
    pub radius_m: f32,
    pub grains: usize,
    pub size_m: [f32; 2],
    pub seed: u32,
}

/// Grains on their way with an animal, by their drawn numbers.
struct Held {
    /// How each lies in the load.
    grains: Vec<(usize, Transform3D, V3)>,
    at: Transform3D,
}

/// Sand that is ready for grains to fall on, and for how long still (s).
struct Landing {
    at: V3,
    left_s: f32,
}

/// The tank as grains see it: height of the sand, and whether a grain has room at a place.
pub trait Bed {
    fn height(&self, x: f32, z: f32) -> f32;
    fn open(&self, p: V3) -> bool;
}

/// How a grain lies: middle and turn, and half its size.
#[derive(Clone, Copy)]
pub struct Lying {
    pub at: Transform3D,
    pub half: V3,
}

impl Lying {
    pub fn drawn(&self) -> Transform3D {
        let [x, y, z] = self.half;
        let scaled = self.at.basis * Basis::from_scale(Vector3::new(x, y, z));
        Transform3D::new(scaled, self.at.origin)
    }

    fn middle(&self) -> V3 {
        self.at.origin.to_array()
    }
}

/// Width of the squares by which grains are looked up (m).
const SQUARE_M: f32 = 0.008;

fn square(v: f32) -> i32 {
    (v / SQUARE_M).floor() as i32
}

/// Grains that an animal stands on.
#[derive(Default)]
pub struct Stones {
    /// In the order of their squares.
    all: Vec<Lying>,
    /// First square (x, z), and how many there are each way.
    from: [i32; 2],
    wide: [i32; 2],
    /// Where each square begins in `all`, and the end.
    starts: Vec<u32>,
}

impl Stones {
    fn new(found: impl Iterator<Item = Lying>) -> Self {
        let place = |l: &Lying| [l.at.origin.x, l.at.origin.z].map(square);
        let mut all: Vec<([i32; 2], Lying)> = found.map(|l| (place(&l), l)).collect();
        let Some(first) = all.first().map(|s| s.0) else {
            return Self::default();
        };
        let (mut from, mut to) = (first, first);
        for (at, _) in &all {
            for k in 0..2 {
                from[k] = from[k].min(at[k]);
                to[k] = to[k].max(at[k]);
            }
        }
        let wide = [to[0] - from[0] + 1, to[1] - from[1] + 1];
        let nth = |at: [i32; 2]| ((at[0] - from[0]) * wide[1] + at[1] - from[1]) as usize;
        all.sort_unstable_by_key(|s| nth(s.0));
        let mut starts = vec![0_u32; (wide[0] * wide[1]) as usize + 1];
        for (at, _) in &all {
            starts[nth(*at) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        Self {
            all: all.into_iter().map(|s| s.1).collect(),
            from,
            wide,
            starts,
        }
    }

    /// Those in the square of this place and in the eight around it. No grain is wider than a square.
    fn around(&self, x: f32, z: f32) -> impl Iterator<Item = &Lying> {
        let at = [square(x) - self.from[0], square(z) - self.from[1]];
        let cols = (at[0] - 1).max(0)..(at[0] + 2).min(self.wide[0]);
        let rows = [(at[1] - 1).max(0), (at[1] + 2).min(self.wide[1])];
        cols.filter(move |_| rows[0] < rows[1]).flat_map(move |i| {
            let [a, b] = rows.map(|k| self.starts[(i * self.wide[1] + k) as usize] as usize);
            &self.all[a..b]
        })
    }

    /// Distance (m) from `p` to the nearest of them, less than 0 within one. Nearly right close to it; far from all of
    /// them it is `f32::MAX`.
    pub fn distance(&self, p: V3) -> f32 {
        let at = p;
        let p = Vector3::from_array(p);
        let to = |near: f32, l: &Lying| {
            let widest = l.half.iter().fold(0.0, |a: f32, h| a.max(*h));
            if (p - l.at.origin).length() - widest > near {
                return near;
            }
            let q = (l.at.basis.transposed() * (p - l.at.origin)).to_array();
            let k = |power: i32| -> f32 {
                let sum: f32 = (0..3).map(|i| (q[i] / l.half[i].powi(power)).powi(2)).sum();
                sum.sqrt()
            };
            let (inside, steep) = (k(1), k(2));
            let off = if steep < 1e-6 {
                -l.half[1]
            } else {
                inside * (inside - 1.0) / steep
            };
            near.min(off)
        };
        self.around(at[0], at[2]).fold(f32::MAX, to)
    }

    /// Height (m) of the highest of them at `x`, `z`.
    pub fn top(&self, x: f32, z: f32) -> Option<f32> {
        let of = |l: &Lying| {
            // Where a plumb line leaves the ellipsoid
            let turned = l.at.basis.transposed();
            let from = (turned * (Vector3::new(x, l.at.origin.y, z) - l.at.origin)).to_array();
            let up = (turned * Vector3::UP).to_array();
            let dot =
                |a: V3, b: V3| -> f32 { (0..3).map(|i| a[i] * b[i] / l.half[i].powi(2)).sum() };
            let (a, b, c) = (dot(up, up), dot(from, up), dot(from, from) - 1.0);
            let root = b * b - a * c;
            (root > 0.0).then(|| l.at.origin.y + (root.sqrt() - b) / a)
        };
        self.around(x, z).filter_map(of).reduce(f32::max)
    }

    /// How far (m) an animal at `at` has to be raised to clear them with its underside, which is `clears` over the
    /// ground at these places `along` and `beside` its middle. These are in its lengths.
    pub fn raise(&self, at: &Place, along: &[f32], beside: &[f32], clears: f32) -> f32 {
        /// On a wall it goes round the grains beside it: least upward part of its normal.
        const LEVEL: f32 = 0.5;
        if self.all.is_empty() || at.normal[1] < LEVEL {
            return 0.0;
        }
        let right = cross(at.normal, at.heading);
        let l = at.length_m;
        let places = along
            .iter()
            .flat_map(|a| beside.iter().map(move |b| (a, b)));
        places
            .filter_map(|(a, b)| {
                let p: V3 =
                    std::array::from_fn(|k| at.pos[k] + l * (a * at.heading[k] + b * right[k]));
                Some(self.top(p[0], p[2])? - p[1] - clears * l)
            })
            .fold(0.0, f32::max)
    }
}

/// Raised by less than this, an animal stands on the sand itself (m).
pub const RAISED_M: f32 = 1e-4;

/// How high an animal is drawn over the smooth sand that it lives on, to stand on the grains.
#[derive(Clone, Copy, Debug, Default)]
pub struct Raised {
    pub by_m: f32,
    known: bool,
}

impl Raised {
    /// Follow `to` (m): quickly up a stone, more slowly down.
    pub fn follow(&mut self, to: f32, dt: f32) -> f32 {
        const UP_PER_S: f32 = 14.0;
        const DOWN_PER_S: f32 = 5.0;
        let rate = if to > self.by_m { UP_PER_S } else { DOWN_PER_S };
        let share = if self.known {
            1.0 - (-rate * dt).exp()
        } else {
            1.0
        };
        self.known = true;
        self.by_m += (to - self.by_m) * share;
        self.by_m
    }
}

struct Solid {
    body: Rid,
    shape: Rid,
    lies: Lying,
    loose: bool,
    /// Bottom grains and rock stay where they are.
    fixed: bool,
    /// In the water: it moves until it lies still, whether or not an animal is near.
    flies: bool,
    /// It has been seen moving since it was let go.
    awoke: bool,
    /// It was thrown and has come down.
    fell: bool,
    /// Its number in the drawn grains; rock has none.
    slot: Option<usize>,
}

struct Body {
    parts: Vec<(Rid, Rid)>,
    looked_at: V3,
    last: Vec<Transform3D>,
}

#[derive(Default)]
pub struct LooseSand {
    space: Option<Rid>,
    solids: HashMap<usize, Solid>,
    rock: HashMap<[i32; 3], Solid>,
    bodies: HashMap<u64, Body>,
    tops: Tops,
    /// Grains that no longer lie where they were strewn, or came up from below, and how high over the sand their
    /// middle was then (m).
    moved: HashMap<usize, (Lying, f32)>,
    /// Drawn numbers of grains under the sand that are not in use.
    spare: Vec<usize>,
    landings: Vec<Landing>,
    held: HashMap<u64, Held>,
    /// Cells whose grain has been laid.
    laid: HashSet<[i32; 3]>,
    /// Those that dig, for [`LooseSand::push`].
    at_work: Vec<(Vec<Block>, Work)>,
    /// The drawn grains changed since the last frame.
    redraw: bool,
    /// Grains move so much further from an animal than [`LOOSE_M`] (m).
    further_m: f32,
    /// Moves the grains in place of the physics engine.
    card: Option<Card>,
    /// Grains that the card moves through the water.
    flying: HashSet<usize>,
    /// Grains to draw again with the others at [`LooseSand::redraw`].
    changed: HashSet<usize>,
}

/// Grains of the surface as they were strewn.
#[derive(Default)]
pub struct Tops {
    /// `None` where fines hide them.
    lies: Vec<Option<Lying>>,
    /// So many of them are not of the layers under the surface.
    on_top: usize,
    /// Numbers of those, by squares of `SQUARE_M`.
    squares: HashMap<[i32; 2], Vec<u32>>,
}

impl Tops {
    pub fn new(lies: Vec<Option<Lying>>, on_top: usize) -> Self {
        let mut squares = HashMap::<_, Vec<u32>>::new();
        for (slot, lies) in lies.iter().take(on_top).enumerate() {
            if let Some(l) = lies {
                let [x, _, z] = l.middle();
                let there = squares.entry([x, z].map(square)).or_default();
                there.push(slot as u32);
            }
        }
        Self {
            lies,
            on_top,
            squares,
        }
    }
}

/// Grains in the bed have these shares of their weight in water and of its drag: with all of it the engine lets them slip
/// through each other, at 60 steps a second, and the feet of a star no longer lift them. Tried out: of the shares tried,
/// these cover a star best. Grains that fly have all of both.
const LIGHTER: f32 = 0.02;
const CALMER: f32 = 0.12;

/// Pull on a grain in the bed (units/s^2).
fn pull() -> f32 {
    LIGHTER * sinks_off_m_s2() * UNITS
}

/// How much water slows a grain of half the size `half` (1/s): so much that it sinks as fast as it should. True drag grows
/// with the square of the speed; the engine knows only this kind.
fn drag(half: V3) -> f32 {
    let wide = 2.0 * (half[0] * half[1] * half[2]).cbrt();
    sinks_off_m_s2() / settling_m_s(wide)
}

fn units(v: V3) -> Vector3 {
    Vector3::new(v[0], v[1], v[2]) * UNITS
}

fn in_units(t: &Transform3D) -> Transform3D {
    Transform3D::new(t.basis, t.origin * UNITS)
}

pub(crate) fn hidden() -> Transform3D {
    Transform3D::new(Basis::from_scale(Vector3::ZERO), Vector3::ZERO)
}

fn placed(b: &Block) -> Transform3D {
    let [x, y, z] = b.axes.map(|a| Vector3::new(a[0], a[1], a[2]));
    Transform3D::new(Basis::from_cols(x, y, z).orthonormalized(), units(b.at))
}

fn height_under(l: &Option<Lying>, bed: &dyn Bed) -> f32 {
    l.map_or(0.0, |l| bed.height(l.at.origin.x, l.at.origin.z))
}

fn level(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn filling(f: &grains::Filler, mid: V3) -> Lying {
    let turn = Basis::from_axis_angle(Vector3::UP, f.yaw);
    Lying {
        at: Transform3D::new(turn, Vector3::from_array(mid)),
        half: f.half,
    }
}

impl LooseSand {
    /// Let grains move so much further from an animal (m) than they do by default, for a fast computer.
    pub fn reach_further(&mut self, by_m: f32) {
        self.further_m = by_m.max(0.0);
    }

    /// Grains move this far from an animal (m).
    fn loose_m(&self) -> f32 {
        LOOSE_M + self.further_m
    }

    /// Forget everything, for another tank.
    pub fn clear(&mut self) {
        self.let_go();
        self.tops = Tops::default();
        self.moved.clear();
        self.spare.clear();
        self.held.clear();
        self.flying.clear();
        if let Some(card) = &mut self.card {
            card.begin(0);
        }
    }

    fn let_go(&mut self) {
        let mut ps = PhysicsServer3D::singleton();
        for s in self.solids.drain().map(|s| s.1) {
            free(&mut ps, s.body, s.shape);
        }
        for s in self.rock.drain().map(|s| s.1) {
            free(&mut ps, s.body, s.shape);
        }
        for b in self.bodies.drain().map(|b| b.1) {
            b.parts.iter().for_each(|p| free(&mut ps, p.0, p.1));
        }
        self.laid.clear();
        self.at_work.clear();
        self.landings.clear();
        if let Some(space) = self.space.take() {
            ps.free_rid(space);
        }
    }

    /// Whether the drawn grain with this number belongs under the sand.
    fn is_from_below(&self, slot: usize) -> bool {
        (self.tops.on_top..self.tops.lies.len() + SPARE).contains(&slot)
    }

    /// The grains of the surface were strewn again, and those of the layers under it. They are numbered as before:
    /// the grains that moved stay so. They rise and sink with the sand.
    /// Returns how they lay before.
    pub fn strewn(&mut self, tops: Tops, bed: &dyn Bed) -> Tops {
        let anew = tops.lies.len() != self.tops.lies.len();
        if anew {
            self.clear();
            self.spare = (tops.lies.len()..tops.lies.len() + SPARE).rev().collect();
        }
        let mut risen = Vec::new();
        for (slot, (lies, over)) in &mut self.moved {
            let [x, was, z] = lies.middle();
            lies.at.origin.y = bed.height(x, z) + *over;
            if (lies.at.origin.y - was).abs() > SAME_M {
                risen.push(*slot);
            }
        }
        self.redraw = true;
        let old = std::mem::replace(&mut self.tops, tops);
        if anew {
            self.tell_all(bed);
        } else if let Some(card) = &mut self.card {
            let place = |l: &Option<Lying>| l.map(|l| l.at.origin);
            for (slot, (was, now)) in old.lies.iter().zip(&self.tops.lies).enumerate() {
                let same = match (place(was), place(now)) {
                    (Some(a), Some(b)) => a.distance_to(b) < SAME_M,
                    (a, b) => a.is_none() && b.is_none(),
                };
                if !same && !self.moved.contains_key(&slot) {
                    card.lay(slot, *now, height_under(now, bed));
                }
            }
            for slot in risen {
                let lies = Some(self.moved[&slot].0);
                card.lay(slot, lies, height_under(&lies, bed));
            }
        }
        old
    }

    /// Let the graphics card move the grains (`grain_push.gd` has to run what it is to do), or the physics engine.
    pub fn on_card(&mut self, on: bool, bed: &dyn Bed) {
        if on == self.card.is_some() {
            return;
        }
        for (slot, s) in &self.solids {
            let over = s.lies.at.origin.y - height_under(&Some(s.lies), bed);
            self.moved.insert(*slot, (s.lies, over));
        }
        self.let_go();
        self.flying.clear();
        // What lies too deep to be seen is laid afresh, on a bottom that holds it
        let deep = |(slot, m): (&usize, &(Lying, f32))| (m.1 < -SEEN_M).then_some(*slot);
        for slot in self.moved.iter().filter_map(deep).collect::<Vec<_>>() {
            self.moved.remove(&slot);
            if slot >= self.tops.lies.len() {
                self.spare.push(slot);
            }
            self.changed.insert(slot);
        }
        self.redraw = true;
        self.card = on.then(Card::default);
        self.tell_all(bed);
    }

    pub fn card(&mut self) -> Option<&mut Card> {
        self.card.as_mut()
    }

    /// Tell the card where all grains lie.
    fn tell_all(&mut self, bed: &dyn Bed) {
        let Some(card) = &mut self.card else { return };
        if self.tops.lies.is_empty() {
            return;
        }
        card.begin(self.tops.lies.len() + SPARE);
        for (slot, lies) in self.tops.lies.iter().enumerate() {
            if lies.is_some() && !self.moved.contains_key(&slot) {
                card.lay(slot, *lies, height_under(lies, bed));
            }
        }
        for (slot, (lies, _)) in &self.moved {
            let lies = Some(*lies);
            card.lay(*slot, lies, height_under(&lies, bed));
        }
    }

    /// Whether the drawn grain with this number lies where an animal has put it.
    pub fn is_moved(&self, slot: usize) -> bool {
        let held = || self.held.values().flat_map(|h| &h.grains);
        self.solids.contains_key(&slot)
            || self.moved.contains_key(&slot)
            || held().any(|g| g.0 == slot)
    }

    /// The drawn grains within `radius` (m) of `at` that lie on the bed, for what stands on them.
    pub fn stones(&self, at: V3, radius: f32) -> Stones {
        let near = |l: &Lying| level(l.middle(), at) < radius + l.half[0].max(l.half[2]);
        let [x, z] = [at[0], at[2]].map(|v| [square(v - radius), square(v + radius)]);
        let squares = (x[0]..=x[1]).flat_map(|i| (z[0]..=z[1]).map(move |k| [i, k]));
        let strewn = squares
            .filter_map(|s| self.tops.squares.get(&s))
            .flatten()
            .map(|&slot| slot as usize)
            .filter(|slot| !self.solids.contains_key(slot) && !self.moved.contains_key(slot))
            .filter_map(|slot| self.tops.lies[slot]);
        let moved = (self.moved.iter())
            .filter(|(slot, _)| !self.solids.contains_key(slot) && !self.flying.contains(slot))
            .map(|(_, m)| m.0);
        let solid = self.solids.values().filter(|s| !s.flies).map(|s| s.lies);
        Stones::new(strewn.chain(moved).chain(solid).filter(near))
    }

    /// How many grains move at the moment, and how many are solid.
    pub fn count(&self) -> [usize; 2] {
        if let Some(card) = &self.card {
            return [card.awake(), self.tops.lies.len()];
        }
        let loose = self.solids.values().filter(|s| s.loose).count();
        [loose, self.solids.len()]
    }

    /// How many grains are on their way through the water.
    pub fn flying(&self) -> usize {
        let engine = self.solids.values().filter(|s| s.flies && !s.fell).count();
        engine + self.flying.len()
    }

    /// Follow the animals, and draw the grains where they are now. Returns where the even ground of the sand must make
    /// room: middle of a circle (x, z), its radius and depth (m).
    pub fn follow(
        &mut self,
        animals: Vec<Digger>,
        bed: &dyn Bed,
        mm: &mut Gd<MultiMesh>,
    ) -> Vec<[f32; 4]> {
        if self.card.is_some() {
            return self.follow_by_card(animals, bed, mm);
        }
        let digging = animals.len();
        let mut all = animals;
        all.extend(self.landings.iter().enumerate().map(landing));
        let all = &all[..];
        if self.tops.lies.is_empty() || (all.is_empty() && self.solids.is_empty() && !self.redraw) {
            return Vec::new();
        }
        let mut changed = self.read(bed);
        let mut look = false;
        self.bodies.retain(|key, b| {
            let stays = all.iter().any(|d| d.key == *key);
            if !stays {
                let mut ps = PhysicsServer3D::singleton();
                b.parts.iter().for_each(|p| free(&mut ps, p.0, p.1));
                look = true;
            }
            stays
        });
        for d in all {
            look |= self.place(d);
        }
        self.at_work.clear();
        for d in all.iter().filter(|d| d.work != Work::Rests) {
            self.at_work.push((d.blocks.clone(), d.work));
        }
        if look {
            self.lay(all, bed, mm, &mut changed);
        }
        self.loosen(all);
        if std::mem::take(&mut self.redraw) {
            changed.extend(self.changed.drain());
            changed.extend(self.moved.keys());
            changed.extend(self.solids.values().filter_map(|s| s.slot));
        }
        for slot in changed {
            self.draw(slot, mm);
        }
        // Flat to here and level with the sand further on: `loose_sand.gdshaderinc`
        let wide = self.loose_m() + RING_M;
        let room = |d: &Digger| [d.at[0], d.at[2], d.radius + wide, reach_down(d)];
        all[..digging].iter().map(room).collect()
    }

    /// The same where the graphics card moves the grains: what it has done since, and where the animals are now.
    fn follow_by_card(
        &mut self,
        animals: Vec<Digger>,
        bed: &dyn Bed,
        mm: &mut Gd<MultiMesh>,
    ) -> Vec<[f32; 4]> {
        /// A grain in the water this near to the sand has come down (m).
        const NEAR_M: f32 = 0.004;
        if self.tops.lies.is_empty() {
            return Vec::new();
        }
        let moved = self.card.as_mut().map(Card::moved).unwrap_or_default();
        let mut changed: HashSet<usize> = HashSet::new();
        for m in moved {
            let strewn = || self.tops.lies.get(m.slot).copied().flatten();
            let Some(was) = self.moved.get(&m.slot).map(|m| m.0).or_else(strewn) else {
                continue;
            };
            let [x, y, z] = m.at.origin.to_array();
            let over = y - bed.height(x, z);
            self.moved.insert(m.slot, (Lying { at: m.at, ..was }, over));
            if over < NEAR_M {
                self.flying.remove(&m.slot);
            }
            changed.insert(m.slot);
        }
        let digs: Vec<&Digger> = animals.iter().filter(|a| a.deepest > 0.0).collect();
        self.fill(&digs, bed, mm, &mut changed);
        let wide = LOOSE_M + RING_M;
        let room = |d: &&Digger| [d.at[0], d.at[2], d.radius + wide, reach_down(d)];
        let rooms = digs.iter().map(room).collect();
        if let Some(card) = &mut self.card {
            card.push_by(animals);
        }
        if std::mem::take(&mut self.redraw) {
            changed.extend(self.changed.drain());
            changed.extend(self.moved.keys());
        }
        for slot in changed {
            self.draw(slot, mm);
        }
        rooms
    }

    /// Lay grains under the drawn ones around animals that dig, and take back those left behind where nobody sees them.
    fn fill(
        &mut self,
        digs: &[&Digger],
        bed: &dyn Bed,
        mm: &mut Gd<MultiMesh>,
        changed: &mut HashSet<usize>,
    ) {
        if digs.is_empty() && self.laid.is_empty() {
            return;
        }
        let within = LOOSE_M + RING_M;
        let from = |p: V3| {
            let gap = |d: &&Digger| level(p, d.at) - d.radius;
            digs.iter().map(gap).fold(f32::MAX, f32::min)
        };
        self.laid.retain(|cell| {
            let f = grains::filler(*cell);
            from([f.x, 0.0, f.z]) < within + LETS_GO_M
        });
        let first = self.tops.lies.len();
        let behind = |(slot, (lies, over)): (&usize, &(Lying, f32))| {
            let gone = *slot >= first && *over < -SEEN_M && !self.flying.contains(slot);
            (gone && from(lies.middle()) > within + LETS_GO_M).then_some(*slot)
        };
        for slot in self.moved.iter().filter_map(behind).collect::<Vec<_>>() {
            self.moved.remove(&slot);
            self.spare.push(slot);
            if let Some(card) = &mut self.card {
                card.lay(slot, None, 0.0);
            }
            changed.insert(slot);
        }
        for d in digs {
            let deep = grains::layers(reach_down(d));
            let wide = d.radius + within;
            let cells = |at: f32| {
                let cell = |v: f32| (v / grains::CELL_M).floor() as i32;
                cell(at - wide) - 1..=cell(at + wide)
            };
            let mut new = Vec::new();
            for i in cells(d.at[0]) {
                for j in cells(d.at[2]) {
                    for k in 0..deep {
                        let at = [i, k, j];
                        let f = grains::filler(at);
                        if level([f.x, 0.0, f.z], d.at) < wide && self.laid.insert(at) {
                            new.push(f);
                        }
                    }
                }
            }
            if new.is_empty() {
                continue;
            }
            let taken = self.stones(d.at, wide);
            for f in new {
                let ground = bed.height(f.x, f.z);
                let mid = [f.x, ground - f.depth, f.z];
                let near = |l: &Lying| {
                    level(l.middle(), mid) < 0.5 * grains::CELL_M
                        && (l.at.origin.y - mid[1]).abs() < 0.5 * grains::LAYER_M
                };
                if !bed.open(mid)
                    || grains::inside(mid, 0.3 * grains::LAYER_M, &d.blocks)
                    || taken.around(f.x, f.z).any(near)
                {
                    continue;
                }
                let Some(slot) = self.unused() else { return };
                let color = crate::pebbles::buried_grain_color(f.looks);
                mm.set_instance_color(slot as i32, color);
                let lies = filling(&f, mid);
                self.moved.insert(slot, (lies, -f.depth));
                if let Some(card) = &mut self.card {
                    card.lay(slot, Some(lies), ground);
                }
                changed.insert(slot);
            }
        }
    }

    /// Throw a mouthful of sand. The grains fall on the sand, and stay there as part of the drawn grains.
    pub fn throw(&mut self, t: &Throw, bed: &dyn Bed, mm: &mut Gd<MultiMesh>) {
        if self.tops.lies.is_empty() {
            return;
        }
        self.landings.push(Landing {
            at: t.lands(bed),
            left_s: LANDS_S,
        });
        let mut rng = t.seed | 1;
        for _ in 0..t.grains {
            let Some(slot) = self.unused() else { return };
            let mut r = || next_rand(&mut rng);
            let half = grains::shape(t.size_m[0] + r() * (t.size_m[1] - t.size_m[0]), [r(), r()]);
            let off: V3 = std::array::from_fn(|_| (2.0 * r() - 1.0) * t.spread_m);
            let turn = Basis::from_euler(EulerOrder::YXZ, Vector3::new(r(), r(), r()) * TAU);
            let at = Vector3::from_array(t.from) + Vector3::from_array(off);
            let at = Transform3D::new(turn, at);
            let pace: V3 =
                std::array::from_fn(|k| t.speed[k] * (1.0 + (2.0 * r() - 1.0) * t.spread));
            mm.set_instance_color(slot as i32, crate::pebbles::buried_grain_color([r(), r()]));
            self.let_fly(slot, Lying { at, half }, pace, bed);
        }
    }

    /// Draw the grains that animals carry. A load that is no longer among them has been let go: its grains slide off
    /// ahead and come to rest.
    pub fn carry(&mut self, loads: &[Load], bed: &dyn Bed, mm: &mut Gd<MultiMesh>) {
        /// They leave the claws at this speed (m/s), pushed on by the animal. By eye.
        const PUSHED: f32 = 0.06;
        if self.tops.lies.is_empty() {
            return;
        }
        let gone: Vec<u64> = (self.held.keys().copied())
            .filter(|k| loads.iter().all(|l| l.key != *k))
            .collect();
        for held in gone
            .iter()
            .filter_map(|k| self.held.remove(k))
            .collect::<Vec<_>>()
        {
            let at = held.at.origin.to_array();
            self.landings.push(Landing {
                at: [at[0], bed.height(at[0], at[2]), at[2]],
                left_s: LANDS_S,
            });
            let speed = held.at.basis.col_c() * PUSHED;
            for (slot, lies, half) in held.grains {
                let at = held.at * lies;
                self.let_fly(slot, Lying { at, half }, speed.to_array(), bed);
            }
        }
        for l in loads {
            let [x, y, z] = [cross(l.up, l.ahead), l.up, l.ahead].map(Vector3::from_array);
            let at = Transform3D::new(
                Basis::from_cols(x, y, z).orthonormalized(),
                Vector3::from_array(l.at),
            );
            if !self.held.contains_key(&l.key) {
                let mut rng = l.seed | 1;
                let mut grains = Vec::new();
                for _ in 0..l.grains {
                    let Some(slot) = self.unused() else { break };
                    let mut r = || next_rand(&mut rng);
                    let size = l.size_m[0] + r() * (l.size_m[1] - l.size_m[0]);
                    let half = grains::shape(size, [r(), r()]);
                    // A low heap
                    let off = Vector3::new(2.0 * r() - 1.0, 0.7 * r() - 0.35, 2.0 * r() - 1.0);
                    let turn =
                        Basis::from_euler(EulerOrder::YXZ, Vector3::new(r(), r(), r()) * TAU);
                    let color = crate::pebbles::buried_grain_color([r(), r()]);
                    mm.set_instance_color(slot as i32, color);
                    grains.push((slot, Transform3D::new(turn, off * l.radius_m), half));
                }
                self.held.insert(l.key, Held { grains, at });
            }
            let Some(held) = self.held.get_mut(&l.key) else {
                continue;
            };
            held.at = at;
            for (slot, lies, half) in &held.grains {
                let lies = Lying {
                    at: at * *lies,
                    half: *half,
                };
                mm.set_instance_transform(*slot as i32, lies.drawn());
                let bare = Color::from_rgba(0.0, 0.0, 0.0, 0.0);
                mm.set_instance_custom_data(*slot as i32, bare);
            }
        }
    }

    /// Give a grain in the water a body that moves at `pace` (m/s).
    fn let_fly(&mut self, slot: usize, lies: Lying, pace: V3, bed: &dyn Bed) {
        if let Some(card) = &mut self.card {
            let ground = height_under(&Some(lies), bed);
            card.let_go(slot, lies, ground, Vector3::from_array(pace));
            self.moved.insert(slot, (lies, lies.at.origin.y - ground));
            self.flying.insert(slot);
            self.redraw = true;
            return;
        }
        let mut ps = PhysicsServer3D::singleton();
        let space = self.space();
        let mut s = solid(&mut ps, space, lies, false, Some(slot));
        s.flies = true;
        s.loose = true;
        free_to_move(&mut ps, s.body, true);
        weigh(&mut ps, s.body, lies.half, true);
        ps.body_set_state(
            s.body,
            BodyState::LINEAR_VELOCITY,
            &units(pace).to_variant(),
        );
        self.solids.insert(slot, s);
    }

    /// A drawn number for a new grain, that of an old one from below if need be.
    fn unused(&mut self) -> Option<usize> {
        self.spare.pop().or_else(|| {
            let from_below = self.moved.keys().filter(|k| **k >= self.tops.lies.len());
            let slot = *from_below.min()?;
            self.moved.remove(&slot);
            self.flying.remove(&slot);
            if let Some(card) = &mut self.card {
                card.lay(slot, None, 0.0);
            }
            Some(slot)
        })
    }

    /// What the animals do to the grains in one step of the engine.
    pub fn push(&mut self, dt: f32) {
        self.landings.iter_mut().for_each(|l| l.left_s -= dt);
        self.landings.retain(|l| l.left_s > 0.0);
        let mut ps = PhysicsServer3D::singleton();
        for (blocks, work) in &self.at_work {
            for s in self.solids.values().filter(|s| s.loose) {
                let a = grains::carried(s.lies.middle(), blocks, *work);
                if a != [0.0; 3] {
                    let [x, y, z] = s.lies.half.map(|h| h * UNITS);
                    let force = Vector3::new(a[0], a[1], a[2]) * (pull() * x * y * z);
                    ps.body_apply_central_force(s.body, force);
                }
            }
        }
    }

    /// Where the engine has moved the loose grains.
    fn read(&mut self, bed: &dyn Bed) -> HashSet<usize> {
        /// A thrown grain this near to the sand touches it (m).
        const NEAR_M: f32 = 0.004;
        /// So far below the top of the sand it is out of sight, and stays (m).
        const SLIPPED_M: f32 = 0.006;
        let mut ps = PhysicsServer3D::singleton();
        let mut changed = HashSet::new();
        for (slot, s) in self.solids.iter_mut().filter(|(_, s)| s.loose) {
            let asleep = ps.body_get_state(s.body, BodyState::SLEEPING);
            if asleep.try_to::<bool>().unwrap_or(false) {
                // The engine calls a new body asleep until its first step
                s.flies &= !s.awoke;
                continue;
            }
            s.awoke = true;
            let now = ps.body_get_state(s.body, BodyState::TRANSFORM);
            let Ok(now) = now.try_to::<Transform3D>() else {
                continue;
            };
            s.lies.at = Transform3D::new(now.basis, now.origin / UNITS);
            changed.insert(*slot);
            let [x, y, z] = s.lies.middle();
            if s.flies && !s.fell && y < bed.height(x, z) + NEAR_M {
                s.fell = true;
                weigh(&mut ps, s.body, s.lies.half, false);
            }
            // Between the grains it can slip to where none are solid
            s.flies &= !s.fell || y > bed.height(x, z) - SLIPPED_M;
        }
        changed
    }

    fn space(&mut self) -> Rid {
        *self.space.get_or_insert_with(|| {
            let mut ps = PhysicsServer3D::singleton();
            let space = ps.space_create();
            ps.space_set_active(space, true);
            ps.area_set_param(space, AreaParameter::GRAVITY, &pull().to_variant());
            let down = Vector3::DOWN.to_variant();
            ps.area_set_param(space, AreaParameter::GRAVITY_VECTOR, &down);
            space
        })
    }

    /// Move the solid parts of an animal. Returns whether the grains around it must be looked up again.
    fn place(&mut self, d: &Digger) -> bool {
        let mut ps = PhysicsServer3D::singleton();
        let space = self.space();
        let now: Vec<_> = d.blocks.iter().map(placed).collect();
        if let Some(b) = self.bodies.get_mut(&d.key) {
            let jumped = now
                .iter()
                .zip(&b.last)
                .any(|(n, l)| n.origin.distance_to(l.origin) > JUMP_M * UNITS);
            if !jumped && b.parts.len() == now.len() {
                for ((part, to), was) in b.parts.iter().zip(&now).zip(&mut b.last) {
                    let turned = (to.basis.col_a() - was.basis.col_a()).length()
                        + (to.basis.col_c() - was.basis.col_c()).length();
                    if to.origin.distance_to(was.origin) > STILL || turned > STILL {
                        ps.body_set_state(part.0, BodyState::TRANSFORM, &to.to_variant());
                        *was = *to;
                    }
                }
                let look = level(b.looked_at, d.at) > LOOK_AGAIN_M;
                if look {
                    b.looked_at = d.at;
                }
                return look;
            }
            b.parts.iter().for_each(|p| free(&mut ps, p.0, p.1));
        }
        let part = |(b, at): (&Block, &Transform3D)| {
            let shape = ps.box_shape_create();
            ps.shape_set_data(shape, &units(b.half).to_variant());
            let body = body(&mut ps, space, shape, BodyMode::KINEMATIC, at);
            ps.body_set_param(body, BodyParameter::FRICTION, &SMOOTH.to_variant());
            (body, shape)
        };
        let parts = d.blocks.iter().zip(&now).map(part).collect();
        let new = Body {
            parts,
            looked_at: d.at,
            last: now,
        };
        self.bodies.insert(d.key, new);
        true
    }

    /// Give the grains around the animals bodies, and take them from those that are left behind.
    fn lay(
        &mut self,
        all: &[Digger],
        bed: &dyn Bed,
        mm: &mut Gd<MultiMesh>,
        changed: &mut HashSet<usize>,
    ) {
        let from = |p: V3| {
            let gap = |d: &Digger| level(p, d.at) - d.radius;
            all.iter().map(gap).fold(f32::MAX, f32::min)
        };
        let within = self.loose_m() + RING_M;
        let mut ps = PhysicsServer3D::singleton();
        // Left behind
        let gone = |s: &Solid| !s.flies && from(s.lies.middle()) > within + LETS_GO_M;
        let behind: Vec<_> = self
            .solids
            .iter()
            .filter(|(_, s)| gone(s))
            .map(|(k, _)| *k)
            .collect();
        for slot in behind {
            let Some(s) = self.solids.remove(&slot) else {
                continue;
            };
            free(&mut ps, s.body, s.shape);
            changed.insert(slot);
            let [x, y, z] = s.lies.middle();
            // Deeper than that nobody sees it
            let seen = y > bed.height(x, z) - SEEN_M;
            if slot < self.tops.lies.len() || seen {
                self.moved.insert(slot, (s.lies, y - bed.height(x, z)));
            } else {
                self.spare.push(slot);
            }
        }
        self.rock.retain(|_, s| {
            let stays = !gone(s);
            if !stays {
                free(&mut ps, s.body, s.shape);
            }
            stays
        });
        let Some(space) = self.space else { return };
        // On the surface: as strewn, or as an animal left them
        let ours = |p: V3| from(p) < within;
        let mut new: Vec<(usize, Lying)> = Vec::new();
        for (slot, top) in self.tops.lies.iter().enumerate() {
            let Some(lies) = self.moved.get(&slot).map(|m| &m.0).or(top.as_ref()) else {
                continue;
            };
            if ours(lies.middle()) && !self.solids.contains_key(&slot) {
                new.push((slot, *lies));
            }
        }
        for (slot, (lies, _)) in self
            .moved
            .iter()
            .filter(|(k, _)| **k >= self.tops.lies.len())
        {
            if ours(lies.middle()) && !self.solids.contains_key(slot) {
                new.push((*slot, *lies));
            }
        }
        for (slot, lies) in new {
            self.moved.remove(&slot);
            self.solids
                .insert(slot, solid(&mut ps, space, lies, false, Some(slot)));
        }
        // Under it
        self.laid.retain(|cell| {
            let f = grains::filler(*cell);
            from([f.x, 0.0, f.z]) < within + LETS_GO_M
        });
        let taken: Vec<V3> = self.solids.values().map(|s| s.lies.middle()).collect();
        for d in all {
            /// The first layer over the sand.
            const ABOVE: i32 = -(((grains::FIRST_M + 0.005) / grains::LAYER_M) as i32);
            let deep = grains::layers(reach_down(d));
            let wide = d.radius + within;
            let cell = |v: f32| (v / grains::CELL_M).floor() as i32;
            for i in cell(d.at[0] - wide) - 1..=cell(d.at[0] + wide) {
                for j in cell(d.at[2] - wide) - 1..=cell(d.at[2] + wide) {
                    // From above the sand, where rock may stand
                    for k in ABOVE..deep {
                        let at = [i, k, j];
                        let f = grains::filler(at);
                        if level([f.x, 0.0, f.z], d.at) > wide || self.laid.contains(&at) {
                            continue;
                        }
                        let mid = [f.x, bed.height(f.x, f.z) - f.depth, f.z];
                        let lies = filling(&f, mid);
                        if !bed.open(mid) {
                            self.laid.insert(at);
                            self.rock
                                .insert(at, solid(&mut ps, space, lies, true, None));
                            continue;
                        }
                        if k < 0 {
                            // There lie those of `tops`
                            continue;
                        }
                        self.laid.insert(at);
                        let near = |p: &V3| {
                            level(*p, mid) < 0.5 * grains::CELL_M
                                && (p[1] - mid[1]).abs() < 0.5 * grains::LAYER_M
                        };
                        if grains::inside(mid, 0.3 * grains::LAYER_M, &d.blocks)
                            || taken.iter().any(near)
                        {
                            continue;
                        }
                        let Some(slot) = self.unused() else {
                            continue;
                        };
                        let color = crate::pebbles::buried_grain_color(f.looks);
                        mm.set_instance_color(slot as i32, color);
                        let bottom = k == deep - 1;
                        self.solids
                            .insert(slot, solid(&mut ps, space, lies, bottom, Some(slot)));
                        changed.insert(slot);
                    }
                }
            }
        }
    }

    /// Let the grains near an animal move, and hold the others.
    fn loosen(&mut self, all: &[Digger]) {
        let loose_m = self.loose_m();
        let mut ps = PhysicsServer3D::singleton();
        for s in self.solids.values_mut().filter(|s| !s.fixed) {
            let p = s.lies.middle();
            let gap = |d: &Digger| grains::beside(p, &d.blocks);
            let gap = all.iter().map(gap).fold(f32::MAX, f32::min);
            let loose = s.flies || gap < loose_m + if s.loose { LETS_GO_M } else { 0.0 };
            if loose != s.loose {
                s.loose = loose;
                free_to_move(&mut ps, s.body, loose);
            }
        }
    }

    fn draw(&self, slot: usize, mm: &mut Gd<MultiMesh>) {
        if slot as i32 >= mm.get_instance_count() {
            return;
        }
        let solid = self.solids.get(&slot).map(|s| s.lies);
        let strewn = || self.tops.lies.get(slot).copied().flatten();
        let lies = solid
            .or_else(|| self.moved.get(&slot).map(|m| m.0))
            .or_else(strewn);
        mm.set_instance_transform(slot as i32, lies.map_or(hidden(), |l| l.drawn()));
        if self.is_from_below(slot) {
            // No films on grains from below
            mm.set_instance_custom_data(slot as i32, Color::from_rgba(0.0, 0.0, 0.0, 0.0));
        }
    }
}

/// Bed of a tank.
pub struct TankBed<'a>(pub &'a reef_core::ReefWorld);

impl Bed for TankBed<'_> {
    fn height(&self, x: f32, z: f32) -> f32 {
        self.0.sand.height_at(x, z)
    }

    fn open(&self, p: V3) -> bool {
        let t = &self.0.baked.field.tank;
        let glass = p[0].min(t.length_x - p[0]).min(p[2]).min(t.depth_z - p[2]);
        glass > 0.5 * grains::CELL_M && self.0.baked.field.eval_rock_sdf(p) > 0.0
    }
}

/// For the shader of the ground (`loose_sand.gdshaderinc`).
pub fn rooms(all: &[[f32; 4]]) -> PackedVector4Array {
    let room = |r: &[f32; 4]| Vector4::new(r[0], r[1], r[2], r[3]);
    all.iter().map(room).collect()
}

fn reach_down(d: &Digger) -> f32 {
    d.deepest + BELOW_M
}

impl Digger {
    /// Depth of what the grains laid around it lie on (m); 0 if it does not dig.
    pub fn bottom(&self) -> f32 {
        if self.deepest <= 0.0 {
            return 0.0;
        }
        let layers = grains::layers(reach_down(self)) as f32;
        grains::FIRST_M + (layers - 0.5) * grains::LAYER_M
    }
}

fn free(ps: &mut Gd<PhysicsServer3D>, body: Rid, shape: Rid) {
    ps.free_rid(body);
    ps.free_rid(shape);
}

/// Give a grain all its weight in water and all the drag, or the shares it has in the bed.
fn weigh(ps: &mut Gd<PhysicsServer3D>, body: Rid, half: V3, flies: bool) {
    let (weight, slows) = if flies { (1.0, 1.0) } else { (LIGHTER, CALMER) };
    let scale = weight / LIGHTER;
    ps.body_set_param(body, BodyParameter::GRAVITY_SCALE, &scale.to_variant());
    let slows = slows * drag(half);
    ps.body_set_param(body, BodyParameter::LINEAR_DAMP, &slows.to_variant());
}

/// Let a grain move, or hold it.
fn free_to_move(ps: &mut Gd<PhysicsServer3D>, body: Rid, loose: bool) {
    let mode = if loose {
        BodyMode::RIGID
    } else {
        BodyMode::STATIC
    };
    ps.body_set_mode(body, mode);
    if loose {
        // It has been still so far, and would go on sleeping
        ps.body_set_state(body, BodyState::SLEEPING, &false.to_variant());
    }
}

fn body(
    ps: &mut Gd<PhysicsServer3D>,
    space: Rid,
    shape: Rid,
    mode: BodyMode,
    at: &Transform3D,
) -> Rid {
    let body = ps.body_create();
    ps.body_set_mode(body, mode);
    ps.body_add_shape(body, shape);
    ps.body_set_state(body, BodyState::TRANSFORM, &at.to_variant());
    ps.body_set_space(body, space);
    body
}

fn solid(
    ps: &mut Gd<PhysicsServer3D>,
    space: Rid,
    lies: Lying,
    fixed: bool,
    slot: Option<usize>,
) -> Solid {
    let half = lies.half.map(|h| h * UNITS);
    // Those that never move close the bottom and the rock without gaps
    let (shape, at) = if fixed {
        let shape = ps.box_shape_create();
        let cell = [grains::CELL_M, grains::LAYER_M, grains::CELL_M].map(|l| 0.5 * l);
        ps.shape_set_data(shape, &units(cell).to_variant());
        (shape, Transform3D::new(Basis::IDENTITY, lies.at.origin))
    } else {
        let shape = ps.convex_polygon_shape_create();
        let corners = grains::hull(half).into_iter().map(Vector3::from_array);
        let corners: PackedVector3Array = corners.collect();
        ps.shape_set_data(shape, &corners.to_variant());
        (shape, lies.at)
    };
    let body = body(ps, space, shape, BodyMode::STATIC, &in_units(&at));
    let mass = half[0] * half[1] * half[2];
    for (what, value) in [
        (BodyParameter::MASS, mass),
        (BodyParameter::FRICTION, ROUGH),
        (BodyParameter::LINEAR_DAMP, CALMER * drag(lies.half)),
        (BodyParameter::ANGULAR_DAMP, TURN_DRAG),
    ] {
        ps.body_set_param(body, what, &value.to_variant());
    }
    Solid {
        body,
        shape,
        lies,
        loose: false,
        fixed,
        flies: false,
        awoke: false,
        fell: false,
        slot,
    }
}

impl Throw {
    /// Where the sand comes down.
    fn lands(&self, bed: &dyn Bed) -> V3 {
        const STEP_S: f32 = 0.01;
        const LONGEST_S: f32 = 5.0;
        let (mut p, mut v) = (self.from, self.speed);
        let slows = drag(grains::shape(
            0.5 * (self.size_m[0] + self.size_m[1]),
            [0.5; 2],
        ));
        for _ in 0..(LONGEST_S / STEP_S) as usize {
            if p[1] < bed.height(p[0], p[2]) || !bed.open(p) {
                break;
            }
            for k in 0..3 {
                let pull = if k == 1 { -sinks_off_m_s2() } else { 0.0 };
                v[k] += (pull - slows * v[k]) * STEP_S;
                p[k] += v[k] * STEP_S;
            }
        }
        p
    }
}

/// Sand without an animal, around which grains are solid.
fn landing((k, l): (usize, &Landing)) -> Digger {
    /// Grains spread this far (m).
    const WIDE_M: f32 = 0.022;
    Digger {
        key: u64::MAX - k as u64,
        at: l.at,
        radius: WIDE_M,
        deepest: 0.0,
        blocks: Vec::new(),
        round: 0.0,
        work: Work::Rests,
    }
}

impl Drop for LooseSand {
    fn drop(&mut self) {
        if self.space.is_some() {
            self.let_go();
        }
    }
}
