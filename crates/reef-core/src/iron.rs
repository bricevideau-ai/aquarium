//! Dissolved iron that the sand gives off. Iron dissolves out of the grains only where both oxygen and
//! nitrate have run out, and sulfide holds it back; pore water carries it up, and it rusts on the way
//! wherever it meets oxygen. The grains hold far more than the tank ever uses, so only the flow is
//! worked out, as a steady state. See `docs/sources/algae.md`.

use crate::percolation::{DarcyFlowCache, SandBedChemState};
use reef_kernels::chem::{SP_H2S, SP_NO3, SP_O2};
use reef_procgen::JaubertBedConfig;

/// Oxygen and nitrate (`mol/m^3`) below which iron dissolves (0.3 mg/L of each, assumed).
const NO_O2: f32 = 0.3 / 32.0;
const NO_NO3: f32 = 0.3 / 62.0;
/// Iron in the pore water where it dissolves (`mmol/m^3`, low end of what shelf sands hold, assumed).
const DISSOLVED: f64 = 20.0;
/// Solubility of iron sulfide: `Fe HS / H = 10^-2.95`.
const LOG_K_FES: f64 = -2.95;
/// Rusting in sea water at pH 8 and 6.7 mg/L of oxygen (half in 3.2 minutes), and what a unit of pH
/// adds to its logarithm (PMC8851691).
const RUST_PER_S: f64 = 0.0036;
const RUST_AT_O2: f64 = 6.7 / 32.0;
const RUST_PER_PH: f64 = 1.78;
/// Diffusion of iron in pore water (`m^2/s`), with the detours around the grains.
const DIFFUSION: f64 = 4.9e-10;
/// Part of the iron at the top of the sand that gets into the open water, the rest rusts there: 3 to 7
/// `umol/m^2/day` over sand that this model has giving off some 500 (Huettel et al. 1998).
pub const ESCAPES: f32 = 0.01;
/// Sweeps over the bed at most, and the change (`mmol/m^3`) at which to stop.
const SWEEPS: usize = 400;
const DONE: f64 = 1e-4;

