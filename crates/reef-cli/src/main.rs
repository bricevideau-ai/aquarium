//! Headless CLI for running Phase 0–2 Jaubert reef simulations, physics & biogeochemistry
//! verification suites, and exporting `.reef` checkpoints, `.csv` telemetry, and VTK XML bundles.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use reef_core::coral::{CoralTelemetry, StonySpecies};
use reef_core::mat_coral::{Form, MatSpecies};
use reef_core::refugium::RefugiumConfig;
use reef_core::showcase::{Showcase, SHOWCASES};
use reef_core::snapshot::{load_checkpoint, save_checkpoint};
use reef_core::stock::STOCK;
use reef_core::{
    lamp_from_text, read_pumps, FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig,
    WaterLevelMode, WorldTelemetry,
};
use reef_procgen::{AquascapeConfig, AquascapePreset, RockAttachment};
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

/// Overrides of the tank's thin-neck cutoffs (see [`RockAttachment`]).
#[derive(Clone, Copy, Debug, clap::Args)]
struct RockArgs {
    /// Cut rock lobes held by necks thinner than about this (mm, 2-20; default 8). Raise it if a
    /// lobe looks like it floats.
    #[arg(long, value_name = "MM", value_parser = |s: &str| parse_mm(s, RockAttachment::NECK_CUTOFF_RANGE_MM))]
    rock_neck_mm: Option<f32>,
    /// The same cut on the finer rock the viewer draws (mm, 1.6-20; default 1.6).
    #[arg(long, value_name = "MM", value_parser = |s: &str| parse_mm(s, RockAttachment::VISUAL_NECK_CUTOFF_RANGE_MM))]
    rock_visual_neck_mm: Option<f32>,
    /// Rock depth from which drawn pits are carved at full depth (mm, 2-9; default 5).
    #[arg(long, value_name = "MM", value_parser = |s: &str| parse_mm(s, RockAttachment::PIT_FULL_DEPTH_RANGE_MM))]
    rock_pit_depth_mm: Option<f32>,
}

impl RockArgs {
    fn attachment(&self) -> RockAttachment {
        let d = RockAttachment::default();
        RockAttachment {
            neck_cutoff_mm: self.rock_neck_mm.unwrap_or(d.neck_cutoff_mm),
            visual_neck_cutoff_mm: self.rock_visual_neck_mm.unwrap_or(d.visual_neck_cutoff_mm),
            pit_full_depth_mm: self.rock_pit_depth_mm.unwrap_or(d.pit_full_depth_mm),
        }
    }
}

fn parse_mm(s: &str, [lo, hi]: [f32; 2]) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("{e}"))?;
    if (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(format!("must be between {lo} and {hi} mm"))
    }
}

#[derive(Parser)]
#[command(
    name = "reef-cli",
    about = "Headless Indo-Pacific Jaubert reef simulator"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Bake procedural aquascape, solve flow/Darcy/light, simulate days, and export VTK/.reef/CSV.
    Run {
        /// Build a tank laid out by hand after a real one: euphyllia-garden. It brings its own rocks, pumps, lamps, water and corals.
        #[arg(long, value_parser = showcase_named, value_name = "NAME", conflicts_with = "resume")]
        tank: Option<&'static str>,
        #[arg(long, value_enum, default_value = "central-bommie")]
        preset: CliPreset,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Combined flow of the pumps in L/h (default 800 L/h, 8.3 tank volumes per hour; stress-test up to 2500 L/h).
        #[arg(long, default_value_t = 800.0)]
        flow_lph: f32,
        /// Take the pumps from the `[[pumps]]` of a TOML file, such as the `tank.toml` of an earlier run:
        /// place, aim, flow, outlet and schedule of each. `--flow-lph` is then ignored.
        #[arg(long, value_name = "FILE")]
        pumps: Option<PathBuf>,
        /// Let the pumps take turns, each running for so many seconds (1 to 30) at the combined flow; without it both
        /// run all the time (0 makes them do so in a tank that has them take turns).
        #[arg(long, value_name = "SECONDS")]
        pump_turns: Option<f32>,
        /// Simulated duration in days (default 30 days for Phase 2 cycling & CCA growth).
        #[arg(long, default_value_t = 30.0)]
        days: f32,
        /// Enable physical water removal & salinity concentration from evaporation (otherwise ideal ATO).
        #[arg(long, default_value_t = false)]
        open_evaporation: bool,
        /// Start with dry sand and fresh live rock on which some life has died, without animals or food.
        #[arg(long, conflicts_with_all = ["resume", "tank"])]
        fresh: bool,
        /// Dry food per day (g); with `--resume`, left as it is unless given.
        #[arg(long, value_name = "G")]
        feed: Option<f32>,
        #[command(flatten)]
        stock: StockArgs,
        #[command(flatten)]
        rock: RockArgs,
        /// Output directory for `tank.toml`, `state.reef`, `telemetry.csv`, and VTK XML files.
        #[arg(long, default_value = "outputs/demo")]
        out: PathBuf,
        /// Continue from a `.reef` checkpoint (e.g. a previous run's `state.reef`) instead of
        /// building a new tank. Preset, seed, rock, flow and evaporation options are then ignored.
        #[arg(long)]
        resume: Option<PathBuf>,
    },
    /// Run the automated Phase 0-3 physics, percolation, chemistry, CCA & ecology verification suite.
    Verify {
        /// Run only one group (CI runs the groups as parallel jobs).
        #[arg(long, value_enum, default_value = "all")]
        group: VerifyGroup,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            tank,
            preset,
            seed,
            flow_lph,
            pumps,
            pump_turns,
            days,
            open_evaporation,
            fresh,
            feed,
            stock,
            rock,
            out,
            resume,
        } => run_simulation(
            tank,
            AquascapeConfig {
                seed,
                preset: preset.into(),
                attachment: rock.attachment(),
                ..Default::default()
            },
            flow_lph,
            pumps,
            pump_turns,
            days,
            open_evaporation,
            fresh,
            feed,
            stock,
            out,
            resume,
        ),
        Commands::Verify { group } => run_verification(group),
    }
}

