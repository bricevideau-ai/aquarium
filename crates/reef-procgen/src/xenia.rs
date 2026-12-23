//! Render meshes of the pulsing soft coral *Xenia umbellata*: the fleshy stalk of one head
//! (`reef_core::xenia`), where its polyps sit, and one polyp.
//!
//! Sizes follow *Xenia* type material (polyp bodies 3 to 10 mm, tentacles 4 to 11 mm with three or
//! four rows of pinnules a side, 20 to 33 in the outermost, up to 0.8 mm long and 0.25 mm wide) and
//! the 4 to 5 mm tentacles filmed by Samson et al. 2019. Two rows a side are drawn.
//!
//! Vertex channels of a stalk: `uv` = ([`PART_STALK`], height 0..1), `uv2` = (angle / turn, 0).
//! Of a polyp, in millimetres with the mouth towards +Y: `uv` = (part, place along it 0..1).
//! Body and disc lie where they are drawn. A tentacle is bent by the shader, so its vertices hold
//! (sideways, along, up) from the middle of the tentacle at `uv.y`, and `uv2` = (angle of the
//! tentacle / turn, place along the pinnule 0..1).

use std::f32::consts::TAU;

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::proc_mesh::{add, cross, dot, lerp, normalize, scale3, smoothstep, sub, ProcMesh};

pub const PART_BODY: f32 = 0.0;
pub const PART_DISC: f32 = 1.0;
pub const PART_TENTACLE: f32 = 2.0;
pub const PART_PINNULE: f32 = 3.0;
pub const PART_STALK: f32 = 4.0;

/// Height of the mouth above the crown, and length of a tentacle (mm). `xenia.gdshader` has them
/// too.
pub const BODY_MM: f32 = 7.0;
pub const TENTACLE_MM: f32 = 5.5;

