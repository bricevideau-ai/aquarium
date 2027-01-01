//! Corals that grow as mats (*Xenia*, *Briareum*, *Zoanthus*, mushrooms) and leather corals for the viewer: a stalk,
//! pad of crust or disc per head, and its polyps or tentacles.

use std::collections::HashMap;

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::mat_coral::{Form, Head, MatSpecies};
use reef_core::ReefWorld;
use reef_procgen::leather::{self, leather_mesh, LeatherShape};
use reef_procgen::mat_coral::{crust_mesh, head_mesh, HeadShape, Polyp};
use reef_procgen::mushroom::{self, mushroom_mesh, tentacle_mesh, DiscStyle, MushroomShape};
use reef_procgen::proc_mesh::ProcMesh;
use reef_procgen::{polyp, zoanthid};

use crate::coralvis::{first_walls, places, Walls, SAME_M};
use crate::growth::{say, say_mesh, Say};

/// Steps for each factor e in the number of polyps: 4% each.
const STEPS_PER_E: f32 = 25.0;

fn steps_grown(polyps: f32) -> f32 {
    const FEWEST: f32 = 0.01;
    (polyps.max(FEWEST).ln() * STEPS_PER_E).round()
}

/// Changes when a head should be drawn again: 4% in polyps, 10% in colour, and a millimetre that the sand below it
/// has moved.
fn revision(world: &ReefWorld, h: &Head) -> i64 {
    /// Colour and light in tenths; room for them in one number each.
    const TENTHS: f32 = 10.0;
    const ROOM: i64 = 32;
    /// More steps than there are below a single polyp.
    const ABOVE_ZERO: i64 = 200;
    /// Heights in millimetres, of which there are fewer than this in a tank.
    const HEIGHTS: i64 = 4096;
    const MM_PER_M: f32 = 1000.0;
    let [x, y, z] = h.anchor;
    let covered = (world.sand.height_at(x, z) - y).max(0.0);
    let mm = |m: f32| ((m * MM_PER_M) as i64).clamp(0, HEIGHTS - 1);
    let grown = steps_grown(h.polyps) as i64 + ABOVE_ZERO;
    let grown = (grown * HEIGHTS + mm(y)) * HEIGHTS + mm(covered);
    (grown * ROOM + (h.symbionts * TENTHS) as i64) * ROOM + (h.open * TENTHS) as i64
}

/// Size at which a head that is a single polyp is drawn (1 = full-grown): a bud grows first in width,
/// so that it soon fills its place in the mat, then in flesh.
fn drawn_size(polyps: f32) -> f32 {
    const FLESH_LATER: f32 = 0.22;
    polyps.powf(FLESH_LATER)
}

/// Planes between each polyp that packs and up to eight it touches, by seed: (normal, distance from
/// the origin), out of the polyp. Both of a pair get the same plane, nearer to the smaller one.
pub(crate) fn walls(world: &ReefWorld) -> HashMap<u32, Walls> {
    /// Reach of an open full-grown polyp with its tentacles (m).
    const REACH: f32 = 0.0072;
    /// Height of its disc over the end of the stalk (m).
    const DISC_M: f32 = 0.0075;
    /// The smaller of two polyps keeps at least this share of the way between them.
    const LEAST: f32 = 0.35;
    let list: Vec<(u32, Vector3, f32)> = world
        .mat_corals
        .heads
        .iter()
        .filter(|h| h.traits().packs)
        .map(|h| {
            // In steps of 4%, so that the planes move only now and then
            let polyps = (steps_grown(h.polyps) / STEPS_PER_E).exp();
            let size = drawn_size(polyps);
            let disc = vec3(h.anchor) + vec3(h.axis()) * (h.stalk_m() + DISC_M * size);
            (h.seed, disc, REACH * size)
        })
        .collect();
    let of = |&(seed, at, r): &(u32, Vector3, f32)| {
        let near: Vec<(f32, Vector4)> = list
            .iter()
            .filter(|o| o.0 != seed)
            .filter_map(|&(_, other, ro)| {
                let apart = other - at;
                let far = apart.length();
                if far >= r + ro || far < SAME_M {
                    return None;
                }
                let n = apart / far;
                let share = (0.5 + 0.5 * (r * r - ro * ro) / (far * far)).clamp(LEAST, 0.65);
                let c = n.dot(at) + share * far;
                Some((share * far, Vector4::new(n.x, n.y, n.z, c)))
            })
            .collect();
        (seed, first_walls(near))
    };
    list.iter().map(of).collect()
}

