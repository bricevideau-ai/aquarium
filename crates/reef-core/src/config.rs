//! Complete serializable tank, hardware, lighting, thermal, and glass policy configurations.

use crate::ecology::SnailSpecies;
use crate::fish::FishSpecies;
pub use crate::pumps::{PumpConfig, PumpSchedule};
use crate::settled::SettledSpecies;
use crate::shrimp::ShrimpSpecies;
use crate::snail_life::N_SNAILS;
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

/// The day of the lamp: as the sun passes overhead in the tropics, in clear weather.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedPhotoperiod")]
pub struct PhotoperiodConfig {
    /// Hours at which the sun is on the horizon; the second may be past 24.
    pub sunrise_h: f32,
    pub sunset_h: f32,
    /// Fractional moonlight intensity at night (e.g., 0.005).
    pub moonlight_frac: f32,
}

/// Tanks saved before 2027 had a lamp that rose from 7 to 9 h and sank from 17 to 19 h, or half a day
/// later in a refugium. Nobody could set that, so they get the day of today.
#[derive(Deserialize)]
struct SavedPhotoperiod {
    sunrise_h: Option<f32>,
    sunset_h: Option<f32>,
    sunrise_start_h: Option<f32>,
    moonlight_frac: f32,
}

impl From<SavedPhotoperiod> for PhotoperiodConfig {
    fn from(saved: SavedPhotoperiod) -> Self {
        let usual = Self {
            moonlight_frac: saved.moonlight_frac,
            ..Default::default()
        };
        match (saved.sunrise_h, saved.sunset_h) {
            (Some(sunrise_h), Some(sunset_h)) => Self {
                sunrise_h,
                sunset_h,
                ..usual
            },
            _ if saved.sunrise_start_h.is_some_and(|h| h > 12.0) => usual.opposite(),
            _ => usual,
        }
    }
}

impl Default for PhotoperiodConfig {
    fn default() -> Self {
        Self {
            sunrise_h: 6.0,
            sunset_h: 18.0,
            moonlight_frac: 0.003,
        }
    }
}

/// Light under a clear sky with the sun `height_deg` above the horizon, relative to that with the sun
/// overhead: Haurwitz (1945) by day, twilight at and below the horizon.
fn clear_sky(height_deg: f32) -> f32 {
    /// What the air takes of light that comes straight down.
    const AIR: f32 = 0.059;
    /// Light at sunset, and by how many degrees the sun sinks until a tenth of it is left.
    const AT_SUNSET: f32 = 0.004;
    const TENTH_DEG: f32 = 2.9;
    let up = height_deg.to_radians().sin();
    let day = if up > 0.0 {
        up * (AIR - AIR / up).exp()
    } else {
        0.0
    };
    day.max(AT_SUNSET * 10f32.powf(height_deg.min(0.0) / TENTH_DEG))
}

impl PhotoperiodConfig {
    /// Light at noon against the light that the lamp, the corals and all light maps are given for. That
    /// is what would bring the same light in a day if it shone evenly for ten hours, as lamps over a
    /// reef tank do and as growth was fitted to.
    pub const NOON: f32 = 1.348;

    /// Lit for as long, half a day later.
    pub fn opposite(&self) -> Self {
        let later = if self.sunrise_h < 12.0 { 12.0 } else { -12.0 };
        Self {
            sunrise_h: self.sunrise_h + later,
            sunset_h: self.sunset_h + later,
            ..*self
        }
    }

    /// Part of the bright hours that falls into `[hour, hour + duration_h]`: adds up to 1 over a day.
    /// They begin two hours after sunrise and end two hours before sunset, at half the light of noon.
    pub fn share_of_bright_hours(&self, hour: f32, duration_h: f32) -> f32 {
        const LOW_SUN_H: f32 = 2.0;
        let bright_h = self.sunset_h - self.sunrise_h - 2.0 * LOW_SUN_H;
        if bright_h < 0.1 {
            return duration_h / 24.0;
        }
        let from = (hour - self.sunrise_h - LOW_SUN_H).rem_euclid(24.0);
        // Bright hours from the start of a day until a time after it
        let lit = |h: f32| (h / 24.0).floor() * bright_h + h.rem_euclid(24.0).min(bright_h);
        (lit(from + duration_h) - lit(from)) / bright_h
    }