/// What leaves the top of each column of open sand (`umol/m^2/day`).
pub fn iron_from_sand(
    sand: &SandBedChemState,
    darcy: &DarcyFlowCache,
    bed: &JaubertBedConfig,
    open: &[f32],
) -> Vec<f32> {
    let n = sand.dims.len();
    let cols = sand.dims.columns();
    let layers = n / cols;
    let (nx, nz) = (sand.dims.nx as usize, sand.dims.nz as usize);
    let dx = sand.dims.dx_horiz as f64;
    let phi = bed.porosity as f64;
    let at = |sp: usize, i: usize| sand.conc[sp * n + i].max(0.0);
    let mut held = vec![-1.0_f64; n];
    let mut rust = vec![0.0_f64; n];
    for i in cols..n {
        let ph = sand.ph[i] as f64;
        if !sand.rock[i] && at(SP_O2, i) < NO_O2 && at(SP_NO3, i) < NO_NO3 {
            let with_sulfide =
                1e6 * 10f64.powf(LOG_K_FES - ph) / (at(SP_H2S, i) as f64 * 1e-3).max(1e-12);
            held[i] = DISSOLVED.min(with_sulfide);
        }
        rust[i] =
            RUST_PER_S * at(SP_O2, i) as f64 / RUST_AT_O2 * 10f64.powf(RUST_PER_PH * (ph - 8.0));
    }
    let mut fe: Vec<f64> = held.iter().map(|x| x.max(0.0)).collect();
    if held.iter().all(|&h| h <= 0.0) {
        return vec![0.0; cols];
    }
    let mix = |i: usize, j: usize| {
        DIFFUSION + 0.5 * (sand.bioturbation_diff[i] + sand.bioturbation_diff[j]) as f64
    };
    let dy: Vec<f64> = (0..cols)
        .map(|col| sand.shape.layer_m(bed, col) as f64)
        .collect();
    let area = dx * dx * phi;
    // Between two columns: as high as their mean
    let side = |a: usize, b: usize| dx * 0.5 * (dy[a] + dy[b]) * phi;
    for _ in 0..SWEEPS {
        let mut change = 0.0_f64;
        for k in 0..layers {
            for col in 0..cols {
                let i = k * cols + col;
                if held[i] >= 0.0 || sand.rock[i] {
                    continue;
                }
                let (ix, iz) = (col % nx, col / nx);
                let (pore, dy) = (sand.pore_volume(bed, i) as f64, dy[col]);
                let (mut gain, mut loss) = (0.0, rust[i] * pore);
                let mut face = |inflow: f32, from: Option<usize>, by_mixing: f64| {
                    if matches!(from, Some(j) if sand.rock[j]) {
                        return;
                    }
                    let c = from.map_or(0.0, |j| fe[j]);
                    let inflow = inflow as f64;
                    gain += (inflow.max(0.0) + by_mixing) * c;
                    loss += (-inflow).max(0.0) + by_mixing;
                };
                if k > 0 {
                    let j = i - cols;
                    face(darcy.q_up[j], Some(j), mix(i, j) * area / dy);
                }
                if k + 1 < layers {
                    let j = i + cols;
                    face(-darcy.q_up[i], Some(j), mix(i, j) * area / dy);
                } else {
                    face(
                        -darcy.q_top[col],
                        None,
                        mix(i, i) * area * open[col] as f64 / (0.5 * dy),
                    );
                }
                if ix > 0 {
                    face(
                        darcy.q_x[i - 1],
                        Some(i - 1),
                        mix(i, i - 1) * side(col, col - 1) / dx,
                    );
                }
                if ix + 1 < nx {
                    face(
                        -darcy.q_x[i],
                        Some(i + 1),
                        mix(i, i + 1) * side(col, col + 1) / dx,
                    );
                }
                if iz > 0 {
                    face(
                        darcy.q_z[i - nx],
                        Some(i - nx),
                        mix(i, i - nx) * side(col, col - nx) / dx,
                    );
                }
                if iz + 1 < nz {
                    face(
                        -darcy.q_z[i],
                        Some(i + nx),
                        mix(i, i + nx) * side(col, col + nx) / dx,
                    );
                }
                let c = if loss > 0.0 { gain / loss } else { 0.0 };
                change = change.max((c - fe[i]).abs());
                fe[i] = c;
            }
        }
        if change < DONE {
            break;
        }
    }
    (0..cols)
        .map(|col| {
            let i = (layers - 1) * cols + col;
            let bare = open[col] as f64;
            if bare <= 0.05 || sand.rock[i] {
                return 0.0;
            }
            let out =
                (darcy.q_top[col] as f64).max(0.0) + mix(i, i) * area * bare / (0.5 * dy[col]);
            (out * fe[i] * 1e3 * 86400.0 / (dx * dx * bare)) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
    use reef_kernels::chem::N_SPECIES;

    #[test]
    fn iron_leaves_the_sand_once_oxygen_and_nitrate_are_gone() {
        let mut w = ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        );
        let given_off = |w: &ReefWorld| -> f32 {
            let open = &w.baked.sand_open_fraction;
            iron_from_sand(&w.sand_chem, &w.darcy, &w.config.bed, open)
                .iter()
                .sum()
        };
        let n = w.sand_chem.dims.len();
        let deep = n / 2;
        assert_eq!(w.sand_chem.conc.len(), n * N_SPECIES);
        let set = |w: &mut ReefWorld, sp: usize, c: f32| {
            w.sand_chem.conc[sp * n..sp * n + deep].fill(c);
        };
        set(&mut w, SP_O2, 0.0);
        set(&mut w, SP_NO3, 0.05);
        assert_eq!(given_off(&w), 0.0, "nitrate holds it back");
        set(&mut w, SP_NO3, 0.0);
        set(&mut w, SP_H2S, 0.0);
        let free = given_off(&w);
        assert!(free > 0.0);
        set(&mut w, SP_H2S, 0.1);
        assert!(given_off(&w) < 0.2 * free, "sulfide binds it");
    }
}
