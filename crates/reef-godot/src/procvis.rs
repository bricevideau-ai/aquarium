//! Conversion of the render-only procedural generators in `reef_procgen` (shells, snail
//! bodies, visual rock remesh) into Godot resources, with per-process caches since the meshes
//! and pigment atlases only depend on their species presets.

use std::sync::OnceLock;

use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Image, ImageTexture};
use godot::prelude::*;

use reef_kernels::sdf_math::hash_u32;
use reef_procgen::proc_mesh::{add, cross, normalize, scale3, sub, ProcMesh};
use reef_procgen::shell::shell_albedo_atlas;
use reef_procgen::snail::{cerith_snail, stomatella_snail, trochus_snail, SnailModel};

/// Pigment atlas layout: individuals stacked vertically.
pub const SHELL_TEX_W: usize = 256;
pub const SHELL_TEX_H: usize = 512;
pub const SHELL_VARIANTS: usize = 4;

/// Species index used by the Godot side: 0 = Trochus, 1 = Cerith, 2 = Stomatella.
fn snail_model(species: i32) -> &'static SnailModel {
    static MODELS: [OnceLock<SnailModel>; 3] = [const { OnceLock::new() }; 3];
    let k = species.clamp(0, 2) as usize;
    MODELS[k].get_or_init([trochus_snail, cerith_snail, stomatella_snail][k])
}

fn shell_atlas(species: i32) -> &'static Vec<u8> {
    static ATLASES: [OnceLock<Vec<u8>>; 3] = [const { OnceLock::new() }; 3];
    ATLASES[species.clamp(0, 2) as usize].get_or_init(|| {
        let m = snail_model(species);
        shell_albedo_atlas(
            &m.species,
            SHELL_TEX_W,
            SHELL_TEX_H,
            SHELL_VARIANTS,
            0x5eed_0000 + species as u32,
        )
    })
}

/// Append `pm` as one triangle surface of `mesh`. Godot treats clockwise triangles as front
/// faces, so the counter-clockwise `ProcMesh` winding is reversed here.
pub fn add_proc_surface(mesh: &mut Gd<ArrayMesh>, pm: &ProcMesh) {
    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();
    let mut uvs = PackedVector2Array::new();
    let mut uv2s = PackedVector2Array::new();
    let mut cols = PackedColorArray::new();
    let mut idx = PackedInt32Array::new();
    verts.resize(pm.positions.len());
    norms.resize(pm.positions.len());
    uvs.resize(pm.positions.len());
    uv2s.resize(pm.positions.len());
    cols.resize(pm.positions.len());
    {
        let v = verts.as_mut_slice();
        let n = norms.as_mut_slice();
        let u = uvs.as_mut_slice();
        let u2 = uv2s.as_mut_slice();
        let c = cols.as_mut_slice();
        for i in 0..pm.positions.len() {
            let p = pm.positions[i];
            let q = pm.normals[i];
            v[i] = Vector3::new(p[0], p[1], p[2]);
            n[i] = Vector3::new(q[0], q[1], q[2]);
            u[i] = Vector2::new(pm.uvs[i][0], pm.uvs[i][1]);
            u2[i] = Vector2::new(pm.uv2s[i][0], pm.uv2s[i][1]);
            let k = pm.colors[i];
            c[i] = Color::from_rgba(k[0], k[1], k[2], k[3]);
        }
    }
    idx.resize(pm.indices.len());
    {
        let d = idx.as_mut_slice();
        for t in 0..pm.indices.len() / 3 {
            d[3 * t] = pm.indices[3 * t] as i32;
            d[3 * t + 1] = pm.indices[3 * t + 2] as i32;
            d[3 * t + 2] = pm.indices[3 * t + 1] as i32;
        }
    }
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &cols.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &idx.to_variant());
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
}

/// Two-surface snail mesh: surface 0 = shell, surface 1 = soft body.
pub fn snail_array_mesh(species: i32) -> Gd<ArrayMesh> {
    let m = snail_model(species);
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &m.shell);
    add_proc_surface(&mut mesh, &m.body);
    mesh
}