#[derive(clap::Args)]
struct StockArgs {
    #[command(flatten)]
    counts: Counts,
    /// Dried seaweed (nori) clipped to the glass for snails and tangs (g/day); with `--resume`, left as it is unless given.
    #[arg(long)]
    nori: Option<f32>,
    /// Scrape the back glass clean every so many days (0 = never); with `--resume`, left as it is unless given.
    #[arg(long)]
    scrape_glass: Option<f32>,
    /// Wipe the panes kept clean every so many days, and let algae grow on them in between (0 = always bare); with `--resume`, left as it is unless given.
    #[arg(long)]
    wipe_glass: Option<f32>,
    /// Share of the water (%) changed each time, see `--water-change-days`; 0 = none; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "PERCENT")]
    water_change: Option<f32>,
    /// Days from one water change to the next.
    #[arg(long, value_name = "DAYS", default_value_t = 7.0)]
    water_change_days: f32,
    /// Alkalinity of the new water (dKH): 7 as on a reef, up to 13 for enriched salts.
    #[arg(long, value_name = "DKH", default_value_t = 7.0)]
    salt_kh: f32,
    /// Share of the top-off (%) that is saturated limewater; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "PERCENT")]
    limewater: Option<f32>,
    /// Alkalinity (dKH) dosed per day, with its calcium; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "DKH")]
    two_part: Option<f32>,
    /// Refugium: a second tank of about 30 L with *Sargassum*, lit at night, through which this much water runs (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    refugium: Option<f32>,
    /// Protein skimmer: water drawn through it (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    skimmer: Option<f32>,
    /// Surface skimmer standing in the tank, which draws in the film on the water and mixes it back (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    surface_skimmer: Option<f32>,
    /// Lamp: reef-led (the usual one), sun, sun-10m, or its violet, royal blue, cyan, green-yellow and red light in µmol/s; with `--resume`, left as it is unless given.
    #[arg(long, value_parser = lamp_from_text, value_name = "LAMP")]
    lamp: Option<[f32; 5]>,
    /// Mix colour forms on each fragment of *Zoanthus* put in.
    #[arg(long)]
    zoanthus_mixed: bool,
    /// Width (cm, 3 to 20) of the leather corals put in (*Sarcophyton*, *Lobophytum*, both *Sinularia*).
    #[arg(long, value_parser = clap::value_parser!(f32), value_name = "CM")]
    leather_cm: Option<f32>,
}

/// How many of each entry of [`STOCK`] the command line asked for; what is not given stays as it is.
#[derive(Clone, Debug)]
struct Counts(Vec<Option<usize>>);

impl clap::FromArgMatches for Counts {
    fn from_arg_matches(m: &clap::ArgMatches) -> Result<Self, clap::Error> {
        Ok(Self(
            STOCK.iter().map(|e| m.get_one(e.arg).copied()).collect(),
        ))
    }

    fn update_from_arg_matches(&mut self, m: &clap::ArgMatches) -> Result<(), clap::Error> {
        for (n, e) in self.0.iter_mut().zip(&STOCK) {
            *n = m.get_one(e.arg).copied().or(*n);
        }
        Ok(())
    }
}

impl clap::Args for Counts {
    fn augment_args(cmd: clap::Command) -> clap::Command {
        cmd.args(STOCK.map(|e| {
            clap::Arg::new(e.arg)
                .long(e.arg)
                .value_name("N")
                .value_parser(clap::value_parser!(usize))
                .help(format!(
                    "{}; with `--resume`, left as they are unless given",
                    e.help
                ))
        }))
    }

    fn augment_args_for_update(cmd: clap::Command) -> clap::Command {
        Self::augment_args(cmd)
    }
}

fn showcase_named(name: &str) -> Result<&'static str, String> {
    Showcase::named(name).map(|s| s.arg).ok_or_else(|| {
        let names: Vec<&str> = SHOWCASES.iter().map(|s| s.arg).collect();
        format!("needs {}", names.join(", "))
    })
}

