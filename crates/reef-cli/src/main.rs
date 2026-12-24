//! Headless CLI for running Phase 0–2 Jaubert reef simulations, physics & biogeochemistry
//! verification suites, and exporting `.reef` checkpoints, `.csv` telemetry, and VTK XML bundles.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use reef_core::snapshot::{load_checkpoint, save_checkpoint};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig, WaterLevelMode};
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
        #[arg(long, value_enum, default_value = "central-bommie")]
        preset: CliPreset,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Combined flow of the pumps in L/h (default 800 L/h, 8.3 tank volumes per hour; stress-test up to 2500 L/h).
        #[arg(long, default_value_t = 800.0)]
        flow_lph: f32,
        /// Simulated duration in days (default 30 days for Phase 2 cycling & CCA growth).
        #[arg(long, default_value_t = 30.0)]
        days: f32,
        /// Enable physical water removal & salinity concentration from evaporation (otherwise ideal ATO).
        #[arg(long, default_value_t = false)]
        open_evaporation: bool,
        /// *Trochus* snails on the rock and glass (4 in a new tank); with `--resume`, left as they are unless given.
        #[arg(long)]
        trochus: Option<usize>,
        /// Cerith snails on the sand (4 in a new tank); they lay eggs. With `--resume`, left as they are unless given.
        #[arg(long)]
        cerith: Option<usize>,
        /// *Stomatella* snails, which breed around the full moon; with `--resume`, left as they are unless given.
        #[arg(long)]
        stomatella: Option<usize>,
        /// Dove snails (*Columbella*) on rock and glass, small and fast breeding; with `--resume`, left as they are unless given.
        #[arg(long)]
        columbella: Option<usize>,
        /// *Nassarius* snails, scavengers buried in the sand; with `--resume`, left as they are unless given.
        #[arg(long)]
        nassarius: Option<usize>,
        /// Dried seaweed (nori) hung in the tank for the snails (g/day); with `--resume`, left as it is unless given.
        #[arg(long)]
        nori: Option<f32>,
        /// Collector urchins (2 cm across at first) in the tank; with `--resume`, left as they are unless given.
        #[arg(long)]
        urchins: Option<usize>,
        /// Black sea cucumbers (8 cm long at first) on the sand; with `--resume`, left as they are unless given.
        #[arg(long)]
        cucumbers: Option<usize>,
        /// Scarlet cleaner shrimps (*Lysmata amboinensis*, 42 mm long at first); with `--resume`, left as they are unless given.
        #[arg(long)]
        cleaner_shrimps: Option<usize>,
        /// Fire shrimps (*Lysmata debelius*, 38 mm long at first); with `--resume`, left as they are unless given.
        #[arg(long)]
        fire_shrimps: Option<usize>,
        /// Peppermint shrimps (*Lysmata wurdemanni*, 34 mm long at first); with `--resume`, left as they are unless given.
        #[arg(long)]
        peppermint_shrimps: Option<usize>,
        /// Firefish (*Nemateleotris magnifica*, 6 cm long at first; two at most); with `--resume`, left as they are unless given.
        #[arg(long)]
        firefish: Option<usize>,
        /// Colonies of the stony coral *Stylophora pistillata* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        corals: Option<usize>,
        /// Colonies of the needle coral *Seriatopora hystrix*; with `--resume`, left as they are unless given.
        #[arg(long)]
        hystrix: Option<usize>,
        /// Colonies of the plating coral *Montipora capricornis*; with `--resume`, left as they are unless given.
        #[arg(long)]
        montipora: Option<usize>,
        /// Fragments of the pulsing soft coral *Xenia umbellata* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        xenia: Option<usize>,
        /// Fragments of the crust-forming soft coral *Briareum violaceum* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        briareum: Option<usize>,
        /// Fragments (seven polyps each) of the button polyp *Zoanthus sansibaricus* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        zoanthus: Option<usize>,
        /// Mix colour forms on each fragment of *Zoanthus* put in.
        #[arg(long)]
        zoanthus_mixed: bool,
        /// Mushrooms *Discosoma nummiforme* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        discosoma: Option<usize>,
        /// Mushrooms *Rhodactis indosinensis* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        rhodactis: Option<usize>,
        /// Mushrooms *Ricordea florida* on the rock; with `--resume`, left as they are unless given.
        #[arg(long)]
        ricordea: Option<usize>,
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
            preset,
            seed,
            flow_lph,
            days,
            open_evaporation,
            trochus,
            cerith,
            stomatella,
            columbella,
            nassarius,
            nori,
            urchins,
            cucumbers,
            cleaner_shrimps,
            fire_shrimps,
            peppermint_shrimps,
            firefish,
            corals,
            hystrix,
            montipora,
            xenia,
            briareum,
            zoanthus,
            zoanthus_mixed,
            discosoma,
            rhodactis,
            ricordea,
            rock,
            out,
            resume,
        } => run_simulation(
            AquascapeConfig {
                seed,
                preset: preset.into(),
                attachment: rock.attachment(),
                ..Default::default()
            },
            flow_lph,
            days,
            open_evaporation,
            Stock {
                snails: [trochus, cerith, stomatella, columbella, nassarius],
                nori_g_per_day: nori,
                urchins,
                cucumbers,
                shrimps: [cleaner_shrimps, fire_shrimps, peppermint_shrimps],
                fishes: [firefish],
                corals: [corals, hystrix, montipora],
                mats: [xenia, briareum, zoanthus, discosoma, rhodactis, ricordea],
                zoanthus_mixed,
            },
            out,
            resume,
        ),
        Commands::Verify { group } => run_verification(group),
    }
}

