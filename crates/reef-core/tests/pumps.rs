//! Pumps that take turns: the flow is a mean over whole cycles, with how far it swings beside it.

use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig, WaterShape};

fn quick() -> FlowSolveOptions {
    FlowSolveOptions {
        coarse_steps: 400,
        warmup_steps: 60,
        average_steps: 60,
        ..Default::default()
    }
}

#[test]
fn schedules_take_turns() {
    let mut config = TankConfig::default();
    assert_eq!(config.pump_turn_s(), None);
    config.set_pump_turn_s(Some(10.0));
    assert_eq!(config.pump_turn_s(), Some(10.0));
    let at = |t: f64| [0, 1].map(|i: usize| config.pumps[i].schedule.flow_at(t));
    assert_eq!(at(5.0), [1.0, 0.0]);
    assert_eq!(at(15.0), [0.0, 1.0]);
    for i in 0..100 {
        // One comes up as the other goes down, and the next cycle is the same
        let t = 0.21 * i as f64;
        let [a, b] = at(t);
        assert!((a + b - 1.0).abs() < 1e-3, "{a} {b}");
        assert!((at(t + 20.0)[0] - a).abs() < 1e-3);
    }
    let first = &config.pumps[0].schedule;
    assert!((first.mean_flow(1) - 0.5).abs() < 0.01);
    assert!(first.mean_flow(3) < 0.5);
    // The tank keeps its flow: the one that runs moves it all
    assert!((config.total_flow_lph() - 800.0).abs() < 0.1);
    assert!((config.pumps[1].flow_rate_lph - 800.0).abs() < 5.0);
    config.set_total_flow_lph(400.0);
    config.set_pump_turn_s(Some(20.0));
    assert!((config.total_flow_lph() - 400.0).abs() < 0.1);
    config.set_total_flow_lph(800.0);
    config.set_pump_turn_s(Some(0.0));
    for (p, usual) in config.pumps.iter().zip(&TankConfig::default().pumps) {
        assert_eq!(p.schedule, usual.schedule);
        assert!((p.flow_rate_lph - usual.flow_rate_lph).abs() < 0.1);
    }
}

#[test]
fn turns_swing_the_flow_and_are_saved() {
    let mut config = TankConfig::default();
    config.set_pump_turn_s(Some(1.0));
    let light = LightSolveOptions {
        direct_samples: 4,
        bounce_samples: 4,
        volume_samples: 4,
        ..Default::default()
    };
    let mut world = ReefWorld::build(config, quick(), light);
    let swing = world.flow.swing.clone().expect("a swing");
    // In front of each pump the water comes and goes
    for p in &world.config.pumps {
        let dir = p.normalized_dir();
        let d = world.flow.lbm_dims;
        let at = std::array::from_fn(|k| p.position[k] + 0.06 * dir[k]);
        let (x, y, z) = d.world_to_clamped_cell(at);
        let i = d.idx(x, y, z);
        assert!(swing.rms_ms[i] > 0.3 * world.flow.vel_mag[i], "{}", p.name);
        assert!(world.flow.vel_mag[i] > 0.02);
    }
    // The live water starts from the flow at the start of a cycle
    let shape = WaterShape::default();
    let live = reef_core::live_flow_setup(
        &world.baked,
        &world.config.pumps,
        &shape,
        &world.flow,
        0.1,
        1,
    );
    let i = (0..swing.rms_ms.len())
        .max_by(|&a, &b| swing.start[0][a].total_cmp(&swing.start[0][b]))
        .unwrap();
    assert!((live.init_velocity[i][0] * live.u_scale - swing.start[0][i]).abs() < 1e-3);
    assert!((swing.start[0][i] - world.flow.vel_x[i]).abs() > 1e-3);
    let loaded = checkpoint_from_bytes(&checkpoint_to_bytes(&world).unwrap()).unwrap();
    assert_eq!(loaded.flow.swing, world.flow.swing);
    assert_eq!(loaded.config.pump_turn_s(), Some(1.0));

    world.set_pumps(800.0, None, quick());
    assert!(world.flow.swing.is_none());
}
