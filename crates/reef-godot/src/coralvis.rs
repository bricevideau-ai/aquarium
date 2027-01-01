//! Stony corals for the viewer: the skin of each colony, and its polyps.

use godot::classes::ArrayMesh;
use godot::prelude::*;
use reef_core::coral::{self, Branch, Colony, Form, StonySpecies, BASE_THICK_M};
use reef_core::ReefWorld;
use reef_core::{coral_dome, coral_tubes};
use reef_procgen::brain::brain_mesh;
use reef_procgen::calice::{self, Calice};
use reef_procgen::flowerpot::flowerpot_polyp_mesh;
use reef_procgen::large_polyp::{self, large_polyp_mesh};
use reef_procgen::proc_mesh::{ProcMesh, GOLDEN_SHARE};
use reef_procgen::stony::{
    self, colony_mesh, leader_mesh, polyp_mesh, ColonyShape, Look, Polyp, Stem,
};
use reef_procgen::visual_rock::{visual_rock_sdf, VisualRockOptions};
use std::collections::{BTreeMap, HashMap};

use crate::growth::{say, say_mesh, Say};
use crate::paint::mixed;

const M_PER_MM: f32 = 1e-3;
/// Polyps are drawn in blocks of this size (m), so that only the near ones need be drawn in full.
const BLOCK_M: f32 = 0.03;

fn look(species: StonySpecies) -> &'static Look {
    match species {
        StonySpecies::Stylophora => &stony::STYLOPHORA,
        StonySpecies::Seriatopora => &stony::SERIATOPORA,
        StonySpecies::Montipora => &stony::MONTIPORA,
        StonySpecies::Staghorn => &stony::STAGHORN,
        StonySpecies::Tenuis => &stony::TENUIS,
        StonySpecies::Table => &stony::TABLE,
        StonySpecies::Humilis => &stony::HUMILIS,
        StonySpecies::Caulastrea
        | StonySpecies::Torch
        | StonySpecies::Hammer
        | StonySpecies::Frogspawn
        | StonySpecies::WallHammer
        | StonySpecies::Lobophyllia => &stony::TUBES,
        StonySpecies::Goniopora => &stony::GONIOPORA,
        StonySpecies::Favites => &stony::FAVITES,
    }
}

/// The large polyp of a species that grows in tubes, from coarse to fine; empty for the others.
pub fn large_polyps(species: i64) -> VarArray {
    let shape = match StonySpecies::ALL.get(species as usize) {
        Some(StonySpecies::Caulastrea) => &large_polyp::CAULASTREA,
        Some(StonySpecies::Torch) => &large_polyp::TORCH,
        Some(StonySpecies::Hammer) => &large_polyp::HAMMER,
        Some(StonySpecies::Frogspawn) => &large_polyp::FROGSPAWN,
        Some(StonySpecies::WallHammer) => &large_polyp::WALL_HAMMER,
        Some(StonySpecies::Lobophyllia) => &large_polyp::LOBOPHYLLIA,
        _ => return VarArray::new(),
    };
    let build = |detail| {
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_proc_surface(&mut mesh, &large_polyp_mesh(shape, detail));
        mesh.to_variant()
    };
    (0..reef_procgen::large_polyp::DETAILS).map(build).collect()
}

/// Changes when this colony has another shape.
fn shape_key(c: &Colony) -> i64 {
    /// Steps for each factor e in mass (about 0.1 mm on every tip), and for the whole of flesh.
    const GROWN: f32 = 60.0;
    const SHARE: f32 = 50.0;
    let grown = (c.skeleton_g().max(1e-3).ln() * GROWN).round() as i64;
    let bare = (c.bare_share() * SHARE).round() as i64;
    let at = c.anchor.map(|v| v.to_bits() as i64);
    [c.seed as i64, c.species as i64, grown, bare, c.alive as i64]
        .into_iter()
        .chain(at)
        .fold(0, mixed)
}

/// The look of this colony: with its thickness, and less fine if it is large.
fn look_of(c: &Colony) -> Look {
    let look = look(c.species).coarser(c.stout());
    if c.traits().form == Form::Branching {
        look.for_area(c.area_m2())
    } else {
        look
    }
}

