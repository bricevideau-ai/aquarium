//! Thin `gdext` bridge connecting `reef-core` + `reef-vis` (Phase 0–2) to Godot 4,
//! including smooth per-vertex shader attributes (`UV`/`UV2`), cutaway Jaubert bed data,
//! and real-time 60 FPS advected flow micro-particles.

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh, Node};
use godot::prelude::*;

use reef_core::worker::{Job, JobKind, SimSession, Tweak};
use reef_core::{
    FlowSolveOptions, GlassAlgaePolicy, LightSolveOptions, PanePolicy, PumpConfig, ReefWorld,
    SnailSpecies, TankConfig, CCA_BURGUNDY, CCA_PINK, CCA_PURPLE,
};
use reef_kernels::chem::{SP_H2S, SP_NO3, SP_O2};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::{idx_2d, idx_3d, idx_sand, CellKind, PatchMaterial};
use reef_procgen::AquascapePreset;
use reef_vis::{build_field_registry, export_vtk_bundle};

struct AquariumExtension;

#[gdextension]
unsafe impl ExtensionLibrary for AquariumExtension {}

/// Fixed physical speed scale (m/s) for flow arrows & streamlines.
const FLOW_VIS_REF_SPEED_MS: f32 = 0.16;
const N_FLOW_PARTICLES: usize = 420;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct ReefController {
    base: Base<Node>,
    /// Simulation thread plus the copy of the world this node draws from (`sim.view`).
    /// Heavy work (building, flow re-solves, stepping, save/load) runs on the thread; call
    /// `poll_sim` every frame to pick up results.
    sim: SimSession,
    /// Live drifting marine-snow / micro-bubble tracer positions `(x, y, z)` in meters.
    particle_pos: Vec<[f32; 3]>,
    particle_rng: u32,
}

#[godot_api]
impl INode for ReefController {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            sim: SimSession::new(),
            particle_pos: Vec::new(),
            particle_rng: 0x1234_5678,
        }
    }
}

#[godot_api]
impl ReefController {
    /// Start baking a procedural Jaubert reef tank and solving Phase 1 flow/Darcy/light + Phase 2
    /// initial state on the simulation thread. `poll_sim` returns `"built"` when it is ready.
    #[func]
    fn build_tank(
        &mut self,
        preset_idx: i32,
        seed: i64,
        flow_lph: f32,
        clean_all_glass: bool,
    ) -> GString {
        let preset = match preset_idx {
            1 => AquascapePreset::TwinIslandCanyon,
            2 => AquascapePreset::ReefSlopeLedge,
            _ => AquascapePreset::CentralBommie,
        };
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        cfg.aquascape.seed = seed.max(0) as u64;
        cfg.pumps = vec![PumpConfig {
            flow_rate_lph: flow_lph.clamp(0.0, 3000.0),
            ..PumpConfig::default_jaubert_nano()
        }];
        if clean_all_glass {
            cfg.glass_algae_policy = GlassAlgaePolicy {
                front: PanePolicy::Cleaned,
                back: PanePolicy::Cleaned,
                left: PanePolicy::Cleaned,
                right: PanePolicy::Cleaned,
            };
        }

        let flow_opts = FlowSolveOptions {
            coarse_steps: 2200,
            warmup_steps: 380,
            average_steps: 120,
            ..Default::default()
        };
        let light_opts = LightSolveOptions {
            direct_samples: 16,
            bounce_samples: 20,
            volume_samples: 6,
            ..Default::default()
        };

        self.sim.submit(Job::Build {
            config: Box::new(cfg),
            flow_opts,
            light_opts,
            // Start interactive viewer at midday (12:00) so 1x Real Time opens in bright steady daylight
            start_hour_of_day: 12.0,
        });
        GString::from("Building tank (baking rock, solving flow and light)...")
    }

    /// Re-solve only LBM flow and 3D Darcy sand percolation for a new pump flow rate without
    /// resetting simulation day, water chemistry, thermal state, or coralline algae growth.
    /// Runs on the simulation thread; `poll_sim` returns `"flow"` when done.
    #[func]
    fn update_pump_flow(&mut self, flow_lph: f32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        let flow_opts = FlowSolveOptions {
            coarse_steps: 2200,
            warmup_steps: 380,
            average_steps: 120,
            ..Default::default()
        };
        self.sim.submit(Job::SetPumpFlow { flow_lph, flow_opts });
        GString::from(&format!("Re-solving flow for {:.0} L/h...", flow_lph))
    }

    #[func]
    fn set_clean_all_glass(&mut self, clean_all: bool) {
        self.sim.tweak(Tweak::BackGlassCleaned(clean_all));
    }

    /// Live-update daily dry reef feeding rate (`g/day`) without resetting simulation state.
    #[func]
    fn set_daily_feed_grams(&mut self, grams: f32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.tweak(Tweak::DailyFeedGrams(grams));
        self.get_telemetry()
    }

    /// Drop an immediate pinch of reef food (`g`) into the suspended detritus pool.
    #[func]
    fn feed_pinch(&mut self, grams: f32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.tweak(Tweak::FeedPinch(grams));
        self.get_telemetry()
    }

    /// Live-adjust clean-up crew grazing snail counts without resetting simulation state.
    #[func]
    fn set_cleanup_crew(&mut self, trochus: i32, cerith: i32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.tweak(Tweak::CleanupCrew {
            trochus: trochus.clamp(0, 24) as usize,
            cerith: cerith.clamp(0, 24) as usize,
        });
        self.get_telemetry()
    }

    /// Advance 60 FPS smooth snail crawling along the 2D `SurfacePatchGraph` edges.
    #[func]
    fn advance_snails(&mut self, dt_real_s: f32) {
        if let Some(world) = self.sim.view.as_mut() {
            world.advance_snails_visual(dt_real_s);
        }
    }

