//! Anemones, giant clams and feather dusters for the viewer.

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::settled::SettledSpecies;
use reef_core::ReefWorld;
use reef_procgen::settled::{anemone_mesh, clam_mesh, feather_duster_mesh, Detail};

use crate::paint::{cross3, unit_8};

/// The body of the species with this index in `SettledSpecies::ALL`, from coarse to fine.
pub fn meshes(species: i64) -> VarArray {
    let k = species.clamp(0, SettledSpecies::ALL.len() as i64 - 1) as usize;
    let build = match SettledSpecies::ALL[k] {
        SettledSpecies::BubbleTip => anemone_mesh,
        SettledSpecies::Crocea => clam_mesh,
        SettledSpecies::FeatherDuster => feather_duster_mesh,
    };
    [Detail::Coarse, Detail::Fine]
        .iter()
        .map(|&detail| {
            let mut mesh = ArrayMesh::new_gd();
            crate::procvis::add_proc_surface(&mut mesh, &build(detail));
            mesh.to_variant()
        })
        .collect()
}

/// Per animal: `id`, `species`, `at` (its unit is the size of the animal), `reach` (how far it wants to be out,
/// 0..1, in `light` relative to midday), `algae` (1 = healthy), `crown` (how much of it a worm has), `look` (random
/// number of its colours) and `random` (0..1).
pub fn poses(world: Option<&ReefWorld>, light: f32) -> VarArray {
    let Some(world) = world else {
        return VarArray::new();
    };
    (world.settled.animals.iter())
        .map(|a| {
            let side = cross3(a.up, a.facing);
            let axis = |v: [f32; 3]| Vector3::new(v[0], v[1], v[2]) * a.size_m;
            let basis = Basis::from_cols(axis(side), axis(a.up), axis(a.facing));
            let at = Vector3::new(a.pos[0], a.pos[1], a.pos[2]);
            let mut d = VarDictionary::new();
            d.set("id", a.id as i64);
            d.set("species", a.species as i64);
            d.set("at", Transform3D::new(basis, at));
            d.set("reach", world.settled_reach(a, light));
            d.set("algae", a.symbionts);
            d.set("crown", a.crown);
            d.set("look", (a.look >> 8) as i64);
            d.set("random", unit_8(a.look));
            d.to_variant()
        })
        .collect()
}
