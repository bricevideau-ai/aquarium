//! The film on the water: it slows the air, and an overflow or a surface skimmer keeps it thin.

use reef_core::skimmer::SkimmerConfig;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::SP_O2;

fn tank() -> ReefWorld {
    let flow = FlowSolveOptions {
        coarse_steps: 900,
        warmup_steps: 160,
        average_steps: 45,
        ..Default::default()
    };
    let light = LightSolveOptions {
        direct_samples: 4,
        bounce_samples: 4,
        volume_samples: 4,
        ..Default::default()
    };
    ReefWorld::build(TankConfig::default(), flow, light)
}

fn copy(w: &ReefWorld) -> ReefWorld {
    checkpoint_from_bytes(&checkpoint_to_bytes(w).unwrap()).unwrap()
}

/// All that drifts, floats or has been skimmed (g).
fn waste(w: &ReefWorld) -> f64 {
    (w.ecology.suspended_detritus_g + w.ecology.drifting_waste_g + w.ecology.film_g) as f64
        + w.skimmate.waste_g
}

#[test]
fn a_film_is_drawn_off_and_slows_the_air_while_it_lasts() {
    let mut calm = tank();
    // Still water, so that nothing but the pipes breaks up the film
    calm.flow.surface_agitation_ms.fill(0.0);
    calm.ecology.film_g = 0.01;
    let mut clean = copy(&calm);
    clean.flow.surface_agitation_ms.fill(0.0);
    clean.ecology.film_g = 0.0;
    let mut over = copy(&calm);
    over.flow.surface_agitation_ms.fill(0.0);
    over.config.skimmer = Some(SkimmerConfig {
        flow_lph: 300.0,
        overflow: true,
    });
    let mut mixed = copy(&calm);
    mixed.flow.surface_agitation_ms.fill(0.0);
    mixed.config.surface_skimmer_lph = 300.0;

    // Start short of oxygen
    let nb = calm.baked.bulk_dims.len();
    for w in [&mut calm, &mut clean, &mut over, &mut mixed] {
        w.bulk_chem.conc[SP_O2 * nb..(SP_O2 + 1) * nb].fill(0.1);
        w.step_seconds(600.0);
    }
    assert!(over.film_g_m2() < 0.2 * calm.film_g_m2());
    assert!(mixed.film_g_m2() < 0.2 * calm.film_g_m2());
    assert!(over.skimmate.waste_g > 0.005);
    assert_eq!(mixed.skimmate.waste_g, 0.0);
    assert!((waste(&over) - waste(&calm)).abs() < 1e-4);
    assert!((waste(&mixed) - waste(&calm)).abs() < 1e-4);
    for w in [&mut calm, &mut clean, &mut mixed] {
        w.step_seconds(3600.0);
    }
    let o2 = |w: &ReefWorld| w.total_species_mol(SP_O2);
    assert!(o2(&calm) < o2(&mixed) && o2(&mixed) <= o2(&clean));
}

#[test]
fn currents_break_up_the_film_and_saves_keep_it() {
    let mut w = tank();
    w.ecology.film_g = 0.01;
    let mut still = copy(&w);
    assert_eq!(still.ecology.film_g, 0.01);
    still.flow.surface_agitation_ms.fill(0.0);
    w.flow.surface_agitation_ms.fill(0.1);
    w.step_seconds(3600.0);
    still.step_seconds(3600.0);
    assert!(w.film_g_m2() < 0.7 * still.film_g_m2());
}
