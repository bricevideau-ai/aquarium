//! Surface Nets quad extractor and 2D Surface Patch Graph baker.
//!
//! Produces:
//! - Smooth manifold quad topology (`quad_indices: Vec<[u32; 4]>`, 1-to-1 with
//!   `SurfacePatchGraph` patches for zero-remapping ANARI `quad` geometry & VTK `.vtp`).
//! - Derived triangle indices (`tri_indices: Vec<u32>`) for Godot 4 rendering.
//! - Symmetric CSR neighbor adjacency for Phase 2 CCA radial spread & Phase 4 snail pathfinding.
//! - `sand_open_fraction[30 * 20]` and `sand_height_2d[30 * 20]` for Phase 2 Darcy percolation.

use std::collections::HashMap;

use reef_kernels::{idx_2d, idx_3d, GridDims2D, GridDims3D, PatchMaterial};

use crate::aquascape::{AquascapeField, FOOT_M, OVER_SAND_M};
use crate::proc_mesh::{cross, dot, sub};

/// Combined quad + triangle surface mesh matching `SurfacePatchGraph` 1-to-1 per quad.
#[derive(Clone, Debug)]
pub struct SurfaceMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Native quad topology (length == `SurfacePatchGraph::len()`).
    pub quad_indices: Vec<[u32; 4]>,
    /// Derived triangle indices (2 triangles per quad, length == `6 * quad_indices.len()`).
    pub tri_indices: Vec<u32>,
}

/// Structure-of-Arrays 2D surface patch manifold covering LiveRock, SandTop, and interior Glass walls.
#[derive(Clone, Debug)]
pub struct SurfacePatchGraph {
    pub pos_x: Vec<f32>,
    pub pos_y: Vec<f32>,
    pub pos_z: Vec<f32>,
    pub norm_x: Vec<f32>,
    pub norm_y: Vec<f32>,
    pub norm_z: Vec<f32>,
    pub area_m2: Vec<f32>,
    /// `PatchMaterial as u8`
    pub material: Vec<u8>,
    /// Index of adjacent `2 cm` bulk water cell (`GridDims3D`).
    pub bulk_cell_idx: Vec<u32>,
    /// Local interior rock thickness along `-normal` in meters (for Phase 2 live-rock 1D pore shells).
    pub rock_depth_m: Vec<f32>,
    /// CSR adjacency offsets (`len == n_patches + 1`).
    pub nbr_offsets: Vec<u32>,
    /// CSR neighbor patch indices.
    pub nbr_indices: Vec<u32>,
    /// Center-to-center distance to each neighbor in meters.
    pub nbr_dist_m: Vec<f32>,
}

impl SurfacePatchGraph {
    #[inline]
    pub fn len(&self) -> usize {
        self.pos_x.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pos_x.is_empty()
    }

    /// Middle of a patch (m).
    #[inline]
    pub fn pos(&self, patch: usize) -> [f32; 3] {
        [self.pos_x[patch], self.pos_y[patch], self.pos_z[patch]]
    }

    /// Unit vector away from the surface.
    #[inline]
    pub fn normal(&self, patch: usize) -> [f32; 3] {
        [self.norm_x[patch], self.norm_y[patch], self.norm_z[patch]]
    }

    #[inline]
    pub fn neighbors(&self, patch: usize) -> &[u32] {
        let s = self.nbr_offsets[patch] as usize;
        let e = self.nbr_offsets[patch + 1] as usize;
        &self.nbr_indices[s..e]
    }
}

/// Complete baked Phase 0 static geometry bundle consumed by Phase 1–4 solvers and visualizers.
#[derive(Clone, Debug)]
pub struct BakedAquascape {
    pub field: AquascapeField,
    pub lbm_dims: GridDims3D,
    pub bulk_dims: GridDims3D,
    pub col_dims: GridDims2D,
    pub mesh: SurfaceMesh,
    pub patches: SurfacePatchGraph,
    /// Per `2 cm` column (`30 x 20`): open sand fraction (`1.0` = open to water, `0.0` = sealed by rock).
    pub sand_open_fraction: Vec<f32>,
    /// Per `2 cm` column (`30 x 20`): mean sand top elevation `y_sand` in meters.
    pub sand_height_2d: Vec<f32>,
    /// Per `2 cm` column: lowest and highest rock within the bed (m), `[MAX, MIN]` where there is none.
    pub rock_in_bed_2d: Vec<[f32; 2]>,
    /// Overall fraction of sand bed left open to water (Jaubert breathing metric).
    pub total_open_sand_fraction: f32,
}

