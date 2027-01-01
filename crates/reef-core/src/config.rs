//! Complete serializable tank, hardware, lighting, thermal, and glass policy configurations.

use crate::ecology::SnailSpecies;
use crate::fish::FishSpecies;
pub use crate::pumps::{PumpConfig, PumpSchedule};
use crate::settled::SettledSpecies;
use crate::shrimp::ShrimpSpecies;
use crate::urchin::UrchinSpecies;
use reef_kernels::PatchMaterial;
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

impl GlassAlgaePolicy {
    /// Whether this is a pane of glass that is kept clean.
    pub(crate) fn cleans(&self, material: PatchMaterial) -> bool {
        let pane = match material {
            PatchMaterial::LiveRock | PatchMaterial::SandTop => return false,
            PatchMaterial::GlassFront => self.front,
            PatchMaterial::GlassBack => self.back,
            PatchMaterial::GlassLeft => self.left,
            PatchMaterial::GlassRight => self.right,
        };
        pane == PanePolicy::Cleaned
    }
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
    /// Lit for as long, half a day later.
    pub fn opposite(&self) -> Self {
        let later = if self.sunrise_start_h < 12.0 {
            12.0
        } else {
            -12.0
        };
        Self {
            sunrise_start_h: self.sunrise_start_h + later,
            peak_start_h: self.peak_start_h + later,
            peak_end_h: self.peak_end_h + later,
            sunset_end_h: self.sunset_end_h + later,
            ..*self
        }
    }

    /// Part of the time with the lamp at full strength that falls into `[hour, hour + duration_h]`:
    /// adds up to 1 over a day.
    pub fn share_of_full_light(&self, hour: f32, duration_h: f32) -> f32 {
        let full_h = self.peak_end_h - self.peak_start_h;
        if full_h < 0.1 {
            return duration_h / 24.0;
        }
        let from = (hour - self.peak_start_h).rem_euclid(24.0);
        // Hours of full light from the start of one until a time after it
        let lit = |h: f32| (h / 24.0).floor() * full_h + h.rem_euclid(24.0).min(full_h);
        (lit(from + duration_h) - lit(from)) / full_h
    }

