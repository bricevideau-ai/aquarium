//! Top-level `ReefWorld` orchestrating Phase 0 bake and Phase 1 flow, light, and thermal stepping.

use reef_procgen::{bake_aquascape, AquascapeField, BakedAquascape};

use crate::config::TankConfig;
use crate::flow::{solve_quasi_steady_flow, FlowFieldCache, FlowSolveOptions};
use crate::light::{solve_spectral_light, LightFieldCache, LightSolveOptions};
use crate::thermal::{ThermalState, ThermalTelemetry};

#[derive(Clone, Debug)]
pub struct ReefWorld {
    pub config: TankConfig,
    pub baked: BakedAquascape,
    pub flow: FlowFieldCache,
    pub light: LightFieldCache,
    pub thermal: ThermalState,
    pub sim_time_s: f64,
    pub start_hour_of_day: f32,
}

impl ReefWorld {
    pub fn build(
        mut config: TankConfig,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) -> Self {
        let field = AquascapeField::from_config(
            config.dimensions,
            config.bed.clone(),
            &config.aquascape,
        );
        // Save the concrete generated rock pieces back into config so snapshots are 100% reproducible
        config.aquascape.pieces = field.pieces.clone();

        let baked = bake_aquascape(field);
        let flow = solve_quasi_steady_flow(&baked, &config.pumps, flow_opts);
        let light = solve_spectral_light(&baked, &flow, &config.light, light_opts);
        let thermal = ThermalState::new(&baked, &config, &flow);

        Self {
            config,
            baked,
            flow,
            light,
            thermal,
            sim_time_s: 0.0,
            start_hour_of_day: 8.0,
        }
    }

    pub fn hour_of_day(&self) -> f32 {
        (self.start_hour_of_day + (self.sim_time_s / 3600.0) as f32).rem_euclid(24.0)
    }

    /// Advance the decoupled slow simulation (currently Phase 1 thermal + diurnal photoperiod).
    pub fn step_seconds(&mut self, dt_s: f32) -> ThermalTelemetry {
        let hour = self.hour_of_day();
        let telem = self.thermal.step(&self.config, &self.flow, hour, dt_s, false);
        self.sim_time_s += dt_s as f64;
        telem
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PumpConfig;
    use reef_procgen::{AquascapeConfig, AquascapePreset};

    #[test]
    fn phase1_lbm_quiescence_and_flow_scaling() {
        let mut cfg_zero = TankConfig::default();
        cfg_zero.pumps.clear();
        let w_zero = ReefWorld::build(
            cfg_zero,
            FlowSolveOptions {
                coarse_steps: 0,
                warmup_steps: 100,
                average_steps: 30,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 4,
                bounce_samples: 4,
                volume_samples: 4,
                ..Default::default()
            },
        );
        assert!(
            w_zero.flow.max_speed_ms < 1e-5,
            "Zero-pump tank should stay quiescent, got max_speed={}",
            w_zero.flow.max_speed_ms
        );
        assert!(
            w_zero.flow.mass_drift_rel < 1e-3,
            "Mass drift too large: {}",
            w_zero.flow.mass_drift_rel
        );

        // Compare gentle Jaubert nano (300 L/h) vs aggressive wavemaker (1800 L/h)
        let mut cfg_gentle = TankConfig::default();
        cfg_gentle.pumps = vec![PumpConfig {
            flow_rate_lph: 300.0,
            ..PumpConfig::default_jaubert_nano()
        }];
        let mut cfg_strong = TankConfig::default();
        cfg_strong.pumps = vec![PumpConfig {
            flow_rate_lph: 1800.0,
            aim_dir: [0.80, -0.45, 0.39],
            ..PumpConfig::default_jaubert_nano()
        }];

        let fast_flow = FlowSolveOptions {
            coarse_steps: 600,
            warmup_steps: 150,
            average_steps: 50,
            ..Default::default()
        };
        let fast_light = LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 4,
            volume_samples: 4,
            ..Default::default()
        };

        let w_gentle = ReefWorld::build(cfg_gentle, fast_flow, fast_light);
        let w_strong = ReefWorld::build(cfg_strong, fast_flow, fast_light);

        assert!(w_gentle.flow.mass_drift_rel < 0.01);
        assert!(w_strong.flow.mass_drift_rel < 0.02);
        assert!(
            w_strong.flow.bed_pressure_std_pa > w_gentle.flow.bed_pressure_std_pa * 2.0,
            "Aggressive flow must generate stronger bottom pressure gradients: strong={} gentle={}",
            w_strong.flow.bed_pressure_std_pa,
            w_gentle.flow.bed_pressure_std_pa
        );
    }

