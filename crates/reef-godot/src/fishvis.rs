//! Fishes for the viewer: their meshes and rigs.

use std::collections::HashMap;

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::fish::Fish;
use reef_core::ReefWorld;
use reef_procgen::fish;
use reef_procgen::fish_rig::{Drive, Pose, Rig, Shape};
use reef_procgen::loose_sand::{shape as grain, Block, Work};
use reef_procgen::proc_mesh::{add, cross, normalize, scale3};

use crate::loose_sand::{Digger, LooseSand, Raised, Throw};
use crate::paint::{own_number, LONGEST_FRAME_S};

/// A fish of the shape with this number: surface 0 is the body with its eyes, surface 1 the fins.
pub fn mesh(shape: i64) -> Gd<ArrayMesh> {
    let (body, fins) = match shape_of(shape).plan() {
        Some(plan) => (plan.mesh(), plan.fins()),
        None => (fish::fish_mesh(), fish::fish_fins()),
    };
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &body);
    crate::procvis::add_proc_surface(&mut mesh, &fins);
    mesh
}

type V3 = [f32; 3];

fn shape_of(number: i64) -> Shape {
    Shape::ALL[(number.max(0) as usize).min(Shape::ALL.len() - 1)]
}

/// The uniforms of `fish.gdshaderinc` that change from frame to frame.
fn uniforms(p: &Pose) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("bones", &crate::shrimpvis::packed(&p.bones));
    d.set("ripple", Vector2::new(p.ripple[0], p.ripple[1]));
    d.set("fins", p.fins);
    d.set("gape", p.gape);
    d.set("breath", p.breath);
    d.set("gaze", Vector2::new(p.gaze[0], p.gaze[1]));
    d
}

/// The snout of a goby that bites into the sand, as the grains feel it. The rest of it glides over them.
fn in_sand(f: &Fish) -> Digger {
    /// Half the size of its snout: across, up and along, and how far ahead of the middle that is (body lengths).
    const HALF: V3 = [0.06, 0.06, 0.09];
    const AHEAD: f32 = 0.40;
    /// Sets its numbers apart from those of the other diggers.
    const FISHES: u64 = 2 << 32;
    let right = normalize(cross([0.0, 1.0, 0.0], f.nose));
    let at = add(f.pos, scale3(f.nose, AHEAD * f.length_m));
    let snout = Block {
        at,
        axes: [right, cross(f.nose, right), f.nose],
        half: scale3(HALF, f.length_m),
    };
    Digger {
        key: FISHES | f.id as u64,
        at,
        radius: snout.half[2],
        deepest: 0.0,
        blocks: vec![snout],
        round: 0.0,
        work: Work::Rests,
    }
}

/// How many grains of the bed fill `sand_m3` with the pores between them, and half the height of the smallest and
/// largest (m).
pub(crate) fn grains_in(w: &ReefWorld, sand_m3: f32) -> (usize, [f32; 2]) {
    /// Half the height of the smallest and largest grain, against the usual width of a grain; smaller ones than the last
    /// are not drawn one by one (m).
    const SIZES: [f32; 2] = [0.15, 0.36];
    const LEAST_M: f32 = 0.0006;
    /// So many grains at most.
    const MOST: f32 = 40.0;
    let bed = &w.config.bed;
    let size_m = SIZES.map(|s| (s * bed.grain_diameter_mm * 1e-3).max(LEAST_M));
    let [a, b, c] = grain(0.5 * (size_m[0] + size_m[1]), [0.5; 2]);
    let each = 4.0 / 3.0 * std::f32::consts::PI * a * b * c;
    let solid = sand_m3 * (1.0 - bed.porosity);
    ((solid / each).clamp(1.0, MOST).round() as usize, size_m)
}

