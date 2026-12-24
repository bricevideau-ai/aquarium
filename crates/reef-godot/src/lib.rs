//! Thin `gdext` bridge connecting `reef-core` + `reef-vis` (Phase 0–2) to Godot 4,
//! including smooth per-vertex shader attributes (`UV`/`UV2`), cutaway Jaubert bed data,
//! and real-time 60 FPS advected flow micro-particles.

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh, Node};
use godot::prelude::*;

use reef_core::coral::StonySpecies;
use reef_core::mat_coral::MatSpecies;
use reef_core::worker::{Job, JobKind, SimSession, Tweak};
use reef_core::{
    FishSpecies, FlowSolveOptions, GlassAlgaePolicy, LightSolveOptions, PanePolicy, ReefWorld,
    ShrimpSpecies, SnailSpecies, TankConfig, CCA_BURGUNDY, CCA_PINK, CCA_PURPLE,
};
use reef_kernels::chem::{SP_H2S, SP_NO3, SP_O2};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::{idx_2d, idx_3d, idx_sand, CellKind, PatchMaterial};
use reef_procgen::{AquascapePreset, RockAttachment};
use reef_vis::{build_field_registry, export_vtk_bundle};

mod coralvis;
mod cucumbervis;
mod fishvis;
mod matvis;
mod plantvis;
mod procvis;
mod sandvis;
mod section;
mod shrimpvis;
mod snaildrape;
mod urchinvis;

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
    /// Render-only fine rock surface for the current tank (built on a helper thread after
    /// each build/load; `None` until ready, the simulation mesh is drawn meanwhile).
    visual_rock: Option<std::sync::Arc<procvis::VisualRock>>,
    snail_drapes: snaildrape::Drapes,
    troupe: shrimpvis::Troupe,
    school: fishvis::School,
    visual_rock_rx: Option<std::sync::mpsc::Receiver<procvis::VisualRock>>,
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
            school: fishvis::School::default(),
            visual_rock_rx: None,
        }
    }
}

#[godot_api]
impl ReefController {
    /// Start baking a procedural Jaubert reef tank and solving Phase 1 flow/Darcy/light + Phase 2
    /// initial state on the simulation thread. `poll_sim` returns `"built"` when it is ready.
    /// `rock_attachment_mm` holds the thin-neck cutoffs of `reef_procgen::RockAttachment`:
    /// (simulated neck, drawn neck, full pit depth).
    #[func]
    fn build_tank(
        &mut self,
        preset_idx: i32,
        seed: i64,
        flow_lph: f32,
        clean_all_glass: bool,
        rock_attachment_mm: Vector3,
    ) -> GString {
        let preset = match preset_idx {
            1 => AquascapePreset::TwinIslandCanyon,
            2 => AquascapePreset::ReefSlopeLedge,
            _ => AquascapePreset::CentralBommie,
        };
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        cfg.aquascape.seed = seed.max(0) as u64;
        cfg.aquascape.attachment = RockAttachment {
            neck_cutoff_mm: rock_attachment_mm.x,
            visual_neck_cutoff_mm: rock_attachment_mm.y,
            pit_full_depth_mm: rock_attachment_mm.z,
        }
        .clamped();
        cfg.set_total_flow_lph(flow_lph.clamp(0.0, 3000.0));
        if clean_all_glass {
            cfg.glass_algae_policy = GlassAlgaePolicy {
                front: PanePolicy::Cleaned,
                back: PanePolicy::Cleaned,
                left: PanePolicy::Cleaned,
                right: PanePolicy::Cleaned,
            };
        }

        let flow_opts = FlowSolveOptions {
            coarse_steps: 9000,
            warmup_steps: 380,
            average_steps: 200,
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
            coarse_steps: 9000,
            warmup_steps: 380,
            average_steps: 200,
            ..Default::default()
        };
        self.sim.submit(Job::SetPumpFlow {
            flow_lph,
            flow_opts,
        });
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

    /// Put grown snails of a species in, or take some out, until there are `count`.
    #[func]
    fn set_snails(&mut self, species: i32, count: i32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        let most = reef_core::snail_life::MAX_SNAILS as i32;
        if let Some(&species) = SnailSpecies::ALL.get(species as usize) {
            let n = count.clamp(0, most) as usize;
            self.sim.tweak(Tweak::Snails(species, n));
        }
        self.get_telemetry()
    }

    /// Put this much nori (`g/day`) on the rock for the snails.
    #[func]
    fn set_daily_nori_grams(&mut self, grams: f32) {
        self.sim.tweak(Tweak::DailyNoriGrams(grams));
    }

    /// Put young collector urchins in, or take the largest out, until there are `count`.
    #[func]
    fn set_urchins(&mut self, count: i32) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.tweak(Tweak::Urchins(count.clamp(0, 5) as usize));
        self.get_telemetry()
    }

