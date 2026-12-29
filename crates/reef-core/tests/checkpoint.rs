//! `.reef` checkpoints hold the full simulation state: a resumed world continues exactly like
//! the world that was saved.

use reef_core::config::TankConfig;
use reef_core::flow::FlowSolveOptions;
use reef_core::light::LightSolveOptions;
use reef_core::snapshot::{
    checkpoint_from_bytes, checkpoint_to_bytes, load_checkpoint, save_checkpoint,
};
use reef_core::world::ReefWorld;
use reef_core::SnailSpecies;

fn fast_world() -> ReefWorld {
    let mut cfg = TankConfig::default();
    cfg.feeding.daily_feed_grams = 0.15;
    ReefWorld::build(
        cfg,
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
fn resumed_checkpoint_continues_bit_for_bit() {
    let mut world = fast_world();
    world.set_snails(SnailSpecies::Stomatella, 3);
    world.set_snails(SnailSpecies::Columbella, 2);
    world.set_snails(SnailSpecies::Nassarius, 2);
    world.set_daily_nori_grams(0.05);
    world.step_days(2.0);
    world.feed_pinch(0.05);

    let path = std::env::temp_dir().join(format!("reef_ck_test_{}.reef", std::process::id()));
    save_checkpoint(&world, &path).expect("save");
    let mut resumed = load_checkpoint(&path).expect("load");
    // The viewer lets the snails crawl before the first step
    let mut crawling = load_checkpoint(&path).expect("load");
    let policy = crawling.config.glass_algae_policy;
    for _ in 0..200 {
        let (ecology, baked) = (&mut crawling.ecology, &crawling.baked);
        ecology.advance_snails_visual(baked, policy, 0.05);
    }
    let _ = std::fs::remove_file(&path);

    assert_eq!(resumed.sim_time_s, world.sim_time_s);
    assert_eq!(resumed.bulk_chem.conc, world.bulk_chem.conc);
    assert_eq!(resumed.sand_chem.conc, world.sand_chem.conc);
    assert!(!world.sand_chem.po4_on_grains.is_empty());
    assert_eq!(
        resumed.sand_chem.po4_on_grains,
        world.sand_chem.po4_on_grains
    );
    // Worked out once a day, so a tank loaded at noon needs this morning's
    assert!(!world.ecology.iron_from_sand.is_empty());
    assert_eq!(resumed.ecology.iron_from_sand, world.ecology.iron_from_sand);
    assert_eq!(resumed.ecology.iron_in_water, world.ecology.iron_in_water);
    assert_eq!(resumed.baked.patches.len(), world.baked.patches.len());
    assert_eq!(
        resumed.baked.sand_open_fraction,
        world.baked.sand_open_fraction
    );

    for _ in 0..12 {
        let a = world.step_seconds(ReefWorld::MACRO_STEP_S);
        let b = resumed.step_seconds(ReefWorld::MACRO_STEP_S);
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
    assert_eq!(resumed.bulk_chem.conc, world.bulk_chem.conc);
    assert_eq!(resumed.sand_chem.conc, world.sand_chem.conc);
    assert_eq!(resumed.thermal.temp_c, world.thermal.temp_c);
    assert_eq!(resumed.cca.cover, world.cca.cover);
    assert_eq!(resumed.ecology.algae_cover, world.ecology.algae_cover);
    let pos = |w: &ReefWorld| w.ecology.snails.iter().map(|s| s.pos).collect::<Vec<_>>();
    assert_eq!(pos(&resumed), pos(&world));
}

/// Tanks saved before the rock cutoffs were configurable hold no `attachment` in their config.
#[test]
fn config_without_rock_attachment_gets_the_old_cutoffs() {
    let cfg = TankConfig::default();
    let mut json = serde_json::to_value(&cfg).unwrap();
    let aquascape = json["aquascape"].as_object_mut().unwrap();
    assert!(aquascape.remove("attachment").is_some());
    assert_eq!(serde_json::from_value::<TankConfig>(json).unwrap(), cfg);
}

#[test]
fn rejects_bad_headers_and_old_versions() {
    assert!(checkpoint_from_bytes(b"NOPE\x02\0\0\0").is_err());
    let mut v1 = b"REEF".to_vec();
    v1.extend_from_slice(&1u32.to_le_bytes());
    let err = checkpoint_from_bytes(&v1).expect_err("v1 must be rejected");
    assert!(err.to_string().contains("version 1"));
    let world = fast_world();
    let bytes = checkpoint_to_bytes(&world).expect("encode");
    assert!(checkpoint_from_bytes(&bytes[..bytes.len() / 2]).is_err());
    println!("checkpoint size: {:.1} MB", bytes.len() as f64 / 1e6);
}
