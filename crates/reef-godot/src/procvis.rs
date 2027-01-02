//! Conversion of the render-only procedural generators in `reef_procgen` (shells, snail
//! bodies, visual rock remesh) into Godot resources, with per-process caches since the meshes
//! and pigment atlases only depend on their species presets.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Image, ImageTexture, ImporterMesh};
use godot::prelude::*;

use rayon::prelude::*;
use reef_procgen::proc_mesh::{add, cross, dot, normalize, not_along, scale3, sub, ProcMesh};
use reef_procgen::shell::shell_albedo_atlas;
use reef_procgen::snail::{SnailModel, SNAILS};
use reef_procgen::visual_rock::VisualRockOptions;

use crate::paint::numbered;

/// Whether the tank on screen is so wide that one looks at it from two metres or more: its meshes then
/// get coarser versions for the distance. The usual tank keeps every triangle.
pub static SEEN_FROM_AFAR: AtomicBool = AtomicBool::new(false);
/// Length of a tank from which on it is (m).
pub const WIDE_TANK_M: f32 = 0.9;
/// Meshes up to this size are left as they are.
const FEW_TRIANGLES: usize = 2500;

/// Pigment atlas layout: individuals stacked vertically.
pub const SHELL_TEX_W: usize = 256;
pub const SHELL_TEX_H: usize = 1536;
/// So many individuals are in the pigment atlas of a species, or as many as it has colour forms.
const SHELL_VARIANTS: usize = 4;

pub fn shell_variants(species: i32) -> usize {
    let forms = snail_model(species).species.palette.morphs.len() + 1;
    forms.max(SHELL_VARIANTS)
}

const _: () = assert!(SNAILS.len() == reef_core::SnailSpecies::SHELLED.len());

/// Model of the species with this index in `SnailSpecies::SHELLED`.
pub fn snail_model(species: i32) -> &'static SnailModel {
    static MODELS: [OnceLock<SnailModel>; SNAILS.len()] = [const { OnceLock::new() }; SNAILS.len()];
    let k = species.clamp(0, SNAILS.len() as i32 - 1) as usize;
    MODELS[k].get_or_init(SNAILS[k])
}

fn shell_atlas(species: i32) -> &'static Vec<u8> {
    const SEED: u32 = 0x5eed_0000;
    static ATLASES: [OnceLock<Vec<u8>>; SNAILS.len()] = [const { OnceLock::new() }; SNAILS.len()];
    ATLASES[species.clamp(0, SNAILS.len() as i32 - 1) as usize].get_or_init(|| {
        let m = snail_model(species);
        shell_albedo_atlas(
            &m.species,
            SHELL_TEX_W,
            SHELL_TEX_H,
            shell_variants(species),
            SEED + species as u32,
        )
    })
}

/// Append `pm` as one triangle surface of `mesh`. Godot treats clockwise triangles as front
/// faces, so the counter-clockwise `ProcMesh` winding is reversed here.
pub fn add_proc_surface(mesh: &mut Gd<ArrayMesh>, pm: &ProcMesh) {
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &surface_arrays(pm));
}

/// The same, with coarser faces between the same vertices for Godot to choose from by the size on screen: of each, how
/// far off it is (m, at the scale of the node) and its indices.
pub fn add_proc_surface_from_afar(
    mesh: &mut Gd<ArrayMesh>,
    pm: &ProcMesh,
    coarser: &[(f32, Vec<u32>)],
) {
    let mut lods = VarDictionary::new();
    for (off, faces) in coarser {
        // Clockwise, as in `surface_arrays`
        let turned: PackedInt32Array = faces
            .chunks_exact(3)
            .flat_map(|f| [f[0], f[2], f[1]].map(|i| i as i32))
            .collect();
        lods.set(*off, &turned);
    }
    mesh.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &surface_arrays(pm))
        .lods(&lods)
        .done();
}

