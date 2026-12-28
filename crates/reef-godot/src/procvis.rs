//! Conversion of the render-only procedural generators in `reef_procgen` (shells, snail
//! bodies, visual rock remesh) into Godot resources, with per-process caches since the meshes
//! and pigment atlases only depend on their species presets.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Image, ImageTexture, ImporterMesh};
use godot::prelude::*;

use reef_kernels::sdf_math::hash_u32;
use reef_procgen::proc_mesh::{add, cross, normalize, scale3, sub, ProcMesh};
use reef_procgen::shell::shell_albedo_atlas;
use reef_procgen::snail::{SnailModel, SNAILS};
use reef_procgen::visual_rock::VisualRockOptions;

/// Whether the tank on screen is so wide that one looks at it from two metres or more: its meshes then
/// get coarser versions for the distance. The usual tank keeps every triangle.
pub static SEEN_FROM_AFAR: AtomicBool = AtomicBool::new(false);
/// Meshes up to this size are left as they are.
const FEW_TRIANGLES: usize = 2500;

/// Pigment atlas layout: individuals stacked vertically.
pub const SHELL_TEX_W: usize = 256;
pub const SHELL_TEX_H: usize = 512;
pub const SHELL_VARIANTS: usize = 4;

/// Model of the species with this index in `SnailSpecies::ALL`.
pub fn snail_model(species: i32) -> &'static SnailModel {
    static MODELS: [OnceLock<SnailModel>; SNAILS.len()] = [const { OnceLock::new() }; SNAILS.len()];
    let k = species.clamp(0, SNAILS.len() as i32 - 1) as usize;
    MODELS[k].get_or_init(SNAILS[k])
}

fn shell_atlas(species: i32) -> &'static Vec<u8> {
    static ATLASES: [OnceLock<Vec<u8>>; SNAILS.len()] = [const { OnceLock::new() }; SNAILS.len()];
    ATLASES[species.clamp(0, SNAILS.len() as i32 - 1) as usize].get_or_init(|| {
        let m = snail_model(species);
        shell_albedo_atlas(
            &m.species,
            SHELL_TEX_W,
            SHELL_TEX_H,
            SHELL_VARIANTS,
            0x5eed_0000 + species as u32,
        )
    })
}

/// Append `pm` as one triangle surface of `mesh`. Godot treats clockwise triangles as front
/// faces, so the counter-clockwise `ProcMesh` winding is reversed here.
pub fn add_proc_surface(mesh: &mut Gd<ArrayMesh>, pm: &ProcMesh) {
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &surface_arrays(pm));
}

