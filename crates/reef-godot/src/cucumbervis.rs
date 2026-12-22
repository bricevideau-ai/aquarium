//! Sea cucumbers and their pellets for the viewer.

use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::cucumber::PELLET_DAYS;
use reef_core::ReefWorld;
use reef_kernels::sdf_math::hash_u32;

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

/// Per animal: `spine` (ground under the body from head to tail), `length` (m) and `walked`
/// (body lengths crawled, wrapped).
pub fn poses(world: Option<&ReefWorld>) -> VarArray {
    let mut out = VarArray::new();
    let Some(world) = world else {
        return out;
    };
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
            let y = mean.max(world.sand.height_at(q[0], q[1]) - 0.0005) + 0.0005;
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
    let today = world.sim_days() as f32;
    for (i, p) in pellets.iter().enumerate() {
        // Volume of the sausage in `pellet_mesh`: about 8.2 r^3
        let r = (p.volume_m3 / 8.2).cbrt();
        let h = hash_u32((p.pos[0] * 1e5) as u32 ^ ((p.pos[1] * 1e5) as u32).rotate_left(16));
        let random = |k: u32| ((h >> k) & 0xff) as f32 / 255.0;
        let up = world.sand.normal_at(p.pos[0], p.pos[1]);
        let up = Vector3::new(up[0], up[1], up[2]);
        let turn = random(0) * std::f32::consts::TAU;
        let along = Vector3::new(turn.cos(), 0.0, turn.sin());
        let along = (along - up * along.dot(up)).normalized();
        let basis = Basis::from_cols(along * r, up * r, along.cross(up) * r);
        let y = world.sand.height_at(p.pos[0], p.pos[1]) - 0.15 * r;
        mm.set_instance_transform(
            i as i32,
            Transform3D::new(basis, Vector3::new(p.pos[0], y, p.pos[1])),
        );
        let age = ((today - p.day) / PELLET_DAYS).clamp(0.0, 1.0);
        mm.set_instance_custom_data(i as i32, Color::from_rgba(random(8), age, 0.0, 0.0));
    }
}
