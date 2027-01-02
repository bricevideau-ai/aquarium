//! Core reef tank simulation engine (Phase 0-3: Flow, 5-Band Light, Thermal, Jaubert Percolation,
//! 11-Species Marine Biogeochemistry, 3-Morphotype CCA, Detritus, Lower Algae, Microfauna & Grazing Snails).

pub mod bed_shape;
pub mod burrow;
pub mod cca;
pub mod chemistry;
pub mod config;
pub mod coral;
pub mod coral_axial;
pub mod coral_dome;
pub mod coral_sheet;
mod coral_tissue;
mod coral_traits;
pub mod coral_tubes;
pub mod cucumber;
pub mod current;
pub mod ecology;
pub mod fish;
mod fish_chart;
mod fish_home;
pub mod fish_swim;
mod fish_traits;
pub mod flow;
mod hair_algae;
pub mod iron;
pub mod light;
pub mod macroalga;
pub mod mat_coral;
mod mat_coral_traits;
pub mod matter;
mod nearby;
pub mod obstruction;
mod per_species;
pub mod percolation;
pub mod planting;
pub mod pumps;
mod random;
pub mod refugium;
pub mod rockwork;
pub(crate) mod sand_ground;
pub mod sand_star;
pub mod sandbed;
pub mod seaweed;
mod seaweed_traits;
pub mod settled;
pub mod shoal;
pub mod showcase;
pub mod shrimp;
pub mod shrimp_den;
pub mod shrimp_swim;
pub mod skimmer;
pub mod snail_life;
mod snail_traits;
pub mod snapshot;
pub mod stock;
pub mod surface_film;
pub mod thermal;
pub mod threads;
pub mod urchin;
mod vec3;
pub mod water_care;
pub mod wavebox;
pub mod worker;
pub mod world;

pub use cca::{CcaState, CcaTelemetry, CCA_BURGUNDY, CCA_PINK, CCA_PURPLE, N_CCA_MORPHS};
pub use chemistry::{BiogeochemInputConfig, BulkChemState, BulkChemTelemetry};
pub use config::{
    lamp_from_text, CleanupCrewConfig, FeedingConfig, GlassAlgaePolicy, HeldWater,
    LightFixtureConfig, Moonlight, PanePolicy, PhotoperiodConfig, ReadyLamp, ReadyMoon, TankConfig,
    ThermalEvapConfig, WaterLevelMode, READY_LAMPS, READY_MOONS,
};
pub use ecology::{EcologyState, EcologyTelemetry, SnailAgent, SnailSpecies};
pub use fish::{Fish, FishSpecies, FishState, FishTelemetry};
pub use flow::{
    live_flow_setup, solve_flow, solve_quasi_steady_flow, FlowFieldCache, FlowSolveOptions,
    LiveFlowSetup,
};
pub use light::{
    solve_spectral_light, LightFieldCache, LightSolveOptions, BAND_KD_OLIGOTROPHIC, N_BANDS,
};
pub use macroalga::{MacroalgaConfig, MacroalgaState, MacroalgaTelemetry, Sargassum};
pub use obstruction::{FlowUpkeep, WaterShape};
pub use percolation::{
    kozeny_carman_permeability, solve_jaubert_darcy_flow, DarcyFlowCache, SandBedChemState,
};
pub use pumps::{common_cycle_s, read_pumps, PumpConfig, PumpSchedule};
pub use sand_star::{SandStar, SandStarState, SandStarTelemetry};
pub use seaweed::{SeaweedSpecies, SeaweedState, SeaweedTelemetry};
pub use settled::{Settled, SettledSpecies, SettledState, SettledTelemetry};
pub use shrimp::{Shrimp, ShrimpSpecies, ShrimpState, ShrimpTelemetry};
pub use thermal::{ThermalState, ThermalTelemetry};
pub use urchin::{Urchin, UrchinSpecies, UrchinState, UrchinTelemetry};
pub use wavebox::{StandingWave, WaveBoxConfig};
pub use world::{ReefWorld, WorldTelemetry};
