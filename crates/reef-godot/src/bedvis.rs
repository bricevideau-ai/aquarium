//! Bridge for the sand bed and hardware behind the glass, and for the cut through the reef.

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use reef_core::ReefWorld;
use reef_kernels::chem::{SP_H2S, SP_NO3, SP_O2};
use reef_kernels::idx_sand;
use reef_kernels::units::molar_mass;

use crate::paint::{colormap_viridis, cross3, normalize3};
use crate::{sandvis, section, ReefController};

/// Ends of the logarithmic H2S colour scale (mg/L). Traces and sulfidic pockets differ by
/// decades: on a linear scale nearly the whole bed looks sulfide-free.
const H2S_VIEW_RANGE_MG_L: [f32; 2] = [0.01, 10.0];
#[godot_api(secondary)]
impl ReefController {
    /// Build the cutaway Jaubert sand bed + plenum skirt with smooth vertical interpolation
    /// and UV `(is_plenum_or_hardware, depth_frac)` for coarse granular aragonite PBR shading.
    #[func]
    fn build_tank_hardware_and_bed_mesh(&self, bed_mode: i32) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };

        let tank = world.config.dimensions;
        let sd = world.sand_chem.dims;
        let nx = sd.nx as usize;
        let nz = sd.nz as usize;
        let n_layers = sd.total_layers();
        let dx = sd.dx_horiz;
        let plenum_y = sd.plenum_height;
        let field = &world.baked.field;

        let mut verts = PackedVector3Array::new();
        let mut norms = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let mut uvs = PackedVector2Array::new();
        let mut uv2s = PackedVector2Array::new();

        let cell_color = |ix: usize, k: usize, iz: usize| -> Color {
            let v = sand_view_value(world, bed_mode, idx_sand(ix, k, iz, nx, nz));
            sand_view_color(v, bed_mode, k, n_layers)
        };

        let layer_y = |x: f32, z: f32, k: usize| -> (f32, f32) {
            let ys = field.sand_height(x, z);
            if k == 0 {
                (0.0, plenum_y)
            } else {
                let f0 = (k - 1) as f32 / sd.n_sand_layers as f32;
                let f1 = k as f32 / sd.n_sand_layers as f32;
                (
                    plenum_y + f0 * (ys - plenum_y),
                    plenum_y + f1 * (ys - plenum_y),
                )
            }
        };

        let push_quad = |verts: &mut PackedVector3Array,
                         norms: &mut PackedVector3Array,
                         colors: &mut PackedColorArray,
                         uvs: &mut PackedVector2Array,
                         p0: [f32; 3],
                         p1: [f32; 3],
                         p2: [f32; 3],
                         p3: [f32; 3],
                         n: [f32; 3],
                         c: Color,
                         uv_tag: Vector2| {
            for p in [p0, p1, p2, p0, p2, p3] {
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));
                colors.push(c);
                uvs.push(uv_tag);
            }
        };

        // The sand behind the glass, slice by slice from the live wall record (drawn first so
        // `UV2` lines up with its vertices; everything after gets zeros)
        let chem_at = |x: f32, y: f32, z: f32| -> Color {
            let ix = ((x / dx) as usize).min(nx - 1);
            let iz = ((z / dx) as usize).min(nz - 1);
            let ys = field.sand_height(x, z);
            let frac = ((y - plenum_y) / (ys - plenum_y).max(1e-3)).clamp(0.0, 0.999);
            let k = 1 + (frac * sd.n_sand_layers as f32) as usize;
            cell_color(ix, k.min(n_layers - 1), iz)
        };
        sandvis::push_wall_strata(
            world,
            bed_mode,
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            &mut uv2s,
            &chem_at,
        );

        // uv.x tag: 0.0 = coarse aragonite sand, 0.5 = plenum water void, 1.0 = hardware/screen
        for &(iz, z, nz_dir) in &[
            (nz - 1, tank.depth_z - 0.001, 1.0_f32),
            (0, 0.001, -1.0_f32),
        ] {
            for k in 0..1 {
                let uv_tag =
                    Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for ix in 0..nx {
                    let x0 = ix as f32 * dx;
                    let x1 = ((ix + 1) as f32 * dx).min(tank.length_x);
                    let (y0a, y0b) = layer_y(x0, z, k);
                    let (y1a, y1b) = layer_y(x1, z, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts,
                        &mut norms,
                        &mut colors,
                        &mut uvs,
                        [x0, y0a, z],
                        [x1, y1a, z],
                        [x1, y1b, z],
                        [x0, y0b, z],
                        [0.0, 0.0, nz_dir],
                        c,
                        uv_tag,
                    );
                }
            }
        }

        for &(ix, x, nx_dir) in &[
            (0, 0.001, -1.0_f32),
            (nx - 1, tank.length_x - 0.001, 1.0_f32),
        ] {
            for k in 0..1 {
                let uv_tag =
                    Vector2::new(if k == 0 { 0.5 } else { 0.0 }, k as f32 / n_layers as f32);
                for iz in 0..nz {
                    let z0 = iz as f32 * dx;
                    let z1 = ((iz + 1) as f32 * dx).min(tank.depth_z);
                    let (y0a, y0b) = layer_y(x, z0, k);
                    let (y1a, y1b) = layer_y(x, z1, k);
                    let c = cell_color(ix, k, iz);
                    push_quad(
                        &mut verts,
                        &mut norms,
                        &mut colors,
                        &mut uvs,
                        [x, y0a, z0],
                        [x, y1a, z1],
                        [x, y1b, z1],
                        [x, y0b, z0],
                        [nx_dir, 0.0, 0.0],
                        c,
                        uv_tag,
                    );
                }
            }
        }

        // Fiberglass mesh screen divider accent line at Y = plenum_y on all 4 sides
        let screen_col = Color::from_rgb(0.24, 0.30, 0.36);
        let py0 = plenum_y - 0.0018;
        let py1 = plenum_y + 0.0018;
        let hw_uv = Vector2::new(1.0, 0.5);
        push_quad(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [0.0, py0, tank.depth_z - 0.0004],
            [tank.length_x, py0, tank.depth_z - 0.0004],
            [tank.length_x, py1, tank.depth_z - 0.0004],
            [0.0, py1, tank.depth_z - 0.0004],
            [0.0, 0.0, 1.0],
            screen_col,
            hw_uv,
        );
        push_quad(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [tank.length_x - 0.0004, py0, 0.0],
            [tank.length_x - 0.0004, py0, tank.depth_z],
            [tank.length_x - 0.0004, py1, tank.depth_z],
            [tank.length_x - 0.0004, py1, 0.0],
            [1.0, 0.0, 0.0],
            screen_col,
            hw_uv,
        );

        // Submersible pump housing + directional nozzle + mounting bracket
        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [
                    p[0] - d[0] * 0.028,
                    p[1] - d[1] * 0.028,
                    p[2] - d[2] * 0.028,
                ],
                [
                    p[0] + d[0] * 0.015,
                    p[1] + d[1] * 0.015,
                    p[2] + d[2] * 0.015,
                ],
                pump.nozzle_radius_m.max(0.015),
                Color::from_rgb(0.11, 0.13, 0.16),
                hw_uv,
            );
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [
                    p[0] + d[0] * 0.015,
                    p[1] + d[1] * 0.015,
                    p[2] + d[2] * 0.015,
                ],
                [
                    p[0] + d[0] * 0.022,
                    p[1] + d[1] * 0.022,
                    p[2] + d[2] * 0.022,
                ],
                pump.nozzle_radius_m.max(0.013) * 0.86,
                Color::from_rgb(0.18, 0.72, 0.88),
                hw_uv,
            );
            // Magnetic mount stem to the nearest pane
            let far = [tank.length_x, 0.0, tank.depth_z];
            let gap = |k: usize| p[k].min(far[k] - p[k]);
            let k = if gap(0) <= gap(2) { 0 } else { 2 };
            let mut body = p;
            body[k] -= d[k] * 0.015;
            let mut wall = p;
            wall[k] = if p[k] < 0.5 * far[k] {
                0.002
            } else {
                far[k] - 0.002
            };
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                wall,
                body,
                0.006,
                Color::from_rgb(0.08, 0.09, 0.11),
                hw_uv,
            );
        }

        // Submersible glass heater rod with warm amber coil glow tip when heating
        let hp = world.config.thermal.heater_pos;
        let heater_col = if world.thermal.heater_on {
            Color::from_rgb(0.75, 0.28, 0.12)
        } else {
            Color::from_rgb(0.14, 0.16, 0.19)
        };
        push_cylinder_uv(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [hp[0], (hp[1] - 0.08).max(plenum_y + 0.10), hp[2]],
            [
                hp[0],
                (hp[1] + 0.08).min(tank.water_surface_y - 0.01),
                hp[2],
            ],
            0.009,
            Color::from_rgb(0.12, 0.13, 0.15),
            hw_uv,
        );
        push_cylinder_uv(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [hp[0], (hp[1] - 0.055).max(plenum_y + 0.11), hp[2]],
            [hp[0], (hp[1] - 0.015).max(plenum_y + 0.14), hp[2]],
            0.0096,
            heater_col,
            hw_uv,
        );

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
        while uv2s.len() < verts.len() {
            uv2s.push(Vector2::ZERO);
        }
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }

    /// Cut face of the sand and plenum on a vertical section plane at `pos_m` (z when `along_x`,
    /// else x), in the sand view `bed_mode`. `sign` (+1 / -1) is the side that was cut away.
    #[func]
    fn build_section_sand_mesh(
        &self,
        bed_mode: i32,
        along_x: bool,
        pos_m: f32,
        sign: f32,
    ) -> Gd<ArrayMesh> {
        let Some(world) = self.sim.view.as_ref() else {
            return ArrayMesh::new_gd();
        };
        let plane = section::SectionPlane {
            along_x,
            pos: pos_m,
            sign,
        };
        let sd = world.sand_chem.dims;
        let (nx, nz) = (sd.nx as usize, sd.nz as usize);
        let n_layers = sd.total_layers();
        let field = &world.baked.field;
        // Values are blended between sand cell centres, then coloured
        let blend = |x: f32, z: f32, layers: [(usize, f32); 2]| -> [f32; 2] {
            let axis = |v: f32, n: usize| {
                let f = (v / sd.dx_horiz - 0.5).clamp(0.0, (n - 1) as f32);
                let i = (f as usize).min(n.saturating_sub(2));
                [
                    (i, 1.0 - (f - i as f32)),
                    ((i + 1).min(n - 1), f - i as f32),
                ]
            };
            let mut v = [0.0f32; 2];
            for (iz, wz) in axis(z, nz) {
                for (ix, wx) in axis(x, nx) {
                    for (k, wk) in layers {
                        let c = sand_view_value(world, bed_mode, idx_sand(ix, k, iz, nx, nz));
                        v[0] += c[0] * wx * wz * wk;
                        v[1] += c[1] * wx * wz * wk;
                    }
                }
            }
            v
        };
        let sand_color = |x: f32, y: f32, z: f32| -> Color {
            let ys = field.sand_height(x, z);
            let frac = (y - sd.plenum_height) / (ys - sd.plenum_height).max(1e-3);
            let n = sd.n_sand_layers as usize;
            let f = (frac * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let k = (f as usize).min(n.saturating_sub(2));
            let t = f - k as f32;
            let v = blend(x, z, [(k + 1, 1.0 - t), ((k + 2).min(n_layers - 1), t)]);
            sand_view_color(v, bed_mode, k + 1, n_layers)
        };
        let plenum_color = |x: f32, z: f32| -> Color {
            sand_view_color(blend(x, z, [(0, 1.0), (0, 0.0)]), bed_mode, 0, n_layers)
        };
        section::sand_face(world, &plane, bed_mode, &sand_color, &plenum_color)
    }

    /// Cut face of the rock on the same plane. Empty until the fine visual rock is ready.
    #[func]
    fn build_section_rock_mesh(&self, along_x: bool, pos_m: f32, sign: f32) -> Gd<ArrayMesh> {
        let (Some(world), Some(rock)) = (self.sim.view.as_ref(), self.visual_rock.as_ref()) else {
            return ArrayMesh::new_gd();
        };
        let plane = section::SectionPlane {
            along_x,
            pos: pos_m,
            sign,
        };
        section::rock_face(world, &rock.mesh, &plane)
    }
}

