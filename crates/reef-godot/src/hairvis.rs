//! Hair algae for the viewer: tufts of threads standing on the rock, the sand and the back glass.

use std::sync::mpsc::{channel, TryRecvError};

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::ReefWorld;
use reef_kernels::PatchMaterial;
use reef_procgen::proc_mesh::ProcMesh;

use crate::paint::{mixed, SPREAD};
use crate::{procvis, ReefController};

/// Tufts per square metre where the stand is closed, and the most drawn in a tank.
const TUFTS_PER_M2: f32 = 9000.0;
const MOST_TUFTS: f32 = 26_000.0;
/// Dry mass (g/m^2) of a closed stand, and below which nothing shows.
const CLOSED_G_M2: f32 = 8.0;
const BARE_G_M2: f32 = 0.4;
/// Strips in a tuft; the shader draws several threads on each.
const STRIPS: usize = 11;
const JOINTS: usize = 5;

/// Height (m) of a stand of `g` dry grams per square metre: 1 cm at 2, 3 cm at 13 and 8 cm at 55, guessed
/// from photographs of a real bloom.
fn height_m(g: f32) -> f32 {
    const AT_1_G_M: f32 = 0.0052;
    const TALLER: f32 = 0.68;
    AT_1_G_M * g.max(0.0).powf(TALLER)
}

/// A stand is not a lawn: thick clumps of a few centimetres with thin places between them. How much
/// grows at `p` against the mean, 0.2 to 1.8.
fn tufty(p: Vector3) -> f32 {
    // Three waves a few centimetres long (rad/m), across each other
    let wave = |a: f32, b: f32, c: f32| (p.x * a + p.y * b + p.z * c).sin();
    let sum = wave(130.0, 40.0, 57.0) + wave(-71.0, 90.0, 149.0) + wave(211.0, 160.0, -97.0);
    (1.0 + 0.45 * sum).clamp(0.2, 1.8)
}

/// The next number in `0..1` from `state` (xorshift, Marsaglia 2003), by its upper 24 bits.
fn random(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / (1 << 24) as f32
}

/// One tuft of height 1 (drawn by eye) around the origin: strips that lean apart. UV = (across 0..1, along 0..1),
/// UV2.x = a random number per strip.
fn tuft() -> ProcMesh {
    let mut m = ProcMesh::default();
    let mut rng = 0x7a31_55c1;
    for _ in 0..STRIPS {
        let turn = random(&mut rng) * std::f32::consts::TAU;
        // Where it stands, how far it leans out, and its height
        let foot = 0.3 * random(&mut rng).sqrt();
        let (fx, fz) = (foot * turn.cos(), foot * turn.sin());
        let lean = 0.05 + 0.55 * random(&mut rng);
        let tall = 0.55 + 0.45 * random(&mut rng);
        let face = random(&mut rng) * std::f32::consts::TAU;
        // Each strip winds a little on its way up
        let wind = 2.0 * (random(&mut rng) - 0.5);
        let wave = [0; 2].map(|_| random(&mut rng) * std::f32::consts::TAU);
        let id = random(&mut rng);
        let first = m.positions.len() as u32;
        for j in 0..=JOINTS {
            let t = j as f32 / JOINTS as f32;
            let out = lean * tall * t * t;
            let turn = turn + wind * t;
            let wide = 0.13 * (0.75 + 0.5 * t);
            let curl = wave.map(|w| 0.05 * t * ((5.0 * t + w).sin() - w.sin()));
            for side in [-1.0, 1.0] {
                m.positions.push([
                    fx + curl[0] + out * turn.cos() + side * wide * face.cos(),
                    tall * t * (1.0 - 0.3 * lean * t),
                    fz + curl[1] + out * turn.sin() + side * wide * face.sin(),
                ]);
                m.normals.push([-face.sin(), 0.0, face.cos()]);
                m.uvs.push([0.5 + 0.5 * side, t]);
                m.uv2s.push([id, 0.0]);
                m.colors.push([1.0; 4]);
            }
            if j > 0 {
                let k = first + 2 * j as u32;
                m.indices.extend([k - 2, k - 1, k, k - 1, k + 1, k]);
            }
        }
    }
    m
}

/// A triangle that tufts can stand on: corners, normals, and the mass on each corner (g/m^2).
struct Ground {
    p: [Vector3; 3],
    n: [Vector3; 3],
    g: [f32; 3],
}