/// The same for rock and coral skeletons, with coarser versions if the tank is [`SEEN_FROM_AFAR`]. Not
/// for flesh and animals: their shaders bend the mesh and need every vertex where it was put.
pub fn add_still_surface(mesh: &mut Gd<ArrayMesh>, pm: &ProcMesh) {
    if !SEEN_FROM_AFAR.load(Relaxed) || pm.indices.len() <= 3 * FEW_TRIANGLES {
        return add_proc_surface(mesh, pm);
    }
    /// Corners flatter than the first are merged, sharper than the second keep both normals (degrees).
    const MERGED_DEG: f32 = 60.0;
    const SPLIT_DEG: f32 = 25.0;
    // With coarser index lists for Godot to choose from by the size on screen
    let mut detailed = ImporterMesh::new_gd();
    detailed.add_surface(PrimitiveType::TRIANGLES, &surface_arrays(pm));
    detailed.generate_lods(MERGED_DEG, SPLIT_DEG, &VarArray::new());
    detailed.get_mesh_ex().base_mesh(&*mesh).done();
}

fn surface_arrays(pm: &ProcMesh) -> VarArray {
    let mut verts = PackedVector3Array::new();
    let mut norms = PackedVector3Array::new();
    let mut uvs = PackedVector2Array::new();
    let mut uv2s = PackedVector2Array::new();
    let mut cols = PackedColorArray::new();
    let mut idx = PackedInt32Array::new();
    verts.resize(pm.positions.len());
    norms.resize(pm.positions.len());
    uvs.resize(pm.positions.len());
    uv2s.resize(pm.positions.len());
    cols.resize(pm.positions.len());
    {
        let v = verts.as_mut_slice();
        let n = norms.as_mut_slice();
        let u = uvs.as_mut_slice();
        let u2 = uv2s.as_mut_slice();
        let c = cols.as_mut_slice();
        for i in 0..pm.positions.len() {
            let p = pm.positions[i];
            let q = pm.normals[i];
            v[i] = Vector3::new(p[0], p[1], p[2]);
            n[i] = Vector3::new(q[0], q[1], q[2]);
            u[i] = Vector2::new(pm.uvs[i][0], pm.uvs[i][1]);
            u2[i] = Vector2::new(pm.uv2s[i][0], pm.uv2s[i][1]);
            let k = pm.colors[i];
            c[i] = Color::from_rgba(k[0], k[1], k[2], k[3]);
        }
    }
    idx.resize(pm.indices.len());
    {
        let d = idx.as_mut_slice();
        for t in 0..pm.indices.len() / 3 {
            d[3 * t] = pm.indices[3 * t] as i32;
            d[3 * t + 1] = pm.indices[3 * t + 2] as i32;
            d[3 * t + 2] = pm.indices[3 * t + 1] as i32;
        }
    }
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arrays.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arrays.set(ArrayType::TEX_UV2.ord() as usize, &uv2s.to_variant());
    arrays.set(ArrayType::COLOR.ord() as usize, &cols.to_variant());
    arrays.set(ArrayType::INDEX.ord() as usize, &idx.to_variant());
    arrays
}

/// Two-surface snail mesh: surface 0 = shell, surface 1 = soft body.
pub fn snail_array_mesh(species: i32) -> Gd<ArrayMesh> {
    let m = snail_model(species);
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &m.shell);
    add_proc_surface(&mut mesh, &m.body);
    mesh
}

/// The soft body of a snail or the armour of a hermit crab alone, without the shell.
pub fn bare_body_mesh(species: i32) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &snail_model(species).body);
    mesh
}

