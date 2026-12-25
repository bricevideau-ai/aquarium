//! Does the sand bed behave like a Jaubert bed (coarse sand) or a deep fine sand bed? Runs a tank
//! and prints the redox state of the open sand, the sand under the rock and the plenum.
//! `cargo run --release -p reef-core --example jaubert_bed -- <days> [out.reef]`
//! Settings: `GRAIN` (mm), `CLOG` (permeability relative to clean sand),
//! `LIVE_C` (organic carbon of the new live sand, times the default), `FEED` (g/day), `FLOW` (L/h, all pumps),
//! `TURNS` (s, the pumps run one after the other), `NO3_MAX` (mg/L, holds the
//! tank's nitrate below this, as a fuge or skimmer would), `PRINT` (days between lines),
//! `FROM` (a save whose water flow and light are reused, to skip that slow part: make one with
//! `0 start.reef`).
use reef_core::{
    flow::FlowSolveOptions,
    light::LightSolveOptions,
    percolation::solve_jaubert_darcy_flow,
    snapshot::{load_checkpoint, save_checkpoint},
    ReefWorld, TankConfig,
};
use reef_kernels::chem::*;

fn env(name: &str) -> Option<f32> {
    std::env::var(name).ok().map(|v| v.parse().expect("number"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let days: f32 = args.get(1).map_or(60.0, |d| d.parse().expect("days"));
    let mut cfg = TankConfig::default();
    if let Some(g) = env("GRAIN") {
        cfg.bed.grain_diameter_mm = g;
    }
    if let Some(k) = env("CLOG") {
        cfg.bed.live_permeability_fraction = k;
    }
    if let Some(f) = env("FEED") {
        cfg.feeding.daily_feed_grams = f;
    }
    if let Some(q) = env("FLOW") {
        cfg.set_total_flow_lph(q);
    }
    cfg.set_pump_turn_s(env("TURNS"));
    let no3_max = env("NO3_MAX").map(|v| v / 62.004);
    let print = env("PRINT").unwrap_or(10.0);
    let mut w = match std::env::var("FROM") {
        Ok(save) => {
            let mut w = load_checkpoint(save).expect("load");
            w.config = cfg;
            w.darcy = solve_jaubert_darcy_flow(&w.baked, &w.config.bed, &w.flow);
            w.flow
                .couple_bed_exchange(&w.darcy.top_bulk_idx, &w.darcy.q_top);
            w
        }
        Err(_) => ReefWorld::build(
            cfg,
            FlowSolveOptions::default(),
            LightSolveOptions {
                direct_samples: 8,
                bounce_samples: 8,
                volume_samples: 4,
                ..Default::default()
            },
        ),
    };
    if let Some(x) = env("LIVE_C") {
        w.sand_chem
            .aged_organic_c_mol
            .iter_mut()
            .for_each(|c| *c *= x);
    }
    let a = w.sand_chem.dims.dx_horiz.powi(2);
    let exchange: f32 = w.darcy.q_top.iter().map(|q| q.max(0.0)).sum();
    println!(
        "flow {:.1} cm/s mean, pressure on sand {:.3} Pa std, water through the bed {:.0} L/day, k {:.2e} m2, fastest seepage {:.0} mm/day",
        w.flow.mean_speed_ms * 100.0,
        w.flow.bed_pressure_std_pa,
        exchange * 86.4e6,
        w.darcy.k_sand_m2,
        w.darcy.q_top.iter().fold(0.0_f32, |m, q| m.max(q.abs())) / a * 86.4e6,
    );
    println!("  day |  O2    pH   dKH   TAN   NO3  PO4 | plenum O2  pH  | H2S max open (mean)  under rock (mean)  plenum | aged C decay mmol/m2/d | H2S to air umol");
    let mut day = 0.0;
    while day < days {
        let c0 = organic_c(&w);
        let mut t = w.step_days(1.0);
        for _ in 1..print as usize {
            cap(&mut w, no3_max);
            t = w.step_days(1.0);
        }
        day += print;
        let sc = &w.sand_chem;
        let (n, cols) = (sc.dims.len(), sc.dims.columns());
        let stats = |rock: bool| {
            let (mut max, mut sum, mut cnt) = (0.0_f32, 0.0, 0.0_f32);
            for i in cols..n {
                if (w.baked.sand_open_fraction[i % cols] <= 0.05) == rock {
                    let h = sc.conc[SP_H2S * n + i] * 34.08;
                    max = max.max(h);
                    sum += h;
                    cnt += 1.0;
                }
            }
            (max, sum / cnt.max(1.0))
        };
        let (open, rock) = (stats(false), stats(true));
        let plenum = sc.conc[SP_H2S * n..SP_H2S * n + cols].iter().sum::<f32>() / cols as f32;
        println!(
            "{day:5.0} | {:5.2} {:5.2} {:5.2} {:5.3} {:5.2} {:4.2} | {:5.2} {:5.2} | {:7.3} ({:.3}) {:7.3} ({:.3}) {:7.3} | {:.1} | {:.3}",
            t.chem.o2_mg_l, t.chem.ph, t.chem.ta_dkh, t.chem.tan_mg_l, t.chem.no3_mg_l, t.chem.po4_mg_l,
            t.chem.plenum_o2_mg_l, t.chem.plenum_ph,
            open.0, open.1, rock.0, rock.1, plenum * 34.08,
            (c0 - organic_c(&w)) / print / (a * cols as f32) * 1000.0,
            w.bulk_chem.cumulative_h2s_to_air_mol * 1e6,
        );
    }
    if let Some(out) = args.get(2) {
        save_checkpoint(&w, out).expect("save");
    }
}

fn organic_c(w: &ReefWorld) -> f32 {
    w.sand_chem.aged_organic_c_mol.iter().sum()
}

fn cap(w: &mut ReefWorld, no3_max: Option<f32>) {
    let Some(max) = no3_max else { return };
    let nb = w.baked.bulk_dims.len();
    let water = &mut w.bulk_chem.conc[SP_NO3 * nb..(SP_NO3 + 1) * nb];
    water.iter_mut().for_each(|c| *c = c.min(max));
}
