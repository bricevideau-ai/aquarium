//! Emerald crabs, brittle stars and sand stars for the viewer: their rigs, and the empty shells that the crabs leave.

use std::collections::HashMap;

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::shrimp::RemainsOf;
use reef_core::{ReefWorld, SnailAgent, SnailSpecies};
use reef_procgen::brittle_star::{self, Shape};
use reef_procgen::stepping::Place;
use reef_procgen::{brittle_star_rig, crab_rig, sand_star, sand_star_rig};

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

/// Where `s` is, and whether it is out for food.
fn place(w: &ReefWorld, s: &SnailAgent) -> (Place, bool) {
    let place = Place {
        pos: crate::snaildrape::whereabouts(w, s),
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

#[derive(Default)]
pub struct Crawlers {
    crabs: HashMap<u32, crab_rig::Rig>,
    stars: HashMap<u32, brittle_star_rig::Rig>,
    sand_stars: HashMap<u32, sand_star_rig::Rig>,
}

fn living(w: &ReefWorld, species: SnailSpecies) -> impl Iterator<Item = &SnailAgent> {
    let snails = w.ecology.snails.iter();
    snails.filter(move |s| s.alive && s.species == species)
}

impl Crawlers {
    /// Move the crabs on by `dt` seconds. A dictionary for each crab and each empty shell: `bones`, `length`, `seed`,
    /// `shed` (an empty shell) and `age` (of that, days).
    pub fn crab_poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        let ground = |p: V3| crate::snaildrape::ground(w, p);
        let dt = dt.clamp(0.0, LONGEST_FRAME_S);
        let species = SnailSpecies::EmeraldCrab;
        self.crabs
            .retain(|id, _| living(w, species).any(|s| s.id == *id));
        for s in living(w, species) {
            let (place, about) = place(w, s);
            let new = || crab_rig::Rig::new(s.id);
            let rig = self.crabs.entry(s.id).or_insert_with(new);
            let bones = rig.advance(&crab_rig::Drive { place, about }, &ground, dt);
            out.push(&told(&bones, &place, own_number(s.id), None).to_variant());
        }
        for r in &w.shrimps.remains {
            if r.of != RemainsOf::CrabMolt {
                continue;
            }
            let (p, i) = (&w.baked.patches, r.patch);
            let place = Place {
                pos: [p.pos_x[i], p.pos_y[i], p.pos_z[i]],
                normal: r.normal,
                heading: r.heading,
                length_m: r.length_m,
            };
            let bones = crab_rig::Rig::fallen(&place, i as u32, &ground);
            out.push(&told(&bones, &place, own_number(i as u32), Some(r.age)).to_variant());
        }
        out
    }

    /// The same for the brittle stars; `kind` tells which of `STARS` each is.
    pub fn star_poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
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
                let (place, about) = place(w, s);
                let new = || brittle_star_rig::Rig::new(shape, s.id);
                let rig = self.stars.entry(s.id).or_insert_with(new);
                let bones = rig.advance(&brittle_star_rig::Drive { place, about }, &ground, dt);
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
        let ground = |p: V3| {
            let t = &w.baked.field.tank;
            let glass = p[0].min(t.length_x - p[0]).min(p[2]).min(t.depth_z - p[2]);
            let sand = p[1] - w.sand.height_at(p[0], p[2]);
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
        let all = &w.sand_stars.stars;
        self.sand_stars
            .retain(|id, _| all.iter().any(|s| s.id == *id));
        for s in all {
            let [x, z] = s.pos;
            let place = Place {
                pos: [x, w.sand.height_at(x, z), z],
                normal: [0.0, 1.0, 0.0],
                heading: [s.heading.cos(), 0.0, s.heading.sin()],
                length_m: s.arm_m,
            };
            let new = || sand_star_rig::Rig::new(s.id);
            let rig = self.sand_stars.entry(s.id).or_insert_with(new);
            // Not through a screen in the sand
            let room = w.sand.room_below(x, z) / (sand_star_rig::DEEP * s.arm_m);
            let buried = s.buried.min(room);
            let bones = rig.advance(&sand_star_rig::Drive { place, buried }, &ground, dt);
            out.push(&told(&bones, &place, own_number(s.id), None).to_variant());
        }
        out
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
        let place = on_floor(pos, heading, length);
        let drive = crab_rig::Drive { place, about };
        packed(&self.crab.advance(&drive, &|p| p[1], dt))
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
        let place = on_floor(pos, heading, length);
        let drive = brittle_star_rig::Drive { place, about };
        packed(&self.star.advance(&drive, &|p| p[1], dt))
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
        let drive = sand_star_rig::Drive { place, buried };
        packed(&self.sand_star.advance(&drive, &|p| p[1], dt))
    }

    /// Bones of the empty shell of a crab on the floor.
    #[func]
    fn shed(pos: Vector3, heading: Vector3, length: f32, seed: i64) -> PackedVector4Array {
        let place = on_floor(pos, heading, length);
        packed(&crab_rig::Rig::fallen(&place, seed as u32, &|p| p[1]))
    }
}

fn on_floor(pos: Vector3, heading: Vector3, length_m: f32) -> Place {
    Place {
        pos: [pos.x, pos.y, pos.z],
        normal: [0.0, 1.0, 0.0],
        heading: [heading.x, heading.y, heading.z],
        length_m,
    }
}