const CUBE_CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];

const CUBE_EDGES: [[usize; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

fn quad_area_and_normal(p: [[f32; 3]; 4]) -> (f32, [f32; 3]) {
    let c1 = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    let c2 = cross(sub(p[2], p[0]), sub(p[3], p[0]));
    let sum = [c1[0] + c2[0], c1[1] + c2[1], c1[2] + c2[2]];
    let len = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
    if len > 1e-12 {
        (0.5 * len, [sum[0] / len, sum[1] / len, sum[2] / len])
    } else {
        (0.0, [0.0, 1.0, 0.0])
    }
}

/// Cells (m) of the water flow, of the water and light, twice as large, and of the rock surface.
const FLOW_CELL_M: f32 = 0.01;
const WATER_CELL_M: f32 = 0.02;
const ROCK_CELL_M: f32 = 0.005;
/// The grid of the water starts this far below the mean height of the sand (m), and has at least this height (m)
/// and so many cells along each axis.
const BELOW_SAND_M: f32 = 0.04;
const LEAST_WATER_M: f32 = 0.10;
const LEAST_CELLS: f32 = 4.0;
/// How much of the sand in a cell is open is looked up at so many points along each of its sides. With less than
/// this share open, it gets no patch of sand.
const LOOKS: usize = 4;
const LEAST_OPEN: f32 = 0.05;
/// Smaller patches of rock are left out (m^2), and so are those that close it off at the sand: this near above the
/// sand (m) and facing down (y of the normal).
const LEAST_AREA_M2: f32 = 1e-8;
const CAP_M: f32 = 0.001;
const CAP_DOWN: f32 = -0.75;
/// Step to either side for the slope of the sand (m).
const SAND_SLOPE_M: f32 = 0.005;
/// The water of a patch is looked up this far off it (m).
const IN_FRONT_M: f32 = 0.01;
/// How deep the rock is behind a patch is looked up in so many steps of this length (m).
const DEPTH_STEPS: usize = 20;
const DEPTH_STEP_M: f32 = 0.003;
/// Animals can walk from sand to rock and glass where these are this near above the sand, and the middles of the
/// patches this near to each other (m). Rock that faces down more than `SEAM_DOWN` (y of the normal) has no such
/// way.
const ROCK_SEAM_M: [f32; 2] = [0.018, 0.020];
const GLASS_SEAM_M: [f32; 2] = [0.026, 0.024];
const SEAM_DOWN: f32 = -0.25;
/// Steps in which rock in the bed is looked for (m).
const BED_STEP_M: f32 = 0.005;
/// Patches of glass lie this far inside the pane (m), and the sand at the pane is looked up this far inside (m).
const PANE_M: f32 = 0.001;
const PANE_SAND_M: f32 = 0.002;

/// Bake the procedural aquascape into exact `2x`-aligned grids, Surface Nets quads,
/// CSR `SurfacePatchGraph`, and Jaubert `sand_open_fraction`.
pub fn bake_aquascape(field: AquascapeField) -> BakedAquascape {
    let tank = field.tank;

    // Exact 2x-aligned simulation grid dimensions (Phase 2 interface contract #1)
    let dx_lbm = FLOW_CELL_M;
    let dx_bulk = WATER_CELL_M;
    let y_active_min = (field.bed.plenum_height_m + field.bed.sand_mean_depth_m - BELOW_SAND_M)
        .max(field.bed.plenum_height_m);
    let y_span = (tank.water_surface_y - y_active_min).max(LEAST_WATER_M);

    let nx_bulk = (tank.length_x / dx_bulk).round().max(LEAST_CELLS) as u32;
    let ny_bulk = (y_span / dx_bulk).round().max(LEAST_CELLS) as u32;
    let nz_bulk = (tank.depth_z / dx_bulk).round().max(LEAST_CELLS) as u32;

    let lbm_dims = GridDims3D::new(
        nx_bulk * 2,
        ny_bulk * 2,
        nz_bulk * 2,
        dx_lbm,
        [0.0, tank.water_surface_y - (ny_bulk as f32) * dx_bulk, 0.0],
    );
    let bulk_dims = GridDims3D::new(nx_bulk, ny_bulk, nz_bulk, dx_bulk, lbm_dims.origin);
    let col_dims = GridDims2D::new(nx_bulk, nz_bulk, dx_bulk, 0.0, 0.0);

    // 1. Bake 2D sand height and open-sand footprint mask (4x4 subsamples per 2 cm column)
    let n_cols = col_dims.len();
    let mut sand_height_2d = vec![0.0_f32; n_cols];
    let mut sand_open_fraction = vec![1.0_f32; n_cols];
    let mut rock_in_bed_2d = vec![[f32::MAX, f32::MIN]; n_cols];
    let mut open_sum = 0.0_f32;

    for iz in 0..nz_bulk as usize {
        for ix in 0..nx_bulk as usize {
            let cx = (ix as f32 + 0.5) * dx_bulk;
            let cz = (iz as f32 + 0.5) * dx_bulk;
            let col = idx_2d(ix, iz, nx_bulk as usize);
            sand_height_2d[col] = field.sand_height(cx, cz);
            rock_in_bed_2d[col] = rock_in_bed(&field, cx, cz);

            let mut open_count = 0u32;
            for sz in 0..LOOKS {
                for sx in 0..LOOKS {
                    let x = ix as f32 * dx_bulk + (sx as f32 + 0.5) * (dx_bulk / LOOKS as f32);
                    let z = iz as f32 * dx_bulk + (sz as f32 + 0.5) * (dx_bulk / LOOKS as f32);
                    let ys = field.sand_height(x, z);
                    if field.eval_rock_sdf([x, ys + OVER_SAND_M, z]) > 0.0 {
                        open_count += 1;
                    }
                }
            }
            let frac = open_count as f32 / (LOOKS * LOOKS) as f32;
            sand_open_fraction[col] = frac;
            open_sum += frac;
        }
    }
    let total_open_sand_fraction = open_sum / (n_cols as f32);

    // 2. Surface Nets extraction of live rock on a 5 mm grid above the sand bed
    let ds = ROCK_CELL_M;
    let y0 = (lbm_dims.origin[1]).max(field.bed.plenum_height_m + field.bed.buried_m());
    let sx = (tank.length_x / ds).round() as usize + 1;
    let sy = ((tank.water_surface_y - y0) / ds).round() as usize + 1;
    let sz = (tank.depth_z / ds).round() as usize + 1;

    // Sample rock SDF clipped below sand surface (`max(rock_sdf, y_sand - y - 0.002)`)
    // so buried bases close cleanly at the sand plane without useless underground geometry.
    let mut sdf = vec![1.0_f32; sx * sy * sz];
    for iz in 0..sz {
        let z = iz as f32 * ds;
        for ix in 0..sx {
            let x = ix as f32 * ds;
            let ys = field.sand_height(x, z) - FOOT_M;
            for iy in 0..sy {
                let y = y0 + iy as f32 * ds;
                let d_rock = field.eval_rock_sdf([x, y, z]);
                let d_clip = ys - y; // negative above sand, positive below sand
                sdf[idx_3d(ix, iy, iz, sx, sy)] = d_rock.max(d_clip);
            }
        }
    }

    let cx_n = sx - 1;
    let cy_n = sy - 1;
    let cz_n = sz - 1;
    let mut cell_to_vert = vec![u32::MAX; cx_n * cy_n * cz_n];
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut quad_indices: Vec<[u32; 4]> = Vec::new();
    let mut quad_materials: Vec<u8> = Vec::new();

    // Place one vertex per sign-changing 5 mm cube
    for iz in 0..cz_n {
        for iy in 0..cy_n {
            for ix in 0..cx_n {
                let mut vals = [0.0_f32; 8];
                let mut mask = 0u8;
                for (c, off) in CUBE_CORNERS.iter().enumerate() {
                    let v = sdf[idx_3d(ix + off[0], iy + off[1], iz + off[2], sx, sy)];
                    vals[c] = v;
                    if v < 0.0 {
                        mask |= 1 << c;
                    }
                }
                if mask == 0 || mask == 0xff {
                    continue;
                }

                // Average edge crossing positions
                let mut acc = [0.0_f32; 3];
                let mut count = 0u32;
                for [a, b] in CUBE_EDGES {
                    let va = vals[a];
                    let vb = vals[b];
                    if (va < 0.0) != (vb < 0.0) {
                        let t = (va / (va - vb)).clamp(0.0, 1.0);
                        let ca = CUBE_CORNERS[a];
                        let cb = CUBE_CORNERS[b];
                        acc[0] +=
                            (ix as f32 + ca[0] as f32 + t * (cb[0] as f32 - ca[0] as f32)) * ds;
                        acc[1] += y0
                            + (iy as f32 + ca[1] as f32 + t * (cb[1] as f32 - ca[1] as f32)) * ds;
                        acc[2] +=
                            (iz as f32 + ca[2] as f32 + t * (cb[2] as f32 - ca[2] as f32)) * ds;
                        count += 1;
                    }
                }
                if count == 0 {
                    continue;
                }
                let p = [
                    acc[0] / count as f32,
                    acc[1] / count as f32,
                    acc[2] / count as f32,
                ];
                let n = field.eval_rock_normal(p);
                let v_idx = positions.len() as u32;
                positions.push(p);
                normals.push(n);
                cell_to_vert[idx_3d(ix, iy, iz, cx_n, cy_n)] = v_idx;
            }
        }
    }

    // Helper to emit a properly oriented rock quad (skipping flat bottom sand-clip caps)
    let mut emit_rock_quad = |v0: u32, v1: u32, v2: u32, v3: u32, flip: bool| {
        if v0 == u32::MAX || v1 == u32::MAX || v2 == u32::MAX || v3 == u32::MAX {
            return;
        }
        let q = if flip {
            [v0, v3, v2, v1]
        } else {
            [v0, v1, v2, v3]
        };
        let p = [
            positions[q[0] as usize],
            positions[q[1] as usize],
            positions[q[2] as usize],
            positions[q[3] as usize],
        ];
        let (area, geom_n) = quad_area_and_normal(p);
        if area < LEAST_AREA_M2 {
            return;
        }
        let center_y = 0.25 * (p[0][1] + p[1][1] + p[2][1] + p[3][1]);
        let center_x = 0.25 * (p[0][0] + p[1][0] + p[2][0] + p[3][0]);
        let center_z = 0.25 * (p[0][2] + p[1][2] + p[2][2] + p[3][2]);
        let ys = field.sand_height(center_x, center_z);
        if center_y < ys + CAP_M && geom_n[1] < CAP_DOWN {
            return;
        }
        // Ensure winding matches outward SDF normal
        let sdf_n = field.eval_rock_normal([center_x, center_y, center_z]);
        let oriented = if dot(geom_n, sdf_n) < 0.0 {
            [q[0], q[3], q[2], q[1]]
        } else {
            q
        };
        quad_indices.push(oriented);
        quad_materials.push(PatchMaterial::LiveRock as u8);
    };

    // Emit Surface Nets quads across sign-changing interior grid edges along X, Y, Z
    for iz in 1..cz_n {
        for iy in 1..cy_n {
            for ix in 1..cx_n {
                let s0 = sdf[idx_3d(ix, iy, iz, sx, sy)];

                // Edge along X: (ix, iy, iz) -> (ix+1, iy, iz)
                if ix + 1 < sx {
                    let s1 = sdf[idx_3d(ix + 1, iy, iz, sx, sy)];
                    if (s0 < 0.0) != (s1 < 0.0) {
                        let v0 = cell_to_vert[idx_3d(ix, iy - 1, iz - 1, cx_n, cy_n)];
                        let v1 = cell_to_vert[idx_3d(ix, iy, iz - 1, cx_n, cy_n)];
                        let v2 = cell_to_vert[idx_3d(ix, iy, iz, cx_n, cy_n)];
                        let v3 = cell_to_vert[idx_3d(ix, iy - 1, iz, cx_n, cy_n)];
                        emit_rock_quad(v0, v1, v2, v3, s0 < 0.0);
                    }
                }
                // Edge along Y: (ix, iy, iz) -> (ix, iy+1, iz)
                if iy + 1 < sy {
                    let s1 = sdf[idx_3d(ix, iy + 1, iz, sx, sy)];
                    if (s0 < 0.0) != (s1 < 0.0) {
                        let v0 = cell_to_vert[idx_3d(ix - 1, iy, iz - 1, cx_n, cy_n)];
                        let v1 = cell_to_vert[idx_3d(ix - 1, iy, iz, cx_n, cy_n)];
                        let v2 = cell_to_vert[idx_3d(ix, iy, iz, cx_n, cy_n)];
                        let v3 = cell_to_vert[idx_3d(ix, iy, iz - 1, cx_n, cy_n)];
                        emit_rock_quad(v0, v1, v2, v3, s0 < 0.0);
                    }
                }
                // Edge along Z: (ix, iy, iz) -> (ix, iy, iz+1)
                if iz + 1 < sz {
                    let s1 = sdf[idx_3d(ix, iy, iz + 1, sx, sy)];
                    if (s0 < 0.0) != (s1 < 0.0) {
                        let v0 = cell_to_vert[idx_3d(ix - 1, iy - 1, iz, cx_n, cy_n)];
                        let v1 = cell_to_vert[idx_3d(ix, iy - 1, iz, cx_n, cy_n)];
                        let v2 = cell_to_vert[idx_3d(ix, iy, iz, cx_n, cy_n)];
                        let v3 = cell_to_vert[idx_3d(ix - 1, iy, iz, cx_n, cy_n)];
                        emit_rock_quad(v0, v1, v2, v3, s0 < 0.0);
                    }
                }
            }
        }
    }

    // 3. Append contoured SandTop quad sheet (`30 x 20` columns, skipping cells buried under rock)
    let sand_v_base = positions.len() as u32;
    let snx = nx_bulk as usize + 1;
    let snz = nz_bulk as usize + 1;
    for iz in 0..snz {
        let z = (iz as f32 * dx_bulk).min(tank.depth_z);
        for ix in 0..snx {
            let x = (ix as f32 * dx_bulk).min(tank.length_x);
            let y = field.sand_height(x, z);
            // Finite difference sand normal
            let eps = SAND_SLOPE_M;
            let hx = field.sand_height((x + eps).min(tank.length_x), z)
                - field.sand_height((x - eps).max(0.0), z);
            let hz = field.sand_height(x, (z + eps).min(tank.depth_z))
                - field.sand_height(x, (z - eps).max(0.0));
            let n_raw = [-hx / (2.0 * eps), 1.0, -hz / (2.0 * eps)];
            let nl = (n_raw[0] * n_raw[0] + n_raw[1] * n_raw[1] + n_raw[2] * n_raw[2]).sqrt();
            positions.push([x, y, z]);
            normals.push([n_raw[0] / nl, n_raw[1] / nl, n_raw[2] / nl]);
        }
    }
    for iz in 0..nz_bulk as usize {
        for ix in 0..nx_bulk as usize {
            let col = idx_2d(ix, iz, nx_bulk as usize);
            if sand_open_fraction[col] <= LEAST_OPEN {
                continue;
            }
            let v00 = sand_v_base + (ix + snx * iz) as u32;
            let v10 = sand_v_base + (ix + 1 + snx * iz) as u32;
            let v11 = sand_v_base + (ix + 1 + snx * (iz + 1)) as u32;
            let v01 = sand_v_base + (ix + snx * (iz + 1)) as u32;
            // Winding so normal points +Y (upward into water)
            quad_indices.push([v00, v01, v11, v10]);
            quad_materials.push(PatchMaterial::SandTop as u8);
        }
    }

    // 4. Append interior Glass walls (`Back`, `Front`, `Left`, `Right`) above the sand bed
    //    (Phase 2 contract #3: allows optional CCA/algae colonization & snail grazing on glass)
    append_glass_wall_quads(
        &field,
        &mut positions,
        &mut normals,
        &mut quad_indices,
        &mut quad_materials,
        PatchMaterial::GlassBack,
        nx_bulk as usize,
        ny_bulk as usize,
        dx_bulk,
    );
    append_glass_wall_quads(
        &field,
        &mut positions,
        &mut normals,
        &mut quad_indices,
        &mut quad_materials,
        PatchMaterial::GlassFront,
        nx_bulk as usize,
        ny_bulk as usize,
        dx_bulk,
    );
    append_glass_wall_quads(
        &field,
        &mut positions,
        &mut normals,
        &mut quad_indices,
        &mut quad_materials,
        PatchMaterial::GlassLeft,
        nz_bulk as usize,
        ny_bulk as usize,
        dx_bulk,
    );
    append_glass_wall_quads(
        &field,
        &mut positions,
        &mut normals,
        &mut quad_indices,
        &mut quad_materials,
        PatchMaterial::GlassRight,
        nz_bulk as usize,
        ny_bulk as usize,
        dx_bulk,
    );

    // 5. Build derived triangle indices + SurfacePatchGraph + CSR adjacency
    let n_patches = quad_indices.len();
    let mut tri_indices = Vec::with_capacity(n_patches * 6);
    let mut pos_x = Vec::with_capacity(n_patches);
    let mut pos_y = Vec::with_capacity(n_patches);
    let mut pos_z = Vec::with_capacity(n_patches);
    let mut norm_x = Vec::with_capacity(n_patches);
    let mut norm_y = Vec::with_capacity(n_patches);
    let mut norm_z = Vec::with_capacity(n_patches);
    let mut area_m2 = Vec::with_capacity(n_patches);
    let mut bulk_cell_idx = Vec::with_capacity(n_patches);
    let mut rock_depth_m = Vec::with_capacity(n_patches);

    // Map undirected vertex edge -> adjacent patch ids for O(N) symmetric CSR graph
    let mut edge_to_patches: HashMap<(u32, u32), Vec<u32>> = HashMap::with_capacity(n_patches * 2);

    for (p_idx, q) in quad_indices.iter().enumerate() {
        tri_indices.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
        let pts = [
            positions[q[0] as usize],
            positions[q[1] as usize],
            positions[q[2] as usize],
            positions[q[3] as usize],
        ];
        let (area, gn) = quad_area_and_normal(pts);
        let cx = 0.25 * (pts[0][0] + pts[1][0] + pts[2][0] + pts[3][0]);
        let cy = 0.25 * (pts[0][1] + pts[1][1] + pts[2][1] + pts[3][1]);
        let cz = 0.25 * (pts[0][2] + pts[1][2] + pts[2][2] + pts[3][2]);

        pos_x.push(cx);
        pos_y.push(cy);
        pos_z.push(cz);
        norm_x.push(gn[0]);
        norm_y.push(gn[1]);
        norm_z.push(gn[2]);
        area_m2.push(area);

        // Backing bulk water cell sampled slightly outward along normal
        let sample_pos = [
            cx + gn[0] * IN_FRONT_M,
            cy + gn[1] * IN_FRONT_M,
            cz + gn[2] * IN_FRONT_M,
        ];
        let (bx, by, bz) = bulk_dims.world_to_clamped_cell(sample_pos);
        bulk_cell_idx.push(bulk_dims.idx(bx, by, bz) as u32);

        // Probe local interior rock thickness along -normal (Phase 2 live-rock 1D pore shells)
        let mat = PatchMaterial::from_u8(quad_materials[p_idx]);
        let depth = if mat == PatchMaterial::LiveRock {
            let mut d_in = 0.0_f32;
            for step in 1..=DEPTH_STEPS {
                let t = step as f32 * DEPTH_STEP_M;
                let probe = [cx - gn[0] * t, cy - gn[1] * t, cz - gn[2] * t];
                if field.eval_rock_sdf(probe) <= 0.0 {
                    d_in = t;
                } else {
                    break;
                }
            }
            d_in
        } else {
            0.0
        };
        rock_depth_m.push(depth);

        for e in 0..4 {
            let a = q[e];
            let b = q[(e + 1) & 3];
            let key = if a < b { (a, b) } else { (b, a) };
            edge_to_patches.entry(key).or_default().push(p_idx as u32);
        }
    }

    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n_patches];
    for list in edge_to_patches.values() {
        for i in 0..list.len() {
            for j in (i + 1)..list.len() {
                let a = list[i];
                let b = list[j];
                if !adj[a as usize].contains(&b) {
                    adj[a as usize].push(b);
                }
                if !adj[b as usize].contains(&a) {
                    adj[b as usize].push(a);
                }
            }
        }
    }

    // Stitch lightweight symmetric spatial seam bridges (LiveRock <-> SandTop <-> Glass walls)
    // so grazing snails can traverse the entire connected 3D aquarium (rock -> sand -> glass),
    // while CCA/algae vegetative spread remains strictly material-isolated via `nb_mat == mat`.
    let sand_indices: Vec<usize> = (0..n_patches)
        .filter(|&i| PatchMaterial::from_u8(quad_materials[i]) == PatchMaterial::SandTop)
        .collect();
    let mut link_sym = |a: usize, b: usize| {
        let au = a as u32;
        let bu = b as u32;
        if a != b && !adj[a].contains(&bu) {
            adj[a].push(bu);
            adj[b].push(au);
        }
    };

    for i in 0..n_patches {
        let mat = PatchMaterial::from_u8(quad_materials[i]);
        let cx = pos_x[i];
        let cy = pos_y[i];
        let cz = pos_z[i];
        let ys = field.sand_height(cx, cz);

        let max_d2 = match mat {
            PatchMaterial::LiveRock if cy <= ys + ROCK_SEAM_M[0] && norm_y[i] > SEAM_DOWN => {
                ROCK_SEAM_M[1] * ROCK_SEAM_M[1]
            }
            PatchMaterial::GlassBack
            | PatchMaterial::GlassFront
            | PatchMaterial::GlassLeft
            | PatchMaterial::GlassRight
                if cy <= ys + GLASS_SEAM_M[0] =>
            {
                GLASS_SEAM_M[1] * GLASS_SEAM_M[1]
            }
            _ => continue,
        };

        let mut best_sand = None;
        let mut best_d2 = max_d2;
        for &si in &sand_indices {
            let dx = pos_x[si] - cx;
            let dy = pos_y[si] - cy;
            let dz = pos_z[si] - cz;
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 < best_d2 {
                best_d2 = d2;
                best_sand = Some(si);
            }
        }
        if let Some(si) = best_sand {
            link_sym(i, si);
        }
    }

    let mut nbr_offsets = Vec::with_capacity(n_patches + 1);
    let mut nbr_indices = Vec::with_capacity(n_patches * 4);
    let mut nbr_dist_m = Vec::with_capacity(n_patches * 4);
    nbr_offsets.push(0u32);
    for i in 0..n_patches {
        adj[i].sort_unstable();
        for &nb in &adj[i] {
            let j = nb as usize;
            let dx = pos_x[i] - pos_x[j];
            let dy = pos_y[i] - pos_y[j];
            let dz = pos_z[i] - pos_z[j];
            nbr_indices.push(nb);
            nbr_dist_m.push((dx * dx + dy * dy + dz * dz).sqrt());
        }
        nbr_offsets.push(nbr_indices.len() as u32);
    }

    BakedAquascape {
        field,
        lbm_dims,
        bulk_dims,
        col_dims,
        mesh: SurfaceMesh {
            positions,
            normals,
            quad_indices,
            tri_indices,
        },
        patches: SurfacePatchGraph {
            pos_x,
            pos_y,
            pos_z,
            norm_x,
            norm_y,
            norm_z,
            area_m2,
            material: quad_materials,
            bulk_cell_idx,
            rock_depth_m,
            nbr_offsets,
            nbr_indices,
            nbr_dist_m,
        },
        sand_open_fraction,
        sand_height_2d,
        rock_in_bed_2d,
        total_open_sand_fraction,
    }
}

/// Lowest and highest rock in the bed at `(x, z)`, in steps of `BED_STEP_M`.
fn rock_in_bed(field: &AquascapeField, x: f32, z: f32) -> [f32; 2] {
    let floor = field.bed.plenum_height_m;
    let steps = ((field.sand_height(x, z) - floor) / BED_STEP_M) as usize;
    (0..=steps)
        .map(|k| floor + k as f32 * BED_STEP_M)
        .filter(|&y| field.eval_rock_sdf([x, y, z]) < 0.0)
        .fold([f32::MAX, f32::MIN], |[lo, hi], y| [lo.min(y), hi.max(y)])
}

#[allow(clippy::too_many_arguments)]
fn append_glass_wall_quads(
    field: &AquascapeField,
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    quad_indices: &mut Vec<[u32; 4]>,
    quad_materials: &mut Vec<u8>,
    mat: PatchMaterial,
    nu: usize,
    nv: usize,
    dx: f32,
) {
    let tank = field.tank;
    let y_top = tank.water_surface_y;
    let y_bot = (y_top - nv as f32 * dx).max(field.bed.plenum_height_m + field.bed.buried_m());
    let v_base = positions.len() as u32;
    let su = nu + 1;
    let sv = nv + 1;

    let inward_n = match mat {
        PatchMaterial::GlassBack => [0.0, 0.0, 1.0],
        PatchMaterial::GlassFront => [0.0, 0.0, -1.0],
        PatchMaterial::GlassLeft => [1.0, 0.0, 0.0],
        PatchMaterial::GlassRight => [-1.0, 0.0, 0.0],
        _ => [0.0, 1.0, 0.0],
    };

    for iv in 0..sv {
        let y = (y_bot + iv as f32 * dx).min(y_top);
        for iu in 0..su {
            let u = iu as f32 * dx;
            let p = match mat {
                PatchMaterial::GlassBack => [u.min(tank.length_x), y, PANE_M],
                PatchMaterial::GlassFront => [u.min(tank.length_x), y, tank.depth_z - PANE_M],
                PatchMaterial::GlassLeft => [PANE_M, y, u.min(tank.depth_z)],
                PatchMaterial::GlassRight => [tank.length_x - PANE_M, y, u.min(tank.depth_z)],
                _ => [0.0, y, 0.0],
            };
            positions.push(p);
            normals.push(inward_n);
        }
    }

    for iv in 0..nv {
        let cy = y_bot + (iv as f32 + 0.5) * dx;
        for iu in 0..nu {
            let cu = (iu as f32 + 0.5) * dx;
            let (cx, cz) = match mat {
                PatchMaterial::GlassBack => (cu.min(tank.length_x), PANE_SAND_M),
                PatchMaterial::GlassFront => (cu.min(tank.length_x), tank.depth_z - PANE_SAND_M),
                PatchMaterial::GlassLeft => (PANE_SAND_M, cu.min(tank.depth_z)),
                PatchMaterial::GlassRight => (tank.length_x - PANE_SAND_M, cu.min(tank.depth_z)),
                _ => (0.0, 0.0),
            };
            // Only emit glass patches above the sand line
            if cy < field.sand_height(cx, cz) {
                continue;
            }
            let v00 = v_base + (iu + su * iv) as u32;
            let v10 = v_base + (iu + 1 + su * iv) as u32;
            let v11 = v_base + (iu + 1 + su * (iv + 1)) as u32;
            let v01 = v_base + (iu + su * (iv + 1)) as u32;
            let q = match mat {
                PatchMaterial::GlassBack | PatchMaterial::GlassRight => [v00, v10, v11, v01],
                PatchMaterial::GlassFront | PatchMaterial::GlassLeft => [v00, v01, v11, v10],
                _ => [v00, v10, v11, v01],
            };
            quad_indices.push(q);
            quad_materials.push(mat as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AquascapeConfig, AquascapePreset, JaubertBedConfig, TankDimensions};

    #[test]
    fn all_presets_preserve_jaubert_open_sand_and_symmetric_csr() {
        let tank = TankDimensions::default();
        let bed = JaubertBedConfig::default();

        for preset in [
            AquascapePreset::CentralBommie,
            AquascapePreset::TwinIslandCanyon,
            AquascapePreset::ReefSlopeLedge,
        ] {
            let cfg = AquascapeConfig {
                seed: 42,
                preset,
                max_sand_coverage: 0.35,
                ..Default::default()
            };
            let field = AquascapeField::from_config(tank, bed.clone(), &cfg);
            let baked = bake_aquascape(field);

            assert!(
                baked.total_open_sand_fraction >= 0.60,
                "Preset {:?} covered too much Jaubert sand: open={:.2}",
                preset,
                baked.total_open_sand_fraction
            );
            assert_eq!(baked.mesh.quad_indices.len(), baked.patches.len());
            assert_eq!(baked.mesh.tri_indices.len(), baked.patches.len() * 6);
            assert!(baked.patches.len() > 500);

            // Check exact 2x alignment
            assert_eq!(baked.lbm_dims.nx, baked.bulk_dims.nx * 2);
            assert_eq!(baked.lbm_dims.ny, baked.bulk_dims.ny * 2);
            assert_eq!(baked.lbm_dims.nz, baked.bulk_dims.nz * 2);

            // Check symmetric CSR adjacency and no NaNs
            for i in 0..baked.patches.len() {
                assert!(baked.patches.area_m2[i].is_finite() && baked.patches.area_m2[i] > 0.0);
                for &nb in baked.patches.neighbors(i) {
                    assert!(
                        baked.patches.neighbors(nb as usize).contains(&(i as u32)),
                        "Asymmetric CSR edge between {} and {}",
                        i,
                        nb
                    );
                }
            }
        }
    }
}
