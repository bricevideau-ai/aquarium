//! Emerald crabs, brittle stars and sand stars for the viewer: their rigs, and the empty shells that the crabs leave.

use std::collections::HashMap;

use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::shrimp::RemainsOf;
use reef_core::{ReefWorld, SnailAgent, SnailSpecies};
use reef_procgen::brittle_star::{self, Shape};
use reef_procgen::loose_sand::{Block, Work};
use reef_procgen::stepping::Place;
use reef_procgen::{brittle_star_rig, crab_rig, sand_star, sand_star_rig};

use crate::loose_sand::{Bed, Digger, LooseSand, Raised, Stones, Throw, Tops, RAISED_M};
use crate::paint::{own_number, LONGEST_FRAME_S};
use crate::procvis::add_proc_surface;
use crate::shrimpvis::packed;

type V3 = [f32; 3];

pub fn crab_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &reef_procgen::crab::crab_mesh(1));
    mesh
}

/// Species with arms like a brittle star, in the order that `build_star_mesh` numbers them, and what they look like.
const STARS: [(SnailSpecies, &Shape); 2] = [
    (SnailSpecies::BrittleStar, &brittle_star::OPHIOCOMA),
    (SnailSpecies::SerpentStar, &brittle_star::OPHIOLEPIS),
];

fn star_shape(kind: i64) -> &'static Shape {
    STARS[(kind.max(0) as usize).min(STARS.len() - 1)].1
}

pub fn star_mesh(kind: i64) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let star = brittle_star::brittle_star_mesh(star_shape(kind), 1);
    add_proc_surface(&mut mesh, &star);
    mesh
}

pub fn sand_star_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &sand_star::sand_star_mesh(1));
    mesh
}

/// Half the width of a crab with its claws, and of the disk of a brittle star with the roots of its arms, in their
/// lengths (by eye).
const CRAB_WIDE: f32 = 0.75;
const STAR_WIDE: f32 = 0.6;
/// The grains so far around them bear on them (lengths): the crab's legs and the star's arms reach that far.
const CRAB_NEAR: f32 = 1.4;
const STAR_NEAR: f32 = 4.5;
/// Places under the back of a crab, and under the disk of a star (lengths).
const UNDER_CRAB: [f32; 7] = [-0.45, -0.3, -0.15, 0.0, 0.15, 0.3, 0.45];
const UNDER_STAR: [f32; 5] = [-0.4, -0.2, 0.0, 0.2, 0.4];

/// The grains around a crab, and how far they raise it now (m).
fn crab_on(sand: &LooseSand, at: &Place, raised: &mut Raised, dt: f32) -> (Stones, f32) {
    let stones = sand.stones(at.pos, CRAB_NEAR * at.length_m);
    let to = stones.raise(at, &UNDER_CRAB, &UNDER_CRAB, crab_rig::ROOM_UNDER);
    (stones, raised.follow(to, dt))
}

/// The same for a brittle star.
fn star_on(sand: &LooseSand, at: &Place, raised: &mut Raised, dt: f32) -> (Stones, f32) {
    let stones = sand.stones(at.pos, STAR_NEAR * at.length_m);
    let clears = brittle_star_rig::ROOM_UNDER;
    let to = stones.raise(at, &UNDER_STAR, &UNDER_STAR, clears);
    (stones, raised.follow(to, dt))
}

/// Where `s` stands, `wide` lengths clear of the panes that it does not sit on, and whether it is out for food.
fn place(w: &ReefWorld, s: &SnailAgent, wide: f32) -> (Place, bool) {
    let pos = crate::snaildrape::whereabouts(w, s);
    let place = Place {
        pos: crate::snaildrape::beside_glass(w, pos, s.normal, wide * s.length_m()),
        normal: s.normal,
        heading: s.heading,
        length_m: s.length_m(),
    };
    (place, !w.ecology.is_hidden(s))
}

fn told(bones: &[[f32; 8]], at: &Place, seed: f32, shed_days: Option<f32>) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("bones", &packed(bones));
    d.set("length", at.length_m);
    d.set("seed", seed);
    d.set("shed", shed_days.is_some());
    d.set("age", shed_days.unwrap_or(0.0));
    d
}

