//! Render meshes of the live sand: the top surface from the `2.5 mm` heightfield and the
//! layered sand seen through the glass, built from the wall columns' record.

use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use crate::paint::{to_byte, DEPTH_UV_M, FINES_FULL, MATERIALS};
use reef_core::sandbed::{SandSurface, WALL_BIN_M};
use reef_core::ReefWorld;
use reef_kernels::{idx_2d, PatchMaterial};

/// Per-patch shader channels computed by `build_surface_mesh`.
pub struct PatchChannels<'a> {
    pub col: &'a [[f32; 3]],
    pub cca: &'a [f32],
    pub par: &'a [f32],
    pub health: &'a [f32],
    pub eco: &'a [[f32; 4]],
}

/// Size of a bin of sand patches, and how many of them away a patch still counts.
const BIN_M: f32 = 0.01;
const BINS_AWAY: isize = 3;
/// Keeps the weight of a patch right at the place finite (m^2): the square of 5 mm.
const NEAR_M2: f32 = 2.5e-5;

/// Sand patches binned on a `1 cm` grid for smooth lookups.
struct PatchBins {
    nx: usize,
    nz: usize,
    h: f32,
    bins: Vec<Vec<u32>>,
}

impl PatchBins {
    fn new(world: &ReefWorld) -> Self {
        let tank = world.config.dimensions;
        let h = BIN_M;
        let nx = (tank.length_x / h).ceil() as usize;
        let nz = (tank.depth_z / h).ceil() as usize;
        let mut bins = vec![Vec::new(); nx * nz];
        let p = &world.baked.patches;
        for i in 0..p.len() {
            if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::SandTop {
                continue;
            }
            let bx = ((p.pos_x[i] / h) as usize).min(nx - 1);
            let bz = ((p.pos_z[i] / h) as usize).min(nz - 1);
            bins[idx_2d(bx, bz, nx)].push(i as u32);
        }
        Self { nx, nz, h, bins }
    }

    /// Inverse-distance weights of the sand patches near `(x, z)`.
    fn weights(&self, world: &ReefWorld, x: f32, z: f32, out: &mut Vec<(usize, f32)>) {
        out.clear();
        let p = &world.baked.patches;
        let bx = (x / self.h) as isize;
        let bz = (z / self.h) as isize;
        for r in 1..=BINS_AWAY {
            for dz in -r..=r {
                for dx in -r..=r {
                    let (ix, iz) = (bx + dx, bz + dz);
                    if ix < 0 || iz < 0 || ix >= self.nx as isize || iz >= self.nz as isize {
                        continue;
                    }
                    for &pi in &self.bins[idx_2d(ix as usize, iz as usize, self.nx)] {
                        let pi = pi as usize;
                        let d2 = (p.pos_x[pi] - x).powi(2) + (p.pos_z[pi] - z).powi(2);
                        if d2 < (r as f32 * self.h).powi(2) {
                            out.push((pi, 1.0 / (d2 + NEAR_M2)));
                        }
                    }
                }
            }
            if !out.is_empty() {
                return;
            }
        }
    }
}

/// Height of the sand at grid node `(i, k)` (corners between cells).
fn node_height(s: &SandSurface, i: usize, k: usize) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for (ci, ck) in [
        (i, k),
        (i.wrapping_sub(1), k),
        (i, k.wrapping_sub(1)),
        (i.wrapping_sub(1), k.wrapping_sub(1)),
    ] {
        if ci < s.nx && ck < s.nz {
            sum += s.h[idx_2d(ci, ck, s.nx)];
            n += 1.0;
        }
    }
    sum / n
}

fn node_value(s: &SandSurface, f: &[f32], i: usize, k: usize) -> f32 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for (ci, ck) in [
        (i, k),
        (i.wrapping_sub(1), k),
        (i, k.wrapping_sub(1)),
        (i.wrapping_sub(1), k.wrapping_sub(1)),
    ] {
        if ci < s.nx && ck < s.nz {
            sum += f[idx_2d(ci, ck, s.nx)];
            n += 1.0;
        }
    }
    sum / n
}

