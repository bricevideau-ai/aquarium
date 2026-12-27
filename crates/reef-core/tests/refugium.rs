//! A refugium shares its water with the main tank, and nothing gets lost between them.

use reef_core::refugium::RefugiumConfig;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{SP_DOC, SP_MG, SP_NO3};

fn tank(flow_lph: f32) -> ReefWorld {
    let config = TankConfig {
        refugium: Some(Box::new(RefugiumConfig {
            flow_lph,
            ..Default::default()
        })),
        ..Default::default()
    };
    ReefWorld::build(
        config,
        FlowSolveOptions {
            coarse_steps: 900,
            warmup_steps: 160,
            average_steps: 45,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 4,
            volume_samples: 4,
            ..Default::default()
        },
    )
}

#[test]
fn water_goes_round_and_nothing_is_lost() {
    let mut w = tank(200.0);
    // The way back is a jet of its own in either tank
    let pipes = |w: &ReefWorld| w.config.pumps.iter().filter(|p| p.pipe).count();
    let r = w.refugium.as_ref().unwrap();
    assert_eq!([pipes(&w), pipes(&r.world)], [1, 1]);
    assert_eq!(w.whole_config().refugium.unwrap().flow_lph, 200.0);
    assert_eq!(w.config.total_flow_lph(), 800.0);

    let r = w.refugium.as_mut().unwrap();
    r.world.change_water(0.5, 12.0);
    r.world.ecology.suspended_detritus_g = 1.0;
    let magnesium = w.species_mol_with_refugium(SP_MG);
    w.step_days(0.5);
    let now = w.species_mol_with_refugium(SP_MG);
    let defects = w.bulk_chem.exchange_defect_mol[SP_MG]
        + w.refugium
            .as_ref()
            .unwrap()
            .world
            .bulk_chem
            .exchange_defect_mol[SP_MG];
    let taken_up = (now - magnesium - defects).abs();
    assert!(taken_up < 1e-4 * magnesium, "{magnesium} {now} {defects}");
    // Half a day at 200 L/h makes both waters the same
    let r = &w.refugium.as_ref().unwrap().world;
    let (here, there) = (w.telemetry(), r.telemetry());
    assert!((here.chem.ta_dkh - there.chem.ta_dkh).abs() < 0.2);
    assert!((here.chem.no3_mg_l - there.chem.no3_mg_l).abs() < 0.1);
    let warmth = here.thermal.mean_water_temp_c - there.thermal.mean_water_temp_c;
    assert!(warmth.abs() < 0.3, "{warmth}");
    assert_eq!(r.sim_time_s, w.sim_time_s);
}

#[test]
fn both_tanks_resume_from_a_save() {
    let mut w = tank(100.0);
    w.step_days(0.1);
    let bytes = reef_core::snapshot::checkpoint_to_bytes(&w).unwrap();
    let mut loaded = reef_core::snapshot::checkpoint_from_bytes(&bytes).unwrap();
    w.step_days(0.1);
    loaded.step_days(0.1);
    for sp in [SP_NO3, SP_DOC] {
        let total = |w: &ReefWorld| w.species_mol_with_refugium(sp);
        assert_eq!(total(&w), total(&loaded));
    }
}

#[test]
fn the_refugium_is_lit_while_the_tank_is_dark() {
    let main = TankConfig::default().light.photoperiod;
    let other = RefugiumConfig::default().tank.light.photoperiod;
    for hour in [0.0, 3.0, 8.0, 12.0, 16.5, 21.0, 23.9] {
        let later = main.intensity_at_hour(hour + 12.0);
        assert!((other.intensity_at_hour(hour) - later).abs() < 1e-5);
    }
}

#[test]
fn it_does_not_matter_which_tank_is_in_front() {
    let mut w = tank(100.0);
    let mut other = w.clone();
    other.switch_tanks();
    assert!(other.is_refugium() && !w.is_refugium());
    assert_eq!(other.config.dimensions.length_x, 0.40);
    assert!(reef_core::snapshot::checkpoint_to_bytes(&other).is_err());
    w.step_days(0.1);
    other.step_days(0.1);
    other.switch_tanks();
    for sp in [SP_NO3, SP_DOC] {
        assert_eq!(w.total_species_mol(sp), other.total_species_mol(sp));
    }
}
