//! Water changes and dosing: what comes in and goes out is booked.

use reef_core::water_care::{DosingConfig, WaterChangeConfig};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_NO3, SP_TA};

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
    let mut w = ReefWorld::build(TankConfig::default(), flow, light);
    w.set_daily_feed_grams(0.13);
    w
}

#[test]
fn a_water_change_comes_when_due_and_is_booked() {
    let mut w = tank();
    w.config.water_change = Some(WaterChangeConfig {
        share: 0.5,
        every_days: 0.1,
        kh_dkh: 7.0,
    });
    w.step_seconds(3600.0);
    assert_eq!(w.dosed_mol, [0.0; N_SPECIES]);
    // Due after 2.4 hours
    w.step_seconds(3600.0);
    w.step_seconds(3600.0);
    assert!(w.dosed_mol[SP_NO3] < 0.0);

    let (nitrate, booked) = (w.total_species_mol(SP_NO3), w.dosed_mol[SP_NO3]);
    w.change_water(1.0, 12.0);
    let gone = nitrate - w.total_species_mol(SP_NO3);
    let out = booked - w.dosed_mol[SP_NO3];
    assert!(gone > 0.0 && (gone - out).abs() < 1e-3 * gone);
    let chem = w.telemetry().chem;
    assert!((chem.ta_dkh - 12.0).abs() < 0.1, "{}", chem.ta_dkh);
    // An enriched salt of 12.2 dKH holds 450 mg/L
    assert!((chem.ca_mg_l - 455.0).abs() < 10.0, "{}", chem.ca_mg_l);
}

#[test]
fn dosing_brings_alkalinity_and_calcium() {
    let mut plain = tank();
    plain.step_seconds(3600.0);
    let bytes = reef_core::snapshot::checkpoint_to_bytes(&plain).unwrap();
    let dosed = |limewater, two_part_dkh_per_day| {
        let mut w = reef_core::snapshot::checkpoint_from_bytes(&bytes).unwrap();
        w.config.dosing = Some(DosingConfig {
            limewater,
            two_part_dkh_per_day,
        });
        w.step_days(0.25);
        w
    };
    plain.step_days(0.25);
    for w in [dosed(1.0, 0.0), dosed(0.0, 2.0)] {
        let [ta, dic, ca] = [SP_TA, SP_DIC, SP_CA].map(|sp| w.dosed_mol[sp]);
        assert!(ta > 0.0 && (ca - 0.5 * ta).abs() < 1e-9);
        assert!(dic == 0.0 || dic == ta);
        let more = w.total_species_mol(SP_TA) - plain.total_species_mol(SP_TA);
        assert!((more - ta).abs() < 0.05 * ta, "{more} of {ta}");
    }
    // Limewater takes CO2 up and so raises the pH
    let ph = |w: &ReefWorld| w.telemetry().chem.ph;
    let (with, without) = (ph(&dosed(1.0, 0.0)), ph(&plain));
    assert!(with > without, "{with} {without}");
}
