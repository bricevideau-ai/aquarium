//! Bridge for the pumps (`reef_core::pumps`). A script holds them as an array with a dictionary for
//! each: `name`, `position` (m), `aim`, `flow_lph` when fully on, `nozzle_mm` (width of the outlet),
//! `mode` ("steady", "square" or "sine"), `start_s`, `period_s`, `on_s`, `ramp_s`, `low` (share of
//! the flow left at rest) and `pipe` (it is the end of the pipe from the other tank).

use godot::prelude::*;

use reef_core::worker::Job;
use reef_core::{common_cycle_s, read_pumps, PumpConfig, PumpSchedule, TankConfig};

use crate::{rockdraft, ReefController};

/// Width of an outlet in millimetres for each metre of its radius.
const MM_WIDE: f32 = 2000.0;
/// Period (s) that the panel offers for a pump that has none yet; it is on for half of it.
const PERIOD_S: f32 = 20.0;

pub fn dict(p: &PumpConfig) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("name", p.name.as_str());
    d.set("position", Vector3::from_array(p.position));
    d.set("aim", Vector3::from_array(p.normalized_dir()));
    d.set("flow_lph", p.flow_rate_lph);
    d.set("nozzle_mm", MM_WIDE * p.nozzle_radius_m);
    d.set("cone_deg", p.cone_half_angle_deg);
    d.set("power_w", p.power_w);
    let (mode, start_s, period_s, on_s, ramp_s, low) = match p.schedule {
        PumpSchedule::Steady => (
            "steady",
            0.0,
            PERIOD_S,
            0.5 * PERIOD_S,
            PumpSchedule::RAMP_S,
            0.0,
        ),
        PumpSchedule::Square {
            start_s,
            period_s,
            on_s,
            ramp_s,
            low,
        } => ("square", start_s, period_s, on_s, ramp_s, low),
        PumpSchedule::Sine {
            start_s,
            period_s,
            low,
        } => (
            "sine",
            start_s,
            period_s,
            0.5 * period_s,
            PumpSchedule::RAMP_S,
            low,
        ),
    };
    d.set("pipe", p.pipe);
    d.set("mode", mode);
    d.set("start_s", start_s);
    d.set("period_s", period_s);
    d.set("on_s", on_s);
    d.set("ramp_s", ramp_s);
    d.set("low", low);
    d
}

fn array(pumps: &[PumpConfig]) -> VarArray {
    pumps.iter().map(|p| dict(p).to_variant()).collect()
}

fn pump(d: &VarDictionary) -> PumpConfig {
    let usual = PumpConfig::default();
    let number = |key: &str, usual: f32| d.get(key).map_or(usual, |v| v.to::<f64>() as f32);
    let vector =
        |key: &str, usual: [f32; 3]| d.get(key).map_or(usual, |v| v.to::<Vector3>().to_array());
    let text = |key: &str| {
        d.get(key)
            .map_or(String::new(), |v| v.to::<GString>().to_string())
    };
    let (start_s, period_s, low) = (
        number("start_s", 0.0),
        number("period_s", PERIOD_S),
        number("low", 0.0),
    );
    PumpConfig {
        name: text("name"),
        position: vector("position", usual.position),
        aim_dir: vector("aim", usual.aim_dir),
        flow_rate_lph: number("flow_lph", usual.flow_rate_lph),
        nozzle_radius_m: number("nozzle_mm", MM_WIDE * usual.nozzle_radius_m) / MM_WIDE,
        cone_half_angle_deg: number("cone_deg", usual.cone_half_angle_deg),
        power_w: number("power_w", usual.power_w),
        pipe: d.get("pipe").is_some_and(|v| v.to()),
        schedule: match text("mode").as_str() {
            "square" => PumpSchedule::Square {
                start_s,
                period_s,
                on_s: number("on_s", 0.5 * period_s),
                ramp_s: number("ramp_s", PumpSchedule::RAMP_S),
                low,
            },
            "sine" => PumpSchedule::Sine {
                start_s,
                period_s,
                low,
            },
            _ => PumpSchedule::Steady,
        },
    }
}

/// The pumps of a script, as far as they fit into the tank.
pub fn pumps_of(pumps: &VarArray, tank: &TankConfig) -> Vec<PumpConfig> {
    pumps
        .iter_shared()
        .take(TankConfig::MOST_PUMPS)
        .map(|p| pump(&p.to::<VarDictionary>()).clamped(tank))
        .collect()
}

/// A tank that differs from the one on screen in its pumps only.
fn tank_with(pumps: &VarArray, view: Option<&TankConfig>) -> TankConfig {
    let mut tank = view.cloned().unwrap_or_default();
    tank.pumps = pumps_of(pumps, &tank);
    tank
}

impl ReefController {
    fn tank_with(&self, pumps: &VarArray) -> TankConfig {
        tank_with(pumps, self.sim.view.as_ref().map(|w| &w.config))
    }
}

