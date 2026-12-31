//! What `reef-cli run` prints about the tank.

use reef_core::coral::StonySpecies;
use reef_core::mat_coral::{Form, MatSpecies};
use reef_core::{ReefWorld, WorldTelemetry};

const PERCENT: f32 = 100.0;
const MMOL_PER_MOL: f64 = 1000.0;

/// The tank as built, which took so many seconds.
pub fn start(world: &ReefWorld, took_s: f32) {
    println!(
        "  Baked in {:.2}s: {} rock pieces, {} patches, open sand = {:.1}%",
        took_s,
        world.baked.field.pieces.len(),
        world.baked.patches.len(),
        world.baked.total_open_sand_fraction * PERCENT
    );
    println!(
        "  Flow (LBM+Darcy): water mean={:.3} m/s, max={:.3} m/s, bed_P_std={:.3} Pa, Darcy mean={:.2e} m/s",
        world.flow.mean_speed_ms,
        world.flow.max_speed_ms,
        world.flow.bed_pressure_std_pa,
        world.darcy.mean_vp_ms
    );
    println!(
        "  Light (5-band MC PAR): mean rock={:.1}, mean sand={:.1} umol/m^2/s",
        world.light.mean_rock_par, world.light.mean_sand_par
    );
}

/// The tank at the end of a run of so many days.
pub fn end(world: &ReefWorld, w: &WorldTelemetry, days: f32) {
    water(world, w, days);
    ecology(w);
    plants(w);
    soft_corals(w);
    stony_corals(w);
    animals(w);
}

/// Water, plenum and coralline.
fn water(world: &ReefWorld, w: &WorldTelemetry, days: f32) {
    println!(
        "  Day {:.1}: T={:.2} C | O2={:.2} mg/L | pH={:.2} | Alk={:.2} dKH | Ca={:.0} mg/L | TAN={:.3} | NO2={:.3} | NO3={:.2} mg/L",
        days,
        w.thermal.mean_water_temp_c,
        w.chem.o2_mg_l,
        w.chem.ph,
        w.chem.ta_dkh,
        w.chem.ca_mg_l,
        w.chem.tan_mg_l,
        w.chem.no2_mg_l,
        w.chem.no3_mg_l,
    );
    println!(
        "  Plenum: O2={:.2} mg/L | pH={:.2} | Max Sand H2S={:.3} mg/L | Arag dissolved={:.3} mmol",
        w.chem.plenum_o2_mg_l,
        w.chem.plenum_ph,
        w.chem.sand_max_h2s_mg_l,
        world.sand_chem.cumulative_arag_dissolved_mol * MMOL_PER_MOL,
    );
    println!(
        "  CCA Cover: Rock={:.1}% (Pink {:.1}%, Purple {:.1}%, Burgundy {:.1}%) | Back Glass={:.1}% | Health={:.0}%",
        w.cca.rock_total_cover_pct,
        w.cca.rock_pink_pct,
        w.cca.rock_purple_pct,
        w.cca.rock_burgundy_pct,
        w.cca.back_glass_cover_pct,
        w.cca.mean_health * PERCENT,
    );
}

