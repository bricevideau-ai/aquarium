//! One large fleshy polyp of a coral that grows in tubes (`reef_core::coral_tubes`): the plump,
//! lobed cushion of *Caulastrea*, the beaded ring of *Lobophyllia* and the crown of long tentacles of
//! *Euphyllia*.
//!
//! The shader (`large_polyp.gdshader`) works out where the flesh and the middle lines of the
//! tentacles lie, since both move, and a polyp that divides is drawn out into an oval. Vertex
//! channels: `uv` = (part, place along it 0..1), `uv2` = (turn 0..1, ring 0..1). Parts:
//! - [`FLESH`]: from the mouth over the disc and the rim down to the edge of the skirt; the position
//!   is that of a round one, 1 in radius;
//! - [`TENTACLE`]: `uv2` is where it stands on the disc, from the middle (0) to the rim (1). Positions
//!   and normals are (sideways, along, up) from its middle line at `uv.y` (mm);
//! - [`KNOB`]: the same for the ends, which have a colour of their own.
//!
//! Numbers and sizes of the tentacles are in [`LargePolyp`]. The proportions of their ends are by eye.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::proc_mesh::{add, cross, dot, normalize, scale3, sub, ProcMesh, GOLDEN_SHARE};

pub const FLESH: f32 = 0.0;
pub const TENTACLE: f32 = 1.0;
pub const KNOB: f32 = 2.0;

/// What the tentacles end in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// A small white point.
    Point,
    /// The same, over a rim whose flesh is covered with beads.
    BeadedPoint,
    /// A round knob, thicker than the tentacle.
    Knob,
    /// A cross-piece, bent like an anchor.
    Anchor,
    /// A stout C, bent in the plane across the tentacle.
    Crescent,
    /// Side branches, a knob on every end.
    Branches,
}

/// Sizes of a full-grown polyp (mm). The shader has the length of the tentacles too.
#[derive(Clone, Copy, Debug)]
pub struct LargePolyp {
    pub tentacles: usize,
    /// Rings they stand in.
    pub rings: usize,
    pub length: f32,
    /// Radius at the root and before the end.
    pub thick: [f32; 2],
    pub ending: Ending,
}

/// About 28 short tentacles between the disc and the rim (counted on a photograph by the owner of the
/// project).
pub const CAULASTREA: LargePolyp = LargePolyp {
    tentacles: 28,
    rings: 2,
    length: 5.5,
    thick: [0.62, 0.24],
    ending: Ending::Point,
};

/// Tentacles come out at night only, with white tips (Wild Singapore); number and length by eye.
pub const LOBOPHYLLIA: LargePolyp = LargePolyp {
    tentacles: 40,
    rings: 2,
    length: 9.0,
    thick: [0.85, 0.32],
    ending: Ending::BeadedPoint,
};

/// Long tubular tentacles with knob-like tips (Corals of the World), hardly wider than the tentacle in a
/// photograph of a dozen of them. Numbers and sizes by eye.
pub const TORCH: LargePolyp = LargePolyp {
    tentacles: 96,
    rings: 5,
    length: 42.0,
    thick: [2.0, 1.6],
    ending: Ending::Knob,
};

/// Tips shaped like an anchor or a T (Luzon et al. 2017): plump pads that nearly touch and hide the
/// tentacles below (as in a film of a grown one).
pub const HAMMER: LargePolyp = LargePolyp {
    tentacles: 108,
    rings: 5,
    length: 25.0,
    thick: [1.6, 1.25],
    ending: Ending::Anchor,
};

/// Tips like an anchor or a C (Western Australian Museum), which cover all below. Numbers and sizes by
/// eye.
pub const WALL_HAMMER: LargePolyp = LargePolyp {
    tentacles: 88,
    rings: 5,
    length: 13.0,
    thick: [1.7, 1.4],
    ending: Ending::Crescent,
};

/// Branching tentacles (Luzon et al. 2017): stout, with short twigs that end in small flat caps.
pub const FROGSPAWN: LargePolyp = LargePolyp {
    tentacles: 64,
    rings: 4,
    length: 25.0,
    thick: [2.2, 1.0],
    ending: Ending::Branches,
};

