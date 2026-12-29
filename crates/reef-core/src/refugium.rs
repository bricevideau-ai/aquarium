//! A refugium: a second tank, set up like any other, that shares its water with the first.
//!
//! Water of the main tank falls into the refugium, and a pump brings as much back. Both pipes end in the
//! tanks as pumps of their own ([`PumpConfig::pipe`]), so that width, place and direction of their
//! outlets move the water there. Where the water is taken in is not asked for: 500 L/h drawn in
//! evenly from all sides move at 2 mm/s 7 cm away already. Sources in `docs/sources/refugium.md`.

use crate::config::{PhotoperiodConfig, StartConfig, TankConfig};
use crate::flow::FlowSolveOptions;
use crate::light::LightSolveOptions;
use crate::pumps::{PumpConfig, PumpSchedule};
use crate::world::ReefWorld;
use reef_kernels::chem::{N_SPECIES, SP_O2};
use reef_kernels::units::SECONDS_PER_HOUR;

/// How often the water of the refugium may be renewed in one of its steps, and how short these get.
const RENEWED_PER_STEP: f64 = 1.0;
const MOST_STEPS: f64 = 6.0;
/// Flow between the tanks (L/h).
const LEAST_LPH: f32 = 10.0;
const MOST_LPH: f32 = 5000.0;

/// Its lamp, relative to that of the main tank, which has twice its area: as much light on each square metre.
const LAMP: f32 = 0.5;
/// The glass ends this far above the water (m).
const RIM_M: f32 = 0.04;
/// Where the heater hangs: from the right pane and the back pane (m), and up to this share of the water.
const HEATER_M: [f32; 2] = [0.05, 0.04];
const HEATER_UP: f32 = 0.4;
/// The lamp is this long and wide, relative to the tank.
const PANEL: f32 = 0.5;
const PANELS_WIDE: f32 = 3.0;
/// The end of the pipe is near the surface in the back corner, this far from the panes and the surface (m).
const PIPE_M: f32 = 0.05;
const PIPE_RADIUS_M: f32 = 0.010;
/// Its water runs along the back pane, and a little away from it.
const PIPE_AIM: [f32; 3] = [-0.85, 0.0, 0.5];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RefugiumConfig {
    /// Water that runs through it.
    pub flow_lph: f32,
    pub tank: TankConfig,
}

impl Default for RefugiumConfig {
    /// About 30 L with a little sand, a rock and *Sargassum*, lit while the main tank is dark.
    fn default() -> Self {
        let mut tank = TankConfig::default();
        tank.dimensions.length_x = 0.40;
        tank.dimensions.depth_z = 0.30;
        tank.dimensions.height_y = 0.34;
        tank.dimensions.water_surface_y = 0.30;
        tank.bed.plenum_height_m = 0.0;
        tank.bed.sand_mean_depth_m = 0.03;
        tank.light.center_xz = [0.20, 0.15];
        tank.light.mount_y_m = 0.46;
        tank.light.panel_size_xz = [0.20, 0.10];
        tank.light.peak_flux_umol_s = tank.light.peak_flux_umol_s.map(|f| LAMP * f);
        tank.light.radiant_heat_w_at_peak *= LAMP;
        tank.thermal.heater_pos = [0.35, 0.12, 0.04];
        tank.pumps = Vec::new();
        tank.start = StartConfig::default();
        tank.start_empty();
        tank.macroalga.sargassum = true;
        let mut refugium = Self {
            flow_lph: 200.0,
            tank,
        };
        refugium.light_opposite(&TankConfig::default().light.photoperiod);
        refugium
    }
}

impl RefugiumConfig {
    /// The usual one in another size: length, height of the water and depth (m), lamp and all.
    pub fn sized(size_m: [f32; 3], flow_lph: f32) -> Self {
        const LEAST: [f32; 3] = [0.24, 0.20, 0.20];
        const MOST: [f32; 3] = [1.20, 0.60, 0.60];
        let [length, water, depth]: [f32; 3] =
            std::array::from_fn(|k| size_m[k].clamp(LEAST[k], MOST[k]));
        let mut refugium = Self {
            flow_lph,
            ..Default::default()
        };
        let tank = &mut refugium.tank;
        let was = tank.dimensions;
        let larger = length * depth / (was.length_x * was.depth_z);
        let higher = water - was.water_surface_y;
        tank.dimensions.length_x = length;
        tank.dimensions.depth_z = depth;
        tank.dimensions.height_y = water + RIM_M;
        tank.dimensions.water_surface_y = water;
        let lamp = &mut tank.light;
        lamp.center_xz = [0.5 * length, 0.5 * depth];
        lamp.mount_y_m += higher;
        lamp.panel_size_xz = [PANEL * length, depth / PANELS_WIDE];
        lamp.peak_flux_umol_s = lamp.peak_flux_umol_s.map(|f| f * larger);
        lamp.radiant_heat_w_at_peak *= larger;
        tank.thermal.heater_pos = [length - HEATER_M[0], HEATER_UP * water, HEATER_M[1]];
        refugium
    }

