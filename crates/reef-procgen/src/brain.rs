//! Flesh of a brain coral whose polyps share their walls (*Favites*): each polyp is a bowl that ends where
//! it is as far to the next one, on a wall both have in common.
//!
//! Vertex channels, positions in metres: `uv.x` = [`FLESH`] + 0.9 times the way from the mouth (0) to the
//! wall (1), `uv.y` = 1, `uv2` = (turn 0..1, distance from the mouth in millimetres), `color` = (random
//! number of the polyp, 1 where it has no neighbour, 0, 1).

use std::f32::consts::TAU;

use crate::proc_mesh::{
    add, cross, dot, lerp, normalize, not_along, scale3, smoothstep, sub, ProcMesh,
};
use crate::stony::Polyp;

pub const FLESH: f32 = 5.0;
/// Height of the walls over the floor of the bowls, and thickness of the flesh below (m; by eye).
const WALL_M: f32 = 0.0026;
const FLOOR_M: f32 = 0.0008;
/// So far from its mouth, relative to `gap`, a polyp ends where it meets no other.
pub(crate) const FREE: f32 = 1.25;
/// Polyps further apart than this, relative to that way, cannot meet (twice, and some more for the curve).
const NEAR: f32 = 2.2;
/// Height of the lip around the mouth, its distance from the middle and width; depth and width of the mouth (m;
/// by eye).
const LIP_M: f32 = 0.0005;
const LIP_AT_M: f32 = 0.0013;
const LIP_WIDE_M: f32 = 0.0006;
const MOUTH_M: f32 = 0.0007;
const MOUTH_WIDE_M: f32 = 0.0008;
/// The last ring goes on under the neighbours: how much further out, and how deep (m).
const UNDER: f32 = 0.12;
const UNDER_M: f32 = 0.0006;
/// Power that brings the rings closer together at the mouth.
const RINGS: f32 = 1.25;
/// The place from the mouth to the wall is stored in this part of a whole number.
const PLACES: f32 = 0.9;
const MM_PER_M: f32 = 1e3;

/// The flesh on a dome around `centre` that reaches `reach(way)` far in each direction. `gap` is the least
/// distance between two polyps. `detail`: 1 = seen close by, 0 = from afar.
pub fn brain_mesh(
    centre: [f32; 3],
    reach: &dyn Fn([f32; 3]) -> f32,
    polyps: &[Polyp],
    gap: f32,
    detail: usize,
) -> ProcMesh {
    let mut ways: Vec<[f32; 3]> = polyps
        .iter()
        .map(|p| normalize(sub(p.pos, centre)))
        .collect();
    for _ in 0..2 {
        ways = (0..ways.len())
            .map(|i| settled(&ways, i, reach(ways[i]), gap))
            .collect();
    }
    let (rings, sectors) = [(5, 18), (12, 44)][detail];
    let mut m = ProcMesh::default();
    for (i, &way) in ways.iter().enumerate() {
        let r = reach(way);
        let (side, face) = across(way);
        let near = neighbours(&ways, i, FREE * gap / r);
        let base = m.vertex_count() as u32;
        let own = polyps[i].random;
        for ring in 0..=rings + 1 {
            // Closer together at the mouth
            let s = (ring.min(rings) as f32 / rings as f32).powf(RINGS);
            // A last ring goes on below the flesh of the neighbours, which closes the corners
            let under = f32::from(ring > rings);
            for k in 0..sectors {
                let turn = k as f32 / sectors as f32;
                let (sin, cos) = (TAU * turn).sin_cos();
                let e = add(scale3(side, cos), scale3(face, sin));
                let wall = wall_at(way, e, &near, FREE * gap / r);
                let free = f32::from(wall >= FREE * gap / r);
                let t = s * wall * (1.0 + UNDER * under);
                let q = normalize(add(way, scale3(e, t)));
                let shared = smoothstep(0.12, 0.94, s);
                // At the edge of the colony it comes down to the rock
                let edge = 0.6 * smoothstep(0.1, 0.6, s) - 1.4 * smoothstep(0.6, 1.0, s);
                let lip = LIP_M * (-((t * r - LIP_AT_M) / LIP_WIDE_M).powi(2)).exp();
                let high = FLOOR_M + WALL_M * lerp(shared, edge, free) + lip
                    - MOUTH_M * (-(t * r / MOUTH_WIDE_M).powi(2)).exp()
                    - UNDER_M * under;
                m.push_vertex(
                    add(centre, scale3(q, reach(q) + high)),
                    [0.0; 3],
                    [FLESH + PLACES * s, 1.0],
                    [turn, t * r * MM_PER_M],
                    [own, free, 0.0, 1.0],
                );
            }
        }
        let n = sectors as u32;
        for ring in 0..=rings as u32 {
            for k in 0..n {
                let (a, b) = (base + ring * n + k, base + ring * n + (k + 1) % n);
                m.indices.extend([a, a + n, b + n]);
                if ring > 0 {
                    m.indices.extend([a, b + n, b]);
                }
            }
        }
    }
    smooth_normals(&mut m, centre);
    m
}

