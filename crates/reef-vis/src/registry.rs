//! Self-describing `FieldRegistry` and `NaN`-masked volume helpers for Godot 4, ANARI, and VTK.

use reef_core::ReefWorld;
use reef_kernels::CellKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldDomain {
    /// Fine `1 cm` LBM regular 3D volume (`X -> Y -> Z`, zero-copy ANARI/VTK/Godot ImageTexture3D).
    Lbm3D,
    /// Coarsened `2 cm` bulk regular 3D volume (`X -> Y -> Z`, zero-copy ANARI/VTK/Godot ImageTexture3D).
    Bulk3D,
    /// 2.5D terrain-following Jaubert sand bed + plenum (`30 x 19 x 20` hexahedral cells).
    Sand25D,
    /// Native Surface Nets quad patches (1-to-1 with `SurfaceMesh::quad_indices`).
    SurfacePatch,
}

#[derive(Clone, Debug)]
pub struct FieldDescriptor {
    pub name: &'static str,
    pub units: &'static str,
    pub domain: FieldDomain,
    pub range_hint: [f32; 2],
    pub log_scale: bool,
    pub data: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct FieldRegistry {
    pub fields: Vec<FieldDescriptor>,
}

impl FieldRegistry {
    pub fn get(&self, name: &str) -> Option<&FieldDescriptor> {
        self.fields.iter().find(|f| f.name == name)
    }

