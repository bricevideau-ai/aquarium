//! Stony corals for the viewer: the skin of each colony, and its polyps.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::coral::{self, Branch, Colony, Form, StonySpecies, BASE_THICK_M};
use reef_core::ReefWorld;
use reef_core::{coral_dome, coral_tubes};
use reef_procgen::brain::brain_mesh;
use reef_procgen::flowerpot::flowerpot_polyp_mesh;
use reef_procgen::large_polyp::{self, large_polyp_mesh};
use reef_procgen::proc_mesh::{ProcMesh, GOLDEN_SHARE};
use reef_procgen::stony::{
    self, colony_mesh, leader_mesh, polyp_mesh, ColonyShape, Look, Polyp, Stem,
};
use std::collections::BTreeMap;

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

/// Changes when the corals should be drawn again.
pub fn revision(world: &ReefWorld) -> i64 {
    /// Steps for each factor e in mass (about 0.1 mm on every tip), and for the whole of flesh and of colour.
    const GROWN: f32 = 60.0;
    const SHARE: f32 = 50.0;
    const COLOUR: f32 = 20.0;
    let mut h = world.corals.colonies.len() as i64;
    for c in &world.corals.colonies {
        let grown = (c.skeleton_g().max(1e-3).ln() * GROWN).round() as i64;
        let bare = (c.bare_share() * SHARE).round() as i64;
        for v in [
            c.seed as i64,
            c.species as i64,
            grown,
            bare,
            c.alive as i64,
            (c.symbionts * COLOUR) as i64,
        ] {
            h = mixed(h, v);
        }
    }
    h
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
    let cups = if tubes { coral_tubes::rims(c) } else { vec![] };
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

fn polyps(list: &[&Polyp], calice: f32, mesh: &Gd<ArrayMesh>) -> Gd<MultiMesh> {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_custom_data(true);
    mm.set_mesh(mesh);
    mm.set_instance_count(list.len() as i32);
    let v = |a: [f32; 3]| Vector3::new(a[0], a[1], a[2]);
    for (i, p) in list.iter().enumerate() {
        /// Young polyps near the tips are smaller by up to this, and polyps differ in size: least, and how much
        /// more at most.
        const YOUNG: f32 = 0.25;
        const VARIES: [f32; 2] = [0.90, 0.2];
        // The hood stands on the side of the tip
        let young = if p.leads { 0.0 } else { YOUNG * p.tip };
        let r = calice * (VARIES[0] + VARIES[1] * p.random) * (1.0 - young);
        let (up, hood) = (v(p.normal), v(p.up));
        let basis = Basis::from_cols(hood.cross(up) * r, up * r, -hood * r);
        mm.set_instance_transform(i as i32, Transform3D::new(basis, v(p.pos)));
        mm.set_instance_custom_data(i as i32, Color::from_rgba(p.random, p.tip, p.light, 0.0));
    }
    mm
}

/// The flowers of a dome in blocks of 3 cm, each from coarse to fine: millimetres to metres, with (random,
/// length of the stalk, light left, random). `long` is how far the longest stand off, relative to those of a
/// grown one.
fn flowers(list: &[Polyp], long: f32) -> VarArray {
    /// Makes a second random number of the first.
    const ANOTHER: f32 = 61.7;
    let v = |a: [f32; 3]| Vector3::new(a[0], a[1], a[2]);
    let mut blocks: BTreeMap<[i32; 3], Vec<&Polyp>> = BTreeMap::new();
    for p in list {
        let at = p.pos.map(|v| (v / BLOCK_M).floor() as i32);
        blocks.entry(at).or_default().push(p);
    }
    let meshes = [0, 1, 2].map(|detail| {
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_proc_surface(&mut mesh, &flowerpot_polyp_mesh(detail));
        mesh
    });
    let block = |list: &Vec<&Polyp>| {
        let each = meshes.iter().map(|mesh| {
            let mut mm = MultiMesh::new_gd();
            mm.set_transform_format(TransformFormat::TRANSFORM_3D);
            mm.set_use_custom_data(true);
            mm.set_mesh(mesh);
            mm.set_instance_count(list.len() as i32);
            for (i, p) in list.iter().enumerate() {
                let (up, side) = (v(p.normal) * M_PER_MM, v(p.up) * M_PER_MM);
                let basis = Basis::from_cols(side.cross(up) * 1e3, up, -side);
                mm.set_instance_transform(i as i32, Transform3D::new(basis, v(p.pos)));
                let own = (p.random * ANOTHER).fract();
                let data = Color::from_rgba(p.random, long, p.light, own);
                mm.set_instance_custom_data(i as i32, data);
            }
            mm.to_variant()
        });
        each.collect::<VarArray>().to_variant()
    };
    blocks.values().map(block).collect()
}

/// Skin of a dome as `goniopora.gdshader` takes it: part 4, and the light between its lumps.
fn dome_skin(mut skin: ProcMesh) -> Gd<ArrayMesh> {
    const DOME_SKIN: f32 = 4.0;
    skin.uvs.iter_mut().for_each(|uv| uv[0] = DOME_SKIN);
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &skin);
    mesh
}

