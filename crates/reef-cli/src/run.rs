//! `reef-cli run`: builds or loads a tank, lets it run and writes what became of it.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::time::Instant;

use reef_core::refugium::RefugiumConfig;
use reef_core::showcase::Showcase;
use reef_core::snapshot::{load_checkpoint, save_checkpoint};
use reef_core::stock::STOCK;
use reef_core::water_care::WaterChangeConfig;
use reef_core::worker::Tweak;
use reef_core::{
    read_pumps, FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig, WaterLevelMode,
};
use reef_kernels::units::SECONDS_PER_DAY;
use reef_vis::export_vtk_bundle;

use crate::args::RunArgs;
use crate::{report, telemetry};

/// Runs of up to so many days take shorter steps (s), to show the course of a day.
const SHORT_DAYS: f32 = 2.0;
const SHORT_STEP_S: f32 = 1800.0;
const PER_PERCENT: f32 = 0.01;

pub fn run(args: &RunArgs) {
    let t0 = Instant::now();
    let mut world = tank(args);
    apply(args, &mut world);
    report::start(&world, t0.elapsed().as_secs_f32());

    let out = &args.out;
    fs::create_dir_all(out).expect("create output directory");

    let step_s = if args.days <= SHORT_DAYS {
        SHORT_STEP_S
    } else {
        ReefWorld::MACRO_STEP_S
    };
    let n_steps = ((args.days * SECONDS_PER_DAY) / step_s).round().max(1.0) as usize;
    let mut csv = BufWriter::new(File::create(out.join("telemetry.csv")).expect("create csv"));

    let mut last_t = None;
    for _ in 0..n_steps {
        let w = world.step_seconds(step_s);
        let row = telemetry::columns(&w);
        if last_t.is_none() {
            let names: Vec<_> = row.iter().map(|c| c.0.as_str()).collect();
            writeln!(csv, "{}", names.join(",")).unwrap();
        }
        let values: Vec<_> = row.into_iter().map(|c| c.1).collect();
        writeln!(csv, "{}", values.join(",")).unwrap();
        last_t = Some(w);
    }
    csv.flush().unwrap();

    if let Some(w) = last_t {
        report::end(&world, &w, args.days);
    }

    let toml_str = toml::to_string_pretty(&world.whole_config()).expect("serialize tank.toml");
    fs::write(out.join("tank.toml"), toml_str).expect("write tank.toml");
    save_checkpoint(&world, out.join("state.reef")).expect("save state.reef");
    export_vtk_bundle(&world, out).expect("export VTK XML bundle");

    println!(
        "Exported tank.toml, state.reef, telemetry.csv, and VTK XML (.vti/.vtu/.vtp) to {:?} in {:.2}s.",
        out,
        t0.elapsed().as_secs_f32()
    );
}

/// The tank that the options describe, before anything lives in it.
fn tank_config(args: &RunArgs) -> TankConfig {
    let mut cfg = TankConfig {
        aquascape: args.aquascape(),
        ..Default::default()
    };
    let showcase = args.tank.and_then(Showcase::named);
    if let Some(showcase) = showcase {
        cfg = (showcase.config)();
    }
    if args.no_sand_screen {
        cfg.bed.mid_screen_depth_m = None;
    }
    if args.no_sargassum {
        cfg.macroalga.sargassum = false;
    }
    if args.fresh {
        cfg.start_fresh();
    }
    if let Some(path) = &args.pumps {
        let text = fs::read_to_string(path).expect("read the file of --pumps");
        let pumps = read_pumps(&text).expect("pumps in the file of --pumps");
        cfg.pumps = pumps.into_iter().map(|p| p.clamped(&cfg)).collect();
    } else if showcase.is_none() {
        cfg.set_total_flow_lph(args.flow_lph);
    }
    if args.pump_turns.is_some() {
        cfg.set_pump_turn_s(args.pump_turns);
    }
    if args.open_evaporation {
        cfg.thermal.water_level_mode = WaterLevelMode::OpenEvaporation;
    }
    cfg
}

/// The tank as built, or as loaded from a checkpoint.
fn tank(args: &RunArgs) -> ReefWorld {
    if let Some(path) = &args.resume {
        println!("Resuming tank from checkpoint {:?}...", path);
        let w = load_checkpoint(path).expect("load .reef checkpoint");
        println!("  Resumed at day {:.2}", w.sim_days());
        w
    } else {
        let cfg = tank_config(args);
        match args.tank {
            Some(name) => println!("Building the tank {name}..."),
            None => println!(
                "Building 96L Indo-Pacific Jaubert tank (preset={:?}, seed={}, flow={:.0} L/h)...",
                cfg.aquascape.preset,
                cfg.aquascape.seed,
                cfg.total_flow_lph()
            ),
        }
        ReefWorld::build(
            cfg,
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        )
    }
}

/// Feeding, care, equipment and animals: what may also change in a tank that runs on from a checkpoint.
fn apply(args: &RunArgs, world: &mut ReefWorld) {
    let stock = &args.stock;
    if let Some(g) = args.feed {
        world.set_daily_feed_grams(g);
    }
    if let Some(g) = stock.nori {
        world.set_daily_nori_grams(g);
    }
    if let Some(days) = stock.scrape_glass {
        world.config.scrape_back_glass_days = days.max(0.0);
    }
    if let Some(days) = stock.wipe_glass {
        world.set_wipe_glass_days(days);
    }
    if let Some(percent) = stock.water_change {
        let change = WaterChangeConfig {
            share: PER_PERCENT * percent,
            every_days: stock.water_change_days,
            kh_dkh: stock.salt_kh,
        };
        Tweak::WaterChange(change).apply(world);
    }
    if stock.limewater.is_some() || stock.two_part.is_some() {
        let mut dosing = world.config.dosing.unwrap_or_default();
        if let Some(percent) = stock.limewater {
            dosing.limewater = PER_PERCENT * percent;
        }
        if let Some(dkh) = stock.two_part {
            dosing.two_part_dkh_per_day = dkh;
        }
        Tweak::Dosing(dosing).apply(world);
    }
    if let Some(lph) = stock.skimmer {
        Tweak::SkimmerLph(lph).apply(world);
    }
    if let Some(lph) = stock.surface_skimmer {
        Tweak::SurfaceSkimmerLph(lph).apply(world);
    }
    if let Some(lph) = stock.refugium {
        let (flow, light) = (FlowSolveOptions::default(), LightSolveOptions::default());
        if lph > 0.0 && world.refugium.is_some() {
            world.set_refugium_flow(lph, flow);
        } else {
            let mut refugium = RefugiumConfig {
                flow_lph: lph,
                ..Default::default()
            };
            refugium.light_opposite(&world.config.light.photoperiod);
            world.set_refugium((lph > 0.0).then_some(refugium), flow, light);
        }
    }
    if let Some((flux, uv)) = stock.lamp {
        world.set_lamp_spectrum(flux);
        Tweak::LampUv(uv).apply(world);
    }
    world.config.mat_corals.zoanthus_mixed |= stock.zoanthus_mixed;
    if let Some(cm) = stock.leather_cm {
        Tweak::LeatherCm(cm).apply(world);
    }
    for (entry, n) in STOCK.iter().zip(&stock.counts.0) {
        if let Some(n) = *n {
            entry.kind.set(world, n);
        }
    }
}