/// The height in the bed goes into `UV.y` in shares of this (m).
const HEIGHT_UV_M: f32 = 0.12;
/// How far the sand top mesh dips at the glass, below the top of the cutaway (m).
const GLASS_RIM_DROP_M: f32 = 0.003;
/// How far inside the glass the textured cutaway is drawn: behind the real pebbles packed
/// against the glass (see `glass_pebbles` in lib.rs), so it only shows in their gaps.
pub const CUTAWAY_INSET_M: f32 = 0.0085;
/// The same for the data overlays: no pebbles stand in front, so the wall is at the glass.
const DATA_CUTAWAY_INSET_M: f32 = 0.001;

/// Where the cutaway is drawn, `data_cutaway` being a data overlay on the sand (`bed_mode` > 0).
fn cutaway_inset(data_cutaway: bool) -> f32 {
    if data_cutaway {
        DATA_CUTAWAY_INSET_M
    } else {
        CUTAWAY_INSET_M
    }
}

/// Add the sand top surface (indexed triangles on the heightfield nodes) to `mesh`, with the
/// same shader channels as the rest of the reef surface. `CUSTOM1` is
/// `(1, fines, fresh, 1)`: the surface fines fraction (x4, saturating) and how freshly the
/// grains were turned over.
pub fn add_sand_top_surface(
    mesh: &mut Gd<ArrayMesh>,
    world: &ReefWorld,
    ch: &PatchChannels,
    data_cutaway: bool,
) {
    /// The sand top mesh ends this far behind the cutaway (m).
    const BEHIND_M: f32 = 0.0005;
    /// Light where no sand patch is near.
    const UNKNOWN_LIGHT: f32 = 0.3;
    /// The shader sees four times the share of fines.
    const FINES_X: f32 = 4.0;
    let rim_inset = cutaway_inset(data_cutaway) + BEHIND_M;
    let s = &world.sand;
    let (nnx, nnz) = (s.nx + 1, s.nz + 1);
    let bins = PatchBins::new(world);
    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();
    let mut colors = PackedColorArray::new();
    let mut uvs = PackedVector2Array::new();
    let mut uv2s = PackedVector2Array::new();
    let mut custom0 = PackedByteArray::new();
    let mut custom1 = PackedByteArray::new();
    let mut w = Vec::new();
    let mat_norm = (PatchMaterial::SandTop as u8) as f32 / MATERIALS;
    let mut hn = vec![0.0f32; nnx * nnz];
    for k in 0..nnz {
        for i in 0..nnx {
            hn[i + nnx * k] = node_height(s, i, k);
            // Tuck the rim under the top of the cutaway: drawn level with it, the last strip of
            // flat sand shows through the glass as a bright line above the grains
            if i == 0 || k == 0 || i == nnx - 1 || k == nnz - 1 {
                hn[i + nnx * k] -= GLASS_RIM_DROP_M;
            }
        }
    }
    let tank = world.config.dimensions;
    for k in 0..nnz {
        for i in 0..nnx {
            // The rim sits just behind the cutaway
            let x = (i as f32 * s.dx).clamp(rim_inset, tank.length_x - rim_inset);
            let z = (k as f32 * s.dx).clamp(rim_inset, tank.depth_z - rim_inset);
            let y = hn[i + nnx * k];
            let hx = hn[(i + 1).min(nnx - 1) + nnx * k] - hn[i.saturating_sub(1) + nnx * k];
            let hz = hn[i + nnx * (k + 1).min(nnz - 1)] - hn[i + nnx * k.saturating_sub(1)];
            let sx = ((i + 1).min(nnx - 1) - i.saturating_sub(1)) as f32 * s.dx;
            let sz = ((k + 1).min(nnz - 1) - k.saturating_sub(1)) as f32 * s.dx;
            let n = Vector3::new(-hx / sx, 1.0, -hz / sz).normalized();
            verts.push(Vector3::new(x, y, z));
            norms.push(n);

            bins.weights(world, x, z, &mut w);
            let mut col = [0.0f32; 3];
            let mut cca = 0.0;
            let mut par = 0.0;
            let mut hl = 0.0;
            let mut eco = [0.0f32; 4];
            let mut wsum = 0.0;
            for &(p, wt) in &w {
                for c in 0..3 {
                    col[c] += ch.col[p][c] * wt;
                }
                cca += ch.cca[p] * wt;
                par += ch.par[p] * wt;
                hl += ch.health[p] * wt;
                for c in 0..4 {
                    eco[c] += ch.eco[p][c] * wt;
                }
                wsum += wt;
            }
            if wsum > 0.0 {
                let inv = 1.0 / wsum;
                col.iter_mut().for_each(|v| *v *= inv);
                eco.iter_mut().for_each(|v| *v *= inv);
                cca *= inv;
                par *= inv;
                hl *= inv;
            } else {
                par = UNKNOWN_LIGHT;
                hl = 1.0;
            }
            colors.push(Color::from_rgb(col[0], col[1], col[2]));
            uvs.push(Vector2::new(mat_norm, cca));
            uv2s.push(Vector2::new(par, hl));
            for c in eco {
                custom0.push(to_byte(c));
            }
            let fines = node_value(s, &s.fines_active, i, k);
            let fresh = node_value(s, &s.fresh, i, k);
            for b in [255u8, to_byte(fines * FINES_X), to_byte(fresh), 255] {
                custom1.push(b);
            }
        }
    }
    let mut idx = PackedInt32Array::new();
    for k in 0..nnz - 1 {
        for i in 0..nnx - 1 {
            let a = (i + nnx * k) as i32;
            let b = a + 1;
            let c = a + nnx as i32;
            let d = c + 1;
            // Godot front faces are clockwise seen from above
            for t in [a, b, c, b, d, c] {
                idx.push(t);
            }
        }
    }
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
    arrays.set(ArrayType::CUSTOM0.ord() as usize, &custom0.to_variant());
    arrays.set(ArrayType::CUSTOM1.ord() as usize, &custom1.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &idx.to_variant());
    let custom_flags = ArrayFormat::from_ord(
        ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord())
            | ((ArrayCustomFormat::RGBA8_UNORM.ord() as u64) << ArrayFormat::CUSTOM1_SHIFT.ord()),
    );
    mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &arrays)
        .flags(custom_flags)
        .done();
}

