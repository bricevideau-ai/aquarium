//! Fishes for the viewer: their meshes and rigs.

use std::collections::HashMap;

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::ReefWorld;
use reef_procgen::fish;
use reef_procgen::fish_rig::{Drive, Pose, Rig, Shape};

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

#[derive(Default)]
pub struct School {
    rigs: HashMap<u32, Rig>,
}

impl School {
    /// Move on by `dt` seconds. A dictionary for each living and dead fish: the uniforms of its
    /// shaders, with `species` (its shape), `night` (1 in the dark),
    /// `leads` (1 for the largest of a group), `body_length`, `seed` and `dead` (how
    /// pale death has made it).
    pub fn poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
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
        for f in &w.fishes.fishes {
            let rig = self.rigs.entry(f.id).or_insert_with(|| Rig::new(f.id));
            let drive = f.drive();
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
            dead: false,
        };
        uniforms(&self.rig.advance(&drive, dt))
    }
}
