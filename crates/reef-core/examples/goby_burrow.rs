//! What a watchman goby digs, day by day: `cargo run --release -p reef-core --example goby_burrow -- [seed] [days] [layout 0..2] [0: no screen] [out.reef, or -] [1: pink-spotted] [pistol shrimps]`

use reef_core::{
    FishSpecies, FlowSolveOptions, LightSolveOptions, ReefWorld, ShrimpSpecies, TankConfig,
};
use reef_procgen::config::AquascapePreset;

fn main() {
    let arg = |k: usize| std::env::args().nth(k).and_then(|a| a.parse::<u32>().ok());
    let mut cfg = TankConfig::default();
    cfg.aquascape.seed = arg(1).unwrap_or(42) as _;
    cfg.aquascape.preset = [
        AquascapePreset::CentralBommie,
        AquascapePreset::TwinIslandCanyon,
        AquascapePreset::ReefSlopeLedge,
    ][arg(3).unwrap_or(0) as usize % 3];
    if arg(4) == Some(0) {
        cfg.bed.mid_screen_depth_m = None;
    }
    let goby = if arg(6) == Some(1) {
        FishSpecies::PinkGoby
    } else {
        FishSpecies::WatchmanGoby
    };
    cfg.cleanup_crew.fishes[goby as usize] = 1;
    cfg.cleanup_crew.shrimps[ShrimpSpecies::Bellulus as usize] = arg(7).unwrap_or(0) as usize;
    let mut w = ReefWorld::build(
        cfg,
        FlowSolveOptions {
            coarse_steps: 300,
            warmup_steps: 80,
            average_steps: 30,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 8,
            bounce_samples: 8,
            volume_samples: 4,
            ..Default::default()
        },
    );
    println!("screen at {:?} m", w.config.bed.screen_y());
    for day in 0..=arg(2).unwrap_or(10) {
        let Some(b) = w.fishes.burrow(goby) else {
            println!("day {day}: no burrow");
            w.step_days(1.0);
            continue;
        };
        let line: Vec<String> = (0..18)
            .map(|k| {
                let s = -0.02 + 0.01 * k as f32;
                let (x, z) = (b.chamber[0] + s * b.out[0], b.chamber[1] + s * b.out[1]);
                format!("{:.0}", 1e3 * w.sand.height_at(x, z))
            })
            .collect();
        println!(
            "day {day}: chamber {:.3?} out {:.2?} door {:.0} lip {:.0} floor {:.0} mm; {:.0} of {:.0} mL carried, {}\n   sand along it (mm): {}\n   goby at {:.3?}",
            b.chamber, b.out, 1e3 * b.door_m, 1e3 * b.lip_m, 1e3 * b.floor_y, 1e6 * b.carried_m3, 1e6 * b.size_m3,
            if b.needs_work(&w.sand) { "digging" } else { "done" },
            line.join(" "),
            w.fishes.fishes[0].home.hole,
        );
        w.step_days(1.0);
    }
    if let Some(path) = std::env::args().nth(5).filter(|p| p != "-") {
        let bytes = reef_core::snapshot::checkpoint_to_bytes(&w).expect("a tank to save");
        std::fs::write(path, bytes).expect("room on the disk");
    }
}