    /// Light now, from `moonlight_frac` at night to [`Self::NOON`].
    pub fn intensity_at_hour(&self, hour: f32) -> f32 {
        let day_h = (self.sunset_h - self.sunrise_h).clamp(0.1, 23.9);
        let noon = 0.5 * (self.sunrise_h + self.sunset_h);
        let from_noon = (hour - noon + 12.0).rem_euclid(24.0) - 12.0;
        let height_deg = 90.0 * (1.0 - from_noon.abs() / (0.5 * day_h));
        self.moonlight_frac + (Self::NOON - self.moonlight_frac) * clear_sky(height_deg.max(-90.0))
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
    /// UV-A (320-400 nm, `µmol/s`) at midday. Only the picture has it: nothing feeds on it or is harmed.
    #[serde(default)]
    pub uv_umol_s: f32,
    #[serde(default)]
    pub moon: Moonlight,
}

/// Colour of the light at night. Only for the picture, which shows the night far brighter than it is: what
/// lives in the tank gets [`PhotoperiodConfig::moonlight_frac`] of the daylight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moonlight {
    /// The bands of [`LightFixtureConfig::peak_flux_umol_s`], 0 to 100.
    pub percent: [f32; 5],
    /// 0 to 100.
    pub uv_percent: f32,
}

impl Default for Moonlight {
    fn default() -> Self {
        READY_MOONS[0].light
    }
}

/// A moonlight ready to choose.
pub struct ReadyMoon {
    pub name: &'static str,
    pub arg: &'static str,
    pub light: Moonlight,
}

/// The usual one first. The moon shines with the light of the sun, which it throws back redder than it
/// gets it (from 0.62 in violet to 0.92 in red, and 0.55 in UV; assumed). See `docs/sources/water-light-heat.md`.
pub const READY_MOONS: [ReadyMoon; 4] = [
    ReadyMoon {
        name: "Blue",
        arg: "blue",
        light: Moonlight {
            percent: [10.0, 45.0, 10.0, 4.0, 0.0],
            uv_percent: 0.0,
        },
    },
    ReadyMoon {
        name: "Full moon at the surface",
        arg: "moon",
        light: Moonlight {
            percent: [3.0, 7.0, 9.0, 16.0, 33.0],
            uv_percent: 2.0,
        },
    },
    ReadyMoon {
        name: "Full moon at 10 m",
        arg: "moon-10m",
        light: Moonlight {
            percent: [8.0, 17.0, 19.0, 21.0, 4.0],
            uv_percent: 4.0,
        },
    },
    ReadyMoon {
        name: "Nothing but UV",
        arg: "uv",
        light: Moonlight {
            percent: [0.0; 5],
            uv_percent: 100.0,
        },
    },
];

/// A lamp ready to choose: name, command line name, and peak light per band as in
/// [`LightFixtureConfig::peak_flux_umol_s`].
pub struct ReadyLamp {
    pub name: &'static str,
    pub arg: &'static str,
    pub flux_umol_s: [f32; 5],
    /// UV-A on top of it (320-400 nm).
    pub uv_umol_s: f32,
}

/// The usual lamp first. All give the same 61 µmol/s, so that only the colours differ. Sunlight is the
/// ASTM G173-03 global spectrum (AM 1.5), corrected for a sun overhead (AM 1); under water it is weakened wavelength by wavelength with the
/// diffuse attenuation of the clearest ocean water (Smith & Baker 1981, Table I). See
/// `docs/sources/water-light-heat.md`.
pub const READY_LAMPS: [ReadyLamp; 3] = [
    ReadyLamp {
        name: "Reef LED",
        arg: "reef-led",
        flux_umol_s: [7.5, 26.0, 12.5, 9.5, 5.5],
        uv_umol_s: 0.0,
    },
    ReadyLamp {
        name: "Sun at the surface",
        arg: "sun",
        flux_umol_s: [4.0, 7.7, 9.0, 14.0, 26.3],
        uv_umol_s: 5.1,
    },
    ReadyLamp {
        name: "Sun at 10 m",
        arg: "sun-10m",
        flux_umol_s: [8.0, 16.2, 16.7, 17.0, 3.1],
        uv_umol_s: 8.5,
    },
];

