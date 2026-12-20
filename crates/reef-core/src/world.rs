//! Top-level `ReefWorld` orchestrating Phase 0 bake, Phase 1 flow/light/thermal,
//! Phase 2 Jaubert 3D Darcy percolation, 11-species biogeochemistry, 3-morphotype CCA, and
//! Phase 3 feeding/detritus, 3-guild lower algae, microfauna bioturbation & grazing snails.

use reef_kernels::chem::N_SPECIES;
use reef_procgen::{bake_aquascape, AquascapeField, BakedAquascape};

use crate::cca::{CcaState, CcaTelemetry};
use crate::chemistry::{BulkChemState, BulkChemTelemetry};
use crate::config::TankConfig;
use crate::ecology::{EcologyState, EcologyTelemetry};
use crate::flow::{solve_quasi_steady_flow, FlowFieldCache, FlowSolveOptions};
use crate::light::{solve_spectral_light, LightFieldCache, LightSolveOptions};
use crate::percolation::{solve_jaubert_darcy_flow, DarcyFlowCache, SandBedChemState};
use crate::thermal::{ThermalState, ThermalTelemetry};

#[derive(Clone, Debug)]
pub struct WorldTelemetry {
    pub thermal: ThermalTelemetry,
    pub chem: BulkChemTelemetry,
    pub cca: CcaTelemetry,
    pub ecology: EcologyTelemetry,
}

#[derive(Clone, Debug)]
pub struct ReefWorld {
    pub config: TankConfig,
    pub baked: BakedAquascape,
    pub flow: FlowFieldCache,
    pub darcy: DarcyFlowCache,
    pub light: LightFieldCache,
    pub thermal: ThermalState,
    pub sand_chem: SandBedChemState,
    pub bulk_chem: BulkChemState,
    pub cca: CcaState,
    pub ecology: EcologyState,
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
        config.aquascape.pieces = field.pieces.clone();

        let baked = bake_aquascape(field);
        let mut flow = solve_quasi_steady_flow(&baked, &config.pumps, flow_opts);
        let darcy = solve_jaubert_darcy_flow(&baked, &config.bed, &flow);
        flow.couple_bed_exchange(&darcy.top_bulk_idx, &darcy.q_top);
        let light = solve_spectral_light(&baked, &flow, &config.light, light_opts);
        let thermal = ThermalState::new(&baked, &config, &flow);
        let sand_chem = SandBedChemState::new(
            &darcy,
            config.thermal.initial_salinity_ppt,
            config.thermal.target_temp_c,
        );
        let bulk_chem = BulkChemState::new(&baked, &config);
        let cca = CcaState::new(&baked, &light, config.aquascape.seed);
        let ecology = EcologyState::new(
            &baked,
            &light,
            config.glass_algae_policy,
            config.feeding,
            config.cleanup_crew,
            config.aquascape.seed,
        );

