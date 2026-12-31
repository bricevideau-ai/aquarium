//! Bridge for the sand bed and hardware behind the glass, and for the cut through the reef.

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use reef_core::ReefWorld;
use reef_kernels::chem::{SP_H2S, SP_NO3, SP_O2};
use reef_kernels::idx_sand;
use reef_kernels::units::molar_mass;

use crate::paint::{beside, colormap_viridis, cross3, normalize3};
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
            (nz - 1, tank.depth_z - INSET_M, 1.0_f32),
            (0, INSET_M, -1.0_f32),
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
            (0, INSET_M, -1.0_f32),
            (nx - 1, tank.length_x - INSET_M, 1.0_f32),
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

        // The screens in the bed, seen edge on along all four panes: the one that carries the sand, and the one halfway
        // down that stops digging fishes
        let screen_col = SCREEN_COLOR;
        let hw_uv = Vector2::new(1.0, 0.5);
        let halfway = world.config.bed.screen_y();
        let screens = [
            Some((plenum_y, SCREEN_HALF_M)),
            halfway.map(|y| (y, WINDOW_HALF_M)),
        ];
        for (y, half) in screens.into_iter().flatten() {
            let (py0, py1) = (y - half, y + half);
            push_quad(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [0.0, py0, tank.depth_z - SCREEN_INSET_M],
                [tank.length_x, py0, tank.depth_z - SCREEN_INSET_M],
                [tank.length_x, py1, tank.depth_z - SCREEN_INSET_M],
                [0.0, py1, tank.depth_z - SCREEN_INSET_M],
                [0.0, 0.0, 1.0],
                screen_col,
                hw_uv,
            );
            push_quad(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                [tank.length_x - SCREEN_INSET_M, py0, 0.0],
                [tank.length_x - SCREEN_INSET_M, py0, tank.depth_z],
                [tank.length_x - SCREEN_INSET_M, py1, tank.depth_z],
                [tank.length_x - SCREEN_INSET_M, py1, 0.0],
                [1.0, 0.0, 0.0],
                screen_col,
                hw_uv,
            );
        }

        // Submersible pump housing + directional nozzle + mounting bracket
        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            let along = |m: f32| [p[0] + d[0] * m, p[1] + d[1] * m, p[2] + d[2] * m];
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                along(-pump_body::BACK_M),
                along(pump_body::FRONT_M),
                pump.nozzle_radius_m.max(pump_body::RADIUS_M),
                pump_body::COLOR,
                hw_uv,
            );
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                along(pump_body::FRONT_M),
                along(pump_body::NOZZLE_M),
                pump.nozzle_radius_m.max(pump_body::NOZZLE_RADIUS_M) * pump_body::OPENING,
                pump_body::NOZZLE_COLOR,
                hw_uv,
            );
            // Magnetic mount stem to the nearest pane
            let far = [tank.length_x, 0.0, tank.depth_z];
            let gap = |k: usize| p[k].min(far[k] - p[k]);
            let k = if gap(0) <= gap(2) { 0 } else { 2 };
            let mut body = p;
            body[k] -= d[k] * pump_body::STEM_AT_M;
            let mut wall = p;
            wall[k] = if p[k] < 0.5 * far[k] {
                pump_body::OFF_PANE_M
            } else {
                far[k] - pump_body::OFF_PANE_M
            };
            push_cylinder_uv(
                &mut verts,
                &mut norms,
                &mut colors,
                &mut uvs,
                wall,
                body,
                pump_body::STEM_RADIUS_M,
                pump_body::STEM_COLOR,
                hw_uv,
            );
        }

        // Submersible glass heater rod with warm amber coil glow tip when heating
        let hp = world.config.thermal.heater_pos;
        let heater_col = if world.thermal.heater_on {
            heater::ON_COLOR
        } else {
            heater::OFF_COLOR
        };
        push_cylinder_uv(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [
                hp[0],
                (hp[1] - heater::HALF_M).max(plenum_y + heater::OVER_PLENUM_M[0]),
                hp[2],
            ],
            [
                hp[0],
                (hp[1] + heater::HALF_M).min(tank.water_surface_y - heater::UNDER_WATER_M),
                hp[2],
            ],
            heater::RADIUS_M,
            heater::ROD_COLOR,
            hw_uv,
        );
        push_cylinder_uv(
            &mut verts,
            &mut norms,
            &mut colors,
            &mut uvs,
            [
                hp[0],
                (hp[1] - heater::COIL_M[0]).max(plenum_y + heater::OVER_PLENUM_M[1]),
                hp[2],
            ],
            [
                hp[0],
                (hp[1] - heater::COIL_M[1]).max(plenum_y + heater::OVER_PLENUM_M[2]),
                hp[2],
            ],
            heater::COIL_RADIUS_M,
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

/// The sides of the plenum are drawn this far inside the glass (m).
const INSET_M: f32 = 0.001;
/// The screen between plenum and sand: colour, half its thickness and distance from the glass (m).
pub(crate) const SCREEN_COLOR: Color = Color::from_rgb(0.24, 0.30, 0.36);
const SCREEN_HALF_M: f32 = 0.0018;
/// The same of the window screen halfway down in the sand.
pub(crate) const WINDOW_HALF_M: f32 = 0.0005;
const SCREEN_INSET_M: f32 = 0.0004;
const CYLINDER_SIDES: usize = 12;
/// Diffusivities are shown in 1e-9 m^2/s.
const NM2_PER_M2: f32 = 1e9;

/// The housing of a pump around the point where its jet starts, by eye (m, along the jet; linear RGB).
mod pump_body {
    use godot::prelude::Color;
    pub const BACK_M: f32 = 0.028;
    pub const FRONT_M: f32 = 0.015;
    /// End of the nozzle.
    pub const NOZZLE_M: f32 = 0.022;
    /// Least radius of the housing and of the nozzle, whose opening is this share of it.
    pub const RADIUS_M: f32 = 0.015;
    pub const NOZZLE_RADIUS_M: f32 = 0.013;
    pub const OPENING: f32 = 0.86;
    /// The magnetic mount: a stem from here on the housing to this far from the pane.
    pub const STEM_AT_M: f32 = 0.015;
    pub const STEM_RADIUS_M: f32 = 0.006;
    pub const OFF_PANE_M: f32 = 0.002;
    pub const COLOR: Color = Color::from_rgb(0.11, 0.13, 0.16);
    pub const NOZZLE_COLOR: Color = Color::from_rgb(0.18, 0.72, 0.88);
    pub const STEM_COLOR: Color = Color::from_rgb(0.08, 0.09, 0.11);
}

/// The heater, a glass rod 16 cm long, by eye (m; linear RGB).
mod heater {
    use godot::prelude::Color;
    pub const HALF_M: f32 = 0.08;
    pub const RADIUS_M: f32 = 0.009;
    /// The coil shows from here to here below its middle, a hair outside the glass.
    pub const COIL_M: [f32; 2] = [0.055, 0.015];
    pub const COIL_RADIUS_M: f32 = 0.0096;
    /// In a low tank: least height over the screen of the end of the rod and the two ends of the coil, and depth of
    /// its top under the water.
    pub const OVER_PLENUM_M: [f32; 3] = [0.10, 0.11, 0.14];
    pub const UNDER_WATER_M: f32 = 0.01;
    pub const ROD_COLOR: Color = Color::from_rgb(0.12, 0.13, 0.15);
    pub const ON_COLOR: Color = Color::from_rgb(0.75, 0.28, 0.12);
    pub const OFF_COLOR: Color = Color::from_rgb(0.14, 0.16, 0.19);
}

/// Ends of the colour scales of the sand views. `godot/scripts/overlay_legend.gd` must say the same.
mod view {
    pub const O2_MG_L: f32 = 7.0;
    /// Lowest pH, and how far the scale reaches above it.
    pub const PH: [f32; 2] = [7.1, 1.2];
    pub const NO3_MG_L: f32 = 15.0;
    /// 1e-9 m^2/s.
    pub const MIXING: f32 = 5.0;
    /// Natural look: sand with this much oxygen has its full colour.
    pub const OXIC_MG_L: f32 = 6.5;
    /// The water of the plenum darkens from this much sulfide (mg/L) over the next so many, at most by this share.
    pub const PLENUM_H2S_MG_L: [f32; 2] = [0.3, 1.5];
    pub const PLENUM_DARKEST: f32 = 0.8;
    pub const PLENUM_COLOR: [f32; 3] = [0.012, 0.052, 0.105];
}

/// How black sulfide (mg/L) stains the sand, 0 to 0.92: iron sulfide shows from some 0.5 mg/L on, by eye.
pub(crate) fn sulfide_stain(h2s_mg_l: f32) -> f32 {
    const FROM_MG_L: f32 = 0.50;
    const OVER_MG_L: f32 = 2.2;
    const BLACKEST: f32 = 0.92;
    ((h2s_mg_l - FROM_MG_L).max(0.0) / OVER_MG_L).clamp(0.0, BLACKEST)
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
        5 => [sc.bioturbation_diff[sidx] * NM2_PER_M2, 0.0],
        _ => [o2_mg(), h2s_mg()],
    }
}