    /// `MultiMesh` of the collector urchins.
    #[func]
    fn build_urchin_multimesh(&self) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        mm.set_mesh(&urchinvis::mesh());
        self.update_urchin_multimesh(mm.clone());
        mm
    }

    /// Move the urchins to where they are now.
    #[func]
    fn update_urchin_multimesh(&self, mut mm: Gd<MultiMesh>) {
        urchinvis::place(self.sim.view.as_ref(), &mut mm);
    }

    /// Put black sea cucumbers in, or take the largest out, until there are `count`.
    #[func]
    fn set_cucumbers(&mut self, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        self.sim.tweak(Tweak::Cucumbers(count.clamp(0, 3) as usize));
        self.get_telemetry()
    }

    /// Put half-grown shrimps in (0 = *Lysmata amboinensis*, 1 = *L. debelius*, 2 = *L. wurdemanni*),
    /// or take the largest out, until there are `count`.
    #[func]
    fn set_shrimps(&mut self, species: i64, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        if let Some(&s) = ShrimpSpecies::ALL.get(species as usize) {
            self.sim
                .tweak(Tweak::Shrimps(s, count.clamp(0, 6) as usize));
        }
        self.get_telemetry()
    }

    /// Body of a shrimp in one piece, moved by the bones from `shrimp_poses`.
    #[func]
    fn build_shrimp_mesh() -> Gd<ArrayMesh> {
        shrimpvis::mesh()
    }

    /// Put fishes in (0 = firefish), or take the largest out, until there are `count`.
    #[func]
    fn set_fishes(&mut self, species: i64, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        if let Some(&s) = FishSpecies::ALL.get(species as usize) {
            self.sim.tweak(Tweak::Fishes(s, count.max(0) as usize));
        }
        self.get_telemetry()
    }

    /// Move the rigs of the fishes on by `delta` seconds: see `School::poses`.
    #[func]
    fn fish_poses(&mut self, delta: f32) -> VarArray {
        self.school.poses(self.sim.view.as_ref(), delta)
    }

    /// Give fish `k` a fright, or (`clean`) send it to a cleaner shrimp.
    #[func]
    fn prompt_fish(&mut self, k: i64, clean: bool) {
        if let Some(w) = self.sim.view.as_mut() {
            if clean {
                w.fishes.seek_cleaner(k as usize);
            } else {
                w.fishes.startle(k as usize);
            }
        }
    }

    /// Body (surface 0) and fins (surface 1) of a firefish, moved by the bones from `fish_poses`.
    #[func]
    fn build_fish_mesh() -> Gd<ArrayMesh> {
        fishvis::mesh()
    }

    /// Move the shrimps on by `delta` seconds: see `Troupe::poses`.
    #[func]
    fn shrimp_poses(&mut self, delta: f32) -> VarArray {
        self.troupe.poses(self.sim.view.as_ref(), delta)
    }

    /// Put fragments of a stony coral (0 = *Stylophora*, 1 = *Seriatopora*, 2 = *Montipora*, see
    /// `StonySpecies`) on the rock, or take the last ones out.
    #[func]
    fn set_corals(&mut self, species: i64, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        let most = reef_core::coral::MAX_COLONIES as i32;
        if let Some(&species) = StonySpecies::ALL.get(species as usize) {
            let n = count.clamp(0, most) as usize;
            self.sim.tweak(Tweak::StonyCoral(species, n));
        }
        self.get_telemetry()
    }

    /// Changes when the corals have grown enough to be drawn again.
    #[func]
    fn coral_revision(&self) -> i64 {
        self.sim.view.as_ref().map_or(0, coralvis::revision)
    }

    /// Meshes, polyps and colours of the coral colonies (see `coralvis::colonies`).
    #[func]
    fn build_corals(&self) -> VarArray {
        coralvis::colonies(self.sim.view.as_ref())
    }

    /// Put fragments of a mat coral (0 = *Xenia*, 1 = *Briareum*, 2 = *Zoanthus*, then the mushrooms, see `MatSpecies`) on the rock, or take the last
    /// ones out with all that has grown from them.
    #[func]
    fn set_mat_coral(&mut self, species: i64, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        if let Some(&species) = MatSpecies::ALL.get(species as usize) {
            let n = count.clamp(0, species.traits().most_fragments as i32) as usize;
            self.sim.tweak(Tweak::MatCoral(species, n));
        }
        self.get_telemetry()
    }

    /// Whether pieces of *Zoanthus* put in from now on are a mix of colour forms.
    #[func]
    fn set_zoanthus_mixed(&mut self, on: bool) {
        if self.sim.view.is_some() {
            self.sim.tweak(Tweak::ZoanthusMixed(on));
        }
    }

    /// The heads of all mat corals in the tank, `seed` to a number that changes when one has to be
    /// drawn again.
    #[func]
    fn mat_coral_heads(&self) -> VarDictionary {
        matvis::heads(self.sim.view.as_ref())
    }

    /// Planes between polyps that press against each other, by `seed` (see `matvis::walls`).
    #[func]
    fn mat_coral_walls(&self) -> VarDictionary {
        matvis::walls(self.sim.view.as_ref())
    }

    /// How far the polyps of each head that can draw them in are out (0 to 1), by `seed`, in `light`
    /// relative to midday.
    #[func]
    fn mat_coral_reach(&self, light: f32) -> VarDictionary {
        let mut d = VarDictionary::new();
        for w in self.sim.view.iter() {
            for h in &w.mat_corals.heads {
                if h.traits().hides.is_some() {
                    d.set(h.seed as i64, w.polyps_reach(h, light));
                }
            }
        }
        d
    }

    /// Meshes and state of one head (see `matvis::head`); `polyps` holds what
    /// `build_mat_coral_polyps` gave for each species.
    #[func]
    fn build_mat_coral_head(&self, seed: i64, polyps: VarArray) -> VarDictionary {
        matvis::head(self.sim.view.as_ref(), seed, &polyps)
    }

    /// One polyp of each species, from coarse to fine.
    #[func]
    fn build_mat_coral_polyps() -> VarArray {
        MatSpecies::ALL
            .iter()
            .map(|s| matvis::polyp_meshes(*s).to_variant())
            .collect()
    }

    /// A mushroom coral on a flat rock, without a tank (see `matvis::sample`).
    #[func]
    fn build_mushroom_sample(
        species: i64,
        at: Vector3,
        width_m: f32,
        mouths: i64,
        seed: i64,
    ) -> VarDictionary {
        matvis::sample(species, at, width_m, mouths, seed)
    }

    /// Mean beats per minute of the polyps of each species.
    #[func]
    fn mat_coral_beats(&self) -> PackedFloat32Array {
        let beats = |w: &ReefWorld| {
            MatSpecies::ALL
                .iter()
                .map(|s| w.mat_corals.beats(*s))
                .collect()
        };
        self.sim.view.as_ref().map(beats).unwrap_or_default()
    }

    /// Body of a sea cucumber, lying straight (see `cucumber.gdshader`).
    #[func]
    fn build_cucumber_mesh() -> Gd<ArrayMesh> {
        cucumbervis::mesh()
    }

    /// Where the sea cucumbers lie now: a dictionary each with `spine`, `length` and `walked`.
    #[func]
    fn cucumber_poses(&self) -> VarArray {
        cucumbervis::poses(self.sim.view.as_ref())
    }

    /// `MultiMesh` of the pellets of sand they leave behind.
    #[func]
    fn build_pellet_multimesh(&self) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        mm.set_mesh(&cucumbervis::pellet_mesh());
        self.update_pellet_multimesh(mm.clone());
        mm
    }

    #[func]
    fn update_pellet_multimesh(&self, mut mm: Gd<MultiMesh>) {
        cucumbervis::place_pellets(self.sim.view.as_ref(), &mut mm);
    }

    /// What the urchins scraped off the back glass, 2 mm per pixel from its lower left corner:
    /// 1 = bare, fading as it is overgrown again. `null` if there is nothing to show.
    #[func]
    fn grazing_trail_image(&self) -> Option<Gd<godot::classes::Image>> {
        urchinvis::trail_image(self.sim.view.as_ref()?)
    }

    /// Advance 60 FPS smooth snail crawling along the 2D `SurfacePatchGraph` edges.
    #[func]
    fn advance_snails(&mut self, dt_real_s: f32) {
        if let Some(world) = self.sim.view.as_mut() {
            world.advance_snails_visual(dt_real_s);
        }
    }

    /// `MultiMesh` of the snails of a species (index into `SnailSpecies::ALL`: Trochus, Cerith,
    /// Stomatella, Columbella, Nassarius).
    #[func]
    fn build_snail_multimesh(&mut self, species: i32) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        mm.set_mesh(&procvis::snail_array_mesh(species));
        self.snail_drapes.clear();
        self.update_snail_multimesh(species, mm.clone());
        mm
    }

    /// Procedural snail (`0` = Trochus, `1` = Cerith): surface 0 is the grown shell, surface 1
    /// the soft body. Shell `UV` indexes the pigment atlas from `build_shell_texture`.
    #[func]
    fn build_snail_mesh(species: i32) -> Gd<ArrayMesh> {
        procvis::snail_array_mesh(species)
    }

    /// Reaction-diffusion pigment atlas for a species (`SHELL_VARIANTS` individuals stacked).
    #[func]
    fn build_shell_texture(species: i32) -> Gd<godot::classes::ImageTexture> {
        procvis::shell_texture(species)
    }

    /// Number of individuals in each shell pigment atlas.
    #[func]
    fn shell_variant_count() -> i32 {
        procvis::SHELL_VARIANTS as i32
    }

    /// Fast per-frame transform refresh without rebuilding geometry.
    #[func]
    fn update_snail_multimesh(&mut self, species: i32, mut mm: Gd<MultiMesh>) {
        if let Some(&species) = SnailSpecies::ALL.get(species as usize) {
            self.populate_snail_multimesh(&mut mm, species);
        }
    }

    /// How the bodies of a species lie on the ground, for `snail_body.gdshader`: a row per
    /// instance of its multimesh.
    #[func]
    fn snail_drape_texture(&self, species: i32) -> Option<Gd<godot::classes::ImageTexture>> {
        let species = SnailSpecies::ALL.get(species as usize)?;
        self.snail_drapes.texture(*species)
    }

    /// Half the length of the foot of a species (m).
    #[func]
    fn snail_half_length(species: i32) -> f32 {
        0.5 * procvis::snail_model(species).foot_length
    }

    /// How many snails of each species live in the tank now, in the order of `SnailSpecies::ALL`.
    #[func]
    fn snail_counts(&self) -> PackedInt32Array {
        let count = |s| {
            let view = self.sim.view.as_ref();
            view.map_or(0, |w| w.ecology.snail_count(s) as i32)
        };
        SnailSpecies::ALL.into_iter().map(count).collect()
    }

    /// Where the snails' nori is and how much of it is left (g): `(x, y, z, g)`.
    #[func]
    fn nori_sheet(&self) -> Vector4 {
        let left = |w: &ReefWorld| {
            let i = w.ecology.nori_patch(&w.baked)?;
            let p = &w.baked.patches;
            let g = w.ecology.life.nori_g;
            Some(Vector4::new(p.pos_x[i], p.pos_y[i], p.pos_z[i], g))
        };
        self.sim.view.as_ref().and_then(left).unwrap_or_default()
    }

    /// The sheet of nori as it lies on the rock where `nori_sheet` says.
    #[func]
    fn build_nori_mesh(&self) -> Gd<ArrayMesh> {
        let at = self.nori_sheet();
        match &self.sim.view {
            Some(w) => {
                let field = &w.baked.field;
                procvis::nori_mesh(|p| field.eval_rock_sdf(p), [at.x, at.y, at.z])
            }
            None => ArrayMesh::new_gd(),
        }
    }

    /// Where the egg masses that can be seen now are: one patch index each.
    #[func]
    fn egg_masses(&self) -> PackedInt32Array {
        let Some(w) = &self.sim.view else {
            return PackedInt32Array::new();
        };
        let broods = w.ecology.life.broods.iter();
        let seen = broods.filter(|b| b.eggs_visible());
        seen.map(|b| b.patch as i32).collect()
    }

    /// All of `egg_masses` as one mesh.
    #[func]
    fn build_egg_mesh(&self) -> Gd<ArrayMesh> {
        let Some(w) = &self.sim.view else {
            return ArrayMesh::new_gd();
        };
        let (field, p) = (&w.baked.field, &w.baked.patches);
        let broods = w.ecology.life.broods.iter();
        let at: Vec<_> = broods
            .filter(|b| b.eggs_visible())
            .map(|b| {
                let i = b.patch;
                let pos = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                let normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
                let on_rock = PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock;
                let site = procvis::EggSite {
                    pos,
                    normal,
                    on_rock,
                    seed: i as u32,
                };
                (b.species, site)
            })
            .collect();
        let of = |kind: SnailSpecies| -> Vec<_> {
            let mine = at.iter().filter(|(s, _)| *s == kind);
            mine.map(|(_, site)| *site).collect()
        };
        let rock = |p| field.eval_rock_sdf(p);
        let mut eggs = procvis::egg_strings(rock, &of(SnailSpecies::Cerith));
        procvis::push_capsules(&mut eggs, rock, &of(SnailSpecies::Columbella));
        procvis::array_mesh(&eggs)
    }

    /// The pieces of food on the sand: patch index and size of each, to tell when they change.
    #[func]
    fn morsels(&self) -> PackedInt32Array {
        let Some(w) = &self.sim.view else {
            return PackedInt32Array::new();
        };
        let pieces = w.ecology.life.morsels.iter();
        pieces
            .flat_map(|m| [m.patch as i32, (40.0 * m.grams.cbrt()) as i32])
            .collect()
    }

    /// All of `morsels` as one mesh.
    #[func]
    fn build_morsel_mesh(&self) -> Gd<ArrayMesh> {
        let Some(w) = &self.sim.view else {
            return ArrayMesh::new_gd();
        };
        let p = &w.baked.patches;
        let pieces = w.ecology.life.morsels.iter();
        let at: Vec<_> = pieces
            .map(|m| {
                let i = m.patch;
                ([p.pos_x[i], p.pos_y[i], p.pos_z[i]], m.grams, i as u32)
            })
            .collect();
        procvis::array_mesh(&procvis::morsels(&at))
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
            let depth = world.sand.height_at(p.x, p.z) - p.y;
            if depth > 0.0015 {
                // Buried grain against the glass: no film. Tell the shader instead which way the
                // glass faces and how deep the grain is (negative alpha), for contact shading.
                // In a corner a grain faces two panes and takes light from both: each axis
                // carries its pane's outward normal scaled by how near that pane is compared
                // with the nearest one, so shading runs on continuously round the corner.
                let tank = world.config.dimensions;
                let (dx0, dx1) = (p.x, tank.length_x - p.x);
                let (dz0, dz1) = (p.z, tank.depth_z - p.z);
                let (dxm, sx) = if dx0 < dx1 { (dx0, -1.0) } else { (dx1, 1.0) };
                let (dzm, sz) = if dz0 < dz1 { (dz0, -1.0) } else { (dz1, 1.0) };
                let near = dxm.min(dzm);
                let weight = |d: f32| {
                    let t = ((d - near) / 0.006).clamp(0.0, 1.0);
                    1.0 - t * t * (3.0 - 2.0 * t)
                };
                pebble_mm.set_instance_custom_data(
                    i,
                    Color::from_rgba(sx * weight(dxm), 0.0, sz * weight(dzm), -(depth + 0.001)),
                );
                continue;
            }
            // Grains just turned over by snails, slumps or the flow have no film yet
            let clean = 1.0 - world.sand.fresh_at(p.x, p.z);
            pebble_mm.set_instance_custom_data(
                i,
                Color::from_rgba(e[0] * clean, e[1] * clean, e[2] * clean, e[3] * clean),
            );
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
            urchins: Vec::new(),
            shrimps: Vec::new(),
            fishes: Vec::new(),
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
    /// `"built"`, `"loaded"`, `"flow"`, `"advanced"`, `"days"`, `"saved"`, `"visual"` (the fine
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
            JobKind::Advanced => "advanced",
            JobKind::AdvancedDays => "days",
            JobKind::Saved => "saved",
        };
        if matches!(ev.kind, JobKind::Built | JobKind::Loaded) {
            self.seed_flow_particles();
            self.start_visual_rock();
        }
        GString::from(name)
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
            Some(world) => Vector2::new((world.sim_time_s / 86_400.0) as f32, world.hour_of_day()),
            None => Vector2::ZERO,
        }
    }

    /// Settings of the current tank (for syncing UI controls after loading a checkpoint):
    /// `feed_g_per_day`, `nori_g_per_day`, `snails` (living ones per species), `urchins`, `cucumbers`, `shrimps` and `fishes` (per species), `corals`, `mat_corals` (fragments per species), `zoanthus_mixed`, `flow_lph`, `preset`, `seed`, `clean_back_glass`,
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
        d.set("snails", &self.snail_counts());
        d.set("flow_lph", cfg.total_flow_lph());
        let preset = match cfg.aquascape.preset {
            AquascapePreset::TwinIslandCanyon => 1,
            AquascapePreset::ReefSlopeLedge => 2,
            _ => 0,
        };
        d.set("preset", preset as i64);
        d.set("seed", cfg.aquascape.seed as i64);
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
        d.set("sargassum", !world.macroalga.plants.is_empty());
        d.set("urchins", world.config.cleanup_crew.urchin_count as i64);
        let colonies: PackedInt32Array = StonySpecies::ALL
            .iter()
            .map(|s| world.corals.count(*s) as i32)
            .collect();
        d.set("corals", &colonies);
        let fragments: PackedInt32Array = MatSpecies::ALL
            .iter()
            .map(|s| world.mat_corals.founders(*s) as i32)
            .collect();
        d.set("mat_corals", &fragments);
        d.set("zoanthus_mixed", world.config.mat_corals.zoanthus_mixed);
        let shrimps: PackedInt32Array = ShrimpSpecies::ALL
            .iter()
            .map(|s| world.shrimps.count(*s) as i32)
            .collect();
        d.set("shrimps", &shrimps);
        let fishes: PackedInt32Array = FishSpecies::ALL
            .iter()
            .map(|s| world.fishes.count(*s) as i32)
            .collect();
        d.set("fishes", &fishes);
        d.set("cucumbers", world.config.cleanup_crew.cucumber_count as i64);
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

    /// Inputs for the viewer's live (time-resolved) GPU LBM: the same lattice and pump forcing as
    /// the simulation, `refine` times finer. Empty when no tank is loaded. Keys: `nx ny nz dx`
    /// `origin` (Vector3), `dt`, `u_scale`, `tau0`, `cs`, `cells` (u32 per cell: kind | pump << 8 |
    /// drag * 255 << 16), `actuators` (vec4 f32 per cell), `init_velocity` (vec4 f32 per cell,
    /// lattice units), `water_surface_y`, `pumps` (Array of Dictionary with the pulse schedule).
    #[func]
    fn live_flow_setup(&self, refine: i32) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let s = reef_core::live_flow_setup(
            &world.baked,
            &world.config.pumps,
            &world.flow,
            FlowSolveOptions::default().smagorinsky_cs,
            refine.max(1) as u32,
        );
        let n = s.dims.len();
        let mut cells: Vec<u8> = Vec::with_capacity(n * 4);
        for i in 0..n {
            let drag = (s.brinkman_drag[i].clamp(0.0, 1.0) * 255.0).round() as u32;
            let word = s.cell_kind[i] as u32 | (s.actuator_pump[i] as u32) << 8 | drag << 16;
            cells.extend_from_slice(&word.to_le_bytes());
        }
        let mut act: Vec<u8> = Vec::with_capacity(n * 16);
        let mut init: Vec<u8> = Vec::with_capacity(n * 16);
        for i in 0..n {
            for v in s.actuator[i] {
                act.extend_from_slice(&v.to_le_bytes());
            }
            let u = s.init_velocity[i];
            for v in [u[0], u[1], u[2], 1.0] {
                init.extend_from_slice(&v.to_le_bytes());
            }
        }
        d.set("nx", s.dims.nx as i64);
        d.set("ny", s.dims.ny as i64);
        d.set("nz", s.dims.nz as i64);
        d.set("dx", s.dims.dx);
        d.set(
            "origin",
            Vector3::new(s.dims.origin[0], s.dims.origin[1], s.dims.origin[2]),
        );
        d.set("dt", s.dt_s);
        d.set("u_scale", s.u_scale);
        d.set("tau0", s.tau0);
        d.set("cs", s.smagorinsky_cs);
        d.set("cells", &PackedByteArray::from(cells.as_slice()));
        d.set("actuators", &PackedByteArray::from(act.as_slice()));
        d.set("init_velocity", &PackedByteArray::from(init.as_slice()));
        d.set("water_surface_y", world.config.dimensions.water_surface_y);
        d.set("tank_x", world.config.dimensions.length_x);
        d.set("tank_z", world.config.dimensions.depth_z);
        let mut pumps = VarArray::new();
        for p in &world.config.pumps {
            let mut pd = VarDictionary::new();
            let (lo, hi, period, phase) = match p.schedule {
                reef_core::config::PumpSchedule::Steady => (1.0, 1.0, 1.0, 0.0),
                reef_core::config::PumpSchedule::Pulse {
                    min_frac,
                    max_frac,
                    period_s,
                    phase_s,
                } => (min_frac, max_frac, period_s, phase_s),
            };
            pd.set("min_frac", lo);
            pd.set("max_frac", hi);
            pd.set("period_s", period);
            pd.set("phase_s", phase);
            pumps.push(&pd.to_variant());
        }
        d.set("pumps", &pumps);
        d.set("wave", &wave_dict(world.wave()));
        d
    }

    /// Put a young *Sargassum* on the rock, or take the plant out with all it has stored.
    #[func]
    fn set_sargassum(&mut self, present: bool) -> GString {
        if self.sim.view.is_none() {
            return GString::from("No tank initialized");
        }
        self.sim.tweak(Tweak::Sargassum(present));
        self.get_telemetry()
    }

    /// Changes when the *Sargassum* has grown enough to be drawn again; 0 = no plant.
    #[func]
    fn sargassum_revision(&self) -> i64 {
        self.sim.view.as_ref().map_or(0, plantvis::revision)
    }

    /// All *Sargassum* plants as they stand: `mesh` (still-water pose, see `reef_procgen::sargassum`),
    /// `rest` and `mechanics` (f32 arrays, see `plantvis`), `branches`, `nodes`. Empty = no plant.
    #[func]
    fn build_sargassum(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let plants = &world.macroalga.plants[..];
        if plants.is_empty() {
            return d;
        }
        d.set("mesh", &plantvis::mesh(plants));
        d.set(
            "rest",
            &PackedFloat32Array::from(plantvis::rest_nodes(plants).as_slice()),
        );
        d.set(
            "mechanics",
            &PackedFloat32Array::from(plantvis::mechanics(plants).as_slice()),
        );
        d.set("branches", plantvis::ROWS as i64);
        d.set("nodes", reef_procgen::sargassum::BRANCH_NODES as i64);
        d
    }

    /// Distance to the rock on a 1 cm grid from the tank's corner: `values` (f32), `size`.
    #[func]
    fn rock_distance_grid(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(world) = self.sim.view.as_ref() {
            let (v, n) = plantvis::rock_distance(world);
            d.set("values", &PackedFloat32Array::from(v.as_slice()));
            d.set("size", Vector3i::new(n[0], n[1], n[2]));
        }
        d
    }

    /// Fit, change or remove the wave box: a standing wave of `amplitude_mm` at the end walls
    /// (at resonance), `mode` 1 (single) or 2 (double), along the tank's length or (`along_z`)
    /// front to back, driven at its resonant period. `amplitude_mm <= 0` removes it. Returns the
    /// wave's parameters for the live water (see `live_flow_setup`'s `wave`).
    #[func]
    fn set_wavebox(&mut self, amplitude_mm: f32, mode: i32, along_z: bool) -> VarDictionary {
        let cfg = (amplitude_mm > 0.0).then(|| reef_core::WaveBoxConfig {
            amplitude_m: amplitude_mm * 1e-3,
            mode: mode.clamp(1, 4) as u32,
            along_z,
            period_s: None,
        });
        self.sim.tweak(Tweak::WaveBox(cfg));
        wave_dict(self.sim.view.as_ref().and_then(|w| w.wave()))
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

                    let ys = world.sand.height_at(
                        p[0].clamp(0.0, tank.length_x),
                        p[2].clamp(0.0, tank.depth_z),
                    );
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
    fn build_surface_mesh(
        &self,
        overlay_mode: i32,
        show_back_glass: bool,
        data_cutaway: bool,
    ) -> Gd<ArrayMesh> {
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

        // On the back glass the shader cuts the trails out, so there the rest carries the cover
        let trail = urchinvis::TrailMask::new(world);
        let undo = |i: usize| match (&trail, PatchMaterial::from_u8(patches.material[i])) {
            (Some(t), PatchMaterial::GlassBack) => {
                1.0 / (1.0 - t.share(patches.pos_x[i], patches.pos_y[i])).max(0.15)
            }
            _ => 1.0,
        };

        for p_idx in 0..n_p {
            let k = undo(p_idx);
            patch_cca[p_idx] = (world.cca.total_cover[p_idx] * k).clamp(0.0, 1.0);
            patch_par_n[p_idx] = (world.light.peak_patch_par[p_idx] / 210.0).clamp(0.0, 1.5);
            patch_health[p_idx] = world.cca.health[p_idx].clamp(0.0, 1.0);
            patch_eco[p_idx] = [
                (diat_s[p_idx] * k).clamp(0.0, 1.0),
                (turf_s[p_idx] * k).clamp(0.0, 1.0),
                (cyano_s[p_idx] * k).clamp(0.0, 1.0),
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

        // The fine visual rock reads per-vertex values in every mode, so accumulate always
        let visual = self.visual_rock.clone();
        if smooth_mode || visual.is_some() {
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
        // Cavity occlusion of the fine visual rock (CUSTOM1.r); 1 for everything else
        let mut custom1 = PackedByteArray::new();

        for (p_idx, q) in sm.quad_indices.iter().enumerate() {
            let mat = PatchMaterial::from_u8(patches.material[p_idx]);
            match mat {
                PatchMaterial::GlassFront
                | PatchMaterial::GlassLeft
                | PatchMaterial::GlassRight => {
                    continue;
                }
                PatchMaterial::GlassBack if !show_back_glass => continue,
                // Drawn from the live sand heightfield below
                PatchMaterial::SandTop => continue,
                // Drawn from the fine visual rock below once it is ready
                PatchMaterial::LiveRock if visual.is_some() => continue,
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
                custom1.extend_array(&PackedByteArray::from(&[255u8, 255, 255, 255][..]));
            }
        }

        if let Some(vr) = visual.as_ref() {
            // Fine eroded rock: material code 0.6 tells the shader the geometry already carries
            // the relief (no vertex displacement).
            let mat_code = 0.6 / 5.0;
            for t in 0..vr.mesh.indices.len() / 3 {
                // Godot front faces are clockwise
                for &vi in &[
                    vr.mesh.indices[3 * t],
                    vr.mesh.indices[3 * t + 2],
                    vr.mesh.indices[3 * t + 1],
                ] {
                    let vi = vi as usize;
                    let p = vr.mesh.positions[vi];
                    let n = vr.mesh.normals[vi];
                    let u = vr.coarse_vertex[vi] as usize;
                    verts.push(Vector3::new(p[0], p[1], p[2]));
                    norms.push(Vector3::new(n[0], n[1], n[2]));
                    let c = v_col[u];
                    colors.push(Color::from_rgb(c[0], c[1], c[2]));
                    uvs.push(Vector2::new(mat_code, v_cca[u]));
                    uv2s.push(Vector2::new(v_par[u], v_hlth[u]));
                    for c in v_eco[u] {
                        custom0.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
                    }
                    let ao = (vr.mesh.colors[vi][0].clamp(0.0, 1.0) * 255.0).round() as u8;
                    for b in [ao, 0, 0, 255] {
                        custom1.push(b);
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
        arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
        arrays.set(ArrayType::CUSTOM0.ord() as usize, &custom0.to_variant());
        arrays.set(ArrayType::CUSTOM1.ord() as usize, &custom1.to_variant());
        let custom_flags = ArrayFormat::from_ord(
            ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord())
                | ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64)
                    << ArrayFormat::CUSTOM1_SHIFT.ord()),
        );
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
            .flags(custom_flags)
            .done();
        sandvis::add_sand_top_surface(
            &mut mesh,
            world,
            &sandvis::PatchChannels {
                col: &patch_col,
                cca: &patch_cca,
                par: &patch_par_n,
                health: &patch_health,
                eco: &patch_eco,
            },
            data_cutaway,
        );
        mesh
    }

    /// Generate a GPU-instanced `MultiMesh` of real 3D tumbled water-worn coral-rubble pebbles
    /// nestled across the open sand surface (giving real 3D silhouette relief, rock-base piling,
    /// and crisp pebble-on-pebble shadows in a single draw call). With `data_cutaway` (a data
    /// overlay on the sand) the grains against the glass are left out: they would cover it.
    #[func]
    fn build_sand_pebble_multimesh(&self, target_count: i32, data_cutaway: bool) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_colors(true);
        mm.set_use_custom_data(true);
        let Some(world) = self.sim.view.as_ref() else {
            return mm;
        };

        // Unit icosphere; the pebble shader fractures and rounds every instance differently
        let mut pebble_mesh = ArrayMesh::new_gd();
        procvis::add_proc_surface(&mut pebble_mesh, &reef_procgen::proc_mesh::icosphere(2));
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

                // Pebbles reach the glass, as real grains do, so no bare strip of sand shows
                // between the last row and the cutaway (which is drawn 1 mm inside the glass)
                let max_r = sx.max(sz) + 0.0012;
                let x =
                    (0.007 + (ix as f32 + 0.5 + jx) * step_x).clamp(max_r, tank.length_x - max_r);
                let z =
                    (0.007 + (iz as f32 + 0.5 + jz) * step_z).clamp(max_r, tank.depth_z - max_r);
                let ys = world.sand.height_at(x, z);

                // Skip points buried inside solid live rock, while letting pebbles pile naturally around rock base!
                let rock_d = field.eval_rock_sdf([x, field.sand_height(x, z) + 0.003, z]);
                if rock_d < -0.0015 {
                    continue;
                }

                // Nestle naturally into the POM pebble bed underneath + gently mound near live rock base
                let rock_bank = if rock_d < 0.028 {
                    (1.0 - rock_d / 0.028).clamp(0.0, 1.0) * 0.0032
                } else {
                    0.0
                };
                // Same pebble relief right up to the glass, where the cutaway carries the same grains on
                let border_scale = 1.0;
                let y = ys
                    + sy * 0.34 * border_scale
                    + (next_rand(&mut rng) - 0.35) * 0.0015 * border_scale
                    + rock_bank;

                let yaw = next_rand(&mut rng) * std::f32::consts::TAU;
                // Sand surface slope: pebbles lie on it
                let sn = world.sand.normal_at(x, z);
                let pitch = (next_rand(&mut rng) - 0.5) * 0.62;
                let roll = (next_rand(&mut rng) - 0.5) * 0.62;

                let tilt = Basis::from_euler(
                    EulerOrder::YXZ,
                    Vector3::new(sn[2].atan2(sn[1]), 0.0, -sn[0].atan2(sn[1])),
                );
                let rot = tilt * Basis::from_euler(EulerOrder::YXZ, Vector3::new(pitch, yaw, roll));
                let scaled = rot * Basis::from_scale(Vector3::new(sx, sy * border_scale, sz));

                // Aragonite reef sand: mostly cream-white coral grains, some greyer or
                // yellowed ones, a few coralline-pink fragments and bits of brown shell.
                // Alpha tags the fragment kind for the shader (0 coral, 0.5 coralline, 1 shell).
                let c_pick = next_rand(&mut rng);
                let tone = 0.86 + next_rand(&mut rng) * 0.22;
                let col = if c_pick > 0.975 {
                    Color::from_rgba(0.40 * tone, 0.28 * tone, 0.19 * tone, 1.0)
                } else if c_pick > 0.955 {
                    Color::from_rgba(0.52 * tone, 0.36 * tone, 0.38 * tone, 0.5)
                } else if c_pick > 0.80 {
                    Color::from_rgba(0.54 * tone, 0.51 * tone, 0.43 * tone, 0.0)
                } else if c_pick > 0.68 {
                    Color::from_rgba(0.58 * tone, 0.53 * tone, 0.42 * tone, 0.0)
                } else {
                    Color::from_rgba(0.66 * tone, 0.62 * tone, 0.52 * tone, 0.0)
                };
                // Where fines fill the pores, fewer coarse grains show at the surface (decided
                // after every draw so the other pebbles keep their places as the sand changes)
                let fines_cover = ((world.sand.fines_at(x, z) - 0.06) / 0.30).clamp(0.0, 0.85);
                if next_rand(&mut rng) < fines_cover {
                    continue;
                }
                transforms.push(Transform3D::new(scaled, Vector3::new(x, y, z)));
                colors.push(col);
            }
        }

        // Real grains packed against the glass from the plenum to the surface, so the sand seen
        // through the glass is lit like the sand top instead of being a painted backdrop
        if !data_cutaway {
            glass_pebbles(world, &mut rng, &mut transforms, &mut colors);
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

        let mut verts = PackedVector3Array::new();
        let mut norms = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let mut uvs = PackedVector2Array::new();
        let mut uv2s = PackedVector2Array::new();

        let cell_color = |ix: usize, k: usize, iz: usize| -> Color {
            let v = sand_view_value(world, bed_mode, idx_sand(ix, k, iz, nx, nz));
            sand_view_color(v, bed_mode, k, n_layers)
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

        // The sand behind the glass, slice by slice from the live wall record (drawn first so
        // `UV2` lines up with its vertices; everything after gets zeros)
        let chem_at = |x: f32, y: f32, z: f32| -> Color {
            let ix = ((x / dx) as usize).min(nx - 1);
            let iz = ((z / dx) as usize).min(nz - 1);
            let ys = field.sand_height(x, z);
            let frac = ((y - plenum_y) / (ys - plenum_y).max(1e-3)).clamp(0.0, 0.999);
            let k = 1 + (frac * sd.n_sand_layers as f32) as usize;
            cell_color(ix, k.min(n_layers - 1), iz)
        };
        sandvis::push_wall_strata(
            world,
            bed_mode,
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            &mut uv2s,
            &chem_at,
        );

        // uv.x tag: 0.0 = coarse aragonite sand, 0.5 = plenum water void, 1.0 = hardware/screen
        for &(iz, z, nz_dir) in &[
            (nz - 1, tank.depth_z - 0.001, 1.0_f32),
            (0, 0.001, -1.0_f32),
        ] {
            for k in 0..1 {
                let uv_tag =
                    Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for ix in 0..nx {
                    let x0 = ix as f32 * dx;
                    let x1 = ((ix + 1) as f32 * dx).min(tank.length_x);
                    let (y0a, y0b) = layer_y(x0, z, k);
                    let (y1a, y1b) = layer_y(x1, z, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts,
                        &mut norms,
                        &mut colors,
                        &mut uvs,
                        [x0, y0a, z],
                        [x1, y1a, z],
                        [x1, y1b, z],
                        [x0, y0b, z],
                        [0.0, 0.0, nz_dir],
                        c,
                        uv_tag,
                    );
                }
            }
        }

        for &(ix, x, nx_dir) in &[
            (0, 0.001, -1.0_f32),
            (nx - 1, tank.length_x - 0.001, 1.0_f32),
        ] {
            for k in 0..1 {
                let uv_tag =
                    Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for iz in 0..nz {
                    let z0 = iz as f32 * dx;
                    let z1 = ((iz + 1) as f32 * dx).min(tank.depth_z);
                    let (y0a, y0b) = layer_y(x, z0, k);
                    let (y1a, y1b) = layer_y(x, z1, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts,
                        &mut norms,
                        &mut colors,
                        &mut uvs,
                        [x, y0a, z0],
                        [x, y1a, z1],
                        [x, y1b, z1],
                        [x, y0b, z0],
                        [nx_dir, 0.0, 0.0],
                        c,
                        uv_tag,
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
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [0.0, py0, tank.depth_z - 0.0004],
            [tank.length_x, py0, tank.depth_z - 0.0004],
            [tank.length_x, py1, tank.depth_z - 0.0004],
            [0.0, py1, tank.depth_z - 0.0004],
            [0.0, 0.0, 1.0],
            screen_col,
            hw_uv,
        );
        push_quad(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [tank.length_x - 0.0004, py0, 0.0],
            [tank.length_x - 0.0004, py0, tank.depth_z],
            [tank.length_x - 0.0004, py1, tank.depth_z],
            [tank.length_x - 0.0004, py1, 0.0],
            [1.0, 0.0, 0.0],
            screen_col,
            hw_uv,
        );

        // Submersible pump housing + directional nozzle + mounting bracket
        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [
                    p[0] - d[0] * 0.028,
                    p[1] - d[1] * 0.028,
                    p[2] - d[2] * 0.028,
                ],
                [
                    p[0] + d[0] * 0.015,
                    p[1] + d[1] * 0.015,
                    p[2] + d[2] * 0.015,
                ],
                pump.nozzle_radius_m.max(0.015),
                Color::from_rgb(0.11, 0.13, 0.16),
                hw_uv,
            );
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [
                    p[0] + d[0] * 0.015,
                    p[1] + d[1] * 0.015,
                    p[2] + d[2] * 0.015,
                ],
                [
                    p[0] + d[0] * 0.022,
                    p[1] + d[1] * 0.022,
                    p[2] + d[2] * 0.022,
                ],
                pump.nozzle_radius_m.max(0.013) * 0.86,
                Color::from_rgb(0.18, 0.72, 0.88),
                hw_uv,
            );
            // Magnetic mount stem to the nearer end wall
            let wall_x = if p[0] < 0.5 * tank.length_x {
                0.002
            } else {
                tank.length_x - 0.002
            };
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [wall_x, p[1], p[2]],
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
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [hp[0], (hp[1] - 0.08).max(plenum_y + 0.10), hp[2]],
            [
                hp[0],
                (hp[1] + 0.08).min(tank.water_surface_y - 0.01),
                hp[2],
            ],
            0.009,
            Color::from_rgb(0.12, 0.13, 0.15),
            hw_uv,
        );
        push_cylinder_uv(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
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
        while uv2s.len() < verts.len() {
            uv2s.push(Vector2::ZERO);
        }
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }

    /// Cut face of the sand and plenum on a vertical section plane at `pos_m` (z when `along_x`,
    /// else x), in the sand view `bed_mode`. `sign` (+1 / -1) is the side that was cut away.
    #[func]
    fn build_section_sand_mesh(
        &self,
        bed_mode: i32,
        along_x: bool,
        pos_m: f32,
        sign: f32,
    ) -> Gd<ArrayMesh> {
        let Some(world) = self.sim.view.as_ref() else {
            return ArrayMesh::new_gd();
        };
        let plane = section::SectionPlane {
            along_x,
            pos: pos_m,
            sign,
        };
        let sd = world.sand_chem.dims;
        let (nx, nz) = (sd.nx as usize, sd.nz as usize);
        let n_layers = sd.total_layers();
        let field = &world.baked.field;
        // Values are blended between sand cell centres, then coloured
        let blend = |x: f32, z: f32, layers: [(usize, f32); 2]| -> [f32; 2] {
            let axis = |v: f32, n: usize| {
                let f = (v / sd.dx_horiz - 0.5).clamp(0.0, (n - 1) as f32);
                let i = (f as usize).min(n.saturating_sub(2));
                [
                    (i, 1.0 - (f - i as f32)),
                    ((i + 1).min(n - 1), f - i as f32),
                ]
            };
            let mut v = [0.0f32; 2];
            for (iz, wz) in axis(z, nz) {
                for (ix, wx) in axis(x, nx) {
                    for (k, wk) in layers {
                        let c = sand_view_value(world, bed_mode, idx_sand(ix, k, iz, nx, nz));
                        v[0] += c[0] * wx * wz * wk;
                        v[1] += c[1] * wx * wz * wk;
                    }
                }
            }
            v
        };
        let sand_color = |x: f32, y: f32, z: f32| -> Color {
            let ys = field.sand_height(x, z);
            let frac = (y - sd.plenum_height) / (ys - sd.plenum_height).max(1e-3);
            let n = sd.n_sand_layers as usize;
            let f = (frac * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let k = (f as usize).min(n.saturating_sub(2));
            let t = f - k as f32;
            let v = blend(x, z, [(k + 1, 1.0 - t), ((k + 2).min(n_layers - 1), t)]);
            sand_view_color(v, bed_mode, k + 1, n_layers)
        };
        let plenum_color = |x: f32, z: f32| -> Color {
            sand_view_color(blend(x, z, [(0, 1.0), (0, 0.0)]), bed_mode, 0, n_layers)
        };
        section::sand_face(world, &plane, bed_mode, &sand_color, &plenum_color)
    }

    /// Cut face of the rock on the same plane. Empty until the fine visual rock is ready.
    #[func]
    fn build_section_rock_mesh(&self, along_x: bool, pos_m: f32, sign: f32) -> Gd<ArrayMesh> {
        let (Some(world), Some(rock)) = (self.sim.view.as_ref(), self.visual_rock.as_ref()) else {
            return ArrayMesh::new_gd();
        };
        let plane = section::SectionPlane {
            along_x,
            pos: pos_m,
            sign,
        };
        section::rock_face(world, &rock.mesh, &plane)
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
                    let sx =
                        p[0] + d[0] * 0.055 + (u_ax[0] * ang.cos() + v_ax[0] * ang.sin()) * ring;
                    let sy =
                        p[1] + d[1] * 0.055 + (u_ax[1] * ang.cos() + v_ax[1] * ang.sin()) * ring;
                    let sz =
                        p[2] + d[2] * 0.055 + (u_ax[2] * ang.cos() + v_ax[2] * ang.sin()) * ring;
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

    /// Re-extract the fine visual rock for the current tank on a helper thread.
    fn start_visual_rock(&mut self) {
        self.visual_rock = None;
        self.visual_rock_rx = None;
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        let baked = world.baked.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(procvis::build_visual_rock(&baked));
        });
        self.visual_rock_rx = Some(rx);
    }

    fn populate_snail_multimesh(&mut self, mm: &mut Gd<MultiMesh>, species: SnailSpecies) {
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
        let seats = self.snail_drapes.place(world, species, &matching);
        for (i, (s, [foot, right, up, fwd_orth])) in matching.iter().zip(seats).enumerate() {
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
                SnailSpecies::Stomatella => 0.0014,
                SnailSpecies::Columbella => 0.0014,
                SnailSpecies::Nassarius => 0.0030,
            };
            let lift = lift * sc.min(1.0);
            let origin = Vector3::new(
                foot[0] + up[0] * lift,
                foot[1] + up[1] * lift,
                foot[2] + up[2] * lift,
            );
            mm.set_instance_transform(i as i32, Transform3D::new(basis, origin));
            // Per-individual look: pigment variant, colour jitter, algal fouling of the shell
            let h = hash_u32(s.id.wrapping_mul(0x2c1b_3c6d) ^ 0x51ed_270b);
            let variant = (h % procvis::SHELL_VARIANTS as u32) as f32;
            let jitter = ((h >> 8) & 0xff) as f32 / 255.0;
            let fouling = ((h >> 16) & 0xff) as f32 / 255.0;
            mm.set_instance_custom_data(
                i as i32,
                Color::from_rgba(variant, jitter, fouling, s.health),
            );
        }
    }
}

/// Ends of the logarithmic H2S colour scale (mg/L). Traces and sulfidic pockets differ by
/// decades: on a linear scale nearly the whole bed looks sulfide-free.
const H2S_VIEW_RANGE_MG_L: [f32; 2] = [0.01, 10.0];

/// What the sand view `bed_mode` shows of sand cell `sidx`: the overlay's value (mg/L, pH or
/// 1e-9 m^2/s), or `(O2, H2S)` in mg/L for the natural look.
fn sand_view_value(world: &ReefWorld, bed_mode: i32, sidx: usize) -> [f32; 2] {
    let sc = &world.sand_chem;
    let o2_mg = || sc.species_slice(SP_O2)[sidx] * 32.0;
    let h2s_mg = || sc.species_slice(SP_H2S)[sidx] * 34.08;
    match bed_mode {
        1 => [o2_mg(), 0.0],
        2 => [sc.ph[sidx], 0.0],
        3 => [sc.species_slice(SP_NO3)[sidx] * 62.004, 0.0],
        4 => [h2s_mg(), 0.0],
        5 => [sc.bioturbation_diff[sidx] * 1e9, 0.0],
        _ => [o2_mg(), h2s_mg()],
    }
}

/// Colour of a [`sand_view_value`] in layer `k` (0 = plenum) of `n_layers`.
fn sand_view_color(v: [f32; 2], bed_mode: i32, k: usize, n_layers: usize) -> Color {
    match bed_mode {
        1 => colormap_viridis((v[0] / 7.0).clamp(0.0, 1.0)),
        2 => colormap_viridis(((v[0] - 7.1) / 1.2).clamp(0.0, 1.0)),
        3 => colormap_viridis((v[0] / 15.0).clamp(0.0, 1.0)),
        4 => {
            let [lo, hi] = H2S_VIEW_RANGE_MG_L;
            colormap_viridis((v[0].max(lo) / lo).ln() / (hi / lo).ln())
        }
        5 => colormap_viridis((v[0] / 5.0).clamp(0.0, 1.0)),
        _ if k == 0 => {
            let s_dark = 1.0 - ((v[1] - 0.3).max(0.0) / 1.5).clamp(0.0, 0.8);
            Color::from_rgb(0.012 * s_dark, 0.052 * s_dark, 0.105 * s_dark)
        }
        _ => {
            // Pass (ox_frac, h2s_stain, depth_frac) directly to sand_cutaway.gdshader
            // so polydisperse biogenic coral rubble renders at full procedural fidelity!
            let ox = (v[0] / 6.5).clamp(0.0, 1.0);
            let stain = ((v[1] - 0.50).max(0.0) / 2.2).clamp(0.0, 0.92);
            Color::from_rgb(ox, stain, 1.0 - (k as f32 / n_layers.max(1) as f32))
        }
    }
}

/// Pebbles against the four glass walls, from the plenum screen up to the sand surface, poured
/// and settled with `reef_procgen::grain_pack`. Same size and colour mix as the surface pebbles; grains in sulfidic sand are stained black like the
/// cutaway, which stays behind them as the fine matrix seen in the gaps.
fn glass_pebbles(
    world: &ReefWorld,
    _rng: &mut u32,
    transforms: &mut Vec<Transform3D>,
    colors: &mut Vec<Color>,
) {
    let tank = world.config.dimensions;
    let field = &world.baked.field;
    let sd = world.sand_chem.dims;
    let h2s_s = world.sand_chem.species_slice(SP_H2S);
    let (snx, snz) = (sd.nx as usize, sd.nz as usize);
    let plenum_y = sd.plenum_height;
    // Thin plate under the sand: grains start a little above it
    let y_floor = plenum_y + 0.001;
    let stain_at = |x: f32, y: f32, z: f32| -> f32 {
        let ix = ((x / sd.dx_horiz) as usize).min(snx - 1);
        let iz = ((z / sd.dx_horiz) as usize).min(snz - 1);
        let ys = field.sand_height(x, z);
        let f = ((y - plenum_y) / (ys - plenum_y).max(1e-3)).clamp(0.0, 0.999);
        let k = 1 + (f * sd.n_sand_layers as f32) as usize;
        let h2s_mg = h2s_s[idx_sand(ix, k, iz, snx, snz)] * 34.08;
        ((h2s_mg - 0.50).max(0.0) / 2.2).clamp(0.0, 0.92)
    };
    // Pour a loose lattice of grains into the band against the glass, let them settle under
    // gravity on the plenum screen, each other, the glass and the rock, then keep those below
    // the sand surface. Corners fill on their own.
    let band = crate::sandvis::CUTAWAY_INSET_M;
    const GAP: f32 = 0.0012;
    const SP: f32 = 0.0042;
    const SP_Y: f32 = 0.006;
    let (nx, nz) = ((tank.length_x / SP) as usize, (tank.depth_z / SP) as usize);
    let mut grains = Vec::new();
    let mut looks = Vec::new();
    // Its own seed, so the pour (and so the cache key) does not depend on the surface grains
    let rng = &mut 0x6a55_5e7du32;
    for iz in 0..nz {
        for ix in 0..nx {
            // Lattice counted from the nearer wall, so every glass gets the same first column
            let from_wall = |i: usize, n: usize, l: f32| {
                let k = i.min(n - 1 - i);
                let v = GAP + 0.0024 + k as f32 * SP;
                if i < n - 1 - i {
                    v
                } else {
                    l - v
                }
            };
            let (x0, z0) = (
                from_wall(ix, nx, tank.length_x),
                from_wall(iz, nz, tank.depth_z),
            );
            let wall_d = x0.min(tank.length_x - x0).min(z0).min(tank.depth_z - z0);
            if wall_d > band {
                continue;
            }
            // Poured to the baked bed, so the settled pack is the same all run long (cached)
            let ys = field.sand_height(x0, z0);
            let y_top = y_floor + (ys - y_floor) * 1.4 + 0.004;
            let ny = ((y_top - y_floor) / SP_Y) as usize;
            for jy in 0..ny {
                let base_r = 0.00125 + next_rand(rng).powf(1.55) * 0.00295;
                let rh = base_r * (1.0 + next_rand(rng) * 0.3);
                let h = base_r * (0.58 + next_rand(rng) * 0.34);
                let x = x0 + (next_rand(rng) - 0.5) * 0.0016;
                let z = z0 + (next_rand(rng) - 0.5) * 0.0016;
                let y = y_floor + (jy as f32 + 0.5 + (next_rand(rng) - 0.5) * 0.5) * SP_Y;
                grains.push(reef_procgen::grain_pack::Grain {
                    pos: [x, y, z],
                    rh,
                    h,
                });
                // elongation, yaw, tilt, colour pick, tone
                looks.push([
                    1.15 + next_rand(rng) * 0.45,
                    next_rand(rng),
                    (next_rand(rng) - 0.5) * 0.5,
                    next_rand(rng),
                    0.86 + next_rand(rng) * 0.22,
                ]);
            }
        }
    }
    // Same pour and same rock: reuse the settled pack (the viewer rebuilds this mesh often)
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    for g in &grains {
        g.pos.iter().for_each(|v| v.to_bits().hash(&mut key));
    }
    for k in 0..256 {
        let t = k as f32 / 256.0;
        let p = [
            t * tank.length_x,
            y_floor + (k % 16) as f32 * 0.008,
            (k % 7) as f32 / 6.0 * tank.depth_z,
        ];
        field.eval_rock_sdf(p).to_bits().hash(&mut key);
    }
    let key = key.finish();
    let mut cache = GLASS_SETTLED.lock().unwrap_or_else(|e| e.into_inner());
    match cache.as_ref() {
        Some((k, settled)) if *k == key && settled.len() == grains.len() => {
            grains.copy_from_slice(settled);
        }
        _ => {
            let rock = |p: [f32; 3]| field.eval_rock_sdf(p);
            let dom = reef_procgen::grain_pack::PackDomain {
                length_x: tank.length_x,
                depth_z: tank.depth_z,
                y_floor,
                band_m: band,
                glass_gap_m: GAP,
                rock_sdf: &rock,
            };
            let t0 = std::time::Instant::now();
            reef_procgen::grain_pack::settle(&mut grains, &dom, 300, 0.002);
            godot_print!(
                "Glass sand: settled {} grains in {:.1} s",
                grains.len(),
                t0.elapsed().as_secs_f32()
            );
            *cache = Some((key, grains.clone()));
        }
    }
    drop(cache);

    for (gr, lk) in grains.iter().zip(&looks) {
        let [x, y, z] = gr.pos;
        let ys = world.sand.height_at(x, z);
        // Up to the surface; the top grains may stand a little proud, as grains do
        if y - gr.h * 0.4 > ys {
            continue;
        }
        if field.eval_rock_sdf([x, y, z]) < -0.0005 {
            continue;
        }
        let e = lk[0].sqrt();
        let (a, b) = (gr.rh * e, gr.rh / e);
        // A grain lying against the glass turns its long axis along it
        let d = [x, tank.length_x - x, z, tank.depth_z - z];
        let k = (0..4).min_by(|&i, &j| d[i].total_cmp(&d[j])).unwrap_or(0);
        let yaw = if d[k] < gr.rh + GAP + 0.0015 {
            let along = if k < 2 {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            along + (lk[1] - 0.5) * 0.5
        } else {
            lk[1] * std::f32::consts::TAU
        };
        let rot = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
            * Basis::from_axis_angle(Vector3::BACK, lk[2]);
        let scaled = rot * Basis::from_scale(Vector3::new(a, gr.h, b));
        let (c_pick, tone) = (lk[3], lk[4]);
        let col = if c_pick > 0.975 {
            Color::from_rgba(0.40 * tone, 0.28 * tone, 0.19 * tone, 1.0)
        } else if c_pick > 0.955 {
            Color::from_rgba(0.52 * tone, 0.36 * tone, 0.38 * tone, 0.5)
        } else if c_pick > 0.80 {
            Color::from_rgba(0.54 * tone, 0.51 * tone, 0.43 * tone, 0.0)
        } else if c_pick > 0.68 {
            Color::from_rgba(0.58 * tone, 0.53 * tone, 0.42 * tone, 0.0)
        } else {
            Color::from_rgba(0.66 * tone, 0.62 * tone, 0.52 * tone, 0.0)
        };
        let dark = 1.0 - stain_at(x, y, z);
        transforms.push(Transform3D::new(scaled, Vector3::new(x, y, z)));
        colors.push(Color::from_rgba(
            col.r * dark,
            col.g * dark,
            col.b * dark,
            col.a,
        ));
    }
}

/// The last settled glass pack, by a hash of its pour and of the rock.
static GLASS_SETTLED: std::sync::Mutex<Option<(u64, Vec<reef_procgen::grain_pack::Grain>)>> =
    std::sync::Mutex::new(None);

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
        let ys = world.sand.height_at(x, z);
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
    let m = &wt.macroalga;
    let plant = if m.branches > 0 {
        format!(
            "\nSargassum: {} plant{}, {:.1} cm, {:.2} g dry, {} branches, {:+.1} %/day | N {:.1}% P {:.2}% of dry mass",
            m.plants,
            if m.plants == 1 { "" } else { "s" },
            m.length_cm, m.dry_g, m.branches, m.growth_pct_day, m.n_pct, m.p_pct,
        )
    } else {
        String::new()
    };
    let u = &wt.urchins;
    let urchins = if u.alive > 0 {
        format!(
            "\nCollector urchins: {}, largest {:.0} mm, condition {:.0}% | {:.2} g Sargassum eaten",
            u.alive,
            u.diameter_mm,
            u.condition * 100.0,
            u.browsed_g,
        )
    } else {
        String::new()
    };
    let mut corals = String::new();
    for (species, q) in [
        (StonySpecies::Stylophora, &wt.stylophora),
        (StonySpecies::Seriatopora, &wt.seriatopora),
        (StonySpecies::Montipora, &wt.montipora),
    ] {
        if q.alive == 0 {
            continue;
        }
        corals += &format!(
            "\n{}: {}, up to {:.1} cm high and {:.1} cm wide, {:.0} g of skeleton | {:.2} mg CaCO3/cm2/day | condition {:.0}%, symbionts {:.0}%",
            species.traits().name,
            q.alive,
            q.height_cm,
            q.width_cm,
            q.skeleton_g,
            q.calcification,
            q.condition * 100.0,
            q.symbionts * 100.0,
        );
    }
    let q = &wt.xenia;
    let xenia = if q.heads > 0 {
        format!(
            "\nXenia: {} heads, {:.0} polyps over {:.0} cm2 | {:.0} beats/min | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.polyps,
            q.cover_cm2,
            q.beats,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let q = &wt.briareum;
    let briareum = if q.heads > 0 {
        format!(
            "\nBriareum: {} pads, {:.0} polyps over {:.0} cm2 | {:.1} g of lime | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.polyps,
            q.cover_cm2,
            q.lime_g,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let q = &wt.zoanthus;
    let zoanthus = if q.heads > 0 {
        format!(
            "\nZoanthus: {} polyps over {:.0} cm2 | condition {:.0}%, symbionts {:.0}%",
            q.heads,
            q.cover_cm2,
            q.condition * 100.0,
            q.symbionts * 100.0,
        )
    } else {
        String::new()
    };
    let mut mushrooms = String::new();
    for (species, q) in MatSpecies::ALL[3..].iter().zip(&wt.mushrooms) {
        if q.heads > 0 {
            mushrooms += &format!(
                "\n{}: {} mushrooms, {:.0} cm2 of discs | condition {:.0}%, symbionts {:.0}%",
                species.traits().name,
                q.heads,
                q.polyps,
                q.condition * 100.0,
                q.symbionts * 100.0,
            );
        }
    }
    let snails: String = SnailSpecies::ALL
        .into_iter()
        .zip([
            e.trochus_alive,
            e.cerith_alive,
            e.stomatella_alive,
            e.columbella_alive,
            e.nassarius_alive,
        ])
        .filter(|(s, n)| *n > 0 || e.snails_died[*s as usize] > 0)
        .map(|(s, n)| {
            let k = s as usize;
            let fed = match e.snail_condition[k] {
                _ if n == 0 => "none left",
                c if c < 0.7 => "starving",
                c if c < 0.9 => "hungry",
                _ => "well fed",
            };
            let (born, died) = (e.snails_born[k], e.snails_died[k]);
            format!(
                "\n  {}: {n}, {fed} | born {born}, died {died}",
                s.traits().name
            )
        })
        .collect();
    let q = &wt.cucumbers;
    let cucumbers = if q.alive > 0 {
        format!(
            "\nSea cucumbers: {}, largest {:.1} cm, {:.0} g ({:.0}% of its best) | {:.2} kg of sand eaten",
            q.alive,
            q.length_cm,
            q.fresh_g,
            q.condition * 100.0,
            q.sand_kg,
        )
    } else {
        String::new()
    };
    let shrimps: String = wt
        .shrimps
        .iter()
        .zip(ShrimpSpecies::ALL)
        .filter(|(q, _)| q.alive + (q.starved + q.killed) as usize > 0)
        .map(|(q, s)| {
            format!(
                "\n{}: {}, largest {:.0} mm, condition {:.0}% | {} with eggs, {} snails eaten, {} dead",
                s.traits().name,
                q.alive,
                q.length_mm,
                q.condition * 100.0,
                q.with_eggs,
                q.snails_eaten,
                q.starved + q.killed,
            )
        })
        .collect();
    let fishes: String = wt
        .fishes
        .iter()
        .zip(FishSpecies::ALL)
        .filter(|(q, _)| q.alive + q.starved as usize > 0)
        .map(|(q, s)| {
            format!(
                "\n{}: {}, largest {:.0} mm, {:.1} g, condition {:.0}% | {:.2} g eaten, cleaned {} times, {} starved",
                s.traits().name,
                q.alive,
                q.length_mm,
                q.fresh_g,
                q.condition * 100.0,
                q.eaten_g,
                q.cleanings,
                q.starved,
            )
        })
        .collect();
    let s = format!(
        "Day {:.1} (Clock {:05.2}h) | T: {:.2} C | O2: {:.2} mg/L | pH: {:.2} | Alk: {:.2} dKH | Ca: {:.0} mg/L\nTAN: {:.3} | NO2: {:.3} | NO3: {:.2} | PO4: {:.3} | Si: {:.1} uM\nPlenum O2: {:.2} mg/L | Plenum pH: {:.2} | Sand H2S: {:.3} | Bioturb: {:.2}e-9\nCCA Rock: {:.1}% (Pink {:.1}% | Purple {:.1}% | Burg {:.1}%) | Back Glass: {:.1}%\nFeed: {:.2} g/d | Det: {:.2} g/m2 | Diat: {:.1}% Turf: {:.1}% Cyano: {:.1}% | Pods: {:.2} | Snails: {}{}{}{}{}{}{}{}{}{}{}",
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
        snails,
        plant,
        urchins,
        cucumbers,
        shrimps,
        fishes,
        corals,
        xenia,
        briareum,
        zoanthus,
        mushrooms,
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
        let p00 = [
            a[0] + n0[0] * radius,
            a[1] + n0[1] * radius,
            a[2] + n0[2] * radius,
        ];
        let p10 = [
            a[0] + n1[0] * radius,
            a[1] + n1[1] * radius,
            a[2] + n1[2] * radius,
        ];
        let p11 = [
            b[0] + n1[0] * radius,
            b[1] + n1[1] * radius,
            b[2] + n1[2] * radius,
        ];
        let p01 = [
            b[0] + n0[0] * radius,
            b[1] + n0[1] * radius,
            b[2] + n0[2] * radius,
        ];
        for (p, n) in [
            (p00, n0),
            (p10, n1),
            (p11, n1),
            (p00, n0),
            (p11, n1),
            (p01, n0),
        ] {
            verts.push(Vector3::new(p[0], p[1], p[2]));
            norms.push(Vector3::new(n[0], n[1], n[2]));
            colors.push(col);
            uvs.push(uv_tag);
        }
    }
}

fn format_summary(world: &ReefWorld) -> String {
    let flow_lph = world.config.total_flow_lph();
    format!(
        "Preset: {:?} | Seed: {} | Pumps: {:.0} L/h\nOpen Sand: {:.1}% | Patches: {} | Rock PAR: {:.1} | Sand PAR: {:.1}\nFlow Mean: {:.3} m/s | Max: {:.3} m/s | Bed dP: {:.3} Pa | Darcy: {:.1e} m/s",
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

pub(crate) fn colormap_viridis(t: f32) -> Color {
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

/// A standing wave as a Dictionary for the viewer (`amplitude_m`, `k`, `omega`, `along_z`,
/// `depth_m`, `period_s`); empty when there is none.
fn wave_dict(wave: Option<reef_core::StandingWave>) -> VarDictionary {
    let mut d = VarDictionary::new();
    if let Some(w) = wave {
        d.set("amplitude_m", w.amplitude_m);
        d.set("k", w.k);
        d.set("omega", w.omega);
        d.set("along_z", w.along_z);
        d.set("depth_m", w.depth_m);
        d.set("period_s", w.period_s());
    }
    d
}
