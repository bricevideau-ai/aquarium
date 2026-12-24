//! Corals that grow as mats (*Xenia*, *Briareum*, *Zoanthus*) for the viewer: a stalk or pad of crust per head,
//! and its polyps.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use reef_core::mat_coral::{Form, Head, MatSpecies};
use reef_core::ReefWorld;
use reef_procgen::mat_coral::{crust_mesh, head_mesh, HeadShape, Polyp};
use reef_procgen::{polyp, zoanthid};

/// Changes when a head should be drawn again: 4% in polyps, 10% in colour.
fn revision(h: &Head) -> i64 {
    let grown = (h.polyps.max(0.01).ln() * 25.0).round() as i64;
    (grown * 32 + (h.symbionts * 10.0) as i64) * 32 + (h.open * 10.0) as i64
}

pub fn heads(world: Option<&ReefWorld>) -> VarDictionary {
    let mut d = VarDictionary::new();
    for h in world.iter().flat_map(|w| &w.mat_corals.heads) {
        d.set(h.seed as i64, revision(h));
    }
    d
}

/// Size at which a head that is a single polyp is drawn (1 = full-grown): a bud grows first in width,
/// so that it soon fills its place in the mat, then in flesh.
fn drawn_size(polyps: f32) -> f32 {
    polyps.powf(0.22)
}

/// Planes between each polyp that packs and up to eight it touches, by `seed`: (normal, distance from
/// the origin), out of the polyp. Both of a pair get the same plane, nearer to the smaller one.
pub fn walls(world: Option<&ReefWorld>) -> VarDictionary {
    /// Reach of an open full-grown polyp with its tentacles (m).
    const REACH: f32 = 0.0072;
    let mut d = VarDictionary::new();
    let list: Vec<(i64, Vector3, f32)> = world
        .iter()
        .flat_map(|w| &w.mat_corals.heads)
        .filter(|h| h.traits().packs)
        .map(|h| {
            // In steps of 4%, so that the planes move only now and then
            let polyps = ((h.polyps.max(0.01).ln() * 25.0).round() / 25.0).exp();
            let size = drawn_size(polyps);
            let disc = vec3(h.anchor) + vec3(h.axis()) * (h.stalk_m() + 0.0075 * size);
            (h.seed as i64, disc, REACH * size)
        })
        .collect();
    for &(seed, at, r) in &list {
        let mut near: Vec<(f32, Vector4)> = list
            .iter()
            .filter(|o| o.0 != seed)
            .filter_map(|&(_, other, ro)| {
                let apart = other - at;
                let far = apart.length();
                if far >= r + ro || far < 1e-5 {
                    return None;
                }
                let n = apart / far;
                let share = (0.5 + 0.5 * (r * r - ro * ro) / (far * far)).clamp(0.35, 0.65);
                let c = n.dot(at) + share * far;
                Some((share * far, Vector4::new(n.x, n.y, n.z, c)))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.resize(near.len().max(8), (0.0, Vector4::new(0.0, 0.0, 0.0, 1.0)));
        let near: VarArray = near[..8].iter().map(|w| w.1.to_variant()).collect();
        d.set(seed, &near);
    }
    d
}

/// One polyp of a species, from coarse to fine.
pub fn polyp_meshes(species: MatSpecies) -> VarArray {
    let build = |detail| match species {
        MatSpecies::Xenia => polyp::polyp_mesh(&polyp::XENIA, detail),
        MatSpecies::Briareum => polyp::polyp_mesh(&polyp::BRIAREUM, detail),
        MatSpecies::Zoanthus => zoanthid::zoanthid_mesh(&zoanthid::ZOANTHUS, detail),
    };
    (0..3)
        .map(|detail| {
            let mut mesh = ArrayMesh::new_gd();
            crate::procvis::add_proc_surface(&mut mesh, &build(detail));
            mesh.to_variant()
        })
        .collect()
}

fn vec3(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

fn multimesh(list: &[Polyp], mesh: &Gd<ArrayMesh>) -> Gd<MultiMesh> {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_custom_data(true);
    mm.set_mesh(mesh);
    mm.set_instance_count(list.len() as i32);
    for (i, p) in list.iter().enumerate() {
        // Millimetres to metres, turned about its axis at random
        let up = vec3(p.normal);
        let side = up.cross(Vector3::new(0.31, 0.17, 0.93)).normalized();
        let side = side.rotated(up, p.random * 7.0) * p.size * 1e-3;
        let up = up * p.size * 1e-3;
        let third = side.cross(up) / (p.size * 1e-3);
        let basis = Basis::from_cols(side, up, third);
        mm.set_instance_transform(i as i32, Transform3D::new(basis, vec3(p.pos)));
        mm.set_instance_custom_data(
            i as i32,
            Color::from_rgba(p.random, p.height, p.size, (p.random * 57.31).fract()),
        );
    }
    mm
}

/// `species`, `mesh` (the stalk or crust), `polyps` (a `MultiMesh` for each mesh in `polyps`), `bounds` of the head
/// with its polyps, `anchor`, `stem` (from the anchor to the crown), `founder` (its fragment), `form` (of colour), and `health` (symbionts, 1 = healthy; light left by its
/// neighbours). Empty when there is no such head.
pub fn head(world: Option<&ReefWorld>, seed: i64, polyps: &VarArray) -> VarDictionary {
    let mut d = VarDictionary::new();
    let Some((world, h)) = world.and_then(|w| {
        let h = w.mat_corals.heads.iter().find(|h| h.seed as i64 == seed)?;
        Some((w, h))
    }) else {
        return d;
    };
    let shape = HeadShape {
        seed: h.seed,
        anchor: h.anchor,
        normal: h.normal,
        axis: h.axis(),
        radius: h.stalk_radius_m(),
        length: h.stalk_m(),
        crown: h.traits().crown,
        polyps: (h.polyps.round() as usize).max(1),
        // Where a head is a single polyp, that is what grows
        size: match h.species {
            MatSpecies::Zoanthus => drawn_size(h.polyps),
            _ => 1.0,
        },
    };
    let field = &world.baked.field;
    let build = match h.traits().form {
        Form::Stalk => head_mesh,
        Form::Crust => crust_mesh,
    };
    let (skin, list) = build(&shape, &|p| field.eval_rock_sdf(p));
    let mut mesh = ArrayMesh::new_gd();
    crate::procvis::add_proc_surface(&mut mesh, &skin);
    d.set("species", h.species as i64);
    d.set("mesh", &mesh);
    let each: VarArray = polyps
        .at(h.species as usize)
        .to::<VarArray>()
        .iter_shared()
        .map(|m| multimesh(&list, &m.to::<Gd<ArrayMesh>>()).to_variant())
        .collect();
    d.set("polyps", &each);
    let reach = Vector3::ONE * (h.crown_m() + h.stalk_m() + 0.014);
    let anchor = vec3(h.anchor);
    d.set("bounds", Aabb::new(anchor - reach, reach * 2.0));
    d.set("anchor", anchor);
    d.set("stem", vec3(h.axis()) * h.stalk_m());
    d.set("founder", h.fragment() as i64);
    d.set("form", h.form() as i64);
    d.set("health", Vector2::new(h.symbionts, h.open));
    d
}