/// A sheet of nori, 3.5 cm wide and 5 cm high, that hangs from a clip on the right pane. Its middle is
/// the origin of the mesh and the pane stands towards +x. The clip has no red in its vertex colour.
pub fn nori_mesh() -> Gd<ArrayMesh> {
    const N: [usize; 2] = [14, 20];
    const SIZE: [f32; 2] = [0.035, 0.05];
    // How far it hangs from the glass (m): at the clip, how much more at the lower end, and the height of its waves
    // there, with their number across the sheet (rad)
    const HELD_M: f32 = 0.004;
    const CURLS_M: f32 = 0.006;
    const WAVE_M: f32 = 0.0015;
    const WAVES: f32 = 9.0;
    // Slopes of the same: 2 CURLS_M and WAVE_M WAVES
    const CURL_SLOPE_M: f32 = 0.012;
    const WAVE_SLOPE_M: f32 = 0.0135;
    // Half the size of the clip, and its middle (m)
    const CLIP_M: [f32; 3] = [0.0060, 0.005, 0.011];
    const CLIP_AT_M: [f32; 3] = [-0.0060, 0.5 * SIZE[1] - 0.001, 0.0];
    let mut pm = ProcMesh::default();
    let w = N[0] + 1;
    for i in 0..w * (N[1] + 1) {
        let uv = [(i % w) as f32 / N[0] as f32, (i / w) as f32 / N[1] as f32];
        // Held at the top, it curls away from the glass further down
        let (across, down) = (uv[0] - 0.5, uv[1]);
        let out = HELD_M + CURLS_M * down * down + WAVE_M * down * (WAVES * across).sin();
        let slope = (CURL_SLOPE_M * down + WAVE_M * (WAVES * across).sin()) / SIZE[1];
        let lean = WAVE_SLOPE_M * down * (WAVES * across).cos() / SIZE[0];
        let normal = Vector3::new(-1.0, slope, -lean).normalized();
        pm.positions
            .push([-out, (0.5 - down) * SIZE[1], across * SIZE[0]]);
        pm.normals.push([normal.x, normal.y, normal.z]);
        pm.uvs.push(uv);
        pm.uv2s.push(uv);
        pm.colors.push([1.0; 4]);
        if i % w < N[0] && i / w < N[1] {
            let (a, b, c, d) = (i, i + 1, i + w, i + w + 1);
            pm.indices.extend([a, b, c, b, d, c].map(|k| k as u32));
        }
    }
    // The clip: a flat block that pinches the upper rim against the glass
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1.0_f32, 1.0] {
            let first = pm.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut at = CLIP_AT_M;
                at[axis] += side * CLIP_M[axis];
                at[u] += a * CLIP_M[u];
                at[v] += b * CLIP_M[v];
                let mut normal = [0.0; 3];
                normal[axis] = side;
                pm.positions.push(at);
                pm.normals.push(normal);
                pm.uvs.push([0.5, 0.5]);
                pm.uv2s.push([0.5, 0.5]);
                pm.colors.push([0.0, 1.0, 1.0, 1.0]);
            }
            let turn = if side > 0.0 {
                [0, 2, 1, 0, 3, 2]
            } else {
                [0, 1, 2, 0, 2, 3]
            };
            pm.indices.extend(turn.map(|k| first + k));
        }
    }
    let mut mesh = ArrayMesh::new_gd();
    add_proc_surface(&mut mesh, &pm);
    mesh
}

/// Where a snail has stuck its eggs.
#[derive(Clone, Copy)]
pub struct EggSite {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// On rough rock, else on flat glass.
    pub on_rock: bool,
    pub seed: u32,
}

