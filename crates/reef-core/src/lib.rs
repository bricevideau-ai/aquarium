//! Core reef tank simulation engine (Phase 0-1: Flow, 5-Band Spectral Light, Thermal/Evap, Snapshots).

pub mod config;
pub mod flow;
pub mod light;
pub mod snapshot;
pub mod thermal;
pub mod world;

pub use config::{
    GlassAlgaePolicy, LightFixtureConfig, PanePolicy, PhotoperiodConfig, PumpConfig, PumpSchedule,
    TankConfig, ThermalEvapConfig, WaterLevelMode,
};
pub use flow::{solve_quasi_steady_flow, FlowFieldCache, FlowSolveOptions};
pub use light::{solve_spectral_light, LightFieldCache, LightSolveOptions, BAND_KD_OLIGOTROPHIC, N_BANDS};
pub use thermal::{ThermalState, ThermalTelemetry};
pub use world::ReefWorld;
