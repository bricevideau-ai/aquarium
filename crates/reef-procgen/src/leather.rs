//! Leather corals: a fleshy stalk under a folded cap (*Sarcophyton*), under upright lobes and ridges
//! (*Lobophytum*), under a bush of long fingers (*Sinularia flexibilis*), or under the limbs of a
//! small tree (other *Sinularia*).
//!
//! [`body`] gives the shape as thick lines and plates. The simulation takes the drag on the water
//! and what stands in the way of animals from it, and [`leather_mesh`] melts it into one skin (as
//! [`crate::stony`] does) and strews the polyps over it. [`polyp_mesh`] is one of these.
//!
//! Sizes: colonies of *Sarcophyton* 5 to 12 cm high on stalks of 15 to 60 mm, folds from one at
//! the rim to seven, 25 to 70 mm high, polyps 0.8 to 1.6 mm apart at the rim and 1.5 to 4.8 mm in
//! the middle (Verseveldt & Benayahu 1978, preserved colonies); the cap about 5 mm thick (ScienceAsia
//! 49, 2023). *Lobophytum pauciflorum* 45 mm high (Coral Trait Database). No sizes of the living polyps, nor
//! of the lobes and fingers, have been found; they are set by eye, as keepers describe them.
//!
//! Vertex channels of the skin: `uv` = ([`PART_SKIN`], height 0..1), `uv2` = (how much of a polyp-bearing
//! place it is 0..1, light reaching it between the lobes 0..1). Of a polyp, in millimetres with the
//! mouth towards +Y: `uv` = (part, place along it 0..1), `uv2` = (angle / turn, place across an arm
//! -1..1); the shader works out where the vertices of an arm are.
//!
//! Counts, sizes and proportions that can be compared with a colony have a name. The numbers left in the
//! formulas draw its curves and set how much one part differs from the next, all by eye.

use std::f32::consts::{PI, TAU};

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::aquascape::SplitMix64;
use crate::mat_coral::{frame, Polyp, KNEE};
use crate::proc_mesh::{
    add, bow, cross, dot, length, lerp, normalize, scale3, smoothstep, sub, uphill, ProcMesh,
    GOLDEN_ANGLE,
};
use crate::stony::{self, crossings, distance_grid, join, ColonyShape, Look, Seats, Stem};

pub const PART_BODY: f32 = 0.0;
pub const PART_DISC: f32 = 1.0;
pub const PART_ARM: f32 = 2.0;
pub const PART_SKIN: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leather {
    /// One broad cap that folds as it grows.
    Cap,
    /// Thick upright fingers and ridges on a low body.
    Lobes,
    /// Long, limp, forked fingers.
    Fingers,
    /// Smooth limbs that fan out of a short trunk and fork into knobbly branchlets.
    Tree,
}

impl Leather {
    /// How far a colony whose crown has the radius `crown` stands above its stalk (m).
    pub fn rise_m(self, crown: f32) -> f32 {
        match self {
            Leather::Cap => 0.0,
            Leather::Lobes => lobes::RISE_M + lobes::RISE * crown,
            Leather::Fingers => fingers::RISE * crown,
            Leather::Tree => crown,
        }
    }

    /// Length of an open polyp (mm), its body with the arms, as `*_polyp` in the shaders has it.
    pub fn polyp_mm(self) -> f32 {
        match self {
            Leather::Cap => 14.0,
            Leather::Lobes => 3.8,
            Leather::Fingers => 2.2,
            Leather::Tree => 2.4,
        }
    }

