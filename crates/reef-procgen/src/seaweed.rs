//! Bodies of the seaweeds other than *Sargassum* (`reef_core::seaweed`): *Halimeda*, two *Caulerpa*,
//! *Chaetomorpha*, *Gracilaria*, sea lettuce and bubble algae.
//!
//! Each is in metres, stands on the origin and points along +Y. The same `seed` at a larger size gives the same
//! plant with more to it: more discs, grapes and branches, not larger ones. Shapes and proportions are by eye,
//! after photographs of wild plants (see `docs/sources/seaweeds.md`).
//!
//! Vertex channels for `seaweed.gdshader`: `uv` = (place across or round the organ, how limp it is there: 0 at
//! the foot, 1 at a tip, -1 on the core of a tangle), `uv2` = (0 in the middle of a frond, 1 at its edge or end; random number of the
//! organ), `color` = (share of light that gets in among the fronds, age: 0 young to 1 old, place along the
//! organ in centimetres, 1 for flesh and 0 for stalks).

use std::f32::consts::{PI, TAU};

use reef_kernels::sdf_math::hash_u32;

use crate::proc_mesh::{
    across, add, cross, dot, grid_indices, grid_normals, icosphere, length, lerp, lerp3, normalize,
    scale3, smoothstep, sub, ProcMesh, GOLDEN_ANGLE,
};

type V3 = [f32; 3];

struct Dice(u32);

impl Dice {
    fn new(seed: u32) -> Self {
        Self(hash_u32(seed ^ 0x5eaf_00d5))
    }

    fn unit(&mut self) -> f32 {
        self.0 = hash_u32(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.unit())
    }

    /// A vector within a ball of radius 1, more often near its middle.
    fn jitter(&mut self) -> V3 {
        std::array::from_fn(|_| self.unit() + self.unit() - 1.0)
    }

    /// Dice of a part, which stay the same whatever is thrown before.
    fn part(&self, k: u32) -> Self {
        Self(hash_u32(self.0 ^ k.wrapping_mul(0x85eb_ca6b)))
    }
}

/// `v` turned by `a` (rad) around the unit vector `axis`.
fn turned(v: V3, axis: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    add(
        add(scale3(v, c), scale3(cross(axis, v), s)),
        scale3(axis, dot(axis, v) * (1.0 - c)),
    )
}

/// What a round organ looks like along its way.
#[derive(Clone, Copy)]
struct Skin {
    sides: usize,
    /// Limpness at its start and end.
    limp: [f32; 2],
    age: [f32; 2],
    light: [f32; 2],
    random: f32,
    flesh: f32,
}

/// A round organ along `path`, as thick as `radius` says (0..1 along it), closed at its end.
fn tube(m: &mut ProcMesh, path: &[V3], radius: impl Fn(f32) -> f32, skin: Skin) {
    let n = path.len();
    let base = m.vertex_count() as u32;
    let mut beside = across(normalize(sub(path[1], path[0])))[0];
    let mut run = 0.0;
    for i in 0..n {
        let dir = normalize(sub(path[(i + 1).min(n - 1)], path[i.saturating_sub(1)]));
        // Carry the frame along without twist
        beside = normalize(sub(beside, scale3(dir, dot(beside, dir))));
        let other = cross(dir, beside);
        let t = i as f32 / (n - 1) as f32;
        if i > 0 {
            run += length(sub(path[i], path[i - 1]));
        }
        let at = |[a, b]: [f32; 2]| lerp(a, b, t);
        let r = radius(t);
        for k in 0..skin.sides {
            let a = k as f32 / skin.sides as f32;
            let (s, c) = (TAU * a).sin_cos();
            let out = add(scale3(beside, c), scale3(other, s));
            m.push_vertex(
                add(path[i], scale3(out, r)),
                out,
                [a, at(skin.limp)],
                [t, skin.random],
                [at(skin.light), at(skin.age), 100.0 * run, skin.flesh],
            );
        }
    }
    grid_indices(m, base, n, skin.sides, true);
    let last = base + ((n - 1) * skin.sides) as u32;
    let dir = normalize(sub(path[n - 1], path[n - 2]));
    let tip = m.push_vertex(
        add(path[n - 1], scale3(dir, 0.6 * radius(1.0))),
        dir,
        [0.0, skin.limp[1]],
        [1.0, skin.random],
        [skin.light[1], skin.age[1], 100.0 * run, skin.flesh],
    );
    for k in 0..skin.sides as u32 {
        m.push_tri_oriented(last + k, last + (k + 1) % skin.sides as u32, tip);
    }
}