/// Flesh of a brain coral on a dome with these rays, close by and from afar.
fn brain(rays: &[Branch], seats: &[Polyp], gap: f32) -> VarArray {
    let centre = rays[0].nodes[0].pos;
    /// Rays count less by a factor e for each such step away (1 less the cosine of the angle).
    const SMOOTH: f32 = 0.03;
    // The rays between which a way passes, smoothed over
    let reach = |way: [f32; 3]| {
        let (sum, all) = rays.iter().fold((0.0, 0.0), |(sum, all), b| {
            let along: f32 = (0..3).map(|k| way[k] * b.dir[k]).sum();
            let w = ((along - 1.0) / SMOOTH).exp() + 1e-12;
            (sum + w * coral_dome::ray_m(b), all + w)
        });
        sum / all
    };
    let mesh = |detail| {
        let mut mesh = ArrayMesh::new_gd();
        let flesh = brain_mesh(centre, &reach, seats, gap, detail);
        crate::procvis::add_proc_surface(&mut mesh, &flesh);
        mesh.to_variant()
    };
    [1, 0].map(mesh).into_iter().collect()
}

/// A dome coral of radius `r_m` on a flat floor at the origin, for a look at it without a tank: `mesh` and
/// `flowers` or `flesh`, as in [`colonies`].
pub fn dome_sample(species: i64, r_m: f32, seed: u32) -> VarDictionary {
    let mut d = VarDictionary::new();
    let Some(&species) = StonySpecies::ALL.get(species as usize) else {
        return d;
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
    d.set("mesh", &dome_skin(skin));
    if species == StonySpecies::Favites {
        d.set("flesh", &brain(&rays, &polyps, look.polyp_gap));
    } else {
        d.set(
            "flowers",
            &flowers(&polyps, (STALK[0] + STALK[1] * r_m).min(1.0)),
        );
    }
    d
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
/// Two polyps this near are one and the same (m).
pub(crate) const SAME_M: f32 = 1e-5;

/// The nearest planes, filled up with ones that cut nothing off.
pub(crate) fn first_walls(mut near: Vec<(f32, Vector4)>) -> VarArray {
    const NOTHING: Vector4 = Vector4::new(0.0, 0.0, 0.0, 1.0);
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.resize(near.len().max(WALLS), (0.0, NOTHING));
    near[..WALLS].iter().map(|w| w.1.to_variant()).collect()
}

/// Planes between a polyp and up to eight that its flesh would run into: (normal, distance from the
/// origin), out of the polyp. Both of a pair get the same plane, so that they press flat against each
/// other.
fn walls(h: &coral_tubes::Head, reach: f32, all: &[Pressed]) -> VarArray {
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
            let n = (q - p) / far;
            let share = far * h.r / (h.r + o.r);
            Some((share, Vector4::new(n.x, n.y, n.z, n.dot(p) + share)))
        })
        .collect();
    first_walls(near)
}

/// Polyps of a coral on tubes: `at` (millimetres to metres, mouth towards +Y, drawn out along X) and
/// `seat` (random, half the way between two mouths and radius in mm, light left), `foot` (the tube at
/// the end of the skirt: how far off the axis along X and Z, radius, and half the way between the two of
/// a dividing polyp; mm) and `walls`.
fn heads_of(c: &Colony, all: &[Pressed]) -> VarArray {
    let v = |a: [f32; 3]| Vector3::new(a[0], a[1], a[2]);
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
        let mut d = VarDictionary::new();
        d.set("at", Transform3D::new(basis, v(h.at)));
        d.set(
            "seat",
            Vector4::new(random, half.length() * 1e3, h.r * 1e3, h.open),
        );
        // The tube at the end of the skirt, off the axis of the polyp
        let skirt = c.traits().calice.map_or(0.0, |t| t.skirt_r);
        let off = v(h.foot) - (v(h.at) - up * skirt * h.r);
        let foot = Vector4::new(
            off.dot(long),
            off.dot(long.cross(up)),
            h.foot_r,
            h.foot_half,
        );
        d.set("foot", foot * 1e3);
        d.set("walls", &walls(h, reach, all));
        d.to_variant()
    };
    heads.iter().enumerate().map(head).collect()
}

/// How far each head of the corals on tubes is out for the urchins around it, in the order of [`colonies`].
pub fn calm(world: &ReefWorld) -> Vec<f32> {
    let tubes = world.corals.colonies.iter();
    tubes
        .filter(|c| c.alive && c.traits().form == Form::Tubes)
        .flat_map(|c| {
            let heads = coral_tubes::heads(c);
            heads.into_iter().map(|h| world.polyp_calm(h.crown(c)))
        })
        .collect()
}

