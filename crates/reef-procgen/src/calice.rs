//! Calices of dead corals with polyps of some size: the cups with their septa, the thin walls that stand in them like
//! spokes, and the spongy columella in the middle. They are added to the mesh of the skeleton ([`crate::stony`]) and use
//! its vertex channels: no skin, and as light what comes into the cup.

use std::f32::consts::TAU;

use crate::brain::{across, neighbours, settled, smooth_normals, wall_at, FREE};
use crate::proc_mesh::{
    add, cross, dot, length, lerp, normalize, scale3, smoothstep, sub, ProcMesh,
};
use crate::stony::Polyp;
use reef_kernels::sdf_math::{hash3, hash_f32};

/// Shape of a calice. Places across it go from 0 in the middle to 1 on the wall; heights are in depths of the cup, 0 on
/// the wall and -1 on the floor.
pub struct Calice {
    /// Every other septum is a short one.
    pub septa: usize,
    /// Depth (m), for a calice in a tube in radii of it.
    pub depth: f32,
    /// Where vertices sit, from the middle out to the wall.
    rings: &'static [f32],
    /// From here out the floor rises to the wall.
    wall: f32,
    /// A long septum begins at the first place, `low` deep, and is as high as the wall at the second.
    long: [f32; 2],
    low: f32,
    /// Inner end of the short ones.
    short: f32,
    /// How far septa stand over the wall, and how ragged their edges are.
    exsert: f32,
    teeth: f32,
    /// Radius of the columella, its depth, and how rough it is.
    columella: f32,
    sunk: f32,
    rough: f32,
}

/// 24 septa, a broad and spongy columella, and a shallow cup.
pub const GONIOPORA: Calice = Calice {
    septa: 24,
    depth: 0.0009,
    rings: &[0.0, 0.25, 0.48, 0.74, 1.0],
    wall: 0.55,
    long: [0.30, 0.95],
    low: 0.75,
    short: 0.60,
    exsert: 0.10,
    teeth: 0.25,
    columella: 0.40,
    sunk: 0.60,
    rough: 0.35,
};

pub const FAVITES: Calice = Calice {
    septa: 48,
    depth: 0.0035,
    rings: &[0.0, 0.12, 0.24, 0.40, 0.56, 0.70, 0.82, 0.92, 1.0],
    wall: 0.62,
    long: [0.20, 0.90],
    low: 0.90,
    short: 0.72,
    exsert: 0.16,
    teeth: 0.10,
    columella: 0.22,
    sunk: 0.82,
    rough: 0.16,
};

/// Smooth septa that plunge near the middle; no columella.
pub const EUPHYLLIA: Calice = Calice {
    septa: 48,
    depth: 1.0,
    rings: &[0.0, 0.10, 0.22, 0.36, 0.52, 0.68, 0.82, 0.93, 1.0],
    wall: 0.58,
    long: [0.08, 0.62],
    low: 0.95,
    short: 0.66,
    exsert: 0.06,
    teeth: 0.015,
    columella: 0.0,
    sunk: 1.0,
    rough: 0.0,
};

pub const CAULASTREA: Calice = Calice {
    septa: 40,
    depth: 0.75,
    rings: FAVITES.rings,
    low: 0.85,
    exsert: 0.12,
    teeth: 0.07,
    ..FAVITES
};

/// Few septa with tall teeth.
pub const LOBOPHYLLIA: Calice = Calice {
    septa: 40,
    depth: 0.80,
    exsert: 0.16,
    teeth: 0.16,
    ..CAULASTREA
};

/// Thickness of skeleton between the dome and the floor of its cups (m), which hides the lumps of the dome.
const FLOOR_M: f32 = 0.0006;
/// The last ring goes on under the neighbours: how much further out, and how deep.
const UNDER: f32 = 0.08;
const UNDER_DEEP: f32 = 0.20;
/// The calice of a tube is so much smaller than its rim, and ends inside the wall.
const IN_TUBE: f32 = 0.95;
/// Tubes nearer to each other than this (radii) hold one polyp that divides, and have one calice.
const ONE: f32 = 1.4;
/// The long septa of such a one meet on a line between the two middles, this much shorter than the way between them.
const LINE: f32 = 0.8;
/// Triangles for the calices of a coral, from which they get half the septa.
const MANY: usize = 300_000;
/// Light that is left on the floor, and how much less of it between the septa.
const DEEP_LIGHT: f32 = 0.10;
const BETWEEN: f32 = 0.55;

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Between,
    Long,
    Short,
}