/// How much light gets to `p` in a dome `tall` and `wide`: little at its foot and in its middle.
fn light_in(p: V3, tall: f32, wide: f32) -> f32 {
    let out = [2.0 * p[0] / wide, p[1] / tall, 2.0 * p[2] / wide];
    smoothstep(0.0, 1.0, length(out)).max(0.12)
}

/// *Halimeda opuntia*: a dense clump of chains. Discs about 7 mm across with three lobes stand on each other's
/// upper edges and fork freely in all planes.
pub fn halimeda(seed: u32, tall: f32, wide: f32) -> ProcMesh {
    /// Length of a disc, its width to that, half its thickness (m), and discs per square metre of dome.
    const DISC_M: f32 = 0.0072;
    const WIDTH: f32 = 1.25;
    const HALF_THICK_M: f32 = 0.0005;
    const CHAINS: u32 = 13;
    struct Disc {
        at: V3,
        dir: V3,
        face: V3,
        depth: u32,
        size: f32,
    }
    let dice = Dice::new(seed);
    let mut m = ProcMesh::default();
    let inside = |p: V3| {
        let q = [2.0 * p[0] / wide, p[1] / tall, 2.0 * p[2] / wide];
        length(q)
    };
    let mut todo: std::collections::VecDeque<Disc> = (0..CHAINS)
        .map(|k| {
            let mut d = dice.part(k);
            let a = k as f32 * GOLDEN_ANGLE;
            let lean = 1.25 * ((k as f32 + 0.3) / CHAINS as f32).sqrt();
            let dir = [lean.sin() * a.cos(), lean.cos(), lean.sin() * a.sin()];
            let foot = 0.12 * wide * lean;
            Disc {
                at: [foot * a.cos(), 0.0, foot * a.sin()],
                dir,
                face: normalize(add(across(dir)[0], scale3(d.jitter(), 0.6))),
                depth: 0,
                size: d.between(0.8, 1.0),
            }
        })
        .collect();
    let mut made = 0u32;
    let most = (tall * wide * 80_000.0) as u32 + 14;
    while let Some(disc) = todo.pop_front() {
        if made >= most {
            break;
        }
        made += 1;
        let mut d = dice.part(1000 + made);
        let long = DISC_M * disc.size;
        let tip = add(disc.at, scale3(disc.dir, 0.92 * long));
        let out = inside(tip);
        let age = 1.0 - smoothstep(0.25, 0.95, out);
        half_moon(
            &mut m,
            disc.at,
            disc.dir,
            disc.face,
            [WIDTH * long, long, HALF_THICK_M],
            [light_in(tip, tall, wide), age, d.unit()],
            tip[1] / tall.max(0.01),
        );
        if out > 1.0 {
            continue;
        }
        let r = d.unit();
        let n = if disc.depth < 1 || r < 0.17 {
            2
        } else if r < 0.19 {
            3
        } else {
            1
        };
        for k in 0..n {
            let spread = if n == 1 {
                d.between(-0.4, 0.4)
            } else {
                1.5 * (k as f32 / (n - 1) as f32 - 0.5) + d.between(-0.25, 0.25)
            };
            let side = normalize(cross(disc.face, disc.dir));
            let mut dir = turned(disc.dir, disc.face, spread);
            dir = turned(dir, side, d.between(-0.6, 0.6));
            // Outwards and up, where the light is
            let outwards = normalize([tip[0], 0.5 * tip[1] + 0.25 * tall, tip[2]]);
            dir = normalize(add(dir, scale3(outwards, 0.55)));
            let start = add(tip, scale3(side, -0.38 * WIDTH * long * spread));
            let face = turned(disc.face, dir, d.between(-1.5, 1.5));
            let face = normalize(sub(face, scale3(dir, dot(face, dir))));
            todo.push_back(Disc {
                at: start,
                dir,
                face,
                depth: disc.depth + 1,
                size: d.between(0.75, 1.1),
            });
        }
    }
    m
}