fn shape(c: &Colony) -> ColonyShape {
    /// The foot is drawn a little thicker, over the bumps of the drawn rock (m).
    const OVER_ROCK_M: f32 = 0.0006;
    let corner = |(b, n): (u32, u32)| {
        let n = &c.branches[b as usize].nodes[n as usize];
        (n.pos, n.radius)
    };
    let tubes = c.traits().form == Form::Tubes;
    let polyp = if tubes {
        coral_tubes::with_polyp(c)
    } else {
        vec![]
    };
    let cups = match tubes {
        true if c.alive => coral_tubes::rims(c),
        true => calice::dead_rims(&coral_tubes::rims(c), c.anchor),
        false => vec![],
    };
    ColonyShape {
        look: look_of(c),
        cups,
        covered: c.alive,
        sheet: c.sheet.tris.iter().map(|t| t.map(corner)).collect(),
        seed: c.seed,
        stems: c
            .branches
            .iter()
            .enumerate()
            .map(|(i, b)| Stem {
                nodes: b.nodes.iter().map(|n| (n.pos, n.radius)).collect(),
                // The end of a tube is clean where flesh covered it, whether it still grows or not
                growing: polyp.get(i).copied().unwrap_or(b.growing),
                flesh: match c.traits().form {
                    Form::Branching => b.nodes.iter().map(|n| n.flesh).collect(),
                    _ => vec![],
                },
            })
            .collect(),
        anchor: c.anchor,
        base: [c.base_m, BASE_THICK_M + OVER_ROCK_M],
    }
}

/// Places of polyps with four numbers each, as a `MultiMesh` stores them.
pub(crate) fn places(list: impl Iterator<Item = (Basis, Vector3, [f32; 4])>) -> Vec<f32> {
    list.flat_map(|(basis, at, own)| {
        let row = |k: usize| {
            let r = basis.rows[k];
            [r.x, r.y, r.z, at.to_array()[k]]
        };
        [row(0), row(1), row(2), own]
    })
    .flatten()
    .collect()
}

fn v(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

/// Small polyps with calices this wide (m), and (random, tip, light left, how bare) of each.
fn polyps(list: &[&Polyp], calice: f32) -> Vec<f32> {
    places(list.iter().map(|p| {
        /// Young polyps near the tips are smaller by up to this, and polyps differ in size: least, and how much
        /// more at most.
        const YOUNG: f32 = 0.25;
        const VARIES: [f32; 2] = [0.90, 0.2];
        // The hood stands on the side of the tip
        let young = if p.leads { 0.0 } else { YOUNG * p.tip };
        let r = calice * (VARIES[0] + VARIES[1] * p.random) * (1.0 - young);
        let (up, hood) = (v(p.normal), v(p.up));
        let basis = Basis::from_cols(hood.cross(up) * r, up * r, -hood * r);
        (basis, v(p.pos), [p.random, p.tip, p.light, 1.0 - p.flesh])
    }))
}

/// Polyps in blocks of 3 cm, so that only the near ones need be drawn in full; those that lead a branch apart.
fn blocks(list: &[Polyp]) -> BTreeMap<([i32; 3], bool), Vec<&Polyp>> {
    let mut blocks: BTreeMap<_, Vec<&Polyp>> = BTreeMap::new();
    for p in list {
        let at = p.pos.map(|v| (v / BLOCK_M).floor() as i32);
        blocks.entry((at, p.leads)).or_default().push(p);
    }
    blocks
}

/// Tell the `blocks` of a coral: whether each holds the leading polyps of branches, and its [`places`].
fn say_blocks(says: &mut Vec<Say>, blocks: Vec<(bool, Vec<f32>)>) {
    says.push(say(move |d| {
        let each = blocks.iter().map(|(leads, places)| {
            varray![*leads, &PackedFloat32Array::from(places.as_slice())].to_variant()
        });
        d.set("blocks", &each.collect::<VarArray>());
    }));
}

/// The flowers of a dome: millimetres to metres, with (random, length of the stalk, light left, random). `long` is
/// how far the longest stand off, relative to those of a grown one.
fn flowers(list: &[Polyp], long: f32) -> Vec<(bool, Vec<f32>)> {
    /// Makes a second random number of the first.
    const ANOTHER: f32 = 61.7;
    let flower = |p: &&Polyp| {
        let (up, side) = (v(p.normal) * M_PER_MM, v(p.up) * M_PER_MM);
        let basis = Basis::from_cols(side.cross(up) * 1e3, up, -side);
        let own = (p.random * ANOTHER).fract();
        (basis, v(p.pos), [p.random, long, p.light, own])
    };
    blocks(list)
        .into_iter()
        .map(|((_, leads), list)| (leads, places(list.iter().map(flower))))
        .collect()
}

/// Skin of a dome as `goniopora.gdshader` takes it: part 4, and the light between its lumps.
fn dome_skin(mut skin: ProcMesh) -> ProcMesh {
    const DOME_SKIN: f32 = 4.0;
    skin.uvs.iter_mut().for_each(|uv| uv[0] = DOME_SKIN);
    skin
}

/// How far a dome with these rays reaches each way, smoothed over.
fn dome_reach(rays: &[Branch]) -> impl Fn([f32; 3]) -> f32 + '_ {
    /// Rays count less by a factor e for each such step away (1 less the cosine of the angle).
    const SMOOTH: f32 = 0.03;
    // The rays between which a way passes, smoothed over
    move |way: [f32; 3]| {
        let (sum, all) = rays.iter().fold((0.0, 0.0), |(sum, all), b| {
            let along: f32 = (0..3).map(|k| way[k] * b.dir[k]).sum();
            let w = ((along - 1.0) / SMOOTH).exp() + 1e-12;
            (sum + w * coral_dome::ray_m(b), all + w)
        });
        sum / all
    }
}

