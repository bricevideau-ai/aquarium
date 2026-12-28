//! Pure-Rust VTK XML exporter (`.vti` regular volumes, `.vtu` 2.5D Jaubert sand+plenum hexahedra,
//! `.vtp` native Surface Nets quads) for ParaView, VisIt, PyVista, and ANARI-enabled ParaView.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use reef_core::ReefWorld;
use reef_kernels::units::molar_mass;
use reef_kernels::{idx_2d, idx_sand, GridDims3D};

use crate::registry::{build_field_registry, pack_vec3_masked, FieldDomain, FieldRegistry};

fn write_f32_ascii<W: Write>(w: &mut W, data: &[f32]) -> io::Result<()> {
    for (i, &v) in data.iter().enumerate() {
        if i > 0 {
            if i % 16 == 0 {
                writeln!(w)?;
            } else {
                write!(w, " ")?;
            }
        }
        if v.is_nan() {
            write!(w, "nan")?;
        } else {
            write!(w, "{:.6}", v)?;
        }
    }
    writeln!(w)
}

fn write_vti(
    path: &Path,
    dims: GridDims3D,
    scalars: &[(&str, &[f32])],
    vector_opt: Option<(&str, &[[f32; 3]])>,
) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let nx = dims.nx;
    let ny = dims.ny;
    let nz = dims.nz;
    let dx = dims.dx;

    writeln!(w, r#"<?xml version="1.0"?>"#)?;
    writeln!(
        w,
        r#"<VTKFile type="ImageData" version="0.1" byte_order="LittleEndian">"#
    )?;
    writeln!(
        w,
        r#"  <ImageData WholeExtent="0 {} 0 {} 0 {}" Origin="{} {} {}" Spacing="{} {} {}">"#,
        nx, ny, nz, dims.origin[0], dims.origin[1], dims.origin[2], dx, dx, dx
    )?;
    writeln!(w, r#"    <Piece Extent="0 {} 0 {} 0 {}">"#, nx, ny, nz)?;
    writeln!(w, r#"      <CellData>"#)?;

    for (name, data) in scalars {
        writeln!(
            w,
            r#"        <DataArray type="Float32" Name="{}" format="ascii">"#,
            name
        )?;
        write_f32_ascii(&mut w, data)?;
        writeln!(w, r#"        </DataArray>"#)?;
    }

    if let Some((vname, vecs)) = vector_opt {
        writeln!(
            w,
            r#"        <DataArray type="Float32" Name="{}" NumberOfComponents="3" format="ascii">"#,
            vname
        )?;
        for (i, v) in vecs.iter().enumerate() {
            if i > 0 && i % 6 == 0 {
                writeln!(w)?;
            } else if i > 0 {
                write!(w, " ")?;
            }
            write!(w, "{:.6} {:.6} {:.6}", v[0], v[1], v[2])?;
        }
        writeln!(w)?;
        writeln!(w, r#"        </DataArray>"#)?;
    }

    writeln!(w, r#"      </CellData>"#)?;
    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </ImageData>"#)?;
    writeln!(w, r#"</VTKFile>"#)?;
    w.flush()
}

/// Export native Surface Nets quads (`1 quad == 1 surface patch`) with per-cell PAR/flow/shear/DBL.
fn write_surface_vtp(path: &Path, world: &ReefWorld, reg: &FieldRegistry) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let mesh = &world.baked.mesh;
    let n_pts = mesh.positions.len();
    let n_polys = mesh.quad_indices.len();

    writeln!(w, r#"<?xml version="1.0"?>"#)?;
    writeln!(
        w,
        r#"<VTKFile type="PolyData" version="0.1" byte_order="LittleEndian">"#
    )?;
    writeln!(w, r#"  <PolyData>"#)?;
    writeln!(
        w,
        r#"    <Piece NumberOfPoints="{}" NumberOfVerts="0" NumberOfLines="0" NumberOfStrips="0" NumberOfPolys="{}">"#,
        n_pts, n_polys
    )?;
    writeln!(w, r#"      <Points>"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Float32" NumberOfComponents="3" format="ascii">"#
    )?;
    for p in &mesh.positions {
        writeln!(w, "{:.6} {:.6} {:.6}", p[0], p[1], p[2])?;
    }
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(w, r#"      </Points>"#)?;

    writeln!(w, r#"      <PointData Normals="Normals">"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Float32" Name="Normals" NumberOfComponents="3" format="ascii">"#
    )?;
    for n in &mesh.normals {
        writeln!(w, "{:.6} {:.6} {:.6}", n[0], n[1], n[2])?;
    }
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(w, r#"      </PointData>"#)?;

    writeln!(w, r#"      <CellData>"#)?;
    for field in reg.by_domain(FieldDomain::SurfacePatch) {
        writeln!(
            w,
            r#"        <DataArray type="Float32" Name="{}" format="ascii">"#,
            field.name
        )?;
        write_f32_ascii(&mut w, &field.data)?;
        writeln!(w, r#"        </DataArray>"#)?;
    }
    writeln!(w, r#"      </CellData>"#)?;

    writeln!(w, r#"      <Polys>"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Int32" Name="connectivity" format="ascii">"#
    )?;
    for q in &mesh.quad_indices {
        writeln!(w, "{} {} {} {}", q[0], q[1], q[2], q[3])?;
    }
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Int32" Name="offsets" format="ascii">"#
    )?;
    for i in 1..=n_polys {
        if i > 1 {
            if i % 16 == 1 {
                writeln!(w)?;
            } else {
                write!(w, " ")?;
            }
        }
        write!(w, "{}", i * 4)?;
    }
    writeln!(w)?;
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(w, r#"      </Polys>"#)?;

    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </PolyData>"#)?;
    writeln!(w, r#"</VTKFile>"#)?;
    w.flush()
}

/// Export the terrain-following 2.5D Jaubert sand bed + plenum as VTK hexahedral cells (`.vtu`).
fn write_sand_vtu(path: &Path, world: &ReefWorld) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let sd = world.thermal.sand_dims;
    let nx = sd.nx as usize;
    let nz = sd.nz as usize;
    let n_layers = sd.total_layers();
    let dx = sd.dx_horiz;

    let pnx = nx + 1;
    let pnz = nz + 1;
    let pny = n_layers + 1; // vertical node planes: 0 = tank bottom, 1 = plenum top, ..., n_layers = sand top
    let n_pts = pnx * pnz * pny;
    let n_cells = nx * nz * n_layers;

    let pt_idx = |ix: usize, iy: usize, iz: usize| -> usize { iy * (pnx * pnz) + iz * pnx + ix };

    writeln!(w, r#"<?xml version="1.0"?>"#)?;
    writeln!(
        w,
        r#"<VTKFile type="UnstructuredGrid" version="0.1" byte_order="LittleEndian">"#
    )?;
    writeln!(w, r#"  <UnstructuredGrid>"#)?;
    writeln!(
        w,
        r#"    <Piece NumberOfPoints="{}" NumberOfCells="{}">"#,
        n_pts, n_cells
    )?;
    writeln!(w, r#"      <Points>"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Float32" NumberOfComponents="3" format="ascii">"#
    )?;
    for iy in 0..pny {
        for iz in 0..pnz {
            let z = (iz as f32 * dx).min(world.config.dimensions.depth_z);
            for ix in 0..pnx {
                let x = (ix as f32 * dx).min(world.config.dimensions.length_x);
                let ys = world.baked.field.sand_height(x, z);
                let y = if iy == 0 {
                    0.0
                } else if iy == 1 {
                    sd.plenum_height
                } else {
                    let frac = (iy - 1) as f32 / sd.n_sand_layers as f32;
                    sd.plenum_height + frac * (ys - sd.plenum_height)
                };
                writeln!(w, "{:.6} {:.6} {:.6}", x, y, z)?;
            }
        }
    }
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(w, r#"      </Points>"#)?;

    writeln!(w, r#"      <Cells>"#)?;
    writeln!(
        w,
        r#"        <DataArray type="Int32" Name="connectivity" format="ascii">"#
    )?;
    for k in 0..n_layers {
        for iz in 0..nz {
            for ix in 0..nx {
                let p0 = pt_idx(ix, k, iz);
                let p1 = pt_idx(ix + 1, k, iz);
                let p2 = pt_idx(ix + 1, k, iz + 1);
                let p3 = pt_idx(ix, k, iz + 1);
                let p4 = pt_idx(ix, k + 1, iz);
                let p5 = pt_idx(ix + 1, k + 1, iz);
                let p6 = pt_idx(ix + 1, k + 1, iz + 1);
                let p7 = pt_idx(ix, k + 1, iz + 1);
                writeln!(w, "{} {} {} {} {} {} {} {}", p0, p1, p2, p3, p4, p5, p6, p7)?;
            }
        }
    }
    writeln!(w, r#"        </DataArray>"#)?;

    writeln!(
        w,
        r#"        <DataArray type="Int32" Name="offsets" format="ascii">"#
    )?;
    for i in 1..=n_cells {
        if i > 1 && i % 16 == 1 {
            writeln!(w)?;
        } else if i > 1 {
            write!(w, " ")?;
        }
        write!(w, "{}", i * 8)?;
    }
    writeln!(w)?;
    writeln!(w, r#"        </DataArray>"#)?;

    writeln!(
        w,
        r#"        <DataArray type="UInt8" Name="types" format="ascii">"#
    )?;
    for i in 0..n_cells {
        if i > 0 && i % 32 == 0 {
            writeln!(w)?;
        } else if i > 0 {
            write!(w, " ")?;
        }
        write!(w, "12")?; // VTK_HEXAHEDRON
    }
    writeln!(w)?;
    writeln!(w, r#"        </DataArray>"#)?;
    writeln!(w, r#"      </Cells>"#)?;

    // Cell data: temperature, Phase 2 redox/percolation chemistry, zone, open sand, bed pressure
    let mut temp_cells = Vec::with_capacity(n_cells);
    let mut zone_cells = Vec::with_capacity(n_cells);
    let mut open_cells = Vec::with_capacity(n_cells);
    let mut pbed_cells = Vec::with_capacity(n_cells);
    let mut o2_cells = Vec::with_capacity(n_cells);
    let mut ph_cells = Vec::with_capacity(n_cells);
    let mut omega_cells = Vec::with_capacity(n_cells);
    let mut no3_cells = Vec::with_capacity(n_cells);
    let mut h2s_cells = Vec::with_capacity(n_cells);
    let mut vp_cells = Vec::with_capacity(n_cells);

    let o2_s = world.sand_chem.species_slice(reef_kernels::chem::SP_O2);
    let no3_s = world.sand_chem.species_slice(reef_kernels::chem::SP_NO3);
    let h2s_s = world.sand_chem.species_slice(reef_kernels::chem::SP_H2S);

    for k in 0..n_layers {
        for iz in 0..nz {
            for ix in 0..nx {
                let sidx = idx_sand(ix, k, iz, nx, nz);
                let col = idx_2d(ix, iz, nx);
                temp_cells.push(world.thermal.sand_temp_c[sidx]);
                zone_cells.push(if k == 0 { 0.0 } else { 1.0 });
                open_cells.push(world.baked.sand_open_fraction[col]);
                pbed_cells.push(world.flow.bed_pressure_pa[col]);
                o2_cells.push(o2_s[sidx] * molar_mass::O2);
                ph_cells.push(world.sand_chem.ph[sidx]);
                omega_cells.push(world.sand_chem.omega_arag[sidx]);
                no3_cells.push(no3_s[sidx] * molar_mass::NO3);
                h2s_cells.push(h2s_s[sidx] * molar_mass::H2S);
                vp_cells.push(world.darcy.vp_mag[sidx]);
            }
        }
    }

    writeln!(w, r#"      <CellData>"#)?;
    for (name, data) in [
        ("sand_temperature_c", &temp_cells),
        ("sand_o2_mg_l", &o2_cells),
        ("sand_ph", &ph_cells),
        ("sand_omega_arag", &omega_cells),
        ("sand_no3_mg_l", &no3_cells),
        ("sand_h2s_mg_l", &h2s_cells),
        ("darcy_vp_ms", &vp_cells),
        ("zone_0plenum_1sand", &zone_cells),
        ("column_open_sand_frac", &open_cells),
        ("top_bed_pressure_pa", &pbed_cells),
    ] {
        writeln!(
            w,
            r#"        <DataArray type="Float32" Name="{}" format="ascii">"#,
            name
        )?;
        write_f32_ascii(&mut w, data)?;
        writeln!(w, r#"        </DataArray>"#)?;
    }
    writeln!(w, r#"      </CellData>"#)?;

    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </UnstructuredGrid>"#)?;
    writeln!(w, r#"</VTKFile>"#)?;
    w.flush()
}

/// Export the full multi-domain VTK XML SciVis bundle (`flow_lbm.vti`, `bulk_water.vti`,
/// `jaubert_sand.vtu`, `surfaces.vtp`) into `out_dir`.
pub fn export_vtk_bundle(world: &ReefWorld, out_dir: impl AsRef<Path>) -> io::Result<()> {
    let dir = out_dir.as_ref();
    fs::create_dir_all(dir)?;
    let reg = build_field_registry(world);

    // 1. Fine 1 cm LBM volume
    let lbm_scalars: Vec<(&str, &[f32])> = reg
        .by_domain(FieldDomain::Lbm3D)
        .map(|f| (f.name, f.data.as_slice()))
        .collect();
    let lbm_vel = pack_vec3_masked(
        &world.flow.vel_x,
        &world.flow.vel_y,
        &world.flow.vel_z,
        &world.flow.cell_kind,
    );
    write_vti(
        &dir.join("flow_lbm.vti"),
        world.flow.lbm_dims,
        &lbm_scalars,
        Some(("velocity_ms", &lbm_vel)),
    )?;

    // 2. Coarse 2 cm Bulk water volume
    let bulk_scalars: Vec<(&str, &[f32])> = reg
        .by_domain(FieldDomain::Bulk3D)
        .map(|f| (f.name, f.data.as_slice()))
        .collect();
    write_vti(
        &dir.join("bulk_water.vti"),
        world.flow.bulk_dims,
        &bulk_scalars,
        None,
    )?;

    // 3. 2.5D Jaubert sand bed + plenum hexahedra
    write_sand_vtu(&dir.join("jaubert_sand.vtu"), world)?;

    // 4. Native Surface Nets quad patches
    write_surface_vtp(&dir.join("surfaces.vtp"), world, &reg)?;

    Ok(())
}
