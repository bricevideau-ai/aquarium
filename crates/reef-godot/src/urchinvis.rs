//! Urchins for the viewer, and the bare trails they leave on the back glass.

use std::collections::HashMap;

use godot::classes::image::Format;
use godot::classes::{ArrayMesh, Image, MultiMesh};
use godot::prelude::*;
use reef_core::{ReefWorld, UrchinSpecies};
use reef_kernels::sdf_math::hash_u32;
use reef_procgen::diadema::{spine_scale, Spines, Stand};
use reef_procgen::proc_mesh::{length, smoothstep};

use crate::paint::{cross3, normalize3, own_number, to_byte, unit_8, LONGEST_FRAME_S};

/// Pixel of the trail image (m), and how long the glass takes to grow over again (days).
const PIXEL_M: f32 = 0.002;
const REGROWN_DAYS: f32 = 60.0;

pub fn mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::urchin::urchin_mesh(1));
    mesh
}

pub fn diadema_mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::diadema::diadema_mesh());
    mesh
}

/// One turned to `up` that heads for `heading`, with its spines, as `diadema.gdshader` takes it.
fn told(
    spines: &mut Spines,
    pos: [f32; 3],
    [up, heading]: [[f32; 3]; 2],
    diameter_m: f32,
    room: &dyn Fn([f32; 3]) -> f32,
    dt: f32,
) -> VarDictionary {
    /// Its spines and feet hold the test this far off the ground, relative to its diameter.
    const LIFT: f32 = 0.10;
    let up = normalize3(up);
    let right = normalize3(cross3(up, heading));
    let turn = [right, up, cross3(right, up)];
    let at = Stand {
        pos: std::array::from_fn(|k| pos[k] + LIFT * diameter_m * up[k]),
        turn,
        diameter_m,
    };
    let ways = spines.advance(&at, room, dt.clamp(0.0, LONGEST_FRAME_S));
    let ways: PackedVector4Array = (ways.iter())
        .map(|w| Vector4::new(w[0], w[1], w[2], w[3]))
        .collect();
    let axis = |a: [f32; 3]| Vector3::new(a[0], a[1], a[2]) * diameter_m;
    let basis = Basis::from_cols(axis(turn[0]), axis(turn[1]), axis(turn[2]));
    let mut d = VarDictionary::new();
    let origin = Vector3::new(at.pos[0], at.pos[1], at.pos[2]);
    d.set("transform", Transform3D::new(basis, origin));
    d.set("spines", &ways);
    d
}

/// The spines of the long-spined urchins.
#[derive(Default)]
pub struct Pincushions {
    spines: HashMap<u32, Spines>,
}

impl Pincushions {
    /// Move on by `dt` seconds. A dictionary for each long-spined urchin: `transform`, `spines`, `seed`, `banded`
    /// and `feet`.
    pub fn poses(&mut self, world: Option<&ReefWorld>, dt: f32) -> VarArray {
        /// Banded spines turn black over this range of size (m; by eye), and some keep more of it than others.
        const BANDED_M: [f32; 2] = [0.022, 0.055];
        /// Longest spine of a grown one with half its shell, in its widths.
        const REACH: f32 = 3.2;
        /// Size of a crown of tentacles that is drawn in, against that of an open one (by eye).
        const SHUT: f32 = 0.6;
        let mut out = VarArray::new();
        let Some(w) = world else {
            return out;
        };
        let all = || (w.urchins.urchins.iter()).filter(|u| u.species == UrchinSpecies::Diadema);
        self.spines.retain(|id, _| all().any(|u| u.id == *id));
        for u in all() {
            // Corals and anemones that its spines may reach; tentacles that it comes close to are drawn in
            let near = w
                .urchins
                .bodies_near(u.pos, REACH * spine_scale(u.diameter_m) * u.diameter_m);
            let [mut near, tentacles] = near;
            near.extend(
                (tentacles.into_iter())
                    .map(|b| (b.0, b.1 * (SHUT + (1.0 - SHUT) * w.polyp_calm(b)))),
            );
            let room = |p: [f32; 3]| {
                let bodies = near
                    .iter()
                    .map(|(o, r)| length(std::array::from_fn(|k| o[k] - p[k])) - r);
                bodies.fold(crate::snaildrape::ground(w, p), f32::min)
            };
            let spines = self.spines.entry(u.id);
            let spines = spines.or_insert_with(|| Spines::new(u.id));
            let turned = [u.normal, u.heading];
            let mut d = told(spines, u.pos, turned, u.diameter_m, &room, dt);
            let own = own_number(u.id);
            let young = 1.0 - smoothstep(BANDED_M[0], BANDED_M[1], u.diameter_m);
            d.set("seed", own);
            d.set("banded", young * own);
            d.set("feet", 1.0_f32);
            out.push(&d.to_variant());
        }
        out
    }
}