fn vector(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

/// Mass on each corner of the simulation mesh, averaged over the patches of the kinds `of` around it.
fn corner_mass(world: &ReefWorld, of: &[PatchMaterial]) -> Vec<[f32; 1]> {
    let mesh = &world.baked.mesh;
    let mut sum = vec![[0.0_f32; 2]; mesh.positions.len()];
    for (i, q) in mesh.quad_indices.iter().enumerate() {
        if of.contains(&PatchMaterial::from_u8(world.baked.patches.material[i])) {
            for &v in q {
                sum[v as usize][0] += world.ecology.hair_g_m2[i];
                sum[v as usize][1] += 1.0;
            }
        }
    }
    sum.iter().map(|s| [s[0] / s[1].max(1.0)]).collect()
}

fn grounds(world: &ReefWorld, rock: Option<&procvis::VisualRock>, back: bool) -> Vec<Ground> {
    let mesh = &world.baked.mesh;
    let mut out = Vec::new();
    let on_rock = corner_mass(world, &[PatchMaterial::LiveRock]);
    if let Some(r) = rock {
        for t in r.mesh.indices.chunks_exact(3) {
            let at = [t[0] as usize, t[1] as usize, t[2] as usize];
            out.push(Ground {
                p: at.map(|v| vector(r.mesh.positions[v])),
                n: at.map(|v| vector(r.mesh.normals[v])),
                g: at.map(|v| r.shown(v, &on_rock)[0]),
            });
        }
    }
    let on_sand = corner_mass(world, &[PatchMaterial::SandTop]);
    let on_glass = corner_mass(world, &[PatchMaterial::GlassBack]);
    for (i, q) in mesh.quad_indices.iter().enumerate() {
        let (mass, sand) = match PatchMaterial::from_u8(world.baked.patches.material[i]) {
            PatchMaterial::SandTop => (&on_sand, true),
            PatchMaterial::LiveRock if rock.is_none() => (&on_rock, false),
            PatchMaterial::GlassBack if back => (&on_glass, false),
            _ => continue,
        };
        for at in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            let at = at.map(|v| v as usize);
            let mut p = at.map(|v| vector(mesh.positions[v]));
            let mut n = at.map(|v| vector(mesh.normals[v]));
            if sand {
                for k in 0..3 {
                    p[k].y = world.sand.height_at(p[k].x, p[k].z);
                    n[k] = vector(world.sand.normal_at(p[k].x, p[k].z));
                }
            }
            out.push(Ground {
                p,
                n,
                g: at.map(|v| mass[v][0]),
            });
        }
    }
    out
}

/// Changes when the tufts should be drawn again.
fn revision(world: &ReefWorld) -> i64 {
    /// Steps for each factor e in mass: 5% each. The thinnest that shows has a positive number.
    const STEPS_PER_E: f32 = 20.0;
    const ABOVE_BARE: i64 = 100;
    world.ecology.hair_g_m2.iter().fold(0_i64, |h, &g| {
        let step = if g < BARE_G_M2 {
            0
        } else {
            (g.ln() * STEPS_PER_E).round() as i64 + ABOVE_BARE
        };
        mixed(h, step)
    })
}

/// Numbers of a tuft in the buffer of a `MultiMesh`: three rows of its place, and its custom data.
const NUMBERS: usize = 16;

