//! Growth of the *Sargassum* and what it does to the water, printed every `PRINT` days (10).
//! `cargo run --release -p reef-core --example sargassum_growth -- <days> [start.reef] [out.reef]`
//! Starts from a new tank, or from a save (a young plant is put in if it holds none).
//! Settings: `FEED` (g/day), `BARE=1` (no plant, for comparison),
//! `START_G` (dry mass of the plant put in), `URCHINS` (collector urchins put in at the start,
//! `URCHIN_CM` across, 2 by default), `CUCUMBERS` (black sea cucumbers, `CUCUMBER_CM` long, 8 by
//! default), `CORALS` (colonies of *Stylophora*, `CORAL_CM` high, 3.5 by default), `HYSTRIX`, `MONTIPORA`, `CAULASTREA`,
//! `TORCH`, `HAMMER`, `FROGSPAWN`, `GONIOPORA`, `LOBOPHYLLIA`, `STAGHORN`, `TENUIS`, `TABLE` and `HUMILIS` (colonies of those), `XENIA`
//! (fragments of pulsing *Xenia*), `BRIAREUM`, `ZOANTHUS`, `DISCOSOMA`, `RHODACTIS`, `RICORDEA` (of those), `TROCHUS`, `CERITH`, `STOMATELLA`,
//! `COLUMBELLA`, `NASSARIUS` (grown snails), `NORI` (g/day for the snails), `SCRAPE` (the back
//! glass, every so many days),
//! `AMBOINENSIS`, `DEBELIUS`, `WURDEMANNI` (*Lysmata* shrimps), `FIREFISH`.
use reef_core::urchin::UrchinSpecies;
use reef_core::{
    coral::StonySpecies,
    current::speed_at,
    flow::FlowSolveOptions,
    light::LightSolveOptions,
    mat_coral::MatSpecies,
    snapshot::{load_checkpoint, save_checkpoint},
    FishSpecies, ReefWorld, ShrimpSpecies, SnailSpecies, TankConfig,
};

