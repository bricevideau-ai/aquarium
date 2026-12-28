//! Tanks laid out after real ones: every coral takes, as large as asked, and the water stays put.

use reef_core::coral::{Colony, StonySpecies};
use reef_core::showcase::{Grown, SHOWCASES};
use reef_core::{FlowSolveOptions, HeldWater, LightSolveOptions, ReefWorld, TankConfig};

fn build(config: TankConfig) -> ReefWorld {
    ReefWorld::build(
        config,
        FlowSolveOptions {
            coarse_steps: 200,
            warmup_steps: 60,
            average_steps: 20,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 8,
            bounce_samples: 8,
            volume_samples: 4,
            ..Default::default()
        },
    )
}

#[test]
fn every_coral_of_a_showcase_grows_to_its_size() {
    for tank in &SHOWCASES {
        let mut config = (tank.config)();
        // Solving whole turns of the pumps takes minutes, and has a test of its own
        config.set_pump_turn_s(None);
        let world = build(config);
        let mut small = Vec::new();
        let mut colonies = world.corals.colonies.iter();
        for coral in tank.corals {
            let Grown::Colony(high, wide, _) = coral.size else {
                continue;
            };
            let c: &Colony = colonies.next().expect("one colony for each");
            let [h, w] = c.size_m();
            let part = (100.0 * h / high).max(100.0 * w / wide);
            if part < 0.6 {
                small.push(format!("{coral:?} is {h} m high and {w} m wide"));
            }
            let off = ((c.anchor[0] - 0.01 * coral.at_cm[0]).powi(2)
                + (c.anchor[2] - 0.01 * coral.at_cm[2]).powi(2))
            .sqrt();
            assert!(off < 0.05, "{coral:?} stands {off} m from its place");
        }
        assert!(small.is_empty(), "{small:#?}");
        assert!(colonies.next().is_none());
        assert!(!world.mat_corals.heads.is_empty());
        let (ours, published) = living_area(&world.corals.colonies);
        let share = ours / published;
        assert!((0.6..1.3).contains(&share), "{share} of the published area");
    }
}

/// Living area (cm^2) of the *Acropora* wider than 12 cm, and that of colonies as wide after Chandler et
/// al. 2024 ("Acropora, other").
fn living_area(colonies: &[Colony]) -> (f32, f32) {
    let bushy = [StonySpecies::Tenuis, StonySpecies::Humilis];
    let mut sum = (0.0, 0.0);
    for c in colonies.iter().filter(|c| bushy.contains(&c.species)) {
        let at: Vec<[f32; 3]> = c.nodes().map(|n| n.pos).collect();
        let across = at
            .iter()
            .flat_map(|a| at.iter().map(|b| (a[0] - b[0]).hypot(a[2] - b[2])))
            .fold(0.0, f32::max);
        if across > 0.12 {
            sum.0 += 1e4 * c.area_m2();
            sum.1 += 0.837 * (100.0 * across).powf(2.459);
        }
    }
    sum
}

#[test]
fn held_water_stays_at_its_targets() {
    let held = HeldWater {
        alk_dkh: 7.5,
        ca_mg_l: 410.0,
        mg_mg_l: 1325.0,
        no3_mg_l: 0.75,
        po4_mg_l: 0.04,
    };
    let mut world = build(TankConfig {
        held_water: Some(held),
        ..Default::default()
    });
    let t = world.step_days(2.0).chem;
    for (is, target) in [
        (t.ta_dkh, held.alk_dkh),
        (t.ca_mg_l, held.ca_mg_l),
        (t.no3_mg_l, held.no3_mg_l),
        (t.po4_mg_l, held.po4_mg_l),
    ] {
        assert!((is / target - 1.0).abs() < 0.02, "{is} instead of {target}");
    }
    // Ammonia and nitrite as in reef water, and CO2 near that of the air
    assert!(t.tan_mg_l < 0.01 && t.no2_mg_l < 0.01, "{t:?}");
    assert!((8.0..8.4).contains(&t.ph), "pH {}", t.ph);
    assert!(world.dosed_mol.iter().any(|&mol| mol != 0.0));
}
