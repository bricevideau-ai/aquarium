//! Thin `gdext` bridge connecting `reef-core` + `reef-vis` (Phase 0–2) to Godot 4,
//! including smooth per-vertex shader attributes (`UV`/`UV2`), cutaway Jaubert bed data,
//! and real-time 60 FPS advected flow micro-particles.

use godot::classes::{Engine, INode, Node};
use godot::prelude::*;

use reef_core::showcase::SHOWCASES;
use reef_core::worker::{Job, JobKind, SimSession, Tweak};
use reef_core::{
    GlassAlgaePolicy, Moonlight, PanePolicy, PhotoperiodConfig, TankConfig, READY_LAMPS,
    READY_MOONS,
};
use reef_procgen::arrange::Arrangement;
use reef_procgen::{AquascapePreset, RockAttachment};
use reef_vis::export_vtk_bundle;

mod bedvis;
mod coralvis;
mod crabvis;
mod cucumbervis;
mod faces;
mod fishvis;
mod flowvis;
mod grain_card;
mod growth;
mod hairvis;
mod inhabitants;
mod landscape;
mod loose_sand;
mod matvis;
mod paint;
mod pebbles;
mod plantvis;
mod procvis;
mod pumps;
mod redraw;
mod rockdraft;
mod sandvis;
mod seaweedvis;
mod section;
mod settledvis;
mod shrimpvis;
mod snaildrape;
mod snailvis;
mod stay_loaded;
mod surfacevis;
mod telemetry;
mod urchinvis;

struct AquariumExtension;

#[gdextension]
unsafe impl ExtensionLibrary for AquariumExtension {
    fn on_stage_init(stage: InitStage) {
        // The editor has to unload it to take a new build
        if stage == InitStage::Scene && !Engine::singleton().is_editor_hint() {
            stay_loaded::stay_loaded();
        }
    }
}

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
    /// Render-only fine rock surface for the current tank (built on a helper thread after
    /// each build/load; `None` until ready, the simulation mesh is drawn meanwhile).
    visual_rock: Option<std::sync::Arc<procvis::VisualRock>>,
    snail_drapes: snaildrape::Drapes,
    troupe: shrimpvis::Troupe,
    pincushions: urchinvis::Pincushions,
    crawlers: crabvis::Crawlers,
    loose_sand: loose_sand::LooseSand,
    school: fishvis::School,
    visual_rock_rx: Option<std::sync::mpsc::Receiver<procvis::VisualRock>>,
    /// The pit that the drawn rock was meshed for.
    rock_bared: Vec<reef_procgen::visual_rock::Bared>,
    redraw: redraw::Redraw,
    growth: growth::Growth,
    draft: rockdraft::Draft,
    live_shape: flowvis::LiveShape,
    /// Tufts of hair algae on their way.
    hair: Option<std::sync::mpsc::Receiver<Vec<f32>>>,
    /// Whether the next tank starts with dry sand and fresh live rock.
    fresh: bool,
    /// Whether it gets a screen in its sand.
    sand_screen: bool,
}

#[godot_api]
impl INode for ReefController {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            sim: SimSession::new(),
            particle_pos: Vec::new(),
            particle_rng: 0x1234_5678,
            visual_rock: None,
            snail_drapes: snaildrape::Drapes::default(),
            troupe: shrimpvis::Troupe::default(),
            pincushions: urchinvis::Pincushions::default(),
            crawlers: crabvis::Crawlers::default(),
            loose_sand: loose_sand::LooseSand::default(),
            school: fishvis::School::default(),
            visual_rock_rx: None,
            rock_bared: Vec::new(),
            redraw: redraw::Redraw::default(),
            growth: growth::Growth::default(),
            draft: rockdraft::Draft::default(),
            live_shape: flowvis::LiveShape::default(),
            hair: None,
            fresh: false,
            sand_screen: true,
        }
    }
}

#[godot_api]
impl ReefController {
    /// Whether tanks built from now on start with dry sand and fresh live rock, without animals, corals,
    /// *Sargassum* or food.
    #[func]
    fn set_fresh_start(&mut self, on: bool) {
        self.fresh = on;
    }

    /// Whether tanks built from now on get a coarse window screen halfway down in the sand, which stops digging
    /// gobies.
    #[func]
    fn set_sand_screen(&mut self, on: bool) {
        self.sand_screen = on;
    }

