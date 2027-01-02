//! Phase 0: Composable procedural Jaubert tank aquascape and Surface Nets geometry/patch baker.

pub mod aquascape;
#[allow(clippy::needless_range_loop)]
pub mod arrange;
pub mod brain;
pub mod calice;
pub mod config;
pub mod cucumber;
pub mod diadema;
#[allow(clippy::needless_range_loop)]
pub mod grain_pack;
pub mod leather;
pub mod loose_sand;
pub mod sand_cover;
mod support;
pub mod surface_nets;
pub mod urchin;

pub use aquascape::{AquascapeField, SplitMix64};
pub use config::{
    AquascapeConfig, AquascapePreset, JaubertBedConfig, RockArchetype, RockAttachment, RockPiece,
    TankDimensions,
};
pub use surface_nets::{bake_aquascape, BakedAquascape, SurfaceMesh, SurfacePatchGraph};

// Render-only generators (viewer meshes; the simulation never reads these)
pub mod brittle_star;
pub mod brittle_star_rig;
pub mod crab;
pub mod crab_rig;
#[allow(clippy::needless_range_loop)]
pub mod fish;
#[allow(clippy::needless_range_loop)]
pub mod fish_plan;
pub mod fish_plan_more;
pub mod fish_rig;
pub mod flowerpot;
#[allow(clippy::needless_range_loop)]
pub mod hermit;
pub mod large_polyp;
mod limbs;
pub mod mat_coral;
#[allow(clippy::needless_range_loop)]
pub mod mushroom;
#[allow(clippy::needless_range_loop)]
pub mod polyp;
#[allow(clippy::needless_range_loop)]
pub mod proc_mesh;
mod rigid;
pub mod rock_detail;
pub mod rock_texture;
#[allow(clippy::needless_range_loop)]
pub mod sand_star;
pub mod sand_star_rig;
#[allow(clippy::needless_range_loop)]
pub mod sargassum;
pub mod seaweed;
pub mod settled;
pub mod shell;
#[allow(clippy::needless_range_loop)]
pub mod shrimp;
#[allow(clippy::needless_range_loop)]
pub mod shrimp_rig;
#[allow(clippy::needless_range_loop)]
pub mod snail;
pub mod snail_body;
pub mod stepping;
#[allow(clippy::needless_range_loop)]
pub mod stony;
pub mod visual_rock;
pub mod zoanthid;
