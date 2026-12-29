//! Render mesh of a head of a mat-forming coral (`reef_core::mat_coral`): its fleshy stalk with a
//! domed crown, or a pad of crust, and where the polyps sit on it. The polyps themselves are drawn
//! per species, see [`crate::polyp`].
//!
//! Vertex channels: `uv` = ([`PART_STALK`], height 0..1), `uv2` = (angle / turn, 0).
//!
//! Counts, sizes and proportions that can be compared with a living one have a name. The numbers left in
//! the formulas draw its curves and set how much one part differs from the next, all by eye.

use std::f32::consts::TAU;

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::proc_mesh::{
    add, bow, cross, dot, length, lerp, normalize, not_along, scale3, smoothstep, sub, uphill,
    ProcMesh, GOLDEN_ANGLE, GOLDEN_TURN,
};

/// Parts of a polyp are numbered below this.
pub const PART_STALK: f32 = 4.0;

/// Place of the knee of a stalk, that leaves the rock at a right angle and turns to the light, along it.
pub(crate) const KNEE: f32 = 0.45;
/// A foot this near to rock stands on it, others on glass (m).
pub(crate) const ON_ROCK_M: f32 = 0.010;

/// The stalk and crown, by eye.
mod head {
    /// How deep the foot sits in rock, and on glass (m).
    pub const SUNK_M: f32 = 0.010;
    pub const ON_GLASS_M: f32 = 0.0005;
    /// A stalk that bends less than this (area between its two legs, in squares of its length) is straight.
    pub const STRAIGHT: f32 = 0.02;
    /// Height of the dome of the crown, in radii of the stalk.
    pub const DOME: f32 = 0.95;
    /// Share of the rings that go to the stalk, and to the dome.
    pub const STALK: f32 = 0.62;
    pub const REST: f32 = 0.38;
    /// How much wider the stalk is where it meets the rock.
    pub const FOOT: f32 = 0.32;
    /// Height on the drawing at the top of the dome, where 1 is the end of the stalk.
    pub const HIGH: f32 = 1.25;
    /// Polyps reach from the top of the dome down to this angle (rad), a little under its rim.
    pub const POLAR: f32 = 1.72;
    /// They are rooted in the skin, at this share of its distance from the middle.
    pub const ROOT: f32 = 0.96;
    /// Size of the polyps in the middle and at the rim, where the young ones are.
    pub const SIZES: [f32; 2] = [1.05, 0.72];
}

/// The pads of crust, by eye.
mod crust {
    /// Sides and rings of a pad, and of one that is mostly hidden below its only polyp.
    pub const GRID: (usize, usize) = (30, 11);
    pub const GRID_OF_ONE: (usize, usize) = (16, 6);
    /// How much of the way it was going a pad keeps against the way out of the rock.
    pub const KEEPS: f32 = 0.6;
    /// Steps onto the rock, how much of the distance each covers, and at most (m).
    pub const STEPS: usize = 6;
    pub const COVERS: f32 = 0.6;
    pub const STEP_M: f32 = 0.002;
    /// Power that brings the rings closer together at the rim.
    pub const RINGS: f32 = 0.8;
    /// How much the skin is shaded as if it were as even as the rock.
    pub const SMOOTH: f32 = 0.4;
    /// Polyps stand up to here, on the way from the middle (0) to the rim (1).
    pub const OUT_TO: f32 = 0.90;
    /// How much they look up, against straight off the crust.
    pub const TO_LIGHT: f32 = 0.45;
    /// How deep they are rooted (m).
    pub const ROOT_M: f32 = 0.0004;
    /// Size of the polyps in the middle and at the rim, where the young ones are.
    pub const SIZES: [f32; 2] = [1.05, 0.78];
}