/// Mean of a per-patch field over the sand.
fn on_sand(w: &ReefWorld, field: &[f32]) -> f32 {
    let p = &w.baked.patches;
    let (mut sum, mut area) = (0.0, 0.0);
    for i in (0..p.len()).filter(|&i| p.material[i] == reef_kernels::PatchMaterial::SandTop as u8) {
        sum += field[i] * p.area_m2[i];
        area += p.area_m2[i];
    }
    sum / area
}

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
        w.set_urchins(UrchinSpecies::Tripneustes, n as usize);
    }
    if let Some(cm) = env("CUCUMBER_CM") {
        w.config.cleanup_crew.cucumber_length_m = cm * 0.01;
    }
    if let Some(n) = env("CUCUMBERS") {
        w.set_cucumbers(n as usize);
    }
    if let Some(cm) = env("CORAL_CM") {
        w.config.corals.fragment_m = cm * 0.01;
    }
    if let Some(n) = env("CORALS") {
        w.set_stony_coral(StonySpecies::Stylophora, n as usize);
    }
    if let Some(n) = env("HYSTRIX") {
        w.set_stony_coral(StonySpecies::Seriatopora, n as usize);
    }
    if let Some(n) = env("MONTIPORA") {
        w.set_stony_coral(StonySpecies::Montipora, n as usize);
    }
    for species in &StonySpecies::ALL[3..] {
        if let Some(n) = env(&format!("{species:?}").to_uppercase()) {
            w.set_stony_coral(*species, n as usize);
        }
    }
    if env("ZOANTHUS_MIXED").is_some() {
        w.config.mat_corals.zoanthus_mixed = true;
    }
    if let Some(cm) = env("LEATHER_CM") {
        w.config.mat_corals.leather_m = 0.01 * cm;
    }
    for species in MatSpecies::ALL {
        if let Some(n) = env(&format!("{species:?}").to_uppercase()) {
            w.set_mat_coral(species, n as usize);
        }
    }
    for species in SnailSpecies::ALL {
        if let Some(n) = env(&format!("{species:?}").to_uppercase()) {
            w.set_snails(species, n as usize);
        }
    }
    for species in ShrimpSpecies::ALL {
        if let Some(n) = env(&format!("{species:?}").to_uppercase()) {
            w.set_shrimps(species, n as usize);
        }
    }
    for species in FishSpecies::ALL {
        if let Some(n) = env(&format!("{species:?}").to_uppercase()) {
            w.set_fishes(species, n as usize);
        }
    }
    if let Some(d) = env("SCRAPE") {
        w.config.scrape_back_glass_days = d;
    }
    if let Some(g) = env("NORI") {
        w.set_daily_nori_grams(g);
    }
    if let Some(f) = env("FEED") {
        w.set_daily_feed_grams(f);
    }
    let print = env("PRINT").unwrap_or(10.0);
    for p in &w.macroalga.plants {
        println!("holdfast at {:.3?}, rock normal {:.2?}", p.anchor, p.normal);
    }
    println!("  day | dry g  cm  branches  N%    P%   %/day | DOC  litter mmol C | shade | NO3   PO4   TAN   dKH   pH (8h)  O2 (8h) | turf%  CCA%  cyano% | plenum O2  sand H2S | glass CCA%  Ca | plants new lost | urchins mm  cond  browsed g  dead | cucumbers cm  g  cond  sand kg  dissolved g  dead | sand detritus g/m2 buried g sand diatom% sand cyano% | corals cm wide branches cm2 skeleton g mg/cm2/d cond symbionts eaten g | xenia heads polyps cm2 beats/min cond symbionts divided died DOC mmol | briareum pads polyps cm2 lime g cond symbionts");
    let mut day = 0.0;
    while day < days {
        let t = w.step_days(print);
        day += print;
        let (m, c) = (t.macroalga, &t.chem);
        let [stylophora, others @ ..] = t.corals;
        let [xenia, briareum, zoanthus, ..] = t.mat_corals;
        let nb = w.baked.bulk_dims.len();
        let doc = &w.bulk_chem.conc[reef_kernels::chem::SP_DOC * nb..][..nb];
        let shade = w
            .macroalga
            .canopy_light
            .iter()
            .fold(1.0_f32, |a, b| a.min(*b));
        println!(
            "{day:5.0} | {:5.2} {:4.1} {:5}   {:4.2}  {:5.3}  {:5.2} | {:.3} {:6.2} | {:.2} | {:5.2} {:5.3} {:5.3} {:5.2} {:5.2} {:5.2} | {:5.2} {:5.2} {:5.2} | {:5.2} {:6.3} | {:5.2} {:5.1} | {} {} {} | {} {:4.1} {:.2} {:6.2} {} | {} {:4.1} {:5.1} {:.2} {:6.2} {:5.2} {} | {:.3} {:.2} {:.2} {:.2} | {} {:4.1} {:4.1} {:3} {:5.0} {:5.1} {:.2} {:.2} {:.2} {:.2} | {:3} {:5.0} {:4.0} {:4.1} {:.2} {:.2} {} {} {:.2} | {:3} {:5.0} {:4.0} {:5.1} {:.2} {:.2}",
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
            t.urchins[0].alive, t.urchins[0].diameter_mm, t.urchins[0].condition, t.urchins[0].browsed_g, w.urchins.starved,
            t.cucumbers.alive, t.cucumbers.length_cm, t.cucumbers.fresh_g, t.cucumbers.condition,
            t.cucumbers.sand_kg, t.cucumbers.dissolved_g, w.cucumbers.starved,
            on_sand(&w, &w.ecology.detritus_g_m2),
            w.sand_chem.buried_detritus_g.iter().sum::<f32>(),
            100.0 * on_sand(&w, w.ecology.algae_slice(reef_kernels::ecology::ALGAE_DIATOM)),
            100.0 * on_sand(&w, w.ecology.algae_slice(reef_kernels::ecology::ALGAE_CYANO)),
            stylophora.alive, stylophora.height_cm, stylophora.width_cm, stylophora.branches, stylophora.area_cm2,
            stylophora.skeleton_g, stylophora.calcification, stylophora.condition, stylophora.symbionts, stylophora.eaten_g,
            xenia.heads, xenia.polyps, xenia.cover_cm2, xenia.beats, xenia.condition, xenia.symbionts,
            xenia.divisions, xenia.died, xenia.doc_mmol,
            briareum.heads, briareum.polyps, briareum.cover_cm2, briareum.lime_g, briareum.condition, briareum.symbionts,
        );
        for species in SnailSpecies::ALL {
            let sizes = || {
                let of_kind = w.ecology.snails.iter().filter(|s| s.species == species);
                of_kind.map(|s| s.length_m() * 1000.0)
            };
            let k = species as usize;
            if sizes().count() > 0 || t.ecology.snails_died[k] > 0 {
                println!(
                    "      {}: {} alive, {:.0} to {:.0} mm, condition {:.2}, born {}, died {}",
                    species.traits().name,
                    sizes().count(),
                    sizes().fold(f32::MAX, f32::min),
                    sizes().fold(0.0, f32::max),
                    t.ecology.snail_condition[k],
                    t.ecology.snails_born[k],
                    t.ecology.snails_died[k],
                );
            }
        }
        for (q, species) in t.shrimps.iter().zip(ShrimpSpecies::ALL) {
            if q.alive + (q.starved + q.killed) as usize > 0 {
                println!(
                    "      {}: {} alive, {:.1} mm, condition {:.2}, {} with eggs, {} larvae, {} molts, {} snails eaten, {} starved, {} killed",
                    species.traits().name, q.alive, q.length_mm, q.condition, q.with_eggs,
                    q.larvae, q.molts, q.snails_eaten, q.starved, q.killed,
                );
            }
        }
        let z = &zoanthus;
        if z.heads > 0 {
            println!(
                "      zoanthus: {} polyps, mean size {:.2}, {:.0} cm2, condition {:.2}, symbionts {:.2}",
                z.heads, z.polyps / z.heads as f32, z.cover_cm2, z.condition, z.symbionts,
            );
        }
        for (q, species) in t.mat_corals.iter().zip(&MatSpecies::ALL).skip(3) {
            if q.heads > 0 {
                println!(
                    "      {}: {} heads, {:.0} cm2 of discs or crowns over {:.0} cm2, condition {:.2}, symbionts {:.2}, all mat corals: {} divided, {} died",
                    species.traits().name, q.heads, q.polyps, q.cover_cm2, q.condition, q.symbionts, q.divisions, q.died,
                );
            }
        }
        for (q, species) in t.fishes.iter().zip(FishSpecies::ALL) {
            if q.alive + q.died() as usize > 0 {
                println!(
                    "      {}: {} alive, {:.1} mm, {:.2} g, condition {:.2}, {:.3} g eaten, cleaned {} times, {} starved, {} suffocated",
                    species.traits().name, q.alive, q.length_mm, q.fresh_g, q.condition,
                    q.eaten_g, q.cleanings, q.starved, q.suffocated,
                );
            }
        }
        for (c, species) in others.iter().zip(&StonySpecies::ALL[1..]) {
            if c.height_cm > 0.0 {
                println!(
                    "      {}: {} alive, {:.1} x {:.1} cm, {} branches, {:.0} cm2, {:.1} g, {:.2} mg/cm2/d, condition {:.2}, symbionts {:.2}",
                    species.traits().name, c.alive, c.height_cm, c.width_cm, c.branches, c.area_cm2, c.skeleton_g,
                    c.calcification, c.condition, c.symbionts,
                );
            }
        }
    }
    let speeds = |name: &str, best: [f32; 2], at: Vec<f32>| {
        if !at.is_empty() {
            println!(
                "{name}: current {:.1} cm/s ({:.1} to {:.1}), likes {:.0} to {:.0}",
                at.iter().sum::<f32>() / at.len() as f32 * 100.0,
                at.iter().fold(f32::MAX, |a, b| a.min(*b)) * 100.0,
                at.iter().fold(0.0_f32, |a, b| a.max(*b)) * 100.0,
                best[0] * 100.0,
                best[1] * 100.0,
            );
        }
    };
    for s in StonySpecies::ALL {
        let of_kind = w.corals.colonies.iter().filter(|c| c.species == s);
        let at = of_kind.flat_map(|c| c.nodes());
        let at = at.map(|n| speed_at(&w.flow, n.pos, [0.0, 1.0, 0.0]));
        speeds(s.traits().name, s.traits().current.best, at.collect());
    }
    for s in MatSpecies::ALL {
        let of_kind = w.mat_corals.heads.iter().filter(|h| h.species == s);
        let at = of_kind.map(|h| h.speed(&w.flow));
        speeds(s.traits().name, s.traits().current.best, at.collect());
    }
    println!(
        "missing uptake per species (mol): {:?}",
        w.bulk_chem.exchange_defect_mol
    );
    if let Some(out) = args.get(3) {
        save_checkpoint(&w, out).expect("save");
    }
}