    /// Build a `MultiMesh` containing the procedural banded *Trochus* top-shell snails.
    #[func]
    fn build_trochus_multimesh(&self) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_mesh(&build_trochus_snail_mesh());
        self.populate_snail_multimesh(&mut mm, SnailSpecies::Trochus);
        mm
    }

    /// Build a `MultiMesh` containing the procedural spired *Cerithium* sand snails.
    #[func]
    fn build_cerith_multimesh(&self) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_mesh(&build_cerith_snail_mesh());
        self.populate_snail_multimesh(&mut mm, SnailSpecies::Cerith);
        mm
    }

    /// Fast per-frame transform refresh for both snail `MultiMesh`es without rebuilding geometry.
    #[func]
    fn update_snail_multimeshes(
        &self,
        mut trochus_mm: Gd<MultiMesh>,
        mut cerith_mm: Gd<MultiMesh>,
    ) {
        self.populate_snail_multimesh(&mut trochus_mm, SnailSpecies::Trochus);
        self.populate_snail_multimesh(&mut cerith_mm, SnailSpecies::Cerith);
    }

    /// Update per-instance `INSTANCE_CUSTOM` `(diatom, turf, cyano, detritus_norm)` on the
    /// 3D coral-rubble pebbles so they reflect live Phase 3 benthic films and clean snail trails.
    #[func]
    fn update_sand_pebble_ecology(&self, mut pebble_mm: Gd<MultiMesh>) {
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        let nx = world.baked.bulk_dims.nx as usize;
        let nz = world.baked.bulk_dims.nz as usize;
        let dx = world.baked.bulk_dims.dx;
        let n_p = world.baked.patches.len();
        let diat_s = world.ecology.algae_slice(ALGAE_DIATOM);
        let turf_s = world.ecology.algae_slice(ALGAE_TURF);
        let cyano_s = world.ecology.algae_slice(ALGAE_CYANO);

        // Bin SandTop patch ecology onto the 30x20 horizontal grid for O(1) pebble lookup
        let mut grid_eco = vec![[0.0_f32; 4]; nx * nz];
        let mut grid_cnt = vec![0u32; nx * nz];
        for i in 0..n_p {
            if PatchMaterial::from_u8(world.baked.patches.material[i]) != PatchMaterial::SandTop {
                continue;
            }
            let ix = ((world.baked.patches.pos_x[i] / dx).floor() as isize)
                .clamp(0, nx as isize - 1) as usize;
            let iz = ((world.baked.patches.pos_z[i] / dx).floor() as isize)
                .clamp(0, nz as isize - 1) as usize;
            let col = idx_2d(ix, iz, nx);
            grid_eco[col][0] += diat_s[i];
            grid_eco[col][1] += turf_s[i];
            grid_eco[col][2] += cyano_s[i];
            grid_eco[col][3] += (world.ecology.detritus_g_m2[i] / 3.0).clamp(0.0, 1.0);
            grid_cnt[col] += 1;
        }
        for col in 0..(nx * nz) {
            if grid_cnt[col] > 0 {
                let inv = 1.0 / grid_cnt[col] as f32;
                for c in 0..4 {
                    grid_eco[col][c] *= inv;
                }
            }
        }

        let count = pebble_mm.get_instance_count();
        for i in 0..count {
            let xform = pebble_mm.get_instance_transform(i);
            let p = xform.origin;
            let ix = ((p.x / dx).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let iz = ((p.z / dx).floor() as isize).clamp(0, nz as isize - 1) as usize;
            let e = grid_eco[idx_2d(ix, iz, nx)];
            pebble_mm.set_instance_custom_data(i, Color::from_rgba(e[0], e[1], e[2], e[3]));
        }
    }

    /// Ask the simulation thread to take `steps` steps of `step_s` seconds. Returns `false`
    /// (and does nothing) while another job is running or before a tank exists, so callers can
    /// keep accumulating time. `poll_sim` returns `"advanced"` when done.
    #[func]
    fn request_advance(&mut self, steps: i32, step_s: f32) -> bool {
        if self.sim.view.is_none() || self.sim.is_busy() || steps <= 0 {
            return false;
        }
        self.sim.submit(Job::Advance {
            steps: steps as u32,
            step_s: step_s.max(0.1),
            snails: Vec::new(),
        });
        true
    }

    /// Fast-forward `days` on the simulation thread (1 h steps). `poll_sim` returns `"days"`.
    #[func]
    fn request_days(&mut self, days: f32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.submit(Job::AdvanceDays(days.max(0.0)));
        GString::from(&format!("Fast-forwarding {:.0} days...", days))
    }

    /// Save a full `.reef` checkpoint (absolute path) on the simulation thread.
    /// `poll_sim` returns `"saved"` or an error.
    #[func]
    fn save_checkpoint(&mut self, path: GString) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        let path = path.to_string();
        self.sim.submit(Job::Save(path.clone().into()));
        GString::from(&format!("Saving {}...", path))
    }

    /// Load a `.reef` checkpoint (absolute path), replacing the current tank.
    /// `poll_sim` returns `"loaded"` or an error.
    #[func]
    fn load_checkpoint(&mut self, path: GString) -> GString {
        let path = path.to_string();
        self.sim.submit(Job::Load(path.clone().into()));
        GString::from(&format!("Loading {}...", path))
    }

    /// Pick up a finished simulation job, if any. Returns `""` when nothing finished, else one of
    /// `"built"`, `"loaded"`, `"flow"`, `"advanced"`, `"days"`, `"saved"`, or `"error: ..."`.
    #[func]
    fn poll_sim(&mut self) -> GString {
        let ev = match self.sim.poll() {
            Ok(Some(ev)) => ev,
            Ok(None) => return GString::new(),
            Err(e) => return GString::from(&format!("error: {}", e)),
        };
        if let Some(e) = ev.error {
            return GString::from(&format!("error: {}", e));
        }
        let name = match ev.kind {
            JobKind::Built => "built",
            JobKind::Loaded => "loaded",
            JobKind::FlowUpdated => "flow",
            JobKind::Advanced => "advanced",
            JobKind::AdvancedDays => "days",
            JobKind::Saved => "saved",
        };
        if matches!(ev.kind, JobKind::Built | JobKind::Loaded) {
            self.seed_flow_particles();
        }
        GString::from(name)
    }

    /// True while the simulation thread is working on a job.
    #[func]
    fn is_busy(&self) -> bool {
        self.sim.is_busy()
    }

    /// Fraction `0..1` of the running job done.
    #[func]
    fn get_progress(&self) -> f32 {
        self.sim.progress()
    }

    /// Settings of the current tank (for syncing UI controls after loading a checkpoint):
    /// `feed_g_per_day`, `trochus`, `cerith`, `flow_lph`, `preset`, `seed`, `clean_back_glass`.
    #[func]
    fn get_tank_settings(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let cfg = &world.config;
        d.set("feed_g_per_day", cfg.feeding.daily_feed_grams);
        d.set("trochus", cfg.cleanup_crew.trochus_count as i64);
        d.set("cerith", cfg.cleanup_crew.cerith_count as i64);
        d.set("flow_lph", cfg.pumps.first().map(|p| p.flow_rate_lph).unwrap_or(0.0));
        let preset = match cfg.aquascape.preset {
            AquascapePreset::TwinIslandCanyon => 1,
            AquascapePreset::ReefSlopeLedge => 2,
            _ => 0,
        };
        d.set("preset", preset as i64);
        d.set("seed", cfg.aquascape.seed as i64);
        d.set(
            "clean_back_glass",
            cfg.glass_algae_policy.back == PanePolicy::Cleaned,
        );
        d
    }

    /// One-line tank summary (rock, flow, light) for the status label.
    #[func]
    fn get_summary(&self) -> GString {
        match self.sim.view.as_ref() {
            Some(world) => GString::from(&format_summary(world)),
            None => GString::from("No tank initialized"),
        }
    }

    #[func]
    fn get_telemetry(&self) -> GString {
        if let Some(t) = self.sim.last_telemetry.as_ref() {
            return format_telemetry(t);
        }
        let Some(world) = self.sim.view.as_ref() else {
            return GString::from("No tank initialized");
        };
        format_telemetry(&world.telemetry())
    }

    /// Return current diurnal light multiplier (`0.003..1.0`) for driving LED intensity & caustics.
    #[func]
    fn get_light_multiplier(&self) -> f32 {
        let Some(world) = self.sim.view.as_ref() else {
            return 1.0;
        };
        world
            .config
            .light
            .photoperiod
            .intensity_at_hour(world.hour_of_day())
    }

    /// Return surface agitation scale (`0..1`) for driving animated water-surface ripple intensity.
    #[func]
    fn get_surface_agitation_norm(&self) -> f32 {
        let Some(world) = self.sim.view.as_ref() else {
            return 0.25;
        };
        let mean_agit = world.flow.surface_agitation_ms.iter().copied().sum::<f32>()
            / world.flow.surface_agitation_ms.len().max(1) as f32;
        (mean_agit / 0.06).clamp(0.12, 1.5)
    }

    /// Advect 420 real-time marine-snow / micro-bubble tracer particles through the cached 3D LBM
    /// velocity field (with subtle LES turbulent jitter) and return their current `PackedVector3Array`.
    #[func]
    fn advance_flow_particles(&mut self, dt_real_s: f32) -> PackedVector3Array {
        let mut out = PackedVector3Array::new();
        let Some(world) = self.sim.view.as_ref() else {
            return out;
        };
        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let tank = world.config.dimensions;
        // True 1x real-time physical advection matching the cached 3D LBM velocity field
        let dt = dt_real_s.clamp(0.0, 0.05);

        for p in &mut self.particle_pos {
            let mut respawn = false;
            if let Some((ix, iy, iz)) = dims.world_to_cell(*p) {
                let idx = idx_3d(ix, iy, iz, nx, ny);
                let kind = CellKind::from_u8(world.flow.cell_kind[idx]);
                if kind == CellKind::SolidRockOrGlass || kind == CellKind::PorousSand {
                    respawn = true;
                } else {
                    let vx = world.flow.vel_x[idx];
                    let vy = world.flow.vel_y[idx];
                    let vz = world.flow.vel_z[idx];
                    let jitter = (world.flow.nu_turb[idx] * 25.0).sqrt().clamp(0.001, 0.015);
                    let jx = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    let jy = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    let jz = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    p[0] += (vx + jx) * dt;
                    p[1] += (vy + jy) * dt;
                    p[2] += (vz + jz) * dt;

                    let ys = world.baked.field.sand_height(p[0].clamp(0.0, tank.length_x), p[2].clamp(0.0, tank.depth_z));
                    if p[0] <= 0.01
                        || p[0] >= tank.length_x - 0.01
                        || p[2] <= 0.01
                        || p[2] >= tank.depth_z - 0.01
                        || p[1] <= ys + 0.008
                        || p[1] >= tank.water_surface_y - 0.008
                    {
                        respawn = true;
                    }
                }
            } else {
                respawn = true;
            }

            if respawn || next_rand(&mut self.particle_rng) < 0.003 {
                *p = random_fluid_point(world, &mut self.particle_rng);
            }
            out.push(Vector3::new(p[0], p[1], p[2]));
        }
        out
    }

    /// Build the live rock, sand top, and back-glass `ArrayMesh` with rich shader channels:
    /// - `COLOR`: smooth vertex-blended albedo (Natural + live 3-morphotype CCA) or Viridis overlay
    /// - `UV`: `(material_id / 5.0, cca_total)` for procedural triplanar limestone/sand/CCA PBR shading
    /// - `UV2`: `(peak_par / 220.0, cca_health)` for shadow-masked underwater caustics & bleaching
    #[func]
    fn build_surface_mesh(&self, overlay_mode: i32, show_back_glass: bool) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };

        let reg = build_field_registry(world);
        let field_opt = match overlay_mode {
            1 => reg.get("par_peak"),
            2 => reg.get("blue_red_ratio"),
            3 => reg.get("patch_flow_speed"),
            4 => reg.get("wall_shear_pa"),
            5 => reg.get("dbl_thickness_mm"),
            6 => reg.get("cca_total"),
            7 => reg.get("algae_total"),
            8 => reg.get("algae_diatom"),
            9 => reg.get("algae_turf"),
            10 => reg.get("algae_cyano"),
            11 => reg.get("detritus_g_m2"),
            12 => reg.get("pods_density"),
            _ => None,
        };

        let sm = &world.baked.mesh;
        let patches = &world.baked.patches;
        let n_p = patches.len();
        let n_v = sm.positions.len();
        let pink = world.cca.morph_slice(CCA_PINK);
        let purple = world.cca.morph_slice(CCA_PURPLE);
        let burgundy = world.cca.morph_slice(CCA_BURGUNDY);
        let diat_s = world.ecology.algae_slice(ALGAE_DIATOM);
        let turf_s = world.ecology.algae_slice(ALGAE_TURF);
        let cyano_s = world.ecology.algae_slice(ALGAE_CYANO);

        // Precompute per-patch color & shader channels
        let mut patch_col = vec![[0.0_f32; 3]; n_p];
        let mut patch_cca = vec![0.0_f32; n_p];
        let mut patch_par_n = vec![0.0_f32; n_p];
        let mut patch_health = vec![1.0_f32; n_p];
        let mut patch_eco = vec![[0.0_f32; 4]; n_p];

        for p_idx in 0..n_p {
            patch_cca[p_idx] = world.cca.total_cover[p_idx].clamp(0.0, 1.0);
            patch_par_n[p_idx] = (world.light.peak_patch_par[p_idx] / 210.0).clamp(0.0, 1.5);
            patch_health[p_idx] = world.cca.health[p_idx].clamp(0.0, 1.0);
            patch_eco[p_idx] = [
                diat_s[p_idx].clamp(0.0, 1.0),
                turf_s[p_idx].clamp(0.0, 1.0),
                cyano_s[p_idx].clamp(0.0, 1.0),
                (world.ecology.detritus_g_m2[p_idx] / 3.0).clamp(0.0, 1.0),
            ];

            if let Some(field) = field_opt {
                let v = field.data[p_idx];
                let t = if field.log_scale {
                    let lo = field.range_hint[0].max(1e-4).ln();
                    let hi = field.range_hint[1].max(1e-3).ln();
                    ((v.max(1e-4).ln() - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)
                } else {
                    ((v - field.range_hint[0])
                        / (field.range_hint[1] - field.range_hint[0]).max(1e-6))
                    .clamp(0.0, 1.0)
                };
                let c = colormap_viridis(t);
                patch_col[p_idx] = [c.r, c.g, c.b];
            } else {
                // In Natural PBR mode, pass raw biological morphotype densities (Pink, Purple, Burgundy)
                // directly in vertex COLOR so the fragment shader generates crisp emergent scalloped
                // calcareous plates, pale calcifying rims, and realistic limestone/coral-sand detail!
                patch_col[p_idx] = [
                    pink[p_idx].clamp(0.0, 1.0),
                    purple[p_idx].clamp(0.0, 1.0),
                    burgundy[p_idx].clamp(0.0, 1.0),
                ];
            }
        }

        // Smooth per-vertex accumulation separately for reef+sand and back glass
        // so there are no blocky quad seams anywhere AND dark back glass never bleeds into sand/rock.
        let smooth_mode = overlay_mode == 0;
        let mut v_col = vec![[0.0_f32; 3]; n_v];
        let mut v_cca = vec![0.0_f32; n_v];
        let mut v_par = vec![0.0_f32; n_v];
        let mut v_hlth = vec![0.0_f32; n_v];
        let mut v_eco = vec![[0.0_f32; 4]; n_v];
        let mut v_w = vec![0.0_f32; n_v];

        let mut bg_col = vec![[0.0_f32; 3]; n_v];
        let mut bg_cca = vec![0.0_f32; n_v];
        let mut bg_par = vec![0.0_f32; n_v];
        let mut bg_hlth = vec![0.0_f32; n_v];
        let mut bg_eco = vec![[0.0_f32; 4]; n_v];
        let mut bg_w = vec![0.0_f32; n_v];

        if smooth_mode {
            for (p_idx, q) in sm.quad_indices.iter().enumerate() {
                let mat = PatchMaterial::from_u8(patches.material[p_idx]);
                let area = patches.area_m2[p_idx].max(1e-6);
                if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                    for &vi in q {
                        let u = vi as usize;
                        v_col[u][0] += patch_col[p_idx][0] * area;
                        v_col[u][1] += patch_col[p_idx][1] * area;
                        v_col[u][2] += patch_col[p_idx][2] * area;
                        v_cca[u] += patch_cca[p_idx] * area;
                        v_par[u] += patch_par_n[p_idx] * area;
                        v_hlth[u] += patch_health[p_idx] * area;
                        for c in 0..4 {
                            v_eco[u][c] += patch_eco[p_idx][c] * area;
                        }
                        v_w[u] += area;
                    }
                } else if mat == PatchMaterial::GlassBack {
                    for &vi in q {
                        let u = vi as usize;
                        bg_col[u][0] += patch_col[p_idx][0] * area;
                        bg_col[u][1] += patch_col[p_idx][1] * area;
                        bg_col[u][2] += patch_col[p_idx][2] * area;
                        bg_cca[u] += patch_cca[p_idx] * area;
                        bg_par[u] += patch_par_n[p_idx] * area;
                        bg_hlth[u] += patch_health[p_idx] * area;
                        for c in 0..4 {
                            bg_eco[u][c] += patch_eco[p_idx][c] * area;
                        }
                        bg_w[u] += area;
                    }
                }
            }
            for u in 0..n_v {
                if v_w[u] > 0.0 {
                    let inv = 1.0 / v_w[u];
                    v_col[u][0] *= inv;
                    v_col[u][1] *= inv;
                    v_col[u][2] *= inv;
                    v_cca[u] *= inv;
                    v_par[u] *= inv;
                    v_hlth[u] *= inv;
                    for c in 0..4 {
                        v_eco[u][c] *= inv;
                    }
                }
                if bg_w[u] > 0.0 {
                    let inv = 1.0 / bg_w[u];
                    bg_col[u][0] *= inv;
                    bg_col[u][1] *= inv;
                    bg_col[u][2] *= inv;
                    bg_cca[u] *= inv;
                    bg_par[u] *= inv;
                    bg_hlth[u] *= inv;
                    for c in 0..4 {
                        bg_eco[u][c] *= inv;
                    }
                }
            }
        }

        let mut verts = PackedVector3Array::new();
        let mut norms = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let mut uvs = PackedVector2Array::new();
        let mut uv2s = PackedVector2Array::new();
        let mut custom0 = PackedByteArray::new();

        for (p_idx, q) in sm.quad_indices.iter().enumerate() {
            let mat = PatchMaterial::from_u8(patches.material[p_idx]);
            match mat {
                PatchMaterial::GlassFront | PatchMaterial::GlassLeft | PatchMaterial::GlassRight => {
                    continue;
                }
                PatchMaterial::GlassBack if !show_back_glass => continue,
                _ => {}
            }

            let mat_norm = (mat as u8) as f32 / 5.0;
            let tri_corners = [q[0], q[1], q[2], q[0], q[2], q[3]];
            for &vi in &tri_corners {
                let u = vi as usize;
                let p = sm.positions[u];
                let n = sm.normals[u];
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));

                let eco4 = if smooth_mode
                    && matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                    && v_w[u] > 0.0
                {
                    colors.push(Color::from_rgb(v_col[u][0], v_col[u][1], v_col[u][2]));
                    uvs.push(Vector2::new(mat_norm, v_cca[u]));
                    uv2s.push(Vector2::new(v_par[u], v_hlth[u]));
                    v_eco[u]
                } else if smooth_mode && mat == PatchMaterial::GlassBack && bg_w[u] > 0.0 {
                    colors.push(Color::from_rgb(bg_col[u][0], bg_col[u][1], bg_col[u][2]));
                    uvs.push(Vector2::new(mat_norm, bg_cca[u]));
                    uv2s.push(Vector2::new(bg_par[u], bg_hlth[u]));
                    bg_eco[u]
                } else {
                    let c = patch_col[p_idx];
                    colors.push(Color::from_rgb(c[0], c[1], c[2]));
                    uvs.push(Vector2::new(mat_norm, patch_cca[p_idx]));
                    uv2s.push(Vector2::new(patch_par_n[p_idx], patch_health[p_idx]));
                    patch_eco[p_idx]
                };
                for c in eco4 {
                    custom0.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
        arrays.set(ArrayType::CUSTOM0.ord() as usize, &custom0.to_variant());
        let custom_flags = ArrayFormat::from_ord(
            (ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord(),
        );
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
            .flags(custom_flags)
            .done();
        mesh
    }

    /// Generate a GPU-instanced `MultiMesh` of real 3D tumbled water-worn coral-rubble pebbles
    /// nestled across the open sand surface (giving real 3D silhouette relief, rock-base piling,
    /// and crisp pebble-on-pebble shadows in a single draw call).
    #[func]
    fn build_sand_pebble_multimesh(&self, target_count: i32) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_colors(true);
        mm.set_use_custom_data(true);
        let Some(world) = self.sim.view.as_ref() else {
            return mm;
        };

        let pebble_mesh = build_organic_pebble_mesh();
        mm.set_mesh(&pebble_mesh);

        let tank = world.config.dimensions;
        let field = &world.baked.field;
        let desired = target_count.clamp(500, 20_000) as usize;
        let mut rng = (world.config.aquascape.seed as u32) ^ 0x9E37_79B9;

        let mut transforms: Vec<Transform3D> = Vec::with_capacity(desired);
        let mut colors: Vec<Color> = Vec::with_capacity(desired);

        // Jittered stratified grid + extra scatter so the sand bed has dense, non-overlapping organic relief
        let grid_x = ((desired as f32 * (tank.length_x / tank.depth_z)).sqrt()).round() as usize;
        let grid_z = (desired / grid_x.max(1)).max(1);
        let step_x = (tank.length_x - 0.014) / grid_x.max(1) as f32;
        let step_z = (tank.depth_z - 0.014) / grid_z.max(1) as f32;

        for iz in 0..grid_z {
            for ix in 0..grid_x {
                let jx = (next_rand(&mut rng) - 0.5) * 0.92;
                let jz = (next_rand(&mut rng) - 0.5) * 0.92;
                // Natural 2.8-8.5 mm varied tumbled coral rubble nuggets (mix of small grains & hero chunks)
                let base_r = 0.00125 + next_rand(&mut rng).powf(1.55) * 0.00295;
                let sx = base_r * (1.08 + next_rand(&mut rng) * 0.72);
                let sy = base_r * (0.55 + next_rand(&mut rng) * 0.36);
                let sz = base_r * (0.80 + next_rand(&mut rng) * 0.48);

                // Keep every 3D pebble strictly inside the glass walls & cutaway lip (zero glass poke-through!)
                let max_r = sx.max(sz) + 0.0028;
                let x = (0.007 + (ix as f32 + 0.5 + jx) * step_x).clamp(max_r, tank.length_x - max_r);
                let z = (0.007 + (iz as f32 + 0.5 + jz) * step_z).clamp(max_r, tank.depth_z - max_r);
                let ys = field.sand_height(x, z);

                // Skip points buried inside solid live rock, while letting pebbles pile naturally around rock base!
                let rock_d = field.eval_rock_sdf([x, ys + 0.003, z]);
                if rock_d < -0.0015 {
                    continue;
                }

                // Nestle naturally into the POM pebble bed underneath + gently mound near live rock base
                let rock_bank = if rock_d < 0.028 {
                    (1.0 - rock_d / 0.028).clamp(0.0, 1.0) * 0.0032
                } else {
                    0.0
                };
                // Gently taper vertical protrusion right next to glass border for a crisp rimless transition
                let glass_dist = x.min(tank.length_x - x).min(z).min(tank.depth_z - z);
                let border_scale = ((glass_dist - max_r) / 0.012).clamp(0.35, 1.0);
                let y = ys + sy * 0.34 * border_scale + (next_rand(&mut rng) - 0.35) * 0.0015 * border_scale + rock_bank;

                let yaw = next_rand(&mut rng) * std::f32::consts::TAU;
                let pitch = (next_rand(&mut rng) - 0.5) * 0.62;
                let roll = (next_rand(&mut rng) - 0.5) * 0.62;

                let rot = Basis::from_euler(EulerOrder::YXZ, Vector3::new(pitch, yaw, roll));
                let scaled = rot * Basis::from_scale(Vector3::new(sx, sy * border_scale, sz));
                transforms.push(Transform3D::new(scaled, Vector3::new(x, y, z)));

                // Luminous warm water-worn creamy-white / ivory coral pebbles (linear RGB, matched to user's photos!)
                let c_pick = next_rand(&mut rng);
                let tone = 0.88 + next_rand(&mut rng) * 0.20;
                let col = if c_pick > 0.975 {
                    // Rare (~2.5%) warm ochre-tan / pale coral-tinted fragment
                    Color::from_rgb(0.48 * tone, 0.38 * tone, 0.28 * tone)
                } else if c_pick > 0.72 {
                    // Soft warm pale ivory-cream pebble
                    Color::from_rgb(0.54 * tone, 0.52 * tone, 0.44 * tone)
                } else {
                    // Clean water-worn creamy-white coral pebble
                    Color::from_rgb(0.62 * tone, 0.61 * tone, 0.55 * tone)
                };
                colors.push(col);
            }
        }

        mm.set_instance_count(transforms.len() as i32);
        for i in 0..transforms.len() {
            mm.set_instance_transform(i as i32, transforms[i]);
            mm.set_instance_color(i as i32, colors[i]);
            mm.set_instance_custom_data(i as i32, Color::from_rgba(0.0, 0.0, 0.0, 0.0));
        }
        self.update_sand_pebble_ecology(mm.clone());
        mm
    }

    /// Build the cutaway Jaubert sand bed + plenum skirt with smooth vertical interpolation
    /// and UV `(is_plenum_or_hardware, depth_frac)` for coarse granular aragonite PBR shading.
    #[func]
    fn build_tank_hardware_and_bed_mesh(&self, bed_mode: i32) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };

        let tank = world.config.dimensions;
        let sd = world.sand_chem.dims;
        let nx = sd.nx as usize;
        let nz = sd.nz as usize;
        let n_layers = sd.total_layers();
        let dx = sd.dx_horiz;
        let plenum_y = sd.plenum_height;
        let field = &world.baked.field;

        let o2_s = world.sand_chem.species_slice(SP_O2);
        let no3_s = world.sand_chem.species_slice(SP_NO3);
        let h2s_s = world.sand_chem.species_slice(SP_H2S);

        let mut verts = PackedVector3Array::new();
        let mut norms = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let mut uvs = PackedVector2Array::new();

        let cell_color = |ix: usize, k: usize, iz: usize| -> Color {
            let sidx = idx_sand(ix, k, iz, nx, nz);
            let o2_mg = o2_s[sidx] * 32.0;
            let ph = world.sand_chem.ph[sidx];
            let no3_mg = no3_s[sidx] * 62.004;
            let h2s_mg = h2s_s[sidx] * 34.08;

            match bed_mode {
                1 => colormap_viridis((o2_mg / 7.0).clamp(0.0, 1.0)),
                2 => colormap_viridis(((ph - 7.1) / 1.2).clamp(0.0, 1.0)),
                3 => colormap_viridis((no3_mg / 15.0).clamp(0.0, 1.0)),
                4 => colormap_viridis((h2s_mg / 2.0).clamp(0.0, 1.0)),
                5 => colormap_viridis((world.sand_chem.bioturbation_diff[sidx] * 1e9 / 5.0).clamp(0.0, 1.0)),
                _ => {
                    if k == 0 {
                        let s_dark = 1.0 - ((h2s_mg - 0.3).max(0.0) / 1.5).clamp(0.0, 0.8);
                        Color::from_rgb(0.012 * s_dark, 0.052 * s_dark, 0.105 * s_dark)
                    } else {
                        // Pass (ox_frac, h2s_stain, depth_frac) directly to sand_cutaway.gdshader
                        // so polydisperse biogenic coral rubble renders at full procedural fidelity!
                        let ox = (o2_mg / 6.5).clamp(0.0, 1.0);
                        let stain = ((h2s_mg - 0.50).max(0.0) / 2.2).clamp(0.0, 0.92);
                        let depth_frac = 1.0 - (k as f32 / n_layers.max(1) as f32);
                        Color::from_rgb(ox, stain, depth_frac)
                    }
                }
            }
        };

        let layer_y = |x: f32, z: f32, k: usize| -> (f32, f32) {
            let ys = field.sand_height(x, z);
            if k == 0 {
                (0.0, plenum_y)
            } else {
                let f0 = (k - 1) as f32 / sd.n_sand_layers as f32;
                let f1 = k as f32 / sd.n_sand_layers as f32;
                (
                    plenum_y + f0 * (ys - plenum_y),
                    plenum_y + f1 * (ys - plenum_y),
                )
            }
        };

        let push_quad = |verts: &mut PackedVector3Array,
                         norms: &mut PackedVector3Array,
                         colors: &mut PackedColorArray,
                         uvs: &mut PackedVector2Array,
                         p0: [f32; 3],
                         p1: [f32; 3],
                         p2: [f32; 3],
                         p3: [f32; 3],
                         n: [f32; 3],
                         c: Color,
                         uv_tag: Vector2| {
            for p in [p0, p1, p2, p0, p2, p3] {
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));
                colors.push(c);
                uvs.push(uv_tag);
            }
        };

        // uv.x tag: 0.0 = coarse aragonite sand, 0.5 = plenum water void, 1.0 = hardware/screen
        for &(iz, z, nz_dir) in &[
            (nz - 1, tank.depth_z - 0.001, 1.0_f32),
            (0, 0.001, -1.0_f32),
        ] {
            for k in 0..n_layers {
                let uv_tag = Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for ix in 0..nx {
                    let x0 = ix as f32 * dx;
                    let x1 = ((ix + 1) as f32 * dx).min(tank.length_x);
                    let (y0a, y0b) = layer_y(x0, z, k);
                    let (y1a, y1b) = layer_y(x1, z, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts, &mut norms, &mut colors, &mut uvs,
                        [x0, y0a, z], [x1, y1a, z], [x1, y1b, z], [x0, y0b, z],
                        [0.0, 0.0, nz_dir], c, uv_tag,
                    );
                }
            }
        }

        for &(ix, x, nx_dir) in &[
            (0, 0.001, -1.0_f32),
            (nx - 1, tank.length_x - 0.001, 1.0_f32),
        ] {
            for k in 0..n_layers {
                let uv_tag = Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for iz in 0..nz {
                    let z0 = iz as f32 * dx;
                    let z1 = ((iz + 1) as f32 * dx).min(tank.depth_z);
                    let (y0a, y0b) = layer_y(x, z0, k);
                    let (y1a, y1b) = layer_y(x, z1, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts, &mut norms, &mut colors, &mut uvs,
                        [x, y0a, z0], [x, y1a, z1], [x, y1b, z1], [x, y0b, z0],
                        [nx_dir, 0.0, 0.0], c, uv_tag,
                    );
                }
            }
        }

        // Fiberglass mesh screen divider accent line at Y = plenum_y on all 4 sides
        let screen_col = Color::from_rgb(0.24, 0.30, 0.36);
        let py0 = plenum_y - 0.0018;
        let py1 = plenum_y + 0.0018;
        let hw_uv = Vector2::new(1.0, 0.5);
        push_quad(
            &mut verts, &mut norms, &mut colors, &mut uvs,
            [0.0, py0, tank.depth_z - 0.0004], [tank.length_x, py0, tank.depth_z - 0.0004],
            [tank.length_x, py1, tank.depth_z - 0.0004], [0.0, py1, tank.depth_z - 0.0004],
            [0.0, 0.0, 1.0], screen_col, hw_uv,
        );
        push_quad(
            &mut verts, &mut norms, &mut colors, &mut uvs,
            [tank.length_x - 0.0004, py0, 0.0], [tank.length_x - 0.0004, py0, tank.depth_z],
            [tank.length_x - 0.0004, py1, tank.depth_z], [tank.length_x - 0.0004, py1, 0.0],
            [1.0, 0.0, 0.0], screen_col, hw_uv,
        );

        // Submersible pump housing + directional nozzle + mounting bracket
        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            push_cylinder_uv(
                &mut verts, &mut norms, &mut colors, &mut uvs,
                [p[0] - d[0] * 0.028, p[1] - d[1] * 0.028, p[2] - d[2] * 0.028],
                [p[0] + d[0] * 0.015, p[1] + d[1] * 0.015, p[2] + d[2] * 0.015],
                pump.nozzle_radius_m.max(0.015),
                Color::from_rgb(0.11, 0.13, 0.16),
                hw_uv,
            );
            push_cylinder_uv(
                &mut verts, &mut norms, &mut colors, &mut uvs,
                [p[0] + d[0] * 0.015, p[1] + d[1] * 0.015, p[2] + d[2] * 0.015],
                [p[0] + d[0] * 0.022, p[1] + d[1] * 0.022, p[2] + d[2] * 0.022],
                pump.nozzle_radius_m.max(0.013) * 0.86,
                Color::from_rgb(0.18, 0.72, 0.88),
                hw_uv,
            );
            // Magnetic mount stem to left wall
            push_cylinder_uv(
                &mut verts, &mut norms, &mut colors, &mut uvs,
                [0.002, p[1], p[2]],
                [p[0] - d[0] * 0.015, p[1], p[2]],
                0.006,
                Color::from_rgb(0.08, 0.09, 0.11),
                hw_uv,
            );
        }

        // Submersible glass heater rod with warm amber coil glow tip when heating
        let hp = world.config.thermal.heater_pos;
        let heater_col = if world.thermal.heater_on {
            Color::from_rgb(0.75, 0.28, 0.12)
        } else {
            Color::from_rgb(0.14, 0.16, 0.19)
        };
        push_cylinder_uv(
            &mut verts, &mut norms, &mut colors, &mut uvs,
            [hp[0], (hp[1] - 0.08).max(plenum_y + 0.10), hp[2]],
            [hp[0], (hp[1] + 0.08).min(tank.water_surface_y - 0.01), hp[2]],
            0.009,
            Color::from_rgb(0.12, 0.13, 0.15),
            hw_uv,
        );
        push_cylinder_uv(
            &mut verts, &mut norms, &mut colors, &mut uvs,
            [hp[0], (hp[1] - 0.055).max(plenum_y + 0.11), hp[2]],
            [hp[0], (hp[1] - 0.015).max(plenum_y + 0.14), hp[2]],
            0.0096,
            heater_col,
            hw_uv,
        );

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }

    #[func]
    fn build_flow_vectors_mesh(&self, stride: i32) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };
        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let step = stride.max(2) as usize;

        let mut verts = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();

        for iz in (2..nz - 1).step_by(step) {
            for iy in (2..ny - 1).step_by(step) {
                for ix in (2..nx - 1).step_by(step) {
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    if CellKind::from_u8(world.flow.cell_kind[idx]) != CellKind::Fluid {
                        continue;
                    }
                    let vm = world.flow.vel_mag[idx];
                    if vm < 0.0015 {
                        continue;
                    }
                    let c = dims.cell_center(ix, iy, iz);
                    let dir = [
                        world.flow.vel_x[idx] / vm,
                        world.flow.vel_y[idx] / vm,
                        world.flow.vel_z[idx] / vm,
                    ];
                    let norm_v = (vm / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0);
                    let visual_t = norm_v.sqrt();
                    let len = 0.008 + visual_t * 0.036;
                    let tip = [
                        c[0] + dir[0] * len,
                        c[1] + dir[1] * len,
                        c[2] + dir[2] * len,
                    ];

                    let col = colormap_viridis(visual_t);
                    let tail_col = Color::from_rgb(col.r * 0.45, col.g * 0.45, col.b * 0.55);

                    verts.push(Vector3::new(c[0], c[1], c[2]));
                    verts.push(Vector3::new(tip[0], tip[1], tip[2]));
                    colors.push(tail_col);
                    colors.push(col);

                    let up = if dir[1].abs() < 0.85 {
                        [0.0, 1.0, 0.0]
                    } else {
                        [1.0, 0.0, 0.0]
                    };
                    let side = normalize3(cross3(dir, up));
                    let head_back = len * 0.30;
                    let head_w = len * 0.16;
                    for s in [-1.0_f32, 1.0_f32] {
                        let fin = [
                            tip[0] - dir[0] * head_back + side[0] * head_w * s,
                            tip[1] - dir[1] * head_back + side[1] * head_w * s,
                            tip[2] - dir[2] * head_back + side[2] * head_w * s,
                        ];
                        verts.push(Vector3::new(tip[0], tip[1], tip[2]));
                        verts.push(Vector3::new(fin[0], fin[1], fin[2]));
                        colors.push(col);
                        colors.push(col);
                    }
                }
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::LINES, &arrays);
        mesh
    }

    #[func]
    fn build_streamlines_mesh(&self) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };

        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let mut seeds: Vec<[f32; 3]> = Vec::new();

        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            let up = if d[1].abs() < 0.85 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let u_ax = normalize3(cross3(d, up));
            let v_ax = cross3(d, u_ax);
            for ring in [0.0_f32, 0.010] {
                let n_ang = if ring == 0.0 { 1 } else { 6 };
                for k in 0..n_ang {
                    let ang = k as f32 / n_ang as f32 * std::f32::consts::TAU;
                    let sx = p[0] + d[0] * 0.055 + (u_ax[0] * ang.cos() + v_ax[0] * ang.sin()) * ring;
                    let sy = p[1] + d[1] * 0.055 + (u_ax[1] * ang.cos() + v_ax[1] * ang.sin()) * ring;
                    let sz = p[2] + d[2] * 0.055 + (u_ax[2] * ang.cos() + v_ax[2] * ang.sin()) * ring;
                    seeds.push([sx, sy, sz]);
                }
            }
        }

        for &fx in &[0.22_f32, 0.42, 0.62, 0.82] {
            for &fy in &[0.15_f32, 0.23, 0.31] {
                for &fz in &[0.10_f32, 0.20, 0.30] {
                    seeds.push([fx * world.config.dimensions.length_x, fy, fz]);
                }
            }
        }

        let sample_vel = |pos: [f32; 3]| -> Option<[f32; 3]> {
            let fx = (pos[0] - dims.origin[0]) / dims.dx - 0.5;
            let fy = (pos[1] - dims.origin[1]) / dims.dx - 0.5;
            let fz = (pos[2] - dims.origin[2]) / dims.dx - 0.5;
            if fx < 0.0 || fy < 0.0 || fz < 0.0 {
                return None;
            }
            let ix0 = fx.floor() as usize;
            let iy0 = fy.floor() as usize;
            let iz0 = fz.floor() as usize;
            if ix0 + 1 >= nx || iy0 + 1 >= ny || iz0 + 1 >= nz {
                return None;
            }
            let tx = fx - ix0 as f32;
            let ty = fy - iy0 as f32;
            let tz = fz - iz0 as f32;

            let c_idx = idx_3d(
                (fx + 0.5).clamp(0.0, (nx - 1) as f32) as usize,
                (fy + 0.5).clamp(0.0, (ny - 1) as f32) as usize,
                (fz + 0.5).clamp(0.0, (nz - 1) as f32) as usize,
                nx,
                ny,
            );
            if CellKind::from_u8(world.flow.cell_kind[c_idx]) == CellKind::SolidRockOrGlass {
                return None;
            }

            let mut out = [0.0_f32; 3];
            for dz in 0..2 {
                let wz = if dz == 0 { 1.0 - tz } else { tz };
                for dy in 0..2 {
                    let wy = if dy == 0 { 1.0 - ty } else { ty };
                    for dx_i in 0..2 {
                        let wx = if dx_i == 0 { 1.0 - tx } else { tx };
                        let w = wx * wy * wz;
                        let i = idx_3d(ix0 + dx_i, iy0 + dy, iz0 + dz, nx, ny);
                        out[0] += w * world.flow.vel_x[i];
                        out[1] += w * world.flow.vel_y[i];
                        out[2] += w * world.flow.vel_z[i];
                    }
                }
            }
            Some(out)
        };

        let mut verts = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let ds = 0.009_f32;

        for seed in seeds {
            let mut p = seed;
            for step in 0..110 {
                if step > 10
                    && world.config.pumps.iter().any(|pm| {
                        let dx = p[0] - pm.position[0];
                        let dy = p[1] - pm.position[1];
                        let dz = p[2] - pm.position[2];
                        dx * dx + dy * dy + dz * dz < 0.032 * 0.032
                    })
                {
                    break;
                }
                let Some(v1) = sample_vel(p) else { break };
                let s1 = (v1[0] * v1[0] + v1[1] * v1[1] + v1[2] * v1[2]).sqrt();
                if s1 < 0.0015 {
                    break;
                }
                let mid = [
                    p[0] + (v1[0] / s1) * (0.5 * ds),
                    p[1] + (v1[1] / s1) * (0.5 * ds),
                    p[2] + (v1[2] / s1) * (0.5 * ds),
                ];
                let Some(v2) = sample_vel(mid) else { break };
                let s2 = (v2[0] * v2[0] + v2[1] * v2[1] + v2[2] * v2[2]).sqrt();
                if s2 < 0.0015 {
                    break;
                }
                let p_next = [
                    p[0] + (v2[0] / s2) * ds,
                    p[1] + (v2[1] / s2) * ds,
                    p[2] + (v2[2] / s2) * ds,
                ];
                let c1 = colormap_viridis((s1 / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0).sqrt());
                let c2 = colormap_viridis((s2 / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0).sqrt());
                verts.push(Vector3::new(p[0], p[1], p[2]));
                verts.push(Vector3::new(p_next[0], p_next[1], p_next[2]));
                colors.push(c1);
                colors.push(c2);
                p = p_next;
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::LINES, &arrays);
        mesh
    }

    #[func]
    fn export_vtk(&self, out_dir: GString) -> GString {
        let Some(world) = self.sim.view.as_ref() else {
            return GString::from("No tank initialized");
        };
        let path = out_dir.to_string();
        match export_vtk_bundle(world, &path) {
            Ok(()) => GString::from(&format!("Exported VTK XML bundle to {}", path)),
            Err(e) => GString::from(&format!("VTK export failed: {}", e)),
        }
    }
}

