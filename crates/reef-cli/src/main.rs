//! Headless CLI for running Phase 0–1 Jaubert reef simulations, physics verification checks,
//! and exporting `.reef` checkpoints, `.csv` telemetry, and VTK XML SciVis bundles.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use reef_core::snapshot::{load_snapshot, save_snapshot};
use reef_core::{
    FlowSolveOptions, LightSolveOptions, PumpConfig, ReefWorld, TankConfig, WaterLevelMode,
};
use reef_procgen::AquascapePreset;
use reef_vis::export_vtk_bundle;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliPreset {
    CentralBommie,
    TwinIslandCanyon,
    ReefSlopeLedge,
}

impl From<CliPreset> for AquascapePreset {
    fn from(value: CliPreset) -> Self {
        match value {
            CliPreset::CentralBommie => AquascapePreset::CentralBommie,
            CliPreset::TwinIslandCanyon => AquascapePreset::TwinIslandCanyon,
            CliPreset::ReefSlopeLedge => AquascapePreset::ReefSlopeLedge,
        }
    }
}

#[derive(Parser)]
#[command(name = "reef-cli", about = "Headless Indo-Pacific Jaubert reef simulator")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Bake procedural aquascape, solve flow & spectral PAR, simulate thermal/diurnal hours, and export outputs.
    Run {
        #[arg(long, value_enum, default_value = "central-bommie")]
        preset: CliPreset,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Pump volumetric flow rate in L/h (gentle Jaubert nano default ~320 L/h; stress-test up to 2500 L/h).
        #[arg(long, default_value_t = 320.0)]
        flow_lph: f32,
        /// Simulated duration in hours for thermal & diurnal photoperiod run.
        #[arg(long, default_value_t = 24.0)]
        hours: f32,
        /// Enable physical water removal & salinity concentration from evaporation (otherwise ideal ATO).
        #[arg(long, default_value_t = false)]
        open_evaporation: bool,
        /// Output directory for `tank.toml`, `state.reef`, `telemetry.csv`, and VTK XML files.
        #[arg(long, default_value = "outputs/demo")]
        out: PathBuf,
    },
    /// Run the automated Phase 0-1 physics & conservation verification suite.
    Verify,
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            preset,
            seed,
            flow_lph,
            hours,
            open_evaporation,
            out,
        } => run_simulation(preset.into(), seed, flow_lph, hours, open_evaporation, out),
        Commands::Verify => run_verification(),
    }
}

fn run_simulation(
    preset: AquascapePreset,
    seed: u64,
    flow_lph: f32,
    hours: f32,
    open_evaporation: bool,
    out: PathBuf,
) {
    let t0 = Instant::now();
    let mut cfg = TankConfig::default();
    cfg.aquascape.preset = preset;
    cfg.aquascape.seed = seed;
    cfg.pumps = vec![PumpConfig {
        flow_rate_lph: flow_lph,
        ..PumpConfig::default_jaubert_nano()
    }];
    if open_evaporation {
        cfg.thermal.water_level_mode = WaterLevelMode::OpenEvaporation;
    }

    println!(
        "Building 96L Indo-Pacific Jaubert tank (preset={:?}, seed={}, flow={:.0} L/h)...",
        preset, seed, flow_lph
    );

    let mut world = ReefWorld::build(cfg, FlowSolveOptions::default(), LightSolveOptions::default());
    println!(
        "  Baked in {:.2}s: {} rock pieces, {} surface patches, open sand = {:.1}%",
        t0.elapsed().as_secs_f32(),
        world.baked.field.pieces.len(),
        world.baked.patches.len(),
        world.baked.total_open_sand_fraction * 100.0
    );
    println!(
        "  Flow (LBM D3Q19+LES): mean={:.3} m/s, max={:.3} m/s, bed_P_std={:.3} Pa, mass_drift={:.4}%",
        world.flow.mean_speed_ms,
        world.flow.max_speed_ms,
        world.flow.bed_pressure_std_pa,
        world.flow.mass_drift_rel * 100.0
    );
    println!(
        "  Light (5-band MC PAR): mean rock={:.1} umol/m^2/s, mean sand={:.1} umol/m^2/s",
        world.light.mean_rock_par, world.light.mean_sand_par
    );

    fs::create_dir_all(&out).expect("create output directory");

    // Step thermal & diurnal photoperiod in 10-minute increments
    let step_s = 600.0_f32;
    let n_steps = ((hours * 3600.0) / step_s).round().max(1.0) as usize;
    let mut csv = BufWriter::new(File::create(out.join("telemetry.csv")).expect("create csv"));
    writeln!(
        csv,
        "sim_hour,hour_of_day,mean_temp_c,min_temp_c,max_temp_c,plenum_temp_c,heater_on,heater_duty,evap_ml_day,cum_evap_ml,water_y_m,salinity_ppt,light_mult"
    )
    .unwrap();

    let mut last_telem = None;
    for _ in 0..n_steps {
        let t = world.step_seconds(step_s);
        writeln!(
            csv,
            "{:.3},{:.2},{:.3},{:.3},{:.3},{:.3},{},{:.4},{:.2},{:.2},{:.5},{:.3},{:.4}",
            t.sim_time_s / 3600.0,
            t.hour_of_day,
            t.mean_water_temp_c,
            t.min_water_temp_c,
            t.max_water_temp_c,
            t.mean_plenum_temp_c,
            t.heater_on as u8,
            t.heater_duty_cycle,
            t.evap_rate_ml_per_day,
            t.cumulative_evap_ml,
            t.water_surface_y_m,
            t.salinity_ppt,
            t.light_multiplier
        )
        .unwrap();
        last_telem = Some(t);
    }
    csv.flush().unwrap();

    if let Some(t) = last_telem {
        println!(
            "  Thermal ({:.1}h): water={:.2} C (plenum={:.2} C), heater_duty={:.1}%, evap={:.0} mL/day, S={:.2} ppt",
            hours,
            t.mean_water_temp_c,
            t.mean_plenum_temp_c,
            t.heater_duty_cycle * 100.0,
            t.evap_rate_ml_per_day,
            t.salinity_ppt
        );
    }

    // Save TOML config, .reef binary checkpoint, and VTK XML SciVis bundle
    let toml_str = toml::to_string_pretty(&world.config).expect("serialize tank.toml");
    fs::write(out.join("tank.toml"), toml_str).expect("write tank.toml");
    save_snapshot(&world, out.join("state.reef")).expect("save state.reef");
    export_vtk_bundle(&world, &out).expect("export VTK XML bundle");

    println!(
        "Exported tank.toml, state.reef, telemetry.csv, and VTK XML (.vti/.vtu/.vtp) to {:?} in {:.2}s.",
        out,
        t0.elapsed().as_secs_f32()
    );
}