/// Egg masses of ceriths: one soft string each, 0.7 mm thick, glued down in tight zigzags. `at`
/// holds where each is.
pub fn egg_strings(rock: impl Fn([f32; 3]) -> f32, at: &[EggSite]) -> ProcMesh {
    const RADIUS: f32 = 0.00035;
    const SIDES: usize = 6;
    const PER_ROW: usize = 24;
    /// Each lies turned within this range (rad), and has 11 to 18 rows this far apart (m).
    const TURNED: f32 = 1.6;
    const ROWS: [f32; 2] = [11.0, 7.0];
    const ROW_M: f32 = 0.00095;
    /// Width of a row: least, and how much more at most (m).
    const WIDE_M: [f32; 2] = [0.0035, 0.0035];
    /// Three waves that keep the rows from being straight and even: height (m) and turns per row (rad); the last
    /// runs along the row, over this length per radian (m).
    const SHIFTED: (f32, f32) = (0.0010, 0.9);
    const UNEVEN: (f32, f32) = (0.00022, 5.1);
    const BENT: (f32, f32) = (0.0009, 0.35);
    const BENT_OVER_M: f32 = 0.006;
    /// It starts this far above the rock (m); its middle comes to lie so many radii above rock and glass.
    const ABOVE_M: f32 = 0.006;
    const ON_ROCK: f32 = 1.2;
    const ON_GLASS: f32 = 0.6;
    /// Points over which each end is rounded off.
    const ROUNDED: f32 = 3.0;
    let mut pm = ProcMesh::default();
    for &EggSite {
        pos,
        normal,
        on_rock,
        seed,
    } in at
    {
        let roll = |k: u32| numbered(seed, k);
        let (u, v, up) = frame_on(normal);
        let turn = (roll(1) - 0.5) * TURNED;
        let (sin, cos) = turn.sin_cos();
        let rows = ROWS[0] as usize + (roll(2) * ROWS[1]) as usize;
        let n = rows * PER_ROW;
        let line: Vec<[f32; 3]> = (0..=n)
            .map(|i| {
                let t = i as f32 / PER_ROW as f32;
                let row = t.floor() as u32;
                let f = t.fract();
                let half = |k: u32| WIDE_M[0] + WIDE_M[1] * roll(10 + k);
                let width = half(row) + (half(row + 1) - half(row)) * f;
                let swing = (std::f32::consts::PI * t).cos();
                // Rounded at the turns, straight between them
                let x = width * (1.5 * swing).clamp(-1.0, 1.0).mul_add(0.5, 0.5 * swing)
                    + SHIFTED.0 * (t * SHIFTED.1 + 6.0 * roll(3)).sin();
                let y = (t - 0.5 * rows as f32) * ROW_M
                    + UNEVEN.0 * (t * UNEVEN.1).sin()
                    + BENT.0 * (x / BENT_OVER_M + 6.0 * roll(4) + BENT.1 * t).sin();
                let (a, b) = (x * cos - y * sin, x * sin + y * cos);
                let mut p = add(pos, add(scale3(u, a), scale3(v, b)));
                if on_rock {
                    // Down onto the rock, from a little above it
                    p = add(p, scale3(up, ABOVE_M));
                    p = down_to(|p| rock(p) - ON_ROCK * RADIUS, p, up);
                } else {
                    p = add(p, scale3(up, ON_GLASS * RADIUS));
                }
                p
            })
            .collect();
        let base = pm.positions.len() as u32;
        for i in 0..=n {
            let ahead = normalize(sub(line[(i + 1).min(n)], line[i.max(1) - 1]));
            let side = normalize(cross(ahead, up));
            let top = cross(side, ahead);
            let end = (i.min(n - i) as f32 / ROUNDED).min(1.0).sqrt();
            for k in 0..SIDES {
                let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let normal = add(scale3(side, c), scale3(top, s));
                let q = add(line[i], scale3(normal, RADIUS * end));
                let uv = [i as f32 / PER_ROW as f32, k as f32 / SIDES as f32];
                pm.push_vertex(q, normal, uv, uv, [1.0; 4]);
            }
        }
        for i in 0..n as u32 {
            for k in 0..SIDES as u32 {
                let s = SIDES as u32;
                let (a, b) = (base + i * s + k, base + i * s + (k + 1) % s);
                pm.push_tri_oriented(a, b, a + s);
                pm.push_tri_oriented(b, b + s, a + s);
            }
        }
    }
    pm
}

/// Move `p` along `up` until `height` over the ground is nothing, in small steps: the distance to rock is not exact.
fn down_to(height: impl Fn([f32; 3]) -> f32, mut p: [f32; 3], up: [f32; 3]) -> [f32; 3] {
    const STEPS: usize = 40;
    const SHARE: f32 = 0.4;
    const MOST_M: f32 = 0.002;
    for _ in 0..STEPS {
        p = add(p, scale3(up, -SHARE * height(p).clamp(-MOST_M, MOST_M)));
    }
    p
}

