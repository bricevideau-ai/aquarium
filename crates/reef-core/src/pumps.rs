//! Pumps: where each stands, how it runs over time, and all of them together.

use reef_kernels::units::LPH_PER_M3_S;
use serde::{Deserialize, Serialize};

use crate::config::TankConfig;

/// How the flow of a pump goes over time. All pumps share one clock, so their starts set who runs when.
/// `low` is the share of the full flow that is left while a pump rests.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case", from = "StoredSchedule")]
pub enum PumpSchedule {
    Steady,
    /// Comes on at `start_s`, begins to stop `on_s` later, and again every `period_s`. Both take `ramp_s`.
    Square {
        start_s: f32,
        period_s: f32,
        on_s: f32,
        ramp_s: f32,
        low: f32,
    },
    /// Lowest at `start_s`, highest half a period later.
    Sine {
        start_s: f32,
        period_s: f32,
        low: f32,
    },
}

/// Schedules as files may have them: `Pulse` was the only one that was not steady up to format 21.
#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
enum StoredSchedule {
    Steady,
    Square {
        #[serde(default)]
        start_s: f32,
        period_s: f32,
        on_s: f32,
        #[serde(default = "usual_ramp_s")]
        ramp_s: f32,
        #[serde(default)]
        low: f32,
    },
    Sine {
        #[serde(default)]
        start_s: f32,
        period_s: f32,
        #[serde(default)]
        low: f32,
    },
    Pulse {
        min_frac: f32,
        period_s: f32,
        phase_s: f32,
    },
}

fn usual_ramp_s() -> f32 {
    PumpSchedule::RAMP_S
}

impl From<StoredSchedule> for PumpSchedule {
    fn from(s: StoredSchedule) -> Self {
        match s {
            StoredSchedule::Steady => Self::Steady,
            StoredSchedule::Square {
                start_s,
                period_s,
                on_s,
                ramp_s,
                low,
            } => Self::Square {
                start_s,
                period_s,
                on_s,
                ramp_s,
                low,
            },
            StoredSchedule::Sine {
                start_s,
                period_s,
                low,
            } => Self::Sine {
                start_s,
                period_s,
                low,
            },
            // It was halfway up at its start
            StoredSchedule::Pulse {
                min_frac,
                period_s,
                phase_s,
            } => Self::Square {
                start_s: (-phase_s - 0.5 * Self::RAMP_S).rem_euclid(period_s.max(0.1)),
                period_s,
                on_s: 0.5 * period_s,
                ramp_s: Self::RAMP_S,
                low: min_frac,
            },
        }
        .clamped()
    }
}

impl PumpSchedule {
    /// How long a pump takes to come up to speed or to stop, unless told otherwise (s, assumed).
    pub const RAMP_S: f32 = 1.0;
    /// Shortest and longest period (s). The flow is averaged over whole periods.
    pub const PERIOD_S: [f32; 2] = [1.0, 120.0];

    /// With every number in its range.
    pub fn clamped(self) -> Self {
        let period = |p: f32| p.clamp(Self::PERIOD_S[0], Self::PERIOD_S[1]);
        match self {
            Self::Steady => self,
            Self::Square {
                start_s,
                period_s,
                on_s,
                ramp_s,
                low,
            } => {
                let period_s = period(period_s);
                let on_s = on_s.clamp(0.0, period_s);
                Self::Square {
                    start_s: start_s.rem_euclid(period_s),
                    period_s,
                    on_s,
                    ramp_s: ramp_s.clamp(0.0, on_s.min(period_s - on_s)),
                    low: low.clamp(0.0, 1.0),
                }
            }
            Self::Sine {
                start_s,
                period_s,
                low,
            } => {
                let period_s = period(period_s);
                Self::Sine {
                    start_s: start_s.rem_euclid(period_s),
                    period_s,
                    low: low.clamp(0.0, 1.0),
                }
            }
        }
    }

    pub fn period_s(&self) -> Option<f32> {
        match *self {
            Self::Steady => None,
            Self::Square { period_s, .. } | Self::Sine { period_s, .. } => Some(period_s),
        }
    }