/// A flat disc with three lobes that stands on its narrow foot at `at`. `size` = width, length, half thickness;
/// `look` = light, age and random number.
fn half_moon(
    m: &mut ProcMesh,
    at: V3,
    dir: V3,
    face: V3,
    size: [f32; 3],
    look: [f32; 3],
    limp: f32,
) {
    const RIM: usize = 17;
    let side = cross(dir, face);
    let [wide, long, thick] = size;
    let [light, age, random] = look;
    let color = [light, age, 0.0, 1.0];
    let outline = |k: usize| {
        // From the foot around and back
        let a = TAU * k as f32 / RIM as f32 - 0.5 * PI;
        let up = 0.5 + 0.5 * a.sin();
        let lobes = 1.0 + 0.20 * up * (3.0 * (a - 0.5 * PI)).cos();
        let waist = lerp(0.35, 1.0, smoothstep(0.0, 0.55, up));
        (0.5 * wide * a.cos() * waist * lobes, long * up * lobes)
    };
    let place = |x: f32, y: f32, z: f32| {
        add(
            at,
            add(add(scale3(side, x), scale3(dir, y)), scale3(face, z)),
        )
    };
    for s in [1.0_f32, -1.0] {
        let base = m.vertex_count() as u32;
        let n = scale3(face, s);
        m.push_vertex(
            place(0.0, 0.55 * long, s * thick),
            n,
            [0.5, limp],
            [0.0, random],
            color,
        );
        for (ring, inward) in [(0.72, 1.0), (1.0, 0.25)] {
            for k in 0..RIM {
                let (x, y) = outline(k);
                let (x, y) = (ring * x, 0.55 * long + ring * (y - 0.55 * long));
                let out = add(scale3(side, x), scale3(dir, y - 0.55 * long));
                let tilt = if ring < 1.0 { 0.15 } else { 1.0 };
                let normal = normalize(add(n, scale3(normalize(out), tilt)));
                let uv2 = [(ring - 0.72) / 0.28 * 0.75 + 0.25, random];
                m.push_vertex(
                    place(x, y, s * thick * inward),
                    normal,
                    [0.5, limp],
                    uv2,
                    color,
                );
            }
        }
        let ring = |r: u32, k: usize| base + 1 + r * RIM as u32 + (k % RIM) as u32;
        for k in 0..RIM {
            m.push_tri_oriented(base, ring(0, k), ring(0, k + 1));
            m.push_tri_oriented(ring(0, k), ring(1, k), ring(1, k + 1));
            m.push_tri_oriented(ring(0, k), ring(1, k + 1), ring(0, k + 1));
        }
    }
}

/// *Caulerpa racemosa*: upright axes crowded with grapes on short stalks.
pub fn grapes(seed: u32, tall: f32, wide: f32) -> ProcMesh {
    /// Radius of a grape, and how far apart along the axis they come out (m).
    const GRAPE_M: f32 = 0.0020;
    const EVERY_M: f32 = 0.00070;
    let dice = Dice::new(seed);
    let ball = icosphere(1);
    let mut m = ProcMesh::default();
    let fronds = 2 + (wide / 0.016) as u32;
    for f in 0..fronds {
        let mut d = dice.part(f);
        let long = tall * if f == 0 { 1.0 } else { d.between(0.45, 0.95) };
        let a = f as f32 * GOLDEN_ANGLE + d.between(-0.4, 0.4);
        let r = 0.30 * wide * ((f as f32 + 0.2) / fronds as f32).sqrt();
        let foot = [r * a.cos(), 0.0, r * a.sin()];
        let lean = d.between(0.10, 0.45);
        let bend = [lean * a.cos(), 0.0, lean * a.sin()];
        let at = |t: f32| add(foot, add([0.0, long * t, 0.0], scale3(bend, long * t * t)));
        let path: Vec<V3> = (0..8).map(|k| at(k as f32 / 7.0 * 0.96)).collect();
        let skin = Skin {
            sides: 5,
            limp: [0.0, 1.0],
            age: [0.5, 0.0],
            light: [0.35, 0.6],
            random: d.unit(),
            flesh: 1.0,
        };
        tube(&mut m, &path, |t| lerp(0.0009, 0.0006, t), skin);
        let n = (long / EVERY_M) as u32;
        for k in 2..n {
            let t = k as f32 / n as f32;
            // Bare at the very foot
            if t * long < 0.004 {
                continue;
            }
            let turn = k as f32 * GOLDEN_ANGLE;
            let size = GRAPE_M * d.between(0.75, 1.15) * lerp(1.0, 0.72, smoothstep(0.75, 1.0, t));
            let up = lerp(0.35, 1.6, smoothstep(0.7, 1.0, t));
            let way = normalize([turn.cos(), up, turn.sin()]);
            let reach = size * d.between(1.3, 2.0) * lerp(1.0, 0.75, smoothstep(0.8, 1.0, t));
            let mid = add(at(t), scale3(way, reach));
            let light = lerp(0.45, 1.0, t);
            let random = d.unit();
            let base = m.vertex_count() as u32;
            for p in &ball.positions {
                // A little flat on top, drawn out to the stalk
                let away = dot(*p, way);
                let stem = 0.45 * (-away - 0.6).max(0.0);
                let q = add(*p, scale3(way, -0.12 * away.max(0.0) - stem));
                m.push_vertex(
                    add(mid, scale3(q, size)),
                    *p,
                    [0.5, t],
                    [0.5 + 0.5 * away, random],
                    [light * lerp(0.55, 1.0, 0.5 + 0.5 * away), 1.0 - t, 0.0, 1.0],
                );
            }
            m.indices.extend(ball.indices.iter().map(|i| i + base));
        }
    }
    m
}