/// An arm of a sand star that meets rock rises along it by at most this (m).
const RISES_M: f32 = 0.012;
/// Coarse grains stand out of the sand: a sand star lies this much higher on them (m, by eye).
const ON_GRAINS_M: f32 = 0.003;

#[derive(Default)]
pub struct Crawlers {
    crabs: HashMap<u32, crab_rig::Rig>,
    stars: HashMap<u32, brittle_star_rig::Rig>,
    /// How far the grains raise crabs and brittle stars.
    raised: HashMap<u32, Raised>,
    sand_stars: HashMap<u32, sand_star_rig::Rig>,
    /// How deep each sand star was in the last frame, and what the grains around them feel.
    buried: HashMap<u32, Sinking>,
    pub diggers: Vec<Digger>,
    /// Crabs, for the grains they step on.
    pub treads: Vec<Digger>,
}

fn living(w: &ReefWorld, species: SnailSpecies) -> impl Iterator<Item = &SnailAgent> {
    let snails = w.ecology.snails.iter();
    snails.filter(move |s| s.alive && s.species == species)
}

impl Crawlers {
    /// Move the crabs on by `dt` seconds. A dictionary for each crab and each empty shell: `bones`, `length`, `seed`,
    /// `shed` (an empty shell) and `age` (of that, days).
    pub fn crab_poses(&mut self, world: Option<&ReefWorld>, sand: &LooseSand, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        let ground = |p: V3| crate::snaildrape::ground(w, p);
        let dt = dt.clamp(0.0, LONGEST_FRAME_S);
        let species = SnailSpecies::EmeraldCrab;
        let all = &w.ecology.snails;
        self.raised
            .retain(|id, _| all.iter().any(|s| s.alive && s.id == *id));
        self.crabs
            .retain(|id, _| living(w, species).any(|s| s.id == *id));
        self.treads.clear();
        for s in living(w, species) {
            let (mut place, about) = place(w, s, CRAB_WIDE);
            let raised = self.raised.entry(s.id).or_default();
            let (stones, over) = crab_on(sand, &place, raised, dt);
            place.pos[1] += over;
            let underfoot = |p| ground(p).min(stones.distance(p));
            let new = || crab_rig::Rig::new(s.id);
            let rig = self.crabs.entry(s.id).or_insert_with(new);
            let bones = rig.advance(
                &crab_rig::Drive {
                    place,
                    about,
                    carried: over > RAISED_M,
                },
                &underfoot,
                dt,
            );
            self.treads.push(crab_treads(s.id, &place, &rig.feet()));
            out.push(&told(&bones, &place, own_number(s.id), None).to_variant());
        }
        for r in &w.shrimps.remains {
            if r.of != RemainsOf::CrabMolt {
                continue;
            }
            let (p, i) = (&w.baked.patches, r.patch);
            let mut place = Place {
                pos: p.pos(i),
                normal: r.normal,
                heading: r.heading,
                length_m: r.length_m,
            };
            let stones = sand.stones(place.pos, CRAB_NEAR * place.length_m);
            place.pos[1] += stones.raise(&place, &UNDER_CRAB, &UNDER_CRAB, 0.0);
            let underfoot = |p| ground(p).min(stones.distance(p));
            let bones = crab_rig::Rig::fallen(&place, i as u32, &underfoot);
            out.push(&told(&bones, &place, own_number(i as u32), Some(r.age)).to_variant());
        }
        out
    }