/// What the sand view `bed_mode` shows of sand cell `sidx`: the overlay's value (mg/L, pH or
/// 1e-9 m^2/s), or `(O2, H2S)` in mg/L for the natural look.
fn sand_view_value(world: &ReefWorld, bed_mode: i32, sidx: usize) -> [f32; 2] {
    let sc = &world.sand_chem;
    let o2_mg = || sc.species_slice(SP_O2)[sidx] * molar_mass::O2;
    let h2s_mg = || sc.species_slice(SP_H2S)[sidx] * molar_mass::H2S;
    match bed_mode {
        1 => [o2_mg(), 0.0],
        2 => [sc.ph[sidx], 0.0],
        3 => [sc.species_slice(SP_NO3)[sidx] * molar_mass::NO3, 0.0],
        4 => [h2s_mg(), 0.0],
        5 => [sc.bioturbation_diff[sidx] * 1e9, 0.0],
        _ => [o2_mg(), h2s_mg()],
    }
}

/// Colour of a [`sand_view_value`] in layer `k` (0 = plenum) of `n_layers`.
fn sand_view_color(v: [f32; 2], bed_mode: i32, k: usize, n_layers: usize) -> Color {
    match bed_mode {
        1 => colormap_viridis((v[0] / 7.0).clamp(0.0, 1.0)),
        2 => colormap_viridis(((v[0] - 7.1) / 1.2).clamp(0.0, 1.0)),
        3 => colormap_viridis((v[0] / 15.0).clamp(0.0, 1.0)),
        4 => {
            let [lo, hi] = H2S_VIEW_RANGE_MG_L;
            colormap_viridis((v[0].max(lo) / lo).ln() / (hi / lo).ln())
        }
        5 => colormap_viridis((v[0] / 5.0).clamp(0.0, 1.0)),
        _ if k == 0 => {
            let s_dark = 1.0 - ((v[1] - 0.3).max(0.0) / 1.5).clamp(0.0, 0.8);
            Color::from_rgb(0.012 * s_dark, 0.052 * s_dark, 0.105 * s_dark)
        }
        _ => {
            // Pass (ox_frac, h2s_stain, depth_frac) directly to sand_cutaway.gdshader
            // so polydisperse biogenic coral rubble renders at full procedural fidelity!
            let ox = (v[0] / 6.5).clamp(0.0, 1.0);
            let stain = ((v[1] - 0.50).max(0.0) / 2.2).clamp(0.0, 0.92);
            Color::from_rgb(ox, stain, 1.0 - (k as f32 / n_layers.max(1) as f32))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_cylinder_uv(
    verts: &mut PackedVector3Array,
    norms: &mut PackedVector3Array,
    colors: &mut PackedColorArray,
    uvs: &mut PackedVector2Array,
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    col: Color,
    uv_tag: Vector2,
) {
    let axis = normalize3([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let up = if axis[1].abs() < 0.85 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = normalize3(cross3(axis, up));
    let v = cross3(axis, u);
    let segs = 12usize;
    for i in 0..segs {
        let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
        let n0 = [
            u[0] * a0.cos() + v[0] * a0.sin(),
            u[1] * a0.cos() + v[1] * a0.sin(),
            u[2] * a0.cos() + v[2] * a0.sin(),
        ];
        let n1 = [
            u[0] * a1.cos() + v[0] * a1.sin(),
            u[1] * a1.cos() + v[1] * a1.sin(),
            u[2] * a1.cos() + v[2] * a1.sin(),
        ];
        let p00 = [
            a[0] + n0[0] * radius,
            a[1] + n0[1] * radius,
            a[2] + n0[2] * radius,
        ];
        let p10 = [
            a[0] + n1[0] * radius,
            a[1] + n1[1] * radius,
            a[2] + n1[2] * radius,
        ];
        let p11 = [
            b[0] + n1[0] * radius,
            b[1] + n1[1] * radius,
            b[2] + n1[2] * radius,
        ];
        let p01 = [
            b[0] + n0[0] * radius,
            b[1] + n0[1] * radius,
            b[2] + n0[2] * radius,
        ];
        for (p, n) in [
            (p00, n0),
            (p10, n1),
            (p11, n1),
            (p00, n0),
            (p11, n1),
            (p01, n0),
        ] {
            verts.push(Vector3::new(p[0], p[1], p[2]));
            norms.push(Vector3::new(n[0], n[1], n[2]));
            colors.push(col);
            uvs.push(uv_tag);
        }
    }
}