pub struct HeadShape {
    pub seed: u32,
    pub anchor: [f32; 3],
    /// Way off the rock, and way the crown looks.
    pub normal: [f32; 3],
    pub axis: [f32; 3],
    /// Radius and length of the stalk (m).
    pub radius: f32,
    pub length: f32,
    pub polyps: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Polyp {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Size relative to a full-grown polyp, height on the stalk 0..1, random number 0..1.
    pub size: f32,
    pub height: f32,
    pub random: f32,
}

/// Any two directions square to `n` and each other.
fn frame(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let a = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = normalize(cross(a, n));
    (u, cross(n, u))
}

/// Skin of the stalk and its domed crown, and the polyps on it. `rock` is the distance to the rock
/// (m); the foot hugs it.
pub fn head_mesh(shape: &HeadShape, rock: &dyn Fn([f32; 3]) -> f32) -> (ProcMesh, Vec<Polyp>) {
    const SIDES: usize = 26;
    const RINGS: usize = 26;
    let (r0, l) = (shape.radius, shape.length);
    let rand = |k: i32| hash_f32(hash3(k, 17, 5, shape.seed));
    // The stalk leaves the rock at a right angle and turns to the light
    let foot = add(shape.anchor, scale3(shape.normal, -0.004));
    let knee = add(shape.anchor, scale3(shape.normal, 0.45 * l));
    let top = add(shape.anchor, scale3(shape.axis, l));
    let centre = |t: f32| {
        let u = 1.0 - t;
        add(
            add(scale3(foot, u * u), scale3(knee, 2.0 * u * t)),
            scale3(top, t * t),
        )
    };
    let way = |t: f32| {
        normalize(add(
            scale3(sub(knee, foot), 1.0 - t),
            scale3(sub(top, knee), t),
        ))
    };
    // Crown: a dome wider than the stalk
    let (crown_r, crown_h) = (1.45 * r0, 0.95 * r0);
    // Along the profile: up the stalk to s = 0.62, then over the dome
    let profile = |s: f32| -> (f32, f32, f32) {
        if s < 0.62 {
            let t = s / 0.62;
            let foot = 0.55 * (1.0 - t / 0.30).max(0.0).powi(2);
            let flare = 0.45 * smoothstep(0.55, 1.0, t);
            (t, r0 * (1.0 + foot + flare - 0.06 * (t * 5.0).sin()), 0.0)
        } else {
            let a = (s - 0.62) / 0.38 * 0.25 * TAU;
            (1.0, crown_r * a.cos(), crown_h * a.sin())
        }
    };
    let point = |s: f32, turn: f32| -> [f32; 3] {
        let (t, r, up) = profile(s);
        let n = way(t);
        let (u, v) = frame(n);
        let a = turn * TAU;
        // Soft folds that run up the stalk, and lumps
        let folds = 0.035 * (5.0 * a + TAU * rand(1)).sin()
            + 0.025 * (9.0 * a + 4.0 * s + TAU * rand(2)).sin()
            + 0.03 * (2.0 * a + 7.0 * s + TAU * rand(3)).sin();
        let mut r = r * (1.0 + folds);
        let at = |r: f32| {
            let side = add(scale3(u, r * a.cos()), scale3(v, r * a.sin()));
            add(add(centre(t), scale3(n, up)), side)
        };
        // The foot spreads over the rock as far as there is some, and its rim goes well into it: the
        // drawn rock is pitted
        let hug = 1.0 - smoothstep(0.05, 0.20, s);
        if hug > 0.0 {
            for _ in 0..8 {
                if rock(at(r)) > 0.003 + 0.02 * t {
                    r *= 1.0 - 0.13 * hug;
                }
            }
        }
        let mut p = at(r);
        let d = rock(p);
        if hug > 0.0 && d.abs() < 0.010 {
            let deep = 0.006 * (1.0 - smoothstep(0.0, 0.09, s));
            p = add(p, scale3(shape.normal, -hug * (d + deep)));
        }
        p
    };
    let mut m = ProcMesh::default();
    for i in 0..=RINGS {
        let s = (i as f32 / RINGS as f32).min(0.9995);
        for j in 0..=SIDES {
            let turn = j as f32 / SIDES as f32;
            let p = point(s, turn);
            let e = 0.004;
            let ds = sub(
                point((s + e).min(0.9998), turn),
                point((s - e).max(0.0), turn),
            );
            let dt = sub(point(s, turn + e), point(s, turn - e));
            let mut n = normalize(cross(ds, dt));
            if dot(n, sub(p, centre(profile(s).0 * 0.98))) < 0.0 {
                n = scale3(n, -1.0);
            }
            let h = (profile(s).0 + 0.25 * profile(s).2 / crown_h).min(1.25);
            m.push_vertex(p, n, [PART_STALK, h / 1.25], [turn, 0.0], [1.0; 4]);
        }
    }
    let w = SIDES as u32 + 1;
    for i in 0..RINGS as u32 {
        for j in 0..SIDES as u32 {
            let q = i * w + j;
            m.push_tri_oriented(q, q + 1, q + w + 1);
            m.push_tri_oriented(q, q + w + 1, q + w);
        }
    }

    // Polyps in a sunflower pattern over the dome and a little down its rim
    let n = shape.polyps.max(1);
    let (u, v) = frame(way(1.0));
    let up = way(1.0);
    let polyps = (0..n)
        .map(|i| {
            let r = |k: i32| hash_f32(hash3(i as i32, k, 91, shape.seed));
            let f = ((i as f32 + 0.5) / n as f32).sqrt();
            let polar = 1.72 * f + 0.08 * (r(1) - 0.5);
            let turn = i as f32 * 2.399_963 + 0.35 * (r(2) - 0.5);
            let side = add(scale3(u, turn.cos()), scale3(v, turn.sin()));
            let (sin, cos) = polar.sin_cos();
            let on = add(
                add(top, scale3(up, crown_h * cos.max(-0.35) * 0.96)),
                scale3(side, crown_r * sin * 0.96),
            );
            // The outer ones lean out, and look up a little
            let look = normalize(add(
                add(scale3(up, cos + 0.22), scale3(side, sin)),
                [0.0, 0.10 + 0.12 * (r(3) - 0.5), 0.0],
            ));
            Polyp {
                pos: on,
                normal: look,
                size: lerp(1.05, 0.72, f.powi(3)) * (0.86 + 0.24 * r(4)),
                height: (0.92 + 0.08 * cos).clamp(0.8, 1.0),
                random: r(5),
            }
        })
        .collect();
    (m, polyps)
}

/// One polyp. `detail`: 2 = tentacles with round pinnules, 1 = flat pinnules, 0 = ribbons, for a
/// view from afar.
pub fn polyp_mesh(detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [4, 7, 12][detail];
    let ring = |m: &mut ProcMesh, r: f32, y: f32, slope: f32, part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        for i in 0..sides {
            let turn = i as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let n = normalize([cos * (1.0 - slope.abs()), slope, sin * (1.0 - slope.abs())]);
            m.push_vertex([r * cos, y, r * sin], n, [part, s], [turn, 0.0], [1.0; 4]);
        }
        base
    };
    // Body: a tube that widens below the tentacles, then the disc around the mouth
    let mut rows = vec![
        ring(&mut m, 0.85, -0.6, 0.0, PART_BODY, 0.0),
        ring(&mut m, 0.72, 0.45 * BODY_MM, 0.0, PART_BODY, 0.45),
        ring(&mut m, 1.18, BODY_MM - 0.25, -0.35, PART_BODY, 1.0),
    ];
    rows.push(ring(&mut m, 1.12, BODY_MM, 0.7, PART_DISC, 0.0));
    if detail > 0 {
        rows.push(ring(&mut m, 0.40, BODY_MM + 0.16, 0.9, PART_DISC, 0.6));
    }
    for w in rows.windows(2) {
        for i in 0..sides as u32 {
            let j = (i + 1) % sides as u32;
            m.push_tri_oriented(w[0] + i, w[1] + i, w[1] + j);
            m.push_tri_oriented(w[0] + i, w[1] + j, w[0] + j);
        }
    }
    let up = [0.0, 1.0, 0.0];
    let mouth = [0.0, BODY_MM + 0.05, 0.0];
    let mouth = m.push_vertex(mouth, up, [PART_DISC, 1.0], [0.0; 2], [1.0; 4]);
    let last = rows[rows.len() - 1];
    for i in 0..sides as u32 {
        m.push_tri_oriented(last + i, last + (i + 1) % sides as u32, mouth);
    }