/// One long-spined urchin on a floor at height 0, for the gallery.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct DiademaPuppet {
    #[init(val = Spines::new(5))]
    spines: Spines,
}

#[godot_api]
impl DiademaPuppet {
    /// Move on by `dt` seconds: see `Pincushions::poses`.
    #[func]
    fn pose(&mut self, pos: Vector3, diameter: f32, dt: f32) -> VarDictionary {
        let turned = [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let pos = [pos.x, pos.y, pos.z];
        told(&mut self.spines, pos, turned, diameter, &|p| p[1], dt)
    }
}

pub fn place(world: Option<&ReefWorld>, mm: &mut Gd<MultiMesh>) {
    let Some(world) = world else {
        mm.set_instance_count(0);
        return;
    };
    /// Its feet hold it this far off the rock's knobs (m).
    const LIFT_M: f32 = 0.001;
    /// White, orange-tipped and orange animals occur side by side: how orange each fourth of them is.
    const ORANGE: [f32; 4] = [0.45, 0.0, 0.95, 0.25];
    /// Length of the spines, in shares of that in the mesh: of one up to 2 cm wide, how much shorter those of a
    /// grown one are, and over what growth (m).
    const YOUNG_SPINES: f32 = 1.25;
    const SHORTER: f32 = 0.3;
    const YOUNG_M: f32 = 0.02;
    const GROWS_M: f32 = 0.05;
    /// How far the feet search about: in the dark, and how much less by day.
    const FEET: [f32; 2] = [1.5, 0.5];
    /// Scramble the number of the animal (constants of MurmurHash2 and SHA-256).
    const SCRAMBLE: [u32; 2] = [0x5bd1_e995, 0x3c6e_f372];
    let urchins = world.urchins.urchins.iter();
    let urchins: Vec<_> = urchins
        .filter(|u| u.species == UrchinSpecies::Tripneustes)
        .collect();
    if mm.get_instance_count() != urchins.len() as i32 {
        mm.set_instance_count(urchins.len() as i32);
    }
    let day = world
        .config
        .light
        .photoperiod
        .intensity_at_hour(world.hour_of_day());
    for (i, u) in urchins.iter().enumerate() {
        let up = normalize3(u.normal);
        let right = normalize3(cross3(up, u.heading));
        let fwd = cross3(right, up);
        let d = u.diameter_m;
        let axis = |a: [f32; 3]| Vector3::new(a[0] * d, a[1] * d, a[2] * d);
        let at = Vector3::new(
            u.pos[0] + LIFT_M * up[0],
            u.pos[1] + LIFT_M * up[1],
            u.pos[2] + LIFT_M * up[2],
        );
        let basis = Basis::from_cols(axis(right), axis(up), axis(fwd));
        mm.set_instance_transform(i as i32, Transform3D::new(basis, at));
        let h = hash_u32(u.id.wrapping_mul(SCRAMBLE[0]) ^ SCRAMBLE[1]);
        let orange = ORANGE[h as usize % ORANGE.len()];
        let spines = YOUNG_SPINES - SHORTER * ((d - YOUNG_M) / GROWS_M).clamp(0.0, 1.0);
        let random = unit_8(h >> 8);
        mm.set_instance_custom_data(
            i as i32,
            Color::from_rgba(orange, random, spines, FEET[0] - FEET[1] * day),
        );
    }
}

/// Bare trails on the back glass, 1 = just scraped.
pub struct TrailMask {
    nx: usize,
    ny: usize,
    bare: Vec<f32>,
}

impl TrailMask {
    pub fn new(world: &ReefWorld) -> Option<Self> {
        /// What is this near to the back glass is on it; two spots of one trail are not further apart, and between
        /// them the other urchins have made fewer than so many (m, m, count).
        const GLASS_M: f32 = 0.006;
        const NEXT_DOOR_M: f32 = 0.03;
        const LOOK_BACK: usize = 8;
        let tank = &world.baked.field.tank;
        let nx = (tank.length_x / PIXEL_M).round() as usize;
        let ny = (tank.water_surface_y / PIXEL_M).round() as usize;
        let today = world.sim_days() as f32;
        let mut bare = vec![0.0_f32; nx * ny];
        let mut any = false;
        let on_glass = |z: f32| z < GLASS_M;
        let trail = &world.urchins.trail;
        for (k, t) in trail.iter().enumerate() {
            let fresh = 1.0 - (today - t.day) / REGROWN_DAYS;
            if !on_glass(t.pos[2]) || fresh <= 0.0 {
                continue;
            }
            any = true;
            // From the last spot the same urchin scraped, if that is the one next door
            let from = trail[..k]
                .iter()
                .rev()
                .take(LOOK_BACK)
                .find(|f| {
                    let d2: f32 = (0..3).map(|a| (f.pos[a] - t.pos[a]).powi(2)).sum();
                    on_glass(f.pos[2]) && d2.sqrt() < NEXT_DOOR_M
                })
                .unwrap_or(t);
            let (a, b, r) = (from.pos, t.pos, t.radius_m);
            let span = |a: f32, b: f32, n: usize| {
                let lo = ((a.min(b) - r) / PIXEL_M).floor().max(0.0) as usize;
                let hi = ((a.max(b) + r) / PIXEL_M).ceil().max(0.0) as usize;
                lo..hi.min(n)
            };
            let ab = [b[0] - a[0], b[1] - a[1]];
            let len2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9);
            for y in span(a[1], b[1], ny) {
                for x in span(a[0], b[0], nx) {
                    let q = [
                        (x as f32 + 0.5) * PIXEL_M - a[0],
                        (y as f32 + 0.5) * PIXEL_M - a[1],
                    ];
                    let s = ((q[0] * ab[0] + q[1] * ab[1]) / len2).clamp(0.0, 1.0);
                    let d = (q[0] - s * ab[0]).hypot(q[1] - s * ab[1]);
                    let edge = ((r - d) / PIXEL_M + 0.5).clamp(0.0, 1.0);
                    let v = &mut bare[y * nx + x];
                    *v = v.max(edge * fresh);
                }
            }
        }
        any.then_some(Self { nx, ny, bare })
    }

