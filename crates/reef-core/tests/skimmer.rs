//! The protein skimmer takes waste and organics out, and nothing gets lost on the way.

use reef_core::skimmer::SkimmerConfig;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{SP_DOC, SP_NO3};

fn tank(flow_lph: f32) -> ReefWorld {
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
    let config = TankConfig {
        skimmer: (flow_lph > 0.0).then_some(SkimmerConfig {
            flow_lph,
            overflow: true,
        }),
        ..Default::default()
    };
    let mut w = ReefWorld::build(config, flow, light);
    w.set_daily_feed_grams(0.13);
    w
}

#[test]
fn what_the_foam_carries_off_is_missing_from_the_water() {
    let mut w = tank(0.0);
    w.step_days(0.5);
    let mut skimmed = reef_core::snapshot::checkpoint_from_bytes(
        &reef_core::snapshot::checkpoint_to_bytes(&w).unwrap(),
    )
    .unwrap();
    w.ecology.suspended_detritus_g += 0.1;
    skimmed.ecology.suspended_detritus_g += 0.1;
    skimmed.config.skimmer = Some(SkimmerConfig {
        flow_lph: 400.0,
        overflow: true,
    });
    w.step_seconds(600.0);
    skimmed.step_seconds(600.0);
    let drifting = |w: &ReefWorld| {
        (w.ecology.suspended_detritus_g + w.ecology.drifting_waste_g + w.ecology.film_g) as f64
    };
    let waste = drifting(&w) - drifting(&skimmed);
    let out = skimmed.skimmate;
    assert!(waste > 0.0 && (waste - out.waste_g).abs() < 1e-3 * waste);
    let doc = w.total_species_mol(SP_DOC) - skimmed.total_species_mol(SP_DOC);
    assert!(doc > 0.0 && (doc - out.doc_mol).abs() < 0.02 * doc);
}

#[test]
fn a_skimmed_tank_gathers_less_nitrate_and_resumes_from_a_save() {
    let (mut plain, mut skimmed) = (tank(0.0), tank(400.0));
    plain.step_days(4.0);
    skimmed.step_days(4.0);
    assert!(skimmed.total_species_mol(SP_NO3) < plain.total_species_mol(SP_NO3));

    let bytes = reef_core::snapshot::checkpoint_to_bytes(&skimmed).unwrap();
    let mut loaded = reef_core::snapshot::checkpoint_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.skimmate, skimmed.skimmate);
    skimmed.step_days(0.25);
    loaded.step_days(0.25);
    assert_eq!(loaded.skimmate, skimmed.skimmate);
}