impl Calice {
    /// Whether `count` of them can have all their septa.
    fn is_fine(&self, count: usize) -> bool {
        count * 4 * self.septa * self.rings.len() < MANY
    }

    /// Height at place `s` on such a line. `random` is -1..1. `alone`: no neighbour shares the wall.
    fn height(&self, line: Line, s: f32, random: f32, alone: bool) -> f32 {
        let floor = smoothstep(self.wall, 1.0, s) - 1.0;
        let stands = |from: f32, full: f32, low: f32| {
            let out = smoothstep(0.55, 0.85, s);
            let wall = if alone {
                1.0
            } else {
                1.0 - smoothstep(0.90, 1.0, s)
            };
            let ragged = self.teeth * random * (1.0 - smoothstep(0.92, 1.0, s));
            let crest = low * (smoothstep(from, full, s) - 1.0) + self.exsert * out * wall + ragged;
            if s < from {
                floor
            } else {
                crest.max(floor)
            }
        };
        let h = match line {
            Line::Between => floor,
            Line::Long => stands(self.long[0], self.long[1], self.low),
            Line::Short => stands(self.short, 1.0, self.low * 0.6).min(0.6 * self.exsert),
        };
        if s < self.columella {
            h.max(self.rough * random - self.sunk)
        } else {
            h
        }
    }

    /// Add one. `wall` is how far it is to the wall at a turn (rad), and whether nothing is behind it; `put` is the
    /// place so far out at a turn and so high.
    fn push(
        &self,
        m: &mut ProcMesh,
        depth: f32,
        seed: u32,
        fine: bool,
        wall: &dyn Fn(f32) -> (f32, bool),
        put: &dyn Fn(f32, f32, f32) -> [f32; 3],
    ) {
        let septa = if fine { self.septa } else { self.septa / 2 };
        let sectors = 2 * septa;
        let walls: Vec<_> = (0..sectors)
            .map(|k| wall(TAU * k as f32 / sectors as f32))
            .collect();
        let base = m.vertex_count() as u32;
        let rings = self.rings.len();
        for ring in 0..=rings {
            let under = ring == rings;
            let s = self.rings[ring.min(rings - 1)];
            for (k, &(far, free)) in walls.iter().enumerate() {
                let line = match k % 4 {
                    0 => Line::Long,
                    2 => Line::Short,
                    _ => Line::Between,
                };
                let random = 2.0 * hash_f32(hash3(ring as i32, k as i32, 5, seed)) - 1.0;
                let h = self.height(line, s, random, free);
                let between = if line == Line::Between { BETWEEN } else { 1.0 };
                let shade = lerp(between, 1.0, smoothstep(0.80, 1.0, s));
                let light = shade * lerp(DEEP_LIGHT, 1.0, (h + 1.0).clamp(0.0, 1.0));
                let (out, h) = if under {
                    (
                        1.0 + if free { 0.0 } else { UNDER },
                        h.min(0.0) - UNDER_DEEP,
                    )
                } else {
                    (s, h)
                };
                m.push_vertex(
                    put(TAU * k as f32 / sectors as f32, out * far, h * depth),
                    [0.0; 3],
                    [0.0, light],
                    [0.0, 0.5 + 0.5 * random],
                    [0.0, 1.0, 1.0, 1.0],
                );
            }
        }
        let n = sectors as u32;
        for ring in 0..rings as u32 {
            for k in 0..n {
                let (a, b) = (base + ring * n + k, base + ring * n + (k + 1) % n);
                m.indices.extend([a, a + n, b + n]);
                if ring > 0 {
                    m.indices.extend([a, b + n, b]);
                }
            }
        }
    }
}

