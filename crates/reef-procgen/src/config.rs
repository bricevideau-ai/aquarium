//! Serializable configuration structs for tank geometry, Jaubert substrate, and rock pieces.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TankDimensions {
    /// Length along X in meters (default 0.60 m).
    pub length_x: f32,
    /// Total height along Y in meters (default 0.40 m).
    pub height_y: f32,
    /// Depth along Z in meters (default 0.40 m; Z=0 back, Z=depth_z front).
    pub depth_z: f32,
    /// Water surface height Y in meters (default 0.37 m, leaving 3 cm rim).
    pub water_surface_y: f32,
}

impl Default for TankDimensions {
    fn default() -> Self {
        Self {
            length_x: 0.60,
            height_y: 0.40,
            depth_z: 0.40,
            water_surface_y: 0.37,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JaubertBedConfig {
    /// Plenum void height in meters (default 0.02 m = 2 cm).
    pub plenum_height_m: f32,
    /// Mean coarse aragonite sand bed thickness above plenum in meters (default 0.09 m = 9 cm).
    pub sand_mean_depth_m: f32,
    /// Amplitude of natural gentle sand surface undulation in meters (default 0.010 m).
    pub sand_undulation_m: f32,
    /// Coarse aragonite median grain diameter in mm (default 3.5 mm, typical 2-5 mm).
    pub grain_diameter_mm: f32,
    /// Porosity of coarse aragonite bed (default 0.42).
    pub porosity: f32,
    /// Optional mid-bed screen depth below sand surface (`None` until digging fish are added).
    pub mid_screen_depth_m: Option<f32>,
}

impl Default for JaubertBedConfig {
    fn default() -> Self {
        Self {
            plenum_height_m: 0.02,
            sand_mean_depth_m: 0.09,
            sand_undulation_m: 0.010,
            grain_diameter_mm: 3.5,
            porosity: 0.42,
            mid_screen_depth_m: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AquascapePreset {
    CentralBommie,
    TwinIslandCanyon,
    ReefSlopeLedge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RockArchetype {
    Boulder,
    Shelf,
    Arch,
    Branch,
    Rubble,
}

/// An individually placed live-rock SDF piece.
///
/// Phase 0 populates these procedurally from a seed and preset, while preserving
/// the exact list so a future interactive aquascaping UI can drag, rotate, add,
/// or remove pieces without changing any downstream solver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RockPiece {
    pub id: u32,
    pub seed: u64,
    pub archetype: RockArchetype,
    pub position: [f32; 3],
    /// Unit quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// Half-extents `(rx, ry, rz)` in meters.
    pub scale: [f32; 3],
    /// Worley cellular cavity carving intensity (`0.0..1.0`).
    pub cavity_strength: f32,
    /// Horizontal limestone stratification intensity (`0.0..1.0`).
    pub strata_bias: f32,
    /// Pieces sharing a `cluster_id` smooth-union together into encrusted reef structures.
    pub cluster_id: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AquascapeConfig {
    pub seed: u64,
    pub preset: AquascapePreset,
    /// Maximum allowed fraction of sand footprint covered by live rock (Jaubert rule: <= 0.40).
    pub max_sand_coverage: f32,
    /// Explicit rock pieces; if empty, generated deterministically from `(seed, preset)`.
    pub pieces: Vec<RockPiece>,
}

impl Default for AquascapeConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            preset: AquascapePreset::CentralBommie,
            max_sand_coverage: 0.35,
            pieces: Vec::new(),
        }
    }
}
