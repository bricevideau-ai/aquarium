//! Conversion of the render-only procedural generators in `reef_procgen` (shells, snail
//! bodies, visual rock remesh) into Godot resources, with per-process caches since the meshes
//! and pigment atlases only depend on their species presets.

use std::sync::OnceLock;

use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Image, ImageTexture};
use godot::prelude::*;

use reef_procgen::proc_mesh::ProcMesh;
use reef_procgen::shell::shell_albedo_atlas;
use reef_procgen::snail::{cerith_snail, trochus_snail, SnailModel};

/// Pigment atlas layout: individuals stacked vertically.
pub const SHELL_TEX_W: usize = 256;
pub const SHELL_TEX_H: usize = 512;
pub const SHELL_VARIANTS: usize = 4;

/// Species index used by the Godot side: 0 = Trochus, 1 = Cerith.
fn snail_model(species: i32) -> &'static SnailModel {
    static TROCHUS: OnceLock<SnailModel> = OnceLock::new();
    static CERITH: OnceLock<SnailModel> = OnceLock::new();
    if species == 1 {
        CERITH.get_or_init(cerith_snail)
    } else {
        TROCHUS.get_or_init(trochus_snail)
    }
}

fn shell_atlas(species: i32) -> &'static Vec<u8> {
    static TROCHUS: OnceLock<Vec<u8>> = OnceLock::new();
    static CERITH: OnceLock<Vec<u8>> = OnceLock::new();
    let cell = if species == 1 { &CERITH } else { &TROCHUS };
    cell.get_or_init(|| {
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