/// Clear domes about 3 mm wide with three to nine white eggs on their floor, a few near each other
/// at each place, as dove snails glue them down. `UV2.x` is -2 for an egg and -1 for the skin.
pub fn push_capsules(pm: &mut ProcMesh, rock: impl Fn([f32; 3]) -> f32 + Copy, at: &[EggSite]) {
    // Outline of a dome from its flange to its top: radius and height (mm)
    const OUTLINE: [[f32; 2]; 9] = [
        [1.75, 0.0],
        [1.62, 0.10],
        [1.32, 0.18],
        [1.22, 0.50],
        [1.12, 0.95],
        [0.92, 1.38],
        [0.62, 1.68],
        [0.30, 1.82],
        [0.0, 1.86],
    ];
    const SIDES: u32 = 20;
    const M_PER_MM: f32 = 0.001;
    /// Two to six at a place, each in a fifth of the circle and off its middle by up to this share of a turn.
    const FEWEST: u32 = 2;
    const MORE: f32 = 4.99;
    const PLACES: f32 = 5.0;
    const OFF: f32 = 0.10;
    /// Distance to the first of them: least, and how much more at most (m).
    const APART_M: [f32; 2] = [0.0050, 0.0025];
    /// Size against the outline: least, and how much more at most; length and width of the oval.
    const SIZE: [f32; 2] = [0.85, 0.3];
    const LONG: f32 = 1.08;
    const WIDE: f32 = 0.94;
    /// Three to nine eggs, laid by so many tries within this radius, their middles this far apart (mm).
    const FEWEST_EGGS: u32 = 3;
    const MORE_EGGS: f32 = 6.99;
    const TRIES: u32 = 60;
    const FLOOR: f32 = 0.92;
    const EGGS_APART: f32 = 0.40;
    /// Radius of an egg: least, and how much more at most, and the floor under it (mm).
    const EGG: [f32; 2] = [0.20, 0.04];
    const FLOOR_THICK: f32 = 0.12;
    /// Numbers of the rolls of one capsule are this far from those of the next, for its eggs.
    const ROLLS: u32 = 97;
    /// Marks in `UV2.x` for the shader.
    const IS_EGG: [f32; 2] = [-2.0, 0.0];
    const IS_SKIN: [f32; 2] = [-1.0, 0.0];
    for site in at {
        let roll = |k: u32| numbered(site.seed, k);
        let (u, v, up) = frame_on(site.normal);
        let count = FEWEST + (roll(1) * MORE) as u32;
        for c in 0..count {
            // Neighbours set apart, one or two widths between them
            let turn = std::f32::consts::TAU * (c as f32 / PLACES + OFF * roll(20 + c) + roll(2));
            let far = if c == 0 {
                0.0
            } else {
                APART_M[0] + APART_M[1] * roll(30 + c)
            };
            let mut p = add(
                site.pos,
                add(scale3(u, far * turn.cos()), scale3(v, far * turn.sin())),
            );
            let mut n = up;
            if site.on_rock {
                (p, n) = onto_rock(rock, p, up);
            }
            // Oval, each its own way round
            let (sin, cos) = (std::f32::consts::TAU * roll(80 + c)).sin_cos();
            let long = add(scale3(u, cos), scale3(v, sin));
            let n = normalize(n);
            let a = normalize(cross(cross(n, long), n));
            let b = cross(n, a);
            let size = M_PER_MM * (SIZE[0] + SIZE[1] * roll(40 + c));
            let place = |x: f32, y: f32, z: f32| {
                let flat = add(scale3(a, LONG * x * size), scale3(b, WIDE * z * size));
                add(p, add(flat, scale3(n, y * size)))
            };
            // Eggs first, lying loosely on the floor: the clear skin is drawn over them
            let eggs = FEWEST_EGGS + (MORE_EGGS * roll(50 + c)) as u32;
            let mut laid: Vec<[f32; 2]> = Vec::new();
            for k in 0..TRIES {
                let r = FLOOR * roll(100 + ROLLS * c + 2 * k).sqrt();
                let (sin, cos) = (std::f32::consts::TAU * roll(101 + ROLLS * c + 2 * k)).sin_cos();
                let spot = [r * cos, r * sin];
                let free = |q: &[f32; 2]| (q[0] - spot[0]).hypot(q[1] - spot[1]) > EGGS_APART;
                if laid.iter().all(free) {
                    let ball = EGG[0] + EGG[1] * roll(300 + ROLLS * c + k);
                    let at = place(spot[0], ball + FLOOR_THICK, spot[1]);
                    push_ball(pm, at, ball * size, IS_EGG);
                    laid.push(spot);
                    if laid.len() as u32 == eggs {
                        break;
                    }
                }
            }
            let base = pm.positions.len() as u32;
            for (i, [r, y]) in OUTLINE.iter().enumerate() {
                let [r0, y0] = OUTLINE[i.max(1) - 1];
                let [r1, y1] = OUTLINE[(i + 1).min(OUTLINE.len() - 1)];
                let (out, rise) = (y1 - y0, r0 - r1);
                for k in 0..SIDES {
                    let (s, co) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                    let side = add(scale3(a, co * out), scale3(b, s * out));
                    let normal = normalize(add(side, scale3(n, rise.max(1e-3))));
                    let uv = [
                        k as f32 / SIDES as f32,
                        i as f32 / (OUTLINE.len() - 1) as f32,
                    ];
                    pm.push_vertex(place(r * co, *y, r * s), normal, uv, IS_SKIN, [1.0; 4]);
                }
            }
            for i in 0..OUTLINE.len() as u32 - 1 {
                for k in 0..SIDES {
                    let (q, w) = (base + i * SIDES + k, base + i * SIDES + (k + 1) % SIDES);
                    pm.push_tri_oriented(q, w, q + SIDES);
                    pm.push_tri_oriented(w, w + SIDES, q + SIDES);
                }
            }
        }
    }
}