fn run_verification() {
    let t0 = Instant::now();
    println!("Running Phase 0-1 physics verification suite...");

    // 1. All 3 aquascape presets satisfy Jaubert open-sand rule (>= 60%) and valid CSR graph
    for preset in [
        AquascapePreset::CentralBommie,
        AquascapePreset::TwinIslandCanyon,
        AquascapePreset::ReefSlopeLedge,
    ] {
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        let field = reef_procgen::AquascapeField::from_config(
            cfg.dimensions,
            cfg.bed.clone(),
            &cfg.aquascape,
        );
        let baked = reef_procgen::bake_aquascape(field);
        assert!(
            baked.total_open_sand_fraction >= 0.60,
            "{:?} violated Jaubert open-sand rule",
            preset
        );
        println!(
            "  [OK] Preset {:?}: {} patches, {:.1}% open sand",
            preset,
            baked.patches.len(),
            baked.total_open_sand_fraction * 100.0
        );
    }

    // 2. Gentle Jaubert nano (320 L/h) vs Aggressive breakdown flow (1800 L/h aimed downward)
    let flow_opts = FlowSolveOptions {
        warmup_steps: 450,
        average_steps: 120,
        ..Default::default()
    };
    let light_opts = LightSolveOptions {
        direct_samples: 12,
        bounce_samples: 16,
        volume_samples: 6,
        ..Default::default()
    };

    let mut cfg_gentle = TankConfig::default();
    cfg_gentle.pumps[0].flow_rate_lph = 320.0;
    let mut w_gentle = ReefWorld::build(cfg_gentle, flow_opts, light_opts);

    let mut cfg_strong = TankConfig::default();
    cfg_strong.pumps[0].flow_rate_lph = 1800.0;
    cfg_strong.pumps[0].aim_dir = [0.80, -0.45, 0.39];
    let w_strong = ReefWorld::build(cfg_strong, flow_opts, light_opts);

    assert!(w_gentle.flow.mass_drift_rel < 0.01);
    assert!(w_strong.flow.mass_drift_rel < 0.02);
    assert!(w_strong.flow.bed_pressure_std_pa > w_gentle.flow.bed_pressure_std_pa * 2.0);
    println!(
        "  [OK] Flow breakdown contrast: gentle 320 L/h bed_P_std={:.3} Pa vs aggressive 1800 L/h bed_P_std={:.3} Pa",
        w_gentle.flow.bed_pressure_std_pa, w_strong.flow.bed_pressure_std_pa
    );

    // 3. Spectral attenuation & snapshot round-trip + thermal holding
    let atten = reef_core::light::open_water_band_attenuation(1.0);
    assert!(atten[1] > 0.97 && atten[4] < 0.72);
    let mut telem = w_gentle.step_seconds(600.0);
    for _ in 0..17 {
        telem = w_gentle.step_seconds(600.0);
    }
    assert!((telem.mean_water_temp_c - 25.5).abs() < 0.8);

    let tmp_snap = std::env::temp_dir().join("reef_verify_test.reef");
    save_snapshot(&w_gentle, &tmp_snap).expect("save snapshot");
    let loaded = load_snapshot(&tmp_snap).expect("load snapshot");
    assert_eq!(loaded.bulk_temp_c.len(), w_gentle.thermal.temp_c.len());
    let _ = fs::remove_file(&tmp_snap);

    println!(
        "  [OK] Spectral PAR (rock={:.1}, sand={:.1}), Thermal ({:.2} C, evap={:.0} mL/day), & .reef snapshot round-trip passed in {:.2}s!",
        w_gentle.light.mean_rock_par,
        w_gentle.light.mean_sand_par,
        telem.mean_water_temp_c,
        telem.evap_rate_ml_per_day,
        t0.elapsed().as_secs_f32()
    );
}