/// The mouthful of sand that `f` lets go: spat out, or through the gills if it only sifted it and the grains are fine
/// enough. Speeds and spread are by eye.
fn mouthful(w: &ReefWorld, f: &Fish) -> Vec<Throw> {
    /// The mouth is this far ahead of the middle (body lengths).
    const MOUTH: f32 = 0.52;
    /// It leaves the mouth so fast, and rises so fast (m/s). The water slows it down within a few centimetres.
    const FAST: f32 = 1.2;
    const RISES: f32 = 0.35;
    /// Sand that it only sifted dribbles out, slower by this.
    const DRIBBLES: f32 = 0.2;
    /// Grains finer than this (body lengths, assumed) pass its gills. They leave behind the gill covers, this far to
    /// the side, up and ahead of its middle (body lengths), so fast (m/s).
    const GILLS: f32 = 0.02;
    const GILL: V3 = [0.08, -0.03, 0.17];
    const OOZES: f32 = 0.10;
    const SPREAD: f32 = 0.35;
    const SPREAD_L: f32 = 0.03;
    let sand = reef_core::burrow::mouthful_m3(f.length_m);
    let (grains, size_m) = grains_in(w, sand);
    let speed = add(scale3(f.nose, FAST), [0.0, RISES, 0.0]);
    let speed = scale3(speed, if f.motion.sifts() { DRIBBLES } else { 1.0 });
    let coarsest_m = GILLS * f.length_m;
    if f.motion.sifts() && w.config.bed.grain_diameter_mm * 1e-3 < coarsest_m {
        let right = normalize(cross([0.0, 1.0, 0.0], f.nose));
        return [-1.0, 1.0]
            .map(|side| Throw {
                from: add(
                    add(f.pos, scale3(f.nose, GILL[2] * f.length_m)),
                    [
                        side * GILL[0] * f.length_m * right[0],
                        GILL[1] * f.length_m,
                        side * GILL[0] * f.length_m * right[2],
                    ],
                ),
                speed: add(scale3(right, side * OOZES), scale3(f.nose, -0.5 * OOZES)),
                spread_m: SPREAD_L * f.length_m,
                spread: SPREAD,
                grains: grains.div_ceil(2),
                size_m,
                seed: f.id.wrapping_mul(0x9e37_79b9) ^ f.motion.spits() ^ (side > 0.0) as u32,
            })
            .into();
    }
    vec![Throw {
        from: add(f.pos, scale3(f.nose, MOUTH * f.length_m)),
        speed,
        spread_m: SPREAD_L * f.length_m,
        spread: SPREAD,
        grains,
        size_m,
        seed: f.id.wrapping_mul(0x9e37_79b9) ^ f.motion.spits(),
    }]
}

/// How far (m) a fish that rests on the sand has to be raised to lie on the grains.
fn rides_up(w: &ReefWorld, f: &Fish, sand: &LooseSand) -> f32 {
    /// Places along its belly (body lengths ahead of its middle), and beside them.
    const ALONG: [f32; 7] = [-0.45, -0.3, -0.15, 0.0, 0.1, 0.2, 0.3];
    const BESIDE: [f32; 3] = [-0.03, 0.0, 0.03];
    let right = normalize(cross([0.0, 1.0, 0.0], f.nose));
    let l = f.length_m;
    if f.pos[1] - w.sand.height_at(f.pos[0], f.pos[2]) > 0.5 * l {
        return 0.0;
    }
    let stones = sand.stones(f.pos, 0.6 * l);
    let mut most: f32 = 0.0;
    for a in ALONG {
        for b in BESIDE {
            let p = add(f.pos, add(scale3(f.nose, a * l), scale3(right, b * l)));
            // The belly over the smooth sand, and the grain over that
            let ground = w.sand.height_at(p[0], p[2]);
            if let Some(top) = stones.top(p[0], p[2]) {
                most = most.max(top - ground);
            }
        }
    }
    most
}

#[derive(Default)]
pub struct School {
    rigs: HashMap<u32, Rig>,
    /// How far those that rest on the sand are raised by the grains.
    raised: HashMap<u32, Raised>,
    /// How many mouthfuls of sand each has spat out.
    spits: HashMap<u32, u32>,
    /// Those with their snout in the sand, and sand spat out since the grains were last moved.
    pub diggers: Vec<Digger>,
    pub throws: Vec<Throw>,
}