    /// Start baking a procedural Jaubert reef tank and solving Phase 1 flow/Darcy/light + Phase 2
    /// initial state on the simulation thread. `poll_sim` returns `"built"` when it is ready.
    /// `rock_attachment_mm` holds the thin-neck cutoffs of `reef_procgen::RockAttachment`:
    /// (simulated neck, drawn neck, full pit depth). The fourth preset is a single live rock, and after
    /// it come the tanks of `showcases`, which bring all that is theirs;
    /// `pumps` as in `get_pumps`; `with_draft` takes the rocks of the draft (see `draft_begin`) and the corals that come with them.
    #[func]
    fn build_tank(
        &mut self,
        preset_idx: i32,
        seed: i64,
        pumps: VarArray,
        clean_all_glass: bool,
        rock_attachment_mm: Vector3,
        with_draft: bool,
    ) -> GString {
        let preset = match preset_idx {
            1 => AquascapePreset::TwinIslandCanyon,
            2 => AquascapePreset::ReefSlopeLedge,
            _ => AquascapePreset::CentralBommie,
        };
        let showcase = usize::try_from(preset_idx - rockdraft::SINGLE_ROCK - 1).ok();
        let showcase = showcase.and_then(|k| SHOWCASES.get(k));
        let mut cfg = showcase.map_or_else(TankConfig::default, |s| (s.config)());
        // Another refugium is as large as the one it replaces
        let view = self.sim.view.as_ref().filter(|w| w.is_refugium());
        if let Some(w) = view.filter(|_| showcase.is_none()) {
            cfg = w.config.clone();
            cfg.aquascape.pieces.clear();
        }
        if showcase.is_none() {
            cfg.aquascape.preset = preset;
            cfg.aquascape.seed = seed.max(0) as u64;
        }
        cfg.aquascape.attachment = RockAttachment {
            neck_cutoff_mm: rock_attachment_mm.x,
            visual_neck_cutoff_mm: rock_attachment_mm.y,
            pit_full_depth_mm: rock_attachment_mm.z,
        }
        .clamped();
        let mut riders = Vec::new();
        if with_draft {
            if let Some(bed) = self.draft.bed() {
                cfg.bed = bed;
            }
            (cfg.aquascape.pieces, riders) = self.draft.take();
            cfg.aquascape.max_sand_coverage = 1.0;
            // On other rocks its corals would not find their places
            cfg.showcase = None;
        } else if preset_idx == rockdraft::SINGLE_ROCK {
            cfg.aquascape.pieces =
                Arrangement::single(cfg.dimensions, cfg.bed.clone(), &cfg.aquascape).pieces;
            cfg.aquascape.max_sand_coverage = 1.0;
        }
        let halfway = 0.5 * cfg.bed.sand_mean_depth_m;
        cfg.bed.mid_screen_depth_m = self.sand_screen.then_some(halfway);
        if cfg.showcase.is_none() {
            cfg.pumps = pumps::pumps_of(&pumps, &cfg);
        }
        if self.fresh {
            cfg.start_fresh();
        }
        if clean_all_glass {
            cfg.glass_algae_policy = GlassAlgaePolicy {
                front: PanePolicy::Cleaned,
                back: PanePolicy::Cleaned,
                left: PanePolicy::Cleaned,
                right: PanePolicy::Cleaned,
            };
        }

        self.sim.submit(Job::Build {
            config: Box::new(cfg),
            flow_opts: rockdraft::flow_quality(),
            light_opts: rockdraft::light_quality(),
            // Start interactive viewer at midday (12:00) so 1x Real Time opens in bright steady daylight
            start_hour_of_day: 12.0,
            riders,
        });
        GString::from("Building tank (baking rock, solving flow and light)...")
    }

    /// Names, as on the command line, of the tanks laid out after real ones.
    #[func]
    fn showcases(&self) -> PackedStringArray {
        SHOWCASES.iter().map(|s| GString::from(s.arg)).collect()
    }

    /// What the scene around the water has to fit: `size` and `water_y` of the tank (m), `lamp_center`
    /// and `lamp_size` (x, z) of its lamp, and whether there is a `bright_back` behind it.
    #[func]
    fn tank_frame(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let (t, lamp) = (&world.config.dimensions, &world.config.light);
        d.set("size", Vector3::new(t.length_x, t.height_y, t.depth_z));
        d.set("water_y", t.water_surface_y);
        procvis::SEEN_FROM_AFAR.store(
            t.length_x > procvis::WIDE_TANK_M,
            std::sync::atomic::Ordering::Relaxed,
        );
        let [x, z] = lamp.center_xz;
        d.set("lamp_center", Vector3::new(x, lamp.mount_y_m, z));
        let [wide, deep] = lamp.panel_size_xz;
        d.set("lamp_size", Vector2::new(wide, deep));
        d.set("bright_back", world.config.showcase.is_some());
        d
    }

