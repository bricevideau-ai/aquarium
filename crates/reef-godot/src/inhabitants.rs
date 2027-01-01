//! Bridge for the animals and corals: how many there are, and what the viewer draws them from.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;

use reef_core::mat_coral::MatSpecies;
use reef_core::stock::{self, STOCK};
use reef_core::worker::Tweak;
use reef_core::ReefWorld;

use crate::{
    coralvis, crabvis, cucumbervis, fishvis, matvis, plantvis, seaweedvis, settledvis, shrimpvis,
    urchinvis, ReefController,
};
#[godot_api(secondary)]
impl ReefController {
    /// What can live in the tank, in the order that `set_stock` and `stock_counts` go by
    /// (`reef_core::stock::STOCK`): a dictionary each with `group`, `arg` (option on the command
    /// line), `label`, `tip`, `note` and `most`.
    #[func]
    fn stock_list() -> VarArray {
        let entry = |e: &stock::Entry| {
            let mut d = VarDictionary::new();
            d.set("group", e.kind.group());
            d.set("arg", &GString::from(&format!("--{}", e.arg)));
            d.set("label", e.label);
            d.set("tip", e.tip);
            d.set("note", e.note);
            d.set("most", e.most as i64);
            d.to_variant()
        };
        STOCK.iter().map(entry).collect()
    }

    /// Put some of entry `k` of `stock_list` in, or take some out, until there are `count`.
    #[func]
    fn set_stock(&mut self, k: i64, count: i32) -> GString {
        if self.sim.view.is_none() {
            return "No tank initialized".into();
        }
        if let Some(e) = STOCK.get(k as usize) {
            let n = (count.max(0) as usize).min(e.most);
            self.sim.tweak(Tweak::Stock(e.kind, n));
        }
        self.get_telemetry()
    }

    /// How many there are of each entry of `stock_list` (see `reef_core::stock::Kind::count`).
    #[func]
    pub(crate) fn stock_counts(&self) -> PackedInt32Array {
        let view = self.sim.view.as_ref();
        let count = |e: &stock::Entry| view.map_or(0, |w| e.kind.count(w) as i32);
        STOCK.iter().map(count).collect()
    }

    /// Whether pieces of *Zoanthus* put in from now on are a mix of colour forms.
    #[func]
    fn set_zoanthus_mixed(&mut self, on: bool) {
        if self.sim.view.is_some() {
            self.sim.tweak(Tweak::ZoanthusMixed(on));
        }
    }