    /// Share of the full flow at time `t` (s).
    pub fn flow_at(&self, t: f64) -> f32 {
        let since =
            |start_s: f32, period_s: f32| (t - start_s as f64).rem_euclid(period_s as f64) as f32;
        match *self {
            Self::Steady => 1.0,
            Self::Square {
                start_s,
                period_s,
                on_s,
                ramp_s,
                low,
            } => {
                let t = since(start_s, period_s);
                let share = |t: f32| {
                    if ramp_s > 0.0 {
                        (t / ramp_s).min(1.0)
                    } else {
                        1.0
                    }
                };
                let up = if on_s >= period_s {
                    1.0
                } else if t < on_s {
                    share(t)
                } else {
                    1.0 - share(t - on_s)
                };
                low + (1.0 - low) * up
            }
            Self::Sine {
                start_s,
                period_s,
                low,
            } => {
                let turn = since(start_s, period_s) / period_s;
                low + (1.0 - low) * 0.5 * (1.0 - (std::f32::consts::TAU * turn).cos())
            }
        }
    }

    /// Mean flow over a period, relative to the full flow.
    pub fn mean_flow(&self) -> f32 {
        match *self {
            Self::Steady => 1.0,
            Self::Square {
                period_s,
                on_s,
                low,
                ..
            } => low + (1.0 - low) * on_s / period_s,
            Self::Sine { low, .. } => 0.5 * (1.0 + low),
        }
    }

    /// Mean power over a period, relative to that at full flow: it goes with the cube of the flow.
    pub fn mean_power(&self) -> f32 {
        const PARTS: usize = 256;
        let Some(period) = self.period_s() else {
            return 1.0;
        };
        let at = |i: usize| self.flow_at((i as f64 + 0.5) / PARTS as f64 * period as f64);
        (0..PARTS).map(|i| at(i).powi(3)).sum::<f32>() / PARTS as f32
    }
}

/// Pumps from the `[[pumps]]` of a TOML file, such as the `tank.toml` that a run writes. What a pump
/// leaves out is as in the left one of the default pair.
pub fn read_pumps(toml_text: &str) -> Result<Vec<PumpConfig>, String> {
    #[derive(Deserialize)]
    struct File {
        pumps: Vec<PumpConfig>,
    }
    let file: File = toml::from_str(toml_text).map_err(|e| e.to_string())?;
    if file.pumps.len() > TankConfig::MOST_PUMPS {
        return Err(format!("more than {} pumps", TankConfig::MOST_PUMPS));
    }
    Ok(file.pumps)
}