fn run_simulation(
    tank: Option<&'static str>,
    aquascape: AquascapeConfig,
    flow_lph: f32,
    pumps: Option<PathBuf>,
    pump_turns: Option<f32>,
    days: f32,
    open_evaporation: bool,
    fresh: bool,
    feed: Option<f32>,
    stock: StockArgs,
    out: PathBuf,
    resume: Option<PathBuf>,
) {
    let t0 = Instant::now();
    let (preset, seed) = (aquascape.preset, aquascape.seed);
    let mut cfg = TankConfig {
        aquascape,
        ..Default::default()
    };
    let showcase = tank.and_then(Showcase::named);
    if let Some(showcase) = showcase {
        cfg = (showcase.config)();
    }
    if fresh {
        cfg.start_fresh();
    }
    if let Some(path) = pumps {
        let text = fs::read_to_string(&path).expect("read the file of --pumps");
        let pumps = read_pumps(&text).expect("pumps in the file of --pumps");
        cfg.pumps = pumps.into_iter().map(|p| p.clamped(&cfg)).collect();
    } else if showcase.is_none() {
        cfg.set_total_flow_lph(flow_lph);
    }
    if pump_turns.is_some() {
        cfg.set_pump_turn_s(pump_turns);
    }
    if open_evaporation {
        cfg.thermal.water_level_mode = WaterLevelMode::OpenEvaporation;
    }

    let mut world = if let Some(path) = &resume {
        println!("Resuming tank from checkpoint {:?}...", path);
        let w = load_checkpoint(path).expect("load .reef checkpoint");
        println!("  Resumed at day {:.2}", w.sim_time_s / 86_400.0);
        w
    } else {
        match tank {
            Some(name) => println!("Building the tank {name}..."),
            None => println!(
                "Building 96L Indo-Pacific Jaubert tank (preset={:?}, seed={}, flow={:.0} L/h)...",
                preset,
                seed,
                cfg.total_flow_lph()
            ),
        }
        ReefWorld::build(
            cfg,
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        )
    };
    if let Some(g) = feed {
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
        let change = reef_core::water_care::WaterChangeConfig {
            share: 0.01 * percent,
            every_days: stock.water_change_days,
            kh_dkh: stock.salt_kh,
        };
        reef_core::worker::Tweak::WaterChange(change).apply(&mut world);
    }
    if stock.limewater.is_some() || stock.two_part.is_some() {
        let mut dosing = world.config.dosing.unwrap_or_default();
        if let Some(percent) = stock.limewater {
            dosing.limewater = 0.01 * percent;
        }
        if let Some(dkh) = stock.two_part {
            dosing.two_part_dkh_per_day = dkh;
        }
        reef_core::worker::Tweak::Dosing(dosing).apply(&mut world);
    }
    if let Some(lph) = stock.skimmer {
        reef_core::worker::Tweak::SkimmerLph(lph).apply(&mut world);
    }
    if let Some(lph) = stock.surface_skimmer {
        reef_core::worker::Tweak::SurfaceSkimmerLph(lph).apply(&mut world);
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
    if let Some(flux) = stock.lamp {
        world.set_lamp_spectrum(flux);
    }
    world.config.mat_corals.zoanthus_mixed |= stock.zoanthus_mixed;
    if let Some(cm) = stock.leather_cm {
        reef_core::worker::Tweak::LeatherCm(cm).apply(&mut world);
    }
    for (entry, n) in STOCK.iter().zip(stock.counts.0) {
        if let Some(n) = n {
            entry.kind.set(&mut world, n);
        }
    }
    println!(
        "  Baked in {:.2}s: {} rock pieces, {} patches, open sand = {:.1}%",
        t0.elapsed().as_secs_f32(),
        world.baked.field.pieces.len(),
        world.baked.patches.len(),
        world.baked.total_open_sand_fraction * 100.0
    );
    println!(
        "  Flow (LBM+Darcy): water mean={:.3} m/s, max={:.3} m/s, bed_P_std={:.3} Pa, Darcy mean={:.2e} m/s",
        world.flow.mean_speed_ms,
        world.flow.max_speed_ms,
        world.flow.bed_pressure_std_pa,
        world.darcy.mean_vp_ms
    );
    println!(
        "  Light (5-band MC PAR): mean rock={:.1}, mean sand={:.1} umol/m^2/s",
        world.light.mean_rock_par, world.light.mean_sand_par
    );

    fs::create_dir_all(&out).expect("create output directory");

    let step_s = if days <= 2.0 {
        1800.0_f32
    } else {
        ReefWorld::MACRO_STEP_S
    };
    let n_steps = ((days * 86_400.0) / step_s).round().max(1.0) as usize;
    let mut csv = BufWriter::new(File::create(out.join("telemetry.csv")).expect("create csv"));

    let mut last_t = None;
    for _ in 0..n_steps {
        let w = world.step_seconds(step_s);
        let row = telemetry_columns(&w);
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
        println!(
            "  Day {:.1}: T={:.2} C | O2={:.2} mg/L | pH={:.2} | Alk={:.2} dKH | Ca={:.0} mg/L | TAN={:.3} | NO2={:.3} | NO3={:.2} mg/L",
            days,
            w.thermal.mean_water_temp_c,
            w.chem.o2_mg_l,
            w.chem.ph,
            w.chem.ta_dkh,
            w.chem.ca_mg_l,
            w.chem.tan_mg_l,
            w.chem.no2_mg_l,
            w.chem.no3_mg_l,
        );
        println!(
            "  Plenum: O2={:.2} mg/L | pH={:.2} | Max Sand H2S={:.3} mg/L | Arag dissolved={:.3} mmol",
            w.chem.plenum_o2_mg_l,
            w.chem.plenum_ph,
            w.chem.sand_max_h2s_mg_l,
            world.sand_chem.cumulative_arag_dissolved_mol * 1000.0,
        );
        println!(
            "  CCA Cover: Rock={:.1}% (Pink {:.1}%, Purple {:.1}%, Burgundy {:.1}%) | Back Glass={:.1}% | Health={:.0}%",
            w.cca.rock_total_cover_pct,
            w.cca.rock_pink_pct,
            w.cca.rock_purple_pct,
            w.cca.rock_burgundy_pct,
            w.cca.back_glass_cover_pct,
            w.cca.mean_health * 100.0,
        );
        println!(
            "  Phase 3 Ecology: Feed={:.2} g/d | Detritus={:.2} g/m2 | Si={:.1} uM | Diatom={:.1}% Turf={:.1}% Hair={:.1} g/m2 Cyano={:.1}% | Pods={:.2} Infauna={:.2} (Db={:.2}e-9) | Snails={}T+{}C+{}S+{}D+{}N Hermit crabs={} Collonista={}",
            w.ecology.daily_feed_grams,
            w.ecology.mean_detritus_g_m2,
            w.ecology.silicate_umol_l,
            w.ecology.diatom_cover_pct,
            w.ecology.turf_cover_pct,
            w.ecology.hair_algae_g_m2,
            w.ecology.cyano_cover_pct,
            w.ecology.mean_pods_density,
            w.ecology.mean_infauna_density,
            w.ecology.mean_bioturbation_e9,
            w.ecology.trochus_alive,
            w.ecology.cerith_alive,
            w.ecology.stomatella_alive,
            w.ecology.columbella_alive,
            w.ecology.nassarius_alive,
            w.ecology.hermit_crabs_alive,
            w.ecology.collonista_alive,
        );
        for (k, species) in reef_core::SnailSpecies::ALL.into_iter().enumerate() {
            if w.ecology.snail_condition[k] > 0.0 || w.ecology.snails_died[k] > 0 {
                println!(
                    "  {}: condition {:.2} | {} born, {} died",
                    species.traits().name,
                    w.ecology.snail_condition[k],
                    w.ecology.snails_born[k],
                    w.ecology.snails_died[k],
                );
            }
        }
        println!(
            "  Sand surface: change {:.2} mm rms (max {:.1} mm) | fines {:.1}% top, {:.1}% below | steepest {:.0} deg | peak bed shear {:.3} Pa",
            w.sand.change_rms_mm,
            w.sand.change_max_mm,
            w.sand.surface_fines_pct,
            w.sand.substrate_fines_pct,
            w.sand.max_slope_deg,
            w.sand.max_bed_shear_pa,
        );
        if w.macroalga.branches > 0 {
            println!(
                "  Sargassum: {} plants | {:.1} cm | {:.2} g dry | {} branches | {:+.1} %/day | N={:.2}% P={:.3}% of dry mass",
                w.macroalga.plants,
                w.macroalga.length_cm,
                w.macroalga.dry_g,
                w.macroalga.branches,
                w.macroalga.growth_pct_day,
                w.macroalga.n_pct,
                w.macroalga.p_pct,
            );
        }
        if w.urchins.alive > 0 {
            println!(
                "  Collector urchins: {} | largest {:.1} mm | condition {:.2} | {:.2} g Sargassum eaten",
                w.urchins.alive,
                w.urchins.diameter_mm,
                w.urchins.condition,
                w.urchins.browsed_g,
            );
        }
        let [xenia, briareum, zoanthus, ..] = &w.mat_corals;
        if xenia.heads > 0 {
            println!(
                "  Xenia: {} heads, {:.0} polyps over {:.0} cm2 | {:.0} beats/min | condition {:.2}, symbionts {:.2}",
                xenia.heads,
                xenia.polyps,
                xenia.cover_cm2,
                xenia.beats,
                xenia.condition,
                xenia.symbionts,
            );
        }
        if briareum.heads > 0 {
            println!(
                "  Briareum: {} pads, {:.0} polyps over {:.0} cm2 | {:.1} g of lime | condition {:.2}, symbionts {:.2}",
                briareum.heads,
                briareum.polyps,
                briareum.cover_cm2,
                briareum.lime_g,
                briareum.condition,
                briareum.symbionts,
            );
        }
        if zoanthus.heads > 0 {
            println!(
                "  Zoanthus: {} polyps over {:.0} cm2 | condition {:.2}, symbionts {:.2}",
                zoanthus.heads, zoanthus.cover_cm2, zoanthus.condition, zoanthus.symbionts,
            );
        }
        for (species, q) in MatSpecies::ALL.iter().zip(&w.mat_corals).skip(3) {
            if q.heads == 0 {
                continue;
            }
            if let Form::Leather(_) = species.traits().form {
                println!(
                    "  {}: {} colonies, {:.1} cm wide on average | {:.1} g of lime | condition {:.2}, symbionts {:.2}",
                    species.traits().name,
                    q.heads,
                    q.mean_width_cm(),
                    q.lime_g,
                    q.condition,
                    q.symbionts,
                );
            } else {
                println!(
                    "  {}: {} mushrooms, {:.0} cm2 of discs over {:.0} cm2 | condition {:.2}, symbionts {:.2}",
                    species.traits().name,
                    q.heads,
                    q.polyps,
                    q.cover_cm2,
                    q.condition,
                    q.symbionts,
                );
            }
        }
        for (species, c) in StonySpecies::ALL.iter().zip(&w.corals) {
            let name = species.traits().name;
            if c.alive == 0 {
                continue;
            }
            println!(
                "  {name}: {} | tallest {:.1} cm, widest {:.1} cm, {} branches | {:.0} cm2 alive, {:.0}% bare, {:.1} g of skeleton, {:.2} mg/cm2/day | condition {:.2}, symbionts {:.2}",
                c.alive,
                c.height_cm,
                c.width_cm,
                c.branches,
                c.area_cm2,
                100.0 * c.bare,
                c.skeleton_g,
                c.calcification,
                c.condition,
                c.symbionts,
            );
        }
        if w.cucumbers.alive > 0 {
            println!(
                "  Sea cucumbers: {} | largest {:.1} cm, {:.1} g | condition {:.2} | {:.2} kg of sand eaten, {:.2} g dissolved",
                w.cucumbers.alive,
                w.cucumbers.length_cm,
                w.cucumbers.fresh_g,
                w.cucumbers.condition,
                w.cucumbers.sand_kg,
                w.cucumbers.dissolved_g,
            );
        }
        for (q, species) in w.fishes.iter().zip(reef_core::FishSpecies::ALL) {
            if q.alive + q.died() as usize > 0 {
                println!(
                    "  {}: {} | largest {:.1} mm, {:.2} g | condition {:.2} | {:.2} g eaten, cleaned {} times, {} starved, {} suffocated, {} breathing hard, {} gasping",
                    species.traits().name, q.alive, q.length_mm, q.fresh_g, q.condition,
                    q.eaten_g, q.cleanings, q.starved, q.suffocated, q.labouring, q.gasping,
                );
            }
        }
        for (q, species) in w.shrimps.iter().zip(reef_core::ShrimpSpecies::ALL) {
            if q.alive + (q.starved + q.killed) as usize > 0 {
                println!(
                    "  {}: {} | largest {:.1} mm | condition {:.2} | {} with eggs, {} larvae hatched, {} molts, {} snails eaten | {} starved, {} killed",
                    species.traits().name, q.alive, q.length_mm, q.condition, q.with_eggs,
                    q.larvae, q.molts, q.snails_eaten, q.starved, q.killed,
                );
            }
        }
    }

    let toml_str = toml::to_string_pretty(&world.whole_config()).expect("serialize tank.toml");
    fs::write(out.join("tank.toml"), toml_str).expect("write tank.toml");
    save_checkpoint(&world, out.join("state.reef")).expect("save state.reef");
    export_vtk_bundle(&world, &out).expect("export VTK XML bundle");

    println!(
        "Exported tank.toml, state.reef, telemetry.csv, and VTK XML (.vti/.vtu/.vtp) to {:?} in {:.2}s.",
        out,
        t0.elapsed().as_secs_f32()
    );
}

/// Name and value of every column of `telemetry.csv`. Append new ones, so that older files still
/// line up.
fn telemetry_columns(w: &WorldTelemetry) -> Vec<(String, String)> {
    let mut columns = Vec::new();
    let mut late = Vec::new();
    let mut add = |name: &str, value: String| columns.push((name.to_string(), value));
    let [stylophora, hystrix, montipora, more @ ..] = &w.corals;
    let [xenia, briareum, zoanthus, mushrooms @ .., sarcophyton, lobophytum, sinularia, tree_sinularia] =
        &w.mat_corals;
    add("sim_day", format!("{:.3}", w.thermal.sim_time_s / 86_400.0));
    add("hour_of_day", format!("{:.2}", w.thermal.hour_of_day));
    add("temp_c", format!("{:.2}", w.thermal.mean_water_temp_c));
    add("o2_mg_l", format!("{:.3}", w.chem.o2_mg_l));
    add("ph", format!("{:.3}", w.chem.ph));
    add("omega_arag", format!("{:.3}", w.chem.omega_arag));
    add("ta_dkh", format!("{:.2}", w.chem.ta_dkh));
    add("ca_mg_l", format!("{:.1}", w.chem.ca_mg_l));
    add("tan_mg_l", format!("{:.4}", w.chem.tan_mg_l));
    add("no2_mg_l", format!("{:.4}", w.chem.no2_mg_l));
    add("no3_mg_l", format!("{:.3}", w.chem.no3_mg_l));
    add("po4_mg_l", format!("{:.4}", w.chem.po4_mg_l));
    add("plenum_o2_mg_l", format!("{:.3}", w.chem.plenum_o2_mg_l));
    add("plenum_ph", format!("{:.3}", w.chem.plenum_ph));
    add(
        "sand_max_h2s_mg_l",
        format!("{:.4}", w.chem.sand_max_h2s_mg_l),
    );
    add("cca_rock_pct", format!("{:.2}", w.cca.rock_total_cover_pct));
    add("cca_pink_pct", format!("{:.2}", w.cca.rock_pink_pct));
    add("cca_purple_pct", format!("{:.2}", w.cca.rock_purple_pct));
    add(
        "cca_burgundy_pct",
        format!("{:.2}", w.cca.rock_burgundy_pct),
    );
    add(
        "cca_back_glass_pct",
        format!("{:.2}", w.cca.back_glass_cover_pct),
    );
    add(
        "detritus_g_m2",
        format!("{:.3}", w.ecology.mean_detritus_g_m2),
    );
    add(
        "silicate_umol_l",
        format!("{:.2}", w.ecology.silicate_umol_l),
    );
    add("diatom_pct", format!("{:.2}", w.ecology.diatom_cover_pct));
    add("turf_pct", format!("{:.2}", w.ecology.turf_cover_pct));
    add("cyano_pct", format!("{:.2}", w.ecology.cyano_cover_pct));
    add(
        "hair_algae_g_m2",
        format!("{:.3}", w.ecology.hair_algae_g_m2),
    );
    add(
        "pods_density",
        format!("{:.3}", w.ecology.mean_pods_density),
    );
    add(
        "infauna_density",
        format!("{:.3}", w.ecology.mean_infauna_density),
    );
    add(
        "bioturb_e9",
        format!("{:.2}", w.ecology.mean_bioturbation_e9),
    );
    add("trochus_n", w.ecology.trochus_alive.to_string());
    add("cerith_n", w.ecology.cerith_alive.to_string());
    add("sand_change_rms_mm", format!("{:.3}", w.sand.change_rms_mm));
    add("sand_change_max_mm", format!("{:.2}", w.sand.change_max_mm));
    add(
        "sand_surface_fines_pct",
        format!("{:.2}", w.sand.surface_fines_pct),
    );
    add(
        "sand_substrate_fines_pct",
        format!("{:.2}", w.sand.substrate_fines_pct),
    );
    add("sand_max_slope_deg", format!("{:.1}", w.sand.max_slope_deg));
    add("sargassum_dry_g", format!("{:.3}", w.macroalga.dry_g));
    add(
        "sargassum_length_cm",
        format!("{:.1}", w.macroalga.length_cm),
    );
    add("sargassum_n_pct", format!("{:.2}", w.macroalga.n_pct));
    add("sargassum_p_pct", format!("{:.3}", w.macroalga.p_pct));
    add("sargassum_plants", w.macroalga.plants.to_string());
    add("urchins", w.urchins.alive.to_string());
    add(
        "urchin_diameter_mm",
        format!("{:.1}", w.urchins.diameter_mm),
    );
    add("urchin_condition", format!("{:.3}", w.urchins.condition));
    add("cucumbers", w.cucumbers.alive.to_string());
    add(
        "cucumber_length_cm",
        format!("{:.2}", w.cucumbers.length_cm),
    );
    add(
        "cucumber_condition",
        format!("{:.3}", w.cucumbers.condition),
    );
    add("cucumber_sand_kg", format!("{:.4}", w.cucumbers.sand_kg));
    add("corals", stylophora.alive.to_string());
    add("coral_height_cm", format!("{:.2}", stylophora.height_cm));
    add("coral_area_cm2", format!("{:.1}", stylophora.area_cm2));
    add("coral_skeleton_g", format!("{:.2}", stylophora.skeleton_g));
    add(
        "coral_calcification_mg_cm2_d",
        format!("{:.3}", stylophora.calcification),
    );
    add("coral_condition", format!("{:.3}", stylophora.condition));
    add("coral_symbionts", format!("{:.3}", stylophora.symbionts));
    add("xenia_heads", xenia.heads.to_string());
    add("xenia_polyps", format!("{:.0}", xenia.polyps));
    add("xenia_cover_cm2", format!("{:.0}", xenia.cover_cm2));
    add("xenia_beats_per_min", format!("{:.1}", xenia.beats));
    add("xenia_condition", format!("{:.3}", xenia.condition));
    add("briareum_pads", briareum.heads.to_string());
    add("briareum_polyps", format!("{:.0}", briareum.polyps));
    add("briareum_cover_cm2", format!("{:.0}", briareum.cover_cm2));
    add("briareum_lime_g", format!("{:.2}", briareum.lime_g));
    add("briareum_condition", format!("{:.3}", briareum.condition));
    add("zoanthus_polyps", zoanthus.heads.to_string());
    add("zoanthus_cover_cm2", format!("{:.0}", zoanthus.cover_cm2));
    add("zoanthus_condition", format!("{:.3}", zoanthus.condition));
    for (q, name) in mushrooms.iter().zip(["discosoma", "rhodactis", "ricordea"]) {
        add(&format!("{name}_n"), q.heads.to_string());
        add(&format!("{name}_disc_cm2"), format!("{:.1}", q.polyps));
        add(&format!("{name}_condition"), format!("{:.3}", q.condition));
    }
    add("hystrix", hystrix.alive.to_string());
    add("hystrix_height_cm", format!("{:.2}", hystrix.height_cm));
    add("hystrix_area_cm2", format!("{:.1}", hystrix.area_cm2));
    add("hystrix_skeleton_g", format!("{:.2}", hystrix.skeleton_g));
    add(
        "hystrix_calcification_mg_cm2_d",
        format!("{:.3}", hystrix.calcification),
    );
    add("hystrix_condition", format!("{:.3}", hystrix.condition));
    add("montipora", montipora.alive.to_string());
    add("montipora_width_cm", format!("{:.2}", montipora.width_cm));
    add("montipora_area_cm2", format!("{:.1}", montipora.area_cm2));
    add(
        "montipora_skeleton_g",
        format!("{:.2}", montipora.skeleton_g),
    );
    add(
        "montipora_calcification_mg_cm2_d",
        format!("{:.3}", montipora.calcification),
    );
    add("montipora_condition", format!("{:.3}", montipora.condition));
    add("stomatella_n", w.ecology.stomatella_alive.to_string());
    add(
        "trochus_condition",
        format!("{:.3}", w.ecology.snail_condition[0]),
    );
    add("trochus_born", w.ecology.snails_born[0].to_string());
    add("trochus_died", w.ecology.snails_died[0].to_string());
    add(
        "cerith_condition",
        format!("{:.3}", w.ecology.snail_condition[1]),
    );
    add("cerith_born", w.ecology.snails_born[1].to_string());
    add("cerith_died", w.ecology.snails_died[1].to_string());
    add(
        "stomatella_condition",
        format!("{:.3}", w.ecology.snail_condition[2]),
    );
    add("stomatella_born", w.ecology.snails_born[2].to_string());
    add("stomatella_died", w.ecology.snails_died[2].to_string());
    add("columbella_n", w.ecology.columbella_alive.to_string());
    add(
        "columbella_condition",
        format!("{:.3}", w.ecology.snail_condition[3]),
    );
    add("columbella_born", w.ecology.snails_born[3].to_string());
    add("columbella_died", w.ecology.snails_died[3].to_string());
    add("nassarius_n", w.ecology.nassarius_alive.to_string());
    add(
        "nassarius_condition",
        format!("{:.3}", w.ecology.snail_condition[4]),
    );
    add("nassarius_died", w.ecology.snails_died[4].to_string());
    add("hermit_crab_n", w.ecology.hermit_crabs_alive.to_string());
    add(
        "hermit_crab_condition",
        format!("{:.3}", w.ecology.snail_condition[5]),
    );
    add("collonista_n", w.ecology.collonista_alive.to_string());
    add(
        "collonista_condition",
        format!("{:.3}", w.ecology.snail_condition[6]),
    );
    add("collonista_born", w.ecology.snails_born[6].to_string());
    add("collonista_died", w.ecology.snails_died[6].to_string());
    add("hermit_crab_died", w.ecology.snails_died[5].to_string());
    for (q, name) in w.shrimps.iter().zip(["cleaner", "fire", "peppermint"]) {
        add(&format!("{name}_shrimp_n"), q.alive.to_string());
        add(
            &format!("{name}_shrimp_length_mm"),
            format!("{:.1}", q.length_mm),
        );
        add(
            &format!("{name}_shrimp_condition"),
            format!("{:.2}", q.condition),
        );
        add(
            &format!("{name}_shrimp_snails_eaten"),
            q.snails_eaten.to_string(),
        );
    }
    let names = [
        "firefish",
        "yellow_tang",
        "purple_tang",
        "clownfish",
        "anthias",
        "cardinalfish",
        "six_line_wrasse",
    ];
    for (q, name) in w.fishes.iter().zip(names) {
        add(&format!("{name}_n"), q.alive.to_string());
        add(&format!("{name}_length_mm"), format!("{:.1}", q.length_mm));
        add(&format!("{name}_condition"), format!("{:.2}", q.condition));
        add(&format!("{name}_eaten_g"), format!("{:.3}", q.eaten_g));
    }
    for (place, shares) in [("rock", w.bacteria.rock), ("sand", w.bacteria.sand)] {
        for (guild, share) in ["decomposers", "ammonium", "nitrite", "anaerobes"]
            .iter()
            .zip(shares)
        {
            late.push((format!("{place}_{guild}_bacteria"), format!("{share:.4}")));
        }
    }
    let (tubes, acropora) = more.split_at(6);
    stony_columns(tubes, &StonySpecies::ALL[3..9], &mut add);
    for (q, name) in [
        (sarcophyton, "sarcophyton"),
        (lobophytum, "lobophytum"),
        (sinularia, "sinularia"),
        (tree_sinularia, "tree_sinularia"),
    ] {
        add(&format!("{name}_n"), q.heads.to_string());
        add(
            &format!("{name}_width_cm"),
            format!("{:.2}", q.mean_width_cm()),
        );
        add(&format!("{name}_condition"), format!("{:.3}", q.condition));
    }
    stony_columns(acropora, &StonySpecies::ALL[9..], &mut add);
    columns.extend(late);
    columns
}

fn stony_columns(
    corals: &[CoralTelemetry],
    species: &[StonySpecies],
    add: &mut impl FnMut(&str, String),
) {
    for (c, species) in corals.iter().zip(species) {
        let name = species.traits().name.to_lowercase().replace(' ', "_");
        add(&name, c.alive.to_string());
        add(&format!("{name}_height_cm"), format!("{:.2}", c.height_cm));
        add(&format!("{name}_area_cm2"), format!("{:.1}", c.area_cm2));
        add(
            &format!("{name}_skeleton_g"),
            format!("{:.2}", c.skeleton_g),
        );
        add(
            &format!("{name}_calcification_mg_cm2_d"),
            format!("{:.3}", c.calcification),
        );
        add(&format!("{name}_condition"), format!("{:.3}", c.condition));
    }
}

/// Independent parts of `reef-cli verify`, so CI can run them as parallel jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum VerifyGroup {
    /// Everything (default).
    All,
    /// Aquascape presets keep the Jaubert open-sand rule.
    Presets,
    /// Healthy 60-day startup vs high-flow breakdown, diurnal swing, checkpoint round-trip.
    Jaubert,
    /// Fine clogged sand with organic overload turns sulfidic.
    Clogged,
    /// Snail grazing and low-flow detrital cyano.
    Ecology,
}

