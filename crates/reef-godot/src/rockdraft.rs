//! Bridge for laying rocks by hand: a draft of the rockwork (`reef_procgen::arrange`) that is drawn in
//! place of the rock in the tank until it is put in.

use std::sync::mpsc::{channel, Receiver};

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use reef_core::flow::FlowSolveOptions;
use reef_core::light::LightSolveOptions;
use reef_core::planting::CoralId;
use reef_core::rockwork::Rider;
use reef_core::stock::STOCK;
use reef_core::worker::Job;
use reef_core::{ReefWorld, CCA_BURGUNDY, CCA_PINK, CCA_PURPLE};
use reef_kernels::PatchMaterial;
use reef_procgen::arrange::{rock_mesh, Arrangement, Fault};
use reef_procgen::{AquascapeField, JaubertBedConfig, RockArchetype, RockPiece};

use crate::paint::{FINE_ROCK, MATERIALS};
use crate::ReefController;

/// Layout of a new tank that is one live rock.
pub const SINGLE_ROCK: i32 = 3;
/// Cells of the rocks as drawn (m).
const CELL_M: f32 = 0.004;
/// How many steps can be undone.
const STEPS: usize = 60;
const KINDS: [(RockArchetype, &str); 5] = [
    (RockArchetype::Boulder, "Boulder"),
    (RockArchetype::Shelf, "Shelf"),
    (RockArchetype::Arch, "Arch"),
    (RockArchetype::Branch, "Branch"),
    (RockArchetype::Rubble, "Rubble"),
];

type Settled = (Arrangement, Vec<(u32, Fault)>, f32);

#[derive(Default)]
pub struct Draft {
    rocks: Option<Arrangement>,
    /// Corals that come with new rocks.
    riders: Vec<Rider>,
    /// Rocks before each step, for going back, and whether the sand was in and which.
    steps: Vec<(Vec<RockPiece>, Vec<Rider>, (bool, JaubertBedConfig))>,
    /// For a tank that is built up from its plenum, not for the one that is running.
    from_empty: bool,
    /// Rock held by the mouse and those that lie on it.
    held: Vec<usize>,
    /// The draft is drawn instead of the rock in the tank.
    pub shown: bool,
    /// The rocks have changed since they were last checked.
    unchecked: bool,
    checking: Option<Receiver<Settled>>,
    faults: Vec<(u32, Fault)>,
    open_sand: f32,
    seeds: u64,
}

impl Draft {
    /// The bed of a tank that is built up from its bottom.
    pub fn bed(&self) -> Option<JaubertBedConfig> {
        let rocks = self.rocks.as_ref().filter(|_| self.from_empty)?;
        Some(rocks.bed().1.clone())
    }

    /// The rocks and the corals that come with them, for a tank; the draft is done.
    pub fn take(&mut self) -> (Vec<RockPiece>, Vec<Rider>) {
        let draft = std::mem::take(self);
        self.seeds = draft.seeds;
        let pieces = draft.rocks.map(|a| a.pieces).unwrap_or_default();
        let mut riders = draft.riders;
        riders.retain(|r| pieces.iter().any(|p| p.id == r.rock));
        (pieces, riders)
    }

    fn note_step(&mut self) {
        if let Some(a) = &self.rocks {
            if self.steps.len() == STEPS {
                self.steps.remove(0);
            }
            let (poured, bed) = a.bed();
            let step = (a.pieces.clone(), self.riders.clone(), (poured, bed.clone()));
            self.steps.push(step);
        }
    }

    /// The rocks differ from what was last checked.
    fn touched(&mut self) {
        self.unchecked = true;
        self.checking = None;
    }

    fn step(&mut self, change: impl FnOnce(&mut Arrangement)) {
        self.note_step();
        if let Some(a) = &mut self.rocks {
            change(a);
        }
        self.touched();
    }
}

fn vector(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

/// The rock of `field` that a spot on the surface belongs to, and where that is in its own frame.
fn on_rock(field: &AquascapeField, at: [f32; 3], normal: [f32; 3]) -> Option<(u32, [[f32; 3]; 2])> {
    let far = |p: &RockPiece| AquascapeField::eval_piece_sdf(p, at);
    let p = field
        .pieces
        .iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))?;
    let end = std::array::from_fn(|k| at[k] + normal[k]);
    let (a, b) = (Arrangement::local(p, at), Arrangement::local(p, end));
    Some((p.id, [a, std::array::from_fn(|k| b[k] - a[k])]))
}

