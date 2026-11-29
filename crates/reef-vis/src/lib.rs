//! Renderer-agnostic visualization layer (`FieldRegistry`, `NaN`-masked volumes, VTK XML export).
//!
//! Designed so Godot 4 (`reef-godot`), future ANARI (`OSPRay` / `VisRTX`), and
//! ParaView/VisIt/PyVista all consume the exact same self-describing SI-unit fields.

pub mod registry;
pub mod vtk;

pub use registry::{build_field_registry, FieldDescriptor, FieldDomain, FieldRegistry};
pub use vtk::export_vtk_bundle;

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

    #[test]
    fn field_registry_masks_solids_and_exports_vtk_bundle() {
        let world = ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions {
                warmup_steps: 40,
                average_steps: 10,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 4,
                bounce_samples: 4,
                volume_samples: 2,
                ..Default::default()
            },
        );

        let reg = build_field_registry(&world);
        let speed = reg.get("flow_speed_lbm").expect("flow_speed_lbm field");
        assert!(
            speed.data.iter().any(|v| v.is_nan()),
            "Solid rock voxels should be NaN-masked for ANARI/ParaView"
        );
        assert!(
            speed.data.iter().any(|v| v.is_finite()),
            "Fluid voxels must be finite"
        );

        let par = reg.get("par_peak").expect("par_peak field");
        assert_eq!(
            par.data.len(),
            world.baked.mesh.quad_indices.len(),
            "Surface patch fields must match Surface Nets quads 1-to-1"
        );

        let tmp_dir = std::env::temp_dir().join("reef_vis_vtk_test");
        export_vtk_bundle(&world, &tmp_dir).expect("export VTK bundle");
        for f in [
            "flow_lbm.vti",
            "bulk_water.vti",
            "jaubert_sand.vtu",
            "surfaces.vtp",
        ] {
            let p = tmp_dir.join(f);
            assert!(p.exists(), "Missing exported VTK file {}", f);
            assert!(std::fs::metadata(&p).unwrap().len() > 200);
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