/// Algae, small life, snails and the surface of the sand.
fn ecology(w: &WorldTelemetry) {
    println!(
        "  Phase 3 Ecology: Feed={:.2} g/d | Detritus={:.2} g/m2 | Si={:.1} uM | Diatom={:.1}% Turf={:.1}% Hair={:.1} g/m2 Cyano={:.1}% | Pods={:.2} Infauna={:.2} (Db={:.2}e-9)",
        w.ecology.daily_feed_grams,
        w.ecology.mean_detritus_g_m2,
        w.ecology.silicate_umol_l,
        w.ecology.diatom_cover_pct,
        w.ecology.turf_cover_pct,
        w.ecology.hair_algae_g_m2,
        w.ecology.cyano_cover_pct,
        w.ecology.mean_pods_density,
        w.ecology.mean_infauna_density,
        w.ecology.mean_bioturbation_e9,
    );
    for (k, species) in reef_core::SnailSpecies::ALL.into_iter().enumerate() {
        if w.ecology.snail_condition[k] > 0.0 || w.ecology.snails_died[k] > 0 {
            println!(
                "  {}: {} | condition {:.2} | {} born, {} died",
                species.traits().name,
                w.ecology.snails_alive[k],
                w.ecology.snail_condition[k],
                w.ecology.snails_born[k],
                w.ecology.snails_died[k],
            );
        }
    }
    println!(
        "  Sand surface: change {:.2} mm rms (max {:.1} mm) | fines {:.1}% top, {:.1}% below | steepest {:.0} deg | peak bed shear {:.3} Pa",
        w.sand.change_rms_mm,
        w.sand.change_max_mm,
        w.sand.surface_fines_pct,
        w.sand.substrate_fines_pct,
        w.sand.max_slope_deg,
        w.sand.max_bed_shear_pa,
    );
}

/// The seaweeds and the urchins that eat them.
fn plants(w: &WorldTelemetry) {
    if w.macroalga.branches > 0 {
        println!(
            "  Sargassum: {} plants | {:.1} cm | {:.2} g dry | {} branches | {:+.1} %/day | N={:.2}% P={:.3}% of dry mass",
            w.macroalga.plants,
            w.macroalga.length_cm,
            w.macroalga.dry_g,
            w.macroalga.branches,
            w.macroalga.growth_pct_day,
            w.macroalga.n_pct,
            w.macroalga.p_pct,
        );
    }
    for (q, species) in w.seaweeds.iter().zip(reef_core::SeaweedSpecies::ALL) {
        if q.tufts + q.spawned as usize > 0 {
            let lime = match q.lime_g {
                g if g > 0.0 => format!(" and {g:.1} g lime"),
                _ => String::new(),
            };
            println!(
                "  {}: {} plants, {} tufts | {:.1} cm | {:.2} g dry{lime} | {:+.1} %/day | N={:.2}% P={:.3}% of dry mass | {} spawned",
                species.traits().name, q.plants, q.tufts, q.height_cm, q.dry_g,
                q.growth_pct_day, q.n_pct, q.p_pct, q.spawned,
            );
        }
    }
    for (u, species) in w.urchins.iter().zip(reef_core::UrchinSpecies::ALL) {
        if u.alive > 0 {
            println!(
                "  {}s: {} | largest {:.1} mm | condition {:.2} | {:.2} g seaweed eaten by all",
                species.traits().name,
                u.alive,
                u.diameter_mm,
                u.condition,
                u.browsed_g,
            );
        }
    }
}

/// Corals that grow as mats, as stalks or as single discs.
fn soft_corals(w: &WorldTelemetry) {
    let [xenia, briareum, zoanthus, rest @ ..] = &w.mat_corals;
    if xenia.heads > 0 {
        println!(
            "  Xenia: {} heads, {:.0} polyps over {:.0} cm2 | {:.0} beats/min | condition {:.2}, symbionts {:.2}",
            xenia.heads,
            xenia.polyps,
            xenia.cover_cm2,
            xenia.beats,
            xenia.condition,
            xenia.symbionts,
        );
    }
    if briareum.heads > 0 {
        println!(
            "  Briareum: {} pads, {:.0} polyps over {:.0} cm2 | {:.1} g of lime | condition {:.2}, symbionts {:.2}",
            briareum.heads,
            briareum.polyps,
            briareum.cover_cm2,
            briareum.lime_g,
            briareum.condition,
            briareum.symbionts,
        );
    }
    if zoanthus.heads > 0 {
        println!(
            "  Zoanthus: {} polyps over {:.0} cm2 | condition {:.2}, symbionts {:.2}",
            zoanthus.heads, zoanthus.cover_cm2, zoanthus.condition, zoanthus.symbionts,
        );
    }
    let named = MatSpecies::ALL.len() - rest.len();
    for (species, q) in MatSpecies::ALL[named..].iter().zip(rest) {
        if q.heads == 0 {
            continue;
        }
        if let Form::Leather(_) = species.traits().form {
            println!(
                "  {}: {} colonies, {:.1} cm wide on average | {:.1} g of lime | condition {:.2}, symbionts {:.2}",
                species.traits().name,
                q.heads,
                q.mean_width_cm(),
                q.lime_g,
                q.condition,
                q.symbionts,
            );
        } else {
            println!(
                "  {}: {} mushrooms, {:.0} cm2 of discs over {:.0} cm2 | condition {:.2}, symbionts {:.2}",
                species.traits().name,
                q.heads,
                q.polyps,
                q.cover_cm2,
                q.condition,
                q.symbionts,
            );
        }
    }
}

