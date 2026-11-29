//! Thin `gdext` bridge connecting `reef-core` + `reef-vis` to Godot 4.

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Node};
use godot::prelude::*;

use reef_core::{FlowSolveOptions, LightSolveOptions, PumpConfig, ReefWorld, TankConfig};
use reef_kernels::{idx_3d, CellKind, PatchMaterial};
use reef_procgen::AquascapePreset;
use reef_vis::{build_field_registry, export_vtk_bundle};

struct AquariumExtension;

#[gdextension]
unsafe impl ExtensionLibrary for AquariumExtension {}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct ReefController {
    base: Base<Node>,
    world: Option<ReefWorld>,
}

#[godot_api]
impl INode for ReefController {
    fn init(base: Base<Node>) -> Self {
        Self { base, world: None }
    }
}

#[godot_api]
impl ReefController {
    /// Bake a procedural Jaubert reef tank and solve Phase 1 flow & 5-band spectral PAR.
    /// `preset_idx`: 0 = CentralBommie, 1 = TwinIslandCanyon, 2 = ReefSlopeLedge.
    #[func]
    fn build_tank(&mut self, preset_idx: i32, seed: i64, flow_lph: f32) -> GString {
        let preset = match preset_idx {
            1 => AquascapePreset::TwinIslandCanyon,
            2 => AquascapePreset::ReefSlopeLedge,
            _ => AquascapePreset::CentralBommie,
        };
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        cfg.aquascape.seed = seed.max(0) as u64;
        cfg.pumps = vec![PumpConfig {
            flow_rate_lph: flow_lph.clamp(0.0, 3000.0),
            ..PumpConfig::default_jaubert_nano()
        }];

        let flow_opts = FlowSolveOptions {
            warmup_steps: 500,
            average_steps: 120,
            ..Default::default()
        };
        let light_opts = LightSolveOptions {
            direct_samples: 16,
            bounce_samples: 20,
            volume_samples: 6,
            ..Default::default()
        };

        let world = ReefWorld::build(cfg, flow_opts, light_opts);
        let summary = format!(
            "Preset: {:?} | Seed: {} | Flow: {:.0} L/h\nOpen Sand: {:.1}% | Patches: {} | Rock PAR: {:.1} | Sand PAR: {:.1}\nMean Flow: {:.3} m/s | Max: {:.3} m/s | Bed dP std: {:.3} Pa",
            preset,
            seed,
            flow_lph,
            world.baked.total_open_sand_fraction * 100.0,
            world.baked.patches.len(),
            world.light.mean_rock_par,
            world.light.mean_sand_par,
            world.flow.mean_speed_ms,
            world.flow.max_speed_ms,
            world.flow.bed_pressure_std_pa,
        );
        self.world = Some(world);
        GString::from(&summary)
    }

    /// Advance the decoupled slow simulation by `minutes` simulated minutes.
    #[func]
    fn step_minutes(&mut self, minutes: f32) -> GString {
        let Some(world) = self.world.as_mut() else {
            return GString::from("No tank initialized");
        };
        let t = world.step_seconds((minutes * 60.0).max(1.0));
        let line = format!(
            "Sim: {:.2} h (Clock {:05.2}h) | Temp: {:.2} C (Plenum {:.2} C) | Heater: {} ({:.0}%)\nEvap: {:.0} mL/day | Light: {:.0}% | Salinity: {:.2} ppt",
            t.sim_time_s / 3600.0,
            t.hour_of_day,
            t.mean_water_temp_c,
            t.mean_plenum_temp_c,
            if t.heater_on { "ON" } else { "OFF" },
            t.heater_duty_cycle * 100.0,
            t.evap_rate_ml_per_day,
            t.light_multiplier * 100.0,
            t.salinity_ppt,
        );
        GString::from(&line)
    }

    /// Build a colored `ArrayMesh` for live rock, sand top, and optional glass patches.
    /// `overlay_mode`:
    /// - 0: Natural (limestone rock + white aragonite sand)
    /// - 1: Peak PAR (`umol/m^2/s`)
    /// - 2: Blue:Red Spectral Ratio
    /// - 3: Near-Wall Flow Speed (`m/s`)
    /// - 4: Wall Shear Stress (`Pa`, log scale)
    /// - 5: Diffusive Boundary Layer thickness (`mm`)
    #[func]
    fn build_surface_mesh(&self, overlay_mode: i32, show_back_glass: bool) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.world.as_ref() else {
            return mesh;
        };

        let reg = build_field_registry(world);
        let field_opt = match overlay_mode {
            1 => reg.get("par_peak"),
            2 => reg.get("blue_red_ratio"),
            3 => reg.get("patch_flow_speed"),
            4 => reg.get("wall_shear_pa"),
            5 => reg.get("dbl_thickness_mm"),
            _ => None,
        };

        let sm = &world.baked.mesh;
        let patches = &world.baked.patches;