/// The same for rock and coral skeletons, with coarser versions if the tank is [`SEEN_FROM_AFAR`]. Not
/// for flesh and animals: their shaders bend the mesh and need every vertex where it was put.
pub fn add_still_surface(mesh: &mut Gd<ArrayMesh>, pm: &ProcMesh) {
    if !SEEN_FROM_AFAR.load(Relaxed) || pm.indices.len() <= 3 * FEW_TRIANGLES {
        return add_proc_surface(mesh, pm);
    }
    // With coarser index lists for Godot to choose from by the size on screen
    let mut detailed = ImporterMesh::new_gd();
    detailed.add_surface(PrimitiveType::TRIANGLES, &surface_arrays(pm));
    detailed.generate_lods(60.0, 25.0, &VarArray::new());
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

/// A sheet of nori, 3.5 cm wide and 5 cm high, that hangs from a clip on the right pane. Its middle is
/// the origin of the mesh and the pane stands towards +x. The clip has no red in its vertex colour.
pub fn nori_mesh() -> Gd<ArrayMesh> {
    const N: [usize; 2] = [14, 20];
    const SIZE: [f32; 2] = [0.035, 0.05];
    let mut pm = ProcMesh::default();
    let w = N[0] + 1;
    for i in 0..w * (N[1] + 1) {
        let uv = [(i % w) as f32 / N[0] as f32, (i / w) as f32 / N[1] as f32];
        // Held at the top, it curls away from the glass further down
        let (across, down) = (uv[0] - 0.5, uv[1]);
        let out = 0.004 + 0.006 * down * down + 0.0015 * down * (9.0 * across).sin();
        let slope = (0.012 * down + 0.0015 * (9.0 * across).sin()) / SIZE[1];
        let lean = 0.0135 * down * (9.0 * across).cos() / SIZE[0];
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
    let half = [0.0060, 0.005, 0.011];
    let middle = [-0.0060, 0.5 * SIZE[1] - 0.001, 0.0];
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1.0_f32, 1.0] {
            let first = pm.positions.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut at = middle;
                at[axis] += side * half[axis];
                at[u] += a * half[u];
                at[v] += b * half[v];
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
    let mut pm = ProcMesh::default();
    for &EggSite {
        pos,
        normal,
        on_rock,
        seed,
    } in at
    {
        let roll =
            |k: u32| (hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)) & 0xffff) as f32 / 65535.0;
        let up = normalize(normal);
        let aside = if up[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let u = normalize(cross(aside, up));
        let v = cross(up, u);
        let turn = (roll(1) - 0.5) * 1.6;
        let (sin, cos) = turn.sin_cos();
        let rows = 11 + (roll(2) * 7.0) as usize;
        let n = rows * PER_ROW;
        let line: Vec<[f32; 3]> = (0..=n)
            .map(|i| {
                let t = i as f32 / PER_ROW as f32;
                let row = t.floor() as u32;
                let f = t.fract();
                let half = |k: u32| 0.0035 + 0.0035 * roll(10 + k);
                let width = half(row) + (half(row + 1) - half(row)) * f;
                let swing = (std::f32::consts::PI * t).cos();
                // Rounded at the turns, straight between them
                let x = width * (1.5 * swing).clamp(-1.0, 1.0).mul_add(0.5, 0.5 * swing)
                    + 0.0010 * (t * 0.9 + 6.0 * roll(3)).sin();
                let y = (t - 0.5 * rows as f32) * 0.00095
                    + 0.00022 * (t * 5.1).sin()
                    + 0.0009 * (x / 0.006 + 6.0 * roll(4) + 0.35 * t).sin();
                let (a, b) = (x * cos - y * sin, x * sin + y * cos);
                let mut p = add(pos, add(scale3(u, a), scale3(v, b)));
                if on_rock {
                    // Down onto the rock, from a little above it
                    p = add(p, scale3(up, 0.006));
                    for _ in 0..40 {
                        p = add(
                            p,
                            scale3(up, -0.4 * (rock(p) - 1.2 * RADIUS).clamp(-0.002, 0.002)),
                        );
                    }
                } else {
                    p = add(p, scale3(up, 0.6 * RADIUS));
                }
                p
            })
            .collect();
        let base = pm.positions.len() as u32;
        for i in 0..=n {
            let ahead = normalize(sub(line[(i + 1).min(n)], line[i.max(1) - 1]));
            let side = normalize(cross(ahead, up));
            let top = cross(side, ahead);
            let end = (i.min(n - i) as f32 / 3.0).min(1.0).sqrt();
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
    for site in at {
        let roll =
            |k: u32| (hash_u32(site.seed ^ k.wrapping_mul(0x9e37_79b9)) & 0xffff) as f32 / 65535.0;
        let (u, v, up) = frame_on(site.normal);
        let count = 2 + (roll(1) * 4.99) as u32;
        for c in 0..count {
            // Neighbours set apart, one or two widths between them
            let turn = std::f32::consts::TAU * (c as f32 / 5.0 + 0.10 * roll(20 + c) + roll(2));
            let far = if c == 0 {
                0.0
            } else {
                0.0050 + 0.0025 * roll(30 + c)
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
            let size = 0.001 * (0.85 + 0.3 * roll(40 + c));
            let place = |x: f32, y: f32, z: f32| {
                let flat = add(scale3(a, 1.08 * x * size), scale3(b, 0.94 * z * size));
                add(p, add(flat, scale3(n, y * size)))
            };
            // Eggs first, lying loosely on the floor: the clear skin is drawn over them
            let eggs = 3 + (6.99 * roll(50 + c)) as u32;
            let mut laid: Vec<[f32; 2]> = Vec::new();
            for k in 0..60 {
                let r = 0.92 * roll(100 + 97 * c + 2 * k).sqrt();
                let (sin, cos) = (std::f32::consts::TAU * roll(101 + 97 * c + 2 * k)).sin_cos();
                let spot = [r * cos, r * sin];
                let free = |q: &[f32; 2]| (q[0] - spot[0]).hypot(q[1] - spot[1]) > 0.40;
                if laid.iter().all(free) {
                    let ball = 0.20 + 0.04 * roll(300 + 97 * c + k);
                    let at = place(spot[0], ball + 0.12, spot[1]);
                    push_ball(pm, at, ball * size, [-2.0, 0.0]);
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
                    let uv = [k as f32 / SIDES as f32, i as f32 / 8.0];
                    pm.push_vertex(place(r * co, *y, r * s), normal, uv, [-1.0, 0.0], [1.0; 4]);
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
    let aside = if up[1].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalize(cross(aside, up));
    (u, cross(up, u), up)
}

/// The spot on the rock below `p`, seen along `up`, and the direction away from the rock there.
fn onto_rock(rock: impl Fn([f32; 3]) -> f32, p: [f32; 3], up: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    const E: f32 = 0.0015;
    let mut p = add(p, scale3(up, 0.005));
    for _ in 0..40 {
        p = add(p, scale3(up, -0.4 * rock(p).clamp(-0.002, 0.002)));
    }
    let slope = |k: usize| {
        let (mut a, mut b) = (p, p);
        a[k] += E;
        b[k] -= E;
        rock(a) - rock(b)
    };
    let n = add([slope(0), slope(1), slope(2)], scale3(up, 1e-5));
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
    let mut pm = ProcMesh::default();
    for &(pos, grams, seed) in at {
        let roll =
            |k: u32| (hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)) & 0xffff) as f32 / 65535.0;
        // Four fifths of it is water; five times as long as thick
        let radius = (5.0e-6 * grams / (std::f32::consts::PI * 8.0))
            .cbrt()
            .max(3e-4);
        let bow = 1.2 + 1.6 * roll(1);
        let (sin, cos) = (std::f32::consts::TAU * roll(2)).sin_cos();
        let long = 9.0 * radius;
        let base = pm.positions.len() as u32;
        for i in 0..=RINGS {
            let t = i as f32 / RINGS as f32;
            let turn = bow * (t - 0.5);
            let (s, c) = turn.sin_cos();
            let (x, z) = (long / bow * s, long / bow * (c - 0.8));
            // Thick in front, thin at the tail, notched between the segments
            let thick = (4.0 * t * (1.0 - t)).powf(0.35) * (1.15 - 0.55 * t);
            let notch = 1.0 - 0.10 * (t * 6.0 * std::f32::consts::TAU).cos().max(0.0);
            let r = radius * thick * notch;
            for k in 0..SIDES {
                let (sy, cr) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let local = [cr * s, sy, cr * c];
                let q = [
                    x + r * local[0],
                    0.0025 + radius + r * local[1],
                    z + r * local[2],
                ];
                let spin = |v: [f32; 3]| [v[0] * cos - v[2] * sin, v[1], v[0] * sin + v[2] * cos];
                let tone = 0.85 + 0.3 * roll(10 + i);
                pm.push_vertex(
                    add(pos, spin(q)),
                    spin(local),
                    [t, k as f32 / SIDES as f32],
                    [0.0; 2],
                    [0.62 * tone, 0.34 * tone, 0.24 * tone, 1.0],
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
        (SHELL_TEX_H * SHELL_VARIANTS) as i32,
        false,
        Format::RGBA8,
        &bytes,
    )
    .expect("shell atlas image");
    img.generate_mipmaps();
    ImageTexture::create_from_image(&img).expect("shell atlas texture")
}

/// Fine render-only rock surface plus, per fine vertex, the simulation mesh vertex whose
/// ecology (CCA, algae, light...) it shows.
pub struct VisualRock {
    pub mesh: ProcMesh,
    pub coarse_vertex: Vec<u32>,
}

/// How finely the rock is drawn: a wide tank holds several times as much of it, seen from further off.
pub fn rock_options(baked: &reef_procgen::BakedAquascape) -> VisualRockOptions {
    let usual = VisualRockOptions::default();
    let by = (baked.field.tank.length_x / 0.75).clamp(1.0, 1.6);
    VisualRockOptions {
        cell_m: usual.cell_m * by,
        ..usual
    }
}

/// Build the visual rock for a baked aquascape (run off the main thread: ~1 s).
pub fn build_visual_rock(baked: &reef_procgen::BakedAquascape) -> VisualRock {
    use reef_kernels::PatchMaterial;
    use reef_procgen::visual_rock::build_visual_rock_mesh;
    let mesh = build_visual_rock_mesh(&baked.field, &rock_options(baked));
    // Spatial hash of the simulation's live-rock vertices (6 mm buckets)
    let cell = 0.006f32;
    let key = |p: [f32; 3]| {
        (
            (p[0] / cell).floor() as i32,
            (p[1] / cell).floor() as i32,
            (p[2] / cell).floor() as i32,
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
    let coarse_vertex = mesh
        .positions
        .iter()
        .map(|p| {
            let (cx, cy, cz) = key(*p);
            let mut best = (f32::MAX, 0u32);
            for r in 1..=3 {
                for dz in -r..=r {
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if let Some(list) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                                for &vi in list {
                                    let q = baked.mesh.positions[vi as usize];
                                    let d = (q[0] - p[0]).powi(2)
                                        + (q[1] - p[1]).powi(2)
                                        + (q[2] - p[2]).powi(2);
                                    if d < best.0 {
                                        best = (d, vi);
                                    }
                                }
                            }
                        }
                    }
                }
                if best.0 < f32::MAX {
                    break;
                }
            }
            best.1
        })
        .collect();
    VisualRock {
        mesh,
        coarse_vertex,
    }
}