/// Build and run one scenario.
fn run_scenario(
    cfg: TankConfig,
    days: f32,
    flow_opts: FlowSolveOptions,
    light_opts: LightSolveOptions,
    tweak: impl FnOnce(&mut ReefWorld),
) -> (ReefWorld, reef_core::WorldTelemetry) {
    let mut w = ReefWorld::build(cfg, flow_opts, light_opts);
    tweak(&mut w);
    let t = w.step_days(days);
    (w, t)
}

fn run_verification(group: VerifyGroup) {
    let t0 = Instant::now();
    let run = |g: VerifyGroup| group == VerifyGroup::All || group == g;
    println!(
        "Running Phase 0-3 physics, percolation, biogeochemistry, CCA & ecology verification ({:?})...",
        group
    );

    // 1. All 3 aquascape presets satisfy Jaubert open-sand rule (>= 60%)
    if run(VerifyGroup::Presets) {
        verify_presets();
    }

    // The bed scenarios need the pressure on the sand to have settled, so no shortened solve
    let flow_opts = FlowSolveOptions::default();
    let light_opts = LightSolveOptions {
        direct_samples: 12,
        bounce_samples: 16,
        volume_samples: 6,
        ..Default::default()
    };

    // Scenarios are independent worlds: run them side by side (about 1.6x the throughput of
    // running them one after another on 4 cores).
    std::thread::scope(|sc| {
        let mut jobs = Vec::new();
        if run(VerifyGroup::Jaubert) {
            jobs.push(sc.spawn(move || verify_jaubert(flow_opts, light_opts)));
        }
        if run(VerifyGroup::Clogged) {
            jobs.push(sc.spawn(move || verify_clogged(flow_opts, light_opts)));
        }
        if run(VerifyGroup::Ecology) {
            jobs.push(sc.spawn(move || verify_ecology(flow_opts, light_opts)));
        }
        for j in jobs {
            if let Err(e) = j.join() {
                std::panic::resume_unwind(e);
            }
        }
    });

    println!("All checks passed in {:.2}s!", t0.elapsed().as_secs_f32());
}

