//! Fishes for the viewer: their meshes and rigs.

use std::collections::HashMap;

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::shrimp::RemainsOf;
use reef_core::ReefWorld;
use reef_procgen::fish_rig::{Drive, Pose, Rig};

/// Surface 0 is the body with its eyes, surface 1 the fins.
pub fn mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::fish::fish_mesh());
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::fish::fish_fins());
    mesh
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
    /// shaders, with `body_length`, `seed` and `dead` (how pale death has made it).
    pub fn poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        self.rigs
            .retain(|id, _| w.fishes.fishes.iter().any(|f| f.id == *id));
        for f in &w.fishes.fishes {
            let rig = self.rigs.entry(f.id).or_insert_with(|| Rig::new(f.id));
            let mut d = uniforms(&rig.advance(&f.drive(), dt.clamp(0.0, 0.08)));
            d.set("body_length", f.length_m);
            d.set(
                "seed",
                (f.id.wrapping_mul(2_654_435_761) >> 20) as f32 / 4096.0,
            );
            d.set("dead", 0.0_f32);
            out.push(&d.to_variant());
        }
        for r in w.shrimps.remains.iter().filter(|r| r.of == RemainsOf::Fish) {
            let p = &w.baked.patches;
            let i = r.patch;
            let lift = 0.05 * r.length_m;
            let drive = Drive {
                // On its side
                pos: [
                    p.pos_x[i] + lift * r.normal[0],
                    p.pos_y[i] + lift * r.normal[1],
                    p.pos_z[i] + lift * r.normal[2],
                ],
                nose: r.heading,
                lean: 1.45,
                length_m: r.length_m,
                dead: true,
                ..Default::default()
            };
            let mut d = uniforms(&Rig::new(i as u32).advance(&drive, 0.0));
            d.set("body_length", r.length_m);
            d.set("seed", 0.5_f32);
            d.set("dead", (0.4 + r.age).min(1.0));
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
}

#[godot_api]
impl FishPuppet {
    /// Start over as another individual.
    #[func]
    fn reset(&mut self, seed: i64) {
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
        dt: f32,
    ) -> VarDictionary {
        let drive = Drive {
            pos: [pos.x, pos.y, pos.z],
            nose: [nose.x, nose.y, nose.z],
            lean: 0.0,
            length_m: length,
            fins,
            flicks: flicks as u32,
            gape,
            dead: false,
        };
        uniforms(&self.rig.advance(&drive, dt))
    }
}