    /// Share of the 2 cm patch of glass around `(x, y)` that is drawn bare (as `reef_surface`).
    pub fn share(&self, x: f32, y: f32) -> f32 {
        const HALF_M: f32 = 0.01;
        /// From not bare to bare, the same numbers as in the shader.
        const EDGE: [f32; 2] = [0.05, 0.55];
        let range = |c: f32, n: usize| {
            let lo = ((c - HALF_M) / PIXEL_M).round().max(0.0) as usize;
            lo..(((c + HALF_M) / PIXEL_M).round().max(0.0) as usize).min(n)
        };
        let (mut sum, mut count) = (0.0, 0.0);
        for iy in range(y, self.ny) {
            for ix in range(x, self.nx) {
                sum += smoothstep(EDGE[0], EDGE[1], self.bare[iy * self.nx + ix]);
                count += 1.0;
            }
        }
        sum / f32::max(count, 1.0)
    }
}

pub fn trail_image(world: &ReefWorld) -> Option<Gd<Image>> {
    let m = TrailMask::new(world)?;
    let bytes: Vec<u8> = m.bare.iter().map(|v| to_byte(*v)).collect();
    Image::create_from_data(
        m.nx as i32,
        m.ny as i32,
        false,
        Format::R8,
        &PackedByteArray::from(bytes.as_slice()),
    )
}