/// *Caulerpa prolifera*: smooth oblong blades, each on a short round stalk; now and then a small one grows out
/// of the face of another.
pub fn blades(seed: u32, tall: f32, wide: f32) -> ProcMesh {
    let dice = Dice::new(seed);
    let mut m = ProcMesh::default();
    let n = 2 + (wide / 0.013) as u32;
    for k in 0..n {
        let mut d = dice.part(k);
        let long = tall * if k == 0 { 1.0 } else { d.between(0.4, 0.95) };
        let a = k as f32 * GOLDEN_ANGLE + d.between(-0.5, 0.5);
        let r = 0.28 * wide * ((k as f32 + 0.1) / n as f32).sqrt();
        let foot = [r * a.cos(), 0.0, r * a.sin()];
        let half = (0.085 * long + 0.0028).min(0.0095) * d.between(0.85, 1.15);
        let lean = d.between(0.05, 0.40);
        let turn = d.between(0.0, TAU);
        let mid = blade(
            &mut m,
            &mut d,
            foot,
            [0.0, 1.0, 0.0],
            [long, half, lean],
            turn,
            0.0,
        );
        if d.unit() < 0.35 && long > 0.05 {
            let (at, dir) = mid;
            let way = normalize(add(dir, scale3(d.jitter(), 0.7)));
            let turn = d.between(0.0, TAU);
            blade(
                &mut m,
                &mut d,
                at,
                way,
                [0.4 * long, 0.75 * half, 0.2],
                turn,
                0.6,
            );
        }
    }
    m
}

/// One blade from `foot` along `up`: `size` = length, half width, and how far it leans. Returns a place on its
/// upper half, and the way it points there.
fn blade(
    m: &mut ProcMesh,
    d: &mut Dice,
    foot: V3,
    up: V3,
    size: [f32; 3],
    turn: f32,
    limp: f32,
) -> (V3, V3) {
    const ROWS: usize = 18;
    const COLS: usize = 7;
    let [long, half, lean] = size;
    let [e1, e2] = across(up);
    let aside = add(scale3(e1, turn.cos()), scale3(e2, turn.sin()));
    let side = cross(up, aside);
    let stalk = (0.10 * long).min(0.008);
    let wave = d.between(0.0, TAU);
    let twist = d.between(-0.7, 0.7);
    let at = |t: f32| {
        let sway = lean * t * t + 0.05 * (5.0 * t + wave).sin() * t;
        add(foot, add(scale3(up, long * t), scale3(aside, long * sway)))
    };
    let random = d.unit();
    let t0 = stalk / long;
    let skin = Skin {
        sides: 5,
        limp: [limp, limp + 0.1],
        age: [0.8, 0.6],
        light: [0.4, 0.5],
        random,
        flesh: 1.0,
    };
    let path: Vec<V3> = (0..4).map(|k| at(2.0 * t0 * k as f32 / 3.0)).collect();
    tube(m, &path, |t| lerp(0.0010, 0.0006, t), skin);
    // More rows near the round tip
    let closer = |r: usize| 1.0 - (1.0 - r as f32 / (ROWS - 1) as f32).powf(1.8);
    let mut pos = Vec::with_capacity(ROWS * COLS);
    for r in 0..ROWS {
        let s = closer(r);
        let t = lerp(t0, 1.0, s);
        // Wedge at the foot, parallel sides, round tip
        let w = half
            * smoothstep(-0.10, 0.28, s).max(0.12)
            * (1.0 - ((s - 0.84) / 0.16).max(0.0).powi(2)).max(0.0).sqrt();
        let (sin, cos) = (twist * s).sin_cos();
        let across = add(scale3(side, cos), scale3(aside, sin));
        let face = cross(up, across);
        for c in 0..COLS {
            let x = 2.0 * c as f32 / (COLS - 1) as f32 - 1.0;
            let ripple = 0.10 * half * (9.0 * s + 2.0 * x + wave).sin() * x.abs();
            let cup = -0.18 * half * x * x;
            let q = add(at(t), scale3(across, w.max(1e-5) * x));
            pos.push(add(q, scale3(face, ripple + cup)));
        }
    }
    let normals = grid_normals(&pos, ROWS, COLS, false, 1.0);
    let base = m.vertex_count() as u32;
    for (i, (p, n)) in pos.iter().zip(&normals).enumerate() {
        let s = closer(i / COLS);
        let x = 2.0 * (i % COLS) as f32 / (COLS - 1) as f32 - 1.0;
        m.push_vertex(
            *p,
            *n,
            [0.5 + 0.5 * x, lerp(limp, 1.0, s)],
            [x.abs().max(smoothstep(0.8, 1.0, s)), random],
            [lerp(0.5, 1.0, s), 1.0 - s, 100.0 * long * s, 1.0],
        );
    }
    grid_indices(m, base, ROWS, COLS, false);
    let b = lerp(t0, 1.0, 0.6);
    (at(b), normalize(sub(at(b + 0.05), at(b))))
}