/// One glass wall: the run of wall columns along it and where the glass is.
struct Wall {
    cells: Vec<usize>,
    /// Along-wall coordinate of each column's lower edge (m), one more than `cells`.
    edges: Vec<f32>,
    /// `true` when the wall is at constant z (front/back).
    along_x: bool,
    /// The glass plane coordinate (z or x), nudged inside.
    plane: f32,
    normal: [f32; 3],
}

fn walls(s: &SandSurface, world: &ReefWorld, inset: f32) -> Vec<Wall> {
    let tank = world.config.dimensions;
    let ex = |n: usize| (0..=n).map(|i| i as f32 * s.dx).collect::<Vec<_>>();
    vec![
        Wall {
            cells: (0..s.nx).map(|i| idx_2d(i, s.nz - 1, s.nx)).collect(),
            edges: ex(s.nx),
            along_x: true,
            plane: tank.depth_z - inset,
            normal: [0.0, 0.0, 1.0],
        },
        Wall {
            cells: (0..s.nx).map(|i| idx_2d(i, 0, s.nx)).collect(),
            edges: ex(s.nx),
            along_x: true,
            plane: inset,
            normal: [0.0, 0.0, -1.0],
        },
        Wall {
            cells: (0..s.nz).map(|k| idx_2d(0, k, s.nx)).collect(),
            edges: ex(s.nz),
            along_x: false,
            plane: inset,
            normal: [-1.0, 0.0, 0.0],
        },
        Wall {
            cells: (0..s.nz).map(|k| idx_2d(s.nx - 1, k, s.nx)).collect(),
            edges: ex(s.nz),
            along_x: false,
            plane: tank.length_x - inset,
            normal: [1.0, 0.0, 0.0],
        },
    ]
}