    /// The same for the brittle stars; `kind` tells which of `STARS` each is.
    pub fn star_poses(&mut self, world: Option<&ReefWorld>, sand: &LooseSand, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        let ground = |p: V3| crate::snaildrape::ground(w, p);
        let dt = dt.clamp(0.0, LONGEST_FRAME_S);
        self.stars.retain(|id, _| {
            let mut all = STARS.iter().flat_map(|(species, _)| living(w, *species));
            all.any(|s| s.id == *id)
        });
        for (kind, (species, shape)) in STARS.into_iter().enumerate() {
            for s in living(w, species) {
                let (mut place, about) = place(w, s, STAR_WIDE);
                let raised = self.raised.entry(s.id).or_default();
                let (stones, over) = star_on(sand, &place, raised, dt);
                place.pos[1] += over;
                let underfoot = |p| ground(p).min(stones.distance(p));
                let new = || brittle_star_rig::Rig::new(shape, s.id);
                let rig = self.stars.entry(s.id).or_insert_with(new);
                let bones = rig.advance(&brittle_star_rig::Drive { place, about }, &underfoot, dt);
                let mut pose = told(&bones, &place, own_number(s.id), None);
                pose.set("kind", kind as i64);
                out.push(&pose.to_variant());
            }
        }
        out
    }

    /// The same for the sand stars, on the sand as it lies now.
    pub fn sand_star_poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        let coarse = w.config.bed.grain_diameter_mm >= crate::pebbles::FINE_SAND_MM;
        let over = if coarse { ON_GRAINS_M } else { 0.0 };
        let ground = |p: V3| {
            let t = &w.baked.field.tank;
            let glass = p[0].min(t.length_x - p[0]).min(p[2]).min(t.depth_z - p[2]);
            let sand = p[1] - w.sand.height_at(p[0], p[2]) - over;
            // Against rock and glass only what is above the sand counts: there it slips along them
            sand.min(
                w.baked
                    .field
                    .eval_rock_sdf(p)
                    .min(glass)
                    .max(sand - RISES_M),
            )
        };
        let dt = dt.clamp(0.0, LONGEST_FRAME_S);
        self.diggers.clear();
        let all = &w.sand_stars.stars;
        self.sand_stars
            .retain(|id, _| all.iter().any(|s| s.id == *id));
        for s in all {
            let [x, z] = s.pos;
            let place = Place {
                pos: [x, w.sand.height_at(x, z) + over, z],
                normal: [0.0, 1.0, 0.0],
                heading: [s.heading.cos(), 0.0, s.heading.sin()],
                length_m: s.arm_m,
            };
            let new = || sand_star_rig::Rig::new(s.id);
            let rig = self.sand_stars.entry(s.id).or_insert_with(new);
            let deeper_m = if coarse { sand_star_rig::COARSE_M } else { 0.0 };
            // Not through a screen in the sand
            let room = w.sand.room_below(x, z) / (sand_star_rig::DEEP * s.arm_m + deeper_m);
            let buried = s.buried.min(room);
            let drive = sand_star_rig::Drive {
                place,
                buried,
                deeper_m,
            };
            let bones = rig.advance(&drive, &ground, dt);
            let new = Sinking {
                deep: buried,
                covers_s: 0.0,
            };
            let work = self.buried.entry(s.id).or_insert(new).to(buried, dt);
            let digger = star_in_sand(s.id, &place, &bones, work);
            self.diggers.push(digger);
            out.push(&told(&bones, &place, own_number(s.id), None).to_variant());
        }
        out
    }
}

/// Level sand without end.
struct Tray;

impl Bed for Tray {
    fn height(&self, _: f32, _: f32) -> f32 {
        0.0
    }

    fn open(&self, _: V3) -> bool {
        true
    }
}

/// How deep a sand star is (0..1), and how long it still goes on to cover itself (s).
#[derive(Default)]
struct Sinking {
    deep: f32,
    covers_s: f32,
}

impl Sinking {
    /// It is `deep` now, `dt` seconds later: what is it doing?
    fn to(&mut self, deep: f32, dt: f32) -> Work {
        /// Assumed.
        const COVERS_S: f32 = 20.0;
        /// Less deep than this it is out of the sand, and what it glides under slides off.
        const OUT: f32 = 0.02;
        let was = std::mem::replace(&mut self.deep, deep);
        if deep > was {
            self.covers_s = COVERS_S;
            return Work::Digs;
        }
        if deep < was || deep < OUT {
            self.covers_s = 0.0;
            return Work::Sheds;
        }
        self.covers_s = (self.covers_s - dt).max(0.0);
        if self.covers_s > 0.0 {
            Work::Covers
        } else {
            Work::Rests
        }
    }
}