/// *Chaetomorpha linum*: a loose heap of long wiry threads that never branch, wander through each other, crimp here
/// and there, and stick out in loops. A dim core fills what one does not see.
pub fn tangle(seed: u32, wide: f32) -> ProcMesh {
    /// Half as thick as a thread (m), and how many times over the threads would cover the heap.
    const THREAD_M: f32 = 0.0003;
    const COVERS: f32 = 2.0;
    const NODES: usize = 40;
    const STEP_M: f32 = 0.0025;
    /// How far the heap reaches without its loops, as a share of the whole, and the core as a share of the heap.
    const HEAP: f32 = 0.74;
    const CORE: f32 = 0.62;
    /// Threads wander between these depths of the heap (1 = its surface); so many of them stray, as far as this.
    const WANDER: [f32; 2] = [0.66, 1.0];
    const STRAYS: f32 = 0.14;
    const STRAY_TO: f32 = 1.24;
    /// Beyond this share of its half width the heap gives way, so that it stays within.
    const SOFT_FROM: f32 = 0.80;
    /// Turn of a thread in a step (rad), and the chance and turn of a crimp.
    const BENDS: [f32; 2] = [0.10, 0.58];
    const CRIMPS: f32 = 0.035;
    const CRIMP: f32 = 1.1;
    let dice = Dice::new(seed);
    let r = 0.5 * wide * HEAP;
    let mid = [0.0, 0.80 * r, 0.0];
    let phase: V3 = {
        let mut d = dice.part(u32::MAX);
        std::array::from_fn(|_| TAU * d.unit())
    };
    // It slumps on the ground and is lumpy
    let shape = |p: V3| {
        let lump = 1.0
            + 0.17 * (2.1 * p[0] + 1.3 * p[1] + phase[0]).sin()
            + 0.12 * (3.4 * p[2] - 2.2 * p[1] + phase[1]).sin()
            + 0.07 * (5.3 * p[0] - 4.1 * p[2] + phase[2]).sin();
        let q = [p[0], if p[1] < 0.0 { 0.80 * p[1] } else { p[1] }, p[2]];
        let mut q = scale3(q, r * lump);
        let far = q[0].hypot(q[2]) / (0.5 * wide);
        if far > SOFT_FROM {
            // What sticks out far is drawn in, the more the farther
            let room = 1.0 - SOFT_FROM;
            let near = SOFT_FROM + room * (1.0 - (-(far - SOFT_FROM) / room).exp());
            q[0] *= near / far;
            q[2] *= near / far;
        }
        let mut q = add(mid, q);
        q[1] = q[1].max(THREAD_M);
        q
    };
    let mut m = ProcMesh::default();
    let core = icosphere(3);
    for p in &core.positions {
        let c = [0.25, 0.7, 0.0, 1.0];
        let random = 0.5 + 0.5 * (9.0 * p[0] + 7.0 * p[2]).sin();
        m.push_vertex(shape(scale3(*p, CORE)), *p, [0.5, -1.0], [0.0, random], c);
    }
    m.indices.extend(&core.indices);
    let thread_m2 = 2.0 * THREAD_M * STEP_M * (NODES - 1) as f32;
    let n = (COVERS * 4.0 * PI * r * r / thread_m2) as u32 + 20;
    for k in 0..n {
        let mut d = dice.part(k);
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
        let a = k as f32 * GOLDEN_ANGLE;
        let ring = (1.0 - y * y).sqrt();
        let start = d.between(WANDER[0], WANDER[1]);
        let mut p = scale3([ring * a.cos(), y, ring * a.sin()], start);
        let mut dir = normalize(add(d.jitter(), scale3(p, -0.3)));
        let mut axis = normalize(cross(dir, d.jitter()));
        let mut bend = d.between(BENDS[0], BENDS[1]);
        let most = if d.unit() < STRAYS {
            d.between(WANDER[1], STRAY_TO)
        } else {
            WANDER[1]
        };
        let mut path = Vec::with_capacity(NODES);
        let mut depths = Vec::with_capacity(NODES);
        for _ in 0..NODES {
            path.push(shape(p));
            depths.push(length(p));
            // The bend and its plane drift, so that no two loops are alike
            axis = normalize(add(axis, scale3(d.jitter(), 0.45)));
            bend = (bend + d.between(-0.09, 0.09)).clamp(BENDS[0], BENDS[1]);
            let turn = if d.unit() < CRIMPS { CRIMP } else { bend };
            dir = turned(dir, axis, turn);
            let depth = length(p).max(1e-3);
            let out = scale3(p, 1.0 / depth);
            let back = (WANDER[0] - depth).max(0.0) - (depth - most).max(0.0);
            dir = normalize(add(dir, scale3(out, 5.0 * back)));
            p = add(p, scale3(dir, STEP_M / r));
        }
        let skin = Skin {
            sides: 3,
            limp: [0.0, 0.25],
            age: [0.0, 0.0],
            light: [1.0, 1.0],
            random: d.unit(),
            flesh: 1.0,
        };
        let first = m.vertex_count();
        tube(&mut m, &path, |_| THREAD_M, skin);
        // Less light gets to threads deep in the heap and low on it
        for v in first..m.vertex_count() {
            let q = m.positions[v];
            let i = ((v - first) / skin.sides).min(NODES - 1);
            let deep = smoothstep(WANDER[0], 1.02, depths[i]);
            let high = smoothstep(0.0, 1.5 * r, q[1]);
            m.colors[v][0] = lerp(0.05, 1.0, deep * deep) * lerp(0.55, 1.0, high);
        }
    }
    m
}