impl ReefController {
    fn seed_flow_particles(&mut self) {
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        self.particle_pos.clear();
        self.particle_pos.reserve(N_FLOW_PARTICLES);
        for _ in 0..N_FLOW_PARTICLES {
            self.particle_pos
                .push(random_fluid_point(world, &mut self.particle_rng));
        }
    }

    fn populate_snail_multimesh(&self, mm: &mut Gd<MultiMesh>, species: SnailSpecies) {
        let Some(world) = self.sim.view.as_ref() else {
            mm.set_instance_count(0);
            return;
        };
        let matching: Vec<_> = world
            .ecology
            .snails
            .iter()
            .filter(|s| s.alive && s.species == species)
            .collect();
        mm.set_instance_count(matching.len() as i32);
        for (i, s) in matching.iter().enumerate() {
            let up = normalize3(s.normal);
            // Project heading cleanly onto surface tangent plane
            let dot_uh = s.heading[0] * up[0] + s.heading[1] * up[1] + s.heading[2] * up[2];
            let fwd = normalize3([
                s.heading[0] - dot_uh * up[0],
                s.heading[1] - dot_uh * up[1],
                s.heading[2] - dot_uh * up[2],
            ]);
            let right = normalize3(cross3(up, fwd));
            let fwd_orth = normalize3(cross3(right, up));
            let sc = s.shell_scale;
            let basis = Basis::from_cols(
                Vector3::new(right[0] * sc, right[1] * sc, right[2] * sc),
                Vector3::new(up[0] * sc, up[1] * sc, up[2] * sc),
                Vector3::new(fwd_orth[0] * sc, fwd_orth[1] * sc, fwd_orth[2] * sc),
            );
            // Lift slightly above rock bulb displacement / 3D sand pebbles so snails sit cleanly on top
            let lift = match species {
                SnailSpecies::Trochus => 0.0022,
                SnailSpecies::Cerith => 0.0036,
            };
            let origin = Vector3::new(
                s.pos[0] + up[0] * lift,
                s.pos[1] + up[1] * lift,
                s.pos[2] + up[2] * lift,
            );
            mm.set_instance_transform(i as i32, Transform3D::new(basis, origin));
        }
    }
}