pub struct HeadShape {
    pub seed: u32,
    pub anchor: [f32; 3],
    /// Way off the rock, and way the crown looks.
    pub normal: [f32; 3],
    pub axis: [f32; 3],
    /// Radius and length of the stalk (m).
    pub radius: f32,
    pub length: f32,
    /// Radius of the crown relative to the stalk.
    pub crown: f32,
    pub polyps: usize,
    /// Size of its polyps relative to full-grown ones.
    pub size: f32,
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
pub(crate) fn frame(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let u = normalize(cross(not_along(n), n));
    (u, cross(n, u))
}

/// Skin of the stalk and its domed crown, and the polyps on it. `rock` is the distance to the rock
/// (m), in which the foot is sunk.
pub fn head_mesh(shape: &HeadShape, rock: &dyn Fn([f32; 3]) -> f32) -> (ProcMesh, Vec<Polyp>) {
    const SIDES: usize = 26;
    const RINGS: usize = 26;
    let (r0, l) = (shape.radius, shape.length);
    let rand = |k: i32| hash_f32(hash3(k, 17, 5, shape.seed));
    // The stalk leaves the rock at a right angle and turns to the light
    // Its end lies well inside the rock, whose drawn surface is pitted; not so on glass
    let deep = if rock(shape.anchor).abs() < ON_ROCK_M {
        head::SUNK_M
    } else {
        head::ON_GLASS_M
    };
    let foot = add(shape.anchor, scale3(shape.normal, -deep));
    let knee = add(shape.anchor, scale3(shape.normal, KNEE * l));
    let top = add(shape.anchor, scale3(shape.axis, l));
    let centre = |t: f32| bow(foot, knee, top, t);
    let way = |t: f32| {
        normalize(add(
            scale3(sub(knee, foot), 1.0 - t),
            scale3(sub(top, knee), t),
        ))
    };
    // The stalk bends in one plane: the way square to that plane serves its whole length, so that
    // the skin does not twist
    let across = {
        let c = cross(sub(knee, foot), sub(top, knee));
        if length(c) > head::STRAIGHT * l * l {
            normalize(c)
        } else {
            frame(way(0.5)).0
        }
    };
    // Crown: a dome wider than the stalk
    let (crown_r, crown_h) = (shape.crown * r0, head::DOME * r0);
    // Along the profile: up the stalk to s = `STALK`, then over the dome
    let profile = |s: f32| -> (f32, f32, f32) {
        if s < head::STALK {
            let t = s / head::STALK;
            let flare = (shape.crown - 1.0) * smoothstep(0.55, 1.0, t);
            (t, r0 * (1.0 + flare - 0.06 * (t * 5.0).sin()), 0.0)
        } else {
            let a = (s - head::STALK) / head::REST * 0.25 * TAU;
            (1.0, crown_r * a.cos(), crown_h * a.sin())
        }
    };
    let point = |s: f32, turn: f32| -> [f32; 3] {
        let (t, r, up) = profile(s);
        let n = way(t);
        let v = normalize(cross(n, across));
        let u = cross(v, n);
        let a = turn * TAU;
        // Soft folds that run up the stalk, and lumps
        let folds = 0.035 * (5.0 * a + TAU * rand(1)).sin()
            + 0.025 * (9.0 * a + 4.0 * s + TAU * rand(2)).sin()
            + 0.03 * (2.0 * a + 7.0 * s + TAU * rand(3)).sin();
        let r = r * (1.0 + folds);
        let at = |r: f32| {
            let side = add(scale3(u, r * a.cos()), scale3(v, r * a.sin()));
            add(add(centre(t), scale3(n, up)), side)
        };
        // It widens where it meets the rock
        let grip = 1.0 - smoothstep(-0.002, 0.007, rock(at(r)));
        at(r * (1.0 + head::FOOT * grip * (1.0 - smoothstep(0.3, 0.6, t))))
    };
    let mut m = ProcMesh::default();
    for i in 0..=RINGS {
        let s = (i as f32 / RINGS as f32).min(0.9995);
        for j in 0..=SIDES {
            let turn = j as f32 / SIDES as f32;
            let p = point(s, turn);
            // Step along and round it for the slope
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
            let h = (profile(s).0 + 0.25 * profile(s).2 / crown_h).min(head::HIGH);
            m.push_vertex(p, n, [PART_STALK, h / head::HIGH], [turn, 0.0], [1.0; 4]);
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
            let polar = head::POLAR * f + 0.08 * (r(1) - 0.5);
            let turn = i as f32 * GOLDEN_ANGLE + 0.35 * (r(2) - 0.5);
            let side = add(scale3(u, turn.cos()), scale3(v, turn.sin()));
            let (sin, cos) = polar.sin_cos();
            let on = add(
                add(top, scale3(up, crown_h * cos.max(-0.35) * head::ROOT)),
                scale3(side, crown_r * sin * head::ROOT),
            );
            // The outer ones lean out, and look up a little
            let look = normalize(add(
                add(scale3(up, cos + 0.22), scale3(side, sin)),
                [0.0, 0.10 + 0.12 * (r(3) - 0.5), 0.0],
            ));
            Polyp {
                pos: on,
                normal: look,
                size: shape.size
                    * lerp(head::SIZES[0], head::SIZES[1], f.powi(3))
                    * (0.86 + 0.24 * r(4)),
                height: (0.92 + 0.08 * cos).clamp(0.8, 1.0),
                random: r(5),
            }
        })
        .collect();
    (m, polyps)
}

/// A pad of crust `shape.length` thick and `shape.radius` wide that follows the rock, and the polyps
/// on it. Its thin rim ends inside the rock or the next pad, so that pads make one lumpy skin.
/// `rock` is the distance to the rock (m); on glass (far from any rock) the pad is flat.
pub fn crust_mesh(shape: &HeadShape, rock: &dyn Fn([f32; 3]) -> f32) -> (ProcMesh, Vec<Polyp>) {
    let (sides, rings) = if shape.polyps == 1 {
        crust::GRID_OF_ONE
    } else {
        crust::GRID
    };
    let rand = |k: i32| hash_f32(hash3(k, 23, 7, shape.seed));
    let on_rock = rock(shape.anchor).abs() < ON_ROCK_M;
    let (u, v) = frame(shape.normal);
    // The rim is not round: where `turn` points, relative to `radius`
    let rim = |turn: f32| {
        let a = turn * TAU;
        1.0 + 0.10 * (2.0 * a + TAU * rand(1)).sin()
            + 0.07 * (3.0 * a + TAU * rand(2)).sin()
            + 0.04 * (7.0 * a + TAU * rand(3)).sin()
    };
    // The way out of the rock, skimming over its finest pits; `was` where there is none
    let out_of = |p: [f32; 3], was: [f32; 3]| -> [f32; 3] {
        let g = uphill(rock, p);
        if length(g) < 1e-7 {
            return was;
        }
        normalize(add(normalize(g), scale3(was, crust::KEEPS)))
    };
    let onto = |mut p: [f32; 3], n: [f32; 3]| {
        // The distance to a rough rock grows up to twice as fast as the way
        for _ in 0..crust::STEPS {
            let step = (crust::COVERS * rock(p)).clamp(-crust::STEP_M, crust::STEP_M);
            p = sub(p, scale3(n, step));
        }
        p
    };
    // Rings lie closer at the rim, where it curves down
    let ring = |i: usize| (i as f32 / rings as f32).powf(crust::RINGS);
    // Creep outwards from the middle along the rock, whichever way it turns
    let w = sides + 1;
    let mut ground = vec![([0.0; 3], shape.normal); (rings + 1) * w];
    let middle = if on_rock {
        (
            onto(shape.anchor, shape.normal),
            out_of(shape.anchor, shape.normal),
        )
    } else {
        (shape.anchor, shape.normal)
    };
    for j in 0..w {
        ground[j] = middle;
        let turn = (j % sides) as f32 / sides as f32;
        let (sin, cos) = (turn * TAU).sin_cos();
        let mut way = add(scale3(u, cos), scale3(v, sin));
        let (mut p, mut n) = middle;
        for i in 1..=rings {
            let step = 0.5 * (ring(i) - ring(i - 1)) * rim(turn) * shape.radius;
            for _ in 0..2 {
                if on_rock {
                    way = normalize(sub(way, scale3(n, dot(way, n))));
                }
                p = add(p, scale3(way, step));
                if on_rock {
                    n = out_of(p, n);
                    p = onto(p, n);
                }
            }
            ground[i * w + j] = (p, n);
        }
    }
    // Thick in the middle, gone at the rim
    let thick = |f: f32, turn: f32| -> f32 {
        let a = turn * TAU;
        let lumps = 0.12 * (5.0 * f + 2.0 * a + TAU * rand(4)).sin()
            + 0.10 * (9.0 * f - 3.0 * a + TAU * rand(5)).sin();
        shape.length * ((1.0 - f.powi(4)).max(0.0).sqrt() * (1.0 + lumps * f) - 0.30 * f.powi(6))
    };

    let mut m = ProcMesh::default();
    for i in 0..=rings {
        let f = ring(i);
        for j in 0..w {
            let turn = j as f32 / sides as f32;
            let (p, n) = ground[i * w + j];
            let p = add(p, scale3(n, thick(f, turn)));
            m.push_vertex(p, n, [PART_STALK, 1.0 - f], [turn, 0.0], [1.0; 4]);
        }
    }
    for i in 1..=rings {
        for j in 0..w {
            let at = |i: usize, j: usize| m.positions[i * w + j % sides];
            let dr = sub(at((i + 1).min(rings), j), at(i - 1, j));
            let dt = sub(at(i, j + 1), at(i, j + sides - 1));
            let n = normalize(cross(dr, dt));
            let up = ground[i * w + j].1;
            // Where the rock folds it onto itself, the way out of the rock
            m.normals[i * w + j] = normalize(add(n, scale3(up, crust::SMOOTH)));
            if dot(n, up) < 0.0 {
                m.normals[i * w + j] = up;
            }
        }
    }
    for i in 0..rings as u32 {
        for j in 0..sides as u32 {
            let w = w as u32;
            let q = i * w + j;
            m.push_tri_oriented(q, q + 1, q + w + 1);
            m.push_tri_oriented(q, q + w + 1, q + w);
        }
    }

    let count = shape.polyps.max(1);
    let polyps = (0..count)
        .map(|i| {
            let r = |k: i32| hash_f32(hash3(i as i32, k, 57, shape.seed));
            let f = crust::OUT_TO * ((i as f32 + 0.5) / count as f32).sqrt();
            let turn = (i as f32 * GOLDEN_TURN + 0.05 * (r(1) - 0.5) + rand(6)).fract();
            let f = (f + 0.07 * (r(2) - 0.5)).clamp(0.02, 0.92);
            // A single one stands in the middle
            let f = if count == 1 { 0.02 } else { f };
            // Between the four vertices around it
            let (a, b) = (
                f.powf(1.0 / crust::RINGS) * rings as f32,
                turn * sides as f32,
            );
            let (i, j) = ((a as usize).min(rings - 1), (b as usize).min(sides - 1));
            let (a, b) = (a - i as f32, b - j as f32);
            let mix = |of: &[[f32; 3]]| {
                let q = i * w + j;
                let row = |q: usize| add(scale3(of[q], 1.0 - b), scale3(of[q + 1], b));
                add(scale3(row(q), 1.0 - a), scale3(row(q + w), a))
            };
            let up = normalize(mix(&m.normals));
            // Off the crust and up to the light, no two alike
            let look = normalize(add(
                add(up, [0.0, crust::TO_LIGHT, 0.0]),
                [0.30 * (r(3) - 0.5), 0.0, 0.30 * (r(4) - 0.5)],
            ));
            let look = if count == 1 {
                let aside = [0.12 * (r(3) - 0.5), 0.0, 0.12 * (r(4) - 0.5)];
                normalize(add(shape.axis, aside))
            } else {
                look
            };
            Polyp {
                pos: sub(mix(&m.positions), scale3(up, crust::ROOT_M)),
                normal: look,
                // The young ones stand at the rim
                size: if count == 1 {
                    shape.size * (0.95 + 0.12 * r(5))
                } else {
                    lerp(crust::SIZES[0], crust::SIZES[1], f * f) * (0.80 + 0.36 * r(5))
                },
                height: 1.0,
                random: r(6),
            }
        })
        .collect();
    (m, polyps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crust_hugs_the_rock_with_polyps_on_it() {
        let shape = HeadShape {
            seed: 5,
            anchor: [0.0, 0.1, 0.0],
            normal: [0.0, 1.0, 0.0],
            axis: [0.0, 1.0, 0.0],
            radius: 0.0115,
            length: 0.0025,
            crown: 1.0,
            polyps: 26,
            size: 1.0,
        };
        // A boulder, and the back glass
        let ball = |p: [f32; 3]| length(sub(p, [0.0, 0.05, 0.0])) - 0.05;
        let glass = |_: [f32; 3]| 1.0;
        let rocks: [&dyn Fn([f32; 3]) -> f32; 2] = [&ball, &glass];
        for (k, rock) in rocks.into_iter().enumerate() {
            let (m, polyps) = crust_mesh(&shape, rock);
            m.validate().unwrap();
            let above = |p: [f32; 3]| if k == 0 { ball(p) } else { p[1] - 0.1 };
            for p in &m.positions {
                assert!((-0.0012..0.0034).contains(&above(*p)), "{}", above(*p));
            }
            // The rim is sunk, so that no edge shows
            let n = m.vertex_count();
            assert!(m.positions[n - 31..].iter().all(|p| above(*p) < 0.0));
            assert_eq!(polyps.len(), 26);
            for (i, a) in polyps.iter().enumerate() {
                assert!((0.0005..0.0034).contains(&above(a.pos)), "{}", above(a.pos));
                for b in &polyps[..i] {
                    assert!(length(sub(a.pos, b.pos)) > 0.0012);
                }
            }
        }
    }

    #[test]
    fn a_leaning_stalk_is_not_twisted() {
        for k in 0..12 {
            let lean = 0.13 * k as f32;
            let shape = HeadShape {
                seed: 3 + k,
                anchor: [0.0; 3],
                normal: [lean.sin(), lean.cos(), 0.0],
                axis: normalize([0.25 * lean.sin(), 1.0, 0.1]),
                radius: 0.006,
                length: 0.022,
                crown: 1.45,
                polyps: 10,
                size: 1.0,
            };
            let flat = |p: [f32; 3]| dot(p, shape.normal);
            let (m, _) = head_mesh(&shape, &flat);
            // From ring to ring the skin goes on along the stalk, not around it
            for (i, p) in m.positions.iter().enumerate().take(27 * 16) {
                let step = length(sub(m.positions[i + 27], *p));
                assert!(step < 0.0045, "lean {lean}, vertex {i}: {step}");
            }
        }
    }

    #[test]
    fn a_head_stands_on_the_rock_under_a_crown_of_polyps() {
        let shape = HeadShape {
            seed: 9,
            anchor: [0.1, 0.2, 0.1],
            normal: normalize([0.5, 0.8, 0.0]),
            axis: normalize([0.2, 1.0, 0.0]),
            radius: 0.006,
            length: 0.022,
            crown: 1.45,
            polyps: 50,
            size: 1.0,
        };
        let flat = |p: [f32; 3]| dot(sub(p, shape.anchor), shape.normal);
        let (m, polyps) = head_mesh(&shape, &flat);
        m.validate().unwrap();
        assert_eq!(polyps.len(), 50);
        let (lo, hi) = m.bounds();
        assert!(hi[1] - 0.2 > 0.022 && hi[1] - 0.2 < 0.035, "{hi:?}");
        assert!(lo[1] > 0.185, "{lo:?}");
        for p in m.positions.iter().take(27) {
            assert!(flat(*p) < -0.003, "rim at {}", flat(*p));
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
}