    #[func]
    fn set_clean_all_glass(&mut self, clean_all: bool) {
        self.sim.tweak(Tweak::BackGlassCleaned(clean_all));
    }

    /// Change `percent` of the water every `days` days, 0 for never, for new water of `kh` dKH.
    #[func]
    fn set_water_change(&mut self, percent: f32, days: f32, kh: f32) {
        self.sim.tweak(Tweak::WaterChange(
            reef_core::water_care::WaterChangeConfig {
                share: 0.01 * percent,
                every_days: days,
                kh_dkh: kh,
            },
        ));
    }

    /// Limewater as `percent` of the top-off, and `dkh` of alkalinity a day from a two-part doser.
    #[func]
    fn set_dosing(&mut self, percent: f32, dkh: f32) {
        self.sim
            .tweak(Tweak::Dosing(reef_core::water_care::DosingConfig {
                limewater: 0.01 * percent,
                two_part_dkh_per_day: dkh,
            }));
    }

    /// Add a refugium of `size` (length, height of the water and depth in m), or change the flow through
    /// the one there is; 0 L/h takes it out. `opposite`: lit while the main tank is dark.
    #[func]
    fn set_refugium(&mut self, size: Vector3, flow_lph: f32, opposite: bool) -> GString {
        self.sim.submit(Job::Refugium {
            size_m: size.to_array(),
            flow_lph,
            opposite,
            flow_opts: rockdraft::flow_quality(),
            light_opts: rockdraft::light_quality(),
        });
        GString::from("Setting up the refugium...")
    }

    /// Show the refugium, or the main tank again. What is done to a tank from then on is done to that one.
    #[func]
    fn switch_tanks(&mut self) {
        self.sim.submit(Job::SwitchTanks);
    }

    /// Water through the protein skimmer (L/h), 0 for none.
    #[func]
    fn set_skimmer_lph(&mut self, lph: f32) {
        self.sim.tweak(Tweak::SkimmerLph(lph));
    }

    /// Water drawn through a surface skimmer in the tank (L/h).
    #[func]
    fn set_surface_skimmer_lph(&mut self, lph: f32) {
        self.sim.tweak(Tweak::SurfaceSkimmerLph(lph));
    }

    /// Wipe the panes kept clean every so many days (0 = always bare).
    #[func]
    fn set_wipe_glass_days(&mut self, days: f32) {
        self.sim.tweak(Tweak::WipeGlassDays(days));
    }

    /// Scrape the back glass every so many days (0 = never).
    #[func]
    fn set_scrape_back_glass_days(&mut self, days: f32) {
        self.sim.tweak(Tweak::ScrapeBackGlassDays(days));
    }

    /// Lamps ready to choose, the usual one first: `name`, `arg`, `flux` per band, violet to red, and
    /// `uv` (µmol/s at midday).
    #[func]
    fn ready_lamps(&self) -> VarArray {
        READY_LAMPS
            .iter()
            .map(|l| {
                let mut d = VarDictionary::new();
                d.set("name", l.name);
                d.set("arg", l.arg);
                d.set("flux", &PackedFloat32Array::from(l.flux_umol_s));
                d.set("uv", l.uv_umol_s);
                d.to_variant()
            })
            .collect()
    }

    /// Moonlights ready to choose, the usual one first: `name`, `arg`, `flux` per band and `uv` (percent).
    #[func]
    fn ready_moons(&self) -> VarArray {
        READY_MOONS
            .iter()
            .map(|m| {
                let mut d = VarDictionary::new();
                d.set("name", m.name);
                d.set("arg", m.arg);
                d.set("flux", &PackedFloat32Array::from(m.light.percent));
                d.set("uv", m.light.uv_percent);
                d.to_variant()
            })
            .collect()
    }

    /// UV of this tank's lamp at midday (µmol/s).
    #[func]
    fn lamp_uv(&self) -> f32 {
        let world = self.sim.view.as_ref();
        world.map_or(READY_LAMPS[0].uv_umol_s, |w| w.config.light.uv_umol_s)
    }

