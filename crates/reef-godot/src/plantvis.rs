//! The *Sargassum* for the viewer: its render mesh, and what the GPU needs to make it sway.

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::macroalga::{
    Branch, Sargassum, BRANCH_G_PER_CM, BUSHY_LEN_CM, LEAF_AREA_M2_PER_G, MAX_BRANCHES, MAX_PLANTS,
};
use reef_core::ReefWorld;
use reef_kernels::seawater::GRAVITY;
use reef_procgen::proc_mesh::ProcMesh;
use reef_procgen::sargassum::{resample, sargassum_mesh, BranchShape, BRANCH_NODES};

use crate::paint::mixed;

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
    /// Steps for each factor e in mass (2% each), for each metre of length (1 mm) and of bare stem (5 mm), and for
    /// the whole range of colour.
    const MASS_STEPS: f32 = 50.0;
    const LENGTH_STEPS: f32 = 1000.0;
    const BARE_STEPS: f32 = 200.0;
    const COLOUR_STEPS: f32 = 20.0;
    const SMALL_PRIME: i64 = 31;
    let mut h = world.macroalga.plants.len() as i64;
    for p in &world.macroalga.plants {
        h = mixed(h, p.seed as i64 + p.branches.len() as i64);
        for b in &p.branches {
            h = mixed(h, (b.mass_g.max(1e-4).ln() * MASS_STEPS).round() as i64);
            h = h.wrapping_mul(SMALL_PRIME).wrapping_add(
                (b.length_m * LENGTH_STEPS).round() as i64 + (b.bare_m * BARE_STEPS).round() as i64,
            );
        }
        h = h
            .wrapping_mul(SMALL_PRIME)
            .wrapping_add((p.nutrient_status() * COLOUR_STEPS).round() as i64);
    }
    h
}

/// Branch rows on the GPU: every plant has `MAX_BRANCHES` of them.
pub const ROWS: usize = MAX_PLANTS * MAX_BRANCHES;

fn shape(b: &Branch) -> BranchShape {
    const CM_PER_M: f32 = 100.0;
    let l = b.length_m * CM_PER_M;
    let normal_g = BRANCH_G_PER_CM * l * (1.0 + l / BUSHY_LEN_CM);
    BranchShape {
        seed: b.seed,
        bare_m: b.bare_m,
        nodes: resample(&b.path),
        length_m: b.length_m,
        bushiness: b.mass_g / normal_g.max(1e-6),
    }
}

/// Numbers that each branch has in `UV2.x`, one for each kind of organ (see `reef_procgen::sargassum`).
const CODES: usize = 8;

pub fn mesh(plants: &[Sargassum]) -> Gd<ArrayMesh> {
    let mut pm = ProcMesh::default();
    for (k, plant) in plants.iter().enumerate() {
        let shapes: Vec<_> = plant.branches.iter().map(shape).collect();
        let mut one = sargassum_mesh(plant.anchor, plant.normal, &shapes, plant.nutrient_status());
        for u in &mut one.uv2s {
            u[0] += (CODES * k * MAX_BRANCHES) as f32;
        }
        pm.append(&one);
    }
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &pm);
    mesh
}

/// Every branch in use with its row on the GPU.
fn rows(plants: &[Sargassum]) -> impl Iterator<Item = (usize, &Branch)> {
    plants.iter().enumerate().flat_map(|(k, p)| {
        let first = k * MAX_BRANCHES;
        p.branches
            .iter()
            .enumerate()
            .map(move |(i, b)| (first + i, b))
    })
}

/// Still-water pose, `ROWS` rows of `BRANCH_NODES` points (xyz, 1 = in use).
pub fn rest_nodes(plants: &[Sargassum]) -> Vec<f32> {
    let mut out = vec![0.0; ROWS * BRANCH_NODES * 4];
    for (r, b) in rows(plants) {
        let row = &mut out[r * BRANCH_NODES * 4..][..BRANCH_NODES * 4];
        for (p, q) in resample(&b.path).iter().zip(row.chunks_mut(4)) {
            q.copy_from_slice(&[p[0], p[1], p[2], 1.0]);
        }
    }
    out
}

/// Mechanics per branch, 8 numbers each: bending stiffness at the base (N m^2), leaf area per
/// metre (m), net lift where it has floats and where it has none (N/m), moving mass per metre with
/// the water it drags along (kg/m), length (m), where floats start (0..1), unused.
pub fn mechanics(plants: &[Sargassum]) -> Vec<f32> {
    const NUMBERS: usize = 8;
    /// Shortest branch (m).
    const SHORTEST_M: f32 = 0.01;
    /// Radius of the stem of a short branch, how much thicker that of a grown one is, and its length (m, assumed).
    const STEM_M: f32 = 0.0008;
    const THICKER_M: f32 = 0.0005;
    const GROWN_M: f32 = 0.3;
    const SEAWATER_KG_M3: f32 = 1025.0;
    /// Density of fresh tissue (kg/m^3).
    const TISSUE_KG_M3: f32 = 1100.0;
    /// Each leaf carries a cylinder of water along, about a third of it across.
    const LEAF_WIDE_M: f32 = 0.010;
    const ACROSS: f32 = 0.3;
    let mut out = vec![0.0; ROWS * NUMBERS];
    for (r, b) in rows(plants) {
        let row = &mut out[r * NUMBERS..][..NUMBERS];
        let len = b.length_m.max(SHORTEST_M);
        let dry = b.mass_g / len; // g/m
        let radius = STEM_M + THICKER_M * (len / GROWN_M).min(1.0);
        let area = dry * LEAF_AREA_M2_PER_G;
        let fresh = dry * 1e-3 / DRY_FRACTION; // kg/m
        let weight = fresh / TISSUE_KG_M3 * TISSUE_EXCESS * GRAVITY;
        row[0] = STEM_MODULUS_PA * std::f32::consts::FRAC_PI_4 * radius.powi(4);
        row[1] = area;
        row[2] = weight * (FLOAT_LIFT - 1.0);
        row[3] = -weight;
        row[4] = fresh + SEAWATER_KG_M3 * std::f32::consts::FRAC_PI_4 * LEAF_WIDE_M * area * ACROSS;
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