/// Colour of a [`sand_view_value`] in layer `k` (0 = plenum) of `n_layers`.
fn sand_view_color(v: [f32; 2], bed_mode: i32, k: usize, n_layers: usize) -> Color {
    match bed_mode {
        1 => colormap_viridis((v[0] / view::O2_MG_L).clamp(0.0, 1.0)),
        2 => colormap_viridis(((v[0] - view::PH[0]) / view::PH[1]).clamp(0.0, 1.0)),
        3 => colormap_viridis((v[0] / view::NO3_MG_L).clamp(0.0, 1.0)),
        4 => {
            let [lo, hi] = H2S_VIEW_RANGE_MG_L;
            colormap_viridis((v[0].max(lo) / lo).ln() / (hi / lo).ln())
        }
        5 => colormap_viridis((v[0] / view::MIXING).clamp(0.0, 1.0)),
        _ if k == 0 => {
            let s_dark = 1.0
                - ((v[1] - view::PLENUM_H2S_MG_L[0]).max(0.0) / view::PLENUM_H2S_MG_L[1])
                    .clamp(0.0, view::PLENUM_DARKEST);
            let [r, g, b] = view::PLENUM_COLOR.map(|c| c * s_dark);
            Color::from_rgb(r, g, b)
        }
        _ => {
            // Pass (ox_frac, h2s_stain, depth_frac) directly to sand_cutaway.gdshader
            // so polydisperse biogenic coral rubble renders at full procedural fidelity!
            let ox = (v[0] / view::OXIC_MG_L).clamp(0.0, 1.0);
            let stain = sulfide_stain(v[1]);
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
    let u = normalize3(cross3(axis, beside(axis)));
    let v = cross3(axis, u);
    let segs = CYLINDER_SIDES;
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