/// Flesh of a brain coral on a dome with these rays, close by and from afar.
fn brain(rays: &[Branch], seats: &[Polyp], gap: f32) -> [ProcMesh; 2] {
    let (centre, reach) = (rays[0].nodes[0].pos, dome_reach(rays));
    [1, 0].map(|detail| brain_mesh(centre, &reach, seats, gap, detail))
}

/// A dome coral of radius `r_m` on a flat floor at the origin, for a look at it without a tank, as [`told`] tells it.
pub fn dome_sample(species: i64, r_m: f32, seed: u32) -> VarDictionary {
    let Some(&species) = StonySpecies::ALL.get(species as usize) else {
        return VarDictionary::new();
    };
    /// Radius of its foot (m), and length of its polyps against those of a grown one: at first, and more for each
    /// metre of its radius, full at 4 cm.
    const FOOT_M: f32 = 0.008;
    const STALK: [f32; 2] = [0.25, 18.75];
    let rays = coral_dome::rays([0.0; 3], [0.0, 1.0, 0.0], r_m, seed);
    let stem = |b: &Branch| Stem {
        nodes: b.nodes.iter().map(|n| (n.pos, n.radius)).collect(),
        growing: false,
        flesh: vec![],
    };
    let look = look(species);
    let shape = ColonyShape {
        look: *look,
        cups: vec![],
        covered: false,
        sheet: vec![],
        seed,
        stems: rays.iter().map(stem).collect(),
        anchor: [0.0; 3],
        base: [FOOT_M, BASE_THICK_M],
    };
    let (skin, polyps) = colony_mesh(&shape, &|p| p[1]);
    let mut says = vec![];
    say_mesh(&mut says, "mesh", &dome_skin(skin));
    if species == StonySpecies::Favites {
        for flesh in brain(&rays, &polyps, look.polyp_gap) {
            say_mesh(&mut says, "flesh", &flesh);
        }
    } else {
        let long = (STALK[0] + STALK[1] * r_m).min(1.0);
        say_blocks(&mut says, flowers(&polyps, long));
    }
    says.push(say(move |d| d.set("species", species as i64)));
    crate::growth::told(says)
}