    /// Only for looking.
    #[func]
    fn set_lamp_uv(&mut self, flux: f32) {
        self.sim.tweak(Tweak::LampUv(flux));
    }

    /// Light of this tank at night: `flux` per band and `uv` (percent).
    #[func]
    fn moonlight(&self) -> VarDictionary {
        let world = self.sim.view.as_ref();
        let moon = world.map_or(Moonlight::default(), |w| w.config.light.moon);
        let mut d = VarDictionary::new();
        d.set("flux", &PackedFloat32Array::from(moon.percent));
        d.set("uv", moon.uv_percent);
        d
    }

    /// Only for looking.
    #[func]
    fn set_moonlight(&mut self, flux: PackedFloat32Array, uv: f32) {
        if let Ok(percent) = <[f32; 5]>::try_from(flux.as_slice()) {
            self.sim.tweak(Tweak::Moonlight(Moonlight {
                percent,
                uv_percent: uv,
            }));
        }
    }

    /// Light this tank's lamp gives off at midday per band (µmol/s).
    #[func]
    fn lamp_spectrum(&self) -> PackedFloat32Array {
        let flux = match self.sim.view.as_ref() {
            Some(world) => world.config.light.peak_flux_umol_s,
            None => READY_LAMPS[0].flux_umol_s,
        };
        PackedFloat32Array::from(flux)
    }