    /// Least way between polyps (m).
    fn gap_m(self) -> f32 {
        match self {
            Leather::Cap => 0.0016,
            Leather::Lobes => 0.0019,
            Leather::Fingers => 0.00095,
            Leather::Tree => 0.00105,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LeatherShape {
    pub kind: Leather,
    pub seed: u32,
    pub anchor: [f32; 3],
    /// Way off the rock, and way the crown looks.
    pub normal: [f32; 3],
    pub axis: [f32; 3],
    /// Radius and length of the stalk, radius of the crown (m).
    pub radius: f32,
    pub length: f32,
    pub crown: f32,
}

/// A point with the radius or half the thickness there (m).
type Node = ([f32; 3], f32);

/// A colony as lines and plates.
#[derive(Clone, Debug, Default)]
pub struct Body {
    /// The stalk first.
    pub stems: Vec<Vec<Node>>,
    pub sheet: Vec<[Node; 3]>,
}

impl Body {
    /// Balls that fill it, for animals to keep clear of.
    pub fn balls(&self) -> Vec<Node> {
        /// A ball is left out if its middle is nearer to that of another than this, in radii of the larger.
        const APART: f32 = 0.7;
        /// Radius of the balls in a plate (m).
        const PLATE_R_M: f32 = 0.006;
        let mut all: Vec<Node> = Vec::new();
        let mut put = |q: [f32; 3], r: f32| {
            if all
                .iter()
                .all(|(p, s)| length(sub(*p, q)) > APART * s.max(r))
            {
                all.push((q, r));
            }
        };
        for w in self.stems.iter().flat_map(|s| s.windows(2)) {
            put(w[0].0, w[0].1);
            put(w[1].0, w[1].1);
        }
        for t in &self.sheet {
            let q = scale3(add(add(t[0].0, t[1].0), t[2].0), 1.0 / 3.0);
            put(q, PLATE_R_M);
        }
        all
    }
}

const CM2_PER_M2: f32 = 1e4;

/// The stalk, in parts of its radius unless noted (by eye).
mod stalk {
    /// How deep the foot sits in the rock (m).
    pub const SUNK_M: f32 = 0.004;
    /// Its radius halfway up, and what is added at the foot and under the crown.
    pub const WAIST: f32 = 0.92;
    pub const FOOT: f32 = 0.30;
    pub const FLARE_CAP: f32 = 0.30;
    pub const FLARE_LOBES: f32 = 0.25;
    pub const FLARE_OTHERS: f32 = 0.10;
}

/// The cap of *Sarcophyton*, and the cushion of *Lobophytum* (by eye, but for the thickness and the number
/// of folds: see the sizes at the top).
mod cap {
    /// Folds develop as the crown grows between these radii (m).
    pub const SMALL_M: f32 = 0.015;
    pub const LARGE_M: f32 = 0.060;
    /// Height of the folds relative to the radius of the crown: on a small cap, what a large one has more,
    /// and on the cushion.
    pub const FOLDED: f32 = 0.05;
    pub const FOLDED_MORE: f32 = 0.13;
    pub const CUSHION_FOLDED: f32 = 0.05;
    /// Folds round the rim of a small cap or a cushion, how many more a large cap has, and how much
    /// colonies differ.
    pub const FOLDS: f32 = 5.0;
    pub const FOLDS_MORE: f32 = 4.0;
    pub const FOLDS_VARY: f32 = 2.0;
    /// Half the thickness in the middle and at the rim (m).
    pub const HALF_M: [f32; 2] = [0.0034, 0.0021];
    pub const CUSHION_HALF_M: [f32; 2] = [0.0065, 0.0050];
    /// How far the rim of the cushion lies below its middle, relative to its radius.
    pub const CUSHION_DOME: f32 = 0.30;
}

/// *Sinularia flexibilis* (by eye). Lengths relative to the radius of the crown unless noted.
mod fingers {
    /// Height of the bush.
    pub const RISE: f32 = 1.5;
    /// Limbs: number on the smallest colony, how many more per metre of radius, and the limits.
    pub const LIMBS: f32 = 3.0;
    pub const LIMBS_PER_M: f32 = 90.0;
    pub const LIMBS_RANGE: [f32; 2] = [4.0, 12.0];
    pub const LIMB_REACH: f32 = 0.62;
    /// Fingers on each limb: the least, and how many more per metre of radius; from where along it.
    pub const PER_LIMB: i32 = 6;
    pub const PER_LIMB_AND_M: f32 = 40.0;
    pub const FROM: f32 = 0.38;
    /// Radius of a finger, and its limits (m).
    pub const R: f32 = 0.055;
    pub const R_RANGE_M: [f32; 2] = [0.0017, 0.0029];
    /// Length of the shortest finger and how much longer the longest is, relative to the height.
    pub const LONG: [f32; 2] = [0.38, 0.30];
    /// Share of the fingers that fork, and length of the fork relative to the finger.
    pub const FORKED: f32 = 0.55;
    pub const FORK_LONG: f32 = 0.55;
}

/// The tree-like *Sinularia* (by eye). Lengths relative to the radius of the crown unless noted.
mod tree {
    /// Limbs: number on the smallest colony, how many more per metre of radius, and the limits.
    pub const LIMBS: f32 = 5.0;
    pub const LIMBS_PER_M: f32 = 100.0;
    pub const LIMBS_RANGE: [f32; 2] = [5.0, 15.0];
    pub const LIMB_LONG: f32 = 0.90;
    /// Radius of a limb relative to the stalk, and its limits (m).
    pub const LIMB_R: f32 = 0.20;
    pub const LIMB_R_RANGE_M: [f32; 2] = [0.0017, 0.0036];
    /// Way between side branches, and the least (m).
    pub const EVERY: f32 = 0.08;
    pub const EVERY_LEAST_M: f32 = 0.0044;
    /// A limb is bare up to here, and the part of its length that sets how many branches it has.
    pub const FROM: f32 = 0.30;
    pub const BRANCHED: f32 = 0.72;
    /// Length of a branch, and the least (m).
    pub const BRANCH_LONG: f32 = 0.34;
    pub const BRANCH_LEAST_M: f32 = 0.007;
    /// Radius of a branch relative to the limb, and the least (m).
    pub const BRANCH_R: f32 = 0.66;
    pub const BRANCH_R_LEAST_M: f32 = 0.0012;
    /// Length of the shortest knob and how much longer the longest is, and their radius (m).
    pub const KNOB_LONG_M: [f32; 2] = [0.0034, 0.0026];
    pub const KNOB_R_M: f32 = 0.00115;
}

/// The lobes of *Lobophytum* (by eye).
mod lobes {
    /// Height above the stalk: at the least (m), and per radius of the crown.
    pub const RISE_M: f32 = 0.015;
    pub const RISE: f32 = 0.32;
    /// Area of the cushion for each lobe (cm2), and the least and most of them.
    pub const EACH_CM2: f32 = 3.0;
    pub const RANGE: [f32; 2] = [4.0, 90.0];
    /// Length of the shortest lobe and how much longer the longest is, relative to the height above.
    pub const LONG: [f32; 2] = [0.62, 0.55];
    /// How far they lean out in the middle, and how much more at the rim (slope).
    pub const LEAN: [f32; 2] = [0.10, 0.75];
    /// Radius of a lobe: at the least (m), and per radius of the crown.
    pub const R_M: f32 = 0.0034;
    pub const R: f32 = 0.045;
    /// Share of the lobes that a ridge joins to the next one, half its thickness (m), and how high up the
    /// lobes its bars run.
    pub const RIDGED: f32 = 0.55;
    pub const RIDGE_R_M: f32 = 0.0040;
    pub const RIDGE_AT: [f32; 2] = [0.35, 1.0];
}

/// Middle of a plate and its way up.
type Plate = ([f32; 3], [f32; 3]);

/// Rings and spokes of a cap.
const RINGS: usize = 14;
const SPOKES: usize = 108;

/// The shape of a colony that nothing stands in the way of.
pub fn body(s: &LeatherShape) -> Body {
    let rand = |k: i32| hash_f32(hash3(k, 29, 3, s.seed));
    let up = s.axis;
    let (u, v) = frame(up);
    let top = add(s.anchor, scale3(up, s.length));
    let at = |x: f32, y: f32, z: f32| add(top, add(add(scale3(u, x), scale3(v, y)), scale3(up, z)));
    let big = s.crown;

    // The stalk leaves the rock at a right angle, turns to the light, and widens at both ends
    let foot = add(s.anchor, scale3(s.normal, -stalk::SUNK_M));
    let knee = add(s.anchor, scale3(s.normal, KNEE * s.length));
    let flare = match s.kind {
        Leather::Cap => stalk::FLARE_CAP,
        Leather::Lobes => stalk::FLARE_LOBES,
        Leather::Fingers | Leather::Tree => stalk::FLARE_OTHERS,
    };
    let stalk = (0..=8).map(|i| {
        let t = i as f32 / 8.0;
        let w = 1.0 - t;
        let q = bow(foot, knee, top, t);
        let r = s.radius * (stalk::WAIST + stalk::FOOT * w.powi(4) + flare * t.powi(4));
        // Its round end stays below the crown
        let sink = 0.8 * r * smoothstep(0.55, 1.0, t);
        (sub(q, scale3(up, sink)), r)
    });
    let mut body = Body {
        stems: vec![stalk.collect()],
        sheet: Vec::new(),
    };

    // The cap; that of the lobed kind is a low cushion
    if s.kind == Leather::Tree {
        limbs(s, &mut body, top);
    } else if s.kind != Leather::Fingers {
        let lobed = s.kind == Leather::Lobes;
        // A small cap is nearly flat, a large one has more rim than fits in a circle
        let folded = if lobed {
            cap::CUSHION_FOLDED
        } else {
            cap::FOLDED + cap::FOLDED_MORE * smoothstep(cap::SMALL_M, cap::LARGE_M, big)
        };
        let folds = if lobed {
            cap::FOLDS
        } else {
            let more = cap::FOLDS_MORE * smoothstep(cap::SMALL_M, cap::LARGE_M, big);
            (cap::FOLDS + more + cap::FOLDS_VARY * rand(1)).floor()
        };
        // The middle is even, all but in the lobed kind
        let rise = |f: f32| smoothstep(0.22, 1.05, f);
        let point = |i: usize, j: usize| -> Node {
            let f = i as f32 / RINGS as f32;
            let a = (j % SPOKES) as f32 / SPOKES as f32 * TAU;
            // Broad round lobes with narrow valleys between them
            let lobe = |x: f32| 2.0 * (0.5 * x).cos().abs().powf(0.65) - 1.3;
            let wave = 0.62 * lobe(folds * a + TAU * rand(2) - 0.5 * PI)
                + 0.33 * ((folds + 3.0) * a + TAU * rand(3) + 1.5 * f).sin()
                + 0.30 * (2.0 * a + TAU * rand(4)).sin();
            // The folds lean over to one side, more so the deeper they are
            let lean = 3.2 * folded / folds * f * f * (folds * a + TAU * rand(2) + 0.6).cos();
            let a = a + lean * 1.6;
            // Not quite round, and drawn in where it is folded
            let r = big
                * f
                * (1.0
                    + 0.05 * (2.0 * a + TAU * rand(5)).sin()
                    + 0.04 * (3.0 * a + TAU * rand(6)).sin()
                    - 0.25 * folded * f * wave.abs());
            let dish = if lobed {
                -cap::CUSHION_DOME * f * f
            } else {
                // Its rim hangs over
                0.04 * f * f - 0.26 * f.powi(4)
            };
            let z = big * (dish + folded * 1.25 * rise(f) * wave);
            let thick = if lobed {
                lerp(cap::CUSHION_HALF_M[0], cap::CUSHION_HALF_M[1], f)
            } else {
                lerp(cap::HALF_M[0], cap::HALF_M[1], f * f)
            };
            (at(r * a.cos(), r * a.sin(), z), thick)
        };
        for i in 0..RINGS {
            for j in 0..SPOKES {
                let [a, b, c, d] = [
                    point(i, j),
                    point(i, j + 1),
                    point(i + 1, j),
                    point(i + 1, j + 1),
                ];
                if i > 0 {
                    body.sheet.push([a, b, d]);
                }
                body.sheet.push([a, d, c]);
            }
        }
        if lobed {
            lobes(s, &mut body, &|f, a| {
                point(
                    (f * RINGS as f32).round() as usize,
                    (a / TAU * SPOKES as f32).round() as usize,
                )
                .0
            });
        }
    } else {
        fingers(s, &mut body, top);
    }
    body
}

/// Broad limbs that turn up to the light, each with a bundle of long blunt fingers, some of them forked.
fn fingers(s: &LeatherShape, body: &mut Body, top: [f32; 3]) {
    let big = s.crown;
    let high = s.kind.rise_m(big);
    let (u, v) = frame(s.axis);
    let count = (fingers::LIMBS + fingers::LIMBS_PER_M * big)
        .round()
        .clamp(fingers::LIMBS_RANGE[0], fingers::LIMBS_RANGE[1]) as i32;
    let thick = (fingers::R * big).clamp(fingers::R_RANGE_M[0], fingers::R_RANGE_M[1]);
    // A finger from `q` that sets off along `way` and turns up
    let finger = |q: [f32; 3], way: [f32; 3], long: f32, thick: f32, k: i32| -> Vec<Node> {
        let r = |j: i32| hash_f32(hash3(k, j, 67, s.seed));
        let aside: [f32; 3] = std::array::from_fn(|a| r(a as i32) - 0.5);
        let turn = 0.15 + 0.45 * r(4);
        (0..=7)
            .map(|i| {
                let t = i as f32 / 7.0;
                let bent = add(
                    scale3(s.axis, turn * long * t * t),
                    scale3(aside, 0.34 * long * (3.6 * t).sin()),
                );
                let q = add(add(q, scale3(way, long * (t - 0.25 * turn * t * t))), bent);
                (q, thick * lerp(1.42, 0.56, t.powf(0.8)))
            })
            .collect()
    };
    /// Random numbers of the forks are taken this far from those of the fingers.
    const FORK_SEEDS: i32 = 5000;
    let mut k = 0;
    for i in 0..count {
        let r = |j: i32| hash_f32(hash3(i, j, 31, s.seed));
        let f = ((i as f32 + 0.5) / count as f32).sqrt();
        let turn = i as f32 * GOLDEN_ANGLE + 0.5 * (r(1) - 0.5);
        let out = add(scale3(u, turn.cos()), scale3(v, turn.sin()));
        let reach = fingers::LIMB_REACH * big * f * (0.85 + 0.3 * r(2));
        let tall = high * (0.40 - 0.28 * f * f) * (0.85 + 0.3 * r(3));
        let from = add(top, scale3(out, 0.45 * s.radius * f));
        let limb = |t: f32| {
            let side = scale3(out, reach * (1.5 * t - 0.5 * t * t));
            add(
                from,
                add(
                    side,
                    scale3(s.axis, tall * (0.45 * t + 0.55 * t * t) - 0.004),
                ),
            )
        };
        let wide = 0.50 * s.radius;
        let nodes = (0..=6).map(|j| {
            let t = j as f32 / 6.0;
            (limb(t), lerp(wide, 1.35 * thick, t.powf(0.8)))
        });
        body.stems.push(nodes.collect());
        let many = fingers::PER_LIMB + (big * fingers::PER_LIMB_AND_M) as i32;
        for j in 0..=many {
            k += 1;
            let r = |n: i32| hash_f32(hash3(k, n, 71, s.seed));
            let t = fingers::FROM + (1.0 - fingers::FROM) * j as f32 / many as f32;
            let round = j as f32 * GOLDEN_ANGLE + 2.0 * PI * f;
            let side = add(scale3(u, round.cos()), scale3(v, round.sin()));
            let open = if j == many { 0.15 } else { 0.75 };
            let way = normalize(add(
                add(scale3(s.axis, 1.0 - 0.55 * f), scale3(out, 0.70 * f)),
                scale3(side, open),
            ));
            let long = high * (fingers::LONG[0] + fingers::LONG[1] * r(5)) * (1.05 - 0.18 * f);
            let thick = thick * (0.85 + 0.3 * r(6));
            let main = finger(limb(t), way, long, thick, k);
            if r(7) < fingers::FORKED {
                let at = main[2 + (2.0 * r(8)) as usize].0;
                let turn = TAU * r(9);
                let side = add(scale3(u, turn.cos()), scale3(v, turn.sin()));
                let way = normalize(add(way, scale3(side, 0.8)));
                body.stems.push(finger(
                    at,
                    way,
                    fingers::FORK_LONG * long,
                    0.92 * thick,
                    k + FORK_SEEDS,
                ));
            }
            body.stems.push(main);
        }
    }
}

/// Limbs all round the end of the stalk, with branches along their outer part and branchlets on these.
fn limbs(s: &LeatherShape, body: &mut Body, top: [f32; 3]) {
    let big = s.crown;
    let (u, v) = frame(s.axis);
    let count = (tree::LIMBS + tree::LIMBS_PER_M * big)
        .round()
        .clamp(tree::LIMBS_RANGE[0], tree::LIMBS_RANGE[1]) as i32;
    // Way between side branches; branchlets are of one size on small and large colonies
    let every = (tree::EVERY * big).max(tree::EVERY_LEAST_M);
    let mut twig = |from: [f32; 3], way: [f32; 3], long: f32, thick: f32, k: i32| {
        let r = |j: i32| hash_f32(hash3(k, j, 53, s.seed));
        // It winds, and turns up to the light
        let aside: [f32; 3] = std::array::from_fn(|a| r(a as i32) - 0.5);
        let nodes: Vec<Node> = (0..=6)
            .map(|i| {
                let t = i as f32 / 6.0;
                let bent = add(
                    scale3(s.axis, 0.22 * long * t * t),
                    scale3(aside, 0.22 * long * (3.0 * t).sin()),
                );
                let q = add(add(from, scale3(way, long * t)), bent);
                // With round tips
                (q, thick * lerp(1.0, 0.76, t))
            })
            .collect();
        body.stems.push(nodes.clone());
        nodes
    };
    let at = |nodes: &[Node], t: f32| -> (Node, [f32; 3]) {
        let x = (t * (nodes.len() - 1) as f32).min(nodes.len() as f32 - 1.001);
        let (a, b) = (nodes[x as usize], nodes[x as usize + 1]);
        let q = add(a.0, scale3(sub(b.0, a.0), x.fract()));
        ((q, lerp(a.1, b.1, x.fract())), normalize(sub(b.0, a.0)))
    };
    // Off the way of a branch, round it by the golden angle
    let off = |way: [f32; 3], k: f32, open: f32| -> [f32; 3] {
        let (a, b) = frame(way);
        let (sin, cos) = (GOLDEN_ANGLE * k).sin_cos();
        let side = add(scale3(a, cos), scale3(b, sin));
        normalize(add(way, scale3(side, open)))
    };
    let mut k = 0;
    for i in 0..count {
        let r = |j: i32| hash_f32(hash3(i, j, 59, s.seed));
        // From nearly upright in the middle to a little below level
        let up = 1.0 - 1.12 * (i as f32 + 0.5) / count as f32;
        let turn = i as f32 * GOLDEN_ANGLE + 0.6 * (r(1) - 0.5);
        let flat = (1.0 - up * up).sqrt();
        let side = add(scale3(u, turn.cos()), scale3(v, turn.sin()));
        let way = normalize(add(scale3(s.axis, up), scale3(side, flat)));
        let long = tree::LIMB_LONG * big * (0.80 + 0.30 * r(2));
        let thick = (tree::LIMB_R * s.radius)
            .clamp(tree::LIMB_R_RANGE_M[0], tree::LIMB_R_RANGE_M[1])
            * (0.85 + 0.3 * r(3));
        k += 1;
        let limb = twig(
            sub(top, scale3(s.axis, 0.5 * s.radius)),
            way,
            long,
            thick,
            k,
        );
        let branches = (tree::BRANCHED * long / every).round().max(2.0) as i32;
        for j in 0..=branches {
            let t = tree::FROM + (1.0 - tree::FROM) * j as f32 / branches as f32;
            let ((q, thick), way) = at(&limb, t);
            let last = j == branches;
            let way = off(way, (j + 7 * i) as f32, if last { 0.25 } else { 1.1 });
            let long = (tree::BRANCH_LONG * big * (1.15 - 0.55 * t)).max(tree::BRANCH_LEAST_M)
                * (0.7 + 0.5 * r(20 + j));
            k += 1;
            let branch = twig(
                q,
                way,
                long,
                (tree::BRANCH_R * thick).max(tree::BRANCH_R_LEAST_M),
                k,
            );
            let knobs = (long / every).round().max(2.0) as i32;
            for n in 1..=knobs {
                let ((q, _), way) = at(&branch, n as f32 / knobs as f32);
                k += 1;
                let long =
                    tree::KNOB_LONG_M[0] + tree::KNOB_LONG_M[1] * hash_f32(hash3(k, 3, 61, s.seed));
                twig(q, off(way, k as f32, 1.0), long, tree::KNOB_R_M, k);
            }
        }
    }
}

/// Upright fingers on the cushion `on` (by place 0..1 and angle), and ridges between some of them.
fn lobes(s: &LeatherShape, body: &mut Body, on: &dyn Fn(f32, f32) -> [f32; 3]) {
    let big = s.crown;
    let count = (big * big * PI * CM2_PER_M2 / lobes::EACH_CM2)
        .round()
        .clamp(lobes::RANGE[0], lobes::RANGE[1]) as usize;
    let rise = s.kind.rise_m(big);
    let mut tips: Vec<(Node, Node)> = Vec::new();
    for i in 0..count {
        let r = |k: i32| hash_f32(hash3(i as i32, k, 37, s.seed));
        let f = 0.96 * ((i as f32 + 0.4) / count as f32).sqrt();
        let turn = (i as f32 * GOLDEN_ANGLE + 0.5 * (r(1) - 0.5)).rem_euclid(TAU);
        let root = on(f, turn);
        let out = sub(root, on(0.0, 0.0));
        let out = normalize(add(
            sub(out, scale3(s.axis, dot(out, s.axis))),
            [1e-6, 0.0, 0.0],
        ));
        let long = rise * (lobes::LONG[0] + lobes::LONG[1] * r(2)) * (1.0 - 0.35 * f * f);
        let lean = lobes::LEAN[0] + lobes::LEAN[1] * f * f;
        let thick = (lobes::R_M + lobes::R * big) * (0.85 + 0.35 * r(3));
        let way = normalize(add(s.axis, scale3(out, lean)));
        let nodes: Vec<Node> = (0..=5)
            .map(|k| {
                let t = k as f32 / 5.0;
                // They bend up again
                let w = add(
                    scale3(way, long * t),
                    scale3(s.axis, 0.25 * long * lean * t * t),
                );
                // Broad at the root, with a blunt end
                (add(root, w), thick * (1.55 - 1.15 * t + 0.42 * t * t))
            })
            .collect();
        tips.push((nodes[0], nodes[3]));
        body.stems.push(nodes);
    }
    // Next to each other, some stand on one ridge
    for i in 1..tips.len() {
        let near = (0..i).min_by(|a, b| {
            let away = |k: &usize| length(sub(tips[*k].0 .0, tips[i].0 .0));
            away(a).total_cmp(&away(b))
        });
        let (Some(k), true) = (
            near,
            hash_f32(hash3(i as i32, 5, 41, s.seed)) < lobes::RIDGED,
        ) else {
            continue;
        };
        let (a, b) = (tips[i], tips[k]);
        for t in lobes::RIDGE_AT {
            let side = |c: (Node, Node)| {
                let q = add(scale3(c.0 .0, 1.0 - t), scale3(c.1 .0, t));
                (q, lobes::RIDGE_R_M)
            };
            body.stems.push(vec![side(a), side(b)]);
        }
    }
}

/// Move what would lie in the rock or the glass out of it. `room` is the distance to them (m).
fn make_way(body: &mut Body, room: &dyn Fn([f32; 3]) -> f32, up: [f32; 3]) {
    /// Room left between the colony and the rock (m).
    const GAP_M: f32 = 0.0015;
    /// Steps out of the rock, how much of the missing way each covers, and at most (m).
    const STEPS: usize = 12;
    const COVERS: f32 = 0.8;
    const STEP_M: f32 = 0.004;
    /// How much it is pushed the way it grows, against the way out of the rock.
    const UPWARDS: f32 = 0.35;
    let clear = |q: [f32; 3], r: f32| -> [f32; 3] {
        let mut p = q;
        for _ in 0..STEPS {
            let short = r + GAP_M - room(p);
            if short <= 0.0 {
                break;
            }
            let g = uphill(room, p);
            let way = normalize(add(
                normalize(add(g, [0.0, 1e-9, 0.0])),
                scale3(up, UPWARDS),
            ));
            p = add(p, scale3(way, (COVERS * short).min(STEP_M)));
        }
        p
    };
    for stem in body.stems.iter_mut().skip(1) {
        for (q, r) in stem.iter_mut() {
            *q = clear(*q, *r);
        }
    }
    for (q, r) in body.sheet.iter_mut().flatten() {
        *q = clear(*q, *r);
    }
}

/// Most polyps drawn on one colony; larger ones stand farther apart.
const MOST_POLYPS: f32 = 9000.0;

/// The skin and the polyps on it, all by eye.
mod skin {
    /// Radius of the crust round the foot, in radii of the stalk, and its thickness (m).
    pub const CRUST: f32 = 1.35;
    pub const CRUST_M: f32 = 0.0020;
    /// A place on the cap belongs to the plates within about this distance (m).
    pub const NEAR_M: f32 = 0.006;
    /// Distances from the skin at which is looked for something that takes the light, with the shade it
    /// gives (m, part of full light).
    pub const OPEN_AT: [(f32, f32); 3] = [(0.002, 0.25), (0.005, 0.35), (0.010, 0.35)];
    /// Light left in the narrowest valley.
    pub const DARKEST: f32 = 0.15;
    /// Skin bears polyps from this share on.
    pub const BEARS: f32 = 0.5;
    /// Skin that each polyp takes (squares of the least way between them), and how often per such square a
    /// place is tried.
    pub const SEAT: f32 = 1.25;
    pub const TRIES: f32 = 14.0;
    /// None closer to the rock or the glass (m).
    pub const CLEAR_M: f32 = 0.002;
    /// Share of the polyps in the middle of a cap, against the rim (they stand two to three times as far
    /// apart there).
    pub const MIDDLE: f32 = 0.10;
    /// Size of the smallest polyp, and how much larger the largest is.
    pub const SIZES: [f32; 2] = [0.80, 0.35];
    /// How deep they are rooted (m).
    pub const ROOT_M: f32 = 0.0003;
}

/// Skin of a colony and the polyps on it. `rock` is the distance to the rock, `room` that to rock and
/// glass (m).
pub fn leather_mesh(
    s: &LeatherShape,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    room: &dyn Fn([f32; 3]) -> f32,
) -> (ProcMesh, Vec<Polyp>) {
    let mut b = body(s);
    make_way(&mut b, room, s.axis);
    // Grid spacing, softness of the forks and height of the lumps (m)
    let look = match s.kind {
        Leather::Cap => Look::flesh(0.00085, 0.0012, 0.0004),
        Leather::Lobes => Look::flesh(0.00085, 0.0011, 0.0006),
        Leather::Fingers => Look::flesh(0.00070, 0.0007, 0.0004),
        Leather::Tree => Look::flesh(0.00065, 0.0006, 0.0004),
    };
    let shape = ColonyShape {
        look,
        seed: s.seed,
        stems: (b.stems.into_iter())
            .map(|nodes| Stem {
                nodes,
                growing: false,
                flesh: Vec::new(),
            })
            .collect(),
        sheet: b.sheet,
        cups: Vec::new(),
        covered: false,
        anchor: s.anchor,
        base: [skin::CRUST * s.radius, skin::CRUST_M],
    };
    let grid = distance_grid(&shape, rock);
    let (vertex, points) = crossings(&grid);
    let high = s.length + s.kind.rise_m(s.crown);
    // Middles and ways up of the plates of the cap, by place
    let cell = |p: [f32; 3]| p.map(|v| (v / skin::NEAR_M).floor() as i32);
    let mut plates: std::collections::HashMap<[i32; 3], Vec<Plate>> = Default::default();
    if s.kind == Leather::Cap {
        for t in &shape.sheet {
            let middle = scale3(add(add(t[0].0, t[1].0), t[2].0), 1.0 / 3.0);
            // All are wound the same way round
            let n = normalize(cross(sub(t[2].0, t[0].0), sub(t[1].0, t[0].0)));
            plates.entry(cell(middle)).or_default().push((middle, n));
        }
    }
    let on_top = |p: [f32; 3], n: [f32; 3]| -> f32 {
        let c = cell(p);
        let around = (0..27).filter_map(|k| {
            plates.get(&[c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1])
        });
        let near = around
            .flatten()
            .min_by(|a, b| length(sub(a.0, p)).total_cmp(&length(sub(b.0, p))));
        near.map_or(0.0, |(_, up)| smoothstep(-0.10, 0.25, dot(n, *up)))
    };
    // Polyps stand on the upper face of the cap, on lobes and fingers all round, none on the stalk
    let bears = |p: [f32; 3], n: [f32; 3]| -> f32 {
        let d = sub(p, s.anchor);
        let h = dot(d, s.axis);
        let face = dot(n, s.axis);
        // Off the foot, that spreads over the rock
        let clear = smoothstep(0.25, 0.60, h / s.length);
        match s.kind {
            Leather::Cap => on_top(p, n),
            Leather::Lobes => {
                let y = h - 0.75 * s.length + 0.20 * s.crown;
                smoothstep(-0.80, -0.45, face) * smoothstep(-0.002, 0.004, y)
            }
            // So are the limbs under the fingers
            Leather::Fingers => {
                let far = length(sub(d, scale3(s.axis, s.length))) / s.crown;
                clear * smoothstep(0.35, 0.65, far)
            }
            // The trunk and the roots of the limbs are bare
            Leather::Tree => {
                let far = length(sub(d, scale3(s.axis, s.length))) / s.crown;
                clear * smoothstep(0.30, 0.52, far)
            }
        }
    };
    let mut m = ProcMesh::default();
    for p in &points {
        let n = grid.normal(*p);
        let open = grid.open_to(rock, *p, n, &skin::OPEN_AT);
        let h = (dot(sub(*p, s.anchor), s.axis) / high).clamp(0.0, 1.0);
        m.push_vertex(
            *p,
            n,
            [PART_SKIN, h],
            [bears(*p, n), open.clamp(skin::DARKEST, 1.0)],
            [1.0; 4],
        );
    }
    join(&grid, &vertex, &mut m);

    // Thrown on the skin evenly, kept where no other is too close
    let mut sum = 0.0;
    let area: Vec<f32> = (m.indices.chunks(3))
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.positions[i as usize]);
            let bearing: f32 = t.iter().map(|&i| m.uv2s[i as usize][0]).sum::<f32>() / 3.0;
            if bearing > skin::BEARS {
                sum += 0.5 * length(cross(sub(b, a), sub(c, a)));
            }
            sum
        })
        .collect();
    let gap = s
        .kind
        .gap_m()
        .max((sum / (skin::SEAT * MOST_POLYPS)).sqrt());
    let mut seats = Seats::new(gap);
    let mut rng = SplitMix64::new(s.seed as u64 ^ 0x1ea7);
    let tries = if sum > 0.0 {
        (skin::TRIES * sum / (gap * gap)) as usize
    } else {
        0
    };
    for _ in 0..tries {
        let share = rng.next_f32() * sum;
        let t = area.partition_point(|a| *a <= share).min(area.len() - 1);
        let t = &m.indices[3 * t..3 * t + 3];
        let (mut a, mut b) = (rng.next_f32(), rng.next_f32());
        if a + b > 1.0 {
            (a, b) = (1.0 - a, 1.0 - b);
        }
        let mix = |of: &[[f32; 3]]| {
            let [p, q, r] = [t[0], t[1], t[2]].map(|i| of[i as usize]);
            add(scale3(p, 1.0 - a - b), add(scale3(q, a), scale3(r, b)))
        };
        let pos = mix(&m.positions);
        if !seats.free(pos) || room(pos) < skin::CLEAR_M {
            continue;
        }
        if s.kind == Leather::Cap {
            // Fewer in the middle
            let d = sub(pos, s.anchor);
            let aside = length(sub(d, scale3(s.axis, dot(d, s.axis))));
            if rng.next_f32()
                > skin::MIDDLE + (1.0 - skin::MIDDLE) * smoothstep(0.1, 0.65, aside / s.crown)
            {
                continue;
            }
        }
        let normal = normalize(mix(&m.normals));
        seats.take(stony::Polyp {
            pos,
            normal,
            up: normal,
            tip: 0.0,
            light: m.uv2s[t[0] as usize][1],
            random: rng.next_f32(),
            leads: false,
        });
    }
    let polyps = seats.polyps.iter().map(|p| {
        let r = |k: i32| hash_f32(hash3((p.random * 1e6) as i32, k, 43, s.seed));
        let lean: [f32; 3] = std::array::from_fn(|k| 0.30 * (r(k as i32) - 0.5));
        Polyp {
            pos: sub(p.pos, scale3(p.normal, skin::ROOT_M)),
            normal: normalize(add(add(p.normal, scale3(s.axis, 0.25)), lean)),
            size: skin::SIZES[0] + skin::SIZES[1] * r(5),
            // Light that reaches it
            height: p.light,
            random: p.random,
        }
    });
    let polyps = polyps.collect();
    (m, polyps)
}