    #[test]
    fn phase1_spectral_attenuation_and_sand_bounce() {
        // Red attenuates much faster than Royal Blue in oligotrophic Indo-Pacific water
        let atten = crate::light::open_water_band_attenuation(1.0);
        assert!(atten[1] > 0.97 && atten[4] < 0.72);

        // Compare overhanging rock underside PAR with white sand (0.70) vs black sand (0.0)
        let mut cfg = TankConfig::default();
        cfg.aquascape = AquascapeConfig {
            seed: 42,
            preset: AquascapePreset::CentralBommie,
            max_sand_coverage: 0.35,
            pieces: Vec::new(),
        };
        let field = AquascapeField::from_config(cfg.dimensions, cfg.bed.clone(), &cfg.aquascape);
        let baked = bake_aquascape(field);
        let flow = solve_quasi_steady_flow(
            &baked,
            &cfg.pumps,
            FlowSolveOptions {
                coarse_steps: 100,
                warmup_steps: 40,
                average_steps: 20,
                ..Default::default()
            },
        );

        let light_white = solve_spectral_light(
            &baked,
            &flow,
            &cfg.light,
            LightSolveOptions {
                direct_samples: 12,
                bounce_samples: 24,
                volume_samples: 4,
                sand_albedo: 0.70,
                ..Default::default()
            },
        );
        let light_black = solve_spectral_light(
            &baked,
            &flow,
            &cfg.light,
            LightSolveOptions {
                direct_samples: 12,
                bounce_samples: 24,
                volume_samples: 4,
                sand_albedo: 0.0,
                ..Default::default()
            },
        );

        // Downward-facing overhang patches (`norm_y < -0.25`) must receive strictly higher PAR from white sand
        let mut overhang_white = 0.0_f64;
        let mut overhang_black = 0.0_f64;
        let mut count = 0usize;
        for i in 0..baked.patches.len() {
            if baked.patches.material[i] == reef_kernels::PatchMaterial::LiveRock as u8
                && baked.patches.norm_y[i] < -0.25
            {
                overhang_white += light_white.peak_patch_par[i] as f64;
                overhang_black += light_black.peak_patch_par[i] as f64;
                count += 1;
            }
        }
        assert!(count > 10, "Expected overhanging downward-facing rock patches");
        assert!(
            overhang_white > overhang_black * 1.3,
            "White aragonite sand should noticeably brighten rock overhangs: white={} black={}",
            overhang_white / count as f64,
            overhang_black / count as f64
        );
    }

    #[test]
    fn phase1_thermal_conservation_and_thermostat() {
        let cfg = TankConfig::default();
        let mut w = ReefWorld::build(
            cfg,
            FlowSolveOptions {
                coarse_steps: 250,
                warmup_steps: 80,
                average_steps: 30,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 4,
                bounce_samples: 4,
                volume_samples: 4,
                ..Default::default()
            },
        );

        // 1. Insulated thermal energy conservation check with a localized hotspot
        let mid = w.thermal.bulk_dims.idx(15, 7, 10);
        w.thermal.temp_c[mid] += 4.0;
        let e0 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        w.thermal.step(&w.config, &w.flow, 12.0, 120.0, true);
        let e1 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        let rel_err = (e1 - e0).abs() / e0.abs();
        assert!(
            rel_err < 1e-4,
            "Insulated advection-diffusion must conserve energy: rel_err={}",
            rel_err
        );

        // 2. Thermostat steady-state holding around 25.5 C against 21.5 C room ambient
        let mut last = w.step_seconds(600.0);
        for _ in 0..24 {
            last = w.step_seconds(600.0);
        }
        assert!(
            (last.mean_water_temp_c - 25.5).abs() < 0.8,
            "Thermostat should hold water near 25.5 C, got {}",
            last.mean_water_temp_c
        );
        assert!(
            last.evap_rate_ml_per_day > 50.0 && last.evap_rate_ml_per_day < 1500.0,
            "Expected realistic indoor nano evaporation rate, got {} mL/day",
            last.evap_rate_ml_per_day
        );
        // IdealAutoTopOff default keeps salinity strictly fixed
        assert!((last.salinity_ppt - 35.0).abs() < 1e-5);
    }
}