fn stony_corals(w: &WorldTelemetry) {
    for (species, c) in StonySpecies::ALL.iter().zip(&w.corals) {
        let name = species.traits().name;
        if c.alive == 0 {
            continue;
        }
        println!(
            "  {name}: {} | tallest {:.1} cm, widest {:.1} cm, {} branches | {:.0} cm2 alive, {:.0}% bare, {:.1} g of skeleton, {:.2} mg/cm2/day | condition {:.2}, symbionts {:.2}",
            c.alive,
            c.height_cm,
            c.width_cm,
            c.branches,
            c.area_cm2,
            PERCENT * c.bare,
            c.skeleton_g,
            c.calcification,
            c.condition,
            c.symbionts,
        );
    }
}

/// Sea cucumbers, sand stars, fishes and shrimps.
fn animals(w: &WorldTelemetry) {
    if w.cucumbers.alive > 0 {
        println!(
            "  Sea cucumbers: {} | largest {:.1} cm, {:.1} g | condition {:.2} | {:.2} kg of sand eaten, {:.2} g dissolved",
            w.cucumbers.alive,
            w.cucumbers.length_cm,
            w.cucumbers.fresh_g,
            w.cucumbers.condition,
            w.cucumbers.sand_kg,
            w.cucumbers.dissolved_g,
        );
    }
    let q = &w.sand_stars;
    if q.alive + q.starved as usize > 0 {
        println!(
            "  Sand stars: {} | largest arm {:.1} mm | condition {:.2} | {:.2} g of worms eaten | {} starved",
            q.alive, q.arm_mm, q.condition, q.worms_g, q.starved,
        );
    }
    for (q, species) in w.fishes.iter().zip(reef_core::FishSpecies::ALL) {
        if q.alive + q.died() as usize > 0 {
            println!(
                "  {}: {} | largest {:.1} mm, {:.2} g | condition {:.2} | {:.2} g eaten, cleaned {} times, {} starved, {} suffocated, {} breathing hard, {} gasping",
                species.traits().name, q.alive, q.length_mm, q.fresh_g, q.condition,
                q.eaten_g, q.cleanings, q.starved, q.suffocated, q.labouring, q.gasping,
            );
        }
    }
    for (q, species) in w.settled.iter().zip(reef_core::SettledSpecies::ALL) {
        if q.alive + q.died as usize > 0 {
            let t = species.traits();
            let algae = t
                .algae
                .map_or(String::new(), |_| format!(", algae {:.2}", q.symbionts));
            let splits = t
                .splits_m
                .map_or(String::new(), |_| format!("{} splits, ", q.splits));
            println!(
                "  {}: {} | largest {:.1} cm | condition {:.2}{algae} | {splits}{} died",
                t.name, q.alive, q.size_cm, q.condition, q.died,
            );
        }
    }
    for (q, species) in w.shrimps.iter().zip(reef_core::ShrimpSpecies::ALL) {
        if q.alive + (q.starved + q.killed) as usize > 0 {
            println!(
                "  {}: {} | largest {:.1} mm | condition {:.2} | {} with eggs, {} larvae hatched, {} molts, {} snails eaten | {} starved, {} killed",
                species.traits().name, q.alive, q.length_mm, q.condition, q.with_eggs,
                q.larvae, q.molts, q.snails_eaten, q.starved, q.killed,
            );
        }
    }
}