/// The feet of a crab as the grains feel them: their tips sink in between the grains.
fn crab_treads(id: u32, place: &Place, feet: &[V3]) -> Digger {
    /// Radius of the tip of a leg (lengths of the back), how deep it sinks in (m), and how far the legs reach (lengths).
    /// By eye.
    const TIP: f32 = 0.035;
    const SINKS_M: f32 = 0.0006;
    /// Sets its numbers apart from those of the diggers.
    const CRABS: u64 = 3 << 32;
    let round = TIP * place.length_m;
    let tip = |f: &V3| Block {
        at: [f[0], f[1] + round - SINKS_M, f[2]],
        axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        half: [0.0; 3],
    };
    Digger {
        key: CRABS | id as u64,
        at: place.pos,
        radius: CRAB_NEAR * place.length_m,
        deepest: 0.0,
        blocks: feet.iter().map(tip).collect(),
        round,
        work: Work::Rests,
    }
}

/// A sand star as the grains feel it.
fn star_in_sand(id: u32, place: &Place, bones: &[[f32; 8]], work: Work) -> Digger {
    /// Its arms bend and turn within this many lengths of an arm.
    const ROUND: f32 = 1.0;
    /// The deepest its belly gets, in lengths of an arm.
    const DEEP: f32 = 0.14;
    Digger {
        key: id as u64,
        at: place.pos,
        radius: ROUND * place.length_m,
        deepest: DEEP * place.length_m + sand_star_rig::COARSE_M,
        blocks: sand_star::blocks(bones, place.length_m),
        round: 0.0,
        work,
    }
}

/// One crab, one brittle star and one sand star on a floor at height 0, for the gallery.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct CrawlerPuppet {
    #[init(val = crab_rig::Rig::new(7))]
    crab: crab_rig::Rig,
    #[init(val = brittle_star_rig::Rig::new(star_shape(0), 9))]
    star: brittle_star_rig::Rig,
    #[init(val = sand_star_rig::Rig::new(9))]
    sand_star: sand_star_rig::Rig,
    sinking: Sinking,
    dug: Option<Digger>,
    treads: Option<Digger>,
    sand: LooseSand,
    raised: Raised,
    star_raised: Raised,
}

#[godot_api]
impl CrawlerPuppet {
    /// Start over as other individuals, the brittle star as one of this `kind` (see `build_star_mesh`).
    #[func]
    fn reset(&mut self, seed: i64, kind: i64) {
        self.crab = crab_rig::Rig::new(seed as u32);
        self.star = brittle_star_rig::Rig::new(star_shape(kind), seed as u32);
        self.sand_star = sand_star_rig::Rig::new(seed as u32);
    }

    /// Move on by `dt` seconds and return the bones of the crab.
    #[func]
    fn crab(
        &mut self,
        pos: Vector3,
        heading: Vector3,
        length: f32,
        about: bool,
        dt: f32,
    ) -> PackedVector4Array {
        let mut place = on_floor(pos, heading, length);
        let (stones, over) = crab_on(&self.sand, &place, &mut self.raised, dt);
        place.pos[1] += over;
        let drive = crab_rig::Drive {
            place,
            about,
            carried: over > RAISED_M,
        };
        let ground = |p: V3| p[1].min(stones.distance(p));
        let bones = self.crab.advance(&drive, &ground, dt);
        self.treads = Some(crab_treads(0, &place, &self.crab.feet()));
        packed(&bones)
    }

    /// The same for the brittle star.
    #[func]
    fn star(
        &mut self,
        pos: Vector3,
        heading: Vector3,
        length: f32,
        about: bool,
        dt: f32,
    ) -> PackedVector4Array {
        let mut place = on_floor(pos, heading, length);
        let (stones, over) = star_on(&self.sand, &place, &mut self.star_raised, dt);
        place.pos[1] += over;
        let drive = brittle_star_rig::Drive { place, about };
        let ground = |p: V3| p[1].min(stones.distance(p));
        packed(&self.star.advance(&drive, &ground, dt))
    }