/// One polyp: a slender body, a disc with the mouth, and eight arms, whose vertices the shader
/// places by `uv` and `uv2`. `detail`: 2 for a view close by, 0 from afar.
pub fn polyp_mesh(detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let up = [0.0, 1.0, 0.0];
    let sides = [3, 5, 8][detail] as u32;
    let rows = [2, 5, 8][detail];
    for i in 0..=rows {
        let s = i as f32 / rows as f32;
        for k in 0..sides {
            let turn = k as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            m.push_vertex(
                [cos, s, sin],
                [cos, 0.0, sin],
                [PART_BODY, s],
                [turn, 0.0],
                [1.0; 4],
            );
        }
    }
    let quads = |m: &mut ProcMesh, a: u32, b: u32, j: u32, j1: u32| {
        // Drawn from both sides, so that the way round does not matter
        m.indices
            .extend([a + j, b + j, b + j1, a + j, b + j1, a + j1]);
    };
    for i in 0..rows as u32 {
        for k in 0..sides {
            quads(&mut m, i * sides, (i + 1) * sides, k, (k + 1) % sides);
        }
    }
    if detail > 0 {
        let mouth = m.push_vertex([0.0, 1.0, 0.0], up, [PART_DISC, 1.0], [0.0; 2], [1.0; 4]);
        let base = m.vertex_count() as u32;
        for k in 0..sides {
            let turn = k as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            m.push_vertex([cos, 1.0, sin], up, [PART_DISC, 0.0], [turn, 0.0], [1.0; 4]);
        }
        for k in 0..sides {
            m.indices.extend([mouth, base + k, base + (k + 1) % sides]);
        }
    }
    /// Eight arms, as all soft corals have.
    const ARMS: usize = 8;
    let along = [1, 3, 7][detail];
    // Seen close by, the side branches are cut out of the blade by the shader; from afar it is
    // drawn narrower instead
    let wide = [0.60, 0.70, 1.0][detail];
    for t in 0..ARMS {
        let turn = (t as f32 + 0.5) / ARMS as f32;
        let base = m.vertex_count() as u32;
        for i in 0..=along {
            let s = i as f32 / along as f32;
            for side in [-wide, wide] {
                m.push_vertex([side, 1.0, s], up, [PART_ARM, s], [turn, side], [1.0; 4]);
            }
        }
        for i in 0..along as u32 {
            quads(&mut m, base + 2 * i, base + 2 * i + 2, 0, 1);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(kind: Leather, crown: f32) -> LeatherShape {
        LeatherShape {
            kind,
            seed: 7,
            anchor: [0.2, 0.1, 0.2],
            normal: normalize([0.3, 1.0, 0.0]),
            axis: [0.0, 1.0, 0.0],
            radius: 0.34 * crown,
            length: 0.8 * crown,
            crown,
        }
    }

    #[test]
    fn each_kind_is_as_large_as_it_says_and_bears_polyps_on_top() {
        let flat = |p: [f32; 3]| p[1] - 0.1;
        for kind in [
            Leather::Cap,
            Leather::Lobes,
            Leather::Fingers,
            Leather::Tree,
        ] {
            let s = shape(kind, 0.035);
            let (m, polyps) = leather_mesh(&s, &flat, &flat);
            m.validate().unwrap();
            let (lo, hi) = m.bounds();
            let wide = 0.5 * (hi[0] - lo[0]);
            assert!((0.029..0.047).contains(&wide), "{kind:?} {wide}");
            let high = hi[1] - 0.1;
            let said = s.length + kind.rise_m(s.crown);
            assert!(
                (0.75 * said..1.35 * said + 0.012).contains(&high),
                "{kind:?} {high}"
            );
            assert!(
                (400..9400).contains(&polyps.len()),
                "{kind:?} {}",
                polyps.len()
            );
            // None on the stalk
            let on_stalk = polyps.iter().filter(|p| p.pos[1] < 0.1 + 0.4 * s.length);
            assert_eq!(on_stalk.count(), 0, "{kind:?}");
        }
    }

    #[test]
    fn a_cap_keeps_to_its_side_of_the_glass() {
        let s = shape(Leather::Cap, 0.05);
        let rock = |p: [f32; 3]| p[1] - 0.1;
        let room = |p: [f32; 3]| (p[1] - 0.1).min(p[0] - 0.17);
        let (m, _) = leather_mesh(&s, &rock, &room);
        m.validate().unwrap();
        assert!(m.bounds().0[0] > 0.168, "{:?}", m.bounds());
    }

    #[test]
    fn far_polyps_are_light() {
        for (detail, most) in [(0, 32), (1, 110), (2, 270)] {
            let n = polyp_mesh(detail).indices.len() / 3;
            assert!(n < most, "{n}");
        }
    }
}