/// Id, anchor, normal, radius (m) and colour form.
type Coral = (CoralId, [f32; 3], [f32; 3], f32, i64);

/// Every coral in the tank.
fn corals(w: &ReefWorld) -> Vec<Coral> {
    let stony = w.corals.colonies.iter().map(|c| {
        let r = 0.5 * c.size_m()[1];
        (CoralId::Stony(c.seed), c.anchor, c.normal, r, c.form as i64)
    });
    let mats = w.mat_corals.heads.iter().map(|h| {
        let form = (h.look()) as i64;
        (CoralId::Mat(h.seed), h.anchor, h.normal, h.crown_m(), form)
    });
    stony.chain(mats).collect()
}

#[godot_api(secondary)]
impl ReefController {
    /// Start a draft with the rocks of the tank.
    #[func]
    fn draft_begin(&mut self) {
        let Some(w) = self.sim.view.as_ref() else {
            return;
        };
        self.draft = Draft {
            rocks: Some(Arrangement::of(&w.baked.field, &w.config.aquascape)),
            unchecked: true,
            open_sand: 1.0 - w.baked.field.estimate_sand_coverage(),
            seeds: self.draft.seeds,
            ..Draft::default()
        };
    }

    /// Start a draft of a new tank as large as this one: empty but for its plenum, until `draft_pour`.
    #[func]
    fn draft_begin_empty(&mut self) {
        let Some(w) = self.sim.view.as_ref() else {
            return;
        };
        let c = &w.config;
        self.draft = Draft {
            rocks: Some(Arrangement::empty(
                c.dimensions,
                JaubertBedConfig::default(),
                &c.aquascape,
            )),
            open_sand: 1.0,
            seeds: self.draft.seeds,
            from_empty: true,
            ..Draft::default()
        };
    }

    /// Give a new tank a plenum, or take it out. The rocks laid so far stay on the bottom.
    #[func]
    fn draft_plenum(&mut self, on: bool) {
        self.draft.step(|a| {
            let (poured, bed) = a.bed();
            let plenum_height_m = if on {
                JaubertBedConfig::default().plenum_height_m
            } else {
                0.0
            };
            let bed = JaubertBedConfig {
                plenum_height_m,
                ..bed.clone()
            };
            a.lay_bed(poured, bed);
        });
    }

    /// Pour sand of `grain_mm` around the rocks of a new tank, `depth_cm` deep. Rocks put in later lie
    /// on it.
    #[func]
    fn draft_pour(&mut self, depth_cm: f32, grain_mm: f32) {
        /// What one may pour.
        const DEPTH_CM: [f32; 2] = [2.0, 15.0];
        const GRAIN_MM: [f32; 2] = [0.2, 6.0];
        const M_PER_CM: f32 = 0.01;
        self.draft.step(|a| {
            let bed = JaubertBedConfig {
                sand_mean_depth_m: depth_cm.clamp(DEPTH_CM[0], DEPTH_CM[1]) * M_PER_CM,
                grain_diameter_mm: grain_mm.clamp(GRAIN_MM[0], GRAIN_MM[1]),
                ..a.bed().1.clone()
            };
            a.lay_bed(true, bed);
        });
    }

    /// Draw the draft instead of the rock in the tank, once the surface mesh is built again.
    #[func]
    fn draft_show(&mut self, shown: bool) {
        self.draft.shown = shown;
    }

    #[func]
    fn draft_drop(&mut self) {
        self.draft.take();
    }