/// Push the sand seen through the glass: one quad per wall column and `2 mm` slice, coloured
/// by `chem_color(x, y, z) -> (ox_frac, h2s_stain, depth_frac)` (or the fines / age overlays,
/// `bed_mode` 6 and 7). Vertex `COLOR.a` is how long
/// the slice has been buried (`0` fresh .. `1` after ~6 weeks); `UV2` is
/// `(depth below the surface / 0.1 m, fines fraction)`.
#[allow(clippy::too_many_arguments)]
pub fn push_wall_strata(
    world: &ReefWorld,
    bed_mode: i32,
    verts: &mut PackedVector3Array,
    norms: &mut PackedVector3Array,
    colors: &mut PackedColorArray,
    uvs: &mut PackedVector2Array,
    uv2s: &mut PackedVector2Array,
    chem_color: &dyn Fn(f32, f32, f32) -> Color,
) {
    let s = &world.sand;
    const AGE_SCALE_S: f32 = 42.0 * 86_400.0;
    let inset = cutaway_inset(bed_mode != 0);
    for wall in walls(s, world, inset) {
        let n = Vector3::new(wall.normal[0], wall.normal[1], wall.normal[2]);
        let m = wall.cells.len();
        // Surface height at the column edges (shared, so the top line is continuous)
        let edge_h: Vec<f32> = (0..=m)
            .map(|e| {
                let a = wall.cells[e.min(m - 1)];
                let b = wall.cells[e.saturating_sub(1)];
                0.5 * (s.h[a] + s.h[b])
            })
            .collect();
        let pos = |u: f32, y: f32| -> Vector3 {
            if wall.along_x {
                Vector3::new(u, y, wall.plane)
            } else {
                Vector3::new(wall.plane, y, u)
            }
        };
        for (j, &c) in wall.cells.iter().enumerate() {
            let Some((fines, age)) = s.wall_column(c) else {
                continue;
            };
            // Each wall stops where it meets its neighbours, `inset` in from the corner
            // glass: run on to the glass, it would stand inside the corner sand column, in
            // front of the grains there
            let len = *wall.edges.last().unwrap_or(&0.0);
            let u0 = wall.edges[j].max(inset);
            let u1 = wall.edges[j + 1].min(len - inset);
            if u1 <= u0 {
                continue;
            }
            let um = 0.5 * (u0 + u1);
            let top0 = edge_h[j];
            let top1 = edge_h[j + 1];
            let top_m = s.h[c];
            let n_full = (((top0.max(top1)) - s.base_y) / WALL_BIN_M).ceil() as usize;
            for b in 0..n_full.min(fines.len()) {
                let ya = s.base_y + b as f32 * WALL_BIN_M;
                let yb = ya + WALL_BIN_M;
                // Clip the slice to the sloping surface line
                let y0a = ya.min(top0);
                let y1a = ya.min(top1);
                let y0b = yb.min(top0);
                let y1b = yb.min(top1);
                if y0b - y0a < 1e-5 && y1b - y1a < 1e-5 {
                    continue;
                }
                let ym = 0.5 * (ya + yb.min(top_m));
                let (wx, wz) = if wall.along_x {
                    (um, wall.plane)
                } else {
                    (wall.plane, um)
                };
                let age_n = 1.0 - (-age[b] / AGE_SCALE_S).exp();
                let f = fines[b];
                let cc = match bed_mode {
                    6 => crate::paint::colormap_viridis((f / FINES_FULL).clamp(0.0, 1.0)),
                    7 => crate::paint::colormap_viridis(age_n),
                    _ => chem_color(wx, ym, wz),
                };
                let col = Color::from_rgba(cc.r, cc.g, cc.b, age_n);
                let corners = [
                    (pos(u0, y0a), top0 - y0a),
                    (pos(u1, y1a), top1 - y1a),
                    (pos(u1, y1b), top1 - y1b),
                    (pos(u0, y0b), top0 - y0b),
                ];
                for &q in &[0usize, 1, 2, 0, 2, 3] {
                    let (p, depth) = corners[q];
                    verts.push(p);
                    norms.push(n);
                    colors.push(col);
                    uvs.push(Vector2::new(0.0, (ym - s.base_y) / HEIGHT_UV_M));
                    uv2s.push(Vector2::new(depth.max(0.0) / DEPTH_UV_M, f));
                }
            }
        }
    }
}