    /// The same for the sand star, `buried` 0..1.
    #[func]
    fn sand_star(
        &mut self,
        pos: Vector3,
        heading: Vector3,
        length: f32,
        buried: f32,
        dt: f32,
    ) -> PackedVector4Array {
        let place = on_floor(pos, heading, length);
        let deeper_m = sand_star_rig::COARSE_M;
        let drive = sand_star_rig::Drive {
            place,
            buried,
            deeper_m,
        };
        let bones =
            self.sand_star
                .advance(&drive, &|p| p[1] - pos.y, dt.clamp(0.0, LONGEST_FRAME_S));
        let work = self.sinking.to(buried, dt);
        self.dug = Some(star_in_sand(0, &place, &bones, work));
        packed(&bones)
    }

    /// Lay grains of sand on a tray of half this width (m) around the origin, for them to walk on and the sand star to
    /// dig in.
    #[func]
    fn strew(&mut self, wide: f32) -> Gd<MultiMesh> {
        strewn_on(&mut self.sand, wide)
    }

    /// Move the grains out of the way of the sand star, or of the crab's feet, as `ReefController::move_loose_sand`.
    #[func]
    fn move_sand(&mut self, mm: Gd<MultiMesh>, crab: bool) -> PackedVector4Array {
        let (dug, treads) = (self.dug.take(), self.treads.take());
        let all: Vec<Digger> = if crab { treads } else { dug }.into_iter().collect();
        crate::loose_sand::rooms(&self.sand.follow(all, &Tray, &mut mm.clone()))
    }

    #[func]
    fn push_sand(&mut self, delta: f32) {
        self.sand.push(delta);
    }

    /// Let the graphics card move the grains, what it has to do, and what it has done (see `ReefController`).
    #[func]
    fn sand_on_card(&mut self, on: bool) {
        self.sand.on_card(on, &Tray);
    }

    #[func]
    fn grain_orders(&mut self) -> VarDictionary {
        self.sand.card().map(|c| c.orders()).unwrap_or_default()
    }

    #[func]
    fn hear_grains(&mut self, picture: i64, bytes: PackedByteArray) {
        if let Some(card) = self.sand.card() {
            card.hear(picture, bytes);
        }
    }

    /// Throw a mouthful of so many grains.
    #[func]
    fn throw_sand(&mut self, mm: Gd<MultiMesh>, from: Vector3, speed: Vector3, grains: i64) {
        let throw = Throw {
            from: from.to_array(),
            speed: speed.to_array(),
            spread_m: 0.003,
            spread: 0.3,
            grains: grains.max(0) as usize,
            size_m: [0.0008, 0.0018],
            seed: (from.x * 1e6) as u32,
        };
        self.sand.throw(&throw, &Tray, &mut mm.clone());
    }

    /// Grains move so much further from it (m) than usual.
    #[func]
    fn reach_further(&mut self, by_m: f32) {
        self.sand.reach_further(by_m);
    }

    /// How many grains move, and how many are solid.
    #[func]
    fn sand_count(&self) -> Vector2i {
        let [loose, solid] = self.sand.count();
        Vector2i::new(loose as i32, solid as i32)
    }

    /// Bones of the empty shell of a crab on the floor.
    #[func]
    fn shed(pos: Vector3, heading: Vector3, length: f32, seed: i64) -> PackedVector4Array {
        let place = on_floor(pos, heading, length);
        packed(&crab_rig::Rig::fallen(&place, seed as u32, &|p| p[1]))
    }
}

/// The same for any puppet with this `sand`.
pub(crate) fn strewn_on(sand: &mut LooseSand, wide: f32) -> Gd<MultiMesh> {
    let laid = crate::pebbles::tray(wide);
    let mm = crate::pebbles::drawn_grains(&laid);
    sand.clear();
    sand.strewn(Tops::new(laid.lies, laid.on_top), &Tray);
    mm
}

fn on_floor(pos: Vector3, heading: Vector3, length_m: f32) -> Place {
    Place {
        pos: [pos.x, pos.y, pos.z],
        normal: [0.0, 1.0, 0.0],
        heading: [heading.x, heading.y, heading.z],
        length_m,
    }
}