/// How far the flesh of an open polyp reaches, in radii of its tube.
fn flesh_reach(c: &Colony) -> f32 {
    match c.species {
        StonySpecies::Caulastrea => 1.75,
        StonySpecies::Lobophyllia => 1.55,
        _ => 1.25,
    }
}

/// The line between the mouths of a polyp, its radius, and how far its flesh reaches (m).
struct Pressed {
    /// Shape of its coral, see [`shape_key`].
    key: i64,
    ends: [Vector3; 2],
    r: f32,
    reach: f32,
}

/// Points of two lines that are nearest to each other.
fn nearest(a: [Vector3; 2], b: [Vector3; 2]) -> (Vector3, Vector3) {
    let on = |p: Vector3, l: [Vector3; 2]| {
        let d = l[1] - l[0];
        let t = (p - l[0]).dot(d) / d.length_squared().max(1e-12);
        l[0] + d * t.clamp(0.0, 1.0)
    };
    /// From one line to the other and back, until it hardly moves.
    const ROUNDS: usize = 8;
    let mut p = 0.5 * (a[0] + a[1]);
    let mut q = on(p, b);
    for _ in 0..ROUNDS {
        p = on(q, a);
        q = on(p, b);
    }
    (p, q)
}

/// Most planes that a polyp has, as many as the shaders take.
const WALLS: usize = 8;
pub(crate) type Walls = [Vector4; WALLS];
/// Two polyps this near are one and the same (m).
pub(crate) const SAME_M: f32 = 1e-5;

/// The nearest planes, filled up with ones that cut nothing off.
pub(crate) fn first_walls(mut near: Vec<(f32, Vector4)>) -> Walls {
    const NOTHING: Vector4 = Vector4::new(0.0, 0.0, 0.0, 1.0);
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.resize(near.len().max(WALLS), (0.0, NOTHING));
    std::array::from_fn(|k| near[k].1)
}

/// Planes between a polyp and up to eight that its flesh would run into: (normal, distance from the
/// origin), out of the polyp. Both of a pair get the same plane, so that they press flat against each
/// other. `key` takes in the shapes of the corals that these are of.
fn walls(h: &coral_tubes::Head, reach: f32, all: &[Pressed], key: &mut i64) -> Walls {
    let at = |s: f32| Vector3::from_array(std::array::from_fn(|k| h.at[k] + s * h.half[k]));
    let ends = [at(-1.0), at(1.0)];
    let near: Vec<(f32, Vector4)> = all
        .iter()
        .filter(|o| o.ends != ends)
        .filter_map(|o| {
            let (p, q) = nearest(ends, o.ends);
            let far = (q - p).length();
            if far >= reach * h.r + o.reach || far < SAME_M {
                return None;
            }
            *key = mixed(*key, o.key);
            let n = (q - p) / far;
            let share = far * h.r / (h.r + o.r);
            Some((share, Vector4::new(n.x, n.y, n.z, n.dot(p) + share)))
        })
        .collect();
    first_walls(near)
}

/// Flesh of one polyp on its tube, and the rock around it.
struct Flesh<'a> {
    /// Its two mouths (the same place for a round one), and the way they face.
    ends: [Vector3; 2],
    up: Vector3,
    /// Radius of the tube, and how far the flesh reaches (m).
    r: f32,
    reach: f32,
    /// Distance to the rock (m).
    rock: &'a dyn Fn(Vector3) -> f32,
}

