//! Changing the lamp's spectrum in a running tank gives the light that a tank built with it has.

use reef_core::{
    lamp_from_text, FlowSolveOptions, LightSolveOptions, PhotoperiodConfig, ReefWorld, TankConfig,
    READY_LAMPS,
};

fn build(flux: Option<[f32; 5]>) -> ReefWorld {
    let mut config = TankConfig::default();
    if let Some(flux) = flux {
        config.light.set_peak_flux(flux);
    }
    let (flow, light) = fast();
    ReefWorld::build(config, flow, light)
}

fn fast() -> (FlowSolveOptions, LightSolveOptions) {
    (
        FlowSolveOptions::steps(300, 80, 30),
        LightSolveOptions::samples(8, 8, 4),
    )
}

fn worst_difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs() / b.abs().max(1.0))
        .fold(0.0, f32::max)
}

#[test]
fn a_new_spectrum_gives_the_light_of_a_tank_built_with_it() {
    let usual = TankConfig::default().light;
    // Warm: hardly any blue, much red, where water takes the most
    let warm = [0.0, 3.0, 8.0, 20.0, 40.0];
    let mut w = build(None);
    let before = w.light.clone();
    let built = build(Some(warm));

    w.set_lamp_spectrum(warm);
    assert!(worst_difference(&w.light.peak_patch_band, &built.light.peak_patch_band) < 1e-3);
    assert!(worst_difference(&w.light.peak_patch_par, &built.light.peak_patch_par) < 1e-3);
    assert!(worst_difference(&w.light.bulk_peak_par, &built.light.bulk_peak_par) < 0.03);
    assert!((w.light.mean_rock_par / built.light.mean_rock_par - 1.0).abs() < 1e-3);
    let heat = w.config.light.radiant_heat_w_at_peak;
    assert!((heat - built.config.light.radiant_heat_w_at_peak).abs() < 1e-3);
    // More photons, but each of red light carries less energy
    let photons = |f: &[f32; 5]| f.iter().sum::<f32>();
    let per_photon = heat / photons(&w.config.light.peak_flux_umol_s);
    assert!(per_photon < 0.9 * usual.radiant_heat_w_at_peak / photons(&usual.peak_flux_umol_s));

    // Back again, also from a band that was turned off
    w.set_lamp_spectrum(usual.peak_flux_umol_s);
    assert!(worst_difference(&w.light.peak_patch_band, &before.peak_patch_band) < 1e-3);
    assert!(worst_difference(&w.light.bulk_peak_par, &before.bulk_peak_par) < 1e-3);
    assert!((w.config.light.radiant_heat_w_at_peak - usual.radiant_heat_w_at_peak).abs() < 1e-3);
}

#[test]
fn the_lamp_stays_when_the_rocks_are_moved() {
    let mut w = build(None);
    // Red light alone
    w.set_lamp_spectrum([0.0, 0.0, 0.0, 0.0, 30.0]);
    let mut rocks = w.config.aquascape.pieces.clone();
    rocks.truncate(rocks.len() / 2);
    let (flow, light) = fast();
    w.rearrange_rocks(rocks, &[], flow, light);
    let n = w.light.n_patches;
    let total: f32 = w.light.peak_patch_par.iter().sum();
    let red: f32 = w.light.peak_patch_band[4 * n..].iter().sum();
    assert!(total > 0.0 && red > 0.99 * total, "{red} of {total}");
}

#[test]
fn the_ready_lamps_differ_only_in_colour() {
    let usual = TankConfig::default().light.peak_flux_umol_s;
    assert_eq!(READY_LAMPS[0].flux_umol_s, usual);
    for lamp in &READY_LAMPS {
        let sum: f32 = lamp.flux_umol_s.iter().sum();
        assert!((sum - 61.0).abs() < 0.11, "{}: {sum}", lamp.name);
        assert_eq!(
            lamp_from_text(lamp.arg),
            Ok((lamp.flux_umol_s, lamp.uv_umol_s))
        );
    }
    assert_eq!(
        lamp_from_text("1, 2,3,4,5"),
        Ok(([1.0, 2.0, 3.0, 4.0, 5.0], 0.0))
    );
    assert_eq!(lamp_from_text("1,2,3,4,5,6").unwrap().1, 6.0);
    for wrong in ["moon", "1,2,3", "1,2,3,4,-5", "1,2,3,4,5,6,7"] {
        assert!(lamp_from_text(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn the_lamp_follows_a_tropical_day() {
    let day = TankConfig::default().light.photoperiod;
    let light = |h: f32| day.intensity_at_hour(h) / PhotoperiodConfig::NOON;
    assert!((light(12.0) - 1.0).abs() < 1e-5);
    // Half of it with the sun 30 degrees up, next to nothing at sunrise and sunset, then moonlight
    assert!((light(8.0) - 0.47).abs() < 0.02, "{}", light(8.0));
    for h in [6.0, 18.0] {
        assert!((0.005..0.01).contains(&light(h)), "{}", light(h));
    }
    assert!((day.intensity_at_hour(18.5) - day.moonlight_frac).abs() < 1e-4);
    // In all as much as ten hours of even light
    assert!((day.mean_intensity(0.0, 24.0) * 24.0 - 10.0).abs() < 0.1);
    for m in 0..6 * 60 {
        let h = m as f32 / 60.0;
        assert!(light(h) <= light(h + 1.0 / 60.0) + 1e-6, "{h}");
        assert!((light(12.0 - h) - light(12.0 + h)).abs() < 1e-4, "{h}");
    }
    let fed: f32 = (0..24)
        .map(|h| day.share_of_bright_hours(h as f32, 1.0))
        .sum();
    assert!((fed - 1.0).abs() < 1e-4, "{fed}");
}

#[test]
fn a_tank_saved_with_the_old_lamp_gets_the_new_day() {
    let usual = PhotoperiodConfig::default();
    let old = |start: f32| {
        let [peak, sinks, off] = [2.0, 10.0, 12.0].map(|h| start + h);
        let text = format!(
            r#"{{"sunrise_start_h":{start},"peak_start_h":{peak},"peak_end_h":{sinks},"sunset_end_h":{off},"moonlight_frac":0.003}}"#
        );
        serde_json::from_str::<PhotoperiodConfig>(&text).unwrap()
    };
    assert_eq!(old(7.0), usual);
    assert_eq!(old(19.0), usual.opposite());
    for day in [usual, usual.opposite()] {
        let text = serde_json::to_string(&day).unwrap();
        assert_eq!(
            serde_json::from_str::<PhotoperiodConfig>(&text).unwrap(),
            day
        );
    }
}
