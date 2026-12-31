//! Cut faces of the reef: where a vertical section plane slices the tank, the sand below it
//! (natural look or a porewater overlay, read from the simulation's sand cells) and the solid
//! inside of the rock. The shaders drop everything in front of the plane
//! (`section_cut.gdshaderinc`); these faces close what they leave open.

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use crate::paint::{DEPTH_UV_M, FINES_FULL};
use reef_core::sandbed::WALL_BIN_M;
use reef_core::ReefWorld;
use reef_kernels::idx_2d;
use reef_procgen::proc_mesh::ProcMesh;

/// The section faces stop this far short of the glass (m), like the data cutaway.
const EDGE_INSET_M: f32 = 0.001;
/// `UV.x` tag of the sand face in `sand_cutaway.gdshader` (below 0.25: sand).
const TAG_SAND: f32 = 0.1;
/// `UV.x` tag of the plenum void when it shows data.
const TAG_PLENUM: f32 = 0.35;
/// `UV.x` tag of plain coloured parts.
const TAG_PLAIN: f32 = 2.0;

/// A vertical plane across the tank, seen from the side `sign` points to.
#[derive(Clone, Copy, Debug)]
pub struct SectionPlane {
    /// `true`: constant z (cut along the tank's length), `false`: constant x.
    pub along_x: bool,
    /// The plane's z or x (m).
    pub pos: f32,
    /// `+1` / `-1`: which side was removed.
    pub sign: f32,
}

impl SectionPlane {
    /// World point from the coordinate along the plane and the height.
    fn point(&self, u: f32, y: f32) -> [f32; 3] {
        if self.along_x {
            [u, y, self.pos]
        } else {
            [self.pos, y, u]
        }
    }

    fn normal(&self) -> Vector3 {
        if self.along_x {
            Vector3::new(0.0, 0.0, self.sign)
        } else {
            Vector3::new(self.sign, 0.0, 0.0)
        }
    }

    /// `(coordinate along the plane, height, signed distance)` of a world point.
    fn local(&self, p: [f32; 3]) -> (f32, f32, f32) {
        if self.along_x {
            (p[0], p[1], p[2] - self.pos)
        } else {
            (p[2], p[1], p[0] - self.pos)
        }
    }
}

/// A slab of a filled outline between two heights: `(y0, y1, [u left, u right] at y0, at y1)`.
type Slab = (f32, f32, [f32; 2], [f32; 2]);

/// Widest crack in the rock mesh to bridge (m).
const MAX_CRACK_M: f32 = 0.008;