        let mut verts = PackedVector3Array::new();
        let mut norms = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();

        for (p_idx, q) in sm.quad_indices.iter().enumerate() {
            let mat = PatchMaterial::from_u8(patches.material[p_idx]);
            match mat {
                PatchMaterial::GlassFront | PatchMaterial::GlassLeft | PatchMaterial::GlassRight => {
                    continue;
                }
                PatchMaterial::GlassBack if !show_back_glass => continue,
                _ => {}
            }

            let col = if let Some(field) = field_opt {
                let v = field.data[p_idx];
                let t = if field.log_scale {
                    let lo = field.range_hint[0].max(1e-4).ln();
                    let hi = field.range_hint[1].max(1e-3).ln();
                    ((v.max(1e-4).ln() - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)
                } else {
                    ((v - field.range_hint[0]) / (field.range_hint[1] - field.range_hint[0]).max(1e-6))
                        .clamp(0.0, 1.0)
                };
                colormap_viridis(t)
            } else {
                match mat {
                    PatchMaterial::LiveRock => {
                        // Subtle shading from rock depth & PAR for natural porous limestone look
                        let par_shade = (world.light.peak_patch_par[p_idx] / 220.0).clamp(0.25, 1.0);
                        Color::from_rgb(0.62 * par_shade, 0.58 * par_shade, 0.50 * par_shade)
                    }
                    PatchMaterial::SandTop => Color::from_rgb(0.88, 0.85, 0.77),
                    PatchMaterial::GlassBack => Color::from_rgb(0.08, 0.16, 0.24),
                    _ => Color::from_rgb(0.5, 0.5, 0.5),
                }
            };

            let tri_corners = [q[0], q[1], q[2], q[0], q[2], q[3]];
            for &vi in &tri_corners {
                let p = sm.positions[vi as usize];
                let n = sm.normals[vi as usize];
                verts.push(Vector3::new(p[0], p[1], p[2]));
                norms.push(Vector3::new(n[0], n[1], n[2]));
                colors.push(col);
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }

    /// Build a 3D line-segment vector glyph mesh sampling the bulk flow field (`stride` cells).
    #[func]
    fn build_flow_vectors_mesh(&self, stride: i32) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.world.as_ref() else {
            return mesh;
        };
        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let step = stride.max(2) as usize;
        let max_u = world.flow.max_speed_ms.max(0.02);

        let mut verts = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();

        for iz in (1..nz).step_by(step) {
            for iy in (1..ny).step_by(step) {
                for ix in (1..nx).step_by(step) {
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    if CellKind::from_u8(world.flow.cell_kind[idx]) != CellKind::Fluid {
                        continue;
                    }
                    let vm = world.flow.vel_mag[idx];
                    if vm < 0.002 {
                        continue;
                    }
                    let c = dims.cell_center(ix, iy, iz);
                    let len = (vm / max_u).clamp(0.05, 1.0) * 0.032;
                    let inv_m = len / vm;
                    let tip = [
                        c[0] + world.flow.vel_x[idx] * inv_m,
                        c[1] + world.flow.vel_y[idx] * inv_m,
                        c[2] + world.flow.vel_z[idx] * inv_m,
                    ];
                    let col = colormap_viridis((vm / max_u).clamp(0.0, 1.0));
                    verts.push(Vector3::new(c[0], c[1], c[2]));
                    verts.push(Vector3::new(tip[0], tip[1], tip[2]));
                    colors.push(Color::from_rgb(0.15, 0.35, 0.55));
                    colors.push(col);
                }
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::LINES, &arrays);
        mesh
    }

    /// Export full VTK XML SciVis bundle (`.vti` / `.vtu` / `.vtp`) for ParaView / ANARI.
    #[func]
    fn export_vtk(&self, out_dir: GString) -> GString {
        let Some(world) = self.world.as_ref() else {
            return GString::from("No tank initialized");
        };
        let path = out_dir.to_string();
        match export_vtk_bundle(world, &path) {
            Ok(()) => GString::from(&format!("Exported VTK XML bundle to {}", path)),
            Err(e) => GString::from(&format!("VTK export failed: {}", e)),
        }
    }
}

fn colormap_viridis(t: f32) -> Color {
    // 5-stop perceptual Viridis approximation
    const STOPS: [[f32; 3]; 5] = [
        [0.267, 0.005, 0.329],
        [0.230, 0.322, 0.546],
        [0.128, 0.567, 0.551],
        [0.369, 0.789, 0.383],
        [0.993, 0.906, 0.144],
    ];
    let s = t.clamp(0.0, 1.0) * 4.0;
    let i = (s.floor() as usize).min(3);
    let f = s - i as f32;
    let a = STOPS[i];
    let b = STOPS[i + 1];
    Color::from_rgb(
        a[0] + (b[0] - a[0]) * f,
        a[1] + (b[1] - a[1]) * f,
        a[2] + (b[2] - a[2]) * f,
    )
}
