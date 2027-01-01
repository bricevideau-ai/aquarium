//! Tanks and helpers that the tests share.
#![allow(dead_code, reason = "no test file uses all of them")]

use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::PatchMaterial;

/// The usual tank with a rough flow and light, for tests of what lives in it.
pub fn fast_world() -> ReefWorld {
    fast_world_of(TankConfig::default())
}

pub fn fast_world_of(config: TankConfig) -> ReefWorld {
    ReefWorld::build(config, fast_flow(), fast_light())
}

pub fn fast_flow() -> FlowSolveOptions {
    FlowSolveOptions::steps(300, 80, 30)
}

pub fn fast_light() -> LightSolveOptions {
    LightSolveOptions::samples(8, 8, 4)
}

/// With a flow closer to the settled one, for tests of the water and the sand.
pub fn flowing_world_of(config: TankConfig) -> ReefWorld {
    ReefWorld::build(
        config,
        FlowSolveOptions::steps(900, 160, 45),
        LightSolveOptions::samples(4, 4, 4),
    )
}

pub fn sand_patches(w: &ReefWorld) -> Vec<usize> {
    let m = &w.baked.patches.material;
    (0..m.len())
        .filter(|&i| PatchMaterial::from_u8(m[i]) == PatchMaterial::SandTop)
        .collect()
}

/// Give all the water `mol_m3` of species `sp`.
pub fn set(w: &mut ReefWorld, sp: usize, mol_m3: f32) {
    let nb = w.baked.bulk_dims.len();
    w.bulk_chem.conc[sp * nb..(sp + 1) * nb].fill(mol_m3);
}

/// Water that passes everything at `speed` (m/s).
pub fn stream(w: &mut ReefWorld, speed: f32) {
    w.flow.vel_mag.fill(speed);
    w.flow.tke_m2s2.fill(0.0);
}

pub fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
