//! Pure-Rust VTK XML exporter (`.vti` regular volumes, `.vtu` 2.5D Jaubert sand+plenum hexahedra,
//! `.vtp` native Surface Nets quads) for ParaView, VisIt, PyVista, and ANARI-enabled ParaView.

use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use reef_core::ReefWorld;
use reef_kernels::units::molar_mass;
use reef_kernels::{idx_2d, idx_sand, GridDims3D};

use crate::registry::{build_field_registry, pack_vec3_masked, FieldDomain, FieldRegistry};

/// Values on a line of the files.
const PER_LINE: usize = 16;
const VECTORS_PER_LINE: usize = 6;
/// Numbers in a place or a direction.
const VECTOR: usize = 3;
const QUAD_CORNERS: usize = 4;
const HEXAHEDRON_CORNERS: usize = 8;
/// Number of this cell type in the VTK file format.
const VTK_HEXAHEDRON: u8 = 12;

fn open_file<W: Write>(w: &mut W, kind: &str) -> io::Result<()> {
    writeln!(w, r#"<?xml version="1.0"?>"#)?;
    writeln!(
        w,
        r#"<VTKFile type="{kind}" version="0.1" byte_order="LittleEndian">"#
    )
}

fn close_file<W: Write>(mut w: W) -> io::Result<()> {
    writeln!(w, r#"</VTKFile>"#)?;
    w.flush()
}

fn open_array<W: Write>(
    w: &mut W,
    number: &str,
    name: Option<&str>,
    components: usize,
) -> io::Result<()> {
    write!(w, r#"        <DataArray type="{number}""#)?;
    if let Some(name) = name {
        write!(w, r#" Name="{name}""#)?;
    }
    if components > 1 {
        write!(w, r#" NumberOfComponents="{components}""#)?;
    }
    writeln!(w, r#" format="ascii">"#)
}

fn close_array<W: Write>(w: &mut W) -> io::Result<()> {
    writeln!(w, r#"        </DataArray>"#)
}

/// `values` with a space between them, so many on a line.
fn write_list<W: Write>(
    w: &mut W,
    values: impl Iterator<Item = impl Display>,
    per_line: usize,
) -> io::Result<()> {
    for (i, v) in values.enumerate() {
        match i {
            0 => {}
            _ if i % per_line == 0 => writeln!(w)?,
            _ => write!(w, " ")?,
        }
        write!(w, "{v}")?;
    }
    writeln!(w)
}

/// A whole array with one number for each cell; those without a value are written as `nan`.
fn write_scalars<W: Write>(w: &mut W, name: &str, data: &[f32]) -> io::Result<()> {
    open_array(w, "Float32", Some(name), 1)?;
    let text = |v: &f32| match v.is_nan() {
        true => "nan".to_string(),
        false => format!("{v:.6}"),
    };
    write_list(w, data.iter().map(text), PER_LINE)?;
    close_array(w)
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

    open_file(&mut w, "ImageData")?;
    writeln!(
        w,
        r#"  <ImageData WholeExtent="0 {} 0 {} 0 {}" Origin="{} {} {}" Spacing="{} {} {}">"#,
        nx, ny, nz, dims.origin[0], dims.origin[1], dims.origin[2], dx, dx, dx
    )?;
    writeln!(w, r#"    <Piece Extent="0 {} 0 {} 0 {}">"#, nx, ny, nz)?;
    writeln!(w, r#"      <CellData>"#)?;

    for (name, data) in scalars {
        write_scalars(&mut w, name, data)?;
    }

    if let Some((vname, vecs)) = vector_opt {
        open_array(&mut w, "Float32", Some(vname), VECTOR)?;
        let texts = vecs
            .iter()
            .map(|v| format!("{:.6} {:.6} {:.6}", v[0], v[1], v[2]));
        write_list(&mut w, texts, VECTORS_PER_LINE)?;
        close_array(&mut w)?;
    }

    writeln!(w, r#"      </CellData>"#)?;
    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </ImageData>"#)?;
    close_file(w)
}

/// Export native Surface Nets quads (`1 quad == 1 surface patch`) with per-cell PAR/flow/shear/DBL.
fn write_surface_vtp(path: &Path, world: &ReefWorld, reg: &FieldRegistry) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let mesh = &world.baked.mesh;
    let n_pts = mesh.positions.len();
    let n_polys = mesh.quad_indices.len();

    open_file(&mut w, "PolyData")?;
    writeln!(w, r#"  <PolyData>"#)?;
    writeln!(
        w,
        r#"    <Piece NumberOfPoints="{}" NumberOfVerts="0" NumberOfLines="0" NumberOfStrips="0" NumberOfPolys="{}">"#,
        n_pts, n_polys
    )?;
    writeln!(w, r#"      <Points>"#)?;
    open_array(&mut w, "Float32", None, VECTOR)?;
    for p in &mesh.positions {
        writeln!(w, "{:.6} {:.6} {:.6}", p[0], p[1], p[2])?;
    }
    close_array(&mut w)?;
    writeln!(w, r#"      </Points>"#)?;

    writeln!(w, r#"      <PointData Normals="Normals">"#)?;
    open_array(&mut w, "Float32", Some("Normals"), VECTOR)?;
    for n in &mesh.normals {
        writeln!(w, "{:.6} {:.6} {:.6}", n[0], n[1], n[2])?;
    }
    close_array(&mut w)?;
    writeln!(w, r#"      </PointData>"#)?;

    writeln!(w, r#"      <CellData>"#)?;
    for field in reg.by_domain(FieldDomain::SurfacePatch) {
        write_scalars(&mut w, field.name, &field.data)?;
    }
    writeln!(w, r#"      </CellData>"#)?;

    writeln!(w, r#"      <Polys>"#)?;
    open_array(&mut w, "Int32", Some("connectivity"), 1)?;
    for q in &mesh.quad_indices {
        writeln!(w, "{} {} {} {}", q[0], q[1], q[2], q[3])?;
    }
    close_array(&mut w)?;
    open_array(&mut w, "Int32", Some("offsets"), 1)?;
    write_list(&mut w, (1..=n_polys).map(|i| i * QUAD_CORNERS), PER_LINE)?;
    close_array(&mut w)?;
    writeln!(w, r#"      </Polys>"#)?;

    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </PolyData>"#)?;
    close_file(w)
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

    open_file(&mut w, "UnstructuredGrid")?;
    writeln!(w, r#"  <UnstructuredGrid>"#)?;
    writeln!(
        w,
        r#"    <Piece NumberOfPoints="{}" NumberOfCells="{}">"#,
        n_pts, n_cells
    )?;
    writeln!(w, r#"      <Points>"#)?;
    open_array(&mut w, "Float32", None, VECTOR)?;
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
    close_array(&mut w)?;
    writeln!(w, r#"      </Points>"#)?;

    writeln!(w, r#"      <Cells>"#)?;
    open_array(&mut w, "Int32", Some("connectivity"), 1)?;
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
    close_array(&mut w)?;

    open_array(&mut w, "Int32", Some("offsets"), 1)?;
    write_list(
        &mut w,
        (1..=n_cells).map(|i| i * HEXAHEDRON_CORNERS),
        PER_LINE,
    )?;
    close_array(&mut w)?;

    open_array(&mut w, "UInt8", Some("types"), 1)?;
    write_list(&mut w, (0..n_cells).map(|_| VTK_HEXAHEDRON), 2 * PER_LINE)?;
    close_array(&mut w)?;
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
        write_scalars(&mut w, name, data)?;
    }
    writeln!(w, r#"      </CellData>"#)?;

    writeln!(w, r#"    </Piece>"#)?;
    writeln!(w, r#"  </UnstructuredGrid>"#)?;
    close_file(w)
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
