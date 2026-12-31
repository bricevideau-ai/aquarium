//! The columns of `telemetry.csv`.

use std::fmt::Display;

use reef_core::coral::{CoralTelemetry, StonySpecies};
use reef_core::SnailSpecies::{self, *};
use reef_core::WorldTelemetry;
use reef_kernels::units::SECONDS_PER_DAY;

/// Name and value of each column so far.
#[derive(Default)]
struct Columns(Vec<(String, String)>);

impl Columns {
    fn count(&mut self, name: &str, n: impl Display) {
        self.0.push((name.to_string(), n.to_string()));
    }

    fn number(&mut self, name: &str, digits: usize, value: impl Display) {
        self.0.push((name.to_string(), format!("{value:.digits$}")));
    }
}

/// Name and value of every column of `telemetry.csv`. Append new ones, so that older files still
/// line up.
pub fn columns(w: &WorldTelemetry) -> Vec<(String, String)> {
    let mut out = Columns::default();
    let condition = |s: SnailSpecies| w.ecology.snail_condition[s as usize];
    let alive = |s: SnailSpecies| w.ecology.alive(s);
    let born = |s: SnailSpecies| w.ecology.snails_born[s as usize];
    let died = |s: SnailSpecies| w.ecology.snails_died[s as usize];
    /// The species between the first three and *Acropora*, whose columns were added in between.
    const TUBES: std::ops::Range<usize> = 3..9;
    let [stylophora, hystrix, montipora, more @ ..] = &w.corals;
    let [xenia, briareum, zoanthus, mushrooms @ .., sarcophyton, lobophytum, sinularia, tree_sinularia] =
        &w.mat_corals;
    out.number("sim_day", 3, w.thermal.sim_time_s / SECONDS_PER_DAY as f64);
    out.number("hour_of_day", 2, w.thermal.hour_of_day);
    out.number("temp_c", 2, w.thermal.mean_water_temp_c);
    out.number("o2_mg_l", 3, w.chem.o2_mg_l);
    out.number("ph", 3, w.chem.ph);
    out.number("omega_arag", 3, w.chem.omega_arag);
    out.number("ta_dkh", 2, w.chem.ta_dkh);
    out.number("ca_mg_l", 1, w.chem.ca_mg_l);
    out.number("tan_mg_l", 4, w.chem.tan_mg_l);
    out.number("no2_mg_l", 4, w.chem.no2_mg_l);
    out.number("no3_mg_l", 3, w.chem.no3_mg_l);
    out.number("po4_mg_l", 4, w.chem.po4_mg_l);
    out.number("plenum_o2_mg_l", 3, w.chem.plenum_o2_mg_l);
    out.number("plenum_ph", 3, w.chem.plenum_ph);
    out.number("sand_max_h2s_mg_l", 4, w.chem.sand_max_h2s_mg_l);
    out.number("cca_rock_pct", 2, w.cca.rock_total_cover_pct);
    out.number("cca_pink_pct", 2, w.cca.rock_pink_pct);
    out.number("cca_purple_pct", 2, w.cca.rock_purple_pct);
    out.number("cca_burgundy_pct", 2, w.cca.rock_burgundy_pct);
    out.number("cca_back_glass_pct", 2, w.cca.back_glass_cover_pct);
    out.number("detritus_g_m2", 3, w.ecology.mean_detritus_g_m2);
    out.number("silicate_umol_l", 2, w.ecology.silicate_umol_l);
    out.number("diatom_pct", 2, w.ecology.diatom_cover_pct);
    out.number("turf_pct", 2, w.ecology.turf_cover_pct);
    out.number("cyano_pct", 2, w.ecology.cyano_cover_pct);
    out.number("hair_algae_g_m2", 3, w.ecology.hair_algae_g_m2);
    out.number("pods_density", 3, w.ecology.mean_pods_density);
    out.number("infauna_density", 3, w.ecology.mean_infauna_density);
    out.number("bioturb_e9", 2, w.ecology.mean_bioturbation_e9);
    out.count("trochus_n", alive(Trochus));
    out.count("cerith_n", alive(Cerith));
    out.number("sand_change_rms_mm", 3, w.sand.change_rms_mm);
    out.number("sand_change_max_mm", 2, w.sand.change_max_mm);
    out.number("sand_surface_fines_pct", 2, w.sand.surface_fines_pct);
    out.number("sand_substrate_fines_pct", 2, w.sand.substrate_fines_pct);
    out.number("sand_max_slope_deg", 1, w.sand.max_slope_deg);
    out.number("sargassum_dry_g", 3, w.macroalga.dry_g);
    out.number("sargassum_length_cm", 1, w.macroalga.length_cm);
    out.number("sargassum_n_pct", 2, w.macroalga.n_pct);
    out.number("sargassum_p_pct", 3, w.macroalga.p_pct);
    out.count("sargassum_plants", w.macroalga.plants);
    for (u, name) in w.urchins.iter().zip(["urchin", "long_spined_urchin"]) {
        out.count(&format!("{name}s"), u.alive);
        out.number(&format!("{name}_diameter_mm"), 1, u.diameter_mm);
        out.number(&format!("{name}_condition"), 3, u.condition);
    }
    out.count("cucumbers", w.cucumbers.alive);
    out.number("cucumber_length_cm", 2, w.cucumbers.length_cm);
    out.number("cucumber_condition", 3, w.cucumbers.condition);
    out.number("cucumber_sand_kg", 4, w.cucumbers.sand_kg);
    out.count("sand_stars", w.sand_stars.alive);
    out.number("sand_star_arm_mm", 2, w.sand_stars.arm_mm);
    out.number("sand_star_condition", 3, w.sand_stars.condition);
    out.number("sand_star_worms_g", 4, w.sand_stars.worms_g);
    out.count("corals", stylophora.alive);
    out.number("coral_height_cm", 2, stylophora.height_cm);
    out.number("coral_area_cm2", 1, stylophora.area_cm2);
    out.number("coral_skeleton_g", 2, stylophora.skeleton_g);
    out.number("coral_calcification_mg_cm2_d", 3, stylophora.calcification);
    out.number("coral_condition", 3, stylophora.condition);
    out.number("coral_symbionts", 3, stylophora.symbionts);
    out.count("xenia_heads", xenia.heads);
    out.number("xenia_polyps", 0, xenia.polyps);
    out.number("xenia_cover_cm2", 0, xenia.cover_cm2);
    out.number("xenia_beats_per_min", 1, xenia.beats);
    out.number("xenia_condition", 3, xenia.condition);
    out.count("briareum_pads", briareum.heads);
    out.number("briareum_polyps", 0, briareum.polyps);
    out.number("briareum_cover_cm2", 0, briareum.cover_cm2);
    out.number("briareum_lime_g", 2, briareum.lime_g);
    out.number("briareum_condition", 3, briareum.condition);
    out.count("zoanthus_polyps", zoanthus.heads);
    out.number("zoanthus_cover_cm2", 0, zoanthus.cover_cm2);
    out.number("zoanthus_condition", 3, zoanthus.condition);
    for (q, name) in mushrooms.iter().zip(["discosoma", "rhodactis", "ricordea"]) {
        out.count(&format!("{name}_n"), q.heads);
        out.number(&format!("{name}_disc_cm2"), 1, q.polyps);
        out.number(&format!("{name}_condition"), 3, q.condition);
    }
    out.count("hystrix", hystrix.alive);
    out.number("hystrix_height_cm", 2, hystrix.height_cm);
    out.number("hystrix_area_cm2", 1, hystrix.area_cm2);
    out.number("hystrix_skeleton_g", 2, hystrix.skeleton_g);
    out.number("hystrix_calcification_mg_cm2_d", 3, hystrix.calcification);
    out.number("hystrix_condition", 3, hystrix.condition);
    out.count("montipora", montipora.alive);
    out.number("montipora_width_cm", 2, montipora.width_cm);
    out.number("montipora_area_cm2", 1, montipora.area_cm2);
    out.number("montipora_skeleton_g", 2, montipora.skeleton_g);
    out.number(
        "montipora_calcification_mg_cm2_d",
        3,
        montipora.calcification,
    );
    out.number("montipora_condition", 3, montipora.condition);
    out.count("stomatella_n", alive(Stomatella));
    out.number("trochus_condition", 3, condition(Trochus));
    out.count("trochus_born", born(Trochus));
    out.count("trochus_died", died(Trochus));
    out.number("cerith_condition", 3, condition(Cerith));
    out.count("cerith_born", born(Cerith));
    out.count("cerith_died", died(Cerith));
    out.number("stomatella_condition", 3, condition(Stomatella));
    out.count("stomatella_born", born(Stomatella));
    out.count("stomatella_died", died(Stomatella));
    out.count("columbella_n", alive(Columbella));
    out.number("columbella_condition", 3, condition(Columbella));
    out.count("columbella_born", born(Columbella));
    out.count("columbella_died", died(Columbella));
    out.count("nassarius_n", alive(Nassarius));
    out.number("nassarius_condition", 3, condition(Nassarius));
    out.count("nassarius_died", died(Nassarius));
    out.count("hermit_crab_n", alive(HermitCrab));
    out.number("hermit_crab_condition", 3, condition(HermitCrab));
    out.count("collonista_n", alive(Collonista));
    out.number("collonista_condition", 3, condition(Collonista));
    out.count("collonista_born", born(Collonista));
    out.count("collonista_died", died(Collonista));
    out.count("hermit_crab_died", died(HermitCrab));
    for (name, species) in [
        ("emerald_crab", EmeraldCrab),
        ("brittle_star", BrittleStar),
        ("serpent_star", SerpentStar),
        ("astraea", Astraea),
        ("turbo", Turbo),
        ("star_snail", StarSnail),
    ] {
        out.count(&format!("{name}_n"), alive(species));
        out.number(&format!("{name}_condition"), 3, condition(species));
        out.count(&format!("{name}_died"), died(species));
    }
    let settled = ["anemone", "giant_clam", "feather_duster"];
    for (q, name) in w.settled.iter().zip(settled) {
        out.count(&format!("{name}_n"), q.alive);
        out.number(&format!("{name}_cm"), 2, q.size_cm);
        out.number(&format!("{name}_condition"), 3, q.condition);
    }
    for (q, species) in w.seaweeds.iter().zip(reef_core::SeaweedSpecies::ALL) {
        let key = species.traits().key;
        out.count(&format!("{key}_tufts"), q.tufts);
        out.number(&format!("{key}_dry_g"), 3, q.dry_g);
        out.number(&format!("{key}_n_pct"), 2, q.n_pct);
        out.number(&format!("{key}_p_pct"), 3, q.p_pct);
    }
    for (q, name) in w
        .shrimps
        .iter()
        .zip(["cleaner", "fire", "peppermint", "coral_banded"])
    {
        out.count(&format!("{name}_shrimp_n"), q.alive);
        out.number(&format!("{name}_shrimp_length_mm"), 1, q.length_mm);
        out.number(&format!("{name}_shrimp_condition"), 2, q.condition);
        out.count(&format!("{name}_shrimp_snails_eaten"), q.snails_eaten);
    }
    let names = [
        "firefish",
        "yellow_tang",
        "purple_tang",
        "clownfish",
        "anthias",
        "cardinalfish",
        "six_line_wrasse",
        "blue_tang",
        "foxface",
        "flame_angelfish",
        "royal_gramma",
        "chromis",
        "yellow_wrasse",
        "lawnmower_blenny",
        "watchman_goby",
        "mandarin",
        "pink_spotted_goby",
    ];
    for (q, name) in w.fishes.iter().zip(names) {
        out.count(&format!("{name}_n"), q.alive);
        out.number(&format!("{name}_length_mm"), 1, q.length_mm);
        out.number(&format!("{name}_condition"), 2, q.condition);
        out.number(&format!("{name}_eaten_g"), 3, q.eaten_g);
    }
    let (tubes, acropora) = more.split_at(TUBES.len());
    stony_columns(tubes, &StonySpecies::ALL[TUBES], &mut out);
    for (q, name) in [
        (sarcophyton, "sarcophyton"),
        (lobophytum, "lobophytum"),
        (sinularia, "sinularia"),
        (tree_sinularia, "tree_sinularia"),
    ] {
        out.count(&format!("{name}_n"), q.heads);
        out.number(&format!("{name}_width_cm"), 2, q.mean_width_cm());
        out.number(&format!("{name}_condition"), 3, q.condition);
    }
    stony_columns(acropora, &StonySpecies::ALL[TUBES.end..], &mut out);
    for (place, shares) in [("rock", w.bacteria.rock), ("sand", w.bacteria.sand)] {
        for (guild, share) in ["decomposers", "ammonium", "nitrite", "anaerobes"]
            .iter()
            .zip(shares)
        {
            out.number(&format!("{place}_{guild}_bacteria"), 4, share);
        }
    }
    out.0
}

fn stony_columns(corals: &[CoralTelemetry], species: &[StonySpecies], out: &mut Columns) {
    for (c, species) in corals.iter().zip(species) {
        let name = species.traits().name.to_lowercase().replace(' ', "_");
        out.count(&name, c.alive);
        out.number(&format!("{name}_height_cm"), 2, c.height_cm);
        out.number(&format!("{name}_area_cm2"), 1, c.area_cm2);
        out.number(&format!("{name}_skeleton_g"), 2, c.skeleton_g);
        out.number(
            &format!("{name}_calcification_mg_cm2_d"),
            3,
            c.calcification,
        );
        out.number(&format!("{name}_condition"), 3, c.condition);
    }
}