/// A sheet of nori, 5 by 3.5 cm, laid over the rock around `at` (its middle, the origin of the
/// mesh): it rests on the high spots and sags between them without folding.
pub fn nori_mesh(rock: impl Fn([f32; 3]) -> f32, at: [f32; 3]) -> Gd<ArrayMesh> {
    const N: [usize; 2] = [40, 28];
    const STEP: f32 = 0.05 / 40.0;
    const RISE: f32 = 0.02;
    const DROP: f32 = 0.03;
    /// Clear of the drawn rock, which is a little rougher than the simulated one.
    const CLEAR: f32 = 0.0025;
    let w = N[0] + 1;
    let n = w * (N[1] + 1);
    let xz = |i: usize| {
        let out = |k: usize, n: usize| (k as f32 - 0.5 * n as f32) * STEP;
        [out(i % w, N[0]), out(i / w, N[1])]
    };
    let floor = |i: usize| {
        let [x, z] = xz(i);
        let mut y = RISE;
        while y > -DROP {
            let d = rock([at[0] + x, at[1] + y, at[2] + z]) - CLEAR;
            if d < 0.0002 {
                break;
            }
            y -= (0.5 * d).max(0.0003);
        }
        y.max(-DROP)
    };
    let floor: Vec<f32> = (0..n).map(floor).collect();
    let mut y = floor.clone();
    let around = |i: usize| {
        let (c, r) = (i % w, i / w);
        [
            if c > 0 { i - 1 } else { i },
            if c < N[0] { i + 1 } else { i },
            if r > 0 { i - w } else { i },
            if r < N[1] { i + w } else { i },
        ]
    };
    for _ in 0..60 {
        for i in 0..n {
            let nb = around(i).map(|k| y[k]);
            let steep = nb.iter().fold(f32::MIN, |a, b| a.max(*b)) - 1.1 * STEP;
            let mean = 0.25 * nb.iter().sum::<f32>();
            y[i] = floor[i].max(steep).max(0.5 * (y[i] + mean));
        }
    }
    let mut pm = ProcMesh::default();
    for i in 0..n {
        let [l, r, b, f] = around(i);
        let [x, z] = xz(i);
        let slope = |a: usize, b: usize, k: usize| (y[b] - y[a]) / (xz(b)[k] - xz(a)[k]);
        let g = Vector3::new(-slope(l, r, 0), 1.0, -slope(b, f, 1)).normalized();
        pm.positions.push([x, y[i], z]);
        pm.normals.push([g.x, g.y, g.z]);
        let uv = [(i % w) as f32 / N[0] as f32, (i / w) as f32 / N[1] as f32];
        pm.uvs.push(uv);
        pm.uv2s.push(uv);
        pm.colors.push([1.0; 4]);
        if i % w < N[0] && i / w < N[1] {
            let (a, b, c, d) = (i, i + 1, i + w, i + w + 1);
            pm.indices.extend([a, c, b, b, c, d].map(|k| k as u32));
        }
    }
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &pm);
    mesh
}

/// Egg masses of ceriths: one soft string each, 0.7 mm thick, glued down in tight zigzags. `at`
/// holds where each is, the normal of its ground, whether that is rock (else flat glass), and a
/// seed.
pub fn egg_strings_mesh(
    rock: impl Fn([f32; 3]) -> f32,
    at: &[([f32; 3], [f32; 3], bool, u32)],
) -> Gd<ArrayMesh> {
    const RADIUS: f32 = 0.00035;
    const SIDES: usize = 6;
    const PER_ROW: usize = 24;
    let mut pm = ProcMesh::default();
    for &(pos, normal, on_rock, seed) in at {
        let roll =
            |k: u32| (hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)) & 0xffff) as f32 / 65535.0;
        let up = normalize(normal);
        let aside = if up[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let u = normalize(cross(aside, up));
        let v = cross(up, u);
        let turn = (roll(1) - 0.5) * 1.6;
        let (sin, cos) = turn.sin_cos();
        let rows = 11 + (roll(2) * 7.0) as usize;
        let n = rows * PER_ROW;
        let line: Vec<[f32; 3]> = (0..=n)
            .map(|i| {
                let t = i as f32 / PER_ROW as f32;
                let row = t.floor() as u32;
                let f = t.fract();
                let half = |k: u32| 0.0035 + 0.0035 * roll(10 + k);
                let width = half(row) + (half(row + 1) - half(row)) * f;
                let swing = (std::f32::consts::PI * t).cos();
                // Rounded at the turns, straight between them
                let x = width * (1.5 * swing).clamp(-1.0, 1.0).mul_add(0.5, 0.5 * swing)
                    + 0.0010 * (t * 0.9 + 6.0 * roll(3)).sin();
                let y = (t - 0.5 * rows as f32) * 0.00095
                    + 0.00022 * (t * 5.1).sin()
                    + 0.0009 * (x / 0.006 + 6.0 * roll(4) + 0.35 * t).sin();
                let (a, b) = (x * cos - y * sin, x * sin + y * cos);
                let mut p = add(pos, add(scale3(u, a), scale3(v, b)));
                if on_rock {
                    // Down onto the rock, from a little above it
                    p = add(p, scale3(up, 0.006));
                    for _ in 0..40 {
                        p = add(
                            p,
                            scale3(up, -0.4 * (rock(p) - 1.2 * RADIUS).clamp(-0.002, 0.002)),
                        );
                    }
                } else {
                    p = add(p, scale3(up, 0.6 * RADIUS));
                }
                p
            })
            .collect();
        let base = pm.positions.len() as u32;
        for i in 0..=n {
            let ahead = normalize(sub(line[(i + 1).min(n)], line[i.max(1) - 1]));
            let side = normalize(cross(ahead, up));
            let top = cross(side, ahead);
            let end = (i.min(n - i) as f32 / 3.0).min(1.0).sqrt();
            for k in 0..SIDES {
                let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let normal = add(scale3(side, c), scale3(top, s));
                let q = add(line[i], scale3(normal, RADIUS * end));
                let uv = [i as f32 / PER_ROW as f32, k as f32 / SIDES as f32];
                pm.push_vertex(q, normal, uv, uv, [1.0; 4]);
            }
        }
        for i in 0..n as u32 {
            for k in 0..SIDES as u32 {
                let s = SIDES as u32;
                let (a, b) = (base + i * s + k, base + i * s + (k + 1) % s);
                pm.push_tri_oriented(a, b, a + s);
                pm.push_tri_oriented(b, b + s, a + s);
            }
        }
    }
    let mut mesh = ArrayMesh::new_gd();
    if !pm.indices.is_empty() {
        add_proc_surface(&mut mesh, &pm);
    }
    mesh
}

