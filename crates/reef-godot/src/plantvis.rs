//! The *Sargassum* for the viewer: its render mesh, and what the GPU needs to make it sway.

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::macroalga::{Branch, Sargassum, LEAF_AREA_M2_PER_G, MAX_BRANCHES};
use reef_core::ReefWorld;
use reef_procgen::sargassum::{resample, sargassum_mesh, BranchShape, BRANCH_NODES};

/// Stiffness of living brown-algal stem (Pa), and its radius near the holdfast (m).
const STEM_MODULUS_PA: f32 = 6.0e6;
/// Dry tissue as part of fresh mass, and how much denser fresh tissue is than sea water (kg/m^3).
const DRY_FRACTION: f32 = 0.15;
const TISSUE_EXCESS: f32 = 40.0;
/// Length below which a branch carries no floats yet, and the lift of its floats relative to the
/// weight of its leaves once it does (assumed: enough to stand upright in slow water).
const FLOATS_FROM_M: f32 = 0.04;
const FLOAT_LIFT: f32 = 7.0;

/// Changes when the plant should be drawn again.
pub fn revision(world: &ReefWorld) -> i64 {
    let Some(p) = &world.macroalga.plant else {
        return 0;
    };
    // 2% steps in mass, 5% steps in colour
    let mut h = 1 + p.branches.len() as i64;
    for b in &p.branches {
        h = h
            .wrapping_mul(1_000_003)
            .wrapping_add((b.mass_g.max(1e-4).ln() * 50.0).round() as i64);
        h = h
            .wrapping_mul(31)
            .wrapping_add((b.length_m * 1000.0).round() as i64);
    }
    h.wrapping_mul(31)
        .wrapping_add((p.nutrient_status() * 20.0).round() as i64)
}

fn shape(b: &Branch) -> BranchShape {
    let l = b.length_m * 100.0;
    let normal_g = 0.035 * l * (1.0 + l / 20.0);
    BranchShape {
        seed: b.seed,
        nodes: resample(&b.path),
        length_m: b.length_m,
        bushiness: b.mass_g / normal_g.max(1e-6),
    }
}

pub fn mesh(plant: &Sargassum) -> Gd<ArrayMesh> {
    let shapes: Vec<_> = plant.branches.iter().map(shape).collect();
    let pm = sargassum_mesh(plant.anchor, plant.normal, &shapes, plant.nutrient_status());
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &pm);
    mesh
}

/// Still-water pose, `MAX_BRANCHES` rows of `BRANCH_NODES` points (xyz, 1 = in use).
pub fn rest_nodes(plant: &Sargassum) -> Vec<f32> {
    let mut out = vec![0.0; MAX_BRANCHES * BRANCH_NODES * 4];
    for (b, row) in plant.branches.iter().zip(out.chunks_mut(BRANCH_NODES * 4)) {
        for (p, q) in resample(&b.path).iter().zip(row.chunks_mut(4)) {
            q.copy_from_slice(&[p[0], p[1], p[2], 1.0]);
        }
    }
    out
}

/// Mechanics per branch, 8 numbers each: bending stiffness at the base (N m^2), leaf area per
/// metre (m), net lift where it has floats and where it has none (N/m), moving mass per metre with
/// the water it drags along (kg/m), length (m), where floats start (0..1), unused.
pub fn mechanics(plant: &Sargassum) -> Vec<f32> {
    let mut out = vec![0.0; MAX_BRANCHES * 8];
    for (b, row) in plant.branches.iter().zip(out.chunks_mut(8)) {
        let len = b.length_m.max(0.01);
        let dry = b.mass_g / len; // g/m
        let r = 0.0008 + 0.0005 * (len / 0.3).min(1.0);
        let area = dry * LEAF_AREA_M2_PER_G;
        let fresh = dry * 1e-3 / DRY_FRACTION; // kg/m
        let weight = fresh / 1100.0 * TISSUE_EXCESS * 9.81;
        row[0] = STEM_MODULUS_PA * std::f32::consts::FRAC_PI_4 * r.powi(4);
        row[1] = area;
        row[2] = weight * (FLOAT_LIFT - 1.0);
        row[3] = -weight;
        // Leaves ~1 cm wide each carry a cylinder of water along, about a third of it across
        row[4] = fresh + 1025.0 * std::f32::consts::FRAC_PI_4 * 0.010 * area * 0.3;
        row[5] = len;
        row[6] = (FLOATS_FROM_M / len).min(1.0);
    }
    out
}

/// Distance to the rock (m) on a 1 cm grid over the tank, x fastest, then y, then z.
pub fn rock_distance(world: &ReefWorld) -> (Vec<f32>, [i32; 3]) {
    const DX: f32 = 0.01;
    let t = &world.baked.field.tank;
    let n = [
        (t.length_x / DX).round() as i32 + 1,
        (t.water_surface_y / DX).ceil() as i32 + 1,
        (t.depth_z / DX).round() as i32 + 1,
    ];
    let mut out = Vec::with_capacity((n[0] * n[1] * n[2]) as usize);
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                out.push(world.baked.field.eval_rock_sdf([
                    x as f32 * DX,
                    y as f32 * DX,
                    z as f32 * DX,
                ]));
            }
        }
    }
    (out, n)
}
