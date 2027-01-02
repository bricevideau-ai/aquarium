//! The options of the command line.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use reef_core::lamp_from_text;
use reef_core::showcase::{Showcase, SHOWCASES};
use reef_core::stock::STOCK;
use reef_procgen::{AquascapeConfig, AquascapePreset, RockAttachment};

/// What a run without options does: seed of the rocks, flow of the pumps together, and simulated time.
const USUAL_SEED: u64 = 42;
const USUAL_FLOW_LPH: f32 = 800.0;
const USUAL_DAYS: f32 = 30.0;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CliPreset {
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
pub struct RockArgs {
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
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Bake procedural aquascape, solve flow/Darcy/light, simulate days, and export VTK/.reef/CSV.
    Run(Box<RunArgs>),
    /// Run the automated Phase 0-3 physics, percolation, chemistry, CCA & ecology verification suite.
    Verify(VerifyArgs),
}

#[derive(clap::Args)]
pub struct VerifyArgs {
    /// Run only one group.
    #[arg(long, value_enum, default_value = "all")]
    pub group: VerifyGroup,
    /// Grow only this tank and save it in the folder of `--tanks`, to be checked later.
    #[arg(long, value_enum, requires = "tanks")]
    pub grow: Option<VerifyTank>,
    /// Check the tanks saved in this folder instead of growing them (CI grows each on a machine of its own).
    #[arg(long, value_name = "FOLDER")]
    pub tanks: Option<PathBuf>,
}

#[derive(clap::Args)]
pub struct RunArgs {
    /// Build a tank laid out by hand after a real one: euphyllia-garden. It brings its own rocks, pumps, lamps, water and corals.
    #[arg(long, value_parser = showcase_named, value_name = "NAME", conflicts_with = "resume")]
    pub tank: Option<&'static str>,
    #[arg(long, value_enum, default_value = "central-bommie")]
    preset: CliPreset,
    #[arg(long, default_value_t = USUAL_SEED)]
    seed: u64,
    /// Combined flow of the pumps in L/h (default 800 L/h, 8.3 tank volumes per hour; stress-test up to 2500 L/h).
    #[arg(long, default_value_t = USUAL_FLOW_LPH)]
    pub flow_lph: f32,
    /// Take the pumps from the `[[pumps]]` of a TOML file, such as the `tank.toml` of an earlier run:
    /// place, aim, flow, outlet and schedule of each. `--flow-lph` is then ignored.
    #[arg(long, value_name = "FILE")]
    pub pumps: Option<PathBuf>,
    /// Let the pumps take turns, each running for so many seconds (1 to 30) at the combined flow; without it both
    /// run all the time (0 makes them do so in a tank that has them take turns).
    #[arg(long, value_name = "SECONDS")]
    pub pump_turns: Option<f32>,
    /// Simulated duration in days (default 30 days for Phase 2 cycling & CCA growth).
    #[arg(long, default_value_t = USUAL_DAYS)]
    pub days: f32,
    /// Enable physical water removal & salinity concentration from evaporation (otherwise ideal ATO).
    #[arg(long, default_value_t = false)]
    pub open_evaporation: bool,
    /// Leave out the coarse window screen halfway down in the sand, which stops a digging goby and snails.
    #[arg(long)]
    pub no_sand_screen: bool,
    /// Leave out the *Sargassum* that a new tank comes with.
    #[arg(long, conflicts_with = "resume")]
    pub no_sargassum: bool,
    /// Start with dry sand and fresh live rock on which some life has died, without animals or food.
    #[arg(long, conflicts_with_all = ["resume", "tank"])]
    pub fresh: bool,
    /// Dry food per day (g); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "G")]
    pub feed: Option<f32>,
    #[command(flatten)]
    pub stock: StockArgs,
    #[command(flatten)]
    rock: RockArgs,
    /// Output directory for `tank.toml`, `state.reef`, `telemetry.csv`, and VTK XML files.
    #[arg(long, default_value = "outputs/demo")]
    pub out: PathBuf,
    /// Continue from a `.reef` checkpoint (e.g. a previous run's `state.reef`) instead of
    /// building a new tank. Preset, seed, rock, flow and evaporation options are then ignored.
    #[arg(long)]
    pub resume: Option<PathBuf>,
}

impl RunArgs {
    /// The rocks that these options ask for.
    pub fn aquascape(&self) -> AquascapeConfig {
        AquascapeConfig {
            seed: self.seed,
            preset: self.preset.into(),
            attachment: self.rock.attachment(),
            ..Default::default()
        }
    }
}

#[derive(clap::Args)]
pub struct StockArgs {
    #[command(flatten)]
    pub counts: Counts,
    /// Dried seaweed (nori) clipped to the glass for snails, urchins and tangs (g/day); with `--resume`, left as it is unless given.
    #[arg(long)]
    pub nori: Option<f32>,
    /// Scrape the back glass clean every so many days (0 = never); with `--resume`, left as it is unless given.
    #[arg(long)]
    pub scrape_glass: Option<f32>,
    /// Wipe the panes kept clean every so many days, and let algae grow on them in between (0 = always bare); with `--resume`, left as it is unless given.
    #[arg(long)]
    pub wipe_glass: Option<f32>,
    /// Share of the water (%) changed each time, see `--water-change-days`; 0 = none; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "PERCENT")]
    pub water_change: Option<f32>,
    /// Days from one water change to the next.
    #[arg(long, value_name = "DAYS", default_value_t = 7.0)]
    pub water_change_days: f32,
    /// Alkalinity of the new water (dKH): 7 as on a reef, up to 13 for enriched salts.
    #[arg(long, value_name = "DKH", default_value_t = 7.0)]
    pub salt_kh: f32,
    /// Share of the top-off (%) that is saturated limewater; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "PERCENT")]
    pub limewater: Option<f32>,
    /// Alkalinity (dKH) dosed per day, with its calcium; with `--resume`, left as it is unless given.
    #[arg(long, value_name = "DKH")]
    pub two_part: Option<f32>,
    /// Refugium: a second tank of about 30 L with *Sargassum*, lit at night, through which this much water runs (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    pub refugium: Option<f32>,
    /// Protein skimmer: water drawn through it (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    pub skimmer: Option<f32>,
    /// Surface skimmer standing in the tank, which draws in the film on the water and mixes it back (L/h, 0 = none); with `--resume`, left as it is unless given.
    #[arg(long, value_name = "LPH")]
    pub surface_skimmer: Option<f32>,
    /// Lamp: reef-led (the usual one), sun, sun-10m, or its violet, royal blue, cyan, green-yellow and red light in µmol/s, and its UV if it has any; with `--resume`, left as it is unless given.
    #[arg(long, value_parser = lamp_from_text, value_name = "LAMP")]
    pub lamp: Option<([f32; 5], f32)>,
    /// Mix colour forms on each fragment of *Zoanthus* put in.
    #[arg(long)]
    pub zoanthus_mixed: bool,
    /// Width (cm, 3 to 20) of the leather corals put in (*Sarcophyton*, *Lobophytum*, both *Sinularia*).
    #[arg(long, value_parser = clap::value_parser!(f32), value_name = "CM")]
    pub leather_cm: Option<f32>,
}

/// How many of each entry of [`STOCK`] the command line asked for; what is not given stays as it is.
#[derive(Clone, Debug)]
pub struct Counts(pub Vec<Option<usize>>);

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

/// Independent parts of `reef-cli verify`, so CI can run them as parallel jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum VerifyGroup {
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

/// The tanks that `verify` looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum VerifyTank {
    /// The usual tank.
    Healthy,
    /// A large pump aimed at the sand.
    Blast,
    /// Fine sand and too much dissolved food.
    Clogged,
    /// Fed, without snails.
    Ungrazed,
    /// Fed, with snails.
    Grazed,
    /// Overfed, with little flow and no snails.
    Stagnant,
}
