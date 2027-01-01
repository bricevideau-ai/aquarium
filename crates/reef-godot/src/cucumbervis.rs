//! Sea cucumbers and their pellets for the viewer.

use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::cucumber::PELLET_DAYS;
use reef_core::ReefWorld;
use reef_kernels::sdf_math::hash_u32;
use reef_procgen::loose_sand::{Block, Work};
use reef_procgen::proc_mesh::{add, cross, length as proc_length, normalize, scale3, sub};

use crate::loose_sand::Digger;
use crate::paint::unit_8;

/// Points along the body passed to `cucumber.gdshader`.
const SPINE: usize = 17;

pub fn mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::cucumber::cucumber_mesh(1));
    mesh
}

pub fn pellet_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::cucumber::pellet_mesh(1));
    mesh
}

/// The sea cucumbers as the grains under them feel them: heavy, and flat below.
pub fn treads(world: &ReefWorld) -> Vec<Digger> {
    /// Radius of the part that bears on the grains, and how far the soft sole gives way to them (body lengths; by eye).
    const ROUND: f32 = 0.085;
    const GIVES: f32 = 0.008;
    const PARTS: usize = 8;
    /// Sets their numbers apart from those of the other animals.
    const CUCUMBERS: u64 = 5 << 32;
    let tread = |(i, c): (usize, &reef_core::cucumber::Cucumber)| {
        let length = c.length_m();
        let round = ROUND * length;
        let at = |k: usize| {
            // The ends are round themselves
            let s = ROUND + (1.0 - 2.0 * ROUND) * k as f32 / PARTS as f32;
            let [x, z] = c.along(length * s);
            [x, world.sand.height_at(x, z) + GIVES * length + round, z]
        };
        let block = |k: usize| {
            let (a, b) = (at(k), at(k + 1));
            let way = sub(b, a);
            let ahead = normalize(way);
            let right = normalize(cross([0.0, 1.0, 0.0], ahead));
            Block {
                at: scale3(add(a, b), 0.5),
                axes: [right, cross(ahead, right), ahead],
                half: [0.3 * round, 0.0, 0.5 * proc_length(way)],
            }
        };
        Digger {
            key: CUCUMBERS | i as u64,
            at: at(PARTS / 2),
            radius: 0.5 * length + round,
            deepest: 0.0,
            blocks: (0..PARTS).map(block).collect(),
            round,
            work: Work::Rests,
        }
    };
    (world.cucumbers.cucumbers.iter().enumerate())
        .map(tread)
        .collect()
}

/// Per animal: `spine` (ground under the body from head to tail), `length` (m) and `walked`
/// (body lengths crawled, wrapped).
pub fn poses(world: Option<&ReefWorld>) -> VarArray {
    let mut out = VarArray::new();
    let Some(world) = world else {
        return out;
    };
    /// Its skin lies this far above the sand (m).
    const LIFT_M: f32 = 0.0005;
    for c in &world.cucumbers.cucumbers {
        let length = c.length_m();
        let at: Vec<[f32; 2]> = (0..SPINE)
            .map(|i| c.along(length * i as f32 / (SPINE - 1) as f32))
            .collect();
        let mut spine = PackedVector4Array::new();
        for (i, q) in at.iter().enumerate() {
            // It bridges the dips between grains and pellets
            let near = &at[i.saturating_sub(1)..(i + 2).min(SPINE)];
            let mean = near
                .iter()
                .map(|q| world.sand.height_at(q[0], q[1]))
                .sum::<f32>()
                / near.len() as f32;
            let y = mean.max(world.sand.height_at(q[0], q[1]) - LIFT_M) + LIFT_M;
            spine.push(Vector4::new(q[0], y, q[1], 0.0));
        }
        let mut d = VarDictionary::new();
        d.set("spine", &spine);
        d.set("length", length);
        d.set(
            "walked",
            (c.walked_m / length as f64).rem_euclid(1.0) as f32,
        );
        out.push(&d.to_variant());
    }
    out
}

pub fn place_pellets(world: Option<&ReefWorld>, mm: &mut Gd<MultiMesh>) {
    let pellets = world.map_or(&[][..], |w| &w.cucumbers.pellets);
    if mm.get_instance_count() != pellets.len() as i32 {
        mm.set_instance_count(pellets.len() as i32);
    }
    let Some(world) = world else {
        return;
    };
    /// Volume of the sausage in `pellet_mesh`, in radii cubed, and how deep it lies in the sand (radii).
    const VOLUME: f32 = 8.2;
    const SUNK: f32 = 0.15;
    /// Its look goes by its place, to 0.01 mm.
    const PLACES_PER_M: f32 = 1e5;
    let today = world.sim_days() as f32;
    for (i, p) in pellets.iter().enumerate() {
        let r = (p.volume_m3 / VOLUME).cbrt();
        let h = hash_u32(
            (p.pos[0] * PLACES_PER_M) as u32 ^ ((p.pos[1] * PLACES_PER_M) as u32).rotate_left(16),
        );
        let random = |k: u32| unit_8(h >> k);
        let up = world.sand.normal_at(p.pos[0], p.pos[1]);
        let up = Vector3::new(up[0], up[1], up[2]);
        let turn = random(0) * std::f32::consts::TAU;
        let along = Vector3::new(turn.cos(), 0.0, turn.sin());
        let along = (along - up * along.dot(up)).normalized();
        let basis = Basis::from_cols(along * r, up * r, along.cross(up) * r);
        let y = world.sand.height_at(p.pos[0], p.pos[1]) - SUNK * r;
        mm.set_instance_transform(
            i as i32,
            Transform3D::new(basis, Vector3::new(p.pos[0], y, p.pos[1])),
        );
        let age = ((today - p.day) / PELLET_DAYS).clamp(0.0, 1.0);
        mm.set_instance_custom_data(i as i32, Color::from_rgba(random(8), age, 0.0, 0.0));
    }
}
