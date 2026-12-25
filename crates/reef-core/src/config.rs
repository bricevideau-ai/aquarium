//! Complete serializable tank, hardware, lighting, thermal, and glass policy configurations.

use crate::ecology::SnailSpecies;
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
    /// Between two shares of the full flow and back every `period_s`, `phase_s` ahead of the others.
    Pulse {
        min_frac: f32,
        max_frac: f32,
        period_s: f32,
        phase_s: f32,
    },
}

/// How long a pump takes to come up to speed or to stop (s, assumed).
const PUMP_RAMP_S: f32 = 1.0;

impl PumpSchedule {
    pub fn period_s(&self) -> Option<f32> {
        match self {
            Self::Steady => None,
            Self::Pulse { period_s, .. } => Some(period_s.max(0.1)),
        }
    }

    /// How steeply a pulse rises: a sine this many times too tall, cut off at the top and bottom. A
    /// short pulse is a plain sine.
    pub fn steepness(period_s: f32) -> f32 {
        0.5 / (std::f32::consts::PI * (PUMP_RAMP_S / period_s.max(0.1)).min(0.5)).sin()
    }

    /// Share of the full flow at time `t` (s).
    pub fn flow_at(&self, t: f64) -> f32 {
        match *self {
            Self::Steady => 1.0,
            Self::Pulse {
                min_frac,
                max_frac,
                period_s,
                phase_s,
            } => {
                let turn = (t + phase_s as f64) / period_s.max(0.1) as f64;
                let sine = (std::f64::consts::TAU * turn.fract()).sin() as f32;
                let up = (0.5 + Self::steepness(period_s) * sine).clamp(0.0, 1.0);
                min_frac + (max_frac - min_frac) * up
            }
        }
    }