/// Two ways across `way` and each other.
pub(crate) fn across(way: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let side = normalize(cross(way, not_along(way)));
    (side, cross(way, side))
}

/// Ways of the polyps that can have a wall with polyp `i` within `most` of its mouth.
pub(crate) fn neighbours(ways: &[[f32; 3]], i: usize, most: f32) -> Vec<[f32; 3]> {
    let far = (NEAR * most).cos();
    let others = ways.iter().enumerate().filter(|&(j, _)| j != i);
    others
        .map(|(_, w)| *w)
        .filter(|w| dot(*w, ways[i]) > far)
        .collect()
}

/// How far it is from the mouth at `way` along `e` to the first wall, relative to the radius, at most `most`.
pub(crate) fn wall_at(way: [f32; 3], e: [f32; 3], near: &[[f32; 3]], most: f32) -> f32 {
    near.iter().fold(most, |t, w| {
        let along = dot(e, *w);
        if along > 1e-4 {
            t.min((1.0 - dot(way, *w)) / along)
        } else {
            t
        }
    })
}

/// Polyp `i` moved to the middle of the room it has, which evens out the gaps between them. Those at the
/// edge of the colony stay.
pub(crate) fn settled(ways: &[[f32; 3]], i: usize, r: f32, gap: f32) -> [f32; 3] {
    /// Directions in which the room is measured.
    const ROUND: usize = 24;
    let way = ways[i];
    let most = FREE * gap / r;
    let near = neighbours(ways, i, most);
    let (side, face) = across(way);
    let (mut middle, mut room) = ([0.0; 3], 0.0);
    for k in 0..ROUND {
        let (sin, cos) = (TAU * k as f32 / ROUND as f32).sin_cos();
        let e = add(scale3(side, cos), scale3(face, sin));
        let t = wall_at(way, e, &near, most);
        if t >= most {
            return way;
        }
        middle = add(middle, scale3(e, t * t * t / 3.0));
        room += 0.5 * t * t;
    }
    normalize(add(way, scale3(middle, 1.0 / room)))
}

/// Normals from the triangles around each vertex, and the triangles turned to face out.
pub(crate) fn smooth_normals(m: &mut ProcMesh, centre: [f32; 3]) {
    for t in m.indices.chunks_exact_mut(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.positions[i as usize]);
        let mut n = cross(sub(b, a), sub(c, a));
        if dot(n, sub(a, centre)) < 0.0 {
            t.swap(1, 2);
            n = scale3(n, -1.0);
        }
        for i in t {
            let sum = &mut m.normals[*i as usize];
            *sum = add(*sum, n);
        }
    }
    // Areas of triangles in square metres are too small for `normalize`
    const FROM_TINY: f32 = 1e6;
    for (n, p) in m.normals.iter_mut().zip(&m.positions) {
        *n = if dot(*n, *n) > 1e-24 {
            normalize(scale3(*n, FROM_TINY))
        } else {
            normalize(sub(*p, centre))
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proc_mesh::length;

    #[test]
    fn neighbours_meet_on_a_common_wall() {
        let polyp = |x: f32, z: f32| {
            let normal = normalize([x, 1.0, z]);
            Polyp {
                pos: scale3(normal, 0.04),
                normal,
                up: [1.0, 0.0, 0.0],
                tip: 0.0,
                light: 1.0,
                random: 0.5,
                flesh: 1.0,
                leads: false,
            }
        };
        let two = [polyp(-0.11, 0.0), polyp(0.11, 0.0)];
        for detail in [0, 1] {
            let m = brain_mesh([0.0; 3], &|_| 0.04, &two, 0.008, detail);
            m.validate().unwrap();
            let half = m.vertex_count() / 2;
            let (left, right) = m.positions.split_at(half);
            assert!(left.iter().all(|p| p[0] < 6e-4) && right.iter().all(|p| p[0] > -6e-4));
            // The wall between them is as high as it gets
            let top = m.positions.iter().map(|p| length(*p)).fold(0.0, f32::max);
            let on_wall = left.iter().filter(|p| p[0].abs() < 1e-5);
            let wall = on_wall.map(|p| length(*p)).fold(0.0, f32::max);
            assert!(top - wall < 1e-5 && wall > 0.042, "{wall} of {top}");
        }
    }
}