#[godot_api(secondary)]
impl ReefController {
    /// The pumps in the tank, or those of a new one if there is none.
    #[func]
    fn get_pumps(&self) -> VarArray {
        match self.sim.view.as_ref() {
            Some(w) => array(&w.config.pumps),
            None => array(&PumpConfig::default_pair()),
        }
    }

    /// A pump as in a new tank, for one that has none.
    #[func]
    fn usual_pump() -> VarDictionary {
        dict(&PumpConfig::default())
    }

    /// Inner length, height and depth of the tank (m).
    #[func]
    fn tank_size(&self) -> Vector3 {
        let tank = self.sim.view.as_ref().map(|w| w.config.dimensions);
        let d = tank.unwrap_or_default();
        Vector3::new(d.length_x, d.height_y, d.depth_z)
    }

    /// `pumps` with every number in its range.
    #[func]
    fn fit_pumps(&self, pumps: VarArray) -> VarArray {
        array(&self.tank_with(&pumps).pumps)
    }

    /// `pumps` scaled to a mean flow of `flow_lph` in all.
    #[func]
    fn pumps_with_flow(&self, pumps: VarArray, flow_lph: f32) -> VarArray {
        let mut tank = self.tank_with(&pumps);
        tank.set_total_flow_lph(flow_lph);
        array(&tank.pumps)
    }

    /// `pumps` one after the other for `turn_s` seconds each, or all steady if 0, at the same mean flow.
    #[func]
    fn pumps_with_turns(&self, pumps: VarArray, turn_s: f32) -> VarArray {
        let mut tank = self.tank_with(&pumps);
        tank.set_pump_turn_s(Some(turn_s));
        array(&tank.pumps)
    }

    /// What `pumps` do together: `flow_lph` (mean), `tanks_per_hour`, `turn_s` (0 if they do not take
    /// turns), `cycle_s` after which all do the same again (0 if steady) and `fault` (empty if none).
    #[func]
    fn judge_pumps(&self, pumps: VarArray) -> VarDictionary {
        const LITERS_PER_M3: f32 = 1000.0;
        /// A pump needs this much room around its place (m).
        const ROOM_M: f32 = 0.01;
        let tank = self.tank_with(&pumps);
        let size = &tank.dimensions;
        let liters = LITERS_PER_M3 * size.length_x * size.depth_z * size.height_y;
        let flow = tank.total_flow_lph();
        let mut d = VarDictionary::new();
        d.set("flow_lph", flow);
        d.set("tanks_per_hour", flow / liters);
        d.set("turn_s", tank.pump_turn_s().unwrap_or(0.0));
        d.set("cycle_s", common_cycle_s(&tank.pumps).unwrap_or(0.0));
        let in_rock = self.sim.view.as_ref().and_then(|w| {
            let field = &w.baked.field;
            tank.pumps
                .iter()
                .position(|p| field.eval_rock_sdf(p.position) < ROOM_M)
        });
        let fault = match in_rock {
            Some(i) => format!("Pump {} is in the rock", i + 1),
            None => String::new(),
        };
        d.set("fault", fault.as_str());
        d
    }

    /// Flow of a pump at `n` evenly spread times over `seconds`, relative to its full flow.
    #[func]
    fn pump_curve(&self, pump: VarDictionary, seconds: f32, n: i32) -> PackedFloat32Array {
        let schedule = self::pump(&pump).schedule.clamped();
        (0..n.max(0))
            .map(|i| schedule.flow_at(i as f64 / (n - 1).max(1) as f64 * seconds as f64))
            .collect()
    }

    /// Pumps from a TOML file (`reef_core::read_pumps`); empty if it cannot be read.
    #[func]
    fn read_pumps(&self, path: GString) -> VarArray {
        let read = std::fs::read_to_string(path.to_string())
            .map_err(|e| e.to_string())
            .and_then(|text| read_pumps(&text));
        match read {
            Ok(pumps) => array(&pumps),
            Err(e) => {
                godot_error!("Pumps from {path}: {e}");
                VarArray::new()
            }
        }
    }

    /// Re-solve only LBM flow and 3D Darcy sand percolation for `pumps`, without resetting simulation
    /// day, water chemistry, thermal state, or coralline algae growth.
    /// Runs on the simulation thread; `poll_sim` returns `"flow"` when done.
    #[func]
    fn update_pumps(&mut self, pumps: VarArray) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        let tank = self.tank_with(&pumps);
        let flow_lph = tank.total_flow_lph();
        let pulsing = common_cycle_s(&tank.pumps).is_some();
        self.sim.submit(Job::SetPumps {
            pumps: tank.pumps,
            flow_opts: rockdraft::flow_quality(),
        });
        let patience = if pulsing { " (some minutes)" } else { "" };
        GString::from(&format!(
            "Re-solving flow for {flow_lph:.0} L/h{patience}..."
        ))
    }
}