/// One polyp of a species, from coarse to fine.
pub fn polyp_meshes(species: MatSpecies) -> VarArray {
    let build = |detail: usize| match species {
        MatSpecies::Xenia => polyp::polyp_mesh(&polyp::XENIA, detail),
        MatSpecies::Briareum => polyp::polyp_mesh(&polyp::BRIAREUM, detail),
        MatSpecies::Zoanthus => zoanthid::zoanthid_mesh(&zoanthid::ZOANTHUS, detail),
        MatSpecies::Discosoma | MatSpecies::Rhodactis | MatSpecies::Ricordea => {
            tentacle_mesh(disc_style(species).tentacle, detail)
        }
        MatSpecies::Sarcophyton
        | MatSpecies::Lobophytum
        | MatSpecies::Sinularia
        | MatSpecies::TreeSinularia => leather::polyp_mesh(detail),
    };
    (0..3).map(|k| array_mesh(&build(k)).to_variant()).collect()
}

fn disc_style(species: MatSpecies) -> &'static DiscStyle {
    match species {
        MatSpecies::Rhodactis => &mushroom::RHODACTIS,
        MatSpecies::Ricordea => &mushroom::RICORDEA,
        _ => &mushroom::DISCOSOMA,
    }
}

fn array_mesh(mesh: &ProcMesh) -> Gd<ArrayMesh> {
    let mut out = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut out, mesh);
    out
}

/// A mushroom on a flat rock at `at`, without a tank, for the gallery: with the `mesh`, `polyps`, `stem` and `disc`.
pub fn sample(species: i64, at: Vector3, width_m: f32, mouths: i64, seed: i64) -> VarDictionary {
    let mut d = VarDictionary::new();
    let Some(&species) = MatSpecies::ALL.get(species as usize) else {
        return d;
    };
    /// Length of the stalk against the radius of the disc.
    const STALK: f32 = 0.44;
    let anchor = [at.x, at.y, at.z];
    let disc = 0.5 * width_m;
    let shape = MushroomShape {
        seed: seed as u32,
        anchor,
        normal: [0.0, 1.0, 0.0],
        axis: [0.0, 1.0, 0.0],
        radius: disc / species.traits().crown,
        length: STALK * disc,
        disc,
        mouths: mouths as usize,
        near: &[],
    };
    let (skin, list) = mushroom_mesh(disc_style(species), &shape, &|p| p[1] - anchor[1]);
    d.set("mesh", &array_mesh(&skin));
    let fine = array_mesh(&tentacle_mesh(disc_style(species).tentacle, 2));
    d.set("polyps", &multimesh(&list, &fine));
    d.set("stem", Vector3::new(0.0, shape.length, 0.0));
    d.set("disc", disc);
    d
}

/// A leather coral on a flat rock at `at`, without a tank, for the gallery: with the `mesh`, `polyps`, `stem` and `disc`.
pub fn leather_sample(species: i64, at: Vector3, width_m: f32, seed: i64) -> VarDictionary {
    let mut d = VarDictionary::new();
    let species = MatSpecies::ALL.get(species as usize);
    let Some((t, Form::Leather(kind))) = species.map(|s| (s.traits(), s.traits().form)) else {
        return d;
    };
    /// Large ones have shorter stalks for their width: exponent of the size.
    const STOUTER: f32 = 0.8;
    let anchor = [at.x, at.y, at.z];
    let size = 0.5 * width_m / (t.crown * t.stalk_radius_m);
    let shape = LeatherShape {
        kind,
        seed: seed as u32,
        anchor,
        normal: [0.0, 1.0, 0.0],
        axis: [0.0, 1.0, 0.0],
        radius: t.stalk_radius_m * size,
        length: t.stalk_m * size.powf(STOUTER),
        crown: 0.5 * width_m,
    };
    let ground = |p: [f32; 3]| p[1] - anchor[1];
    let (skin, list) = leather_mesh(&shape, &ground, &ground);
    d.set("mesh", &array_mesh(&skin));
    d.set(
        "polyps",
        &multimesh(&list, &array_mesh(&leather::polyp_mesh(2))),
    );
    let high = shape.length + kind.rise_m(shape.crown);
    d.set("stem", Vector3::new(0.0, high, 0.0));
    d
}

