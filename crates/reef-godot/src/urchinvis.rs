//! Collector urchins for the viewer, and the bare trails they leave on the back glass.

use godot::classes::image::Format;
use godot::classes::{ArrayMesh, Image, MultiMesh};
use godot::prelude::*;
use reef_core::ReefWorld;
use reef_kernels::sdf_math::hash_u32;
use reef_procgen::proc_mesh::smoothstep;

use crate::paint::{cross3, normalize3};

/// Pixel of the trail image (m), and how long the glass takes to grow over again (days).
const PIXEL_M: f32 = 0.002;
const REGROWN_DAYS: f32 = 60.0;

pub fn mesh() -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &reef_procgen::urchin::urchin_mesh(1));
    mesh
}

pub fn place(world: Option<&ReefWorld>, mm: &mut Gd<MultiMesh>) {
    let Some(world) = world else {
        mm.set_instance_count(0);
        return;
    };
    let urchins = &world.urchins.urchins;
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
        // Its feet hold it a little off the rock's knobs
        let lift = 0.001;
        let at = Vector3::new(
            u.pos[0] + lift * up[0],
            u.pos[1] + lift * up[1],
            u.pos[2] + lift * up[2],
        );
        let basis = Basis::from_cols(axis(right), axis(up), axis(fwd));
        mm.set_instance_transform(i as i32, Transform3D::new(basis, at));
        let h = hash_u32(u.id.wrapping_mul(0x5bd1_e995) ^ 0x3c6e_f372);
        // White, orange-tipped and orange animals occur side by side
        let orange = [0.45, 0.0, 0.95, 0.25][(h % 4) as usize];
        // Young ones have longer spines for their size; the feet search about in the dark
        let spines = 1.25 - 0.3 * ((d - 0.02) / 0.05).clamp(0.0, 1.0);
        let random = ((h >> 8) & 0xff) as f32 / 255.0;
        mm.set_instance_custom_data(
            i as i32,
            Color::from_rgba(orange, random, spines, 1.5 - 0.5 * day),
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
        let tank = &world.baked.field.tank;
        let nx = (tank.length_x / PIXEL_M).round() as usize;
        let ny = (tank.water_surface_y / PIXEL_M).round() as usize;
        let today = world.sim_days() as f32;
        let mut bare = vec![0.0_f32; nx * ny];
        let mut any = false;
        let on_glass = |z: f32| z < 0.006;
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
                .take(8)
                .find(|f| {
                    let d2: f32 = (0..3).map(|a| (f.pos[a] - t.pos[a]).powi(2)).sum();
                    on_glass(f.pos[2]) && d2.sqrt() < 0.03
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
        let range = |c: f32, n: usize| {
            let lo = ((c - 0.01) / PIXEL_M).round().max(0.0) as usize;
            lo..(((c + 0.01) / PIXEL_M).round().max(0.0) as usize).min(n)
        };
        let (mut sum, mut count) = (0.0, 0.0);
        for iy in range(y, self.ny) {
            for ix in range(x, self.nx) {
                sum += smoothstep(0.05, 0.55, self.bare[iy * self.nx + ix]);
                count += 1.0;
            }
        }
        sum / f32::max(count, 1.0)
    }
}

pub fn trail_image(world: &ReefWorld) -> Option<Gd<Image>> {
    let m = TrailMask::new(world)?;
    let bytes: Vec<u8> = m.bare.iter().map(|v| (v * 255.0).round() as u8).collect();
    Image::create_from_data(
        m.nx as i32,
        m.ny as i32,
        false,
        Format::R8,
        &PackedByteArray::from(bytes.as_slice()),
    )
}