    /// Mean over a cycle of the flow to the power `n`: 1 for the water moved, 3 for the power.
    pub fn mean_flow(&self, n: i32) -> f32 {
        const PARTS: usize = 256;
        let Some(period) = self.period_s() else {
            return 1.0;
        };
        let at = |i: usize| self.flow_at((i as f64 + 0.5) / PARTS as f64 * period as f64);
        (0..PARTS).map(|i| at(i).powi(n)).sum::<f32>() / PARTS as f32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PumpConfig {
    pub name: String,
    /// Submersible pump center position `(x, y, z)` in meters.
    pub position: [f32; 3],
    /// Aim direction (normalized internally).
    pub aim_dir: [f32; 3],
    /// Volumetric flow rate in liters/hour (`50..2500+`).
    pub flow_rate_lph: f32,
    /// Nozzle exit radius in meters. With the flow rate it sets the jet's thrust `rho Q^2 / A`,
    /// which is what stirs the tank: small powerheads have outlets under 1/2 inch.
    pub nozzle_radius_m: f32,
    /// Jet cone half-angle in degrees.
    pub cone_half_angle_deg: f32,
    /// Electrical power dissipated into the water in Watts.
    pub power_w: f32,
    pub schedule: PumpSchedule,
}

impl PumpConfig {
    /// One 400 L/h powerhead of the default pair, high on the left wall near the back, aimed
    /// slightly up and diagonally across the tank, over the rock.
    pub fn default_jaubert_nano() -> Self {
        Self {
            name: "nano-left".to_string(),
            position: [0.045, 0.31, 0.06],
            aim_dir: [0.80, 0.08, 0.55],
            flow_rate_lph: 400.0,
            nozzle_radius_m: 0.006,
            cone_half_angle_deg: 20.0,
            power_w: 4.5,
            schedule: PumpSchedule::Steady,
        }
    }

    /// Default circulation: two 400 L/h powerheads in the two back corners (800 L/h, 8.3x the 96 L
    /// tank per hour; 5-10x is the usual advice for Jaubert tanks), whose jets run to the opposite front
    /// corners and cross in an X above the rock. They point slightly up, never at the rock, the
    /// sand or each other.
    pub fn default_pair() -> Vec<Self> {
        let left = Self::default_jaubert_nano();
        let right = Self {
            name: "nano-right".to_string(),
            position: [0.555, 0.31, 0.06],
            aim_dir: [-0.80, 0.08, 0.55],
            ..left.clone()
        };
        vec![left, right]
    }

    /// Mean water speed through the outlet (`m/s`).
    pub fn outlet_speed_ms(&self) -> f32 {
        let r = self.nozzle_radius_m.max(0.004);
        self.flow_rate_lph.max(0.0) / 3_600_000.0 / (std::f32::consts::PI * r * r)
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

/// A lamp ready to choose: name, command line name, and peak light per band as in
/// [`LightFixtureConfig::peak_flux_umol_s`].
pub struct ReadyLamp {
    pub name: &'static str,
    pub arg: &'static str,
    pub flux_umol_s: [f32; 5],
}

/// The usual lamp first. All give the same 61 µmol/s, so that only the colours differ. Sunlight is the
/// ASTM G173-03 global spectrum (AM 1.5); under water it is weakened wavelength by wavelength with the
/// diffuse attenuation of the clearest ocean water (Smith & Baker 1981, Table I). See
/// `docs/sources/water-light-heat.md`.
pub const READY_LAMPS: [ReadyLamp; 3] = [
    ReadyLamp {
        name: "Reef LED",
        arg: "reef-led",
        flux_umol_s: [7.5, 26.0, 12.5, 9.5, 5.5],
    },
    ReadyLamp {
        name: "Sun at the surface",
        arg: "sun",
        flux_umol_s: [3.8, 7.6, 8.9, 14.1, 26.6],
    },
    ReadyLamp {
        name: "Sun at 10 m",
        arg: "sun-10m",
        flux_umol_s: [7.8, 16.0, 16.7, 17.4, 3.1],
    },
];

/// The lamp named `text` in [`READY_LAMPS`], or five numbers separated by commas (`µmol/s`).
pub fn lamp_from_text(text: &str) -> Result<[f32; 5], String> {
    if let Some(lamp) = READY_LAMPS.iter().find(|l| l.arg == text) {
        return Ok(lamp.flux_umol_s);
    }
    let numbers: Option<Vec<f32>> = text
        .split(',')
        .map(|t| {
            t.trim()
                .parse()
                .ok()
                .filter(|f: &f32| f.is_finite() && *f >= 0.0)
        })
        .collect();
    numbers.and_then(|n| n.try_into().ok()).ok_or_else(|| {
        let names: Vec<&str> = READY_LAMPS.iter().map(|l| l.arg).collect();
        format!(
            "needs {} or five numbers separated by commas",
            names.join(", ")
        )
    })
}

impl LightFixtureConfig {
    /// Least light a band can be turned down to (`µmol/s`): nothing one would notice, but the light
    /// that has been traced can still be scaled back up from it.
    pub const MIN_BAND_FLUX_UMOL_S: f32 = 0.01;

    /// Give the lamp another spectrum (`µmol/s` per band). Its heat follows the energy of the light,
    /// which for one photon goes with the inverse of the wavelength.
    pub fn set_peak_flux(&mut self, flux: [f32; 5]) {
        const MID_WAVELENGTH_NM: [f32; 5] = [415.0, 452.5, 497.5, 552.5, 642.5];
        let energy =
            |f: &[f32; 5]| -> f32 { f.iter().zip(MID_WAVELENGTH_NM).map(|(f, nm)| f / nm).sum() };
        let before = energy(&self.peak_flux_umol_s);
        self.peak_flux_umol_s = flux.map(|f| f.max(Self::MIN_BAND_FLUX_UMOL_S));
        self.radiant_heat_w_at_peak *= energy(&self.peak_flux_umol_s) / before;
    }
}

impl Default for LightFixtureConfig {
    fn default() -> Self {
        Self {
            center_xz: [0.30, 0.20],
            mount_y_m: 0.55,
            panel_size_xz: [0.34, 0.14],
            beam_half_angle_deg: 52.0,
            // Classic 14K-18K Indo-Pacific marine LED spectrum (blue-dominant)
            peak_flux_umol_s: READY_LAMPS[0].flux_umol_s,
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
    /// Dried seaweed (g) put on the rock every day for the grazing snails; what they leave is
    /// taken out the next day.
    #[serde(default)]
    pub nori_g_per_day: f32,
}

impl Default for FeedingConfig {
    fn default() -> Self {
        Self {
            // Light starter feeding for an active 96L nano reef (keeps clean-up crew & microfauna fed
            // while remaining well within healthy Jaubert denitrification & carbonate P-binding capacity)
            daily_feed_grams: 0.04,
            initial_silicate_umol_l: 16.0,
            nori_g_per_day: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CleanupCrewConfig {
    /// Banded *Trochus* grazing snails (crawl on live rock & natural back glass, grazing diatoms & green turf).
    pub trochus_count: usize,
    /// *Cerithium* sand snails (patrol coarse coral sand, grazing diatoms/detritus & driving bioturbation).
    pub cerith_count: usize,
    /// *Stomatella*, which graze rock and glass at night.
    #[serde(default)]
    pub stomatella_count: usize,
    /// Dove snails (*Columbella*), small and fast breeding, on rock and glass.
    #[serde(default)]
    pub columbella_count: usize,
    /// *Nassarius*, scavengers buried in the sand.
    #[serde(default)]
    pub nassarius_count: usize,
    /// Collector urchins (*Tripneustes gratilla*), and the test diameter (m) they are put in with.
    #[serde(default)]
    pub urchin_count: usize,
    #[serde(default = "young_urchin_m")]
    pub urchin_diameter_m: f32,
    /// Black sea cucumbers (*Holothuria atra*), and the length (m) they are put in with.
    #[serde(default)]
    pub cucumber_count: usize,
    #[serde(default = "small_cucumber_m")]
    pub cucumber_length_m: f32,
    /// *Lysmata* shrimps, in the order of [`crate::shrimp::ShrimpSpecies::ALL`].
    #[serde(default)]
    pub shrimps: [usize; 3],
    /// Fishes, in the order of [`crate::fish::FishSpecies::ALL`].
    #[serde(default)]
    pub fishes: [usize; 1],
}

impl CleanupCrewConfig {
    /// Number of snails of a species the tank is stocked with.
    pub fn snails(&self, species: SnailSpecies) -> usize {
        match species {
            SnailSpecies::Trochus => self.trochus_count,
            SnailSpecies::Cerith => self.cerith_count,
            SnailSpecies::Stomatella => self.stomatella_count,
            SnailSpecies::Columbella => self.columbella_count,
            SnailSpecies::Nassarius => self.nassarius_count,
        }
    }

    pub fn snails_mut(&mut self, species: SnailSpecies) -> &mut usize {
        match species {
            SnailSpecies::Trochus => &mut self.trochus_count,
            SnailSpecies::Cerith => &mut self.cerith_count,
            SnailSpecies::Stomatella => &mut self.stomatella_count,
            SnailSpecies::Columbella => &mut self.columbella_count,
            SnailSpecies::Nassarius => &mut self.nassarius_count,
        }
    }
}

fn small_cucumber_m() -> f32 {
    0.08
}

fn young_urchin_m() -> f32 {
    0.02
}

impl Default for CleanupCrewConfig {
    fn default() -> Self {
        Self {
            trochus_count: 4,
            cerith_count: 4,
            stomatella_count: 0,
            columbella_count: 0,
            nassarius_count: 0,
            urchin_count: 0,
            urchin_diameter_m: young_urchin_m(),
            cucumber_count: 0,
            cucumber_length_m: small_cucumber_m(),
            shrimps: [0; 3],
            fishes: [0; 1],
        }
    }
}

/// Water that is kept at these values: what the reef uses up is dosed, what builds up is taken out, by
/// equipment that is not simulated (a calcium reactor or balling, a skimmer, a refugium...).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldWater {
    pub alk_dkh: f32,
    pub ca_mg_l: f32,
    pub mg_mg_l: f32,
    pub no3_mg_l: f32,
    pub po4_mg_l: f32,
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
    /// Scrape a naturally kept back pane clean every so many days; 0 never does.
    #[serde(default)]
    pub scrape_back_glass_days: f32,
    #[serde(default)]
    pub feeding: FeedingConfig,
    #[serde(default)]
    pub cleanup_crew: CleanupCrewConfig,
    /// Optional wave box making a standing wave (see [`crate::wavebox`]).
    #[serde(default)]
    pub wavebox: Option<crate::wavebox::WaveBoxConfig>,
    /// The *Sargassum* (see [`crate::macroalga`]).
    #[serde(default)]
    pub macroalga: crate::macroalga::MacroalgaConfig,
    /// Stony corals (see [`crate::coral`]).
    #[serde(default)]
    pub corals: crate::coral::CoralConfig,
    /// Corals that grow as mats, *Xenia*, *Briareum*, *Zoanthus*, mushrooms (see [`crate::mat_coral`]).
    #[serde(default)]
    pub mat_corals: crate::mat_coral::MatCoralConfig,
    /// Keep the water at given values instead of letting it drift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_water: Option<HeldWater>,
    /// Name of the tank in [`crate::showcase::SHOWCASES`] this one was laid out as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub showcase: Option<String>,
}

impl Default for TankConfig {
    fn default() -> Self {
        Self {
            dimensions: TankDimensions::default(),
            bed: JaubertBedConfig::default(),
            aquascape: AquascapeConfig::default(),
            pumps: PumpConfig::default_pair(),
            light: LightFixtureConfig::default(),
            thermal: ThermalEvapConfig::default(),
            glass_algae_policy: GlassAlgaePolicy::default(),
            scrape_back_glass_days: 0.0,
            feeding: FeedingConfig::default(),
            cleanup_crew: CleanupCrewConfig::default(),
            wavebox: None,
            macroalga: Default::default(),
            corals: Default::default(),
            mat_corals: Default::default(),
            held_water: None,
            showcase: None,
        }
    }
}

impl TankConfig {
    /// Combined flow of all pumps (`L/h`).
    pub fn total_flow_lph(&self) -> f32 {
        self.pumps
            .iter()
            .map(|p| p.flow_rate_lph * p.schedule.mean_flow(1))
            .sum()
    }

    /// For how long each pump runs before the next takes over (s); `None` if they run all the time.
    pub fn pump_turn_s(&self) -> Option<f32> {
        let period = self.pumps.first()?.schedule.period_s()?;
        Some(period / self.pumps.len().max(2) as f32)
    }

    /// Let the pumps take turns of `turn_s` seconds, or run steadily together. The tank keeps its flow:
    /// a pump that runs alone moves as much water as all of them did together.
    pub fn set_pump_turn_s(&mut self, turn_s: Option<f32>) {
        let total_lph = self.total_flow_lph();
        let before = self.pump_turn_s();
        let n = self.pumps.len().max(2) as f32;
        for (i, p) in self.pumps.iter_mut().enumerate() {
            p.schedule = match turn_s.filter(|t| *t > 0.0) {
                None => PumpSchedule::Steady,
                Some(t) => {
                    let t = t.clamp(Self::PUMP_TURN_S[0], Self::PUMP_TURN_S[1]);
                    PumpSchedule::Pulse {
                        min_frac: 0.0,
                        max_frac: 1.0,
                        period_s: t * n,
                        phase_s: -t * i as f32,
                    }
                }
            };
        }
        if self.pump_turn_s().is_some() != before.is_some() {
            self.set_total_flow_lph(total_lph);
        }
    }

    /// Shortest and longest turn of a pump (s).
    pub const PUMP_TURN_S: [f32; 2] = [1.0, 30.0];

    /// Scale the pumps to a combined flow of `lph`, keeping their shares (equal if all are off).
    pub fn set_total_flow_lph(&mut self, lph: f32) {
        let (total, n) = (self.total_flow_lph(), self.pumps.len().max(1) as f32);
        for p in &mut self.pumps {
            p.flow_rate_lph = if total > 0.0 {
                p.flow_rate_lph / total * lph.max(0.0)
            } else {
                lph.max(0.0) / n
            };
        }
    }
}