/// Calices side by side on a dome around `centre` that reaches `reach(way)` far in each direction. `gap` is the least
/// distance between two polyps.
pub fn on_dome(
    look: &Calice,
    centre: [f32; 3],
    reach: &dyn Fn([f32; 3]) -> f32,
    polyps: &[Polyp],
    gap: f32,
) -> ProcMesh {
    let mut ways: Vec<[f32; 3]> = (polyps.iter())
        .map(|p| normalize(sub(p.pos, centre)))
        .collect();
    for _ in 0..2 {
        ways = (0..ways.len())
            .map(|i| settled(&ways, i, reach(ways[i]), gap))
            .collect();
    }
    let mut m = ProcMesh::default();
    for (i, &way) in ways.iter().enumerate() {
        let r = reach(way);
        let (side, face) = across(way);
        let most = FREE * gap / r;
        let near = neighbours(&ways, i, most);
        let e = |turn: f32| add(scale3(side, turn.cos()), scale3(face, turn.sin()));
        let wall = |turn: f32| {
            let t = wall_at(way, e(turn), &near, most);
            if t < most {
                return (t, false);
            }
            // Where the dome is steep the same angle is a longer way
            let at = |t: f32| {
                let q = normalize(add(way, scale3(e(turn), t)));
                scale3(q, reach(q))
            };
            let far = (0..3).fold(t, |t, _| {
                let long = length(sub(at(t), scale3(way, r)));
                t * (FREE * gap / long).min(1.0)
            });
            (far, true)
        };
        let put = |turn: f32, t: f32, h: f32| {
            let q = normalize(add(way, scale3(e(turn), t)));
            add(centre, scale3(q, reach(q) + FLOOR_M + look.depth + h))
        };
        let seed = (polyps[i].random * 1e6) as u32;
        look.push(
            &mut m,
            look.depth,
            seed,
            look.is_fine(ways.len()),
            &wall,
            &put,
        );
    }
    smooth_normals(&mut m, centre);
    m
}

/// End of a tube: middle of the rim, way out and radius.
pub type Rim = ([f32; 3], [f32; 3], f32);

/// The other half of the polyp on each tube, while it divides.
fn twins(rims: &[Rim]) -> Vec<Option<usize>> {
    let gap = |i: usize, j: usize| length(sub(rims[j].0, rims[i].0)) / rims[i].2.min(rims[j].2);
    let nearest = |i: usize| {
        let others = (0..rims.len()).filter(|&j| j != i);
        let near = others.min_by(|&a, &b| gap(i, a).total_cmp(&gap(i, b)));
        near.filter(|&j| gap(i, j) < ONE)
    };
    let near: Vec<_> = (0..rims.len()).map(nearest).collect();
    (near.iter().enumerate())
        .map(|(i, j)| j.filter(|&j| near[j] == Some(i)))
        .collect()
}

/// Rims of a dead coral that grew from `foot`. The halves of a polyp grow away from each other at once; their calice
/// faces the mean way, and outwards.
pub fn dead_rims(rims: &[Rim], foot: [f32; 3]) -> Vec<Rim> {
    /// How much outwards counts against each of the two.
    const OUT: f32 = 0.5;
    let one = |(&(at, way, r), twin): (&Rim, Option<usize>)| {
        let Some(other) = twin.map(|j| rims[j]) else {
            return (at, way, r);
        };
        let out = normalize(sub(scale3(add(at, other.0), 0.5), foot));
        (at, normalize(add(add(way, other.1), scale3(out, OUT))), r)
    };
    rims.iter().zip(twins(rims)).map(one).collect()
}

/// A calice in the end of each tube. Two tubes of a polyp that divides share one; others that overlap meet on a
/// common wall.
pub fn in_tubes(look: &Calice, rims: &[Rim]) -> ProcMesh {
    let twins = twins(rims);
    let mut all = ProcMesh::default();
    let fine = look.is_fine(rims.len());
    for i in 0..rims.len() {
        let twin = twins[i];
        if twin.is_some_and(|j| j < i) {
            continue;
        }
        let m = match twin {
            Some(j) => in_two(look, [rims[i], rims[j]], i, fine),
            None => in_one(look, rims, i, fine),
        };
        all.append(&m);
    }
    all
}

fn in_one(look: &Calice, rims: &[Rim], i: usize, fine: bool) -> ProcMesh {
    let (at, way, r) = rims[i];
    let (side, face) = across(way);
    let e = |turn: f32| add(scale3(side, turn.cos()), scale3(face, turn.sin()));
    let wall = |turn: f32| {
        let way = e(turn);
        let others = rims.iter().enumerate().filter(|(j, _)| *j != i);
        let far = others.fold(r, |far, (_, o)| {
            let to = sub(o.0, at);
            let along = dot(way, to);
            if along > 1e-6 {
                far.min(0.5 * dot(to, to) / along)
            } else {
                far
            }
        });
        (IN_TUBE * far, far >= r)
    };
    let put = |turn: f32, out: f32, h: f32| add(at, add(scale3(e(turn), out), scale3(way, h)));
    let mut m = ProcMesh::default();
    look.push(&mut m, look.depth * r, seed_of(i), fine, &wall, &put);
    smooth_normals(&mut m, behind(at, way, r));
    m
}