    /// Light the refugium while the main tank, lit by `main`, is dark.
    pub fn light_opposite(&mut self, main: &PhotoperiodConfig) {
        self.tank.light.photoperiod = main.opposite();
    }
}

#[derive(Clone, Debug)]
pub struct Refugium {
    pub flow_lph: f32,
    pub world: ReefWorld,
    /// What went from the main tank into it since the tank was built or loaded, less what came back
    /// (`mol`). Not saved.
    pub taken_mol: [f64; N_SPECIES],
    /// The two have changed places: this is the main tank ([`ReefWorld::switch_tanks`]).
    pub main: bool,
}

/// `pumps` for `tank` with one end of a pipe among them, through which `flow_lph` run.
pub(crate) fn with_pipe(
    tank: &TankConfig,
    mut pumps: Vec<PumpConfig>,
    flow_lph: f32,
) -> Vec<PumpConfig> {
    if !pumps.iter().any(|p| p.pipe) {
        let d = tank.dimensions;
        let pipe = PumpConfig {
            name: "pipe".to_string(),
            position: [d.length_x - PIPE_M, d.water_surface_y - PIPE_M, PIPE_M],
            aim_dir: PIPE_AIM,
            nozzle_radius_m: PIPE_RADIUS_M,
            power_w: 0.0,
            pipe: true,
            ..Default::default()
        };
        pumps.push(pipe.clamped(tank));
    }
    for p in pumps.iter_mut().filter(|p| p.pipe) {
        p.flow_rate_lph = flow_lph;
        p.schedule = PumpSchedule::Steady;
    }
    pumps
}

impl TankConfig {
    /// Lay the pipes between this tank and its refugium, if it has one, or take them out.
    pub(crate) fn lay_pipes(&mut self) {
        match self.refugium.as_deref_mut() {
            Some(r) => {
                r.flow_lph = r.flow_lph.clamp(LEAST_LPH, MOST_LPH);
                // One refugium is enough
                r.tank.refugium = None;
                r.tank.thermal.initial_salinity_ppt = self.thermal.initial_salinity_ppt;
                let pumps = std::mem::take(&mut r.tank.pumps);
                r.tank.pumps = with_pipe(&r.tank, pumps, r.flow_lph);
                let flow_lph = r.flow_lph;
                let pumps = std::mem::take(&mut self.pumps);
                self.pumps = with_pipe(self, pumps, flow_lph);
            }
            None => self.pumps.retain(|p| !p.pipe),
        }
    }
}

impl ReefWorld {
    /// The tank's config, with that of its refugium.
    pub fn whole_config(&self) -> TankConfig {
        let mut config = self.config.clone();
        config.refugium = self.refugium.as_ref().map(|r| {
            Box::new(RefugiumConfig {
                flow_lph: r.flow_lph,
                tank: r.world.config.clone(),
            })
        });
        config
    }

    /// Give the tank a refugium, another one, or none.
    pub fn set_refugium(
        &mut self,
        refugium: Option<RefugiumConfig>,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) {
        self.config.refugium = refugium.map(Box::new);
        let had = self.config.pumps.clone();
        self.config.lay_pipes();
        self.refugium = None;
        if let Some(r) = self.config.refugium.take() {
            let world = ReefWorld::build(r.tank, flow_opts, light_opts);
            self.join(world, r.flow_lph);
        }
        if self.config.pumps != had {
            self.set_pumps(self.config.pumps.clone(), flow_opts);
        }
    }

    /// Take a tank that has its pipe as the refugium.
    fn join(&mut self, mut world: ReefWorld, flow_lph: f32) {
        world.start_hour_of_day = self.start_hour_of_day;
        world.sim_time_s = self.sim_time_s;
        self.refugium = Some(Box::new(Refugium {
            flow_lph,
            world,
            taken_mol: [0.0; N_SPECIES],
            main: false,
        }));
    }

    /// Let other water run between the two tanks.
    pub fn set_refugium_flow(&mut self, flow_lph: f32, flow_opts: FlowSolveOptions) {
        let Some(r) = self.refugium.as_deref_mut() else {
            return;
        };
        r.flow_lph = flow_lph.clamp(LEAST_LPH, MOST_LPH);
        let pumps = r.world.config.pumps.clone();
        r.world.config.pumps = with_pipe(&r.world.config, pumps, r.flow_lph);
        r.world.set_pumps(r.world.config.pumps.clone(), flow_opts);
        self.set_pumps(self.config.pumps.clone(), flow_opts);
    }

