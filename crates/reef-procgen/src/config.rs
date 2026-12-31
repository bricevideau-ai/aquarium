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
    /// Plenum void height in meters (default 0.02 m = 2 cm). Below 5 mm there is no plenum and the sand
    /// lies on the bottom ([`Self::has_plenum`]).
    pub plenum_height_m: f32,
    /// Mean coarse aragonite sand bed thickness above plenum in meters (default 0.09 m = 9 cm).
    pub sand_mean_depth_m: f32,
    /// Amplitude of natural gentle sand surface undulation in meters (default 0.010 m).
    pub sand_undulation_m: f32,
    /// Coarse aragonite median grain diameter in mm (default 3.5 mm, typical 2-5 mm).
    pub grain_diameter_mm: f32,
    /// Permeability of the settled, living bed relative to clean sand. Biofilm, detritus and fines
    /// clog the pores: up to 1000-fold in fed sand columns (Taylor & Jaffe 1990). The default 0.05
    /// is fitted, not measured: it keeps the oxygen in the default tank's plenum near the
    /// 0.5-1.5 mg/L that Jaubert reports, and its open sand practically free of H2S.
    pub live_permeability_fraction: f32,
    /// Porosity of coarse aragonite bed (default 0.42).
    pub porosity: f32,
    /// A coarse window screen this far below the surface of the sand (m). It keeps digging fishes and snails out of
    /// the deep sand; water, waste and small burrowers pass. `None`: no screen.
    pub mid_screen_depth_m: Option<f32>,
}

/// A gap under the sand lower than this is no plenum (m).
const LEAST_PLENUM_M: f32 = 0.005;
/// Rock that is this far above the plenum or lower is not meshed (m), or this share of the bed if that is less.
const BURIED_M: f32 = 0.05;
const BURIED_SHARE: f32 = 0.6;

impl JaubertBedConfig {
    /// Whether there is water below the sand.
    pub fn has_plenum(&self) -> bool {
        self.plenum_height_m >= LEAST_PLENUM_M
    }

    /// Height of the screen in the sand (m), if there is one and enough sand over and under it.
    pub fn screen_y(&self) -> Option<f32> {
        /// Least sand over and under it (m).
        const LEAST_M: f32 = 0.015;
        let depth = self.mid_screen_depth_m?;
        (depth > LEAST_M && self.sand_mean_depth_m - depth > LEAST_M)
            .then_some(self.plenum_height_m + self.sand_mean_depth_m - depth)
    }

    /// Height of each of the `layers` that the sand is worked out in (m).
    pub fn layer_m(&self, layers: u32) -> f32 {
        self.sand_mean_depth_m / layers as f32
    }

    /// Height above the plenum from which rock is meshed: what lies deeper is well under the sand (m).
    pub fn buried_m(&self) -> f32 {
        BURIED_M.min(BURIED_SHARE * self.sand_mean_depth_m)
    }
}

impl Default for JaubertBedConfig {
    fn default() -> Self {
        Self {
            plenum_height_m: 0.02,
            sand_mean_depth_m: 0.09,
            sand_undulation_m: 0.010,
            grain_diameter_mm: 3.5,
            live_permeability_fraction: 0.05,
            porosity: 0.42,
            mid_screen_depth_m: Some(0.045),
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

/// How firmly a rock lobe must be attached to count as resting on the bed. Lobes held only by
/// thinner necks read as rocks floating in the water and are cut away. Values outside the
/// `*_RANGE_MM` limits are clamped when the rock is built.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RockAttachment {
    /// Cut lobes of the simulated rock held by necks thinner than about this (mm). Changes the
    /// rock the simulation sees, so it only takes effect on a newly built tank.
    pub neck_cutoff_mm: f32,
    /// The same cut on the finer, eroded rock the viewer draws (mm), for necks that the drawn
    /// pits and holes thinned. Render-only.
    pub visual_neck_cutoff_mm: f32,
    /// Rock depth (mm) from which drawn pits and holes are carved at full depth; they get
    /// shallower on thinner rock. Raise it if pits still eat through necks. Render-only.
    pub pit_full_depth_mm: f32,
}

impl Default for RockAttachment {
    fn default() -> Self {
        Self {
            neck_cutoff_mm: 8.0,
            visual_neck_cutoff_mm: 1.6,
            pit_full_depth_mm: 5.0,
        }
    }
}

impl RockAttachment {
    /// The lower limit is the 2 mm node spacing of the connectivity check.
    pub const NECK_CUTOFF_RANGE_MM: [f32; 2] = [2.0, 20.0];
    /// The lower limit is the 1.6 mm cell of the visual mesh.
    pub const VISUAL_NECK_CUTOFF_RANGE_MM: [f32; 2] = [1.6, 20.0];
    /// The upper limit is the deepest thickness probe.
    pub const PIT_FULL_DEPTH_RANGE_MM: [f32; 2] = [2.0, 9.0];

    /// This config with every value inside its supported range.
    pub fn clamped(self) -> Self {
        let c = |v: f32, [lo, hi]: [f32; 2]| v.clamp(lo, hi);
        Self {
            neck_cutoff_mm: c(self.neck_cutoff_mm, Self::NECK_CUTOFF_RANGE_MM),
            visual_neck_cutoff_mm: c(
                self.visual_neck_cutoff_mm,
                Self::VISUAL_NECK_CUTOFF_RANGE_MM,
            ),
            pit_full_depth_mm: c(self.pit_full_depth_mm, Self::PIT_FULL_DEPTH_RANGE_MM),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AquascapeConfig {
    pub seed: u64,
    pub preset: AquascapePreset,
    /// Maximum allowed fraction of sand footprint covered by live rock (Jaubert rule: <= 0.40).
    pub max_sand_coverage: f32,
    /// Thin-neck cutoffs for loosely attached lobes.
    #[serde(default)]
    pub attachment: RockAttachment,
    /// Explicit rock pieces; if empty, generated deterministically from `(seed, preset)`.
    pub pieces: Vec<RockPiece>,
}

impl Default for AquascapeConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            preset: AquascapePreset::CentralBommie,
            max_sand_coverage: 0.35,
            attachment: RockAttachment::default(),
            pieces: Vec::new(),
        }
    }
}
