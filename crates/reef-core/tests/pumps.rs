//! Pumps that take turns: the flow is a mean over whole cycles, with how far it swings beside it.

use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{
    common_cycle_s, read_pumps, FlowSolveOptions, LightSolveOptions, PumpConfig, PumpSchedule,
    ReefWorld, TankConfig, WaterShape,
};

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
    assert!((first.mean_flow() - 0.5).abs() < 1e-6);
    assert!(first.mean_power() < 0.5);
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
fn square_and_sine_waves_start_and_last_as_asked() {
    let square = PumpSchedule::Square {
        start_s: 5.0,
        period_s: 30.0,
        on_s: 12.0,
        ramp_s: 4.0,
        low: 0.2,
    };
    for (t, flow) in [
        (5.0, 0.2),
        (7.0, 0.6),
        (9.0, 1.0),
        (17.0, 1.0),
        (19.0, 0.6),
        (21.0, 0.2),
    ] {
        assert!((square.flow_at(t) - flow).abs() < 1e-5, "{t}");
        assert!((square.flow_at(t - 90.0) - flow).abs() < 1e-5, "{t}");
    }
    let sine = PumpSchedule::Sine {
        start_s: 2.0,
        period_s: 8.0,
        low: 0.0,
    };
    for (t, flow) in [(2.0, 0.0), (4.0, 0.5), (6.0, 1.0), (10.0, 0.0)] {
        assert!((sine.flow_at(t) - flow).abs() < 1e-5, "{t}");
    }
    for wave in [square, sine] {
        let period = wave.period_s().unwrap() as f64;
        let mean = (0..1000)
            .map(|i| wave.flow_at(i as f64 / 1000.0 * period))
            .sum::<f32>()
            / 1000.0;
        assert!((mean - wave.mean_flow()).abs() < 1e-3);
    }
    // A ramp longer than the time it is on would never reach the top
    let steep = PumpSchedule::Square {
        start_s: -1.0,
        period_s: 10.0,
        on_s: 2.0,
        ramp_s: 9.0,
        low: 0.0,
    };
    assert!((steep.clamped().flow_at(1.0) - 1.0).abs() < 1e-5);
}

#[test]
fn any_number_of_pumps_share_a_cycle() {
    let mut config = TankConfig::default();
    config.pumps.push(PumpConfig::default());
    config.set_total_flow_lph(900.0);
    config.set_pump_turn_s(Some(5.0));
    assert_eq!(config.pump_turn_s(), Some(5.0));
    for t in 0..60 {
        let on: f32 = config
            .pumps
            .iter()
            .map(|p| p.schedule.flow_at(t as f64 * 0.37))
            .sum();
        assert!((on - 1.0).abs() < 1e-3, "one after the other, {on}");
    }
    assert!((config.total_flow_lph() - 900.0).abs() < 0.1);
    let mut with = |periods: &[f32]| {
        for (p, &period_s) in config.pumps.iter_mut().zip(periods) {
            p.schedule = PumpSchedule::Sine {
                start_s: 0.0,
                period_s,
                low: 0.0,
            };
        }
        common_cycle_s(&config.pumps).unwrap()
    };
    assert_eq!(with(&[10.0, 15.0, 6.0]), 30.0);
    // Never quite together again: the best within two minutes
    let odd = with(&[7.3, 31.7, 11.9]);
    assert!((31.7..=120.0).contains(&odd));
    assert_eq!(common_cycle_s(&TankConfig::default().pumps), None);
}

#[test]
fn pumps_are_read_from_files() {
    let text = r#"
        [[pumps]]
        name = "left"
        flow_rate_lph = 600.0
        [pumps.schedule]
        mode = "square"
        period_s = 30.0
        on_s = 10.0
        [[pumps]]
        position = [0.3, 0.3, 0.05]
        aim_dir = [0.0, 0.0, 1.0]
        schedule = { mode = "sine", start_s = 15.0, period_s = 30.0 }
        [[pumps]]
        schedule = { mode = "pulse", min_frac = 0.0, max_frac = 1.0, period_s = 20.0, phase_s = -10.0 }
    "#;
    let pumps = read_pumps(text).unwrap();
    assert_eq!(pumps.len(), 3);
    assert!((pumps[0].schedule.flow_at(5.0) - 1.0).abs() < 1e-6);
    assert!((pumps[1].schedule.flow_at(30.0) - 1.0).abs() < 1e-6);
    // As the second pump of format 21 ran: halfway up at 10 s
    let at = |t: f64| pumps[2].schedule.flow_at(t);
    assert!((at(10.0) - 0.5).abs() < 1e-3 && at(15.0) == 1.0 && at(5.0) == 0.0);
    assert!(read_pumps("pumps = 3").is_err());
    let as_saved = |phase_s: f32| {
        let schedule = format!("min_frac = 0.0, period_s = 20.0, phase_s = {phase_s:?}");
        format!("[[pumps]]\nschedule = {{ mode = \"pulse\", {schedule} }}\n")
    };
    let pumps = read_pumps(&(as_saved(0.0) + &as_saved(-10.0))).unwrap();
    let old = TankConfig {
        pumps,
        ..Default::default()
    };
    assert_eq!(old.pump_turn_s(), Some(10.0));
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

    let steady = TankConfig::default().pumps;
    world.set_pumps(steady, quick());
    assert!(world.flow.swing.is_none());
}