/// *Gracilaria*: a bush of round fleshy branches that fork again and again and taper to points.
pub fn red_bush(seed: u32, tall: f32, wide: f32) -> ProcMesh {
    /// Way to the next fork, half thickness at the foot and at the last twigs (m).
    const FORK_M: [f32; 2] = [0.013, 0.028];
    const HALF_M: [f32; 2] = [0.0018, 0.0010];
    const STEMS: u32 = 7;
    const NODES: usize = 6;
    struct Twig {
        at: V3,
        dir: V3,
        half: f32,
        id: u32,
        left: f32,
    }
    let dice = Dice::new(seed);
    let mut m = ProcMesh::default();
    let mut todo: Vec<Twig> = (0..STEMS)
        .map(|k| {
            let mut d = dice.part(k);
            let a = k as f32 * GOLDEN_ANGLE;
            let lean = 0.95 * ((k as f32 + 0.1) / STEMS as f32).sqrt();
            Twig {
                at: [0.002 * a.cos(), 0.0, 0.002 * a.sin()],
                dir: [lean.sin() * a.cos(), lean.cos(), lean.sin() * a.sin()],
                half: HALF_M[0],
                id: k + 1,
                left: tall * d.between(0.75, 1.08),
            }
        })
        .collect();
    while let Some(twig) = todo.pop() {
        let mut d = dice.part(twig.id.wrapping_mul(77));
        let long = d.between(FORK_M[0], FORK_M[1]).min(twig.left);
        let ends = twig.left - long < 0.004;
        let bend = scale3(d.jitter(), 0.55);
        let path: Vec<V3> = (0..NODES)
            .map(|i| {
                let t = i as f32 / (NODES - 1) as f32;
                add(
                    twig.at,
                    add(scale3(twig.dir, long * t), scale3(bend, long * t * t)),
                )
            })
            .collect();
        let tip = path[NODES - 1];
        let up = |p: V3| (length(p) / tall.max(0.01)).min(1.0);
        let thin = if ends { 0.35 } else { 0.88 };
        let skin = Skin {
            sides: 6,
            limp: [up(twig.at), up(tip)],
            age: [1.0 - up(twig.at), 1.0 - up(tip)],
            light: [light_in(twig.at, tall, wide), light_in(tip, tall, wide)],
            random: d.unit(),
            flesh: 1.0,
        };
        // Narrow where it leaves its fork
        let half = twig.half;
        let radius = |t: f32| half * lerp(1.0, thin, t) * lerp(0.75, 1.0, smoothstep(0.0, 0.25, t));
        tube(&mut m, &path, radius, skin);
        if ends {
            continue;
        }
        let dir = normalize(sub(tip, path[NODES - 2]));
        let axis = turned(across(dir)[0], dir, d.between(0.0, PI));
        let n = if d.unit() < 0.15 { 3 } else { 2 };
        for k in 0..n {
            let open = 0.95 * (k as f32 / (n - 1) as f32 - 0.5) + d.between(-0.15, 0.15);
            let way = turned(dir, axis, open);
            todo.push(Twig {
                at: tip,
                dir: normalize(add(way, [0.0, 0.12, 0.0])),
                half: (0.88 * half).max(HALF_M[1]),
                id: twig.id.wrapping_mul(4).wrapping_add(k as u32),
                left: (twig.left - long) * d.between(0.72, 1.0),
            });
        }
    }
    m
}

