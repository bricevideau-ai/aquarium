//! Circulation check: pump turnover, delivered jet flow, jet decay, near-bed speed, bed pressure
//! and porewater exchange for a set of pump layouts.
//! `cargo run --release -p reef-core --example flow_audit -- [average_steps] [layout...]`
use reef_core::config::{PumpConfig, TankConfig};
use reef_core::flow::{solve_quasi_steady_flow, FlowSolveOptions};
use reef_core::percolation::solve_jaubert_darcy_flow;
use reef_kernels::{idx_2d, idx_3d};
use reef_procgen::{bake_aquascape, AquascapeField};

fn pump(pos: [f32; 3], dir: [f32; 3], lph: f32) -> PumpConfig {
    PumpConfig {
        position: pos,
        aim_dir: dir,
        flow_rate_lph: lph,
        ..PumpConfig::default_jaubert_nano()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let avg: usize = args.first().map_or(150, |a| a.parse().unwrap());
    let warm: usize = std::env::var("WARM").map_or(450, |a| a.parse().unwrap());
    let mut cfg = TankConfig::default();
    if std::env::var("EMPTY").is_ok() {
        // A single pebble in a corner: an (almost) bare tank for free-jet checks
        cfg.aquascape.pieces = vec![reef_procgen::RockPiece {
            id: 0,
            seed: 1,
            archetype: reef_procgen::RockArchetype::Rubble,
            position: [0.56, 0.12, 0.36],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [0.02, 0.02, 0.02],
            cavity_strength: 0.0,
            strata_bias: 0.0,
            cluster_id: 0,
        }];
    }
    let field = AquascapeField::from_config(cfg.dimensions, cfg.bed.clone(), &cfg.aquascape);
    let baked = bake_aquascape(field);
    let coarse: usize = std::env::var("COARSE").map_or(2400, |a| a.parse().unwrap());
    // Rock height profile: open share of each 2 cm slice of the tank
    if std::env::var("ROCK").is_ok() {
        let d = baked.lbm_dims;
        for iy in (0..d.ny as usize).step_by(2) {
            let mut solid = 0;
            for iz in 0..d.nz as usize {
                for ix in 0..d.nx as usize {
                    if baked.field.eval_rock_sdf(d.cell_center(ix, iy, iz)) < 0.0 {
                        solid += 1;
                    }
                }
            }
            println!(
                "y {:.2} m: rock {:.0}%",
                d.cell_center(0, iy, 0)[1],
                solid as f32 * 100.0 / (d.nx * d.nz) as f32
            );
        }
    }
    let env = |k: &str, d: f32| std::env::var(k).map_or(d, |v| v.parse().unwrap());
    let (q, noz) = (env("Q", 400.0), env("NOZ", 0.006));
    let pump = |pos, dir, lph| PumpConfig {
        nozzle_radius_m: noz,
        ..pump(pos, dir, lph)
    };
    let layouts: Vec<(&str, Vec<PumpConfig>)> = vec![
        ("old320", vec![PumpConfig::default_jaubert_nano()]),
        (
            "free",
            vec![pump([0.045, 0.24, 0.20], [1.0, 0.0, 0.0], 320.0)],
        ),
        (
            "old700",
            vec![pump([0.045, 0.295, 0.12], [0.95, -0.05, 0.30], 700.0)],
        ),
        (
            "up700",
            vec![pump([0.045, 0.295, 0.12], [0.95, 0.10, 0.30], 700.0)],
        ),
        (
            "cross",
            vec![
                pump([0.045, 0.31, 0.06], [0.80, 0.08, 0.55], q),
                pump([0.555, 0.31, 0.06], [-0.80, 0.08, 0.55], q),
            ],
        ),
        (
            "diag",
            vec![
                pump([0.045, 0.31, 0.06], [0.85, 0.08, 0.45], q),
                pump([0.555, 0.31, 0.34], [-0.85, 0.08, -0.45], q),
            ],
        ),
        (
            "wide",
            vec![
                pump([0.045, 0.31, 0.05], [0.86, 0.08, 0.50], q),
                pump([0.555, 0.31, 0.05], [-0.86, 0.08, 0.50], q),
            ],
        ),
        (
            "steep",
            vec![
                pump([0.045, 0.31, 0.06], [0.80, 0.14, 0.55], q),
                pump([0.555, 0.31, 0.06], [-0.80, 0.14, 0.55], q),
            ],
        ),
        (
            "stagger",
            vec![
                pump([0.045, 0.33, 0.06], [0.82, 0.05, 0.52], q),
                pump([0.555, 0.29, 0.06], [-0.82, 0.05, 0.52], q),
            ],
        ),
        (
            "stagwide",
            vec![
                pump([0.045, 0.33, 0.05], [0.90, 0.05, 0.42], q),
                pump([0.555, 0.29, 0.05], [-0.90, 0.05, 0.42], q),
            ],
        ),
        (
            "low",
            vec![
                pump([0.045, 0.31, 0.05], [0.92, 0.08, 0.36], q),
                pump([0.555, 0.31, 0.05], [-0.92, 0.08, 0.36], q),
            ],
        ),
        (
            "face",
            vec![
                pump([0.045, 0.31, 0.10], [0.95, 0.08, 0.15], q),
                pump([0.555, 0.31, 0.30], [-0.95, 0.08, -0.15], q),
            ],
        ),
        (
            "single",
            vec![pump([0.045, 0.31, 0.06], [0.85, 0.08, 0.45], 2.0 * q)],
        ),
    ];
    for (name, pumps) in layouts
        .iter()
        .filter(|l| args.len() < 2 || args[1..].iter().any(|a| a == l.0))
    {
        let t0 = std::time::Instant::now();
        let flow = solve_quasi_steady_flow(
            &baked,
            pumps,
            FlowSolveOptions {
                warmup_steps: warm,
                average_steps: avg,
                coarse_steps: coarse,
                ..Default::default()
            },
        );
        let el = t0.elapsed().as_secs_f32();
        let darcy = solve_jaubert_darcy_flow(&baked, &cfg.bed, &flow);
        let d = flow.lbm_dims;
        let (nx, ny) = (d.nx as usize, d.ny as usize);
        let total: f32 = pumps.iter().map(|p| p.flow_rate_lph).sum();
        println!(
            "\n== {name}: {total:.0} L/h, dt {:.4} s, averaged {:.1} s, solved in {el:.1} s",
            flow.dt_lbm_s,
            flow.dt_lbm_s * avg as f32
        );
        println!(
            "mean {:.2} cm/s max {:.1} cm/s | bed pressure std {:.4} Pa",
            flow.mean_speed_ms * 100.0,
            flow.max_speed_ms * 100.0,
            flow.bed_pressure_std_pa
        );
        // Jet: flux through a disc and centreline speed at distances along the aim
        for p in pumps {
            let dir = p.normalized_dir();
            let u0 = p.flow_rate_lph / 3.6e6 / (std::f32::consts::PI * p.nozzle_radius_m.powi(2));
            print!("  jet u0 {:.1} cm/s:", u0 * 100.0);
            for s in [0.03f32, 0.06, 0.12, 0.24, 0.38, 0.46] {
                let (mut best, mut q, mut mom) = (0.0f32, 0.0f32, 0.0f32);
                for iz in 0..d.nz as usize {
                    for iy in 0..ny {
                        for ix in 0..nx {
                            let c = d.cell_center(ix, iy, iz);
                            let r = [
                                c[0] - p.position[0],
                                c[1] - p.position[1],
                                c[2] - p.position[2],
                            ];
                            let ax = r[0] * dir[0] + r[1] * dir[1] + r[2] * dir[2];
                            let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2] - ax * ax;
                            if (ax - s).abs() < 0.01 && r2 < (0.03 + 0.2 * s).powi(2) {
                                let i = idx_3d(ix, iy, iz, nx, ny);
                                let u = flow.vel_x[i] * dir[0]
                                    + flow.vel_y[i] * dir[1]
                                    + flow.vel_z[i] * dir[2];
                                best = best.max(u);
                                q += u.max(0.0) * d.dx.powi(3) / 0.02;
                                mom += u.max(0.0).powi(2) * d.dx.powi(3) / 0.02;
                            }
                        }
                    }
                }
                print!(
                    " {:.0}cm u {:.1} Q {:.0} M/M0 {:.2} |",
                    s * 100.0,
                    best * 100.0,
                    q * 3.6e6,
                    mom / (u0 * p.flow_rate_lph / 3.6e6)
                );
            }
            println!();
        }
        if std::env::var("SLICE").is_ok() {
            let show =
                |lbl: &str, get: &dyn Fn(usize, usize) -> usize, rows: usize, v: &Vec<f32>| {
                    println!("  {lbl} (mm/s), x every 2 cm");
                    for r in (0..rows).rev() {
                        println!(
                            "{}",
                            (0..nx)
                                .step_by(2)
                                .map(|x| format!("{:5.0}", v[get(x, r)] * 1e3))
                                .collect::<String>()
                        );
                    }
                };
            let zc = d.nz as usize / 2;
            let yc = ((pumps[0].position[1] - d.origin[1]) / d.dx) as usize;
            show(
                "u_x side view through the middle",
                &|x, r| idx_3d(x, r, zc, nx, ny),
                ny,
                &flow.vel_x,
            );
            show(
                "u_x from above at pump height",
                &|x, r| idx_3d(x, yc, r * 2, nx, ny),
                d.nz as usize / 2,
                &flow.vel_x,
            );
            println!("dims {nx} {ny} {} origin {:?}", d.nz, d.origin);
        }
        let cols = baked.col_dims;
        let mut open = 0;
        let (mut ub, mut slow) = (0.0f32, 0);
        for z in 0..cols.nz as usize {
            for x in 0..cols.nx as usize {
                let c = idx_2d(x, z, cols.nx as usize);
                if baked.sand_open_fraction[c] < 0.5 {
                    continue;
                }
                let iy = ((baked.sand_height_2d[c] + 0.015 - d.origin[1]) / d.dx) as usize;
                let u = flow.vel_mag[idx_3d(2 * x, iy, 2 * z, nx, ny)];
                ub += u;
                open += 1;
                if u < 0.01 {
                    slow += 1;
                }
            }
        }
        let a = cols.dx * cols.dx;
        let ex: f32 = darcy.q_top.iter().map(|q| q.max(0.0)).sum::<f32>() * 86400.0 * 1000.0;
        println!("  1.5 cm above sand: mean {:.2} cm/s, {}% below 1 cm/s | porewater exchange {:.1} L/day, mean pore speed {:.0} cm/day",
            ub / open as f32 * 100.0, slow * 100 / open, ex, darcy.mean_vp_ms * 8.64e6);
        for (label, f) in [
            ("bed pressure mPa", &flow.bed_pressure_pa),
            ("seepage mm/day", &darcy.q_top),
        ] {
            if std::env::var("MAP").is_err() {
                break;
            }
            println!("  {label}");
            for z in (0..cols.nz as usize).step_by(2) {
                println!(
                    "{}",
                    (0..cols.nx as usize)
                        .step_by(2)
                        .map(|x| {
                            let v = f[idx_2d(x, z, cols.nx as usize)];
                            format!(
                                "{:6.0}",
                                if label.starts_with("bed") {
                                    v * 1e3
                                } else {
                                    v / a * 8.64e7
                                }
                            )
                        })
                        .collect::<String>()
                );
            }
        }
    }
}
