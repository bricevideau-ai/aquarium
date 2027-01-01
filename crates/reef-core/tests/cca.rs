//! Coralline crusts account for their carbon, and scraping the glass loses no food.

mod common;

use common::flowing_world_of;
use reef_core::config::TankConfig;
use reef_core::world::ReefWorld;
use reef_core::{CCA_PURPLE, N_CCA_MORPHS};
use reef_kernels::chem::{N_SPECIES, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_TA};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_TURF};
use reef_kernels::PatchMaterial;

/// Tissue carbon (`mol/m^2`) and lime of a full film, as in `cca`.
const TISSUE_C: f64 = 0.152;
const FILM_CACO3: f64 = 0.38;

fn crusted_world() -> ReefWorld {
    let mut w = flowing_world_of(TankConfig::default());
    for i in 0..w.baked.patches.len() {
        if w.baked.patches.material[i] == PatchMaterial::GlassBack as u8 {
            w.cca.cover[CCA_PURPLE * w.cca.n_patches + i] = 0.4;
            w.cca.total_cover[i] = 0.4;
        }
    }
    w
}

/// Living carbon (`mol`): tissue and sugars.
fn held(w: &ReefWorld) -> f64 {
    let n = w.cca.n_patches;
    (0..n)
        .map(|i| {
            let cover: f32 = (0..N_CCA_MORPHS).map(|m| w.cca.cover[m * n + i]).sum();
            cover as f64 * w.baked.patches.area_m2[i] as f64 * TISSUE_C
                + w.cca.reserve_mol[i] as f64
        })
        .sum()
}

#[test]
fn carbon_taken_from_the_water_is_in_the_crust_or_leaked() {
    let mut w = crusted_world();
    let n_bulk = w.bulk_chem.bulk_dims.len();
    let clean = vec![0.0_f32; w.cca.n_patches];
    let (start, lime) = (held(&w), w.cca.cumulative_calcification_mol);
    let mut flux = vec![0.0_f32; N_SPECIES * n_bulk];
    for h in 0..48 {
        w.cca.step(
            &w.baked,
            &w.flow,
            &w.light,
            &w.config.light,
            &w.bulk_chem,
            &w.thermal.temp_c,
            &clean,
            w.config.glass_algae_policy,
            h as f32 % 24.0,
            3600.0,
            &mut flux,
        );
    }
    let sum = |sp: usize| -> f64 {
        flux[sp * n_bulk..][..n_bulk]
            .iter()
            .map(|f| *f as f64)
            .sum()
    };
    let gained = held(&w) - start;
    let lime = w.cca.cumulative_calcification_mol - lime;
    assert!(gained > 0.0 && lime > 0.0 && sum(SP_DOC) > 0.0);
    // One oxygen comes free for every carbon the crust keeps or leaks
    let kept = gained + sum(SP_DOC);
    assert!(
        (sum(SP_O2) - kept).abs() < 0.01 * kept,
        "{} {kept}",
        sum(SP_O2)
    );
    let taken = -sum(SP_DIC);
    assert!((taken - kept - lime).abs() < 0.01 * taken);
}

#[test]
fn algae_wiped_off_the_glass_drift_in_the_water() {
    use reef_kernels::ecology::{ALGAE_DIATOM, ALGAE_TURF};
    let mut w = crusted_world();
    let n = w.ecology.n_patches;
    let front =
        |w: &ReefWorld, i: usize| w.baked.patches.material[i] == PatchMaterial::GlassFront as u8;
    let on_front = |w: &ReefWorld| -> f32 {
        (0..n)
            .filter(|&i| front(w, i))
            .map(|i| w.ecology.algae_cover[ALGAE_DIATOM * n + i])
            .sum()
    };
    w.config.wipe_glass_days = 3.0;
    for i in 0..n {
        if front(&w, i) {
            w.ecology.algae_cover[ALGAE_DIATOM * n + i] = 0.5;
            w.ecology.algae_cover[ALGAE_TURF * n + i] = 0.1;
        }
    }
    // They stay on a pane that is only wiped now and then
    w.step_seconds(3600.0);
    assert!(on_front(&w) > 0.0);
    let crust: f32 = w.cca.total_cover.iter().sum();
    let on_ground: f32 = w.ecology.detritus_g_m2.iter().sum();
    let drifting = w.ecology.drifting_waste_g;
    // Back to a spotless pane
    w.set_wipe_glass_days(0.0);
    assert_eq!(on_front(&w), 0.0);
    assert!(w.ecology.drifting_waste_g > drifting + 0.1);
    // Only specks of young crust sink
    let sunk = w.ecology.detritus_g_m2.iter().sum::<f32>() - on_ground;
    assert!((0.0..0.1).contains(&sunk), "{sunk}");
    // The back pane is not one of those kept clean
    let left = w.cca.total_cover.iter().sum::<f32>();
    assert!(left > 0.99 * crust, "{left} {crust}");
}