    pub fn by_domain(&self, domain: FieldDomain) -> impl Iterator<Item = &FieldDescriptor> {
        self.fields.iter().filter(move |f| f.domain == domain)
    }
}

/// Mask solid interior voxels with `f32::NAN` so ANARI/ParaView volume raymarching
/// and trilinear slice interpolation never bleed artificial zero halos around rock surfaces.
pub fn mask_lbm_volume(raw: &[f32], cell_kind: &[u8]) -> Vec<f32> {
    raw.iter()
        .zip(cell_kind.iter())
        .map(|(&v, &k)| {
            if CellKind::from_u8(k) == CellKind::SolidRockOrGlass {
                f32::NAN
            } else {
                v
            }
        })
        .collect()
}

pub fn mask_bulk_volume(raw: &[f32], fluid_frac: &[f32]) -> Vec<f32> {
    raw.iter()
        .zip(fluid_frac.iter())
        .map(|(&v, &ff)| if ff <= 0.01 { f32::NAN } else { v })
        .collect()
}

/// Pack SoA velocity slices into interleaved `[f32; 3]` AoS for ANARI `ANARI_FLOAT32_VEC3` / VTK vectors.
pub fn pack_vec3_masked(vx: &[f32], vy: &[f32], vz: &[f32], cell_kind: &[u8]) -> Vec<[f32; 3]> {
    vx.iter()
        .zip(vy.iter())
        .zip(vz.iter())
        .zip(cell_kind.iter())
        .map(|(((&x, &y), &z), &k)| {
            if CellKind::from_u8(k) == CellKind::SolidRockOrGlass {
                [0.0, 0.0, 0.0]
            } else {
                [x, y, z]
            }
        })
        .collect()
}

/// Build the complete self-describing `FieldRegistry` for the current `ReefWorld` state.
pub fn build_field_registry(world: &ReefWorld) -> FieldRegistry {
    let hour = world.hour_of_day();
    let current_par = world.light.patch_par_at_hour(&world.config.light, hour);
    let mat_f32: Vec<f32> = world
        .baked
        .patches
        .material
        .iter()
        .map(|&m| m as f32)
        .collect();
    let solid_f32: Vec<f32> = world
        .flow
        .cell_kind
        .iter()
        .map(|&k| k as f32)
        .collect();

    let fields = vec![
        // Fine 1 cm LBM regular 3D fields (X -> Y -> Z, NaN-masked solids)
        FieldDescriptor {
            name: "flow_speed_lbm",
            units: "m/s",
            domain: FieldDomain::Lbm3D,
            range_hint: [0.0, world.flow.max_speed_ms.max(0.05)],
            log_scale: false,
            data: mask_lbm_volume(&world.flow.vel_mag, &world.flow.cell_kind),
        },
        FieldDescriptor {
            name: "pressure_lbm",
            units: "Pa",
            domain: FieldDomain::Lbm3D,
            range_hint: [-5.0, 5.0],
            log_scale: false,
            data: mask_lbm_volume(&world.flow.pressure_pa, &world.flow.cell_kind),
        },
        FieldDescriptor {
            name: "nu_turb_lbm",
            units: "m^2/s",
            domain: FieldDomain::Lbm3D,
            range_hint: [0.0, 1e-4],
            log_scale: true,
            data: mask_lbm_volume(&world.flow.nu_turb, &world.flow.cell_kind),
        },
        FieldDescriptor {
            name: "cell_kind_lbm",
            units: "enum",
            domain: FieldDomain::Lbm3D,
            range_hint: [0.0, 3.0],
            log_scale: false,
            data: solid_f32,
        },
        // Coarse 2 cm Bulk regular 3D fields (X -> Y -> Z, NaN-masked solids)
        FieldDescriptor {
            name: "temperature_c",
            units: "degC",
            domain: FieldDomain::Bulk3D,
            range_hint: [23.0, 27.0],
            log_scale: false,
            data: mask_bulk_volume(&world.thermal.temp_c, &world.flow.bulk_fluid_frac),
        },
        FieldDescriptor {
            name: "volumetric_par_peak",
            units: "umol/m^2/s",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 300.0],
            log_scale: false,
            data: mask_bulk_volume(&world.light.bulk_peak_par, &world.flow.bulk_fluid_frac),
        },
        FieldDescriptor {
            name: "fluid_fraction",
            units: "1",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.flow.bulk_fluid_frac.clone(),
        },
        // 2.5D Jaubert sand + plenum hexahedral fields
        FieldDescriptor {
            name: "sand_temperature_c",
            units: "degC",
            domain: FieldDomain::Sand25D,
            range_hint: [23.0, 27.0],
            log_scale: false,
            data: world.thermal.sand_temp_c.clone(),
        },
        // Native Surface Nets quad patch fields (1-to-1 with SurfaceMesh::quad_indices)
        FieldDescriptor {
            name: "par_peak",
            units: "umol/m^2/s",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 250.0],
            log_scale: false,
            data: world.light.peak_patch_par.clone(),
        },
        FieldDescriptor {
            name: "par_current",
            units: "umol/m^2/s",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 250.0],
            log_scale: false,
            data: current_par,
        },
        FieldDescriptor {
            name: "blue_red_ratio",
            units: "1",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 25.0],
            log_scale: false,
            data: world.light.patch_blue_red_ratio.clone(),
        },
        FieldDescriptor {
            name: "patch_flow_speed",
            units: "m/s",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 0.20],
            log_scale: false,
            data: world.flow.patch_flow_speed_ms.clone(),
        },
        FieldDescriptor {
            name: "wall_shear_pa",
            units: "Pa",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 0.25],
            log_scale: true,
            data: world.flow.patch_wall_shear_pa.clone(),
        },
        FieldDescriptor {
            name: "dbl_thickness_mm",
            units: "mm",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.05, 3.0],
            log_scale: false,
            data: world
                .flow
                .patch_dbl_thickness_m
                .iter()
                .map(|&m| m * 1000.0)
                .collect(),
        },
        FieldDescriptor {
            name: "rock_depth_mm",
            units: "mm",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 60.0],
            log_scale: false,
            data: world
                .baked
                .patches
                .rock_depth_m
                .iter()
                .map(|&m| m * 1000.0)
                .collect(),
        },
        FieldDescriptor {
            name: "material_id",
            units: "enum",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 5.0],
            log_scale: false,
            data: mat_f32,
        },
    ];

    FieldRegistry { fields }
}