/// Animals asked for on the command line; what is not given stays as it is.
struct Stock {
    snails: [Option<usize>; 5],
    nori_g_per_day: Option<f32>,
    urchins: Option<usize>,
    cucumbers: Option<usize>,
    shrimps: [Option<usize>; 3],
    fishes: [Option<usize>; 1],
    corals: [Option<usize>; 3],
    mats: [Option<usize>; 6],
    zoanthus_mixed: bool,
}

fn run_simulation(
    aquascape: AquascapeConfig,
    flow_lph: f32,
    days: f32,
    open_evaporation: bool,
    stock: Stock,
    out: PathBuf,
    resume: Option<PathBuf>,
) {
    let t0 = Instant::now();
    let (preset, seed) = (aquascape.preset, aquascape.seed);
    let mut cfg = TankConfig {
        aquascape,
        ..Default::default()
    };
    cfg.set_total_flow_lph(flow_lph);
    if open_evaporation {
        cfg.thermal.water_level_mode = WaterLevelMode::OpenEvaporation;
    }

    let mut world = if let Some(path) = &resume {
        println!("Resuming tank from checkpoint {:?}...", path);
        let w = load_checkpoint(path).expect("load .reef checkpoint");
        println!("  Resumed at day {:.2}", w.sim_time_s / 86_400.0);
        w
    } else {
        println!(
            "Building 96L Indo-Pacific Jaubert tank (preset={:?}, seed={}, flow={:.0} L/h)...",
            preset, seed, flow_lph
        );
        ReefWorld::build(
            cfg,
            FlowSolveOptions::default(),
            LightSolveOptions::default(),
        )
    };
    for (species, n) in reef_core::SnailSpecies::ALL.into_iter().zip(stock.snails) {
        if let Some(n) = n {
            world.set_snails(species, n);
        }
    }
    if let Some(g) = stock.nori_g_per_day {
        world.set_daily_nori_grams(g);
    }
    if let Some(n) = stock.urchins {
        world.set_urchins(n);
    }
    for (species, n) in reef_core::coral::StonySpecies::ALL
        .into_iter()
        .zip(stock.corals)
    {
        if let Some(n) = n {
            world.set_stony_coral(species, n);
        }
    }
    world.config.mat_corals.zoanthus_mixed |= stock.zoanthus_mixed;
    for (species, n) in reef_core::mat_coral::MatSpecies::ALL
        .into_iter()
        .zip(stock.mats)
    {
        if let Some(n) = n {
            world.set_mat_coral(species, n);
        }
    }
    if let Some(n) = stock.cucumbers {
        world.set_cucumbers(n);
    }
    for (species, n) in reef_core::ShrimpSpecies::ALL.into_iter().zip(stock.shrimps) {
        if let Some(n) = n {
            world.set_shrimps(species, n);
        }
    }
    for (species, n) in reef_core::FishSpecies::ALL.into_iter().zip(stock.fishes) {
        if let Some(n) = n {
            world.set_fishes(species, n);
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
    writeln!(
        csv,
        "sim_day,hour_of_day,temp_c,o2_mg_l,ph,omega_arag,ta_dkh,ca_mg_l,tan_mg_l,no2_mg_l,no3_mg_l,po4_mg_l,plenum_o2_mg_l,plenum_ph,sand_max_h2s_mg_l,cca_rock_pct,cca_pink_pct,cca_purple_pct,cca_burgundy_pct,cca_back_glass_pct,detritus_g_m2,silicate_umol_l,diatom_pct,turf_pct,cyano_pct,pods_density,infauna_density,bioturb_e9,trochus_n,cerith_n,sand_change_rms_mm,sand_change_max_mm,sand_surface_fines_pct,sand_substrate_fines_pct,sand_max_slope_deg,sargassum_dry_g,sargassum_length_cm,sargassum_n_pct,sargassum_p_pct,sargassum_plants,urchins,urchin_diameter_mm,urchin_condition,cucumbers,cucumber_length_cm,cucumber_condition,cucumber_sand_kg,corals,coral_height_cm,coral_area_cm2,coral_skeleton_g,coral_calcification_mg_cm2_d,coral_condition,coral_symbionts,xenia_heads,xenia_polyps,xenia_cover_cm2,xenia_beats_per_min,xenia_condition,briareum_pads,briareum_polyps,briareum_cover_cm2,briareum_lime_g,briareum_condition,zoanthus_polyps,zoanthus_cover_cm2,zoanthus_condition,discosoma_n,discosoma_disc_cm2,discosoma_condition,rhodactis_n,rhodactis_disc_cm2,rhodactis_condition,ricordea_n,ricordea_disc_cm2,ricordea_condition,hystrix,hystrix_height_cm,hystrix_area_cm2,hystrix_skeleton_g,hystrix_calcification_mg_cm2_d,hystrix_condition,montipora,montipora_width_cm,montipora_area_cm2,montipora_skeleton_g,montipora_calcification_mg_cm2_d,montipora_condition,stomatella_n,trochus_condition,trochus_born,trochus_died,cerith_condition,cerith_born,cerith_died,stomatella_condition,stomatella_born,stomatella_died,columbella_n,columbella_condition,columbella_born,columbella_died,nassarius_n,nassarius_condition,nassarius_died,cleaner_shrimp_n,cleaner_shrimp_length_mm,cleaner_shrimp_condition,cleaner_shrimp_snails_eaten,fire_shrimp_n,fire_shrimp_length_mm,fire_shrimp_condition,fire_shrimp_snails_eaten,peppermint_shrimp_n,peppermint_shrimp_length_mm,peppermint_shrimp_condition,peppermint_shrimp_snails_eaten,firefish_n,firefish_length_mm,firefish_condition,firefish_eaten_g"
    )
    .unwrap();

    let mut last_t = None;
    for _ in 0..n_steps {
        let w = world.step_seconds(step_s);
        write!(
            csv,
            "{:.3},{:.2},{:.2},{:.3},{:.3},{:.3},{:.2},{:.1},{:.4},{:.4},{:.3},{:.4},{:.3},{:.3},{:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{:.3},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{:.2},{},{},{:.3},{:.2},{:.2},{:.2},{:.1},{:.3},{:.1},{:.2},{:.3},{},{},{:.1},{:.3},{},{:.2},{:.3},{:.4},{},{:.2},{:.1},{:.2},{:.3},{:.3},{:.3},{},{:.0},{:.0},{:.1},{:.3},{},{:.0},{:.0},{:.2},{:.3},{},{:.0},{:.3},{},{:.1},{:.3},{},{:.1},{:.3},{},{:.1},{:.3},{},{:.2},{:.1},{:.2},{:.3},{:.3},{},{:.2},{:.1},{:.2},{:.3},{:.3},{},{:.3},{},{},{:.3},{},{},{:.3},{},{},{},{:.3},{},{},{},{:.3},{}",
            w.thermal.sim_time_s / 86_400.0,
            w.thermal.hour_of_day,
            w.thermal.mean_water_temp_c,
            w.chem.o2_mg_l,
            w.chem.ph,
            w.chem.omega_arag,
            w.chem.ta_dkh,
            w.chem.ca_mg_l,
            w.chem.tan_mg_l,
            w.chem.no2_mg_l,
            w.chem.no3_mg_l,
            w.chem.po4_mg_l,
            w.chem.plenum_o2_mg_l,
            w.chem.plenum_ph,
            w.chem.sand_max_h2s_mg_l,
            w.cca.rock_total_cover_pct,
            w.cca.rock_pink_pct,
            w.cca.rock_purple_pct,
            w.cca.rock_burgundy_pct,
            w.cca.back_glass_cover_pct,
            w.ecology.mean_detritus_g_m2,
            w.ecology.silicate_umol_l,
            w.ecology.diatom_cover_pct,
            w.ecology.turf_cover_pct,
            w.ecology.cyano_cover_pct,
            w.ecology.mean_pods_density,
            w.ecology.mean_infauna_density,
            w.ecology.mean_bioturbation_e9,
            w.ecology.trochus_alive,
            w.ecology.cerith_alive,
            w.sand.change_rms_mm,
            w.sand.change_max_mm,
            w.sand.surface_fines_pct,
            w.sand.substrate_fines_pct,
            w.sand.max_slope_deg,
            w.macroalga.dry_g,
            w.macroalga.length_cm,
            w.macroalga.n_pct,
            w.macroalga.p_pct,
            w.macroalga.plants,
            w.urchins.alive,
            w.urchins.diameter_mm,
            w.urchins.condition,
            w.cucumbers.alive,
            w.cucumbers.length_cm,
            w.cucumbers.condition,
            w.cucumbers.sand_kg,
            w.stylophora.alive,
            w.stylophora.height_cm,
            w.stylophora.area_cm2,
            w.stylophora.skeleton_g,
            w.stylophora.calcification,
            w.stylophora.condition,
            w.stylophora.symbionts,
            w.xenia.heads,
            w.xenia.polyps,
            w.xenia.cover_cm2,
            w.xenia.beats,
            w.xenia.condition,
            w.briareum.heads,
            w.briareum.polyps,
            w.briareum.cover_cm2,
            w.briareum.lime_g,
            w.briareum.condition,
            w.zoanthus.heads,
            w.zoanthus.cover_cm2,
            w.zoanthus.condition,
            w.mushrooms[0].heads,
            w.mushrooms[0].polyps,
            w.mushrooms[0].condition,
            w.mushrooms[1].heads,
            w.mushrooms[1].polyps,
            w.mushrooms[1].condition,
            w.mushrooms[2].heads,
            w.mushrooms[2].polyps,
            w.mushrooms[2].condition,
            w.seriatopora.alive,
            w.seriatopora.height_cm,
            w.seriatopora.area_cm2,
            w.seriatopora.skeleton_g,
            w.seriatopora.calcification,
            w.seriatopora.condition,
            w.montipora.alive,
            w.montipora.width_cm,
            w.montipora.area_cm2,
            w.montipora.skeleton_g,
            w.montipora.calcification,
            w.montipora.condition,
            w.ecology.stomatella_alive,
            w.ecology.snail_condition[0],
            w.ecology.snails_born[0],
            w.ecology.snails_died[0],
            w.ecology.snail_condition[1],
            w.ecology.snails_born[1],
            w.ecology.snails_died[1],
            w.ecology.snail_condition[2],
            w.ecology.snails_born[2],
            w.ecology.snails_died[2],
            w.ecology.columbella_alive,
            w.ecology.snail_condition[3],
            w.ecology.snails_born[3],
            w.ecology.snails_died[3],
            w.ecology.nassarius_alive,
            w.ecology.snail_condition[4],
            w.ecology.snails_died[4],
        )
        .unwrap();
        for q in &w.shrimps {
            write!(
                csv,
                ",{},{:.1},{:.2},{}",
                q.alive, q.length_mm, q.condition, q.snails_eaten
            )
            .unwrap();
        }
        for q in &w.fishes {
            write!(
                csv,
                ",{},{:.1},{:.2},{:.3}",
                q.alive, q.length_mm, q.condition, q.eaten_g
            )
            .unwrap();
        }
        writeln!(csv).unwrap();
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
            "  Phase 3 Ecology: Feed={:.2} g/d | Detritus={:.2} g/m2 | Si={:.1} uM | Diatom={:.1}% Turf={:.1}% Cyano={:.1}% | Pods={:.2} Infauna={:.2} (Db={:.2}e-9) | Snails={}T+{}C+{}S+{}D+{}N",
            w.ecology.daily_feed_grams,
            w.ecology.mean_detritus_g_m2,
            w.ecology.silicate_umol_l,
            w.ecology.diatom_cover_pct,
            w.ecology.turf_cover_pct,
            w.ecology.cyano_cover_pct,
            w.ecology.mean_pods_density,
            w.ecology.mean_infauna_density,
            w.ecology.mean_bioturbation_e9,
            w.ecology.trochus_alive,
            w.ecology.cerith_alive,
            w.ecology.stomatella_alive,
            w.ecology.columbella_alive,
            w.ecology.nassarius_alive,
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
        if w.xenia.heads > 0 {
            println!(
                "  Xenia: {} heads, {:.0} polyps over {:.0} cm2 | {:.0} beats/min | condition {:.2}, symbionts {:.2}",
                w.xenia.heads,
                w.xenia.polyps,
                w.xenia.cover_cm2,
                w.xenia.beats,
                w.xenia.condition,
                w.xenia.symbionts,
            );
        }
        if w.briareum.heads > 0 {
            println!(
                "  Briareum: {} pads, {:.0} polyps over {:.0} cm2 | {:.1} g of lime | condition {:.2}, symbionts {:.2}",
                w.briareum.heads,
                w.briareum.polyps,
                w.briareum.cover_cm2,
                w.briareum.lime_g,
                w.briareum.condition,
                w.briareum.symbionts,
            );
        }
        if w.zoanthus.heads > 0 {
            println!(
                "  Zoanthus: {} polyps over {:.0} cm2 | condition {:.2}, symbionts {:.2}",
                w.zoanthus.heads, w.zoanthus.cover_cm2, w.zoanthus.condition, w.zoanthus.symbionts,
            );
        }
        for (species, q) in reef_core::mat_coral::MatSpecies::ALL[3..]
            .iter()
            .zip(&w.mushrooms)
        {
            if q.heads > 0 {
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
        for (name, c) in [
            ("Stylophora", &w.stylophora),
            ("Hystrix", &w.seriatopora),
            ("Montipora", &w.montipora),
        ] {
            if c.alive == 0 {
                continue;
            }
            println!(
                "  {name}: {} | tallest {:.1} cm, widest {:.1} cm, {} branches | {:.0} cm2 alive, {:.1} g of skeleton, {:.2} mg/cm2/day | condition {:.2}, symbionts {:.2}",
                c.alive,
                c.height_cm,
                c.width_cm,
                c.branches,
                c.area_cm2,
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
            if q.alive + q.starved as usize > 0 {
                println!(
                    "  {}: {} | largest {:.1} mm, {:.2} g | condition {:.2} | {:.2} g eaten, cleaned {} times, {} starved",
                    species.traits().name, q.alive, q.length_mm, q.fresh_g, q.condition,
                    q.eaten_g, q.cleanings, q.starved,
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

    let toml_str = toml::to_string_pretty(&world.config).expect("serialize tank.toml");
    fs::write(out.join("tank.toml"), toml_str).expect("write tank.toml");
    save_checkpoint(&world, out.join("state.reef")).expect("save state.reef");
    export_vtk_bundle(&world, &out).expect("export VTK XML bundle");

    println!(
        "Exported tank.toml, state.reef, telemetry.csv, and VTK XML (.vti/.vtu/.vtp) to {:?} in {:.2}s.",
        out,
        t0.elapsed().as_secs_f32()
    );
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
    assert!(t_healthy.chem.plenum_o2_mg_l < t_healthy.chem.o2_mg_l * 0.35);
    assert!(t_healthy.chem.plenum_ph < t_healthy.chem.ph - 0.15);
    assert!(w_healthy.sand_chem.cumulative_arag_dissolved_mol > 0.0);
    assert!(t_healthy.cca.rock_total_cover_pct > 10.0);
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
        t_stagnant.ecology.cyano_cover_pct > t_grazed.ecology.cyano_cover_pct + 1.0,
        "Stagnant overfed dead-zones must trigger cyano bloom: stag={:.1}% vs grazed={:.1}%",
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
