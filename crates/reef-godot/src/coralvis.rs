//! Stony corals for the viewer: the skin of each colony, and its polyps.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::coral::{Colony, StonySpecies, BASE_THICK_M};
use reef_core::ReefWorld;
use reef_procgen::stony::{self, colony_mesh, polyp_mesh, ColonyShape, Look, Polyp, Stem};
use std::collections::BTreeMap;

fn look(species: StonySpecies) -> &'static Look {
    match species {
        StonySpecies::Stylophora => &stony::STYLOPHORA,
        StonySpecies::Seriatopora => &stony::SERIATOPORA,
        StonySpecies::Montipora => &stony::MONTIPORA,
    }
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
    ColonyShape {
        look: *look(c.species),
        sheet: c.sheet.tris.iter().map(|t| t.map(corner)).collect(),
        seed: c.seed,
        stems: c
            .branches
            .iter()
            .map(|b| Stem {
                nodes: b.nodes.iter().map(|n| (n.pos, n.radius)).collect(),
                growing: b.growing,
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

/// Per colony: `species` (see `StonySpecies`), `mesh`, `polyps` (blocks of them, each as three `MultiMesh`es from coarse to
/// fine, see `reef_procgen::stony`), `anchor`, `form` (colour, 0..4), `symbionts` (1 = healthy) and `alive`.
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
        if c.alive {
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