    /// The rocks as they lie now: `id`, `at` (Transform3D), `kind` in words, `half` (its half extents,
    /// m), `shape` (changes with its mesh), `fault` (empty if it lies well), `new` if it is not in the
    /// tank yet, and `rider`: entry of `stock_list` and colour form of a coral that comes with it.
    #[func]
    fn draft_rocks(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some(a) = &self.draft.rocks else {
            return out;
        };
        let in_tank = self.sim.view.as_ref().map(|w| &w.baked.field.pieces);
        for p in &a.pieces {
            let mut d = VarDictionary::new();
            let q = Quaternion::new(p.rotation[0], p.rotation[1], p.rotation[2], p.rotation[3]);
            d.set("id", p.id as i64);
            d.set(
                "at",
                Transform3D::new(Basis::from_quaternion(q), vector(p.position)),
            );
            let kind = KINDS.iter().find(|(k, _)| *k == p.archetype);
            d.set("kind", kind.map_or("Rock", |(_, name)| name));
            d.set("half", vector(p.scale));
            d.set(
                "shape",
                &GString::from(&format!("{} {:?}", p.seed, p.scale)),
            );
            let fault = self.draft.faults.iter().find(|(id, _)| *id == p.id);
            let words = match fault.map(|(_, f)| f) {
                None => "",
                Some(Fault::Buried) => {
                    "The sand covers it: make it larger, raise it or take it out"
                }
                Some(Fault::Loose) => "Not held firmly: lower it, or lay it on more rock",
                Some(Fault::Tips) => "Not in balance: lay it on more rock, or lower it to fix it",
                Some(Fault::AboveWater) => "Comes too close to the water surface",
                Some(Fault::InTheGlass) => "Stands against the glass",
            };
            d.set("fault", words);
            d.set(
                "new",
                !in_tank.is_some_and(|t| t.iter().any(|o| o.id == p.id)),
            );
            if let Some(r) = self.draft.riders.iter().find(|r| r.rock == p.id) {
                let entry = STOCK.iter().position(|e| e.kind == r.kind);
                d.set(
                    "rider",
                    Vector2i::new(entry.map_or(-1, |k| k as i32), r.form as i32),
                );
            }
            out.push(&d.to_variant());
        }
        out
    }