/// Ends of the tentacles, by eye. Pairs are the least, and how much more the largest has. Radii are relative to
/// that of the tentacle before its end.
mod ends {
    /// Radius of a small point, and of a knob.
    pub const POINT: f32 = 1.12;
    pub const KNOB: f32 = 1.25;
    /// Length of a flat cap against its width.
    pub const CAP_FLAT: f32 = 0.6;
    /// Anchor: half the length of the bar (mm), how far it bends down (1/mm), and half its thickness.
    pub const BAR_MM: [f32; 2] = [2.6, 2.0];
    pub const BENT: [f32; 2] = [0.04, 0.10];
    pub const PAD: [f32; 2] = [2.1, 0.4];
    /// Crescent: radius of the bow (mm), and half the angle it covers (rad).
    pub const BOW_MM: [f32; 2] = [3.3, 1.6];
    pub const ARC: [f32; 2] = [1.0, 0.7];
    /// Twigs: from where along the tentacle and over what part of it they stand, turn from one to the next (rad,
    /// about the golden angle), how much they rise, their length (mm), radius, and that of their caps against it.
    pub const TWIGS_FROM: f32 = 0.42;
    pub const TWIGS_OVER: f32 = 0.54;
    pub const TWIG_TURN: f32 = 2.4;
    pub const TWIG_RISE: f32 = 0.80;
    pub const TWIG_MM: [f32; 2] = [1.6, 3.0];
    pub const TWIG_R: f32 = 0.80;
    pub const TWIG_KNOB: f32 = 1.30;
}