    /// Set the light the lamp gives off at midday per band (µmol/s).
    #[func]
    fn set_lamp_spectrum(&mut self, flux: PackedFloat32Array) {
        if let Ok(flux) = <[f32; 5]>::try_from(flux.as_slice()) {
            self.sim.tweak(Tweak::LampSpectrum(flux));
        }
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
            motion: Default::default(),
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
    /// `"built"`, `"loaded"`, `"rearranged"`, `"refugium"` (added, taken out or its flow changed), `"switched"` (the other tank is on screen), `"flow"`, `"followed"` (the flow has adapted to grown corals or moved sand), `"advanced"`, `"days"`, `"saved"`, `"visual"` (the fine
    /// render-only rock surface is ready: rebuild the surface mesh), or `"error: ..."`.
    #[func]
    fn poll_sim(&mut self) -> GString {
        let ev = match self.sim.poll() {
            Ok(Some(ev)) => ev,
            Ok(None) => {
                // The fine visual rock surface finishing is reported as "visual"
                if let Some(rx) = &self.visual_rock_rx {
                    if let Ok(vr) = rx.try_recv() {
                        self.visual_rock = Some(std::sync::Arc::new(vr));
                        self.visual_rock_rx = None;
                        return GString::from("visual");
                    }
                }
                return GString::new();
            }
            Err(e) => return GString::from(&format!("error: {}", e)),
        };
        if let Some(e) = ev.error {
            return GString::from(&format!("error: {}", e));
        }
        let name = match ev.kind {
            JobKind::Built => "built",
            JobKind::Loaded => "loaded",
            JobKind::FlowUpdated => "flow",
            JobKind::FlowFollowed => "followed",
            JobKind::Rearranged => "rearranged",
            JobKind::RefugiumSet => "refugium",
            JobKind::TanksSwitched => "switched",
            JobKind::Advanced => "advanced",
            JobKind::AdvancedDays => "days",
            JobKind::Saved => "saved",
        };
        if matches!(
            ev.kind,
            JobKind::Built
                | JobKind::Loaded
                | JobKind::Rearranged
                | JobKind::RefugiumSet
                | JobKind::TanksSwitched
        ) {
            self.seed_flow_particles();
            self.start_visual_rock();
        } else {
            self.follow_burrow();
        }
        GString::from(name)
    }

    /// Grain of the rock for its shader, ready once the first fine rock is.
    #[func]
    fn rock_grain() -> Gd<godot::classes::ImageTexture> {
        procvis::rock_grain_texture()
    }

    /// True while the fine visual rock surface is still being meshed.
    #[func]
    fn is_visual_pending(&self) -> bool {
        self.visual_rock_rx.is_some()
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

    /// Age of the tank on screen: `x` = days since it was started, `y` = hour of day (0..24).
    #[func]
    fn get_tank_clock(&self) -> Vector2 {
        match self.sim.view.as_ref() {
            Some(world) => Vector2::new((world.sim_days()) as f32, world.hour_of_day()),
            None => Vector2::ZERO,
        }
    }

    /// Settings of the current tank (for syncing UI controls after loading a checkpoint):
    /// `feed_g_per_day`, `nori_g_per_day`, `stock` (as `stock_counts`), `fresh`, `sand_screen`, `sargassum`, `zoanthus_mixed`, `leather_cm`, `wavebox_mm`, `preset`, `seed`, `clean_back_glass`, `scrape_back_glass_days`, `wipe_glass_days`,
    /// `rock_attachment_mm` (as passed to `build_tank`).
    #[func]
    fn get_tank_settings(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let cfg = &world.config;
        d.set("feed_g_per_day", cfg.feeding.daily_feed_grams);
        d.set("nori_g_per_day", cfg.feeding.nori_g_per_day);
        d.set("scrape_back_glass_days", cfg.scrape_back_glass_days);
        d.set("wipe_glass_days", cfg.wipe_glass_days);
        let change = cfg.water_change;
        d.set(
            "water_change_percent",
            change.map_or(0.0, |w| 100.0 * w.share),
        );
        d.set("water_change_days", change.map_or(7.0, |w| w.every_days));
        d.set("water_change_kh", change.map_or(7.0, |w| w.kh_dkh));
        let dosing = cfg.dosing.unwrap_or_default();
        d.set("limewater_percent", 100.0 * dosing.limewater);
        d.set("two_part_dkh", dosing.two_part_dkh_per_day);
        let other = world.refugium.as_ref();
        d.set("refugium_lph", other.map_or(0.0, |r| r.flow_lph));
        d.set("is_refugium", world.is_refugium());
        d.set("surface_skimmer_lph", cfg.surface_skimmer_lph);
        d.set("skimmer_lph", cfg.skimmer.map_or(0.0, |s| s.flow_lph));
        d.set("stock", &self.stock_counts());
        let named = |s: &reef_core::showcase::Showcase| Some(s.arg) == cfg.showcase.as_deref();
        let showcase = SHOWCASES.iter().position(named);
        let preset = match cfg.aquascape.preset {
            _ if showcase.is_some() => rockdraft::SINGLE_ROCK + 1 + showcase.unwrap_or(0) as i32,
            _ if cfg.aquascape.pieces.len() == 1 => rockdraft::SINGLE_ROCK,
            AquascapePreset::TwinIslandCanyon => 1,
            AquascapePreset::ReefSlopeLedge => 2,
            _ => 0,
        };
        d.set("preset", preset as i64);
        d.set("seed", cfg.aquascape.seed as i64);
        let fine = cfg.bed.grain_diameter_mm < pebbles::FINE_SAND_MM;
        d.set("fine_sand", fine);
        let a = cfg.aquascape.attachment;
        d.set(
            "rock_attachment_mm",
            Vector3::new(
                a.neck_cutoff_mm,
                a.visual_neck_cutoff_mm,
                a.pit_full_depth_mm,
            ),
        );
        d.set(
            "clean_back_glass",
            cfg.glass_algae_policy.back == PanePolicy::Cleaned,
        );
        d.set("sand_screen", cfg.bed.mid_screen_depth_m.is_some());
        d.set("fresh", !cfg.start.live_sand);
        d.set("sargassum", !world.macroalga.plants.is_empty());
        d.set("zoanthus_mixed", world.config.mat_corals.zoanthus_mixed);
        d.set("leather_cm", 100.0 * world.config.mat_corals.leather_m);
        d.set(
            "wavebox_mm",
            cfg.wavebox.map(|w| w.amplitude_m * 1e3).unwrap_or(0.0),
        );
        d
    }

    /// One-line tank summary (rock, flow, light) for the status label.
    #[func]
    fn get_summary(&self) -> GString {
        match self.sim.view.as_ref() {
            Some(world) => GString::from(&telemetry::format_summary(world)),
            None => GString::from("No tank initialized"),
        }
    }

    #[func]
    fn get_telemetry(&self) -> GString {
        if let Some(t) = self.sim.last_telemetry.as_ref() {
            return telemetry::format_telemetry(t);
        }
        let Some(world) = self.sim.view.as_ref() else {
            return GString::from("No tank initialized");
        };
        telemetry::format_telemetry(&world.telemetry())
    }

    /// Light now relative to noon (`0.002..1.0`) for driving LED intensity & caustics.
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
            / PhotoperiodConfig::NOON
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