fn vec3(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

fn multimesh(list: &[Polyp], mesh: &Gd<ArrayMesh>) -> Gd<MultiMesh> {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_custom_data(true);
    mm.set_mesh(mesh);
    mm.set_instance_count(list.len() as i32);
    mm.set_buffer(&PackedFloat32Array::from(placed(list).as_slice()));
    mm
}

/// Where the polyps of a head are, with (random, height, size, random) of each, see [`places`].
fn placed(list: &[Polyp]) -> Vec<f32> {
    const M_PER_MM: f32 = 1e-3;
    /// A direction along no axis, to turn from.
    const ASKEW: Vector3 = Vector3::new(0.31, 0.17, 0.93);
    /// Makes a second random number of the first.
    const ANOTHER: f32 = 57.31;
    places(list.iter().map(|p| {
        // Millimetres to metres, turned about its axis at random
        let up = vec3(p.normal);
        let side = up.cross(ASKEW).normalized();
        let side = side.rotated(up, p.random * 7.0) * p.size * M_PER_MM;
        let up = up * p.size * M_PER_MM;
        let third = side.cross(up) / (p.size * M_PER_MM);
        let own = [p.random, p.height, p.size, (p.random * ANOTHER).fract()];
        (Basis::from_cols(side, up, third), vec3(p.pos), own)
    }))
}

/// Work out the heads that are not `known` in their state yet, by seed, and hand each with its state to `grown` until that
/// says to stop.
pub(crate) fn heads(
    world: &ReefWorld,
    known: &HashMap<u32, i64>,
    mut grown: impl FnMut(u32, i64, Vec<Say>) -> bool,
) {
    for h in &world.mat_corals.heads {
        let key = revision(world, h);
        if known.get(&h.seed) != Some(&key) && !grown(h.seed, key, head(world, h)) {
            return;
        }
    }
}

/// `species`, `mesh` (the stalk or crust), `places` of its polyps, `bounds` of the head
/// with its polyps, `anchor`, `stem` (from the anchor to the crown), `disc` (its radius), `form` (of colour), and
/// `health` (symbionts, 1 = healthy; light left by its neighbours).
fn head(world: &ReefWorld, h: &Head) -> Vec<Say> {
    /// A leather coral stays this far below the surface, and polyps reach out by at most this (m).
    const UNDER_WATER_M: f32 = 0.004;
    const POLYPS_M: f32 = 0.014;
    let field = &world.baked.field;
    let rock = |p: [f32; 3]| field.eval_rock_sdf(p);
    let (skin, list) = if let Some(shape) = h.leather() {
        let tank = &field.tank;
        let room = |p: [f32; 3]| {
            let side = p[0].min(tank.length_x - p[0]);
            let end = p[2].min(tank.depth_z - p[2]);
            let below = tank.water_surface_y - UNDER_WATER_M - p[1];
            field.eval_rock_sdf(p).min(side).min(end).min(below)
        };
        leather_mesh(&shape, &rock, &room)
    } else if h.traits().form == Form::Disc {
        let others = world.mat_corals.heads.iter();
        let near: Vec<_> = others
            .filter(|o| o.seed != h.seed && o.traits().form == Form::Disc)
            .map(|o| (o.top(), o.crown_m()))
            .filter(|(q, r)| vec3(*q).distance_to(vec3(h.top())) < r + h.crown_m())
            .collect();
        let shape = MushroomShape {
            seed: h.seed,
            anchor: h.anchor,
            normal: h.normal,
            axis: h.axis(),
            radius: h.stalk_radius_m(),
            length: h.stalk_m(),
            disc: h.crown_m(),
            mouths: h.mouths(),
            near: &near,
        };
        // It lies on the sand too, and below what has fallen on it
        /// The drawn pebbles stand out of the sand by up to this many grains.
        const PROUD: f32 = 1.6;
        let sand = &world.sand;
        let [x, y, z] = h.anchor;
        let covered = (sand.height_at(x, z) - y).clamp(0.0, h.stalk_m());
        let proud = PROUD * sand.d_coarse_m;
        let ground = |p: [f32; 3]| rock(p).min(p[1] - sand.height_at(p[0], p[2]) - proud + covered);
        mushroom_mesh(disc_style(h.species), &shape, &ground)
    } else {
        let shape = HeadShape {
            seed: h.seed,
            anchor: h.anchor,
            normal: h.normal,
            axis: h.axis(),
            radius: h.stalk_radius_m(),
            length: h.stalk_m(),
            crown: h.traits().crown,
            polyps: (h.polyps.round() as usize).max(1),
            // Where a head is a single polyp, that is what grows
            size: match h.species {
                MatSpecies::Zoanthus => drawn_size(h.polyps),
                _ => 1.0,
            },
        };
        match h.traits().form {
            Form::Crust => crust_mesh(&shape, &rock),
            _ => head_mesh(&shape, &rock),
        }
    };
    let mut says = vec![];
    say_mesh(&mut says, "mesh", &skin);
    let places = placed(&list);
    let reach = Vector3::ONE * (h.crown_m() + h.stalk_m() + h.rise_m() + POLYPS_M);
    let anchor = vec3(h.anchor);
    let stem = vec3(h.axis()) * (h.stalk_m() + h.rise_m());
    let (species, form, disc) = (h.species as i64, h.look() as i64, h.crown_m());
    let health = Vector2::new(h.symbionts, h.open);
    says.push(say(move |d| {
        d.set("places", &PackedFloat32Array::from(places.as_slice()));
        d.set("species", species);
        d.set("bounds", Aabb::new(anchor - reach, reach * 2.0));
        d.set("anchor", anchor);
        d.set("stem", stem);
        d.set("disc", disc);
        d.set("form", form);
        d.set("health", health);
    }));
    says
}