/// The time after which all pumps do the same again (s), `None` if all are steady. If their periods
/// do not fit into each other within `MOST_S`, the time after which they nearly do.
pub fn common_cycle_s(pumps: &[PumpConfig]) -> Option<f32> {
    /// Each more second takes as long to solve
    const MOST_S: f32 = 120.0;
    /// How far a pump may be from the end of its period, in periods
    const CLOSE: f32 = 0.01;
    let periods: Vec<f32> = pumps
        .iter()
        .filter(|p| p.flow_rate_lph > 0.0)
        .filter_map(|p| p.schedule.period_s())
        .collect();
    let longest = periods.iter().copied().reduce(f32::max)?;
    let off = |cycle: f32| {
        periods
            .iter()
            .map(|p| (cycle / p - (cycle / p).round()).abs())
            .fold(0.0, f32::max)
    };
    let cycles = (1..=((MOST_S / longest) as usize).max(1)).map(|k| k as f32 * longest);
    let mut best = (f32::MAX, longest);
    for cycle in cycles {
        let off = off(cycle);
        if off < CLOSE {
            return Some(cycle);
        }
        if off < best.0 {
            best = (off, cycle);
        }
    }
    Some(best.1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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
    /// The end of the pipe from the other tank ([`crate::refugium`]): it runs steadily, and its flow is
    /// that between the tanks.
    pub pipe: bool,
}

impl Default for PumpConfig {
    fn default() -> Self {
        Self::default_jaubert_nano()
    }
}

impl PumpConfig {
    /// With every number in a range that pumps and the flow solver can take, and clear of the glass,
    /// the sand and the surface.
    pub fn clamped(mut self, tank: &TankConfig) -> Self {
        /// Strongest pump (L/h), and the widest outlet (m).
        const MOST_LPH: f32 = 20_000.0;
        const WIDEST_M: f32 = 0.05;
        const CLEAR_M: f32 = 0.03;
        let d = &tank.dimensions;
        let sand = tank.bed.plenum_height_m + tank.bed.sand_mean_depth_m;
        let ends = [
            [CLEAR_M, d.length_x - CLEAR_M],
            [sand + CLEAR_M, d.water_surface_y - CLEAR_M],
            [CLEAR_M, d.depth_z - CLEAR_M],
        ];
        for (x, [low, high]) in self.position.iter_mut().zip(ends) {
            *x = x.clamp(low, high);
        }
        self.aim_dir = self.normalized_dir();
        self.flow_rate_lph = self.flow_rate_lph.clamp(0.0, MOST_LPH);
        self.nozzle_radius_m = self.nozzle_radius_m.clamp(Self::NARROWEST_M, WIDEST_M);
        self.schedule = self.schedule.clamped();
        self
    }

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
            pipe: false,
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

    /// Radius of the narrowest outlet (m).
    const NARROWEST_M: f32 = 0.004;

    /// Mean water speed through the outlet (`m/s`).
    pub fn outlet_speed_ms(&self) -> f32 {
        let r = self.nozzle_radius_m.max(Self::NARROWEST_M);
        self.flow_rate_lph.max(0.0) / LPH_PER_M3_S / (std::f32::consts::PI * r * r)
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

impl TankConfig {
    /// The live water of the viewer runs no more pumps than this.
    pub const MOST_PUMPS: usize = 8;

    /// Shortest and longest turn of a pump (s).
    pub const PUMP_TURN_S: [f32; 2] = [1.0, 30.0];

    /// Combined flow of all pumps (`L/h`), averaged over time.
    pub fn total_flow_lph(&self) -> f32 {
        (self.pumps.iter())
            .filter(|p| !p.pipe)
            .map(|p| p.flow_rate_lph * p.schedule.mean_flow())
            .sum()
    }

    /// For how long each pump runs before the next takes over (s); `None` if they do not take turns.
    pub fn pump_turn_s(&self) -> Option<f32> {
        let pumps: Vec<_> = self.pumps.iter().filter(|p| !p.pipe).collect();
        let (first_s, turn) = match pumps.first()?.schedule {
            PumpSchedule::Square { start_s, on_s, .. } => (start_s, on_s),
            _ => return None,
        };
        let n = pumps.len().max(2) as f32;
        /// Times that differ by less are the same (s).
        const SAME_S: f32 = 1e-3;
        let same = |a: f32, b: f32| (a - b).abs() < SAME_S;
        (pumps.iter())
            .enumerate()
            .all(|(i, p)| match p.schedule {
                PumpSchedule::Square {
                    start_s,
                    period_s,
                    on_s,
                    low,
                    ..
                } => {
                    same(on_s, turn)
                        && same(period_s, turn * n)
                        && same(
                            (start_s - first_s + 0.5 * turn).rem_euclid(period_s),
                            turn * (i as f32 + 0.5),
                        )
                        && low == 0.0
                }
                _ => false,
            })
            .then_some(turn)
    }

    /// Let the pumps take turns of `turn_s` seconds, or run steadily together. The tank keeps its flow:
    /// a pump that runs alone moves as much water as all of them did together.
    pub fn set_pump_turn_s(&mut self, turn_s: Option<f32>) {
        let total_lph = self.total_flow_lph();
        let n = self.pumps.iter().filter(|p| !p.pipe).count().max(2) as f32;
        for (i, p) in self.pumps.iter_mut().filter(|p| !p.pipe).enumerate() {
            p.schedule = match turn_s.filter(|t| *t > 0.0) {
                None => PumpSchedule::Steady,
                Some(t) => {
                    let most = Self::PUMP_TURN_S[1].min(PumpSchedule::PERIOD_S[1] / n);
                    let t = t.clamp(Self::PUMP_TURN_S[0], most);
                    PumpSchedule::Square {
                        start_s: t * i as f32,
                        period_s: t * n,
                        on_s: t,
                        ramp_s: PumpSchedule::RAMP_S,
                        low: 0.0,
                    }
                    .clamped()
                }
            };
        }
        // Left as it is where only rounding changed it
        const ROUNDING: f32 = 1e-4;
        if (self.total_flow_lph() - total_lph).abs() > ROUNDING * total_lph {
            self.set_total_flow_lph(total_lph);
        }
    }

    /// Scale the pumps to a combined flow of `lph`, keeping their shares (equal if all are off).
    pub fn set_total_flow_lph(&mut self, lph: f32) {
        let own = self.pumps.iter().filter(|p| !p.pipe).count();
        let (total, n) = (self.total_flow_lph(), own.max(1) as f32);
        for p in self.pumps.iter_mut().filter(|p| !p.pipe) {
            p.flow_rate_lph = if total > 0.0 {
                p.flow_rate_lph / total * lph.max(0.0)
            } else {
                lph.max(0.0) / n / p.schedule.mean_flow().max(1e-3)
            };
        }
    }
}