    for t in 0..8 {
        tentacle(&mut m, detail, t);
    }
    m
}

/// Half the width of a tentacle's stem at `s` (mm).
fn stem(s: f32) -> f32 {
    0.36 * (1.0 - s).powf(0.55) + 0.05
}

fn tentacle(m: &mut ProcMesh, detail: usize, t: i32) {
    let turn = t as f32 / 8.0;
    if detail == 0 {
        // A leaf as wide as the pinnules reach, bent down at the edges
        let base = m.vertex_count() as u32;
        for i in 0..=3 {
            let s = i as f32 / 3.0;
            let w =
                0.80 * (1.0 - smoothstep(0.55, 1.0, s)) * (0.45 + 0.55 * smoothstep(0.0, 0.3, s));
            for x in [-1.0_f32, 1.0] {
                let n = normalize([0.35 * x, 0.0, 1.0]);
                m.push_vertex(
                    [x * (w + 0.04), 0.0, -0.1],
                    n,
                    [PART_TENTACLE, s],
                    [turn, 0.4],
                    [1.0; 4],
                );
            }
        }
        for i in 0..3 {
            let q = base + 2 * i;
            m.push_tri_oriented(q, q + 1, q + 3);
            m.push_tri_oriented(q, q + 3, q + 2);
        }
        return;
    }
    let (around, along) = [(3, 5), (6, 9)][detail - 1];
    let base = m.vertex_count() as u32;
    for i in 0..=along {
        let s = i as f32 / along as f32;
        for k in 0..around {
            let (sin, cos) = (TAU * k as f32 / around as f32).sin_cos();
            let r = stem(s);
            m.push_vertex(
                [r * cos, 0.0, 0.8 * r * sin],
                normalize([cos, 0.0, sin]),
                [PART_TENTACLE, s],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    let faces = |m: &mut ProcMesh, a: u32, b: u32, n: u32| {
        // The place along a tentacle is not in its positions: wind by hand (drawn from both sides)
        for k in 0..n {
            let k1 = (k + 1) % n;
            m.indices
                .extend([a + k, b + k, b + k1, a + k, b + k1, a + k1]);
        }
    };
    for i in 0..along as u32 {
        let n = around as u32;
        faces(m, base + i * n, base + (i + 1) * n, n);
    }

    // Pinnules: an outer row and an inner one that stands up more, on both sides
    let rows: &[(usize, f32, f32)] = [
        &[(13, 0.10, 1.0)][..],
        &[(17, -0.05, 1.0), (10, 0.75, 0.72)][..],
    ][detail - 1];
    for (row, &(count, rise, size)) in rows.iter().enumerate() {
        for i in 0..count {
            for side in [-1.0_f32, 1.0] {
                let r =
                    |k: i32| hash_f32(hash3(i as i32 * 2 + (side > 0.0) as i32, t, k, row as u32));
                let s = 0.07 + 0.90 * (i as f32 + 0.5 + 0.3 * (r(1) - 0.5)) / count as f32;
                // Longest in the middle of the tentacle
                let long = 0.95
                    * size
                    * (0.55 + 0.45 * smoothstep(0.0, 0.3, s))
                    * (1.0 - 0.60 * smoothstep(0.6, 1.0, s))
                    * (0.85 + 0.3 * r(2));
                let rise = rise + 0.25 * (r(3) - 0.5);
                let dir = normalize([side * rise.cos(), 0.42 + 0.2 * (r(4) - 0.5), rise.sin()]);
                let root = [
                    0.7 * side * stem(s) * rise.cos(),
                    0.0,
                    0.6 * stem(s) * rise.sin(),
                ];
                pinnule(m, detail, root, dir, long, s, turn);
            }
        }
    }
}

fn pinnule(
    m: &mut ProcMesh,
    detail: usize,
    root: [f32; 3],
    dir: [f32; 3],
    long: f32,
    s: f32,
    turn: f32,
) {
    let (u, v) = frame(dir);
    let sides = if detail == 2 { 3 } else { 2 };
    let base = m.vertex_count() as u32;
    // Blunt fingers
    let rows: &[(f32, f32)] = if detail == 2 {
        &[(0.0, 0.13), (1.0, 0.08)]
    } else {
        &[(0.0, 0.15), (1.0, 0.09)]
    };
    for &(l, w) in rows {
        let c = add(root, scale3(dir, l * long));
        for k in 0..sides {
            let (sin, cos) = (TAU * k as f32 / sides as f32).sin_cos();
            let out = if detail == 2 {
                add(scale3(u, cos), scale3(v, sin))
            } else {
                // Flat, in the plane of the tentacle
                [0.0, cos, 0.0]
            };
            let n = if detail == 2 { out } else { [0.0, 0.0, 1.0] };
            m.push_vertex(
                add(c, scale3(out, w)),
                n,
                [PART_PINNULE, s],
                [turn, l],
                [1.0; 4],
            );
        }
    }
    for i in 0..rows.len() as u32 - 1 {
        let (a, b) = (base + i * sides, base + (i + 1) * sides);
        for k in 0..if sides == 2 { 1 } else { sides } {
            let k1 = (k + 1) % sides;
            m.indices
                .extend([a + k, b + k, b + k1, a + k, b + k1, a + k1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proc_mesh::length;

    #[test]
    fn a_head_stands_on_the_rock_under_a_crown_of_polyps() {
        let shape = HeadShape {
            seed: 9,
            anchor: [0.1, 0.2, 0.1],
            normal: normalize([0.5, 0.8, 0.0]),
            axis: normalize([0.2, 1.0, 0.0]),
            radius: 0.006,
            length: 0.022,
            polyps: 50,
        };
        let flat = |p: [f32; 3]| dot(sub(p, shape.anchor), shape.normal);
        let (m, polyps) = head_mesh(&shape, &flat);
        m.validate().unwrap();
        assert_eq!(polyps.len(), 50);
        let (lo, hi) = m.bounds();
        assert!(hi[1] - 0.2 > 0.022 && hi[1] - 0.2 < 0.035, "{hi:?}");
        assert!(lo[1] > 0.185, "{lo:?}");
        for p in m.positions.iter().take(27) {
            assert!((-0.008..-0.004).contains(&flat(*p)), "rim at {}", flat(*p));
        }
        for (i, a) in polyps.iter().enumerate() {
            assert!((length(a.normal) - 1.0).abs() < 1e-4);
            for b in &polyps[..i] {
                assert!(length(sub(a.pos, b.pos)) > 0.0012);
            }
        }
        // Skin normals look outwards
        let mid = add(shape.anchor, scale3(shape.axis, 0.5 * shape.length));
        let out = |i: usize| dot(m.normals[i], sub(m.positions[i], mid)) > 0.0;
        assert!((0..m.vertex_count()).filter(|&i| out(i)).count() > m.vertex_count() * 9 / 10);
    }

    #[test]
    fn polyps_have_eight_feathered_tentacles_and_the_far_one_is_light() {
        for (detail, most) in [(0, 80), (1, 800), (2, 4000)] {
            let m = polyp_mesh(detail);
            m.validate().unwrap();
            let tris = m.indices.len() / 3;
            assert!(tris < most, "{tris}");
            let mut turns: Vec<i32> = (0..m.vertex_count())
                .filter(|&i| m.uvs[i][0] == PART_TENTACLE)
                .map(|i| (m.uv2s[i][0] * 8.0).round() as i32)
                .collect();
            turns.dedup();
            assert_eq!(turns.len(), 8);
        }
    }
}
