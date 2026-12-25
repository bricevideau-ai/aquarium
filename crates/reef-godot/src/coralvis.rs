//! Stony corals for the viewer: the skin of each colony, and its polyps.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::coral::{Colony, Form, StonySpecies, BASE_THICK_M};
use reef_core::coral_tubes;
use reef_core::ReefWorld;
use reef_procgen::large_polyp::{self, large_polyp_mesh};
use reef_procgen::stony::{self, colony_mesh, polyp_mesh, ColonyShape, Look, Polyp, Stem};
use std::collections::BTreeMap;

fn look(species: StonySpecies) -> &'static Look {
    match species {
        StonySpecies::Stylophora => &stony::STYLOPHORA,
        StonySpecies::Seriatopora => &stony::SERIATOPORA,
        StonySpecies::Montipora => &stony::MONTIPORA,
        StonySpecies::Caulastrea
        | StonySpecies::Torch
        | StonySpecies::Hammer
        | StonySpecies::Frogspawn => &stony::TUBES,
    }
}

/// The large polyp of a species that grows in tubes, from coarse to fine; empty for the others.
pub fn large_polyps(species: i64) -> VarArray {
    let shape = match StonySpecies::ALL.get(species as usize) {
        Some(StonySpecies::Caulastrea) => &large_polyp::CAULASTREA,
        Some(StonySpecies::Torch) => &large_polyp::TORCH,
        Some(StonySpecies::Hammer) => &large_polyp::HAMMER,
        Some(StonySpecies::Frogspawn) => &large_polyp::FROGSPAWN,
        _ => return VarArray::new(),
    };
    let build = |detail| {
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_proc_surface(&mut mesh, &large_polyp_mesh(shape, detail));
        mesh.to_variant()
    };
    (0..3).map(build).collect()
}

/// Changes when the corals should be drawn again.
pub fn revision(world: &ReefWorld) -> i64 {
    let mut h = world.corals.colonies.len() as i64;
    for c in &world.corals.colonies {
        // Steps of about 0.1 mm on every tip, 5% in colour
        let grown = (c.skeleton_g().max(1e-3).ln() * 60.0).round() as i64;
        for v in [
            c.seed as i64,
            c.species as i64,
            grown,
            c.alive as i64,
            (c.symbionts * 20.0) as i64,
        ] {
            h = h.wrapping_mul(1_000_003).wrapping_add(v);
        }
    }
    h
}

fn shape(c: &Colony) -> ColonyShape {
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
        look: *look(c.species),
        cups,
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
            })
            .collect(),
        anchor: c.anchor,
        base: [c.base_m, BASE_THICK_M + 0.0006],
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
        // Young polyps near the tips are smaller; the hood stands on the side of the tip
        let r = calice * (0.90 + 0.2 * p.random) * (1.0 - 0.25 * p.tip);
        let (up, hood) = (v(p.normal), v(p.up));
        let basis = Basis::from_cols(hood.cross(up) * r, up * r, -hood * r);
        mm.set_instance_transform(i as i32, Transform3D::new(basis, v(p.pos)));
        mm.set_instance_custom_data(i as i32, Color::from_rgba(p.random, p.tip, p.light, 0.0));
    }
    mm
}

/// Polyps of a coral on tubes: `at` (millimetres to metres, mouth towards +Y, drawn out along X) and
/// `seat` (random, half the way between two mouths and radius in mm, light left).
fn heads_of(c: &Colony) -> VarArray {
    let v = |a: [f32; 3]| Vector3::new(a[0], a[1], a[2]);
    let heads = coral_tubes::heads(c);
    let head = |(i, h): (usize, &coral_tubes::Head)| {
        let random = ((c.seed % 1000) as f32 * 0.137 + i as f32 * 0.618_034).fract();
        let up = v(h.dir);
        let half = v(h.half);
        let any = Vector3::new((random * 7.0).cos(), 0.1, (random * 7.0).sin());
        let long = if half.length() > 1e-5 { half } else { any };
        let long = (long - up * long.dot(up)).normalized();
        let basis = Basis::from_cols(long * 1e-3, up * 1e-3, long.cross(up) * 1e-3);
        let mut d = VarDictionary::new();
        d.set("at", Transform3D::new(basis, v(h.at)));
        d.set(
            "seat",
            Vector4::new(random, half.length() * 1e3, h.r * 1e3, h.open),
        );
        d.to_variant()
    };
    heads.iter().enumerate().map(head).collect()
}

/// Per colony: `species` (see `StonySpecies`), `mesh`, `polyps` (blocks of them, each as three `MultiMesh`es from coarse to
/// fine, see `reef_procgen::stony`) or, of a coral on tubes, `heads` ([`heads_of`]) and `expansion` (how far these are out by day, 0 to 1), `anchor`, `form` (colour, 0..4), `symbionts` (1 = healthy) and `alive`.
pub fn colonies(world: Option<&ReefWorld>) -> VarArray {
    let mut out = VarArray::new();
    let Some(world) = world else {
        return out;
    };
    let mut details: BTreeMap<usize, [Gd<ArrayMesh>; 3]> = BTreeMap::new();
    for c in &world.corals.colonies {
        let look = look(c.species);
        let details = details.entry(c.species as usize).or_insert_with(|| {
            [0, 1, 2].map(|detail| {
                let mut mesh = ArrayMesh::new_gd();
                crate::procvis::add_proc_surface(&mut mesh, &polyp_mesh(look, detail));
                mesh
            })
        });
        let field = &world.baked.field;
        let (skin, heads) = colony_mesh(&shape(c), &|p| field.eval_rock_sdf(p));
        let mut mesh = ArrayMesh::new_gd();
        crate::procvis::add_proc_surface(&mut mesh, &skin);
        let mut d = VarDictionary::new();
        d.set("mesh", &mesh);
        // Only the bare skeleton is left of a dead coral
        if c.alive && c.traits().form == Form::Tubes {
            d.set("heads", &heads_of(c));
            d.set("expansion", c.expansion(&world.flow));
        } else if c.alive {
            // In blocks of 3 cm, so that only the near ones need be drawn in full
            let mut blocks: BTreeMap<[i32; 3], Vec<&Polyp>> = BTreeMap::new();
            for p in &heads {
                let at = p.pos.map(|v| (v / 0.03).floor() as i32);
                blocks.entry(at).or_default().push(p);
            }
            let mut list = VarArray::new();
            for heads in blocks.values() {
                let each: VarArray = details
                    .iter()
                    .map(|mesh| polyps(heads, look.calice, mesh).to_variant())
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
        out.push(&d.to_variant());
    }
    out
}
