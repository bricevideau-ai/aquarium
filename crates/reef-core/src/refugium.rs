//! A refugium: a second tank, set up like any other, that shares its water with the first.
//!
//! Water of the main tank falls into the refugium, and a pump brings as much back. Both pipes end in the
//! tanks as pumps of their own ([`PumpConfig::pipe`]), so that width, place and direction of their
//! outlets move the water there. Where the water is taken in is not asked for: 500 L/h drawn in
//! evenly from all sides move at 2 mm/s 7 cm away already. Sources in `docs/sources/refugium.md`.

use crate::config::{PhotoperiodConfig, StartConfig, TankConfig};
use crate::flow::FlowSolveOptions;
use crate::light::LightSolveOptions;
use crate::pumps::PumpConfig;
use crate::world::ReefWorld;
use reef_kernels::chem::{N_SPECIES, SP_O2};

/// How often the water of the refugium may be renewed in one of its steps, and how short these get.
const RENEWED_PER_STEP: f64 = 1.0;
const MOST_STEPS: f64 = 6.0;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RefugiumConfig {
    /// Water that runs through it.
    pub flow_lph: f32,
    pub tank: TankConfig,
}

impl Default for RefugiumConfig {
    /// 27 L with a little sand, a rock and *Sargassum*, lit while the main tank is dark.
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
}

/// See that `pumps` hold the end of a pipe through which `flow_lph` run.
fn lay_pipe(tank: &mut TankConfig, flow_lph: f32) {
    if !tank.pumps.iter().any(|p| p.pipe) {
        let d = tank.dimensions;
        // Near the surface in the back corner, along the back pane
        let pipe = PumpConfig {
            name: "pipe".to_string(),
            position: [d.length_x - 0.05, d.water_surface_y - 0.05, 0.05],
            aim_dir: [-0.85, 0.0, 0.5],
            nozzle_radius_m: 0.010,
            power_w: 0.0,
            pipe: true,
            ..Default::default()
        };
        tank.pumps.push(pipe.clamped(tank));
    }
    for p in tank.pumps.iter_mut().filter(|p| p.pipe) {
        p.flow_rate_lph = flow_lph;
    }
}

impl TankConfig {
    /// Lay the pipes between this tank and its refugium, if it has one, or take them out.
    pub(crate) fn lay_pipes(&mut self) {
        match self.refugium.as_deref_mut() {
            Some(r) => {
                r.flow_lph = r.flow_lph.clamp(1.0, 5000.0);
                // One refugium is enough
                r.tank.refugium = None;
                r.tank.thermal.initial_salinity_ppt = self.thermal.initial_salinity_ppt;
                lay_pipe(&mut r.tank, r.flow_lph);
                let flow_lph = r.flow_lph;
                lay_pipe(self, flow_lph);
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

    /// Give the tank another refugium, a new one, or none.
    pub fn set_refugium(
        &mut self,
        refugium: Option<RefugiumConfig>,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) {
        let had = self.config.pumps.clone();
        self.config.refugium = refugium.map(Box::new);
        self.config.lay_pipes();
        self.refugium = self.config.refugium.take().map(|r| {
            let mut world = ReefWorld::build(r.tank, flow_opts, light_opts);
            world.start_hour_of_day = self.start_hour_of_day;
            world.sim_time_s = self.sim_time_s;
            Box::new(Refugium {
                flow_lph: r.flow_lph,
                world,
                taken_mol: [0.0; N_SPECIES],
            })
        });
        if self.config.pumps != had {
            self.set_pumps(self.config.pumps.clone(), flow_opts);
        }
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
        let passed_m3 = r.flow_lph as f64 * 1e-3 * dt_s as f64 / 3600.0;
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
        for sp in 0..N_SPECIES {
            let (held, holds) = (
                a.bulk_chem.open_water(&a.flow, sp).1,
                b.bulk_chem.open_water(&b.flow, sp).1,
            );
            let (out, back) = (held * swapped / here, holds * swapped / there);
            a.bulk_chem.scale_open_water(sp, 1.0 - swapped / here);
            b.bulk_chem.scale_open_water(sp, 1.0 - swapped / there);
            a.bulk_chem.add(sp, back / here);
            b.bulk_chem.add(sp, out / there);
            r.taken_mol[sp] += out - back;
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