/// The calice of a polyp that divides: its wall runs round both rims.
fn in_two(look: &Calice, rims: [Rim; 2], i: usize, fine: bool) -> ProcMesh {
    let [a, b] = rims;
    let middle = scale3(add(a.0, b.0), 0.5);
    let way = normalize(add(a.1, b.1));
    let half = scale3(sub(a.0, b.0), 0.5);
    let flat = sub(half, scale3(way, dot(half, way)));
    let side = if length(flat) > 1e-6 {
        normalize(flat)
    } else {
        across(way).0
    };
    let face = cross(way, side);
    let e = |turn: f32| add(scale3(side, turn.cos()), scale3(face, turn.sin()));
    // Where the way at this turn leaves the last of the two rims
    let edge = |turn: f32| {
        let out = e(turn);
        let leaves = |rim: &Rim| {
            let to = sub(rim.0, middle);
            let (along, r) = (dot(to, out), IN_TUBE * rim.2);
            let aside = dot(to, to) - along * along;
            let t = along + (r * r - aside).max(0.0).sqrt();
            let p = add(middle, scale3(out, t));
            // Onto the plane of this rim
            let up = dot(sub(rim.0, p), rim.1) / dot(way, rim.1).max(0.5);
            (t, add(p, scale3(way, up)))
        };
        let (a, b) = (leaves(&a), leaves(&b));
        if a.0 > b.0 {
            a.1
        } else {
            b.1
        }
    };
    let put = |turn: f32, out: f32, h: f32| {
        let inner = add(middle, scale3(half, LINE * turn.cos()));
        let p = add(inner, scale3(sub(edge(turn), inner), out));
        add(p, scale3(way, h))
    };
    let r = 0.5 * (a.2 + b.2);
    let mut m = ProcMesh::default();
    look.push(
        &mut m,
        look.depth * r,
        seed_of(i),
        fine,
        &|_| (1.0, true),
        &put,
    );
    smooth_normals(&mut m, behind(middle, way, r));
    m
}

fn seed_of(i: usize) -> u32 {
    hash3(i as i32, 3, 7, 1)
}

/// A point so far below a calice that all of it faces away from there.
fn behind(at: [f32; 3], way: [f32; 3], r: f32) -> [f32; 3] {
    sub(at, scale3(way, 40.0 * r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn septa_stand_over_the_floor_and_end_at_the_wall() {
        for look in [&GONIOPORA, &FAVITES, &EUPHYLLIA, &CAULASTREA, &LOBOPHYLLIA] {
            let middle = 0.5 * (look.long[0] + look.long[1]);
            let long = look.height(Line::Long, middle, 0.0, false);
            let floor = look.height(Line::Between, middle, 0.0, false);
            assert!(long > floor + 0.2, "{long} over {floor}");
            for line in [Line::Between, Line::Long, Line::Short] {
                assert!(look.height(line, 1.0, 1.0, false).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn halves_of_a_dividing_polyp_share_a_calice() {
        let up = [0.0, 1.0, 0.0];
        let two = |x: f32| [([-x, 0.0, 0.0], up, 0.01), ([x, 0.0, 0.0], up, 0.01)];
        let (one, parted) = (
            in_tubes(&EUPHYLLIA, &two(0.004)),
            in_tubes(&EUPHYLLIA, &two(0.008)),
        );
        for m in [&one, &parted] {
            m.validate().unwrap();
            let low = m.positions.iter().map(|p| p[1]).fold(0.0, f32::min);
            assert!((low + 0.01).abs() < 1e-3, "{low}");
            let wide = m.positions.iter().map(|p| p[0]).fold(0.0, f32::max);
            assert!(wide > 0.013 && wide < 0.018, "{wide}");
        }
        assert_eq!(2 * one.vertex_count(), parted.vertex_count());
        // Apart, each keeps to its side
        let (left, _) = parted.positions.split_at(one.vertex_count());
        assert!(left.iter().all(|p| p[0] < 0.008 * UNDER + 1e-5));
    }
}
