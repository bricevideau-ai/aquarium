//! Self-describing `FieldRegistry` and `NaN`-masked volume helpers for Godot 4, ANARI, and VTK.

use reef_core::{ReefWorld, CCA_BURGUNDY, CCA_PINK, CCA_PURPLE};
use reef_kernels::chem::{SP_CA, SP_H2S, SP_NO2, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::units::{molar_mass, DKH_PER_MEQ_L};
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

/// Build the complete self-describing `FieldRegistry` (Phase 0–2) for the current `ReefWorld`.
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
    let solid_f32: Vec<f32> = world.flow.cell_kind.iter().map(|&k| k as f32).collect();

    let scale_bulk = |sp: usize, factor: f32| -> Vec<f32> {
        let scaled: Vec<f32> = world
            .bulk_chem
            .species_slice(sp)
            .iter()
            .map(|&v| v * factor)
            .collect();
        mask_bulk_volume(&scaled, &world.flow.bulk_fluid_frac)
    };

    let scale_sand = |sp: usize, factor: f32| -> Vec<f32> {
        world
            .sand_chem
            .species_slice(sp)
            .iter()
            .map(|&v| v * factor)
            .collect()
    };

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
        // Coarse 2 cm Bulk regular 3D fields (Phase 1 + Phase 2 biogeochemistry, NaN-masked solids)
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
        FieldDescriptor {
            name: "o2_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 8.0],
            log_scale: false,
            data: scale_bulk(SP_O2, molar_mass::O2),
        },
        FieldDescriptor {
            name: "ph",
            units: "pH",
            domain: FieldDomain::Bulk3D,
            range_hint: [7.5, 8.5],
            log_scale: false,
            data: mask_bulk_volume(&world.bulk_chem.ph, &world.flow.bulk_fluid_frac),
        },
        FieldDescriptor {
            name: "omega_arag",
            units: "1",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.5, 5.0],
            log_scale: false,
            data: mask_bulk_volume(&world.bulk_chem.omega_arag, &world.flow.bulk_fluid_frac),
        },
        FieldDescriptor {
            name: "ta_dkh",
            units: "dKH",
            domain: FieldDomain::Bulk3D,
            range_hint: [5.0, 10.0],
            log_scale: false,
            data: scale_bulk(SP_TA, DKH_PER_MEQ_L),
        },
        FieldDescriptor {
            name: "ca_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [350.0, 480.0],
            log_scale: false,
            data: scale_bulk(SP_CA, molar_mass::CA),
        },
        FieldDescriptor {
            name: "tan_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 2.0],
            log_scale: false,
            data: scale_bulk(SP_TAN, molar_mass::N),
        },
        FieldDescriptor {
            name: "no2_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 2.0],
            log_scale: false,
            data: scale_bulk(SP_NO2, molar_mass::NO2),
        },
        FieldDescriptor {
            name: "no3_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 25.0],
            log_scale: false,
            data: scale_bulk(SP_NO3, molar_mass::NO3),
        },
        FieldDescriptor {
            name: "po4_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 0.5],
            log_scale: false,
            data: scale_bulk(SP_PO4, molar_mass::PO4),
        },
        FieldDescriptor {
            name: "h2s_mg_l",
            units: "mg/L",
            domain: FieldDomain::Bulk3D,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: scale_bulk(SP_H2S, molar_mass::H2S),
        },
        // 2.5D Jaubert sand bed + plenum hexahedral fields
        FieldDescriptor {
            name: "sand_temperature_c",
            units: "degC",
            domain: FieldDomain::Sand25D,
            range_hint: [23.0, 27.0],
            log_scale: false,
            data: world.thermal.sand_temp_c.clone(),
        },
        FieldDescriptor {
            name: "sand_darcy_vp_ms",
            units: "m/s",
            domain: FieldDomain::Sand25D,
            range_hint: [0.0, 1e-4],
            log_scale: true,
            data: world.darcy.vp_mag.clone(),
        },
        FieldDescriptor {
            name: "sand_o2_mg_l",
            units: "mg/L",
            domain: FieldDomain::Sand25D,
            range_hint: [0.0, 7.0],
            log_scale: false,
            data: scale_sand(SP_O2, molar_mass::O2),
        },
        FieldDescriptor {
            name: "sand_ph",
            units: "pH",
            domain: FieldDomain::Sand25D,
            range_hint: [7.0, 8.3],
            log_scale: false,
            data: world.sand_chem.ph.clone(),
        },
        FieldDescriptor {
            name: "sand_omega_arag",
            units: "1",
            domain: FieldDomain::Sand25D,
            range_hint: [0.3, 4.0],
            log_scale: false,
            data: world.sand_chem.omega_arag.clone(),
        },
        FieldDescriptor {
            name: "sand_no3_mg_l",
            units: "mg/L",
            domain: FieldDomain::Sand25D,
            range_hint: [0.0, 20.0],
            log_scale: false,
            data: scale_sand(SP_NO3, molar_mass::NO3),
        },
        FieldDescriptor {
            name: "sand_h2s_mg_l",
            units: "mg/L",
            domain: FieldDomain::Sand25D,
            range_hint: [0.0, 2.0],
            log_scale: false,
            data: scale_sand(SP_H2S, molar_mass::H2S),
        },
        // Native Surface Nets quad patch fields (Phase 1 hydrodynamics/light + Phase 2 CCA!)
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
        FieldDescriptor {
            name: "cca_total",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.cca.total_cover.clone(),
        },
        FieldDescriptor {
            name: "cca_pink",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.cca.morph_slice(CCA_PINK).to_vec(),
        },
        FieldDescriptor {
            name: "cca_purple",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.cca.morph_slice(CCA_PURPLE).to_vec(),
        },
        FieldDescriptor {
            name: "cca_burgundy",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.cca.morph_slice(CCA_BURGUNDY).to_vec(),
        },
        FieldDescriptor {
            name: "cca_health",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.cca.health.clone(),
        },
        // Phase 3: Detritus, Lower Algae Succession, Microfauna Pods & Sand Bioturbation
        FieldDescriptor {
            name: "algae_total",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.ecology.algae_total.clone(),
        },
        FieldDescriptor {
            name: "algae_diatom",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.ecology.algae_slice(ALGAE_DIATOM).to_vec(),
        },
        FieldDescriptor {
            name: "algae_turf",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.ecology.algae_slice(ALGAE_TURF).to_vec(),
        },
        FieldDescriptor {
            name: "algae_cyano",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.ecology.algae_slice(ALGAE_CYANO).to_vec(),
        },
        FieldDescriptor {
            name: "detritus_g_m2",
            units: "g/m^2",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 4.0],
            log_scale: false,
            data: world.ecology.detritus_g_m2.clone(),
        },
        FieldDescriptor {
            name: "pods_density",
            units: "frac",
            domain: FieldDomain::SurfacePatch,
            range_hint: [0.0, 1.0],
            log_scale: false,
            data: world.ecology.pods_density.clone(),
        },
        FieldDescriptor {
            name: "sand_bioturbation_e9",
            units: "1e-9 m^2/s",
            domain: FieldDomain::Sand25D,
            range_hint: [0.0, 5.0],
            log_scale: false,
            data: world
                .sand_chem
                .bioturbation_diff
                .iter()
                .map(|&d| d * 1e9)
                .collect(),
        },
    ];

    FieldRegistry { fields }
}