fn next_rand(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(0x9e37_79b9));
    (*state & 0x00ff_ffff) as f32 * (1.0 / 16_777_216.0)
}

fn random_fluid_point(world: &ReefWorld, rng: &mut u32) -> [f32; 3] {
    let tank = world.config.dimensions;
    let dims = world.flow.lbm_dims;
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    for _ in 0..24 {
        let x = 0.02 + next_rand(rng) * (tank.length_x - 0.04);
        let z = 0.02 + next_rand(rng) * (tank.depth_z - 0.04);
        let ys = world.baked.field.sand_height(x, z);
        let y = ys + 0.015 + next_rand(rng) * (tank.water_surface_y - ys - 0.03).max(0.02);
        if let Some((ix, iy, iz)) = dims.world_to_cell([x, y, z]) {
            if CellKind::from_u8(world.flow.cell_kind[idx_3d(ix, iy, iz, nx, ny)])
                == CellKind::Fluid
            {
                return [x, y, z];
            }
        }
    }
    [0.30, 0.28, 0.20]
}

fn format_telemetry(wt: &reef_core::WorldTelemetry) -> GString {
    let t = &wt.thermal;
    let c = &wt.chem;
    let a = &wt.cca;
    let e = &wt.ecology;
    let s = format!(
        "Day {:.1} (Clock {:05.2}h) | T: {:.2} C | O2: {:.2} mg/L | pH: {:.2} | Alk: {:.2} dKH | Ca: {:.0} mg/L\nTAN: {:.3} | NO2: {:.3} | NO3: {:.2} | PO4: {:.3} | Si: {:.1} uM\nPlenum O2: {:.2} mg/L | Plenum pH: {:.2} | Sand H2S: {:.3} | Bioturb: {:.2}e-9\nCCA Rock: {:.1}% (Pink {:.1}% | Purple {:.1}% | Burg {:.1}%) | Back Glass: {:.1}%\nFeed: {:.2} g/d | Det: {:.2} g/m2 | Diat: {:.1}% Turf: {:.1}% Cyano: {:.1}% | Pods: {:.2} | Snails: {}T+{}C",
        t.sim_time_s / 86_400.0,
        t.hour_of_day,
        t.mean_water_temp_c,
        c.o2_mg_l,
        c.ph,
        c.ta_dkh,
        c.ca_mg_l,
        c.tan_mg_l,
        c.no2_mg_l,
        c.no3_mg_l,
        c.po4_mg_l,
        e.silicate_umol_l,
        c.plenum_o2_mg_l,
        c.plenum_ph,
        c.sand_max_h2s_mg_l,
        e.mean_bioturbation_e9,
        a.rock_total_cover_pct,
        a.rock_pink_pct,
        a.rock_purple_pct,
        a.rock_burgundy_pct,
        a.back_glass_cover_pct,
        e.daily_feed_grams,
        e.mean_detritus_g_m2,
        e.diatom_cover_pct,
        e.turf_cover_pct,
        e.cyano_cover_pct,
        e.mean_pods_density,
        e.trochus_alive,
        e.cerith_alive,
    );
    GString::from(&s)
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-8 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

#[allow(clippy::too_many_arguments)]
fn push_cylinder_uv(
    verts: &mut PackedVector3Array,
    norms: &mut PackedVector3Array,
    colors: &mut PackedColorArray,
    uvs: &mut PackedVector2Array,
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    col: Color,
    uv_tag: Vector2,
) {
    let axis = normalize3([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let up = if axis[1].abs() < 0.85 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = normalize3(cross3(axis, up));
    let v = cross3(axis, u);
    let segs = 12usize;
    for i in 0..segs {
        let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
        let n0 = [
            u[0] * a0.cos() + v[0] * a0.sin(),
            u[1] * a0.cos() + v[1] * a0.sin(),
            u[2] * a0.cos() + v[2] * a0.sin(),
        ];
        let n1 = [
            u[0] * a1.cos() + v[0] * a1.sin(),
            u[1] * a1.cos() + v[1] * a1.sin(),
            u[2] * a1.cos() + v[2] * a1.sin(),
        ];
        let p00 = [a[0] + n0[0] * radius, a[1] + n0[1] * radius, a[2] + n0[2] * radius];
        let p10 = [a[0] + n1[0] * radius, a[1] + n1[1] * radius, a[2] + n1[2] * radius];
        let p11 = [b[0] + n1[0] * radius, b[1] + n1[1] * radius, b[2] + n1[2] * radius];
        let p01 = [b[0] + n0[0] * radius, b[1] + n0[1] * radius, b[2] + n0[2] * radius];
        for (p, n) in [(p00, n0), (p10, n1), (p11, n1), (p00, n0), (p11, n1), (p01, n0)] {
            verts.push(Vector3::new(p[0], p[1], p[2]));
            norms.push(Vector3::new(n[0], n[1], n[2]));
            colors.push(col);
            uvs.push(uv_tag);
        }
    }
}

/// Build one organic water-worn coral-rubble pebble (`ArrayMesh`, 80 smooth rounded triangles)
/// by subdividing an icosahedron once and applying subtle smooth harmonic nugget deformation.
fn build_organic_pebble_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let phi = (1.0_f32 + 5.0_f32.sqrt()) * 0.5;
    let raw_v: [[f32; 3]; 12] = [
        [-1.0, phi, 0.0],
        [1.0, phi, 0.0],
        [-1.0, -phi, 0.0],
        [1.0, -phi, 0.0],
        [0.0, -1.0, phi],
        [0.0, 1.0, phi],
        [0.0, -1.0, -phi],
        [0.0, 1.0, -phi],
        [phi, 0.0, -1.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, -1.0],
        [-phi, 0.0, 1.0],
    ];
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    let deform = |u: [f32; 3]| -> [f32; 3] {
        let d = normalize3(u);
        // Gentle water-worn asymmetric coral-nugget harmonic shaping
        let bump = 1.0
            + 0.14 * (d[0] * 2.8 + 0.5).sin() * (d[2] * 2.2 - 0.3).cos()
            + 0.09 * (d[1] * 3.4 - d[0] * 1.9).sin()
            - 0.06 * (d[2] * 4.5 + d[1] * 2.7).cos();
        [d[0] * bump, d[1] * bump, d[2] * bump]
    };

    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();

    for f in faces {
        let a = normalize3(raw_v[f[0]]);
        let b = normalize3(raw_v[f[1]]);
        let c = normalize3(raw_v[f[2]]);
        let ab = normalize3([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]);
        let bc = normalize3([(b[0] + c[0]) * 0.5, (b[1] + c[1]) * 0.5, (b[2] + c[2]) * 0.5]);
        let ca = normalize3([(c[0] + a[0]) * 0.5, (c[1] + a[1]) * 0.5, (c[2] + a[2]) * 0.5]);

        for tri in [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]] {
            let p0 = deform(tri[0]);
            let mut p1 = deform(tri[1]);
            let mut p2 = deform(tri[2]);
            let u0 = tri[0];
            let mut u1 = tri[1];
            let mut u2 = tri[2];

            // Guarantee outward CCW winding for Godot front-face culling & proper top-down lighting!
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let mut fn_dir = cross3(e1, e2);
            let centroid = [p0[0] + p1[0] + p2[0], p0[1] + p1[1] + p2[1], p0[2] + p1[2] + p2[2]];
            // Godot uses CW front faces in right-handed space: check cross(p1-p0, p2-p0) vs outward
            // Wait: in Godot ArrayMesh, front face is CLOCKWISE when viewed from outside -> (p2-p0) x (p1-p0) points OUTWARD!
            if fn_dir[0] * centroid[0] + fn_dir[1] * centroid[1] + fn_dir[2] * centroid[2] > 0.0 {
                std::mem::swap(&mut p1, &mut p2);
                std::mem::swap(&mut u1, &mut u2);
                fn_dir = [-fn_dir[0], -fn_dir[1], -fn_dir[2]];
            }
            let out_n = normalize3([-fn_dir[0], -fn_dir[1], -fn_dir[2]]);
            for (p, u) in [(p0, u0), (p1, u1), (p2, u2)] {
                // Blend radial smooth outward normal + outward face normal for natural rounded sheen
                let n = normalize3([
                    u[0] * 0.65 + out_n[0] * 0.35,
                    u[1] * 0.65 + out_n[1] * 0.35,
                    u[2] * 0.65 + out_n[2] * 0.35,
                ]);
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));
            }
        }
    }

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

