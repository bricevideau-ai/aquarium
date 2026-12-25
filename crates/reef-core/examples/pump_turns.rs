//! How long the flow of pumps that take turns has to be averaged: solves it cycle by cycle, each going
//! on from the last, and compares averages over more and more cycles with that over all of them.
//! `cargo run --release -p reef-core --example pump_turns -- [seconds each] [cycles]`
use reef_core::flow::{solve_flow, FlowSolveOptions};
use reef_core::{FlowFieldCache, TankConfig, WaterShape};

/// Mean velocity, mean square speed and pressure on the sand.
struct Mean {
    u: [Vec<f32>; 3],
    square: Vec<f32>,
    bed: Vec<f32>,
}

impl Mean {
    fn of(all: &[FlowFieldCache]) -> Self {
        let share = 1.0 / all.len() as f32;
        let mean = |get: &dyn Fn(&FlowFieldCache, usize) -> f32, n: usize| -> Vec<f32> {
            (0..n)
                .map(|i| all.iter().map(|f| get(f, i)).sum::<f32>() * share)
                .collect()
        };
        let n = all[0].vel_x.len();
        Self {
            u: [
                mean(&|f, i| f.vel_x[i], n),
                mean(&|f, i| f.vel_y[i], n),
                mean(&|f, i| f.vel_z[i], n),
            ],
            square: mean(&|f, i| f.vel_mag[i].powi(2) + 2.0 * f.tke_m2s2[i], n),
            bed: mean(&|f, i| f.bed_pressure_pa[i], all[0].bed_pressure_pa.len()),
        }
    }

    /// Speed that passes a point (root mean square, m/s).
    fn passing(&self) -> Vec<f32> {
        self.square.iter().map(|s| s.sqrt()).collect()
    }
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
}

/// Difference of two fields in percent of the size of the second.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    100.0 * rms(&d) / rms(b)
}

fn main() {
    let args: Vec<f32> = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("a number"))
        .collect();
    let (turn, cycles) = (
        args.first().copied(),
        args.get(1).map_or(6, |n| *n as usize),
    );
    let mut config = TankConfig::default();
    config.set_pump_turn_s(turn.or(Some(10.0)));
    let field = reef_procgen::AquascapeField::from_config(
        config.dimensions,
        config.bed.clone(),
        &config.aquascape,
    );
    let baked = reef_procgen::bake_aquascape(field);
    // One cycle of run-up on the fine grid and one averaged, then one after the other
    let mut all: Vec<FlowFieldCache> = Vec::new();
    let one = |start: Option<&FlowFieldCache>| {
        let opts = FlowSolveOptions {
            coarse_steps: if start.is_some() { 1 } else { 9000 },
            ..Default::default()
        };
        solve_flow(&baked, &config.pumps, &WaterShape::default(), start, opts)
    };
    for n in 0..cycles {
        let t = std::time::Instant::now();
        let f = one(all.last());
        println!(
            "solve {n}: {:.0} s, mean flow {:.2} cm/s, pressure on the sand {:.3} Pa",
            t.elapsed().as_secs_f32(),
            100.0 * f.mean_speed_ms,
            f.bed_pressure_std_pa
        );
        all.push(f);
    }
    let best = Mean::of(&all);
    for n in 1..=cycles {
        let m = Mean::of(&all[..n]);
        println!(
            "first {n}: speed {:.2} cm/s, sand {:.3} Pa; apart from all: flow {:.0}%, speed {:.0}%, sand {:.0}%",
            100.0 * rms(&m.passing()),
            rms(&m.bed),
            (0..3).map(|k| apart(&m.u[k], &best.u[k]) / 3.0).sum::<f32>(),
            apart(&m.passing(), &best.passing()),
            apart(&m.bed, &best.bed)
        );
    }
}