    /// Smooth cosine-ramped diurnal intensity multiplier in `[moonlight_frac, 1.0]`.
    pub fn intensity_at_hour(&self, hour: f32) -> f32 {
        let mut h = hour.rem_euclid(24.0);
        // Hours past 24 belong to a day that ends after midnight
        if h < self.sunrise_start_h {
            h += 24.0;
        }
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
    /// `0.40..0.80` = heavy overfeeding stress test). Given little by little while the lamp is at full
    /// strength.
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

/// What a new tank is set up with. The usual start is a settled one: live sand, cured rock.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartConfig {
    /// Live sand, or dry sand that holds nothing: life has to come to it from the rock.
    pub live_sand: bool,
    /// Dry mass (g) on the rock that did not survive the journey and rots.
    pub die_off_g: f32,
    /// Share of the bacteria of cured rock that are left in it.
    pub rock_bacteria: f32,
}

impl Default for StartConfig {
    fn default() -> Self {
        Self {
            live_sand: true,
            die_off_g: 0.0,
            rock_bacteria: 1.0,
        }
    }
}

impl StartConfig {
    /// Dry sand and good live rock fresh from the shop, which lost little on the way. How little is
    /// assumed, see `docs/sources/cycling.md`.
    pub const FRESH: Self = Self {
        live_sand: false,
        die_off_g: 3.0,
        rock_bacteria: 1.0,
    };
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
    /// Small hermit crabs, which graze and scavenge on rock and sand.
    #[serde(default)]
    pub hermit_crab_count: usize,
    /// *Collonista*, tiny snails that come with live rock and multiply in the tank.
    #[serde(default)]
    pub collonista_count: usize,
    /// Emerald crabs (*Mithraculus sculptus*), out on the rock at night.
    #[serde(default)]
    pub emerald_crab_count: usize,
    /// Brittle stars (*Ophiocoma echinata*), out at night.
    #[serde(default)]
    pub brittle_star_count: usize,
    /// Banded serpent stars (*Ophiolepis superba*), out at night.
    #[serde(default)]
    pub serpent_star_count: usize,
    /// *Astraea* (*Lithopoma tectum*) and *Turbo fluctuosus* snails on rock and glass.
    #[serde(default)]
    pub astraea_count: usize,
    #[serde(default)]
    pub turbo_count: usize,
    /// Spiny star snails (*Lithopoma phoebium*).
    #[serde(default)]
    pub star_snail_count: usize,
    /// Collector urchins (*Tripneustes gratilla*), and the test diameter (m) they are put in with.
    #[serde(default)]
    pub urchin_count: usize,
    /// Long-spined urchins (*Diadema setosum*).
    #[serde(default)]
    pub diadema_count: usize,
    #[serde(default = "young_urchin_m")]
    pub urchin_diameter_m: f32,
    /// Black sea cucumbers (*Holothuria atra*), and the length (m) they are put in with.
    #[serde(default)]
    pub cucumber_count: usize,
    #[serde(default = "small_cucumber_m")]
    pub cucumber_length_m: f32,
    /// Sand-sifting stars (*Archaster typicus*).
    #[serde(default)]
    pub sand_star_count: usize,
    /// Shrimps, in the order of [`crate::shrimp::ShrimpSpecies::ALL`].
    #[serde(default, deserialize_with = "some_species")]
    pub shrimps: [usize; ShrimpSpecies::ALL.len()],
    /// Animals that stay where they settle, in the order of [`crate::settled::SettledSpecies::ALL`].
    #[serde(default, deserialize_with = "some_species")]
    pub settled: [usize; SettledSpecies::ALL.len()],
    /// Fishes, in the order of [`crate::fish::FishSpecies::ALL`].
    #[serde(default, deserialize_with = "some_species")]
    pub fishes: [usize; FishSpecies::ALL.len()],
}

/// A config from before some species existed lists fewer.
fn some_species<'de, D: serde::Deserializer<'de>, const N: usize>(
    d: D,
) -> Result<[usize; N], D::Error> {
    let given = Vec::<usize>::deserialize(d)?;
    Ok(std::array::from_fn(|k| given.get(k).copied().unwrap_or(0)))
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
            SnailSpecies::HermitCrab => self.hermit_crab_count,
            SnailSpecies::Collonista => self.collonista_count,
            SnailSpecies::EmeraldCrab => self.emerald_crab_count,
            SnailSpecies::BrittleStar => self.brittle_star_count,
            SnailSpecies::SerpentStar => self.serpent_star_count,
            SnailSpecies::Astraea => self.astraea_count,
            SnailSpecies::Turbo => self.turbo_count,
            SnailSpecies::StarSnail => self.star_snail_count,
        }
    }

    /// Size (m) that urchins of a species are put in with.
    pub fn young_urchin_m(&self, species: UrchinSpecies) -> f32 {
        /// A young long-spined urchin as sold (assumed).
        const YOUNG_DIADEMA_M: f32 = 0.03;
        match species {
            UrchinSpecies::Tripneustes => self.urchin_diameter_m,
            UrchinSpecies::Diadema => YOUNG_DIADEMA_M,
        }
    }

    pub fn urchins_mut(&mut self, species: UrchinSpecies) -> &mut usize {
        match species {
            UrchinSpecies::Tripneustes => &mut self.urchin_count,
            UrchinSpecies::Diadema => &mut self.diadema_count,
        }
    }

    pub fn snails_mut(&mut self, species: SnailSpecies) -> &mut usize {
        match species {
            SnailSpecies::Trochus => &mut self.trochus_count,
            SnailSpecies::Cerith => &mut self.cerith_count,
            SnailSpecies::Stomatella => &mut self.stomatella_count,
            SnailSpecies::Columbella => &mut self.columbella_count,
            SnailSpecies::Nassarius => &mut self.nassarius_count,
            SnailSpecies::HermitCrab => &mut self.hermit_crab_count,
            SnailSpecies::Collonista => &mut self.collonista_count,
            SnailSpecies::EmeraldCrab => &mut self.emerald_crab_count,
            SnailSpecies::BrittleStar => &mut self.brittle_star_count,
            SnailSpecies::SerpentStar => &mut self.serpent_star_count,
            SnailSpecies::Astraea => &mut self.astraea_count,
            SnailSpecies::Turbo => &mut self.turbo_count,
            SnailSpecies::StarSnail => &mut self.star_snail_count,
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
            hermit_crab_count: 0,
            collonista_count: 0,
            emerald_crab_count: 0,
            brittle_star_count: 0,
            serpent_star_count: 0,
            astraea_count: 0,
            turbo_count: 0,
            star_snail_count: 0,
            urchin_count: 0,
            diadema_count: 0,
            urchin_diameter_m: young_urchin_m(),
            cucumber_count: 0,
            cucumber_length_m: small_cucumber_m(),
            sand_star_count: 0,
            shrimps: [0; ShrimpSpecies::ALL.len()],
            settled: [0; SettledSpecies::ALL.len()],
            fishes: [0; FishSpecies::ALL.len()],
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
    /// Wipe the panes kept clean every so many days; algae grow on them in between. 0 keeps them bare.
    #[serde(default)]
    pub wipe_glass_days: f32,
    #[serde(default)]
    pub feeding: FeedingConfig,
    #[serde(default)]
    pub cleanup_crew: CleanupCrewConfig,
    /// What the sand and rock are like on the first day.
    #[serde(default)]
    pub start: StartConfig,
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
    /// Regular water changes (see [`crate::water_care`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_change: Option<crate::water_care::WaterChangeConfig>,
    /// Limewater and two-part dosing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dosing: Option<crate::water_care::DosingConfig>,
    /// Protein skimmer, if there is one (see [`crate::skimmer`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skimmer: Option<crate::skimmer::SkimmerConfig>,
    /// Surface water that a surface skimmer in the tank draws in and mixes back (L/h, 0 = none).
    #[serde(default)]
    pub surface_skimmer_lph: f32,
    /// Second tank that shares the water (see [`crate::refugium`]). In a [`crate::ReefWorld`] it has moved
    /// to `ReefWorld::refugium`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refugium: Option<Box<crate::refugium::RefugiumConfig>>,
    /// Name of the tank in [`crate::showcase::SHOWCASES`] this one was laid out as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub showcase: Option<String>,
}

impl TankConfig {
    /// Panes that algae grow on: also those kept clean, if they are only wiped now and then.
    pub fn grown_glass(&self) -> GlassAlgaePolicy {
        if self.wipe_glass_days > 0.0 {
            GlassAlgaePolicy {
                front: PanePolicy::Natural,
                back: PanePolicy::Natural,
                left: PanePolicy::Natural,
                right: PanePolicy::Natural,
            }
        } else {
            self.glass_algae_policy
        }
    }

    /// Start with dry sand and fresh live rock, and nothing else in the tank: no animals, corals or
    /// *Sargassum*, and no food.
    pub fn start_fresh(&mut self) {
        self.start = StartConfig::FRESH;
        self.start_empty();
    }

    /// No animals, corals or *Sargassum*, and no food.
    pub fn start_empty(&mut self) {
        self.feeding.daily_feed_grams = 0.0;
        self.feeding.nori_g_per_day = 0.0;
        self.cleanup_crew = CleanupCrewConfig {
            trochus_count: 0,
            cerith_count: 0,
            ..Default::default()
        };
        self.macroalga.sargassum = false;
        self.macroalga.seaweeds = Default::default();
        self.corals = Default::default();
        self.mat_corals = Default::default();
    }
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
            wipe_glass_days: 0.0,
            feeding: FeedingConfig::default(),
            cleanup_crew: CleanupCrewConfig::default(),
            start: StartConfig::default(),
            wavebox: None,
            macroalga: Default::default(),
            corals: Default::default(),
            mat_corals: Default::default(),
            held_water: None,
            water_change: None,
            dosing: None,
            skimmer: None,
            surface_skimmer_lph: 0.0,
            refugium: None,
            showcase: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A checkpoint holds the config of its time, which knew fewer species.
    #[test]
    fn a_config_from_before_some_species_loads() {
        let new = serde_json::to_value(CleanupCrewConfig::default()).unwrap();
        for list in ["shrimps", "settled", "fishes"] {
            let mut old = new.clone();
            old[list].as_array_mut().expect(list).pop();
            serde_json::from_value::<CleanupCrewConfig>(old).expect(list);
        }
    }
}
