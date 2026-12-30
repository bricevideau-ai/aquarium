//! A tank set up with dry sand and fresh live rock.

use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, SnailSpecies, TankConfig};
use reef_kernels::chem::{GUILD_AERO, GUILD_AOB, GUILD_NOB};

fn fast_world(cfg: TankConfig) -> ReefWorld {
    ReefWorld::build(
        cfg,
        FlowSolveOptions {
            coarse_steps: 300,
            warmup_steps: 80,
            average_steps: 30,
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
fn die_off_makes_ammonia_before_the_bacteria_are_there() {
    let mut cfg = TankConfig::default();
    cfg.start_fresh();
    let mut w = fast_world(cfg);
    assert_eq!(w.telemetry().bacteria.sand, [0.0; 4], "dry sand is dead");
    assert_eq!(w.telemetry().ecology.alive(SnailSpecies::Trochus), 0);

    let early = w.step_days(1.0);
    let t = w.step_days(3.0);
    assert!(t.chem.tan_mg_l > 0.3, "ammonia {}", t.chem.tan_mg_l);
    assert!(t.chem.tan_mg_l > 1.5 * early.chem.tan_mg_l);
    assert!(t.chem.no2_mg_l < t.chem.tan_mg_l, "nitrite comes second");
    assert!(!t.cycled());

    // The sand is seeded from the rock: first the decomposers, much later those that eat ammonia
    let (sand, rock) = (t.bacteria.sand, t.bacteria.rock);
    assert!(sand[GUILD_AERO] > 0.1, "{sand:?}");
    assert!((1e-9..0.01).contains(&sand[GUILD_AOB]), "{sand:?}");
    assert!(rock[GUILD_AOB] > rock[GUILD_NOB], "{rock:?}");

    // A saved tank goes on where it was
    let mut again = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(again.config.start, w.config.start);
    assert_eq!(
        again.step_days(1.0).chem.tan_mg_l,
        w.step_days(1.0).chem.tan_mg_l
    );
}

/// The usual tank has cured rock and live sand, and is ready from the first day.
#[test]
fn settled_start_is_safe_for_animals() {
    let mut w = fast_world(TankConfig::default());
    let t = w.step_days(2.0);
    assert!(t.cycled(), "{:?} {:?}", t.chem, t.bacteria);
}

/// Worms swap porewater for tank water, so the bottom of the bed gets more oxygen.
#[test]
fn worms_bring_oxygen_down() {
    let base = fast_world(TankConfig::default());
    let run = |density: f32| {
        let mut w = base.clone();
        w.ecology.infauna_density.fill(density);
        w.step_days(1.0)
    };
    let (few, many) = (run(0.02), run(0.9));
    assert!(
        many.chem.plenum_o2_mg_l > few.chem.plenum_o2_mg_l + 0.1,
        "{} mg/L with worms, {} without",
        many.chem.plenum_o2_mg_l,
        few.chem.plenum_o2_mg_l
    );
}