/// *Ulva lactuca*: a few thin sheets from one small foot, ruffled the more the nearer to their edge.
pub fn lettuce(seed: u32, tall: f32, wide: f32) -> ProcMesh {
    const ROWS: usize = 22;
    const COLS: usize = 57;
    let dice = Dice::new(seed);
    let mut m = ProcMesh::default();
    let sheets = 4 + (wide / 0.035) as u32;
    for k in 0..sheets {
        let mut d = dice.part(k);
        let a = k as f32 * GOLDEN_ANGLE + d.between(-0.3, 0.3);
        let long = tall * if k == 0 { 1.05 } else { d.between(0.6, 1.0) };
        let half = 0.5 * wide * d.between(0.55, 0.85);
        let lean = lerp(0.15, 1.05, (k as f32 / sheets as f32).sqrt()) * wide / tall * 0.6;
        let out = [a.cos(), 0.0, a.sin()];
        let side = [-a.sin(), 0.0, a.cos()];
        let skew = d.between(-0.35, 0.35);
        let phase: [f32; 4] = std::array::from_fn(|_| d.between(0.0, TAU));
        let random = d.unit();
        let mut pos = Vec::with_capacity(ROWS * COLS);
        let mut edge = Vec::with_capacity(ROWS * COLS);
        for r in 0..ROWS {
            let s = r as f32 / (ROWS - 1) as f32;
            for c in 0..COLS {
                let x = 2.0 * c as f32 / (COLS - 1) as f32 - 1.0;
                // Fan: rows run round the foot
                let open = 1.05 * x + skew;
                let ragged = 1.0
                    + 0.17 * (3.5 * x + phase[0]).sin()
                    + 0.05 * (8.0 * x + phase[1]).sin()
                    + 0.02 * (17.0 * x + phase[2]).sin();
                let reach = s * ragged * (1.0 - 0.25 * x * x);
                let e = (reach / ragged).max(0.0) * 0.5 + 0.5 * s.max(x.abs() * s);
                let ruffle = e.powi(2)
                    * (0.105 * (6.0 * x + 2.5 * s + phase[2]).sin()
                        + 0.060 * (13.0 * x - 4.0 * s + phase[3]).sin()
                        + 0.030 * s * s * (27.0 * x + 5.0 * s + phase[1]).sin());
                let up = long * reach * (0.8 * open).cos().max(0.12)
                    + 0.02 * long * e * (11.0 * x + phase[0]).sin();
                let wideways = half * 1.15 * reach * open.sin();
                let forward =
                    long * (lean * s * s * 0.7 + 0.25 * (open.cos() - 1.0) * s) + wide * ruffle;
                pos.push(add(
                    add(scale3(side, wideways), [0.0, up, 0.0]),
                    scale3(out, forward + 0.002),
                ));
                edge.push(e.min(1.0));
            }
        }
        let normals = grid_normals(&pos, ROWS, COLS, false, 1.0);
        let base = m.vertex_count() as u32;
        for (i, (p, n)) in pos.iter().zip(&normals).enumerate() {
            let s = (i / COLS) as f32 / (ROWS - 1) as f32;
            let x = (i % COLS) as f32 / (COLS - 1) as f32;
            let light = lerp(0.45, 1.0, smoothstep(0.0, 0.8, s));
            m.push_vertex(
                *p,
                *n,
                [x, s],
                [edge[i], random],
                [light, 1.0 - s, 100.0 * long * s, 1.0],
            );
        }
        grid_indices(&mut m, base, ROWS, COLS, false);
    }
    m
}