fn verify_presets() {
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
        assert!(baked.total_open_sand_fraction >= 0.60);
        println!(
            "  [OK] Preset {:?}: {} patches, {:.1}% open sand",
            preset,
            baked.patches.len(),
            baked.total_open_sand_fraction * 100.0
        );
    }
}

fn verify_jaubert(flow_opts: FlowSolveOptions, light_opts: LightSolveOptions) {
    // 2. Healthy 60-day Jaubert startup (default pumps)
    // 3. Aggressive downward flow breakdown (2200 L/h aimed downward -> flushes O2 into sand bed!)
    let mut cfg_blast = TankConfig::default();
    cfg_blast.pumps.truncate(1);
    cfg_blast.pumps[0].flow_rate_lph = 2200.0;
    cfg_blast.pumps[0].nozzle_radius_m = 0.015; // a pump this big has a wider outlet
    cfg_blast.pumps[0].aim_dir = [0.75, -0.58, 0.32];
    let ((mut w_healthy, t_healthy), (w_blast, t_blast)) = std::thread::scope(|sc| {
        let h = sc.spawn(move || {
            run_scenario(TankConfig::default(), 60.0, flow_opts, light_opts, |_| {})
        });
        let b = sc.spawn(move || run_scenario(cfg_blast, 60.0, flow_opts, light_opts, |_| {}));
        (h.join().unwrap(), b.join().unwrap())
    });
    println!(
        "  [Healthy 60d] O2={:.2}->Plenum {:.2} mg/L, pH={:.2}->Plenum {:.2}, Alk={:.2} dKH, TAN={:.3}, NO3={:.2} mg/L, Arag={:.3} mmol, CCA Rock={:.1}% (Back Glass={:.1}%)",
        t_healthy.chem.o2_mg_l,
        t_healthy.chem.plenum_o2_mg_l,
        t_healthy.chem.ph,
        t_healthy.chem.plenum_ph,
        t_healthy.chem.ta_dkh,
        t_healthy.chem.tan_mg_l,
        t_healthy.chem.no3_mg_l,
        w_healthy.sand_chem.cumulative_arag_dissolved_mol * 1000.0,
        t_healthy.cca.rock_total_cover_pct,
        t_healthy.cca.back_glass_cover_pct
    );
    assert!(w_healthy.flow.mass_drift_rel < 0.01);
    // Without fish or corals little feeds the bed, so its plenum keeps more oxygen than Jaubert's
    // 0.5 to 1.5 mg/L, which stocked tanks reach (docs/sources/sand-bed.md)
    assert!(t_healthy.chem.plenum_o2_mg_l < t_healthy.chem.o2_mg_l * 0.5);
    // 0.14 in this nearly empty tank, where little rots in the bed (0.16 before mats needed iron)
    assert!(t_healthy.chem.plenum_ph < t_healthy.chem.ph - 0.10);
    assert!(w_healthy.sand_chem.cumulative_arag_dissolved_mol > 0.0);
    // From 0.35% on the first day. How far it spreads in 60 days without fish hangs on what little
    // nitrogen there is, for which turf needs far less than coralline does
    assert!(t_healthy.cca.rock_total_cover_pct > 3.0);
    assert!(t_healthy.cca.rock_purple_pct > 1.0 && t_healthy.cca.rock_burgundy_pct > 0.2);

    assert!(w_blast.flow.bed_pressure_std_pa > w_healthy.flow.bed_pressure_std_pa * 3.0);
    assert!(w_blast.darcy.mean_vp_ms > w_healthy.darcy.mean_vp_ms * 3.0);
    assert!(
        t_blast.chem.plenum_o2_mg_l > t_healthy.chem.plenum_o2_mg_l,
        "Over-flushed bed must push more O2 into plenum"
    );
    println!(
        "  [OK] High-Flow Breakdown (2200 L/h down): bed_P_std={:.2} Pa, Plenum O2={:.2} mg/L, NO3={:.2} mg/L (vs healthy {:.2} mg/L)",
        w_blast.flow.bed_pressure_std_pa,
        t_blast.chem.plenum_o2_mg_l,
        t_blast.chem.no3_mg_l,
        t_healthy.chem.no3_mg_l
    );

    // 5. Diurnal 24-hour O2 & pH oscillation on matured CCA tank + snapshot round-trip
    let mut min_o2 = f32::INFINITY;
    let mut max_o2 = f32::NEG_INFINITY;
    let mut min_ph = f32::INFINITY;
    let mut max_ph = f32::NEG_INFINITY;
    for _ in 0..24 {
        let wt = w_healthy.step_seconds(3600.0);
        min_o2 = min_o2.min(wt.chem.o2_mg_l);
        max_o2 = max_o2.max(wt.chem.o2_mg_l);
        min_ph = min_ph.min(wt.chem.ph);
        max_ph = max_ph.max(wt.chem.ph);
    }
    assert!(
        max_o2 > min_o2 + 0.005,
        "Expected measurable diurnal O2 swing: [{:.4}..{:.4}]",
        min_o2,
        max_o2
    );
    assert!(
        max_ph > min_ph + 0.0002,
        "Expected positive diurnal pH swing from CCA-only tank: [{:.4}..{:.4}]",
        min_ph,
        max_ph
    );

    let tmp_snap = std::env::temp_dir().join("reef_verify_test.reef");
    save_checkpoint(&w_healthy, &tmp_snap).expect("save checkpoint");
    let mut loaded = load_checkpoint(&tmp_snap).expect("load checkpoint");
    let _ = fs::remove_file(&tmp_snap);
    let a = w_healthy.clone().step_seconds(3600.0);
    let b = loaded.step_seconds(3600.0);
    assert_eq!(
        (a.chem.ph, a.chem.o2_mg_l, a.chem.no3_mg_l),
        (b.chem.ph, b.chem.o2_mg_l, b.chem.no3_mg_l),
        "Resumed checkpoint must continue exactly like the saved world"
    );

    println!(
        "  [OK] Diurnal CCA Swing: O2 [{:.2}..{:.2}] mg/L, pH [{:.3}..{:.3}]",
        min_o2, max_o2, min_ph, max_ph,
    );
}