        Self {
            config,
            baked,
            flow,
            darcy,
            light,
            thermal,
            sand_chem,
            bulk_chem,
            cca,
            ecology,
            sim_time_s: 0.0,
            start_hour_of_day: 8.0,
        }
    }

    pub fn hour_of_day(&self) -> f32 {
        (self.start_hour_of_day + (self.sim_time_s / 3600.0) as f32).rem_euclid(24.0)
    }

    pub fn sim_days(&self) -> f64 {
        self.sim_time_s / 86_400.0
    }

    /// Live-update the primary pump flow rate (`L/h`) and re-solve only the quasi-steady LBM flow
    /// and 3D Jaubert Darcy percolation fields, preserving simulation time, temperature,
    /// porewater/bulk chemistry, and coralline algae state seamlessly.
    pub fn set_pump_flow_lph(&mut self, flow_lph: f32, flow_opts: FlowSolveOptions) {
        if let Some(pump) = self.config.pumps.first_mut() {
            pump.flow_rate_lph = flow_lph.max(0.0);
        }
        self.flow = solve_quasi_steady_flow(&self.baked, &self.config.pumps, flow_opts);
        self.darcy = solve_jaubert_darcy_flow(&self.baked, &self.config.bed, &self.flow);
        self.flow
            .couple_bed_exchange(&self.darcy.top_bulk_idx, &self.darcy.q_top);
    }

    /// Live-update the daily dry feeding rate (`g/day`) without resetting simulation state.
    pub fn set_daily_feed_grams(&mut self, grams: f32) {
        self.config.feeding.daily_feed_grams = grams.clamp(0.0, 2.5);
    }

    /// Drop an immediate pinch of reef food (`g`) into the suspended organic pool.
    pub fn feed_pinch(&mut self, grams: f32) {
        self.ecology.add_feed_pinch(grams);
    }

    /// Live-adjust clean-up crew snail counts without resetting simulation state.
    pub fn set_cleanup_crew(&mut self, trochus: usize, cerith: usize) {
        self.config.cleanup_crew.trochus_count = trochus;
        self.config.cleanup_crew.cerith_count = cerith;
        self.ecology
            .set_snail_counts(trochus, cerith, &self.baked, self.config.aquascape.seed);
    }

    /// Advance smooth 60 FPS visual snail crawl along the `SurfacePatchGraph`.
    pub fn advance_snails_visual(&mut self, dt_real_s: f32) {
        self.ecology
            .advance_snails_visual(&self.baked, self.config.glass_algae_policy, dt_real_s);
    }

    /// Advance decoupled slow simulation (thermal, Jaubert percolation/chemistry, CCA, and Phase 3 ecology).
    pub fn step_seconds(&mut self, dt_s: f32) -> WorldTelemetry {
        let hour = self.hour_of_day();

        // 1. Thermal & evaporation
        let thermal = self
            .thermal
            .step(&self.config, &self.flow, hour, dt_s, false);

        // 2. Coupled biogeochemical exchange accumulator for bulk 2 cm water cells
        let n_bulk = self.baked.bulk_dims.len();
        let mut bulk_flux_mol = vec![0.0_f32; N_SPECIES * n_bulk];

        // 2a. 2.5D Jaubert sand bed + plenum redox ladder, aragonite dissolution & benthic input
        //     (porewater transport is solved together with the water column in step 2d)
        self.sand_chem.react(
            &self.baked,
            &self.config.bed,
            &self.thermal.sand_temp_c,
            self.thermal.current_salinity_ppt,
            &self.bulk_chem.reaction_params,
            dt_s,
        );

        // 2b. 3-Morphotype Indo-Pacific CCA growth, spread, bleaching & calcification/photosynthesis
        self.cca.step(
            &self.baked,
            &self.flow,
            &self.light,
            &self.config.light,
            &self.bulk_chem,
            &self.thermal.temp_c,
            &self.ecology.cca_shade_index,
            self.config.glass_algae_policy,
            hour,
            dt_s,
            &mut bulk_flux_mol,
        );

        // 2c. Phase 3: Detritus settling/mineralization, lower algae succession, microfauna
        //     bioturbation (coupling into `sand_chem.bioturbation_diff`), and grazing snails
        self.ecology.step(
            &self.baked,
            &self.config.bed,
            &self.flow,
            &self.light,
            &self.config.light,
            self.config.feeding,
            self.config.glass_algae_policy,
            &self.bulk_chem,
            &mut self.sand_chem,
            &self.cca,
            &self.thermal.temp_c,
            hour,
            dt_s,
            &mut bulk_flux_mol,
        );

        // 2d. Coupled water-column + sand-bed transport of all 11 species, live-rock 1D pore
        //     shells, and air-water gas exchange
        self.bulk_chem.step(
            &self.flow,
            &self.darcy,
            &mut self.sand_chem,
            &self.config.bed,
            &self.baked,
            &self.thermal.temp_c,
            self.thermal.current_salinity_ppt,
            self.sim_time_s,
            &bulk_flux_mol,
            dt_s,
        );

        self.sim_time_s += dt_s as f64;
        self.telemetry_from_thermal(thermal)
    }

    /// Macro timestep used by [`ReefWorld::step_days`] and the CLI.
    pub const MACRO_STEP_S: f32 = 3600.0;

    /// Fast-forward by `days` simulated days using 1-hour biogeochemical macro-steps (24 steps/day).

    pub fn step_days(&mut self, days: f32) -> WorldTelemetry {
        // 1 h macro steps: operator splitting between reactions, ecology and transport keeps
        // the nitrogen cycle within ~20% of a 20-minute reference (3 h steps were ~60% off)
        let step_s = Self::MACRO_STEP_S;
        let total_s = (days * 86_400.0).max(step_s);
        let n_steps = (total_s / step_s).round().max(1.0) as usize;
        let dt = total_s / n_steps as f32;
        let mut last = self.step_seconds(dt);
        for _ in 1..n_steps {
            last = self.step_seconds(dt);
        }
        last
    }

    /// Total moles of chemical species `sp` across bulk water, live-rock pores, sand and plenum.
    pub fn total_species_mol(&self, sp: usize) -> f64 {
        self.bulk_chem.total_mol(&self.flow, sp) + self.sand_chem.total_mol(&self.config.bed, sp)
    }

    pub fn telemetry(&self) -> WorldTelemetry {
        let hour = self.hour_of_day();
        let lm = self.config.light.photoperiod.intensity_at_hour(hour);
        let thermal = self.thermal.telemetry(&self.flow, hour, lm);
        self.telemetry_from_thermal(thermal)
    }

    fn telemetry_from_thermal(&self, thermal: ThermalTelemetry) -> WorldTelemetry {
        let sand_stats = self.sand_chem.summary_stats();
        let chem = self.bulk_chem.telemetry(&self.flow, sand_stats);
        let cca = self.cca.telemetry(&self.baked);
        let mut ecology = self.ecology.telemetry(&self.baked, &self.sand_chem);
        ecology.daily_feed_grams = self.config.feeding.daily_feed_grams;
        WorldTelemetry {
            thermal,
            chem,
            cca,
            ecology,
        }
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
        assert!(w_zero.flow.mass_drift_rel < 1e-3);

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
        let atten = crate::light::open_water_band_attenuation(1.0);
        assert!(atten[1] > 0.97 && atten[4] < 0.72);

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
        assert!(count > 10);
        assert!(overhang_white > overhang_black * 1.3);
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

        let mid = w.thermal.bulk_dims.idx(15, 7, 10);
        w.thermal.temp_c[mid] += 4.0;
        let e0 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        w.thermal.step(&w.config, &w.flow, 12.0, 120.0, true);
        let e1 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        let rel_err = (e1 - e0).abs() / e0.abs();
        assert!(rel_err < 1e-4);

        let mut last = w.step_seconds(600.0);
        for _ in 0..24 {
            last = w.step_seconds(600.0);
        }
        assert!(
            (last.thermal.mean_water_temp_c - 25.5).abs() < 0.8,
            "mean_water_temp_c={} (heater_on={})",
            last.thermal.mean_water_temp_c,
            last.thermal.heater_on
        );
        assert!(
            last.thermal.evap_rate_ml_per_day > 50.0
                && last.thermal.evap_rate_ml_per_day < 1500.0
        );
        assert!((last.thermal.salinity_ppt - 35.0).abs() < 1e-5);
    }

    #[test]
    fn phase2_jaubert_percolation_cca_and_flow_breakdown() {
        let fast_flow = FlowSolveOptions {
            coarse_steps: 1400,
            warmup_steps: 220,
            average_steps: 60,
            ..Default::default()
        };
        let fast_light = LightSolveOptions {
            direct_samples: 8,
            bounce_samples: 8,
            volume_samples: 4,
            ..Default::default()
        };

        // 1. Healthy gentle Jaubert nano (320 L/h) over 45 simulated days
        let mut w_healthy = ReefWorld::build(TankConfig::default(), fast_flow, fast_light);
        let cca0 = w_healthy.cca.telemetry(&w_healthy.baked).rock_total_cover_pct;
        let t_healthy = w_healthy.step_days(45.0);

        // Must establish vertical O2 drop into plenum, deep pH drop, low H2S, and clear CCA growth
        assert!(
            t_healthy.chem.plenum_o2_mg_l < t_healthy.chem.o2_mg_l * 0.35,
            "Healthy Jaubert plenum should be hypoxic: open O2={:.2} plenum O2={:.2}",
            t_healthy.chem.o2_mg_l,
            t_healthy.chem.plenum_o2_mg_l
        );
        assert!(
            t_healthy.chem.plenum_ph < t_healthy.chem.ph - 0.15,
            "Respired plenum should drop pH for aragonite buffering: open={:.2} plenum={:.2}",
            t_healthy.chem.ph,
            t_healthy.chem.plenum_ph
        );
        assert!(
            w_healthy.sand_chem.cumulative_arag_dissolved_mol > 0.0,
            "Deep low-pH sand bed should dissolve aragonite spontaneously"
        );
        assert!(
            t_healthy.cca.rock_total_cover_pct > cca0 + 3.0,
            "Expected significant CCA colonization over 45 days: start={:.2}% end={:.2}%",
            cca0,
            t_healthy.cca.rock_total_cover_pct
        );

        // 2. Aggressive downward flow breakdown (2200 L/h aimed downward at sand bed)
        let mut cfg_blast = TankConfig::default();
        cfg_blast.pumps[0].flow_rate_lph = 2200.0;
        cfg_blast.pumps[0].aim_dir = [0.75, -0.58, 0.32];
        let mut w_blast = ReefWorld::build(cfg_blast, fast_flow, fast_light);
        let t_blast = w_blast.step_days(45.0);

        assert!(
            w_blast.darcy.mean_vp_ms > w_healthy.darcy.mean_vp_ms * 3.0,
            "Aggressive flow should drive much faster Darcy percolation"
        );
        assert!(
            t_blast.chem.plenum_o2_mg_l > t_healthy.chem.plenum_o2_mg_l,
            "Over-flushed bed must push more O2 into the plenum: blast={:.2} healthy={:.2}",
            t_blast.chem.plenum_o2_mg_l,
            t_healthy.chem.plenum_o2_mg_l
        );
    }

    #[test]
    fn phase3_grazing_controls_algae_and_low_flow_triggers_cyano() {
        let fast_flow = FlowSolveOptions {
            coarse_steps: 900,
            warmup_steps: 160,
            average_steps: 45,
            ..Default::default()
        };
        let fast_light = LightSolveOptions {
            direct_samples: 6,
            bounce_samples: 6,
            volume_samples: 4,
            ..Default::default()
        };

        // A. Fed tank with NO clean-up crew -> lower algae bloom (diatoms + green turf)
        let mut cfg_ungrazed = TankConfig::default();
        cfg_ungrazed.feeding.daily_feed_grams = 0.25;
        cfg_ungrazed.cleanup_crew.trochus_count = 0;
        cfg_ungrazed.cleanup_crew.cerith_count = 0;
        let mut w_ungrazed = ReefWorld::build(cfg_ungrazed, fast_flow, fast_light);
        let t_ungrazed = w_ungrazed.step_days(35.0);

        // B. Identical fed tank WITH clean-up crew (6 Trochus + 6 Cerith snails)
        let mut cfg_grazed = TankConfig::default();
        cfg_grazed.feeding.daily_feed_grams = 0.25;
        cfg_grazed.cleanup_crew.trochus_count = 6;
        cfg_grazed.cleanup_crew.cerith_count = 6;
        let mut w_grazed = ReefWorld::build(cfg_grazed, fast_flow, fast_light);
        let t_grazed = w_grazed.step_days(35.0);

        let alg_ungrazed = t_ungrazed.ecology.diatom_cover_pct + t_ungrazed.ecology.turf_cover_pct;
        let alg_grazed = t_grazed.ecology.diatom_cover_pct + t_grazed.ecology.turf_cover_pct;
        assert!(
            alg_ungrazed > alg_grazed * 1.35 + 1.5,
            "Snails must suppress diatom+turf bloom: ungrazed={:.1}% (diat={:.1} turf={:.1}) vs grazed={:.1}% (diat={:.1} turf={:.1})",
            alg_ungrazed,
            t_ungrazed.ecology.diatom_cover_pct,
            t_ungrazed.ecology.turf_cover_pct,
            alg_grazed,
            t_grazed.ecology.diatom_cover_pct,
            t_grazed.ecology.turf_cover_pct,
        );
        assert!(
            t_grazed.ecology.mean_bioturbation_e9 > 0.4,
            "Meiofauna + Cerith snails must drive measurable sand bioturbation, got {:.2}e-9 m^2/s",
            t_grazed.ecology.mean_bioturbation_e9
        );

        // C. Stagnant low-flow overfed tank (70 L/h, 0.45 g/day, no snails) -> detritus & cyano emergence
        let mut cfg_stagnant = TankConfig::default();
        cfg_stagnant.pumps[0].flow_rate_lph = 70.0;
        cfg_stagnant.feeding.daily_feed_grams = 0.45;
        cfg_stagnant.cleanup_crew.trochus_count = 0;
        cfg_stagnant.cleanup_crew.cerith_count = 0;
        let mut w_stagnant = ReefWorld::build(cfg_stagnant, fast_flow, fast_light);
        let t_stagnant = w_stagnant.step_days(35.0);

        assert!(
            t_stagnant.ecology.mean_detritus_g_m2 > t_grazed.ecology.mean_detritus_g_m2 * 1.4,
            "Stagnant overfed tank must accumulate more benthic detritus: stag={:.2} vs grazed={:.2} g/m^2",
            t_stagnant.ecology.mean_detritus_g_m2,
            t_grazed.ecology.mean_detritus_g_m2,
        );
        assert!(
            t_stagnant.ecology.cyano_cover_pct > t_grazed.ecology.cyano_cover_pct + 1.0,
            "Stagnant overfed dead-zones must trigger cyanobacteria mat emergence: stag={:.2}% vs grazed={:.2}%",
            t_stagnant.ecology.cyano_cover_pct,
            t_grazed.ecology.cyano_cover_pct,
        );
    }
}