/// Two directions along the ground and the one away from it.
fn frame_on(normal: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let up = normalize(normal);
    let u = normalize(cross(not_along(up), up));
    (u, cross(up, u), up)
}

/// The spot on the rock below `p`, seen along `up`, and the direction away from the rock there.
fn onto_rock(rock: impl Fn([f32; 3]) -> f32, p: [f32; 3], up: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    const E: f32 = 0.0015;
    /// It starts this far above (m).
    const ABOVE_M: f32 = 0.005;
    /// Keeps the direction where the rock has none.
    const NONE: f32 = 1e-5;
    let p = down_to(&rock, add(p, scale3(up, ABOVE_M)), up);
    let slope = |k: usize| {
        let (mut a, mut b) = (p, p);
        a[k] += E;
        b[k] -= E;
        rock(a) - rock(b)
    };
    let n = add([slope(0), slope(1), slope(2)], scale3(up, NONE));
    (p, normalize(n))
}

fn push_ball(pm: &mut ProcMesh, at: [f32; 3], r: f32, uv2: [f32; 2]) {
    const RINGS: u32 = 8;
    const SIDES: u32 = 12;
    let base = pm.positions.len() as u32;
    for i in 0..=RINGS {
        let (s, c) = (i as f32 / RINGS as f32 * std::f32::consts::PI).sin_cos();
        for k in 0..SIDES {
            let (z, x) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let n = [s * x, c, s * z];
            pm.push_vertex(add(at, scale3(n, r)), n, [0.0; 2], uv2, [1.0; 4]);
        }
    }
    for i in 0..RINGS {
        for k in 0..SIDES {
            let (a, b) = (base + i * SIDES + k, base + i * SIDES + (k + 1) % SIDES);
            pm.push_tri_oriented(a, b, a + SIDES);
            pm.push_tri_oriented(b, b + SIDES, a + SIDES);
        }
    }
}