impl School {
    /// Move on by `dt` seconds. A dictionary for each living and dead fish: the uniforms of its
    /// shaders, with `species` (its shape), `night` (1 in the dark),
    /// `leads` (1 for the largest of a group), `body_length`, `seed` and `dead` (how
    /// pale death has made it).
    pub fn poses(&mut self, world: Option<&ReefWorld>, sand: &LooseSand, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        /// Share of the light of noon under which the night colours come.
        const DUSK: f32 = 0.12;
        /// A dead one lies on its side: how far it leans (rad), and how high its middle is (body lengths).
        const ON_SIDE: f32 = 1.45;
        const MIDDLE: f32 = 0.05;
        /// How pale death makes it at once; each day adds 1, up to 1.
        const PALE: f32 = 0.4;
        let light = &w.config.light.photoperiod;
        let light = light.intensity_at_hour(w.hour_of_day());
        let night = 1.0 - (light / DUSK).clamp(0.0, 1.0);
        self.rigs
            .retain(|id, _| w.fishes.fishes.iter().any(|f| f.id == *id));
        self.spits
            .retain(|id, _| w.fishes.fishes.iter().any(|f| f.id == *id));
        self.raised
            .retain(|id, _| w.fishes.fishes.iter().any(|f| f.id == *id));
        self.diggers.clear();
        for f in &w.fishes.fishes {
            if f.motion.bites() {
                self.diggers.push(in_sand(f));
            }
            let spits = f.motion.spits();
            let before = self.spits.insert(f.id, spits);
            if before.is_some_and(|b| b < spits) {
                self.throws.extend(mouthful(w, f));
            }
            let rig = self.rigs.entry(f.id).or_insert_with(|| Rig::new(f.id));
            let mut drive = f.drive();
            let over = if drive.sits || f.motion.sifts() {
                rides_up(w, f, sand)
            } else {
                0.0
            };
            drive.pos[1] += self.raised.entry(f.id).or_default().follow(over, dt);
            let mut d = uniforms(&rig.advance(&drive, dt.clamp(0.0, LONGEST_FRAME_S)));
            d.set("species", drive.shape as i64);
            d.set("night", night);
            d.set("leads", if w.fishes.leads(f) { 1.0_f32 } else { 0.0 });
            d.set("body_length", f.length_m);
            d.set("seed", own_number(f.id));
            d.set("dead", 0.0_f32);
            out.push(&d.to_variant());
        }
        for r in &w.shrimps.remains {
            let Some(species) = r.of.fish() else {
                continue;
            };
            let p = &w.baked.patches;
            let i = r.patch;
            let lift = MIDDLE * r.length_m;
            let shape = species.traits().shape;
            let drive = Drive {
                shape,
                pos: [
                    p.pos_x[i] + lift * r.normal[0],
                    p.pos_y[i] + lift * r.normal[1],
                    p.pos_z[i] + lift * r.normal[2],
                ],
                nose: r.heading,
                lean: ON_SIDE,
                length_m: r.length_m,
                dead: true,
                ..Default::default()
            };
            let mut d = uniforms(&Rig::new(i as u32).advance(&drive, 0.0));
            d.set("species", shape as i64);
            d.set("night", 0.0_f32);
            d.set("leads", 0.0_f32);
            d.set("body_length", r.length_m);
            d.set("seed", 0.5_f32);
            d.set("dead", (PALE + r.age).min(1.0));
            out.push(&d.to_variant());
        }
        out
    }
}

/// One fish in open water, for the gallery.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct FishPuppet {
    #[init(val = Rig::new(7))]
    rig: Rig,
    shape: Shape,
    /// Whether it rests on the ground, and how often it has warned with its tail.
    #[var]
    sits: bool,
    #[var]
    warnings: i64,
}

#[godot_api]
impl FishPuppet {
    /// Start over as another individual, of the shape with this number.
    #[func]
    fn reset(&mut self, seed: i64, shape: i64) {
        self.shape = shape_of(shape);
        self.rig = Rig::new(seed as u32);
    }

    /// Move on by `dt` seconds and return the uniforms of its shaders.
    #[func]
    fn pose(
        &mut self,
        pos: Vector3,
        nose: Vector3,
        length: f32,
        fins: f32,
        flicks: i64,
        gape: f32,
        effort: f32,
        dt: f32,
    ) -> VarDictionary {
        let drive = Drive {
            shape: self.shape,
            pos: [pos.x, pos.y, pos.z],
            nose: [nose.x, nose.y, nose.z],
            lean: 0.0,
            length_m: length,
            fins,
            flicks: flicks as u32,
            gape,
            effort,
            sits: self.sits,
            warnings: self.warnings as u32,
            dead: false,
        };
        uniforms(&self.rig.advance(&drive, dt))
    }
}
