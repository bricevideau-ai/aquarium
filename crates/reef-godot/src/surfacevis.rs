//! Bridge for the rock, sand and back glass, with their crusts, algae or an overlay.

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use reef_core::{CCA_BURGUNDY, CCA_PINK, CCA_PURPLE};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::PatchMaterial;
use reef_vis::build_field_registry;

use crate::paint::{colormap_viridis, to_byte, FINE_ROCK, MATERIALS};
use crate::{plantvis, procvis, sandvis, urchinvis, ReefController};
/// Light (umol photons/m^2/s) that the shaders take as full.
const BRIGHT_PAR: f32 = 210.0;
/// Detritus (g/m^2) that covers the ground.
pub(crate) const COVERING_G_M2: f32 = 3.0;
/// Where trails take nearly all of a patch of glass, its cover is not raised by more than 1 over this.
const LEAST_LEFT: f32 = 0.15;

#[godot_api(secondary)]
impl ReefController {
    /// Build the live rock, sand top, and back-glass `ArrayMesh` with rich shader channels:
    /// - `COLOR`: smooth vertex-blended albedo (Natural + live 3-morphotype CCA) or Viridis overlay
    /// - `UV`: `(material_id / 5.0, cca_total)` for procedural triplanar limestone/sand/CCA PBR shading
    /// - `UV2`: `(peak_par / 210, cca_health)` for shadow-masked underwater caustics & bleaching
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
                1.0 / (1.0 - t.share(patches.pos_x[i], patches.pos_y[i])).max(LEAST_LEFT)
            }
            _ => 1.0,
        };

        for p_idx in 0..n_p {
            let k = undo(p_idx);
            patch_cca[p_idx] = (world.cca.total_cover[p_idx] * k).clamp(0.0, 1.0);
            patch_par_n[p_idx] = (world.light.peak_patch_par[p_idx] / BRIGHT_PAR).clamp(0.0, 1.5);
            patch_health[p_idx] = world.cca.health[p_idx].clamp(0.0, 1.0);
            patch_eco[p_idx] = [
                (diat_s[p_idx] * k).clamp(0.0, 1.0),
                (turf_s[p_idx] * k).clamp(0.0, 1.0),
                (cyano_s[p_idx] * k).clamp(0.0, 1.0),
                (world.ecology.detritus_g_m2[p_idx] / COVERING_G_M2).clamp(0.0, 1.0),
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

        // Filled as Rust arrays: a push into one of Godot's costs a call into the engine, and there are millions
        let mut verts: Vec<Vector3> = Vec::new();
        let mut norms: Vec<Vector3> = Vec::new();
        let mut colors: Vec<Color> = Vec::new();
        let mut uvs: Vec<Vector2> = Vec::new();
        let mut uv2s: Vec<Vector2> = Vec::new();
        let mut custom0: Vec<u8> = Vec::new();
        // Cavity occlusion of the fine visual rock (CUSTOM1.r); 1 for everything else
        let mut custom1: Vec<u8> = Vec::new();
        let mut corners: Vec<i32> = Vec::new();

        for (p_idx, q) in sm.quad_indices.iter().enumerate() {
            let mat = PatchMaterial::from_u8(patches.material[p_idx]);
            match mat {
                PatchMaterial::GlassFront
                | PatchMaterial::GlassLeft
                | PatchMaterial::GlassRight => {
                    continue;
                }
                PatchMaterial::GlassBack if !show_back_glass => continue,
                // A draft of other rockwork is shown instead
                PatchMaterial::LiveRock if self.draft.shown => continue,
                // Drawn from the live sand heightfield below
                PatchMaterial::SandTop => continue,
                // Drawn from the fine visual rock below once it is ready
                PatchMaterial::LiveRock if visual.is_some() => continue,
                _ => {}
            }

            let mat_norm = (mat as u8) as f32 / MATERIALS;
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
                custom0.extend(eco4.map(to_byte));
                custom1.extend([255; 4]);
            }
        }

        corners.extend(0..verts.len() as i32);
        if let Some(vr) = visual.as_ref().filter(|_| !self.draft.shown) {
            // Fine eroded rock: the material code tells the shader the geometry already carries
            // the relief (no vertex displacement).
            let mat_code = FINE_ROCK / MATERIALS;
            let first = verts.len() as i32;
            for (vi, p) in vr.mesh.positions.iter().enumerate() {
                let n = vr.mesh.normals[vi];
                let u = vr.coarse_vertex[vi] as usize;
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));
                let c = v_col[u];
                colors.push(Color::from_rgb(c[0], c[1], c[2]));
                uvs.push(Vector2::new(mat_code, v_cca[u]));
                uv2s.push(Vector2::new(v_par[u], v_hlth[u]));
                custom0.extend(v_eco[u].map(to_byte));
                custom1.extend([to_byte(vr.mesh.colors[vi][0]), 0, 0, 255]);
            }
            // Godot front faces are clockwise
            for t in vr.mesh.indices.chunks_exact(3) {
                corners.extend([t[0], t[2], t[1]].map(|i| first + i as i32));
            }
        }

        if !verts.is_empty() {
            let mut arrays = VarArray::new();
            arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
            arrays.set(
                ArrayType::VERTEX.ord() as usize,
                &PackedVector3Array::from(verts.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::NORMAL.ord() as usize,
                &PackedVector3Array::from(norms.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::COLOR.ord() as usize,
                &PackedColorArray::from(colors.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::TEX_UV.ord() as usize,
                &PackedVector2Array::from(uvs.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::TEX_UV2.ord() as usize,
                &PackedVector2Array::from(uv2s.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::CUSTOM0.ord() as usize,
                &PackedByteArray::from(custom0.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::CUSTOM1.ord() as usize,
                &PackedByteArray::from(custom1.as_slice()).to_variant(),
            );
            arrays.set(
                ArrayType::INDEX.ord() as usize,
                &PackedInt32Array::from(corners.as_slice()).to_variant(),
            );
            let custom_flags = ArrayFormat::from_ord(
                ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord())
                    | ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64)
                        << ArrayFormat::CUSTOM1_SHIFT.ord()),
            );
            mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
                .flags(custom_flags)
                .done();
        }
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
}

impl ReefController {
    /// Re-extract the fine visual rock for the current tank on a helper thread.
    pub(crate) fn start_visual_rock(&mut self) {
        self.visual_rock = None;
        self.mesh_visual_rock();
    }

    /// Mesh it again if a goby has begun to dig below it since. The old one is drawn until that is ready.
    pub(crate) fn follow_burrow(&mut self) {
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        let bared = world.fishes.burrows().map(|b| b.bared());
        if !bared.eq(self.rock_bared.iter().copied())
            && self.visual_rock_rx.is_none()
            && self.visual_rock.is_some()
        {
            self.mesh_visual_rock();
        }
    }

    fn mesh_visual_rock(&mut self) {
        self.visual_rock_rx = None;
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        let baked = world.baked.clone();
        let bared: Vec<_> = world.fishes.burrows().map(|b| b.bared()).collect();
        self.rock_bared = bared.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(procvis::build_visual_rock(&baked, bared));
        });
        self.visual_rock_rx = Some(rx);
    }
}
