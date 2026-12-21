//! How does the live sand surface behave in a real tank?
//! `cargo run --release -p reef-core --example sand_bed -- [days] [state.reef]`
//!
//! Builds the default tank (or loads a checkpoint), prints the near-bed flow over the open sand,
//! runs the simulation for `days` (default 7) and prints the sand surface summary each day.
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

fn main() {
    let days: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);
    let mut w = match std::env::args().nth(2).filter(|p| !p.is_empty()) {
        Some(p) => reef_core::snapshot::load_checkpoint(&p).expect("load"),
        None => ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        ),
    };
    if std::env::var("PROBE").is_ok() {
        probe(&w);
    }
    let s = &w.sand;
    let mut speeds = Vec::new();
    let mut taus = Vec::new();
    for c in 0..s.len() {
        if s.open[c] {
            let u = s.bed_u[c];
            speeds.push((u[0] * u[0] + u[1] * u[1]).sqrt() * 100.0);
            taus.push(s.bed_shear_pa(c));
        }
    }
    speeds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    taus.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |v: &[f32], p: f32| v[((v.len() - 1) as f32 * p) as usize];
    println!(
        "open sand cells {} of {} ({} x {} at {:.1} mm)",
        speeds.len(),
        s.len(),
        s.nx,
        s.nz,
        s.dx * 1e3
    );
    println!(
        "near-bed speed cm/s: p10 {:.1}  p50 {:.1}  p90 {:.1}  p99 {:.1}  max {:.1}",
        q(&speeds, 0.1),
        q(&speeds, 0.5),
        q(&speeds, 0.9),
        q(&speeds, 0.99),
        q(&speeds, 1.0)
    );
    println!(
        "bed shear Pa:        p10 {:.3} p50 {:.3} p90 {:.3} p99 {:.3} max {:.3}",
        q(&taus, 0.1),
        q(&taus, 0.5),
        q(&taus, 0.9),
        q(&taus, 0.99),
        q(&taus, 1.0)
    );
    {
        let mut sc = w.sand.clone();
        println!("initial max slope {:.1} deg", sc.stats().max_slope_deg);
        let t0 = std::time::Instant::now();
        let e = &w.ecology;
        for _ in 0..24 {
            sc.step(
                3600.0,
                &e.infauna_density,
                &e.snail_stir,
                e.nx,
                e.nz,
                w.baked.col_dims.dx,
            );
        }
        println!("sand-only day: {:.2}s", t0.elapsed().as_secs_f32());
    }
    if let Ok(spec) = std::env::var("DIG") {
        // DIG=x,z,radius,depth (m): a burrowing animal digs a pit, spoil thrown 1.5 radii to +x
        let v: Vec<f32> = spec.split(',').filter_map(|t| t.parse().ok()).collect();
        let dug = w.sand.excavate([v[0], v[1]], v[2], v[3], [1.5 * v[2], 0.0]);
        let slumped = w.sand.avalanche(2000);
        println!(
            "dug {:.1} cm3, avalanches moved {:.1} cm3, steepest now {:.1} deg",
            dug * 1e6,
            slumped * 1e6,
            w.sand.stats().max_slope_deg
        );
    }
    let v0 = w.sand.total_volume_m3();
    println!("day  change_rms_mm change_max_mm surf_fines% sub_fines% max_slope mobile% bedload_cm3 creep_cm3 aval_cm3 animals_cm3");
    for d in 1..=days {
        let t0 = std::time::Instant::now();
        let tel = w.step_days(1.0);
        let st = tel.sand;
        let c = &w.sand.counters;
        println!(
            "{d:3}  {:6.3} {:6.2} {:6.2} {:6.2} {:5.1} {:5.2} {:8.2} {:8.2} {:8.2} {:8.2}   ({:.1}s)",
            st.change_rms_mm,
            st.change_max_mm,
            st.surface_fines_pct,
            st.substrate_fines_pct,
            st.max_slope_deg,
            st.mobile_pct,
            c.bedload_m3 * 1e6,
            c.creep_m3 * 1e6,
            c.avalanche_m3 * 1e6,
            c.animals_m3 * 1e6,
            t0.elapsed().as_secs_f32()
        );
    }
    let v1 = w.sand.total_volume_m3();
    println!("sand volume drift {:.2e} (relative)", (v1 - v0) / v0);
    if let Some(p) = std::env::args().nth(3) {
        reef_core::snapshot::save_checkpoint(&w, &p).expect("save");
        println!("saved {p}");
    }
}

#[allow(dead_code)]
fn probe(w: &ReefWorld) {
    let f = &w.flow;
    let d = f.lbm_dims;
    let (nx, ny) = (d.nx as usize, d.ny as usize);
    let mut v: Vec<f32> = f.bed_shear_pa.clone();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "flow.bed_shear_pa p50 {:.4} p90 {:.4} max {:.4}",
        v[v.len() / 2],
        v[v.len() * 9 / 10],
        v[v.len() - 1]
    );
    for iy in 0..12 {
        let mut s = 0.0;
        let mut m: f32 = 0.0;
        let mut n = 0;
        let mut kinds = [0usize; 4];
        for iz in 0..d.nz as usize {
            for ix in 0..nx {
                let i = reef_kernels::idx_3d(ix, iy, iz, nx, ny);
                kinds[f.cell_kind[i] as usize] += 1;
                if f.cell_kind[i] == 0 {
                    s += f.vel_mag[i];
                    m = m.max(f.vel_mag[i]);
                    n += 1;
                }
            }
        }
        println!(
            "iy {iy} y={:.3} kinds {:?} mean {:.3} max {:.3}",
            d.origin[1] + (iy as f32 + 0.5) * d.dx,
            kinds,
            s / n.max(1) as f32,
            m
        );
    }
}
