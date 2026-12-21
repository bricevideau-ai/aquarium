//! Complete serializable tank, hardware, lighting, thermal, and glass policy configurations.

use reef_procgen::{AquascapeConfig, JaubertBedConfig, TankDimensions};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WaterLevelMode {
    /// Assumes ideal pure-water auto top-off: evaporative cooling is active, water level & salinity stay fixed.
    IdealAutoTopOff,
    /// Removes evaporated water volume and concentrates salinity (for optional osmolator realism).
    OpenEvaporation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanePolicy {
    /// Maintained bare (magnet-scraped); no algae colonization on this glass pane.
    Cleaned,
    /// Allows natural CCA / biofilm / algae colonization and snail grazing.
    Natural,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlassAlgaePolicy {
    pub front: PanePolicy,
    pub back: PanePolicy,
    pub left: PanePolicy,
    pub right: PanePolicy,
}

impl Default for GlassAlgaePolicy {
    fn default() -> Self {
        Self {
            front: PanePolicy::Cleaned,
            back: PanePolicy::Natural,
            left: PanePolicy::Cleaned,
            right: PanePolicy::Cleaned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum PumpSchedule {
    Steady,
    Pulse {
        min_frac: f32,
        max_frac: f32,
        period_s: f32,
        phase_s: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PumpConfig {
    pub name: String,
    /// Submersible pump center position `(x, y, z)` in meters.
    pub position: [f32; 3],
    /// Aim direction (normalized internally).
    pub aim_dir: [f32; 3],
    /// Volumetric flow rate in liters/hour (`50..2500+`; Jaubert nano default ~320 L/h).
    pub flow_rate_lph: f32,
    /// Nozzle exit radius in meters (default 1.2 cm).
    pub nozzle_radius_m: f32,
    /// Jet cone half-angle in degrees.
    pub cone_half_angle_deg: f32,
    /// Electrical power dissipated into the water in Watts.
    pub power_w: f32,
    pub schedule: PumpSchedule,
}

impl PumpConfig {
    /// Gentle Jaubert nano circulation pump (~320 L/h, ~4.2x net water turnover/hr),
    /// mounted high on the left wall aimed gently across the upper rockwork to preserve
    /// the hypoxic/anoxic denitrification gradient in the deep sand bed.
    pub fn default_jaubert_nano() -> Self {
        Self {
            name: "nano-left".to_string(),
            position: [0.045, 0.295, 0.12],
            aim_dir: [0.95, -0.05, 0.30],
            flow_rate_lph: 320.0,
            nozzle_radius_m: 0.015,
            cone_half_angle_deg: 20.0,
            power_w: 4.5,
            schedule: PumpSchedule::Steady,
        }
    }

    pub fn normalized_dir(&self) -> [f32; 3] {
        let d = self.aim_dir;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len > 1e-6 {
            [d[0] / len, d[1] / len, d[2] / len]
        } else {
            [1.0, 0.0, 0.0]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoperiodConfig {
    pub sunrise_start_h: f32,
    pub peak_start_h: f32,
    pub peak_end_h: f32,
    pub sunset_end_h: f32,
    /// Fractional moonlight intensity at night (e.g., 0.005).
    pub moonlight_frac: f32,
}

impl Default for PhotoperiodConfig {
    fn default() -> Self {
        Self {
            sunrise_start_h: 7.0,
            peak_start_h: 9.0,
            peak_end_h: 17.0,
            sunset_end_h: 19.0,
            moonlight_frac: 0.003,
        }
    }
}

impl PhotoperiodConfig {
    /// Smooth cosine-ramped diurnal intensity multiplier in `[moonlight_frac, 1.0]`.
    pub fn intensity_at_hour(&self, hour: f32) -> f32 {
        let h = hour.rem_euclid(24.0);
        if h >= self.peak_start_h && h <= self.peak_end_h {
            1.0
        } else if h > self.sunrise_start_h && h < self.peak_start_h {
            let t =
                (h - self.sunrise_start_h) / (self.peak_start_h - self.sunrise_start_h).max(1e-3);
            let s = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
            self.moonlight_frac + (1.0 - self.moonlight_frac) * s
        } else if h > self.peak_end_h && h < self.sunset_end_h {
            let t = (h - self.peak_end_h) / (self.sunset_end_h - self.peak_end_h).max(1e-3);
            let s = 0.5 + 0.5 * (std::f32::consts::PI * t).cos();
            self.moonlight_frac + (1.0 - self.moonlight_frac) * s
        } else {
            self.moonlight_frac
        }
    }

    /// Mean intensity multiplier over `[hour, hour + duration_h]` (trapezoid rule on 5-minute
    /// samples). Long biogeochemical steps use this instead of the value at the step start, so
    /// results do not depend on which hours a fixed step size happens to land on.
    pub fn mean_intensity(&self, hour: f32, duration_h: f32) -> f32 {
        if duration_h <= 1.0 / 60.0 {
            return self.intensity_at_hour(hour);
        }
        let n = ((duration_h * 12.0).ceil() as usize).max(1);
        let dh = duration_h / n as f32;
        let mut acc =
            0.5 * (self.intensity_at_hour(hour) + self.intensity_at_hour(hour + duration_h));
        for i in 1..n {
            acc += self.intensity_at_hour(hour + i as f32 * dh);
        }
        acc / n as f32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightFixtureConfig {
    /// Fixture center `(x, z)` in meters.
    pub center_xz: [f32; 2],
    /// Mounting height `y` in meters (above water surface `0.37 m`, default `0.55 m`).
    pub mount_y_m: f32,
    /// Rectangular LED emitter panel dimensions `(width_x, depth_z)` in meters.
    pub panel_size_xz: [f32; 2],
    /// Beam half-angle in degrees (optics spread).
    pub beam_half_angle_deg: f32,
    /// Peak midday emitted photosynthetic photon flux per spectral band (`µmol/s`):
    /// `[Violet 400-430, Royal Blue 430-475, Cyan 475-520, Green/Yellow 520-585, Red 585-700]`.
    /// Default ~60 µmol/s total (~30 W Indo-Pacific reef LED) -> ~150-240 PAR at upper rock shelves,
    /// ~60-110 PAR at sand bed, ~15-40 PAR under overhangs.
    pub peak_flux_umol_s: [f32; 5],
    /// Optical efficiency converting photon flux to thermal Watts absorbed in tank.
    pub radiant_heat_w_at_peak: f32,
    pub photoperiod: PhotoperiodConfig,
}

impl Default for LightFixtureConfig {
    fn default() -> Self {
        Self {
            center_xz: [0.30, 0.20],
            mount_y_m: 0.55,
            panel_size_xz: [0.34, 0.14],
            beam_half_angle_deg: 52.0,
            // Classic 14K-18K Indo-Pacific marine LED spectrum (blue-dominant)
            peak_flux_umol_s: [7.5, 26.0, 12.5, 9.5, 5.5],
            radiant_heat_w_at_peak: 14.0,
            photoperiod: PhotoperiodConfig::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalEvapConfig {
    pub heater_pos: [f32; 3],
    pub heater_power_w: f32,
    pub target_temp_c: f32,
    pub hysteresis_c: f32,
    pub room_temp_c: f32,
    /// Room relative humidity (`0.0..1.0`).
    pub room_rh: f32,
    /// Glass overall heat transfer coefficient `U` in `W/(m^2 * K)`.
    pub glass_u_w_m2k: f32,
    pub water_level_mode: WaterLevelMode,
    /// Initial salinity in ppt (Indo-Pacific baseline 35.0 ppt).
    pub initial_salinity_ppt: f32,
}

impl Default for ThermalEvapConfig {
    fn default() -> Self {
        Self {
            heater_pos: [0.54, 0.22, 0.06],
            heater_power_w: 75.0,
            target_temp_c: 25.5,
            hysteresis_c: 0.2,
            room_temp_c: 21.5,
            room_rh: 0.50,
            glass_u_w_m2k: 5.5,
            water_level_mode: WaterLevelMode::IdealAutoTopOff,
            initial_salinity_ppt: 35.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedingConfig {
    /// Daily dry reef-food ration in grams/day (`0.0` = unfed cycling, `0.06..0.15` = light nano feeding,
    /// `0.40..0.80` = heavy overfeeding stress test).
    pub daily_feed_grams: f32,
    /// Initial dissolved reactive silicate (`umol/L`) from fresh aragonite sand & glass (fuels early diatom phase).
    pub initial_silicate_umol_l: f32,
}

impl Default for FeedingConfig {
    fn default() -> Self {
        Self {
            // Light starter feeding for an active 96L nano reef (keeps clean-up crew & microfauna fed
            // while remaining well within healthy Jaubert denitrification & carbonate P-binding capacity)
            daily_feed_grams: 0.04,
            initial_silicate_umol_l: 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupCrewConfig {
    /// Banded *Trochus* grazing snails (crawl on live rock & natural back glass, grazing diatoms & green turf).
    pub trochus_count: usize,
    /// *Cerithium* / *Nassarius*-like sand snails (patrol coarse coral sand, grazing diatoms/detritus & driving bioturbation).
    pub cerith_count: usize,
}

impl Default for CleanupCrewConfig {
    fn default() -> Self {
        Self {
            trochus_count: 4,
            cerith_count: 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TankConfig {
    pub dimensions: TankDimensions,
    pub bed: JaubertBedConfig,
    pub aquascape: AquascapeConfig,
    pub pumps: Vec<PumpConfig>,
    pub light: LightFixtureConfig,
    pub thermal: ThermalEvapConfig,
    pub glass_algae_policy: GlassAlgaePolicy,
    #[serde(default)]
    pub feeding: FeedingConfig,
    #[serde(default)]
    pub cleanup_crew: CleanupCrewConfig,
    /// Optional wave box making a standing wave (see [`crate::wavebox`]).
    #[serde(default)]
    pub wavebox: Option<crate::wavebox::WaveBoxConfig>,
}

impl Default for TankConfig {
    fn default() -> Self {
        Self {
            dimensions: TankDimensions::default(),
            bed: JaubertBedConfig::default(),
            aquascape: AquascapeConfig::default(),
            pumps: vec![PumpConfig::default_jaubert_nano()],
            light: LightFixtureConfig::default(),
            thermal: ThermalEvapConfig::default(),
            glass_algae_policy: GlassAlgaePolicy::default(),
            feeding: FeedingConfig::default(),
            cleanup_crew: CleanupCrewConfig::default(),
            wavebox: None,
        }
    }
}