/// Pigment atlas texture (sRGB, mipmapped) for a species.
pub fn shell_texture(species: i32) -> Gd<ImageTexture> {
    let data = shell_atlas(species);
    let bytes = PackedByteArray::from(data.as_slice());
    let mut img = Image::create_from_data(
        SHELL_TEX_W as i32,
        (SHELL_TEX_H * SHELL_VARIANTS) as i32,
        false,
        Format::RGBA8,
        &bytes,
    )
    .expect("shell atlas image");
    img.generate_mipmaps();
    ImageTexture::create_from_image(&img).expect("shell atlas texture")
}

/// Fine render-only rock surface plus, per fine vertex, the simulation mesh vertex whose
/// ecology (CCA, algae, light...) it shows.
pub struct VisualRock {
    pub mesh: ProcMesh,
    pub coarse_vertex: Vec<u32>,
}

/// Build the visual rock for a baked aquascape (run off the main thread: ~1 s).
pub fn build_visual_rock(baked: &reef_procgen::BakedAquascape) -> VisualRock {
    use reef_kernels::PatchMaterial;
    use reef_procgen::visual_rock::{build_visual_rock_mesh, VisualRockOptions};
    let mesh = build_visual_rock_mesh(&baked.field, &VisualRockOptions::default());
    // Spatial hash of the simulation's live-rock vertices (6 mm buckets)
    let cell = 0.006f32;
    let key = |p: [f32; 3]| {
        (
            (p[0] / cell).floor() as i32,
            (p[1] / cell).floor() as i32,
            (p[2] / cell).floor() as i32,
        )
    };
    let mut is_rock = vec![false; baked.mesh.positions.len()];
    for (pi, q) in baked.mesh.quad_indices.iter().enumerate() {
        if PatchMaterial::from_u8(baked.patches.material[pi]) == PatchMaterial::LiveRock {
            for &v in q {
                is_rock[v as usize] = true;
            }
        }
    }
    let mut grid: std::collections::HashMap<(i32, i32, i32), Vec<u32>> =
        std::collections::HashMap::new();
    for (i, p) in baked.mesh.positions.iter().enumerate() {
        if is_rock[i] {
            grid.entry(key(*p)).or_default().push(i as u32);
        }
    }
    let coarse_vertex = mesh
        .positions
        .iter()
        .map(|p| {
            let (cx, cy, cz) = key(*p);
            let mut best = (f32::MAX, 0u32);
            for r in 1..=3 {
                for dz in -r..=r {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if let Some(list) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                                for &vi in list {
                                    let q = baked.mesh.positions[vi as usize];
                                    let d = (q[0] - p[0]).powi(2)
                                        + (q[1] - p[1]).powi(2)
                                        + (q[2] - p[2]).powi(2);
                                    if d < best.0 {
                                        best = (d, vi);
                                    }
                                }
                            }
                        }
                    }
                }
                if best.0 < f32::MAX {
                    break;
                }
            }
            best.1
        })
        .collect();
    VisualRock {
        mesh,
        coarse_vertex,
    }
}
