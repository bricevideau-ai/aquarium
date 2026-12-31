//! Seaweeds other than the *Sargassum* for the viewer: a few bodies of each species at a few sizes, and where
//! each of them stands. Bodies of a size are drawn a little larger or smaller to fit a tuft in between.

use std::collections::BTreeMap;

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::seaweed::{chance, Form, SeaweedSpecies, Tuft};
use reef_core::ReefWorld;
use reef_procgen::proc_mesh::{across, normalize, ProcMesh};
use reef_procgen::seaweed::{blades, bubble, grapes, halimeda, lettuce, red_bush, runner, tangle};

/// Different bodies of each species.
const VARIANTS: u32 = 5;
/// Sizes at which they are made, relative to a full one.
const STAGES: [f32; 7] = [0.16, 0.24, 0.34, 0.48, 0.65, 0.85, 1.05];
/// Neighbours differ by so much in size.
const VARIES: f32 = 0.18;

fn species_of(index: i64) -> SeaweedSpecies {
    SeaweedSpecies::ALL[index.clamp(0, SeaweedSpecies::ALL.len() as i64 - 1) as usize]
}

/// Body `variant` of the species with this index in `SeaweedSpecies::ALL`, at size `stage`.
pub fn mesh(species: i64, variant: i64, stage: i64) -> Gd<ArrayMesh> {
    let species = species_of(species);
    let size = STAGES[stage.clamp(0, STAGES.len() as i64 - 1) as usize];
    let [tall, wide] = species.traits().full_m.map(|m| m * size);
    let seed = variant as u32 * 7919 + species as u32;
    let body = match species {
        SeaweedSpecies::Halimeda => halimeda(seed, tall, wide),
        SeaweedSpecies::Racemosa => grapes(seed, tall, wide),
        SeaweedSpecies::Prolifera => blades(seed, tall, wide),
        SeaweedSpecies::Chaetomorpha => tangle(seed, wide),
        SeaweedSpecies::Gracilaria => red_bush(seed, tall, wide),
        SeaweedSpecies::Ulva => lettuce(seed, tall, wide),
        SeaweedSpecies::Valonia => bubble(seed, wide),
    };
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &body);
    mesh
}

pub fn full_m(species: i64) -> Vector2 {
    let [tall, wide] = species_of(species).traits().full_m;
    Vector2::new(tall, wide)
}

/// Changes when they must be drawn again; 0 where there are none.
pub fn revision(world: &ReefWorld) -> i64 {
    let s = &world.macroalga.seaweeds;
    let mut h = s.tufts.len() as i64;
    // Another tank can be at the same count
    if let Some(t) = s.tufts.last() {
        h = h.wrapping_mul(31).wrapping_add(t.pos[0].to_bits() as i64);
        h = h.wrapping_mul(31).wrapping_add(s.revision as i64 + 1);
    }
    h
}

/// Which body a tuft has, and by how much it is scaled.
fn body_of(t: &Tuft) -> (usize, u32, usize, f32) {
    let size = t.size_m()[0] / t.traits().full_m[0];
    let off = |s: f32| (size / s).ln().abs();
    let stage = (0..STAGES.len())
        .min_by(|&a, &b| off(STAGES[a]).total_cmp(&off(STAGES[b])))
        .unwrap_or(0);
    let variant = (chance(t.id, 1) * VARIANTS as f32) as u32;
    // A ball has the room of its own size, and no more
    let varies = if t.traits().form == Form::Ball {
        0.0
    } else {
        VARIES
    };
    let other = 1.0 + varies * (chance(t.id, 2) - 0.5);
    let scale = size / STAGES[stage] * other;
    (t.species as usize, variant, stage, scale)
}

/// Where a tuft stands now: on the sand as it lies.
fn foot(world: &ReefWorld, t: &Tuft) -> [f32; 3] {
    /// A patch of sand that far under a tuft belongs to it (m).
    const ON_SAND_M: f32 = 0.01;
    let mut at = t.pos;
    let start = world.baked.field.sand_height(at[0], at[2]);
    if at[1] < start + ON_SAND_M {
        at[1] = world.sand.height_at(at[0], at[2]);
    }
    at
}

/// For each body in use: `species`, `variant`, `stage` and `buffer`, that of a `MultiMesh` with custom data: a
/// random number, how well fed the tuft is (0..1), its height (m), and 1 where it lies loose.
pub fn sets(world: Option<&ReefWorld>) -> VarArray {
    let Some(world) = world else {
        return VarArray::new();
    };
    let mut sets: BTreeMap<(usize, u32, usize), Vec<f32>> = BTreeMap::new();
    for t in &world.macroalga.seaweeds.tufts {
        let (species, variant, stage, scale) = body_of(t);
        let [e1, e2] = across(t.up);
        let (s, c) = (std::f32::consts::TAU * chance(t.id, 3)).sin_cos();
        let x: [f32; 3] = std::array::from_fn(|k| (c * e1[k] + s * e2[k]) * scale);
        let y: [f32; 3] = t.up.map(|v| v * scale);
        // Right-handed: z = x cross y
        let z = normalize(reef_procgen::proc_mesh::cross(x, y)).map(|v| v * scale);
        let at = foot(world, t);
        let buffer = sets.entry((species, variant, stage)).or_default();
        for k in 0..3 {
            buffer.extend([x[k], y[k], z[k], at[k]]);
        }
        let loose = t.traits().form == Form::Ball;
        buffer.extend([
            chance(t.id, 4),
            t.nutrient_status(),
            t.size_m()[0],
            if loose { 1.0 } else { 0.0 },
        ]);
    }
    (sets.into_iter())
        .map(|((species, variant, stage), buffer)| {
            let mut d = VarDictionary::new();
            d.set("species", species as i64);
            d.set("variant", variant as i64);
            d.set("stage", stage as i64);
            d.set("buffer", &PackedFloat32Array::from(buffer.as_slice()));
            d.to_variant()
        })
        .collect()
}

/// The runners between the tufts of a species in world space, or no surface.
pub fn runners(world: Option<&ReefWorld>, species: i64) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let Some(world) = world else {
        return mesh;
    };
    let species = species_of(species);
    let tufts = &world.macroalga.seaweeds.tufts;
    let field = &world.baked.field;
    let ground = |p: [f32; 3]| {
        let sand = p[1] - world.sand.height_at(p[0], p[2]);
        field.eval_rock_sdf(p).min(sand)
    };
    let mut body = ProcMesh::default();
    for t in tufts
        .iter()
        .filter(|t| t.species == species && t.parent != 0)
    {
        let Some(from) = tufts.iter().find(|o| o.id == t.parent) else {
            continue;
        };
        runner(&mut body, foot(world, from), foot(world, t), &ground, t.id);
    }
    if !body.indices.is_empty() {
        crate::procvis::add_proc_surface(&mut mesh, &body);
    }
    mesh
}