fn verify_clogged(flow_opts: FlowSolveOptions, light_opts: LightSolveOptions) {
    // 4. Fine clogged sand + organic overload -> strictly anoxic H2S breakdown sentinel!
    let mut cfg_clogged = TankConfig::default();
    cfg_clogged.bed.grain_diameter_mm = 0.35; // fine sand -> ~100x lower permeability!
    cfg_clogged.set_total_flow_lph(120.0);
    let (_, t_clogged) = run_scenario(cfg_clogged, 35.0, flow_opts, light_opts, |w| {
        w.bulk_chem.input_cfg.ambient_doc_mol_per_day = 0.045; // organic overload
    });
    assert!(
        t_clogged.chem.sand_max_h2s_mg_l > 0.2,
        "Fine clogged high-DOC sand must trigger H2S breakdown sentinel, got {:.4} mg/L",
        t_clogged.chem.sand_max_h2s_mg_l
    );
    println!(
        "  [OK] Clogged Fine-Sand Breakdown (0.35mm + high DOC): Max Sand H2S={:.2} mg/L",
        t_clogged.chem.sand_max_h2s_mg_l
    );
}

fn verify_ecology(flow_opts: FlowSolveOptions, light_opts: LightSolveOptions) {
    // 6. Phase 3 Ecological Verification: Grazing Suppression & Low-Flow Detrital Cyano Emergence
    let mut cfg_ungrazed = TankConfig::default();
    cfg_ungrazed.feeding.daily_feed_grams = 0.25;
    cfg_ungrazed.cleanup_crew.trochus_count = 0;
    cfg_ungrazed.cleanup_crew.cerith_count = 0;

    let mut cfg_grazed = TankConfig::default();
    cfg_grazed.feeding.daily_feed_grams = 0.25;
    cfg_grazed.cleanup_crew.trochus_count = 6;
    cfg_grazed.cleanup_crew.cerith_count = 6;

    let mut cfg_stagnant = TankConfig::default();
    cfg_stagnant.set_total_flow_lph(70.0);
    cfg_stagnant.feeding.daily_feed_grams = 0.45;
    cfg_stagnant.cleanup_crew.trochus_count = 0;
    cfg_stagnant.cleanup_crew.cerith_count = 0;

    let ((_, t_ungrazed), (_, t_grazed), (_, t_stagnant)) = std::thread::scope(|sc| {
        let u = sc.spawn(move || run_scenario(cfg_ungrazed, 40.0, flow_opts, light_opts, |_| {}));
        let g = sc.spawn(move || run_scenario(cfg_grazed, 40.0, flow_opts, light_opts, |_| {}));
        let st = sc.spawn(move || run_scenario(cfg_stagnant, 40.0, flow_opts, light_opts, |_| {}));
        (u.join().unwrap(), g.join().unwrap(), st.join().unwrap())
    });

    let alg_ungrazed = t_ungrazed.ecology.diatom_cover_pct + t_ungrazed.ecology.turf_cover_pct;
    let alg_grazed = t_grazed.ecology.diatom_cover_pct + t_grazed.ecology.turf_cover_pct;
    assert!(
        alg_ungrazed > alg_grazed * 1.35 + 1.5,
        "Clean-up crew must suppress lower algae: ungrazed={:.1}% vs grazed={:.1}%",
        alg_ungrazed,
        alg_grazed
    );
    assert!(
        t_grazed.ecology.mean_bioturbation_e9 > 0.4,
        "Meiofauna + Cerith snails must drive measurable sand bioturbation, got {:.2}e-9 m^2/s",
        t_grazed.ecology.mean_bioturbation_e9
    );
    println!(
        "  [OK] Phase 3 Grazing Control (0.25 g/d): Ungrazed Diat+Turf={:.1}% (CCA={:.1}%) vs 6T+6C Snails={:.1}% (CCA={:.1}%, Db={:.2}e-9)",
        alg_ungrazed,
        t_ungrazed.cca.rock_total_cover_pct,
        alg_grazed,
        t_grazed.cca.rock_total_cover_pct,
        t_grazed.ecology.mean_bioturbation_e9,
    );

    assert!(
        t_stagnant.ecology.mean_detritus_g_m2 > t_grazed.ecology.mean_detritus_g_m2 * 1.4,
        "Stagnant overfed tank must accumulate more benthic detritus: stag={:.2} vs grazed={:.2} g/m^2",
        t_stagnant.ecology.mean_detritus_g_m2,
        t_grazed.ecology.mean_detritus_g_m2,
    );
    assert!(
        // Mats grow by a fifth a day at most, and share the ground with turf that nothing grazes here
        t_stagnant.ecology.cyano_cover_pct > t_grazed.ecology.cyano_cover_pct * 1.2,
        "Stagnant overfed dead-zones must favour cyano: stag={:.1}% vs grazed={:.1}%",
        t_stagnant.ecology.cyano_cover_pct,
        t_grazed.ecology.cyano_cover_pct
    );
    println!(
        "  [OK] Phase 3 Dead-Zone Cyano (70 L/h, 0.45 g/d): Detritus={:.2} g/m2 (vs grazed {:.2}), Cyano={:.1}% (vs grazed {:.1}%)",
        t_stagnant.ecology.mean_detritus_g_m2,
        t_grazed.ecology.mean_detritus_g_m2,
        t_stagnant.ecology.cyano_cover_pct,
        t_grazed.ecology.cyano_cover_pct,
    );
}