/// The lamp named `text` in [`READY_LAMPS`], or five numbers separated by commas (`µmol/s`), and its UV if
/// there is a sixth.
pub fn lamp_from_text(text: &str) -> Result<([f32; 5], f32), String> {
    if let Some(lamp) = READY_LAMPS.iter().find(|l| l.arg == text) {
        return Ok((lamp.flux_umol_s, lamp.uv_umol_s));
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
    let lamp = numbers.and_then(|mut n| {
        if n.len() == 5 {
            n.push(0.0);
        }
        let [violet, royal, cyan, green, red, uv] = <[f32; 6]>::try_from(n).ok()?;
        Some(([violet, royal, cyan, green, red], uv))
    });
    lamp.ok_or_else(|| {
        let names: Vec<&str> = READY_LAMPS.iter().map(|l| l.arg).collect();
        format!(
            "needs {} or five or six numbers separated by commas",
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
            uv_umol_s: READY_LAMPS[0].uv_umol_s,
            moon: Moonlight::default(),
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
    /// Snails, crabs and brittle stars, in the order of [`SnailSpecies::ALL`]. In a file each has its own entry,
    /// such as `trochus_count`.
    #[serde(flatten, with = "snail_counts")]
    pub snails: [usize; N_SNAILS],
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
    #[serde(default, with = "crate::per_species")]
    pub shrimps: [usize; ShrimpSpecies::ALL.len()],
    /// Animals that stay where they settle, in the order of [`crate::settled::SettledSpecies::ALL`].
    #[serde(default, with = "crate::per_species")]
    pub settled: [usize; SettledSpecies::ALL.len()],
    /// Fishes, in the order of [`crate::fish::FishSpecies::ALL`].
    #[serde(default, with = "crate::per_species")]
    pub fishes: [usize; FishSpecies::ALL.len()],
}

impl CleanupCrewConfig {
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
}

/// Numbers of snails under the names of their species. One that a file does not name is not in the tank.
mod snail_counts {
    use super::{SnailSpecies, N_SNAILS};
    use serde::de::{IgnoredAny, MapAccess, Visitor};
    use serde::{Deserializer, Serializer};

    fn name(species: SnailSpecies) -> String {
        format!("{}_count", species.traits().key)
    }

    pub fn serialize<S: Serializer>(counts: &[usize; N_SNAILS], s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(SnailSpecies::ALL.map(name).iter().zip(counts))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[usize; N_SNAILS], D::Error> {
        struct Counts;
        impl<'de> Visitor<'de> for Counts {
            type Value = [usize; N_SNAILS];

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a number for each species of snail")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let names = SnailSpecies::ALL.map(name);
                let mut counts = [0; N_SNAILS];
                // The other settings of the crew come by here too
                while let Some(key) = map.next_key::<String>()? {
                    match names.iter().position(|n| *n == key) {
                        Some(k) => counts[k] = map.next_value()?,
                        None => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(counts)
            }
        }
        d.deserialize_map(Counts)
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
            snails: crate::per_species::counts(&[
                (SnailSpecies::Trochus as usize, 4),
                (SnailSpecies::Cerith as usize, 4),
            ]),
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
            snails: Default::default(),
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
        let mut old = new.clone();
        assert_eq!(old["trochus_count"], 4, "files name the snails one by one");
        old.as_object_mut().unwrap().remove("star_snail_count");
        old["turbo_count"] = 3.into();
        let old: CleanupCrewConfig = serde_json::from_value(old).unwrap();
        assert_eq!(old.snails[SnailSpecies::StarSnail as usize], 0);
        assert_eq!(old.snails[SnailSpecies::Turbo as usize], 3);
        assert_eq!(old.cucumber_length_m, small_cucumber_m());
    }
}
