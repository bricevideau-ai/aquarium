//! How corals change the flow: speed inside each colony with and without its branches, how far a
//! new solve lands from the last one without any change, and how long it takes.
//! `cargo run --release -p reef-core --example coral_flow -- start.reef [L/h]`
use reef_core::{solve_flow, FlowFieldCache, FlowSolveOptions, WaterShape};

fn speeds(flow: &FlowFieldCache, cells: &[usize]) -> f32 {
    cells.iter().map(|&i| flow.vel_mag[i]).sum::<f32>() / cells.len().max(1) as f32 * 100.0
}

/// Root mean square difference over the water, and mean speed (cm/s).
fn apart(a: &FlowFieldCache, b: &FlowFieldCache) -> f32 {
    let (mut sum, mut n) = (0.0, 0);
    for i in (0..a.vel_x.len()).filter(|&i| a.cell_kind[i] != 1 && a.cell_kind[i] != 2) {
        sum += (a.vel_x[i] - b.vel_x[i]).powi(2)
            + (a.vel_y[i] - b.vel_y[i]).powi(2)
            + (a.vel_z[i] - b.vel_z[i]).powi(2);
        n += 1;
    }
    (sum / n as f32).sqrt() * 100.0
}

fn main() {
    let path = std::env::args().nth(1).expect("a .reef save");
    let mut w = reef_core::snapshot::load_checkpoint(path).expect("load");
    if let Some(lph) = std::env::args().nth(2) {
        w.config.set_total_flow_lph(lph.parse().expect("L/h"));
    }
    let dims = w.baked.lbm_dims;
    let shape = WaterShape::now(
        &WaterShape::default(),
        &w.corals.colonies,
        &w.mat_corals.heads,
        &w.sand,
        dims,
    );
    let none = WaterShape::default();
    let t = std::time::Instant::now();
    WaterShape::now(
        &WaterShape::default(),
        &w.corals.colonies,
        &w.mat_corals.heads,
        &w.sand,
        dims,
    );
    println!("shape worked out in {:?}", t.elapsed());
    println!("in the way: {:.0} cm2", shape.compare(&none, dims.dx).0);
    let solve = |what: &str, s: &WaterShape, from: Option<&FlowFieldCache>, coarse: usize| {
        let t = std::time::Instant::now();
        let opts = FlowSolveOptions {
            coarse_steps: coarse,
            ..Default::default()
        };
        let flow = solve_flow(&w.baked, &w.config.pumps, s, from, opts);
        println!(
            "{what}: {:.1} s, mean {:.2} max {:.1} cm/s, bed pressure {:.4} Pa",
            t.elapsed().as_secs_f32(),
            flow.mean_speed_ms * 100.0,
            flow.max_speed_ms * 100.0,
            flow.bed_pressure_std_pa
        );
        flow
    };
    let bare = solve("bare, from rest", &none, None, 9000);
    let again = solve("bare, from itself", &none, Some(&bare), 9000);
    let short = solve("bare, from itself, short", &none, Some(&bare), 2000);
    let full = solve("corals, from bare", &shape, Some(&bare), 9000);
    let quick = solve("corals, from bare, short", &shape, Some(&bare), 2000);
    let rest = solve("corals, from rest", &shape, None, 9000);
    for (what, a, b) in [
        ("solved twice", &bare, &again),
        ("solved twice, short", &bare, &short),
        ("corals against bare", &bare, &full),
        ("corals: short against long", &full, &quick),
        ("corals: from rest against from bare", &full, &rest),
    ] {
        println!("{what}: {:.2} cm/s apart", apart(a, b));
    }
    for c in &w.corals.colonies {
        let one = WaterShape::now(&none, std::slice::from_ref(c), &[], &w.sand, dims);
        let n = one.canopy.len() as f32;
        let mean = |k: usize| one.canopy.iter().map(|d| d.1.b[k]).sum::<f32>() / n;
        let cells: Vec<usize> = one.canopy.iter().map(|d| d.0 as usize).collect();
        // Those with corals on all six sides
        let (nx, ny) = (dims.nx as usize, dims.ny as usize);
        let core: Vec<usize> = cells
            .iter()
            .copied()
            .filter(|&i| {
                [1, nx, nx * ny]
                    .iter()
                    .all(|s| cells.contains(&(i + s)) && cells.contains(&(i - s)))
            })
            .collect();
        println!(
            "{:?} {:.1?} cm: {} cells, {:.0} cm2, drag {:.0} {:.0} {:.0} per m | whole {:.2} -> {:.2} cm/s | core of {} {:.2} -> {:.2} cm/s",
            c.species,
            c.size_m().map(|v| v * 100.0),
            cells.len(),
            one.compare(&none, dims.dx).0,
            mean(0), mean(1), mean(2),
            speeds(&bare, &cells),
            speeds(&full, &cells),
            core.len(),
            speeds(&bare, &core),
            speeds(&full, &core),
        );
    }
}