impl Flesh<'_> {
    /// Where the flesh would meet the rock, the nearest first: how far out, the place, and the way there.
    fn meets(&self) -> Vec<(f32, Vector3, Vector3)> {
        /// Looks around a polyp so many ways, at these heights and as far out at each (radii; share of the reach).
        const WAYS: usize = 16;
        const LOOKS: [[f32; 2]; 4] = [[0.6, 0.85], [0.25, 1.0], [-0.1, 1.0], [-0.4, 0.9]];
        /// The least step on the way out (m).
        const STEP_M: f32 = 0.0005;
        let [a, b] = self.ends;
        let middle = 0.5 * (a + b);
        if (self.rock)(middle) > self.reach + self.r + 0.5 * (b - a).length() {
            return vec![];
        }
        let any = if self.up.x.abs() < 0.8 {
            Vector3::RIGHT
        } else {
            Vector3::BACK
        };
        let side = self.up.cross(any).normalized();
        let across = self.up.cross(side);
        let mut hits = vec![];
        for from in [a, middle, b] {
            for way in 0..WAYS {
                let turn = way as f32 / WAYS as f32 * std::f32::consts::TAU;
                let out = side * turn.cos() + across * turn.sin();
                for [high, share] in LOOKS {
                    let start = from + self.up * (high * self.r);
                    let mut far = 0.5 * self.r;
                    while far < share * self.reach {
                        let p = start + out * far;
                        let d = (self.rock)(p);
                        if d <= 0.0 {
                            hits.push((far, p, out));
                            break;
                        }
                        far += d.max(STEP_M);
                    }
                }
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        hits
    }

    /// The way into the rock at `p`, which was met on the way `out`.
    fn inwards(&self, p: Vector3, out: Vector3) -> Vector3 {
        /// Step for the slope of the distance (m).
        const SLOPE_M: f32 = 0.001;
        /// Turned further than this from the way out, a face is taken to stand across it.
        const FACING: f32 = 0.3;
        let slope = |e: Vector3| (self.rock)(p - e * SLOPE_M) - (self.rock)(p + e * SLOPE_M);
        let into = Vector3::new(
            slope(Vector3::RIGHT),
            slope(Vector3::UP),
            slope(Vector3::BACK),
        );
        match into.try_normalized() {
            Some(n) if n.dot(out) >= FACING => n,
            _ => out,
        }
    }

    /// It gives way to rock that it would grow into, across the way it faces: moves it and says by how much.
    fn lean_away(&mut self) -> Vector3 {
        /// At most so far (radii of the tube), which its flesh still covers; and so many small moves.
        const MOST: f32 = 0.45;
        const MOVES: usize = 6;
        const SHARE: f32 = 0.5;
        let mut moved = Vector3::ZERO;
        for _ in 0..MOVES {
            let Some(&(far, p, out)) = self.meets().first() else {
                break;
            };
            let n = self.inwards(p, out);
            let flat = (n - self.up * n.dot(self.up))
                .try_normalized()
                .unwrap_or(out);
            let next = moved - flat * (SHARE * (self.reach - far));
            let next = next * (MOST * self.r / next.length().max(1e-9)).min(1.0);
            self.ends = self.ends.map(|e| e + next - moved);
            moved = next;
        }
        moved
    }

    /// Press it flat against the rock that it still meets: planes at the faces of the rock, in the places among
    /// `walls` that are still free. It keeps the width of its tube.
    fn press(&self, walls: &mut Walls) {
        let past = |w: &Vector4, p: Vector3| Vector3::new(w.x, w.y, w.z).dot(p) > w.w;
        let mut hits = self.meets();
        for wall in walls.iter_mut() {
            if Vector3::new(wall.x, wall.y, wall.z) == Vector3::ZERO {
                let Some(&(_, p, out)) = hits.first() else {
                    return;
                };
                let n = self.inwards(p, out);
                let tube = n.dot(self.ends[0]).max(n.dot(self.ends[1])) + self.r;
                *wall = Vector4::new(n.x, n.y, n.z, n.dot(p).max(tube));
                hits.remove(0);
            }
            hits.retain(|h| !past(wall, h.1));
        }
    }
}

/// A polyp of a coral on tubes: `at` (millimetres to metres, mouth towards +Y, drawn out along X) and
/// `seat` (random, half the way between two mouths and radius in mm, light left), `foot` (the tube at
/// the end of the skirt: how far off the axis along X and Z, radius, and half the way between the two of
/// a dividing polyp; mm) and `walls`.
struct Large {
    at: Transform3D,
    seat: Vector4,
    foot: Vector4,
    walls: Walls,
}

/// Those of a coral. `key` as in [`walls`].
fn heads_of(c: &Colony, all: &[Pressed], key: &mut i64) -> Vec<Large> {
    let heads = coral_tubes::heads(c);
    let reach = flesh_reach(c);
    let head = |(i, h): (usize, &coral_tubes::Head)| {
        let random = ((c.seed % 1000) as f32 * 0.137 + i as f32 * GOLDEN_SHARE).fract();
        let up = v(h.dir);
        let half = v(h.half);
        // A round polyp has no long way: any
        let any = Vector3::new((random * 7.0).cos(), 0.1, (random * 7.0).sin());
        let long = if half.length() > SAME_M { half } else { any };
        let long = (long - up * long.dot(up)).normalized();
        let basis = Basis::from_cols(long * M_PER_MM, up * M_PER_MM, long.cross(up) * M_PER_MM);
        // The tube at the end of the skirt, off the axis of the polyp
        let skirt = c.traits().calice.map_or(0.0, |t| t.skirt_r);
        let off = v(h.foot) - (v(h.at) - up * skirt * h.r);
        let foot = Vector4::new(
            off.dot(long),
            off.dot(long.cross(up)),
            h.foot_r,
            h.foot_half,
        );
        Large {
            at: Transform3D::new(basis, v(h.at)),
            seat: Vector4::new(random, half.length() * 1e3, h.r * 1e3, h.open),
            foot: foot * 1e3,
            walls: walls(h, reach, all, key),
        }
    };
    heads.iter().enumerate().map(head).collect()
}

fn say_heads(says: &mut Vec<Say>, heads: Vec<Large>) {
    says.push(say(move |d| {
        let each = heads.iter().map(|h| {
            let mut d = VarDictionary::new();
            d.set("at", h.at);
            d.set("seat", h.seat);
            d.set("foot", h.foot);
            d.set(
                "walls",
                &VarArray::from_iter(h.walls.map(|w| w.to_variant())),
            );
            d.to_variant()
        });
        d.set("heads", &each.collect::<VarArray>());
    }));
}

/// How far each head of the corals on tubes is out for the urchins around it, by the seed of the coral.
pub fn calm(world: &ReefWorld) -> VarDictionary {
    let mut all = VarDictionary::new();
    for c in &world.corals.colonies {
        if c.alive && c.traits().form == Form::Tubes {
            let heads = coral_tubes::heads(c).into_iter();
            let calm: PackedFloat32Array = heads.map(|h| world.polyp_calm(h.crown(c))).collect();
            all.set(c.seed as i64, &calm);
        }
    }
    all
}

/// Work out the colonies whose shape is not `known` yet, by seed, and hand each with its key to `grown` until that says
/// to stop.
pub(crate) fn colonies(
    world: &ReefWorld,
    known: &HashMap<u32, i64>,
    mut grown: impl FnMut(u32, i64, Vec<Say>) -> bool,
) {
    let on_tubes = |c: &Colony| c.alive && c.traits().form == Form::Tubes;
    let tubes = world.corals.colonies.iter().filter(|c| on_tubes(c));
    let pressed: Vec<Pressed> = tubes
        .flat_map(|c| {
            let (key, reach) = (shape_key(c), flesh_reach(c));
            coral_tubes::heads(c).into_iter().map(move |h| {
                let end = |s: f32| v(std::array::from_fn(|k| h.at[k] + s * h.half[k]));
                Pressed {
                    key,
                    ends: [end(-1.0), end(1.0)],
                    r: h.r,
                    reach: reach * h.r,
                }
            })
        })
        .collect();
    let field = &world.baked.field;
    let look = VisualRockOptions::default();
    let rock = |p: Vector3| visual_rock_sdf(field, p.to_array(), &look);
    for c in &world.corals.colonies {
        let mut key = shape_key(c);
        let mut heads = on_tubes(c).then(|| heads_of(c, &pressed, &mut key));
        if known.get(&c.seed) == Some(&key) {
            continue;
        }
        for h in heads.iter_mut().flatten() {
            let (r, half) = (h.seat.z * M_PER_MM, h.at.basis.col_a() * h.seat.y);
            let mut flesh = Flesh {
                ends: [h.at.origin - half, h.at.origin + half],
                up: h.at.basis.col_b().normalized(),
                r,
                reach: flesh_reach(c) * r,
                rock: &rock,
            };
            let moved = flesh.lean_away();
            h.at.origin += moved;
            // Its skirt still ends on the tube
            h.foot.x -= moved.dot(h.at.basis.col_a().normalized()) * 1e3;
            h.foot.y -= moved.dot(h.at.basis.col_c().normalized()) * 1e3;
            flesh.press(&mut h.walls);
        }
        let mut says = drawn(c, &|p| field.eval_rock_sdf(p));
        if let Some(heads) = heads {
            say_heads(&mut says, heads);
        }
        let expansion = c.expansion(&world.flow);
        says.push(say(move |d| d.set("expansion", expansion)));
        if !grown(c.seed, key, says) {
            return;
        }
    }
}

/// How well every colony does: its seed, symbionts (1 = healthy), and how far large polyps are out by day (0 to 1).
pub(crate) fn health(world: &ReefWorld) -> Vec<(u32, f32, f32)> {
    let all = world.corals.colonies.iter();
    all.map(|c| (c.seed, c.symbionts, c.expansion(&world.flow)))
        .collect()
}

/// A polyp of a species from coarse to fine, and the leading one of a branch of *Acropora* or nothing.
pub fn polyp_details(species: i64) -> VarArray {
    let Some(&species) = StonySpecies::ALL.get(species as usize) else {
        return VarArray::new();
    };
    let meshes = |list: Vec<ProcMesh>| -> Variant {
        let each = list.iter().map(|shape| {
            let mut mesh = ArrayMesh::new_gd();
            crate::procvis::add_proc_surface(&mut mesh, shape);
            mesh.to_variant()
        });
        each.collect::<VarArray>().to_variant()
    };
    if species == StonySpecies::Goniopora {
        return varray![&meshes((0..3).map(flowerpot_polyp_mesh).collect())];
    }
    let look = look(species);
    let leader = look.tube.iter().flat_map(|_| 0..4);
    let leader = leader.map(|detail| leader_mesh(look, detail).expect("it has a tube"));
    varray![
        &meshes((0..4).map(|detail| polyp_mesh(look, detail)).collect()),
        &meshes(leader.collect())
    ]
}

/// Calices of a dead coral with large polyps or on a dome. Those of small polyps are drawn one by one ([`polyps`]).
fn calices(c: &Colony, rims: &[calice::Rim], seats: &[Polyp], gap: f32) -> Option<ProcMesh> {
    let tubes = |look: &Calice| Some(calice::in_tubes(look, rims));
    let dome = |look: &Calice| {
        let (centre, reach) = (c.branches[0].nodes[0].pos, dome_reach(&c.branches));
        Some(calice::on_dome(look, centre, &reach, seats, gap))
    };
    match c.species {
        StonySpecies::Goniopora => dome(&calice::GONIOPORA),
        StonySpecies::Favites => dome(&calice::FAVITES),
        StonySpecies::Caulastrea => tubes(&calice::CAULASTREA),
        StonySpecies::Lobophyllia => tubes(&calice::LOBOPHYLLIA),
        StonySpecies::Torch
        | StonySpecies::Hammer
        | StonySpecies::Frogspawn
        | StonySpecies::WallHammer => tubes(&calice::EUPHYLLIA),
        _ => None,
    }
}

/// All of a colony but large polyps: `species` (see `StonySpecies`), `mesh` and for a brain coral `flesh` ([`brain`]),
/// for others `blocks` of polyps ([`say_blocks`]), `anchor`, `form` (colour, 0..4), `symbionts` (1 = healthy) and `alive`.
fn drawn(c: &Colony, rock: &(dyn Fn([f32; 3]) -> f32 + Sync)) -> Vec<Say> {
    let mut shape = shape(c);
    if !c.alive && c.traits().form == Form::Massive {
        // Lumps would come through the cups
        shape.look.lumps = 0.0;
    }
    let (mut skin, heads) = colony_mesh(&shape, rock);
    let dome = c.alive && c.traits().form == Form::Massive;
    let mut says = vec![];
    let fine = look_of(c);
    if dome {
        skin = dome_skin(skin);
    } else if let Some(cups) = (!c.alive)
        .then(|| calices(c, &shape.cups, &heads, fine.polyp_gap))
        .flatten()
    {
        if c.traits().form == Form::Massive {
            // Under the calices all over
            let (centre, reach) = (v(c.branches[0].nodes[0].pos), dome_reach(&c.branches));
            for p in &mut skin.positions {
                let off = v(*p) - centre;
                let most = reach(off.normalized().to_array());
                *p = (centre + off.limit_length(Some(most))).to_array();
            }
        }
        skin.append(&cups);
    }
    say_mesh(&mut says, "mesh", &skin);
    // Of a dead one the bare skeleton is left, with its calices
    if dome && c.species == StonySpecies::Favites {
        for flesh in brain(&c.branches, &heads, fine.polyp_gap) {
            say_mesh(&mut says, "flesh", &flesh);
        }
    } else if dome {
        let long = coral_dome::polyp_m(c) / c.traits().polyp_m;
        say_blocks(&mut says, flowers(&heads, long));
    } else if !matches!(c.traits().form, Form::Tubes | Form::Massive) {
        let block = |((_, leads), heads): (_, Vec<&Polyp>)| {
            let calice = match fine.tube {
                Some(tube) if leads => tube.leader,
                _ => fine.calice,
            };
            (leads, polyps(&heads, calice))
        };
        say_blocks(&mut says, blocks(&heads).into_iter().map(block).collect());
    }
    let (anchor, species, form) = (v(c.anchor), c.species as i64, c.form as i64);
    let (symbionts, alive) = (c.symbionts, c.alive);
    says.push(say(move |d| {
        d.set("anchor", anchor);
        d.set("species", species);
        d.set("form", form);
        d.set("symbionts", symbionts);
        d.set("alive", alive);
    }));
    says
}

/// A colony about `size_m` high, or a table 1.7 times as wide, on a flat rock, without a tank. Flesh has left
/// the lower part of its branches, a share `bare`; 1: it is dead.
pub fn sample(species: i64, size_m: f32, seed: i64, bare: f32) -> VarDictionary {
    let Some(species) = StonySpecies::ALL.get(species as usize) else {
        return VarDictionary::new();
    };
    let mut c = coral::sample(*species, size_m, seed as u64);
    let foot = c.anchor[1];
    c.alive = bare < 1.0;
    for n in c.branches.iter_mut().flat_map(|b| &mut b.nodes) {
        if bare > 0.0 && n.pos[1] - foot < bare * size_m {
            n.flesh = 0.0;
        }
    }
    crate::growth::told(drawn(&c, &|p| p[1] - foot))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flesh(rock: &dyn Fn(Vector3) -> f32) -> Flesh<'_> {
        Flesh {
            ends: [Vector3::ZERO; 2],
            up: Vector3::UP,
            r: 0.01,
            reach: 0.0155,
            rock,
        }
    }

    #[test]
    fn flesh_presses_flat_against_rock() {
        // A rock face 1.2 radii to the right of a polyp, and the ground well below it
        let rock = |p: Vector3| (0.012 - p.x).min(p.y + 0.05);
        let mut walls = first_walls(vec![]);
        flesh(&rock).press(&mut walls);
        let cuts = |x: f32| walls.iter().any(|w| w.x * x > w.w);
        assert!(cuts(0.013) && !cuts(0.011) && !cuts(-0.015));
        // Rock inside its tube leaves it the tube
        let mut walls = first_walls(vec![]);
        flesh(&|p| 0.007 - p.x).press(&mut walls);
        assert!(walls.iter().all(|w| w.w >= 0.01));
    }

    #[test]
    fn flesh_leans_away_from_rock() {
        // Off a face that is near, no further than it must, and not at all between two
        let rock = |p: Vector3| 0.013 - p.x;
        let moved = flesh(&rock).lean_away();
        assert!((-0.0030..-0.0020).contains(&moved.x), "{moved}");
        let moved = flesh(&|p| 0.008 - p.x).lean_away();
        assert!((moved.length() - 0.0045).abs() < 1e-5, "{moved}");
        assert_eq!(flesh(&|p| 0.02 - p.x).lean_away(), Vector3::ZERO);
    }
}
