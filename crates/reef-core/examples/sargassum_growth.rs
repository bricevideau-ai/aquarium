//! Growth of the *Sargassum* and what it does to the water, printed every `PRINT` days (10).
//! `cargo run --release -p reef-core --example sargassum_growth -- <days> [start.reef] [out.reef]`
//! Starts from a new tank, or from a save (a young plant is put in if it holds none).
//! Settings: `FEED` (g/day), `BARE=1` (no plant, for comparison),
//! `START_G` (dry mass of the plant put in), `URCHINS` (collector urchins put in at the start,
//! `URCHIN_CM` across, 2 by default).
use reef_core::{
    flow::FlowSolveOptions,
    light::LightSolveOptions,
    snapshot::{load_checkpoint, save_checkpoint},
    ReefWorld, TankConfig,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let days: f32 = args.get(1).map_or(90.0, |d| d.parse().expect("days"));
    let env = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|v| v.parse::<f32>().expect("number"))
    };
    let mut w = match args.get(2).filter(|p| !p.is_empty()) {
        Some(p) => load_checkpoint(p).expect("load"),
        None => ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        ),
    };
    if let Some(g) = env("START_G") {
        w.config.macroalga.start_dry_g = g;
    }
    w.set_sargassum(env("BARE").is_none());
    if let Some(cm) = env("URCHIN_CM") {
        w.config.cleanup_crew.urchin_diameter_m = cm * 0.01;
    }
    if let Some(n) = env("URCHINS") {
        w.set_urchins(n as usize);
    }
    if let Some(f) = env("FEED") {
        w.set_daily_feed_grams(f);
    }
    let print = env("PRINT").unwrap_or(10.0);
    for p in &w.macroalga.plants {
        println!("holdfast at {:.3?}, rock normal {:.2?}", p.anchor, p.normal);
    }
    println!("  day | dry g  cm  branches  N%    P%   %/day | DOC  litter mmol C | shade | NO3   PO4   TAN   dKH   pH (8h)  O2 (8h) | turf%  CCA%  cyano% | plenum O2  sand H2S | glass CCA%  Ca | plants new lost | urchins mm  cond  browsed g  dead");
    let mut day = 0.0;
    while day < days {
        let t = w.step_days(print);
        day += print;
        let (m, c) = (t.macroalga, &t.chem);
        let nb = w.baked.bulk_dims.len();
        let doc = &w.bulk_chem.conc[reef_kernels::chem::SP_DOC * nb..][..nb];
        let shade = w
            .macroalga
            .canopy_light
            .iter()
            .fold(1.0_f32, |a, b| a.min(*b));
        println!(
            "{day:5.0} | {:5.2} {:4.1} {:5}   {:4.2}  {:5.3}  {:5.2} | {:.3} {:6.2} | {:.2} | {:5.2} {:5.3} {:5.3} {:5.2} {:5.2} {:5.2} | {:5.2} {:5.2} {:5.2} | {:5.2} {:6.3} | {:5.2} {:5.1} | {} {} {} | {} {:4.1} {:.2} {:6.2} {}",
            m.dry_g, m.length_cm, m.branches, m.n_pct, m.p_pct, m.growth_pct_day,
            {
                let mut v = doc.to_vec();
                v.retain(|c| *c > 0.0);
                v.sort_by(f32::total_cmp);
                v[v.len() / 2]
            },
            w.macroalga.litter.c * 1e3,
            shade,
            c.no3_mg_l, c.po4_mg_l, c.tan_mg_l, c.ta_dkh, c.ph, c.o2_mg_l,
            t.ecology.turf_cover_pct, t.cca.rock_total_cover_pct, t.ecology.cyano_cover_pct,
            c.plenum_o2_mg_l, c.sand_max_h2s_mg_l,
            t.cca.back_glass_cover_pct, c.ca_mg_l,
            m.plants, w.macroalga.settled, w.macroalga.died,
            t.urchins.alive, t.urchins.diameter_mm, t.urchins.condition, t.urchins.browsed_g, w.urchins.starved,
        );
    }
    println!(
        "missing uptake per species (mol): {:?}",
        w.bulk_chem.exchange_defect_mol
    );
    if let Some(out) = args.get(3) {
        save_checkpoint(&w, out).expect("save");
    }
}