/// Push a triangle guaranteed to have Godot clockwise outward front-face winding relative to `out_dir`.
#[allow(clippy::too_many_arguments)]
fn push_tri_cw_col(
    verts: &mut PackedVector3Array,
    norms: &mut PackedVector3Array,
    colors: &mut PackedColorArray,
    p0: [f32; 3],
    mut p1: [f32; 3],
    mut p2: [f32; 3],
    n0: [f32; 3],
    mut n1: [f32; 3],
    mut n2: [f32; 3],
    c0: Color,
    mut c1: Color,
    mut c2: Color,
) {
    let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
    // In Godot right-handed CW front faces, cross(p2-p0, p1-p0) points outward!
    let cw_n = cross3(e2, e1);
    let avg_n = [n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]];
    if cw_n[0] * avg_n[0] + cw_n[1] * avg_n[1] + cw_n[2] * avg_n[2] < 0.0 {
        std::mem::swap(&mut p1, &mut p2);
        std::mem::swap(&mut n1, &mut n2);
        std::mem::swap(&mut c1, &mut c2);
    }
    for (p, n, c) in [(p0, n0, c0), (p1, n1, c1), (p2, n2, c2)] {
        verts.push(Vector3::new(p[0], p[1], p[2]));
        norms.push(Vector3::new(n[0], n[1], n[2]));
        colors.push(c);
    }
}