#[test]
fn scraping_leaves_the_glass_bare_and_the_food_in_the_tank() {
    let mut w = crusted_world();
    let area: f64 = (0..w.cca.n_patches)
        .filter(|&i| w.baked.patches.material[i] == PatchMaterial::GlassBack as u8)
        .map(|i| w.baked.patches.area_m2[i] as f64)
        .sum();
    let waste_c = |w: &ReefWorld| {
        let on_ground: f64 = (0..w.cca.n_patches)
            .map(|i| (w.ecology.detritus_g_m2[i] * w.baked.patches.area_m2[i]) as f64)
            .sum();
        on_ground * w.ecology.detritus_params.mol_c_per_g as f64 + w.macroalga.litter.c
    };
    let before = waste_c(&w);
    let lime = w.scrape_back_glass();
    assert!((lime - 0.4 * area * FILM_CACO3).abs() < 1e-3 * lime);
    let fallen = waste_c(&w) - before;
    let tissue = 0.4 * area * TISSUE_C;
    assert!((fallen - tissue).abs() < 0.02 * tissue, "{fallen} {tissue}");
    assert_eq!(w.cca.telemetry(&w.baked).back_glass_cover_pct, 0.0);
}

/// Turf and mats on the rock after a day, from this cover of mats, under this much living crust.
fn after_a_day(mut w: ReefWorld, mats: f32, crust: f32) -> [f64; 2] {
    let n = w.baked.patches.len();
    w.ecology.algae_cover.fill(0.0);
    w.ecology.hair_g_m2.fill(0.0);
    w.ecology.snails.clear();
    w.ecology.algae_cover[ALGAE_CYANO * n..(ALGAE_CYANO + 1) * n].fill(mats);
    w.cca.total_cover.fill(crust);
    let mut flux = vec![0.0_f32; N_SPECIES * w.bulk_chem.bulk_dims.len()];
    for h in 0..24 {
        w.ecology.step(
            &w.baked,
            &w.config.bed,
            &w.flow,
            &w.light,
            &w.config.light,
            w.config.feeding,
            w.config.grown_glass(),
            &w.bulk_chem,
            &mut w.sand_chem,
            &w.cca,
            &w.thermal.temp_c,
            h as f32,
            h as f64 / 24.0,
            3600.0,
            &mut flux,
        );
    }
    [ALGAE_TURF, ALGAE_CYANO].map(|a| {
        (0..n)
            .filter(|&i| w.baked.patches.material[i] == PatchMaterial::LiveRock as u8)
            .map(|i| (w.ecology.algae_cover[a * n + i] * w.baked.patches.area_m2[i]) as f64)
            .sum()
    })
}

#[test]
fn living_crust_keeps_spores_off_and_slows_what_is_there() {
    let w = crusted_world();
    let [turf, mats] = after_a_day(w.clone(), 0.0, 0.0);
    assert!(turf > 0.0 && mats > 0.0, "spores settle on bare rock");
    assert_eq!(after_a_day(w.clone(), 0.0, 1.0), [0.0, 0.0]);

    // Mats lose as much with crust as without, so growth is what differs: 35.5% of it, not more
    let bare = after_a_day(w.clone(), 0.10, 0.0)[1];
    let half = after_a_day(w.clone(), 0.10, 0.5)[1];
    let full = after_a_day(w, 0.10, 1.0)[1];
    assert!(bare > half && half > full);
    let steps = (bare - half) / (half - full);
    assert!(
        (steps - 1.0).abs() < 0.05,
        "crust slows in proportion: {steps}"
    );
}

/// Chisholm 2000: living crusts lay down 0.8 to 9.1 g of lime per square metre and day, as long as they live.
#[test]
fn mature_crust_goes_on_laying_lime_by_day() {
    let mut w = flowing_world_of(TankConfig::default());
    let n = w.cca.n_patches;
    for i in 0..n {
        if w.baked.patches.material[i] == PatchMaterial::LiveRock as u8 {
            (0..N_CCA_MORPHS).for_each(|m| w.cca.cover[m * n + i] = 0.0);
            w.cca.cover[CCA_PURPLE * n + i] = 1.0;
        }
    }
    let rock: f64 = (0..n)
        .filter(|&i| w.baked.patches.material[i] == PatchMaterial::LiveRock as u8)
        .map(|i| w.baked.patches.area_m2[i] as f64)
        .sum();
    let n_bulk = w.bulk_chem.bulk_dims.len();
    let clean = vec![0.0_f32; n];
    let mut live = |hours: std::ops::Range<usize>| {
        let mut flux = vec![0.0_f32; N_SPECIES * n_bulk];
        let before = w.cca.cumulative_calcification_mol;
        for h in hours {
            w.cca.step(
                &w.baked,
                &w.flow,
                &w.light,
                &w.config.light,
                &w.bulk_chem,
                &w.thermal.temp_c,
                &clean,
                w.config.glass_algae_policy,
                h as f32,
                3600.0,
                &mut flux,
            );
        }
        let of = |sp: usize| -> f64 {
            let all = &flux[sp * n_bulk..][..n_bulk];
            all.iter().map(|f| *f as f64).sum()
        };
        let lime = w.cca.cumulative_calcification_mol - before;
        (lime, of(SP_TA), of(SP_NO3))
    };
    let (lime, ta, no3) = live(0..24);
    let grams = lime * 100.09 / rock;
    println!("{grams} g/m2/day on {rock} m2");
    assert!((0.8..9.1).contains(&grams), "{grams} g/m2/day");
    // Two of alkalinity for each, and hardly any nitrate, which only new crust needs
    assert!((-ta / lime - 2.0).abs() < 0.01, "{}", ta / lime);
    assert!(-no3 < 0.004 * lime, "{no3} {lime}");
    let (by_night, ..) = live(0..4);
    assert!(by_night < 0.01 * lime, "{by_night} {lime}");
}
