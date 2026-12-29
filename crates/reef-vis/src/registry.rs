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

/// A field with a linear scale and no values yet; `range_hint` is what a colour scale should span.
fn field(name: &'static str, units: &'static str, range_hint: [f32; 2]) -> FieldDescriptor {
    FieldDescriptor {
        name,
        units,
        domain: FieldDomain::Lbm3D,
        range_hint,
        log_scale: false,
        data: Vec::new(),
    }
}

impl FieldDescriptor {
    /// With one value for each cell of `domain`.
    fn on(self, domain: FieldDomain, data: Vec<f32>) -> Self {
        Self {
            domain,
            data,
            ..self
        }
    }

    /// The same on a logarithmic scale.
    fn log(self) -> Self {
        Self {
            log_scale: true,
            ..self
        }
    }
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

/// Cells of rock and glass have no value.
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

/// Cells with hardly any water in them have no value.
pub fn mask_bulk_volume(raw: &[f32], fluid_frac: &[f32]) -> Vec<f32> {
    const LEAST_WATER: f32 = 0.01;
    raw.iter()
        .zip(fluid_frac.iter())
        .map(|(&v, &ff)| if ff <= LEAST_WATER { f32::NAN } else { v })
        .collect()
}

/// The three components together, zero in rock and glass.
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
    use FieldDomain::{Bulk3D, Lbm3D, Sand25D, SurfacePatch};
    const MM_PER_M: f32 = 1000.0;
    /// Small diffusivities are given in 1e-9 m^2/s.
    const E9_PER_1: f32 = 1e9;
    /// Slowest flow (m/s) for which the scale of the flow still ends at the largest speed.
    const LEAST_FULL_MS: f32 = 0.05;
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
        field(
            "flow_speed_lbm",
            "m/s",
            [0.0, world.flow.max_speed_ms.max(LEAST_FULL_MS)],
        )
        .on(
            Lbm3D,
            mask_lbm_volume(&world.flow.vel_mag, &world.flow.cell_kind),
        ),
        field("pressure_lbm", "Pa", [-5.0, 5.0]).on(
            Lbm3D,
            mask_lbm_volume(&world.flow.pressure_pa, &world.flow.cell_kind),
        ),
        field("nu_turb_lbm", "m^2/s", [0.0, 1e-4])
            .on(
                Lbm3D,
                mask_lbm_volume(&world.flow.nu_turb, &world.flow.cell_kind),
            )
            .log(),
        field("cell_kind_lbm", "enum", [0.0, 3.0]).on(Lbm3D, solid_f32),
        // Coarse 2 cm Bulk regular 3D fields (Phase 1 + Phase 2 biogeochemistry, NaN-masked solids)
        field("temperature_c", "degC", [23.0, 27.0]).on(
            Bulk3D,
            mask_bulk_volume(&world.thermal.temp_c, &world.flow.bulk_fluid_frac),
        ),
        field("volumetric_par_peak", "umol/m^2/s", [0.0, 300.0]).on(
            Bulk3D,
            mask_bulk_volume(&world.light.bulk_peak_par, &world.flow.bulk_fluid_frac),
        ),
        field("fluid_fraction", "1", [0.0, 1.0]).on(Bulk3D, world.flow.bulk_fluid_frac.clone()),
        field("o2_mg_l", "mg/L", [0.0, 8.0]).on(Bulk3D, scale_bulk(SP_O2, molar_mass::O2)),
        field("ph", "pH", [7.5, 8.5]).on(
            Bulk3D,
            mask_bulk_volume(&world.bulk_chem.ph, &world.flow.bulk_fluid_frac),
        ),
        field("omega_arag", "1", [0.5, 5.0]).on(
            Bulk3D,
            mask_bulk_volume(&world.bulk_chem.omega_arag, &world.flow.bulk_fluid_frac),
        ),
        field("ta_dkh", "dKH", [5.0, 10.0]).on(Bulk3D, scale_bulk(SP_TA, DKH_PER_MEQ_L)),
        field("ca_mg_l", "mg/L", [350.0, 480.0]).on(Bulk3D, scale_bulk(SP_CA, molar_mass::CA)),
        field("tan_mg_l", "mg/L", [0.0, 2.0]).on(Bulk3D, scale_bulk(SP_TAN, molar_mass::N)),
        field("no2_mg_l", "mg/L", [0.0, 2.0]).on(Bulk3D, scale_bulk(SP_NO2, molar_mass::NO2)),
        field("no3_mg_l", "mg/L", [0.0, 25.0]).on(Bulk3D, scale_bulk(SP_NO3, molar_mass::NO3)),
        field("po4_mg_l", "mg/L", [0.0, 0.5]).on(Bulk3D, scale_bulk(SP_PO4, molar_mass::PO4)),
        field("h2s_mg_l", "mg/L", [0.0, 1.0]).on(Bulk3D, scale_bulk(SP_H2S, molar_mass::H2S)),
        // 2.5D Jaubert sand bed + plenum hexahedral fields
        field("sand_temperature_c", "degC", [23.0, 27.0])
            .on(Sand25D, world.thermal.sand_temp_c.clone()),
        field("sand_darcy_vp_ms", "m/s", [0.0, 1e-4])
            .on(Sand25D, world.darcy.vp_mag.clone())
            .log(),
        field("sand_o2_mg_l", "mg/L", [0.0, 7.0]).on(Sand25D, scale_sand(SP_O2, molar_mass::O2)),
        field("sand_ph", "pH", [7.0, 8.3]).on(Sand25D, world.sand_chem.ph.clone()),
        field("sand_omega_arag", "1", [0.3, 4.0]).on(Sand25D, world.sand_chem.omega_arag.clone()),
        field("sand_no3_mg_l", "mg/L", [0.0, 20.0])
            .on(Sand25D, scale_sand(SP_NO3, molar_mass::NO3)),
        field("sand_h2s_mg_l", "mg/L", [0.0, 2.0]).on(Sand25D, scale_sand(SP_H2S, molar_mass::H2S)),
        // Native Surface Nets quad patch fields (Phase 1 hydrodynamics/light + Phase 2 CCA!)
        field("par_peak", "umol/m^2/s", [0.0, 250.0])
            .on(SurfacePatch, world.light.peak_patch_par.clone()),
        field("par_current", "umol/m^2/s", [0.0, 250.0]).on(SurfacePatch, current_par),
        field("blue_red_ratio", "1", [0.0, 25.0])
            .on(SurfacePatch, world.light.patch_blue_red_ratio.clone()),
        field("patch_flow_speed", "m/s", [0.0, 0.20])
            .on(SurfacePatch, world.flow.patch_flow_speed_ms.clone()),
        field("wall_shear_pa", "Pa", [0.0, 0.25])
            .on(SurfacePatch, world.flow.patch_wall_shear_pa.clone())
            .log(),
        field("dbl_thickness_mm", "mm", [0.05, 3.0]).on(
            SurfacePatch,
            world
                .flow
                .patch_dbl_thickness_m
                .iter()
                .map(|&m| m * MM_PER_M)
                .collect(),
        ),
        field("rock_depth_mm", "mm", [0.0, 60.0]).on(
            SurfacePatch,
            world
                .baked
                .patches
                .rock_depth_m
                .iter()
                .map(|&m| m * MM_PER_M)
                .collect(),
        ),
        field("material_id", "enum", [0.0, 5.0]).on(SurfacePatch, mat_f32),
        field("cca_total", "frac", [0.0, 1.0]).on(SurfacePatch, world.cca.total_cover.clone()),
        field("cca_pink", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.cca.morph_slice(CCA_PINK).to_vec()),
        field("cca_purple", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.cca.morph_slice(CCA_PURPLE).to_vec()),
        field("cca_burgundy", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.cca.morph_slice(CCA_BURGUNDY).to_vec()),
        field("cca_health", "frac", [0.0, 1.0]).on(SurfacePatch, world.cca.health.clone()),
        // Phase 3: Detritus, Lower Algae Succession, Microfauna Pods & Sand Bioturbation
        field("algae_total", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.ecology.algae_total.clone()),
        field("algae_diatom", "frac", [0.0, 1.0]).on(
            SurfacePatch,
            world.ecology.algae_slice(ALGAE_DIATOM).to_vec(),
        ),
        field("algae_turf", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.ecology.algae_slice(ALGAE_TURF).to_vec()),
        field("algae_cyano", "frac", [0.0, 1.0]).on(
            SurfacePatch,
            world.ecology.algae_slice(ALGAE_CYANO).to_vec(),
        ),
        field("detritus_g_m2", "g/m^2", [0.0, 4.0])
            .on(SurfacePatch, world.ecology.detritus_g_m2.clone()),
        field("pods_density", "frac", [0.0, 1.0])
            .on(SurfacePatch, world.ecology.pods_density.clone()),
        field("sand_bioturbation_e9", "1e-9 m^2/s", [0.0, 5.0]).on(
            Sand25D,
            world
                .sand_chem
                .bioturbation_diff
                .iter()
                .map(|&d| d * E9_PER_1)
                .collect(),
        ),
    ];

    FieldRegistry { fields }
}