/// Push a smooth ellipsoid lobe (e.g., muscular snail foot or antennae) with outward CW winding.
fn push_ellipsoid_part(
    verts: &mut PackedVector3Array,
    norms: &mut PackedVector3Array,
    colors: &mut PackedColorArray,
    center: [f32; 3],
    radii: [f32; 3],
    col: Color,
    rings: usize,
    segs: usize,
) {
    let eval = |iv: usize, iu: usize| -> ([f32; 3], [f32; 3]) {
        let v = iv as f32 / rings as f32 * std::f32::consts::PI;
        let u = iu as f32 / segs as f32 * std::f32::consts::TAU;
        let nx = v.sin() * u.cos();
        let ny = v.cos();
        let nz = v.sin() * u.sin();
        let p = [
            center[0] + nx * radii[0],
            center[1] + ny * radii[1],
            center[2] + nz * radii[2],
        ];
        let n = normalize3([nx / radii[0], ny / radii[1], nz / radii[2]]);
        (p, n)
    };
    for iv in 0..rings {
        for iu in 0..segs {
            let (p00, n00) = eval(iv, iu);
            let (p10, n10) = eval(iv + 1, iu);
            let (p11, n11) = eval(iv + 1, iu + 1);
            let (p01, n01) = eval(iv, iu + 1);
            push_tri_cw_col(verts, norms, colors, p00, p10, p11, n00, n10, n11, col, col, col);
            push_tri_cw_col(verts, norms, colors, p00, p11, p01, n00, n11, n01, col, col, col);
        }
    }
}