    /// How wide (cm) leather corals are that are put in from now on.
    #[func]
    fn set_leather_cm(&mut self, cm: f32) {
        if self.sim.view.is_some() {
            self.sim.tweak(Tweak::LeatherCm(cm));
        }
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

    /// Body of a long-spined urchin, and where they stand after `delta` more seconds: see `Pincushions::poses`.
    #[func]
    fn build_diadema_mesh() -> Gd<ArrayMesh> {
        urchinvis::diadema_mesh()
    }

    #[func]
    fn diadema_poses(&mut self, delta: f32) -> VarArray {
        self.pincushions.poses(self.sim.view.as_ref(), delta)
    }

    /// What the urchins scraped off the back glass, 2 mm per pixel from its lower left corner:
    /// 1 = bare, fading as it is overgrown again. `null` if there is nothing to show.
    #[func]
    fn grazing_trail_image(&self) -> Option<Gd<godot::classes::Image>> {
        urchinvis::trail_image(self.sim.view.as_ref()?)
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

    /// Body of an anemone, clam or feather duster (0..2), coarse and fine (see `settledvis::meshes`).
    #[func]
    fn build_settled_meshes(species: i64) -> VarArray {
        settledvis::meshes(species)
    }

    /// Where they stand and how far they want to be out in `light` relative to midday (see
    /// `settledvis::poses`).
    #[func]
    fn settled_poses(&self, light: f32) -> VarArray {
        settledvis::poses(self.sim.view.as_ref(), light)
    }

    /// Body of a seaweed (0..6), one of several variants and sizes (see `seaweedvis::mesh`).
    #[func]
    fn build_seaweed_mesh(species: i64, variant: i64, stage: i64) -> Gd<ArrayMesh> {
        seaweedvis::mesh(species, variant, stage)
    }

    /// Height and width of a full-grown one (m).
    #[func]
    fn seaweed_full_m(species: i64) -> Vector2 {
        seaweedvis::full_m(species)
    }

    /// Changes when the seaweeds other than the *Sargassum* have grown or spread enough to be drawn again.
    #[func]
    fn seaweed_revision(&self) -> i64 {
        self.sim.view.as_ref().map_or(0, seaweedvis::revision)
    }

    /// Where they stand, sorted by their bodies (see `seaweedvis::sets`).
    #[func]
    fn seaweed_sets(&self) -> VarArray {
        seaweedvis::sets(self.sim.view.as_ref())
    }

    /// The runners that join the tufts of a species.
    #[func]
    fn build_seaweed_runners(&self, species: i64) -> Gd<ArrayMesh> {
        seaweedvis::runners(self.sim.view.as_ref(), species)
    }

    /// Body of a shrimp of this species in one piece, moved by the bones from `shrimp_poses`.
    #[func]
    fn build_shrimp_mesh(species: i64) -> Gd<ArrayMesh> {
        shrimpvis::mesh(species)
    }

    /// Move the shrimps on by `delta` seconds: see `Troupe::poses`.
    #[func]
    fn shrimp_poses(&mut self, delta: f32) -> VarArray {
        self.troupe
            .poses(self.sim.view.as_ref(), &self.loose_sand, delta)
    }

    /// Bodies of an emerald crab, a brittle star (`kind` 0) or serpent star (1) and a sand star, moved by the bones from
    /// `crab_poses`, `star_poses` and `sand_star_poses`.
    #[func]
    fn build_crab_mesh() -> Gd<ArrayMesh> {
        crabvis::crab_mesh()
    }

    #[func]
    fn build_star_mesh(kind: i64) -> Gd<ArrayMesh> {
        crabvis::star_mesh(kind)
    }

    #[func]
    fn build_sand_star_mesh() -> Gd<ArrayMesh> {
        crabvis::sand_star_mesh()
    }

    /// Move the crabs, the brittle stars or the sand stars on by `delta` seconds: see `Crawlers::crab_poses`.
    #[func]
    fn crab_poses(&mut self, delta: f32) -> VarArray {
        self.crawlers
            .crab_poses(self.sim.view.as_ref(), &self.loose_sand, delta)
    }

    #[func]
    fn star_poses(&mut self, delta: f32) -> VarArray {
        self.crawlers
            .star_poses(self.sim.view.as_ref(), &self.loose_sand, delta)
    }

    #[func]
    fn sand_star_poses(&mut self, delta: f32) -> VarArray {
        self.crawlers.sand_star_poses(self.sim.view.as_ref(), delta)
    }

    /// Let the grains `pebbles` (from `build_sand_pebble_multimesh`) make way for the animals that dig, as they stand after
    /// `sand_star_poses`. Returns where the even ground must make room for grains: middle (x, z), radius and depth (m).
    #[func]
    fn move_loose_sand(&mut self, pebbles: Gd<MultiMesh>) -> PackedVector4Array {
        let Some(world) = self.sim.view.as_ref() else {
            return PackedVector4Array::new();
        };
        let bed = crate::loose_sand::TankBed(world);
        let mut pebbles = pebbles;
        let on_card = self.loose_sand.card().is_some();
        let mut diggers = std::mem::take(&mut self.crawlers.diggers);
        diggers.extend(self.snail_drapes.diggers.iter().cloned());
        diggers.extend(self.school.diggers.iter().cloned());
        if on_card {
            diggers.extend(self.crawlers.treads.iter().cloned());
            diggers.extend(cucumbervis::treads(world));
            diggers.extend(self.snail_drapes.treads().cloned());
        }
        for t in self.school.throws.drain(..) {
            self.loose_sand.throw(&t, &bed, &mut pebbles);
        }
        self.loose_sand
            .carry(&self.troupe.loads, &bed, &mut pebbles);
        crate::loose_sand::rooms(&self.loose_sand.follow(diggers, &bed, &mut pebbles))
    }

    /// Let the graphics card move the grains, and for more animals than the physics engine could: see `grain_push.gd`.
    #[func]
    fn loose_sand_on_card(&mut self, on: bool) {
        if let Some(world) = self.sim.view.as_ref() {
            self.loose_sand
                .on_card(on, &crate::loose_sand::TankBed(world));
        }
    }

    /// What the card has to do for the next picture, after `move_loose_sand`.
    #[func]
    fn grain_orders(&mut self) -> VarDictionary {
        let card = self.loose_sand.card();
        card.map(|c| c.orders()).unwrap_or_default()
    }

    /// It has done what there was to do for this `picture`, and the grains lie as `bytes` tell.
    #[func]
    fn hear_grains(&mut self, picture: i64, bytes: PackedByteArray) {
        if let Some(card) = self.loose_sand.card() {
            card.hear(picture, bytes);
        }
    }

    /// How many grains the graphics card moves now.
    #[func]
    fn grains_awake(&mut self) -> i64 {
        self.loose_sand.card().map_or(0, |c| c.awake() as i64)
    }

    /// What the feet and spines of the animals do to the grains, for one step of the physics engine.
    #[func]
    fn push_loose_sand(&mut self, delta: f32) {
        self.loose_sand.push(delta);
    }

    /// How many grains of sand fly through the water, thrown by a goby (for films).
    #[func]
    fn flying_sand(&self) -> i64 {
        self.loose_sand.flying() as i64
    }

    /// Lay all grains back, for another tank.
    #[func]
    fn forget_loose_sand(&mut self) {
        self.loose_sand.clear();
    }

    /// Body (surface 0) and fins (surface 1) of a fish of the shape with this number, moved by the bones from `fish_poses`.
    #[func]
    fn build_fish_mesh(shape: i64) -> Gd<ArrayMesh> {
        fishvis::mesh(shape)
    }

    /// Move the rigs of the fishes on by `delta` seconds: see `School::poses`.
    #[func]
    fn fish_poses(&mut self, delta: f32) -> VarArray {
        self.school
            .poses(self.sim.view.as_ref(), &self.loose_sand, delta)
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

    /// How far each large polyp is out for the urchins around (0 to 1), by the seed of its coral.
    #[func]
    fn large_polyp_calm(&self) -> VarDictionary {
        self.sim
            .view
            .as_ref()
            .map(coralvis::calm)
            .unwrap_or_default()
    }

    /// Meshes of the small polyps and flowers of a stony coral (see `coralvis::polyp_details`).
    #[func]
    fn build_polyp_details(species: i64) -> VarArray {
        coralvis::polyp_details(species)
    }

    /// A stony coral on a flat rock, without a tank (see `coralvis::sample`).
    #[func]
    fn build_stony_sample(species: i64, size_m: f32, seed: i64, bare: f32) -> VarDictionary {
        coralvis::sample(species, size_m, seed, bare)
    }

    /// The large polyp of a stony coral on tubes, from coarse to fine; empty for other species.
    #[func]
    fn build_large_polyps(species: i64) -> VarArray {
        coralvis::large_polyps(species)
    }

    /// A dome coral without a tank (see `coralvis::dome_sample`).
    #[func]
    fn build_dome_sample(species: i64, radius_m: f32, seed: i64) -> VarDictionary {
        coralvis::dome_sample(species, radius_m, seed as u32)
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

    /// A leather coral on a flat rock, without a tank (see `matvis::leather_sample`).
    #[func]
    fn build_leather_sample(species: i64, at: Vector3, width_m: f32, seed: i64) -> VarDictionary {
        matvis::leather_sample(species, at, width_m, seed)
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
}