/// Where the outline of an open mesh has loose ends, close it: ends at or below `ground(u)`
/// (the rock mesh has no underside where it stands on the sand) go straight down to `floor`,
/// where the sand face covers them; other ends (cracks) are joined to the nearest one.
fn close_outline(segs: &mut Vec<[f32; 4]>, ground: &dyn Fn(f32) -> f32, floor: f32) {
    let mut count = std::collections::BTreeMap::<(u32, u32), i32>::new();
    for s in segs.iter() {
        for (y, u) in [(s[0], s[1]), (s[2], s[3])] {
            *count.entry((y.to_bits(), u.to_bits())).or_default() += 1;
        }
    }
    let mut ends: Vec<[f32; 2]> = Vec::new();
    for ((y, u), n) in count {
        let (y, u) = (f32::from_bits(y), f32::from_bits(u));
        if n % 2 == 0 {
            continue;
        }
        if y <= ground(u) {
            segs.push([floor.min(y), u, y, u]);
        } else {
            ends.push([y, u]);
        }
    }
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for i in 0..ends.len() {
        for j in i + 1..ends.len() {
            let d = (ends[i][0] - ends[j][0]).hypot(ends[i][1] - ends[j][1]);
            if d < MAX_CRACK_M {
                pairs.push((d, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used = vec![false; ends.len()];
    for (_, i, j) in pairs {
        if !used[i] && !used[j] {
            used[i] = true;
            used[j] = true;
            let (a, b) = if ends[i][0] <= ends[j][0] {
                (ends[i], ends[j])
            } else {
                (ends[j], ends[i])
            };
            segs.push([a[0], a[1], b[0], b[1]]);
        }
    }
}

/// Fill the outline where `plane` cuts the surface `mesh`, as trapezoids between consecutive
/// heights of the outline's corners (even-odd rule). See [`close_outline`] for `ground` and
/// `floor`.
fn slice_mesh(
    mesh: &ProcMesh,
    plane: &SectionPlane,
    ground: &dyn Fn(f32) -> f32,
    floor: f32,
) -> Vec<Slab> {
    // Outline segments as (y low, u, y high, u)
    let mut segs: Vec<[f32; 4]> = Vec::new();
    for t in mesh.indices.chunks_exact(3) {
        let v = [t[0], t[1], t[2]].map(|i| plane.local(mesh.positions[i as usize]));
        // A vertex exactly on the plane counts as behind it, so every triangle gives 0 or 2 cuts
        let side = v.map(|p| p.2 > 0.0);
        if side[0] == side[1] && side[1] == side[2] {
            continue;
        }
        let mut cut = [(0.0f32, 0.0f32); 2];
        let mut n = 0;
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            if side[i] != side[j] {
                // Same end first for both triangles sharing the edge: bit-identical points
                let (a, b) = if side[i] { (v[j], v[i]) } else { (v[i], v[j]) };
                let s = a.2 / (a.2 - b.2);
                cut[n] = (a.0 + s * (b.0 - a.0), a.1 + s * (b.1 - a.1));
                n += 1;
            }
        }
        let (p, q) = if cut[0].1 <= cut[1].1 {
            (cut[0], cut[1])
        } else {
            (cut[1], cut[0])
        };
        segs.push([p.1, p.0, q.1, q.0]);
    }
    close_outline(&mut segs, ground, floor);
    // Level pieces bound no slab
    segs.retain(|s| s[2] > s[0]);
    let mut ys: Vec<f32> = segs.iter().flat_map(|s| [s[0], s[2]]).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    segs.sort_by(|a, b| a[0].total_cmp(&b[0]));

    let u_at = |s: &[f32; 4], y: f32| s[1] + (s[3] - s[1]) * ((y - s[0]) / (s[2] - s[0]));
    let mut out = Vec::new();
    let mut active: Vec<[f32; 4]> = Vec::new();
    let mut next = 0;
    for w in ys.windows(2) {
        let (y0, y1) = (w[0], w[1]);
        active.retain(|s| s[2] > y0);
        while next < segs.len() && segs[next][0] <= y0 {
            active.push(segs[next]);
            next += 1;
        }
        let ym = 0.5 * (y0 + y1);
        active.sort_by(|a, b| u_at(a, ym).total_cmp(&u_at(b, ym)));
        for pair in active.chunks_exact(2) {
            out.push((
                y0,
                y1,
                [u_at(&pair[0], y0), u_at(&pair[1], y0)],
                [u_at(&pair[0], y1), u_at(&pair[1], y1)],
            ));
        }
    }
    out
}

/// The triangle soup one surface is built from.
#[derive(Default)]
struct Soup {
    verts: PackedVector3Array,
    norms: PackedVector3Array,
    colors: PackedColorArray,
    uvs: PackedVector2Array,
    uv2s: PackedVector2Array,
}

impl Soup {
    /// Corners in order round the quad: `(u, y, colour, UV2)`.
    fn quad(&mut self, plane: &SectionPlane, tag: f32, c: [(f32, f32, Color, Vector2); 4]) {
        let n = plane.normal();
        for i in [0usize, 1, 2, 0, 2, 3] {
            let (u, y, col, uv2) = c[i];
            let p = plane.point(u, y);
            self.verts.push(Vector3::new(p[0], p[1], p[2]));
            self.norms.push(n);
            self.colors.push(col);
            self.uvs.push(Vector2::new(tag, 0.0));
            self.uv2s.push(uv2);
        }
    }

    fn add_to(self, mesh: &mut Gd<ArrayMesh>) {
        if self.verts.is_empty() {
            return;
        }
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &self.verts.to_variant());
        arrays.set(ArrayType::NORMAL.ord() as usize, &self.norms.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &self.colors.to_variant());
        arrays.set(ArrayType::TEX_UV.ord() as usize, &self.uvs.to_variant());
        arrays.set(ArrayType::TEX_UV2.ord() as usize, &self.uv2s.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    }
}

/// Half the thickness of the screen under the sand where it is cut (m).
const SCREEN_HALF_M: f32 = 0.0012;
/// What must cover something else stands this much in front of it (m).
const HAIR_M: f32 = 0.0003;
/// The cut rock stops this far above the sand (m).
const ROCK_TUCK_M: f32 = 0.002;
/// Inside the bed there is no record of how old the sand is: plain grey.
const NO_RECORD: Color = Color::from_rgb(0.22, 0.22, 0.22);

/// The sand and plenum cut by `plane`. `bed_mode` is the sand view as in
/// `build_tank_hardware_and_bed_mesh`; `sand_color(x, y, z)` and `plenum_color(x, z)` give its
/// chemistry colours.
pub fn sand_face(
    world: &ReefWorld,
    plane: &SectionPlane,
    bed_mode: i32,
    sand_color: &dyn Fn(f32, f32, f32) -> Color,
    plenum_color: &dyn Fn(f32, f32) -> Color,
) -> Gd<ArrayMesh> {
    let s = &world.sand;
    let tank = world.config.dimensions;
    let len = if plane.along_x {
        tank.length_x
    } else {
        tank.depth_z
    };
    let n_cells = if plane.along_x { s.nx } else { s.nz };
    let mut soup = Soup::default();

    // Heights and colours on shared nodes, so both run on smoothly from cell to cell
    let edge = |j: usize| (j as f32 * s.dx).clamp(EDGE_INSET_M, len - EDGE_INSET_M);
    let cell = |u: f32| {
        let p = plane.point(u, 0.0);
        let (i, k) = s.cell_at(p[0], p[2]);
        idx_2d(i, k, s.nx)
    };
    let edge_h: Vec<f32> = (0..=n_cells)
        .map(|j| {
            let u = j as f32 * s.dx;
            let a = cell((u - 0.5 * s.dx).max(0.5 * s.dx));
            let b = cell((u + 0.5 * s.dx).min(len - 0.5 * s.dx));
            0.5 * (s.h[a] + s.h[b])
        })
        .collect();
    // Only the columns at the glass keep a layered record; inside the bed the sand has a surface
    // layer and one substrate, and no burial age
    let fines_at = |c: usize, depth: f32| {
        if depth <= s.active_m {
            s.fines_active[c]
        } else {
            s.fines_sub[c]
        }
    };
    let color = |u: f32, y: f32, c: usize, top: f32| -> (Color, Vector2) {
        let p = plane.point(u, y);
        let depth = (top - y).max(0.0);
        let fines = fines_at(c, depth);
        let col = match bed_mode {
            6 => crate::paint::colormap_viridis((fines / FINES_FULL).clamp(0.0, 1.0)),
            7 => NO_RECORD,
            _ => sand_color(p[0], y, p[2]),
        };
        (
            Color::from_rgba(col.r, col.g, col.b, 0.0),
            Vector2::new(depth / DEPTH_UV_M, fines),
        )
    };
    for j in 0..n_cells {
        let (u0, u1) = (edge(j), edge(j + 1));
        let (h0, h1) = (edge_h[j], edge_h[j + 1]);
        let c = cell((j as f32 + 0.5) * s.dx);
        let rows = ((h0.max(h1) - s.base_y) / WALL_BIN_M).ceil().max(0.0) as usize;
        for b in 0..rows {
            let ya = s.base_y + b as f32 * WALL_BIN_M;
            let yb = ya + WALL_BIN_M;
            let corner = |u: f32, y: f32, top: f32| {
                let y = y.min(top);
                let (col, uv2) = color(u, y, c, top);
                (u, y, col, uv2)
            };
            soup.quad(
                plane,
                TAG_SAND,
                [
                    corner(u0, ya, h0),
                    corner(u1, ya, h1),
                    corner(u1, yb, h1),
                    corner(u0, yb, h0),
                ],
            );
        }
        // Plenum: open water under the screen
        let plenum = |u: f32| {
            let p = plane.point(u, 0.0);
            plenum_color(p[0], p[2])
        };
        let tag = if bed_mode == 0 { TAG_PLAIN } else { TAG_PLENUM };
        let (c0, c1) = (plenum(u0), plenum(u1));
        soup.quad(
            plane,
            tag,
            [
                (u0, 0.0, c0, Vector2::ZERO),
                (u1, 0.0, c1, Vector2::ZERO),
                (u1, s.base_y, c1, Vector2::ZERO),
                (u0, s.base_y, c0, Vector2::ZERO),
            ],
        );
    }
    // The screen between plenum and sand and the one in the sand, a hair in front of both
    let front = SectionPlane {
        pos: plane.pos + plane.sign * HAIR_M,
        ..*plane
    };
    let screen = crate::bedvis::SCREEN_COLOR;
    let (u0, u1) = (EDGE_INSET_M, len - EDGE_INSET_M);
    let halfway = world.config.bed.screen_y();
    let halfway = halfway.map(|y| (y, crate::bedvis::WINDOW_HALF_M));
    for (y, half) in [Some((s.base_y, SCREEN_HALF_M)), halfway]
        .into_iter()
        .flatten()
    {
        let (y0, y1) = (y - half, y + half);
        soup.quad(
            &front,
            TAG_PLAIN,
            [
                (u0, y0, screen, Vector2::ZERO),
                (u1, y0, screen, Vector2::ZERO),
                (u1, y1, screen, Vector2::ZERO),
                (u0, y1, screen, Vector2::ZERO),
            ],
        );
    }
    let mut mesh = ArrayMesh::new_gd();
    soup.add_to(&mut mesh);
    mesh
}

/// The solid inside of the rock where `plane` cuts it.
pub fn rock_face(world: &ReefWorld, rock: &ProcMesh, plane: &SectionPlane) -> Gd<ArrayMesh> {
    let field = &world.baked.field;
    // Where the sand was dug away from the rock, the rock ends lower down
    let ground = |u: f32| {
        let p = plane.point(u, 0.0);
        let now = world.sand.height_at(p[0], p[2]);
        field.sand_height(p[0], p[2]).min(now) + ROCK_TUCK_M
    };
    let mut soup = Soup::default();
    // The rock reaches a little into the sand: there the sand face covers it
    let back = &SectionPlane {
        pos: plane.pos - plane.sign * HAIR_M,
        ..*plane
    };
    let white = Color::from_rgb(1.0, 1.0, 1.0);
    for (y0, y1, a, b) in slice_mesh(rock, plane, &ground, world.sand.base_y) {
        soup.quad(
            back,
            0.0,
            [
                (a[0], y0, white, Vector2::ZERO),
                (a[1], y0, white, Vector2::ZERO),
                (b[1], y1, white, Vector2::ZERO),
                (b[0], y1, white, Vector2::ZERO),
            ],
        );
    }
    let mut mesh = ArrayMesh::new_gd();
    soup.add_to(&mut mesh);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(slabs: &[Slab]) -> f32 {
        slabs
            .iter()
            .map(|(y0, y1, a, b)| 0.5 * ((a[1] - a[0]) + (b[1] - b[0])) * (y1 - y0))
            .sum()
    }

    /// Two spheres side by side: the cut through each is a disc of the right size.
    #[test]
    fn slices_of_spheres_fill_their_discs() {
        let mut m = reef_procgen::proc_mesh::icosphere(5);
        let mut far = m.clone();
        far.transform(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            1.0,
            [3.0, 0.4, 0.0],
        );
        m.append(&far);
        for (along_x, pos, discs) in [
            (true, 0.0f32, 2.0f32),
            (true, 0.6, 2.0),
            (false, 0.0, 1.0),
            (false, 3.6, 1.0),
            (false, 1.5, 0.0),
        ] {
            let plane = SectionPlane {
                along_x,
                pos,
                sign: 1.0,
            };
            let off = if !along_x && pos > 1.5 {
                pos - 3.0
            } else {
                pos
            };
            let want = discs * std::f32::consts::PI * (1.0 - off * off).max(0.0);
            let got = area(&slice_mesh(&m, &plane, &|_| f32::MIN, 0.0));
            assert!(
                (got - want).abs() <= 0.01 * want + 1e-6,
                "{plane:?}: area {got}, expected {want}"
            );
        }
    }

    /// The default tank's rock mesh is open where it stands on the sand and has cracks. Above
    /// the sand, its cut faces must match the solid it was meshed from at any depth.
    #[test]
    fn rock_sections_match_the_solid_rock() {
        use reef_procgen::visual_rock::{
            build_visual_rock_mesh, visual_rock_sdf, VisualRockOptions,
        };
        let cfg = reef_core::TankConfig::default();
        let field = reef_procgen::AquascapeField::from_config(
            cfg.dimensions,
            cfg.bed.clone(),
            &cfg.aquascape,
        );
        let opts = VisualRockOptions::default();
        let rock = build_visual_rock_mesh(&field, &opts);
        for (along_x, pos) in [
            (true, 0.2f32),
            (true, 0.16),
            (true, 0.253),
            (false, 0.24),
            (false, 0.3),
            (false, 0.357),
        ] {
            let plane = SectionPlane {
                along_x,
                pos,
                sign: 1.0,
            };
            let ground = |u: f32| {
                let p = plane.point(u, 0.0);
                field.sand_height(p[0], p[2]) + 0.002
            };
            let slabs = slice_mesh(&rock, &plane, &ground, 0.02);
            let filled = |u: f32, y: f32| {
                slabs.iter().any(|(y0, y1, a, b)| {
                    let t = (y - y0) / (y1 - y0);
                    (0.0..=1.0).contains(&t)
                        && u >= a[0] + t * (b[0] - a[0])
                        && u <= a[1] + t * (b[1] - a[1])
                })
            };
            let len = if along_x { 0.6 } else { 0.4 };
            let (mut solid, mut wrong) = (0, 0);
            for i in 0..(len / 0.0037) as usize {
                for j in 0..100 {
                    let (u, y) = (i as f32 * 0.0037, 0.1 + j as f32 * 0.0027);
                    // Points clear of the surface, which the mesh only follows to a cell or so
                    let d = visual_rock_sdf(&field, plane.point(u, y), &opts);
                    if y < ground(u) || d.abs() < 0.0025 {
                        continue;
                    }
                    solid += (d < 0.0) as i32;
                    wrong += (filled(u, y) != (d < 0.0)) as i32;
                }
            }
            assert!(solid > 100, "{plane:?} misses the rock");
            assert!(
                wrong as f32 <= 0.01 * solid as f32,
                "{plane:?}: {wrong} of {solid} rock points wrong"
            );
        }
    }
}