/// *Valonia ventricosa*: a bubble that is one cell, with a few small ones at its foot when it is grown.
pub fn bubble(seed: u32, wide: f32) -> ProcMesh {
    let mut d = Dice::new(seed);
    let ball = icosphere(3);
    let mut m = ProcMesh::default();
    let daughters = ((wide - 0.010) / 0.004).clamp(0.0, 4.0) as usize;
    for k in 0..=daughters {
        let size = if k == 0 { 1.0 } else { d.between(0.18, 0.38) };
        let r = 0.5 * wide * size;
        let a = k as f32 * GOLDEN_ANGLE + d.unit();
        let away = if k == 0 { 0.0 } else { 0.42 * wide + 0.6 * r };
        let foot = [away * a.cos(), -0.10 * r, away * a.sin()];
        let [oval, lop] = [d.between(0.94, 1.12), d.between(-0.08, 0.08)];
        let random = d.unit();
        let base = m.vertex_count() as u32;
        for p in &ball.positions {
            // Narrower where it holds on
            let low = smoothstep(0.1, -1.0, p[1]);
            let w = 1.0 - 0.22 * low;
            let q = [p[0] * w + lop * p[1], p[1] * oval + oval, p[2] * w];
            m.push_vertex(
                add(foot, scale3(q, r)),
                normalize([p[0], p[1] / oval, p[2]]),
                [0.5, 0.0],
                [low, random],
                [lerp(1.0, 0.45, low), low, 0.0, 1.0],
            );
        }
        m.indices.extend(ball.indices.iter().map(|i| i + base));
    }
    m
}

/// The runner of a *Caulerpa* from one tuft to the next: it bows over the ground, which `rock` is the distance
/// to, and holds on by tufts of fine rhizoids.
pub fn runner(m: &mut ProcMesh, from: V3, to: V3, rock: &dyn Fn(V3) -> f32, seed: u32) {
    const NODES: usize = 11;
    const HALF_M: f32 = 0.00085;
    let mut d = Dice::new(seed);
    let way = sub(to, from);
    let bend = scale3(
        across(normalize(way))[1],
        d.between(-0.12, 0.12) * length(way),
    );
    let up = |p: V3| {
        // Out of the rock, or down to it
        let n = normalize(crate::proc_mesh::uphill(rock, p));
        add(p, scale3(n, (0.0012 - rock(p)).clamp(-0.004, 0.02)))
    };
    let path: Vec<V3> = (0..NODES)
        .map(|k| {
            let t = k as f32 / (NODES - 1) as f32;
            let p = add(lerp3(from, to, t), scale3(bend, (PI * t).sin()));
            if k == 0 || k == NODES - 1 {
                p
            } else {
                up(up(p))
            }
        })
        .collect();
    let skin = Skin {
        sides: 6,
        limp: [0.0, 0.0],
        age: [0.7, 0.5],
        light: [0.8, 0.8],
        random: d.unit(),
        flesh: 1.0,
    };
    tube(m, &path, |_| HALF_M, skin);
    for k in [3, 7] {
        let n = normalize(crate::proc_mesh::uphill(rock, path[k]));
        for j in 0..4 {
            let a = j as f32 * GOLDEN_ANGLE;
            let [e1, e2] = across(n);
            let aside = add(scale3(e1, a.cos()), scale3(e2, a.sin()));
            let end = add(path[k], add(scale3(n, -0.004), scale3(aside, 0.0025)));
            let root = Skin {
                sides: 3,
                flesh: 0.0,
                ..skin
            };
            tube(
                m,
                &[path[k], lerp3(path[k], end, 0.5), end],
                |_| 0.00025,
                root,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_are_sound_fit_their_size_and_grow_by_adding() {
        type Build = fn(u32, f32, f32) -> ProcMesh;
        let all: [(&str, Build, [f32; 2]); 7] = [
            ("halimeda", halimeda, [0.09, 0.10]),
            ("grapes", grapes, [0.055, 0.045]),
            ("blades", blades, [0.11, 0.05]),
            ("tangle", |s, _, w| tangle(s, w), [0.185, 0.185]),
            ("red bush", red_bush, [0.15, 0.15]),
            ("lettuce", lettuce, [0.15, 0.16]),
            ("bubble", |s, _, w| bubble(s, w), [0.025, 0.025]),
        ];
        for (name, build, [tall, wide]) in all {
            for seed in 0..3 {
                let big = build(seed, tall, wide);
                big.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
                let (lo, hi) = big.bounds();
                println!(
                    "{name} {seed}: {} vertices, {lo:?} {hi:?}",
                    big.vertex_count()
                );
                assert!(
                    (0.6..1.4).contains(&(hi[1] / tall)),
                    "{name} is {} high",
                    hi[1]
                );
                let across = (hi[0] - lo[0]).max(hi[2] - lo[2]);
                assert!(
                    (0.5..1.6).contains(&(across / wide)),
                    "{name}: {across} wide"
                );
                // One heap of threads is large, but a tank holds few of them
                let most = if name == "tangle" { 350_000 } else { 100_000 };
                assert!(big.vertex_count() < most);
                let small = build(seed, 0.4 * tall, 0.4 * wide);
                assert!(small.vertex_count() <= big.vertex_count());
            }
        }
    }
}