/// The tufts, each with (random number, how green, height in m) as custom data. A tuft keeps its place while the stand
/// grows, so what is drawn does not jump about.
fn tufts(world: &ReefWorld, rock: Option<&procvis::VisualRock>, back: bool) -> Vec<f32> {
    if world.ecology.hair_g_m2.iter().all(|&g| g < BARE_G_M2) {
        return vec![];
    }
    let ground = grounds(world, rock, back);
    let area = |s: &Ground| 0.5 * (s.p[1] - s.p[0]).cross(s.p[2] - s.p[0]).length();
    let covered: f32 = ground
        .iter()
        .filter(|s| s.g.iter().sum::<f32>() > 3.0 * BARE_G_M2)
        .map(area)
        .sum();
    let thinned = (MOST_TUFTS / (TUFTS_PER_M2 * covered).max(1.0)).min(1.0);

    /// A constant of MurmurHash2, so that the first triangle does not start at 1.
    const START: u32 = 0x5bd1_e995;
    /// How much they turn up to the light, and each its own way, against the ground they stand on.
    const UPWARDS: f32 = 0.4;
    const ASTRAY: f32 = 0.4;
    /// Height of a tuft against the stand: least, and how much more at most.
    const VARIES: [f32; 2] = [0.6, 0.8];
    /// Least width of a tuft (m), and how much wider it is at most in a thinned stand.
    const NARROWEST_M: f32 = 0.008;
    const WIDENED: f32 = 1.8;
    /// Rooted this deep (m).
    const ROOTED_M: f32 = 0.0006;
    /// Mass (g/m^2) that is drawn as a full green.
    const GREENEST_G_M2: f32 = 40.0;
    let mut tufts: Vec<f32> = Vec::new();
    for (k, s) in ground.iter().enumerate() {
        let mut rng = (k as u32).wrapping_mul(SPREAD) ^ START | 1;
        random(&mut rng);
        let mut left = area(s) * TUFTS_PER_M2;
        while left > 0.0 {
            let here = random(&mut rng) < left;
            left -= 1.0;
            let [rank, a, b, id, yaw] = std::array::from_fn(|_| random(&mut rng));
            let (a, b) = if a + b > 1.0 {
                (1.0 - a, 1.0 - b)
            } else {
                (a, b)
            };
            let w = [1.0 - a - b, a, b];
            let g: f32 = (0..3).map(|c| w[c] * s.g[c]).sum();
            let at = s.p[0] * w[0] + s.p[1] * w[1] + s.p[2] * w[2];
            if !here || g < BARE_G_M2 || rank > thinned * (g * tufty(at) / CLOSED_G_M2).min(1.0) {
                continue;
            }
            let normal = (s.n[0] * w[0] + s.n[1] * w[1] + s.n[2] * w[2]).normalized_or_zero();
            // They stand off the surface and turn up to the light
            let way = Vector3::new(yaw - 0.5, 0.0, b - 0.5);
            let up = (normal + Vector3::UP * UPWARDS + way * ASTRAY).normalized_or_zero();
            if up == Vector3::ZERO {
                continue;
            }
            let side = up
                .cross(Vector3::new(yaw - 0.5, 0.31, id - 0.5))
                .normalized_or_zero();
            let tall = height_m(g * tufty(at)) * (VARIES[0] + VARIES[1] * id);
            // Tufts of a thinned stand are wider, so it stays closed
            let wide = tall.max(NARROWEST_M) * thinned.sqrt().recip().min(WIDENED);
            let basis = Basis::from_cols(side * wide, up * tall, side.cross(up) * wide);
            let (rows, at) = (basis.rows, at - normal * ROOTED_M);
            for (row, at) in rows.iter().zip(at.to_array()) {
                tufts.extend([row.x, row.y, row.z, at]);
            }
            tufts.extend([id, (g / GREENEST_G_M2).min(1.0), tall, wide]);
        }
    }
    tufts
}

#[godot_api(secondary)]
impl ReefController {
    #[func]
    fn hair_algae_revision(&self) -> i64 {
        let grown = self.sim.view.as_ref().map_or(0, revision);
        grown.wrapping_mul(2) | self.visual_rock.is_some() as i64
    }

    /// Work out the tufts on a thread of their own. `grown_hair` then has them.
    #[func]
    fn grow_hair(&mut self, back_glass: bool) {
        if self.sim.view.is_none() {
            return;
        }
        let (tx, rx) = channel();
        let (world, rock) = (self.sim.copy(), self.visual_rock.clone());
        std::thread::spawn(move || {
            reef_core::threads::step_back();
            if let Ok(world) = world.recv() {
                let _ = tx.send(tufts(&world, rock.as_deref(), back_glass));
            }
        });
        self.hair = Some(rx);
    }

    #[func]
    fn is_growing_hair(&self) -> bool {
        self.hair.is_some()
    }

    /// The tufts once they are worked out, else null. Call every frame.
    #[func]
    fn grown_hair(&mut self) -> Option<Gd<MultiMesh>> {
        let tufts = match self.hair.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            done => done.ok(),
        };
        self.hair = None;
        let tufts = tufts?;
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_custom_data(true);
        let mut mesh = ArrayMesh::new_gd();
        procvis::add_proc_surface(&mut mesh, &tuft());
        mm.set_mesh(&mesh);
        mm.set_instance_count((tufts.len() / NUMBERS) as i32);
        if !tufts.is_empty() {
            mm.set_buffer(&PackedFloat32Array::from(tufts));
        }
        Some(mm)
    }
}