    /// Mesh of a rock of the draft in its own frame, for the shader of the reef's surface.
    #[func]
    fn draft_rock_mesh(&self, id: i64) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let rocks = self.draft.rocks.as_ref();
        let Some(p) = rocks.and_then(|a| a.pieces.iter().find(|p| p.id as i64 == id)) else {
            return mesh;
        };
        let m = rock_mesh(p, CELL_M, 0.0);
        let n = m.positions.len();
        let verts: PackedVector3Array = m.positions.iter().map(|&p| vector(p)).collect();
        let norms: PackedVector3Array = m.normals.iter().map(|&p| vector(p)).collect();
        // Godot front faces are clockwise
        let indices: PackedInt32Array = m
            .indices
            .chunks(3)
            .flat_map(|t| [t[0] as i32, t[2] as i32, t[1] as i32])
            .collect();
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        let mut set = |k: ArrayType, v: Variant| arrays.set(k.ord() as usize, &v);
        set(ArrayType::VERTEX, verts.to_variant());
        set(ArrayType::NORMAL, norms.to_variant());
        // As much coralline of each kind as the rock of the tank has on the whole
        let cover = |k: usize| {
            let Some(w) = self.sim.view.as_ref() else {
                return 0.0;
            };
            let (mut sum, mut rock) = (0.0, 0.0);
            for (c, &m) in w.cca.morph_slice(k).iter().zip(&w.baked.patches.material) {
                if m == PatchMaterial::LiveRock as u8 {
                    sum += c;
                    rock += 1.0;
                }
            }
            sum / f32::max(rock, 1.0)
        };
        let color = Color::from_rgb(cover(CCA_PINK), cover(CCA_PURPLE), cover(CCA_BURGUNDY));
        let grown = vec![color; n];
        set(
            ArrayType::COLOR,
            PackedColorArray::from(grown.as_slice()).to_variant(),
        );
        // Rock whose relief is in its mesh; well lit and healthy
        let uv = vec![Vector2::new(FINE_ROCK / MATERIALS, 0.0); n];
        set(
            ArrayType::TEX_UV,
            PackedVector2Array::from(uv.as_slice()).to_variant(),
        );
        /// Light as a share of full.
        const WELL_LIT: f32 = 0.6;
        let uv2 = vec![Vector2::new(WELL_LIT, 1.0); n];
        set(
            ArrayType::TEX_UV2,
            PackedVector2Array::from(uv2.as_slice()).to_variant(),
        );
        let none = vec![0u8; 4 * n];
        set(
            ArrayType::CUSTOM0,
            PackedByteArray::from(none.as_slice()).to_variant(),
        );
        let open = vec![255u8; 4 * n];
        set(
            ArrayType::CUSTOM1,
            PackedByteArray::from(open.as_slice()).to_variant(),
        );
        set(ArrayType::INDEX, indices.to_variant());
        let rgba = ArrayCustomFormat::RGBA8_UNORM.ord() as u64;
        let flags = ArrayFormat::from_ord(
            (rgba << ArrayFormat::CUSTOM0_SHIFT.ord()) | (rgba << ArrayFormat::CUSTOM1_SHIFT.ord()),
        );
        mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
            .flags(flags)
            .done();
        mesh
    }

    /// Where the corals of the tank are on the rocks of the draft, in the frame of each rock: `rock`,
    /// `at`, `normal`, `radius`, `entry` of `stock_list` and `form`.
    #[func]
    fn draft_corals(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = self.sim.view.as_ref() else {
            return out;
        };
        for (id, at, normal, radius, form) in corals(w) {
            let kind = w.coral(id).map(|(kind, _)| kind);
            let entry = STOCK.iter().position(|e| Some(e.kind) == kind);
            let (Some(entry), Some((rock, [at, normal]))) =
                (entry, on_rock(&w.baked.field, at, normal))
            else {
                continue;
            };
            let mut d = VarDictionary::new();
            d.set("rock", rock as i64);
            d.set("at", vector(at));
            d.set("normal", vector(normal));
            d.set("radius", radius);
            d.set("entry", entry as i64);
            d.set("form", form);
            out.push(&d.to_variant());
        }
        out
    }

    /// The rock a ray meets first: `id` and `at`. Empty if none.
    #[func]
    fn draft_point_at(&self, from: Vector3, dir: Vector3) -> VarDictionary {
        let mut d = VarDictionary::new();
        let rocks = self.draft.rocks.as_ref();
        if let Some((id, at)) = rocks.and_then(|a| a.point_at(from.to_array(), dir.to_array(), 4.0))
        {
            d.set("id", id as i64);
            d.set("at", vector(at));
        }
        d
    }

    /// Remember the rocks as they are, for `draft_undo`, and take hold of one to slide it.
    #[func]
    fn draft_hold(&mut self, id: i64) {
        self.draft.note_step();
        let rocks = self.draft.rocks.as_ref();
        self.draft.held = rocks.map(|a| a.group(id as u32)).unwrap_or_default();
    }

    /// Slide the held rock to `(x, z)`.
    #[func]
    fn draft_slide(&mut self, x: f32, z: f32) {
        if let Some(a) = &mut self.draft.rocks {
            a.slide_group(&self.draft.held, x, z);
        }
        self.draft.touched();
    }

    /// Turn a rock by `angle` (rad) about `axis`. Part of the step begun by `draft_hold` if `held`.
    #[func]
    fn draft_turn(&mut self, id: i64, axis: Vector3, angle: f32, held: bool) {
        if !held {
            self.draft.note_step();
        }
        if let Some(a) = &mut self.draft.rocks {
            a.turn(id as u32, axis.to_array(), angle);
        }
        self.draft.touched();
    }

    #[func]
    fn draft_lift(&mut self, id: i64, by_m: f32) {
        self.draft.step(|a| a.lift(id as u32, by_m));
    }

    #[func]
    fn draft_resize(&mut self, id: i64, factor: f32) {
        self.draft.step(|a| a.resize(id as u32, factor));
    }

    #[func]
    fn draft_reshape(&mut self, id: i64) {
        self.draft.seeds += 1;
        let seed = self.draft.seeds.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.draft.step(|a| a.reshape(id as u32, seed));
    }

    #[func]
    fn draft_remove(&mut self, id: i64) {
        self.draft.step(|a| a.remove(id as u32));
    }

    /// Put a rock in like another one. Returns its id.
    #[func]
    fn draft_copy(&mut self, id: i64) -> i64 {
        let mut new = None;
        self.draft.step(|a| new = a.copy(id as u32));
        new.map_or(-1, |id| id as i64)
    }

    /// Put in a rock of a kind (`draft_kinds`) where the sand is open, with a coral on it, `rider`: entry
    /// of `stock_list` and colour form, or none if negative. Returns its id.
    #[func]
    fn draft_add(&mut self, kind: i64, rider: Vector2i) -> i64 {
        let Some(&(archetype, _)) = KINDS.get(kind as usize) else {
            return -1;
        };
        self.draft.seeds += 1;
        let seed = self.draft.seeds.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut new = None;
        self.draft.step(|a| new = Some(a.add(archetype, seed)));
        let Some(rock) = new else { return -1 };
        if let Some(e) = usize::try_from(rider.x).ok().and_then(|k| STOCK.get(k)) {
            self.draft.riders.push(Rider {
                rock,
                kind: e.kind,
                form: rider.y as u8,
            });
        }
        rock as i64
    }

    /// Kinds of rock `draft_add` knows.
    #[func]
    fn draft_kinds() -> PackedStringArray {
        KINDS.iter().map(|(_, name)| GString::from(*name)).collect()
    }

    #[func]
    fn draft_undo(&mut self) {
        if let Some((pieces, riders, (poured, bed))) = self.draft.steps.pop() {
            if let Some(a) = &mut self.draft.rocks {
                a.lay_bed(poured, bed);
                a.restore(pieces);
            }
            self.draft.riders = riders;
            self.draft.touched();
        }
    }

    /// Check on a helper thread how the rocks lie, once they are let go, and press loose ones into their
    /// bed. Call every frame. `changed`: there is something new; `checking`; `open_sand` (0-1);
    /// `faults`: how many rocks lie badly; `steps` that can be undone; `rocks`: how many there are;
    /// `poured`: the sand is in, up to `sand_top` (m) above the bottom of the
    /// tank; `plenum`: how high that is (m), 0 without one.
    #[func]
    fn draft_check(&mut self, let_go: bool) -> VarDictionary {
        let draft = &mut self.draft;
        let mut changed = false;
        if let Some((rocks, faults, open)) =
            draft.checking.as_ref().and_then(|rx| rx.try_recv().ok())
        {
            draft.checking = None;
            draft.rocks = Some(rocks);
            draft.faults = faults;
            draft.open_sand = open;
            changed = true;
        }
        if draft.unchecked && let_go {
            if let Some(mut rocks) = draft.rocks.clone() {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let (faults, open) = rocks.settle();
                    let _ = tx.send((rocks, faults, open));
                });
                draft.checking = Some(rx);
                draft.unchecked = false;
            }
        }
        let mut d = VarDictionary::new();
        d.set("changed", changed);
        d.set("checking", draft.checking.is_some() || draft.unchecked);
        d.set("open_sand", draft.open_sand);
        d.set("faults", draft.faults.len() as i64);
        d.set("steps", draft.steps.len() as i64);
        if let Some(a) = &draft.rocks {
            let (poured, bed) = a.bed();
            d.set("rocks", a.pieces.len() as i64);
            d.set("poured", poured);
            d.set("plenum", bed.plenum_height_m);
            d.set("sand_top", bed.plenum_height_m + bed.sand_mean_depth_m);
        }
        d
    }

    /// Lay the rocks of the running tank like the draft. `poll_sim` returns `"rearranged"`.
    #[func]
    fn draft_put_in(&mut self) -> GString {
        if self.sim.view.is_none() || self.draft.rocks.is_none() {
            return GString::from("No tank initialized");
        }
        if self.draft.from_empty {
            return GString::from("These rocks are for a new tank");
        }
        let (pieces, riders) = self.draft.take();
        self.sim.submit(Job::RearrangeRocks {
            pieces,
            riders,
            flow_opts: flow_quality(),
            light_opts: light_quality(),
        });
        GString::from("Laying the rocks, solving flow and light...")
    }
}

/// How finely the viewer solves the flow.
pub fn flow_quality() -> FlowSolveOptions {
    FlowSolveOptions {
        coarse_steps: 9000,
        warmup_steps: 380,
        average_steps: 200,
        ..Default::default()
    }
}

/// How finely the viewer solves the light.
pub fn light_quality() -> LightSolveOptions {
    LightSolveOptions {
        direct_samples: 16,
        bounce_samples: 20,
        volume_samples: 6,
        ..Default::default()
    }
}