/// Procedurally generate an anatomically recognizable Indo-Pacific Banded *Trochus* Top-Shell
/// (`~15 mm` conical spiral shell with ivory-cream & radiating crimson-burgundy chevron bands + soft foot).
fn build_trochus_snail_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();
    let mut colors = PackedColorArray::new();

    // 1. Soft muscular olive-taupe foot + twin forward cephalic tentacles (`alpha = 0.0` -> fleshy roughness)
    let foot_col = Color::from_rgba(0.20, 0.18, 0.13, 0.0);
    push_ellipsoid_part(
        &mut verts,
        &mut norms,
        &mut colors,
        [0.0, 0.0014, 0.0012],
        [0.0052, 0.0016, 0.0076],
        foot_col,
        6,
        10,
    );
    let tent_col = Color::from_rgba(0.14, 0.12, 0.09, 0.0);
    for side in [-1.0_f32, 1.0_f32] {
        push_ellipsoid_part(
            &mut verts,
            &mut norms,
            &mut colors,
            [side * 0.0022, 0.0018, 0.0086],
            [0.0007, 0.0006, 0.0028],
            tent_col,
            4,
            6,
        );
    }

    // 2. 3.5-whorl conical banded Trochus top-shell (tilted gently backward by 14 deg)
    let turns = 3.5_f32;
    let n_u = 42usize;
    let n_v = 10usize;
    let tilt = -0.24_f32;
    let ct = tilt.cos();
    let st = tilt.sin();

    let eval_shell = |iu: usize, iv: usize| -> ([f32; 3], [f32; 3], Color) {
        let s = iu as f32 / n_u as f32; // 0 = wide base whorl, 1 = pointed apex
        let theta = s * turns * std::f32::consts::TAU;
        let phi = iv as f32 / n_v as f32 * std::f32::consts::TAU;

        let t = 1.0 - s; // 1 at base -> 0 at apex
        let major_r = 0.0046 * t.powf(1.08);
        let tube_r = (0.0031 * t.powf(1.05)).max(0.00025);
        let rib = 1.0 + 0.06 * (theta * 9.0 + phi * 1.2).sin();
        let r_loc = tube_r * rib;

        let cy = 0.0032 + s * 0.0112;
        let cx = major_r * theta.cos();
        let cz = major_r * theta.sin();

        let dir_r = [theta.cos(), 0.0, theta.sin()];
        let nx_l = dir_r[0] * phi.cos();
        let ny_l = phi.sin() * 0.90 + 0.25;
        let nz_l = dir_r[2] * phi.cos();
        let n_l = normalize3([nx_l, ny_l, nz_l]);

        let px_l = cx + n_l[0] * r_loc;
        let py_l = cy + n_l[1] * r_loc;
        let pz_l = cz + n_l[2] * r_loc;

        // Tilt gently back over foot along -Z
        let px = px_l;
        let py = 0.0020 + (py_l - 0.0020) * ct - pz_l * st;
        let pz = -0.0012 + (py_l - 0.0020) * st + pz_l * ct;
        let n = normalize3([n_l[0], n_l[1] * ct - n_l[2] * st, n_l[1] * st + n_l[2] * ct]);

        // Classic Indo-Pacific Banded Trochus radiating burgundy-terracotta stripes on weathered ivory shell!
        let band = (theta * 5.0 + s * 7.5 + phi.cos() * 0.45).sin();
        let stripe = ((band + 0.15) * 3.0).clamp(0.0, 1.0);
        let cream = [0.30, 0.26, 0.19];
        let crimson = [0.14, 0.018, 0.022];
        let col = Color::from_rgba(
            cream[0] + (crimson[0] - cream[0]) * stripe,
            cream[1] + (crimson[1] - cream[1]) * stripe,
            cream[2] + (crimson[2] - cream[2]) * stripe,
            1.0, // calcareous shell
        );
        ([px, py, pz], n, col)
    };

    for iu in 0..n_u {
        for iv in 0..n_v {
            let (p00, n00, c00) = eval_shell(iu, iv);
            let (p10, n10, c10) = eval_shell(iu + 1, iv);
            let (p11, n11, c11) = eval_shell(iu + 1, iv + 1);
            let (p01, n01, c01) = eval_shell(iu, iv + 1);
            push_tri_cw_col(&mut verts, &mut norms, &mut colors, p00, p10, p11, n00, n10, n11, c00, c10, c11);
            push_tri_cw_col(&mut verts, &mut norms, &mut colors, p00, p11, p01, n00, n11, n01, c00, c11, c01);
        }
    }

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

