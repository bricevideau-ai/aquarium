//! The numbers of the tank as text for the panel.

use godot::prelude::*;

use reef_core::coral::StonySpecies;
use reef_core::mat_coral::{Form, MatSpecies};
use reef_core::{
    FishSpecies, ReefWorld, SeaweedSpecies, SettledSpecies, ShrimpSpecies, SnailSpecies,
    UrchinSpecies,
};
pub(crate) fn format_telemetry(wt: &reef_core::WorldTelemetry) -> GString {
    let t = &wt.thermal;
    let c = &wt.chem;
    let a = &wt.cca;
    let e = &wt.ecology;
    let m = &wt.macroalga;
    let plant = if m.branches > 0 {
        format!(
            "\nSargassum: {} plant{}, {:.1} cm, {:.2} g dry, {} branches, {:+.1} %/day | N {:.1}% P {:.2}% of dry mass",
            m.plants,
            if m.plants == 1 { "" } else { "s" },
            m.length_cm, m.dry_g, m.branches, m.growth_pct_day, m.n_pct, m.p_pct,
        )
    } else {
        String::new()
    };
    let seaweeds: String = (wt.seaweeds.iter().zip(SeaweedSpecies::ALL))
        .filter(|(q, _)| q.tufts + q.spawned as usize > 0)
        .map(|(q, species)| {
            let spawned = match q.spawned {
                0 => String::new(),
                n => format!(" | {n} spawned and died"),
            };
            format!(
                "\n{}: {} tufts, {:.1} cm, {:.2} g dry, {:+.1} %/day | N {:.1}% P {:.2}%{spawned}",
                species.traits().name,
                q.tufts,
                q.height_cm,
                q.dry_g,
                q.growth_pct_day,
                q.n_pct,
                q.p_pct,
            )
        })
        .collect();
    let plant = plant + &seaweeds;
    let urchins: String = (wt.urchins.iter().zip(UrchinSpecies::ALL))
        .filter(|(u, _)| u.alive > 0)
        .map(|(u, species)| {
            format!(
                "\n{}s: {}, largest {:.0} mm, condition {:.0}% | {:.2} g seaweed eaten by all",
                species.traits().name,
                u.alive,
                u.diameter_mm,
                u.condition * 100.0,
                u.browsed_g,
            )
        })
        .collect();
    let mut corals = String::new();
    for (species, q) in StonySpecies::ALL.iter().zip(&wt.corals) {
        if q.alive == 0 {
            continue;
        }
        corals += &format!(
            "\n{}: {}, up to {:.1} cm high and {:.1} cm wide, {:.0} g of skeleton, {:.0}% bare | {:.2} mg CaCO3/cm2/day | condition {:.0}%, symbionts {:.0}%",
            species.traits().name,
            q.alive,
            q.height_cm,
            q.width_cm,
            q.skeleton_g,
            q.bare * 100.0,
            q.calcification,
            q.condition * 100.0,
            q.symbionts * 100.0,
        );
    }
    let [xenia, briareum, zoanthus, ..] = &wt.mat_corals;
    let q = xenia;
    let xenia = if q.heads > 0 {
        format!(
            "\nXenia: {} heads, {:.0} polyps over {:.0} cm2 | {:.0} beats/min | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.polyps,
            q.cover_cm2,
            q.beats,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let q = briareum;
    let briareum = if q.heads > 0 {
        format!(
            "\nBriareum: {} pads, {:.0} polyps over {:.0} cm2 | {:.1} g of lime | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.polyps,
            q.cover_cm2,
            q.lime_g,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let q = zoanthus;
    let zoanthus = if q.heads > 0 {
        format!(
            "\nZoanthus: {} polyps over {:.0} cm2 | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.cover_cm2,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let mut large = String::new();
    for (species, q) in MatSpecies::ALL.iter().zip(&wt.mat_corals).skip(3) {
        if q.heads == 0 {
            continue;
        }
        if let Form::Leather(_) = species.traits().form {
            large += &format!(
                "\n{}: {} colonies, {:.1} cm wide on average | condition {:.0}%, symbionts {:.0}%",
                species.traits().name,
                q.heads,
                q.mean_width_cm(),
                q.condition * 100.0,
                q.symbionts * 100.0,
            );
        } else {
            large += &format!(
                "\n{}: {} mushrooms, {:.0} cm2 of discs | condition {:.0}%, symbionts {:.0}%",
                species.traits().name,
                q.heads,
                q.polyps,
                q.condition * 100.0,
                q.symbionts * 100.0,
            );
        }
    }
    let snails: String = SnailSpecies::ALL
        .into_iter()
        .zip(e.snails_alive)
        .filter(|(s, n)| *n > 0 || e.snails_died[*s as usize] > 0)
        .map(|(s, n)| {
            let k = s as usize;
            let fed = match e.snail_condition[k] {
                _ if n == 0 => "none left",
                c if c < STARVING => "starving",
                c if c < HUNGRY => "hungry",
                _ => "well fed",
            };
            let (born, died) = (e.snails_born[k], e.snails_died[k]);
            format!(
                "\n  {}: {n}, {fed} | born {born}, died {died}",
                s.traits().name
            )
        })
        .collect();
    let q = &wt.cucumbers;
    let cucumbers = if q.alive > 0 {
        format!(
            "\nSea cucumbers: {}, largest {:.1} cm, {:.0} g ({:.0}% of its best) | {:.2} kg of sand eaten",
            q.alive,
            q.length_cm,
            q.fresh_g,
            q.condition * 100.0,
            q.sand_kg,
        )
    } else {
        String::new()
    };
    let q = &wt.sand_stars;
    let sand_stars = if q.alive + q.starved as usize > 0 {
        format!(
            "\nSand stars: {}, arms up to {:.1} cm, {:.0}% of healthy weight | {:.2} g of worms eaten | {} starved",
            q.alive,
            q.arm_mm * 0.1,
            q.condition * 100.0,
            q.worms_g,
            q.starved,
        )
    } else {
        String::new()
    };
    let settled: String = (wt.settled.iter().zip(SettledSpecies::ALL))
        .filter(|(q, _)| q.alive + q.died as usize > 0)
        .map(|(q, s)| {
            let algae = match s.traits().algae {
                Some(_) => format!(", algae {:.0}%", q.symbionts * 100.0),
                None => String::new(),
            };
            let split = match q.splits {
                0 => String::new(),
                n => format!(", split {n} times"),
            };
            format!(
                "\n{}: {}, largest {:.1} cm, condition {:.0}%{algae}{split}, {} dead",
                s.traits().name,
                q.alive,
                q.size_cm,
                q.condition * 100.0,
                q.died,
            )
        })
        .collect();
    let shrimps: String = wt
        .shrimps
        .iter()
        .zip(ShrimpSpecies::ALL)
        .filter(|(q, _)| q.alive + (q.starved + q.killed) as usize > 0)
        .map(|(q, s)| {
            format!(
                "\n{}: {}, largest {:.0} mm, condition {:.0}% | {} with eggs, {} snails eaten, {} dead",
                s.traits().name,
                q.alive,
                q.length_mm,
                q.condition * 100.0,
                q.with_eggs,
                q.snails_eaten,
                q.starved + q.killed,
            )
        })
        .collect();
    let counted = |n: usize, what: &str| match n {
        0 => String::new(),
        n => format!(", {n} {what}"),
    };
    let fishes: String = wt
        .fishes
        .iter()
        .zip(FishSpecies::ALL)
        .filter(|(q, _)| q.alive + q.died() as usize > 0)
        .map(|(q, s)| {
            format!(
                "\n{}: {}, largest {:.0} mm, {:.1} g, condition {:.0}% | {:.2} g eaten, cleaned {} times{}{}{}{}",
                s.traits().name,
                q.alive,
                q.length_mm,
                q.fresh_g,
                q.condition * 100.0,
                q.eaten_g,
                q.cleanings,
                counted(q.starved as usize, "starved"),
                counted(q.suffocated as usize, "suffocated"),
                counted(q.labouring, "breathing hard"),
                counted(q.gasping, "gasping for oxygen"),
            )
        })
        .collect();
    let percent = |shares: [f32; 4]| shares.map(|s| format!("{:.0}", 100.0 * s)).join("/");
    let bacteria = format!(
        "\nBacteria, decomposers/ammonia/nitrite/without oxygen: rock {}%, sand {}% | {}",
        percent(wt.bacteria.rock),
        percent(wt.bacteria.sand),
        if wt.cycled() {
            "cycled"
        } else {
            "still cycling, too early for animals"
        },
    );
    let s = format!(
        "Day {:.1} (Clock {:05.2}h) | T: {:.2} C | O2: {:.2} mg/L | pH: {:.2} | Alk: {:.2} dKH | Ca: {:.0} mg/L\nTAN: {:.3} | NO2: {:.3} | NO3: {:.2} | PO4: {:.3} | Si: {:.1} uM\nPlenum O2: {:.2} mg/L | Plenum pH: {:.2} | Sand H2S: {:.3} | Bioturb: {:.2}e-9{}\nCCA Rock: {:.1}% (Pink {:.1}% | Purple {:.1}% | Burg {:.1}%) | Back Glass: {:.1}%\nFeed: {:.2} g/d | Det: {:.2} g/m2 | Diat: {:.1}% Turf: {:.1}% Hair: {:.1} g/m2 Cyano: {:.1}% | Pods: {:.2} | Snails: {}{}{}{}{}{}{}{}{}{}{}{}{}",
        t.sim_time_s / SECONDS_PER_DAY as f64,
        t.hour_of_day,
        t.mean_water_temp_c,
        c.o2_mg_l,
        c.ph,
        c.ta_dkh,
        c.ca_mg_l,
        c.tan_mg_l,
        c.no2_mg_l,
        c.no3_mg_l,
        c.po4_mg_l,
        e.silicate_umol_l,
        c.plenum_o2_mg_l,
        c.plenum_ph,
        c.sand_max_h2s_mg_l,
        e.mean_bioturbation_e9,
        bacteria,
        a.rock_total_cover_pct,
        a.rock_pink_pct,
        a.rock_purple_pct,
        a.rock_burgundy_pct,
        a.back_glass_cover_pct,
        e.daily_feed_grams,
        e.mean_detritus_g_m2,
        e.diatom_cover_pct,
        e.turf_cover_pct,
        e.hair_algae_g_m2,
        e.cyano_cover_pct,
        e.mean_pods_density,
        snails,
        plant,
        urchins,
        cucumbers,
        sand_stars,
        settled,
        shrimps,
        fishes,
        corals,
        xenia,
        briareum,
        zoanthus,
        large,
    );
    GString::from(&s)
}
use reef_kernels::units::SECONDS_PER_DAY;

/// Mean condition of a kind of snail (1 = well fed) under which the panel calls them starving, or hungry.
const STARVING: f32 = 0.7;
const HUNGRY: f32 = 0.9;

pub(crate) fn format_summary(world: &ReefWorld) -> String {
    let flow_lph = world.config.total_flow_lph();
    format!(
        "Preset: {:?} | Seed: {} | Pumps: {:.0} L/h\nOpen Sand: {:.1}% | Patches: {} | Rock PAR: {:.1} | Sand PAR: {:.1}\nFlow Mean: {:.3} m/s | Max: {:.3} m/s | Bed dP: {:.3} Pa | Darcy: {:.1e} m/s",
        world.config.aquascape.preset,
        world.config.aquascape.seed,
        flow_lph,
        world.baked.total_open_sand_fraction * 100.0,
        world.baked.patches.len(),
        world.light.mean_rock_par,
        world.light.mean_sand_par,
        world.flow.mean_speed_ms,
        world.flow.max_speed_ms,
        world.flow.bed_pressure_std_pa,
        world.darcy.mean_vp_ms,
    )
}
