//! Phase 0: Composable procedural Jaubert tank aquascape and Surface Nets geometry/patch baker.

pub mod aquascape;
pub mod config;
pub mod surface_nets;

pub use aquascape::{AquascapeField, SplitMix64};
pub use config::{
    AquascapeConfig, AquascapePreset, JaubertBedConfig, RockArchetype, RockPiece, TankDimensions,
};
pub use surface_nets::{bake_aquascape, BakedAquascape, SurfaceMesh, SurfacePatchGraph};