/// Procedurally generate an elongated spired *Cerithium* / *Nassarius* sand snail
/// (`~17 mm` turreted 5-whorl ribbed shell mottled in ivory, ochre & dark umber + sandy siphon foot).
fn build_cerith_snail_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();
    let mut colors = PackedColorArray::new();

    // 1. Compact sandy-beige foot + upturned anterior siphon peeking forward (+Z)
    let foot_col = Color::from_rgba(0.22, 0.19, 0.14, 0.0);
    push_ellipsoid_part(
        &mut verts,
        &mut norms,
        &mut colors,
        [0.0, 0.0012, 0.0028],
        [0.0028, 0.0013, 0.0052],
        foot_col,
        5,
        8,
    );
    push_ellipsoid_part(
        &mut verts,
        &mut norms,
        &mut colors,
        [0.0, 0.0022, 0.0082],
        [0.0007, 0.0009, 0.0026],
        foot_col,
        4,
        6,
    );

    // 2. Elongated 5-whorl turreted spire trailing backward along -Z (pitched up ~16 deg)
    let turns = 5.0_f32;
    let n_u = 48usize;
    let n_v = 10usize;
    let pitch = 0.26_f32;
    let cp = pitch.cos();
    let sp = pitch.sin();

    let eval_spire = |iu: usize, iv: usize| -> ([f32; 3], [f32; 3], Color) {
        let s = iu as f32 / n_u as f32; // 0 = aperture front, 1 = sharp trailing apex
        let theta = s * turns * std::f32::consts::TAU;
        let phi = iv as f32 / n_v as f32 * std::f32::consts::TAU;
        let t = 1.0 - s;

        let major_r = 0.0014 * t.powf(1.15);
        let tube_r = (0.0028 * t.powf(1.08)).max(0.00022);
        let bead = 1.0 + 0.11 * (theta * 7.0).sin() * (phi * 2.0).cos();
        let r_loc = tube_r * bead;

        // Axis runs backward along -Z from +0.004 to -0.013
        let ax_z = 0.0042 - s * 0.0168;
        let cx = major_r * theta.cos();
        let cy = 0.0028 + major_r * theta.sin();

        let n_l = normalize3([
            theta.cos() * phi.cos(),
            theta.sin() * phi.cos(),
            phi.sin() * 0.85,
        ]);
        let px_l = cx + n_l[0] * r_loc;
        let py_l = cy + n_l[1] * r_loc;
        let pz_l = ax_z + n_l[2] * r_loc;

        // Slight upward pitch toward the rear spire tip
        let dz = pz_l - 0.003;
        let px = px_l;
        let py = py_l - dz * sp;
        let pz = 0.003 + dz * cp;
        let n = normalize3([n_l[0], n_l[1] * cp - n_l[2] * sp, n_l[1] * sp + n_l[2] * cp]);

        // Mottled weathered bone-ivory, warm caramel & dark chocolate-umber Cerith spiral banding
        let mot = 0.5 + 0.5 * (theta * 3.0 + s * 11.0).sin() * (phi * 1.5).cos();
        let ivory = [0.34, 0.30, 0.23];
        let umber = [0.09, 0.055, 0.030];
        let col = Color::from_rgba(
            ivory[0] + (umber[0] - ivory[0]) * mot,
            ivory[1] + (umber[1] - ivory[1]) * mot,
            ivory[2] + (umber[2] - ivory[2]) * mot,
            1.0,
        );
        ([px, py, pz], n, col)
    };

    for iu in 0..n_u {
        for iv in 0..n_v {
            let (p00, n00, c00) = eval_spire(iu, iv);
            let (p10, n10, c10) = eval_spire(iu + 1, iv);
            let (p11, n11, c11) = eval_spire(iu + 1, iv + 1);
            let (p01, n01, c01) = eval_spire(iu, iv + 1);
            push_tri_cw_col(&mut verts, &mut norms, &mut colors, p00, p10, p11, n00, n10, n11, c00, c10, c11);
            push_tri_cw_col(&mut verts, &mut norms, &mut colors, p00, p11, p01, n00, n11, n01, c00, c11, c01);
        }
    }

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

fn format_summary(world: &ReefWorld) -> String {
    let flow_lph = world
        .config
        .pumps
        .first()
        .map(|p| p.flow_rate_lph)
        .unwrap_or(0.0);
    format!(
        "Preset: {:?} | Seed: {} | Pump: {:.0} L/h\nOpen Sand: {:.1}% | Patches: {} | Rock PAR: {:.1} | Sand PAR: {:.1}\nFlow Mean: {:.3} m/s | Max: {:.3} m/s | Bed dP: {:.3} Pa | Darcy: {:.1e} m/s",
        world.config.aquascape.preset,
        world.config.aquascape.seed,
        flow_lph,
        world.baked.total_open_sand_fraction * 100.0,
        world.baked.patches.len(),
        world.light.mean_rock_par,
        world.light.mean_sand_par,
        world.flow.mean_speed_ms,
        world.flow.max_speed_ms,
        world.flow.bed_pressure_std_pa,
        world.darcy.mean_vp_ms,
    )
}

fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn colormap_viridis(t: f32) -> Color {
    const STOPS: [[f32; 3]; 5] = [
        [0.267, 0.005, 0.329],
        [0.230, 0.322, 0.546],
        [0.128, 0.567, 0.551],
        [0.369, 0.789, 0.383],
        [0.993, 0.906, 0.144],
    ];
    let s = t.clamp(0.0, 1.0) * 4.0;
    let i = (s.floor() as usize).min(3);
    let f = s - i as f32;
    let a = STOPS[i];
    let b = STOPS[i + 1];
    Color::from_rgb(
        srgb_to_linear(a[0] + (b[0] - a[0]) * f),
        srgb_to_linear(a[1] + (b[1] - a[1]) * f),
        srgb_to_linear(a[2] + (b[2] - a[2]) * f),
    )
}