/// Pieces of food on the sand, each a curled strip of shrimp meat: place, dry mass (g), seed.
pub fn morsels(at: &[([f32; 3], f32, u32)]) -> ProcMesh {
    const RINGS: u32 = 14;
    const SIDES: u32 = 10;
    /// Volume (m^3) of a gram of dry food, four fifths of it water; and of the strip, in radii cubed: a cylinder five
    /// times as long as thick, less its thin tail. The least radius (m).
    const M3_PER_G: f32 = 5.0e-6;
    const VOLUME: f32 = 8.0;
    const LEAST_M: f32 = 3e-4;
    /// Length in radii; how far it is curled: least, and how much more at most (rad).
    const LENGTH: f32 = 9.0;
    const CURLED: [f32; 2] = [1.2, 1.6];
    /// Brings the middle of the arc near the place.
    const CENTRED: f32 = 0.8;
    /// Thickness along it: how blunt its ends are (exponent), how thick in front, and how much thinner at the tail.
    const BLUNT: f32 = 0.35;
    const FRONT: f32 = 1.15;
    const TAPER: f32 = 0.55;
    /// Depth and number of the notches between the segments.
    const NOTCHED: f32 = 0.10;
    const SEGMENTS: f32 = 6.0;
    /// Pebbles on which it lies (m).
    const PEBBLES_M: f32 = 0.0025;
    /// Shrimp meat, linear RGB, and how bright each ring is: least, and how much more at most.
    const PINK: [f32; 3] = [0.62, 0.34, 0.24];
    const TONES: [f32; 2] = [0.85, 0.3];
    let mut pm = ProcMesh::default();
    for &(pos, grams, seed) in at {
        let roll = |k: u32| numbered(seed, k);
        let radius = (M3_PER_G * grams / (std::f32::consts::PI * VOLUME))
            .cbrt()
            .max(LEAST_M);
        let bow = CURLED[0] + CURLED[1] * roll(1);
        let (sin, cos) = (std::f32::consts::TAU * roll(2)).sin_cos();
        let long = LENGTH * radius;
        let base = pm.positions.len() as u32;
        for i in 0..=RINGS {
            let t = i as f32 / RINGS as f32;
            let turn = bow * (t - 0.5);
            let (s, c) = turn.sin_cos();
            let (x, z) = (long / bow * s, long / bow * (c - CENTRED));
            // Thick in front, thin at the tail, notched between the segments
            let thick = (4.0 * t * (1.0 - t)).powf(BLUNT) * (FRONT - TAPER * t);
            let notch = 1.0 - NOTCHED * (t * SEGMENTS * std::f32::consts::TAU).cos().max(0.0);
            let r = radius * thick * notch;
            for k in 0..SIDES {
                let (sy, cr) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let local = [cr * s, sy, cr * c];
                let q = [
                    x + r * local[0],
                    PEBBLES_M + radius + r * local[1],
                    z + r * local[2],
                ];
                let spin = |v: [f32; 3]| [v[0] * cos - v[2] * sin, v[1], v[0] * sin + v[2] * cos];
                let tone = TONES[0] + TONES[1] * roll(10 + i);
                pm.push_vertex(
                    add(pos, spin(q)),
                    spin(local),
                    [t, k as f32 / SIDES as f32],
                    [0.0; 2],
                    [PINK[0] * tone, PINK[1] * tone, PINK[2] * tone, 1.0],
                );
            }
        }
        for i in 0..RINGS {
            for k in 0..SIDES {
                let (a, b) = (base + i * SIDES + k, base + i * SIDES + (k + 1) % SIDES);
                pm.push_tri_oriented(a, b, a + SIDES);
                pm.push_tri_oriented(b, b + SIDES, a + SIDES);
            }
        }
    }
    pm
}

/// `pm` as a mesh of one surface, or of none if it is empty.
pub fn array_mesh(pm: &ProcMesh) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    if !pm.indices.is_empty() {
        add_still_surface(&mut mesh, pm);
    }
    mesh
}

/// Pigment atlas texture (sRGB, mipmapped) for a species.
pub fn shell_texture(species: i32) -> Gd<ImageTexture> {
    let data = shell_atlas(species);
    let bytes = PackedByteArray::from(data.as_slice());
    let mut img = Image::create_from_data(
        SHELL_TEX_W as i32,
        (SHELL_TEX_H * shell_variants(species)) as i32,
        false,
        Format::RGBA8,
        &bytes,
    )
    .expect("shell atlas image");
    img.generate_mipmaps();
    ImageTexture::create_from_image(&img).expect("shell atlas texture")
}

/// [`reef_procgen::rock_texture::rock_grain`], worked out once.
fn grain() -> &'static Vec<u8> {
    static GRAIN: OnceLock<Vec<u8>> = OnceLock::new();
    GRAIN.get_or_init(reef_procgen::rock_texture::rock_grain)
}

/// The same with mipmaps.
pub fn rock_grain_texture() -> Gd<ImageTexture> {
    let side = reef_procgen::rock_texture::SIDE as i32;
    let bytes = PackedByteArray::from(grain().as_slice());
    let mut img = Image::create_from_data(side, side, false, Format::RGBA8, &bytes)
        .expect("grain of the rock");
    img.generate_mipmaps();
    ImageTexture::create_from_image(&img).expect("grain of the rock")
}

/// So many vertices of the simulated surface around each fine one say what grows there.
pub const AROUND: usize = 4;

/// Fine render-only rock surface plus, for each of its vertices, those of the simulation mesh whose
/// ecology (CCA, algae, light...) it shows, the nearest first, and how much each counts.
pub struct VisualRock {
    pub mesh: ProcMesh,
    pub coarse: Vec<[(u32, f32); AROUND]>,
}