    /// Whether this is the refugium, and the main tank is in its place ([`Self::switch_tanks`]).
    pub fn is_refugium(&self) -> bool {
        self.refugium.as_ref().is_some_and(|r| r.main)
    }

    /// Put the other tank in front, so that everything done to a tank is done to that one. Both go on
    /// as before.
    pub fn switch_tanks(&mut self) {
        let Some(mut r) = self.refugium.take() else {
            return;
        };
        std::mem::swap(self, &mut r.world);
        r.main = !r.main;
        self.refugium = Some(r);
    }

    /// Build another tank in place of this one, which keeps the tank it shares its water with.
    pub fn rebuild(
        &mut self,
        mut config: TankConfig,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) {
        config.refugium = None;
        let other = self.refugium.take();
        if let Some(r) = &other {
            let pumps = std::mem::take(&mut config.pumps);
            config.pumps = with_pipe(&config, pumps, r.flow_lph);
        }
        let (hour, time_s) = (self.start_hour_of_day, self.sim_time_s);
        *self = Self::build(config, flow_opts, light_opts);
        (self.start_hour_of_day, self.sim_time_s) = (hour, time_s);
        self.refugium = other;
    }

    /// `mol` of a species in the tank and its refugium.
    pub fn species_mol_with_refugium(&self, sp: usize) -> f64 {
        let there = self.refugium.as_ref();
        self.total_species_mol(sp) + there.map_or(0.0, |r| r.world.total_species_mol(sp))
    }

    /// Let the refugium live through the same `dt_s` as the tank just did, while water runs through it.
    pub(crate) fn step_refugium(&mut self, dt_s: f32) {
        let Some(mut r) = self.refugium.take() else {
            return;
        };
        let volume = |w: &ReefWorld| w.bulk_chem.open_water(&w.flow, SP_O2).0.max(1e-6);
        let volumes = [volume(self), volume(&r.world)];
        let passed_m3 = r.flow_lph as f64 * 1e-3 * dt_s as f64 / SECONDS_PER_HOUR as f64;
        let steps = (passed_m3 / volumes[1] / RENEWED_PER_STEP)
            .ceil()
            .clamp(1.0, MOST_STEPS);
        for _ in 0..steps as usize {
            r.world.step_seconds(dt_s / steps as f32);
            self.share_water(&mut r, volumes, passed_m3 / steps);
        }
        self.refugium = Some(r);
    }

    /// `passed_m3` run through both tanks of `volumes`, each mixed much faster than its water is
    /// renewed: what is unlike between them fades exponentially.
    fn share_water(&mut self, r: &mut Refugium, volumes: [f64; 2], passed_m3: f64) {
        let [here, there] = volumes;
        let per_m3 = 1.0 / here + 1.0 / there;
        // Water that changes places, as if all at once (m^3)
        let swapped = (1.0 - (-passed_m3 * per_m3).exp()) / per_m3;
        let (a, b) = (&mut *self, &mut r.world);
        for (sp, taken) in r.taken_mol.iter_mut().enumerate() {
            let (held, holds) = (
                a.bulk_chem.open_water(&a.flow, sp).1,
                b.bulk_chem.open_water(&b.flow, sp).1,
            );
            let (out, back) = (held * swapped / here, holds * swapped / there);
            a.bulk_chem.scale_open_water(sp, 1.0 - swapped / here);
            b.bulk_chem.scale_open_water(sp, 1.0 - swapped / there);
            a.bulk_chem.add(sp, back / here);
            b.bulk_chem.add(sp, out / there);
            *taken += out - back;
        }

        // What drifts in the water, its silicate and its heat
        let swap = |x: &mut f32, y: &mut f32, [per_x, per_y]: [f64; 2]| {
            let (out, back) = (*x as f64 * swapped / per_x, *y as f64 * swapped / per_y);
            *x += (back - out) as f32;
            *y += (out - back) as f32;
        };
        swap(
            &mut a.ecology.suspended_detritus_g,
            &mut b.ecology.suspended_detritus_g,
            volumes,
        );
        swap(
            &mut a.ecology.drifting_waste_g,
            &mut b.ecology.drifting_waste_g,
            volumes,
        );
        let unlike = (a.ecology.silicate_umol_l - b.ecology.silicate_umol_l) as f64 * swapped;
        a.ecology.silicate_umol_l -= (unlike / here) as f32;
        b.ecology.silicate_umol_l += (unlike / there) as f32;
        let unlike = (a.thermal.mean_water_temp_c(&a.flow) - b.thermal.mean_water_temp_c(&b.flow))
            as f64
            * swapped;
        a.thermal.warm(-(unlike / here) as f32);
        b.thermal.warm((unlike / there) as f32);
    }
}