/// One polyp. `detail`: 2 = seen close by, 0 = from afar.
pub fn large_polyp_mesh(shape: &LargePolyp, detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let beads = shape.ending == Ending::BeadedPoint;
    let lobed = beads || shape.ending == Ending::Point;
    // Vertices round the flesh, and from the mouth to the edge of the skirt
    let (sides, down) = match (lobed, detail) {
        // Fine enough for the beads
        (true, 2) if beads => (384, 104),
        (true, 1) if beads => (180, 50),
        (true, 2) => (192, 44),
        (true, 1) => (96, 22),
        (true, _) => (36, 11),
        (_, 2) => (72, 26),
        (_, 1) => (32, 13),
        _ => (16, 8),
    };
    for j in 0..=down {
        let v = j as f32 / down as f32;
        // The seam has two vertices, for the turn
        for i in 0..=sides {
            let turn = i as f32 / sides as f32;
            let (s, c) = (turn * TAU).sin_cos();
            m.push_vertex(
                [v * c, 0.0, v * s],
                [0.0, 1.0, 0.0],
                [FLESH, v],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    let row = sides as u32 + 1;
    for j in 0..down as u32 {
        for i in 0..sides as u32 {
            let a = j * row + i;
            m.indices
                .extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    // Rings hold tentacles by their girth
    const INNERMOST: f32 = 0.4;
    let girth = |k: usize| INNERMOST + k as f32 / (shape.rings.max(2) - 1) as f32;
    let all: f32 = (0..shape.rings).map(girth).sum();
    let mut left = shape.tentacles;
    for k in 0..shape.rings {
        let n = if k + 1 == shape.rings {
            left
        } else if lobed {
            shape.tentacles / shape.rings
        } else {
            (shape.tentacles as f32 * girth(k) / all).round() as usize
        };
        left -= n;
        let ring = k as f32 / (shape.rings - 1) as f32;
        for i in 0..n {
            // No two rings in step
            let turn = (i as f32 + 0.5 * (k % 2) as f32 + 0.13 * k as f32) / n as f32;
            tentacle(
                &mut m,
                shape,
                detail,
                [turn.fract(), ring],
                (i * 7 + k * 3) as u32,
            );
        }
    }
    m
}

/// A round tube along `line` (points with a radius), closed at the end; every vertex belongs to the
/// place `at(i)` along the tentacle, with its part.
fn tube(
    m: &mut ProcMesh,
    line: &[([f32; 3], f32)],
    around: usize,
    root: [f32; 2],
    at: impl Fn(usize) -> (f32, f32),
) {
    let base = m.vertex_count() as u32;
    let last = line.len() - 1;
    for (i, (p, r)) in line.iter().enumerate() {
        let way = normalize(sub(line[(i + 1).min(last)].0, line[i.saturating_sub(1)].0));
        let side = normalize(cross(
            way,
            if way[2].abs() < 0.8 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            },
        ));
        let up = cross(side, way);
        // How the girth changes tilts the skin
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(last)]);
        let l = dot(sub(b.0, a.0), sub(b.0, a.0)).sqrt().max(1e-4);
        let slope = ((a.1 - b.1) / l).clamp(-3.0, 3.0);
        let (part, s) = at(i);
        for k in 0..around {
            let (sin, cos) = (TAU * k as f32 / around as f32).sin_cos();
            let out = add(scale3(side, cos), scale3(up, sin));
            let n = if *r < 1e-4 {
                way
            } else {
                normalize(add(out, scale3(way, slope)))
            };
            m.push_vertex(add(*p, scale3(out, *r)), n, [part, s], root, [1.0; 4]);
        }
    }
    let n = around as u32;
    for i in 0..last as u32 {
        for k in 0..n {
            let k1 = (k + 1) % n;
            let q = |i: u32, k: u32| base + i * n + k;
            m.push_tri_oriented(q(i, k), q(i + 1, k), q(i + 1, k1));
            m.push_tri_oriented(q(i, k), q(i + 1, k1), q(i, k1));
        }
    }
}

/// Rings of a knob of radius `r` along `way` from `from`, on a stem of radius `stem`; `flat` times as
/// long as it is wide.
fn knob(
    from: [f32; 3],
    way: [f32; 3],
    stem: f32,
    r: f32,
    flat: f32,
    steps: usize,
) -> Vec<([f32; 3], f32)> {
    let start = (stem / r).min(0.95).asin();
    (0..=steps)
        .map(|i| {
            let a = start + (PI - start) * i as f32 / steps as f32;
            (
                add(from, scale3(way, flat * r * (start.cos() - a.cos()))),
                (r * a.sin()).max(0.0),
            )
        })
        .collect()
}

fn tentacle(m: &mut ProcMesh, shape: &LargePolyp, detail: usize, root: [f32; 2], seed: u32) {
    // Sides, rings along it, and rings of its knob
    let (around, along, round) = [(3, 4, 2), (5, 8, 4), (9, 16, 7)][detail];
    let [thick, thin] = shape.thick;
    let r = |s: f32| thick + (thin - thick) * s;
    let own = |k: u32| ((seed * 37 + k * 101) as f32 * GOLDEN_SHARE).fract();
    let mut line: Vec<([f32; 3], f32)> = (0..=along)
        .map(|i| ([0.0; 3], r(i as f32 / along as f32)))
        .collect();
    let stem = line.len();
    let place = |i: usize| {
        if i < stem {
            (TENTACLE, i as f32 / along as f32)
        } else {
            (KNOB, 1.0)
        }
    };
    let ahead = [0.0, 1.0, 0.0];
    match shape.ending {
        Ending::Point | Ending::BeadedPoint => {
            line.extend(knob([0.0; 3], ahead, thin, ends::POINT * thin, 1.0, round))
        }
        Ending::Knob => line.extend(knob([0.0; 3], ahead, thin, ends::KNOB * thin, 1.0, round)),
        Ending::Branches => line.extend(knob(
            [0.0; 3],
            ahead,
            thin,
            ends::KNOB * thin,
            ends::CAP_FLAT,
            round,
        )),
        Ending::Anchor | Ending::Crescent => {}
    }
    // The way of the middle line is not known here, only that it runs along +Y: spread it for the
    // frames, then take the spread out again
    let base = m.vertex_count();
    let long = shape.length;
    let spread: Vec<_> = line
        .iter()
        .enumerate()
        .map(|(i, (p, r))| (add(*p, [0.0, place(i).1 * long, 0.0]), *r))
        .collect();
    tube(m, &spread, around, root, place);
    match shape.ending {
        Ending::Anchor => {
            // Plump pads, some oval, some long and bent like an anchor
            let wide = ends::BAR_MM[0] + ends::BAR_MM[1] * own(1);
            let bent = ends::BENT[0] + ends::BENT[1] * own(3) * own(3);
            let steps = [4, 8, 14][detail];
            let bar: Vec<_> = (0..=steps)
                .map(|i| {
                    let a = -FRAC_PI_2 + PI * i as f32 / steps as f32;
                    let (x, end) = (a.sin(), a.cos().max(0.0));
                    let r = thin * (ends::PAD[0] + ends::PAD[1] * own(2)) * end.powf(0.6);
                    let x = (wide + 0.8 * thin) * x;
                    (
                        [x, long + 1.0 - bent * x * x, 0.10 * x * x * (own(2) - 0.5)],
                        r,
                    )
                })
                .collect();
            tube(m, &bar, around, root, |_| (KNOB, 1.0));
        }
        Ending::Crescent => {
            let bow = ends::BOW_MM[0] + ends::BOW_MM[1] * own(1);
            let half = ends::ARC[0] + ends::ARC[1] * own(3);
            let steps = [5, 9, 16][detail];
            let bar: Vec<_> = (0..=steps)
                .map(|i| {
                    let x = 2.0 * i as f32 / steps as f32 - 1.0;
                    let (s, c) = (half * x).sin_cos();
                    let end = (1.0 - x * x).max(0.0).powf(0.3);
                    let r = thin * (1.0 + 0.2 * own(2)) * end;
                    ([bow * s, long + 0.6, bow * (0.75 - c)], r)
                })
                .collect();
            tube(m, &bar, around, root, |_| (KNOB, 1.0));
        }
        Ending::Branches => {
            let n = if detail == 0 {
                3
            } else {
                // Four to six
                4 + (own(3) * 2.99) as u32
            };
            for k in 0..n {
                // More of them near the end, to every side
                let s = ends::TWIGS_FROM
                    + ends::TWIGS_OVER * ((k as f32 + 0.8 * own(4 + k)) / n as f32).sqrt();
                let (sin, cos) = (ends::TWIG_TURN * k as f32 + TAU * own(9)).sin_cos();
                let way = normalize([cos, ends::TWIG_RISE, sin]);
                let at = |l: f32| add([0.0, s * long, 0.0], scale3(way, l));
                let l = r(s) + ends::TWIG_MM[0] + ends::TWIG_MM[1] * own(14 + k);
                let tip = ends::TWIG_R * thin;
                // They leave the tentacle in a wide foot
                let mut twig = vec![
                    (at(0.0), 1.7 * thin),
                    (at(0.45 * l), 1.05 * thin),
                    (at(l), tip),
                ];
                let foot = twig.len();
                twig.extend(knob(
                    at(l),
                    way,
                    tip,
                    ends::TWIG_KNOB * tip,
                    ends::CAP_FLAT,
                    round,
                ));
                tube(m, &twig, around, root, |i| {
                    (if i < foot { TENTACLE } else { KNOB }, s)
                });
            }
        }
        _ => {}
    }
    for i in base..m.vertex_count() {
        m.positions[i][1] -= m.uvs[i][1] * long;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_polyps_are_sound_and_the_far_ones_light() {
        for shape in [CAULASTREA, LOBOPHYLLIA, TORCH, HAMMER, FROGSPAWN] {
            for (detail, most) in [(0, 9_000), (1, 33_000), (2, 110_000)] {
                let m = large_polyp_mesh(&shape, detail);
                m.validate().unwrap();
                let tris = m.indices.len() / 3;
                assert!(tris < most, "{shape:?} {detail}: {tris}");
                let mut roots: Vec<[u32; 2]> = (0..m.vertex_count())
                    .filter(|&i| m.uvs[i][0] == TENTACLE)
                    .map(|i| m.uv2s[i].map(f32::to_bits))
                    .collect();
                roots.sort();
                roots.dedup();
                assert_eq!(roots.len(), shape.tentacles);
                // What belongs to a tentacle stays near its middle line
                let far = (0..m.vertex_count()).filter(|&i| m.uvs[i][0] > 0.5);
                let far = far.map(|i| dot(m.positions[i], m.positions[i]).sqrt());
                assert!(far.fold(0.0, f32::max) < 10.0);
            }
        }
    }
}