impl VisualRock {
    /// What a fine vertex shows of `values` at the vertices of the simulation mesh.
    pub fn shown<const N: usize>(&self, vertex: usize, values: &[[f32; N]]) -> [f32; N] {
        let mut out = [0.0; N];
        for (v, share) in self.coarse[vertex] {
            for (o, x) in out.iter_mut().zip(values[v as usize]) {
                *o += share * x;
            }
        }
        out
    }
}

/// How finely the rock is drawn: a wide tank holds several times as much of it, seen from further off.
pub fn rock_options(baked: &reef_procgen::BakedAquascape) -> VisualRockOptions {
    /// Longest tank (m) that gets the finest cells, and how much wider they are at most.
    const NEAR_M: f32 = 0.75;
    const COARSEST: f32 = 1.6;
    let usual = VisualRockOptions::default();
    let by = (baked.field.tank.length_x / NEAR_M).clamp(1.0, COARSEST);
    VisualRockOptions {
        cell_m: usual.cell_m * by,
        ..usual
    }
}

/// Build the visual rock for a baked aquascape (run off the main thread: ~1 s).
///
/// `bared`: where gobies have dug sand away from it.
pub fn build_visual_rock(
    baked: &reef_procgen::BakedAquascape,
    bared: Vec<reef_procgen::visual_rock::Bared>,
) -> VisualRock {
    use reef_kernels::PatchMaterial;
    use reef_procgen::visual_rock::build_visual_rock_mesh;
    grain();
    let mesh = build_visual_rock_mesh(
        &baked.field,
        &VisualRockOptions {
            bared,
            ..rock_options(baked)
        },
    );
    /// Size of a bucket of the spatial hash of the simulation's live-rock vertices (m), and how many of them away a
    /// vertex is looked for.
    const BUCKET_M: f32 = 0.006;
    const AWAY: i32 = 3;
    let key = |p: [f32; 3]| {
        (
            (p[0] / BUCKET_M).floor() as i32,
            (p[1] / BUCKET_M).floor() as i32,
            (p[2] / BUCKET_M).floor() as i32,
        )
    };
    let mut is_rock = vec![false; baked.mesh.positions.len()];
    for (pi, q) in baked.mesh.quad_indices.iter().enumerate() {
        if PatchMaterial::from_u8(baked.patches.material[pi]) == PatchMaterial::LiveRock {
            for &v in q {
                is_rock[v as usize] = true;
            }
        }
    }
    let mut grid: std::collections::HashMap<(i32, i32, i32), Vec<u32>> =
        std::collections::HashMap::new();
    for (i, p) in baked.mesh.positions.iter().enumerate() {
        if is_rock[i] {
            grid.entry(key(*p)).or_default().push(i as u32);
        }
    }
    /// Vertices this much further off than the nearest (m) count little, and so do those of faces that look another way.
    const SOFT_M: f32 = 0.0015;
    const OTHER_WAY: f32 = 0.03;
    let coarse = (0..mesh.positions.len())
        .into_par_iter()
        .map(|i| {
            let (p, normal) = (mesh.positions[i], mesh.normals[i]);
            let (cx, cy, cz) = key(p);
            let mut found = [(0u32, 0.0f32); AROUND];
            for r in 1..=AWAY {
                for dz in -r..=r {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            let list = grid.get(&(cx + dx, cy + dy, cz + dz));
                            for &v in list.into_iter().flatten() {
                                let to = sub(baked.mesh.positions[v as usize], p);
                                let n = baked.mesh.normals[v as usize];
                                let same_way = dot(normal, n).max(OTHER_WAY);
                                let counts = same_way / (dot(to, to) + SOFT_M * SOFT_M).powi(2);
                                if counts > found[AROUND - 1].1
                                    && found.iter().all(|f| f.0 != v || f.1 == 0.0)
                                {
                                    found[AROUND - 1] = (v, counts);
                                    found.sort_by(|a, b| b.1.total_cmp(&a.1));
                                }
                            }
                        }
                    }
                }
                if found[0].1 > 0.0 {
                    break;
                }
            }
            let sum: f32 = found.iter().map(|f| f.1).sum();
            if sum > 0.0 {
                found.map(|(v, counts)| (v, counts / sum))
            } else {
                [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]
            }
        })
        .collect();
    VisualRock { mesh, coarse }
}