/// Per colony: `species` (see `StonySpecies`), `mesh`, `polyps` (blocks of them, each as four `MultiMesh`es from coarse to
/// fine, see `reef_procgen::stony`) or, of a coral on tubes, `heads` ([`heads_of`]), of a dome, `flowers` ([`flowers`]) or `flesh` ([`brain`]), and of both `expansion` (how far these are out by day, 0 to 1), `anchor`, `form` (colour, 0..4), `symbionts` (1 = healthy) and `alive`.
pub fn colonies(world: Option<&ReefWorld>) -> VarArray {
    let mut out = VarArray::new();
    let Some(world) = world else {
        return out;
    };
    let mut details = BTreeMap::new();
    let tubes = world.corals.colonies.iter();
    let tubes = tubes.filter(|c| c.alive && c.traits().form == Form::Tubes);
    let pressed: Vec<Pressed> = tubes
        .flat_map(|c| {
            let reach = flesh_reach(c);
            coral_tubes::heads(c).into_iter().map(move |h| {
                let v =
                    |s: f32| Vector3::from_array(std::array::from_fn(|k| h.at[k] + s * h.half[k]));
                Pressed {
                    ends: [v(-1.0), v(1.0)],
                    r: h.r,
                    reach: reach * h.r,
                }
            })
        })
        .collect();
    let field = &world.baked.field;
    for c in &world.corals.colonies {
        let mut d = drawn(c, &|p| field.eval_rock_sdf(p), &mut details);
        if c.alive && c.traits().form == Form::Tubes {
            d.set("heads", &heads_of(c, &pressed));
        }
        if c.alive && matches!(c.traits().form, Form::Tubes | Form::Massive) {
            d.set("expansion", c.expansion(&world.flow));
        }
        out.push(&d.to_variant());
    }
    out
}

/// A polyp from coarse to fine, and the leading one of a branch of *Acropora*.
type Details = [Option<[Gd<ArrayMesh>; 4]>; 2];

fn details(look: &Look) -> Details {
    let mesh = |shape: &ProcMesh| {
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_proc_surface(&mut mesh, shape);
        mesh
    };
    let leader = look.tube.map(|_| {
        [0, 1, 2, 3].map(|detail| mesh(&leader_mesh(look, detail).expect("it has a tube")))
    });
    [
        Some([0, 1, 2, 3].map(|detail| mesh(&polyp_mesh(look, detail)))),
        leader,
    ]
}

/// All of a colony but large polyps, see [`colonies`].
fn drawn(
    c: &Colony,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    known: &mut BTreeMap<usize, Details>,
) -> VarDictionary {
    let look = look(c.species);
    let details = known
        .entry(c.species as usize)
        .or_insert_with(|| details(look));
    let (skin, heads) = colony_mesh(&shape(c), rock);
    let dome = c.alive && c.traits().form == Form::Massive;
    let mut d = VarDictionary::new();
    if dome {
        d.set("mesh", &dome_skin(skin));
    } else {
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_still_surface(&mut mesh, &skin);
        d.set("mesh", &mesh);
    }
    // Only the bare skeleton is left of a dead coral
    let fine = look_of(c);
    if dome && c.species == StonySpecies::Favites {
        d.set("flesh", &brain(&c.branches, &heads, fine.polyp_gap));
    } else if dome {
        let long = coral_dome::polyp_m(c) / c.traits().polyp_m;
        d.set("flowers", &flowers(&heads, long));
    } else if c.alive && c.traits().form != Form::Tubes {
        // In blocks of 3 cm, so that only the near ones need be drawn in full
        let mut blocks: BTreeMap<([i32; 3], bool), Vec<&Polyp>> = BTreeMap::new();
        for p in &heads {
            let at = p.pos.map(|v| (v / BLOCK_M).floor() as i32);
            blocks.entry((at, p.leads)).or_default().push(p);
        }
        let mut list = VarArray::new();
        for ((_, leads), heads) in &blocks {
            let calice = match fine.tube {
                Some(tube) if *leads => tube.leader,
                _ => fine.calice,
            };
            let each: VarArray = details[*leads as usize]
                .iter()
                .flatten()
                .map(|mesh| polyps(heads, calice, mesh).to_variant())
                .collect();
            list.push(&each.to_variant());
        }
        d.set("polyps", &list);
    }
    d.set(
        "anchor",
        Vector3::new(c.anchor[0], c.anchor[1], c.anchor[2]),
    );
    d.set("species", c.species as i64);
    d.set("form", c.form as i64);
    d.set("symbionts", c.symbionts);
    d.set("alive", c.alive);
    d
}

/// A colony about `size_m` high, or a table 1.7 times as wide, on a flat rock, without a tank.
pub fn sample(species: i64, size_m: f32, seed: i64) -> VarDictionary {
    let Some(species) = StonySpecies::ALL.get(species as usize) else {
        return VarDictionary::new();
    };
    let c = coral::sample(*species, size_m, seed as u64);
    let foot = c.anchor[1];
    drawn(&c, &|p| p[1] - foot, &mut BTreeMap::new())
}
