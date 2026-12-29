//! Render mesh of a mushroom coral (corallimorph): one broad fleshy disc on a short column, and where
//! the tentacles sit on it. They are stubs of three kinds ([`Tentacle`]) that are drawn as instances.
//!
//! Vertex channels of the skin: `uv` = (part, place along it 0..1), `uv2` = (angle / turn, how near a
//! mouth is 0..1). Of a tentacle, in millimetres and pointing to +Y: `uv` = ([`PART_TENTACLE`],
//! place along it 0..1), `uv2` = (angle / turn, 0).
//!
//! Counts, sizes and proportions that can be compared with a living one have a name. The numbers left in
//! the formulas draw its curves and set how much one part differs from the next, all by eye.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use reef_kernels::sdf_math::{hash3, hash_f32};

use crate::mat_coral::{frame, Polyp, KNEE, ON_ROCK_M};
use crate::proc_mesh::{
    add, bow, cross, dot, length, lerp, normalize, scale3, smoothstep, sub, uphill, ProcMesh,
    GOLDEN_SHARE,
};

pub const PART_TENTACLE: f32 = 0.0;
pub const PART_COLUMN: f32 = 4.0;
pub const PART_DISC: f32 = 5.0;
pub const PART_UNDER: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tentacle {
    /// Low warts (*Discosoma*).
    Wart,
    /// Blunt fingers, some of them forked (*Rhodactis*).
    Finger,
    /// Round beads on a short neck (*Ricordea*).
    Bead,
}

/// How the discs of a species are built. Sizes relative to the radius of the disc unless noted.
pub struct DiscStyle {
    pub tentacle: Tentacle,
    /// Least way between tentacles on the disc and at its rim (mm; 0 = none at the rim).
    pub apart_mm: [f32; 2],
    /// The disc rises to a ring around the mouth, and its rim hangs down.
    pub bulge: f32,
    pub droop: f32,
    /// Height of the folds at the rim.
    pub folds: f32,
    /// Free of tentacles between these.
    pub bare: [f32; 2],
}

/// *Discosoma nummiforme*: a nearly smooth disc with fine radial ridges and low warts.
pub const DISCOSOMA: DiscStyle = DiscStyle {
    tentacle: Tentacle::Wart,
    apart_mm: [1.7, 0.0],
    bulge: 0.06,
    droop: 0.12,
    folds: 0.17,
    bare: [2.0, 2.0],
};

/// *Rhodactis indosinensis*: a shag of fingers, a bare band, and a fringe at the rim.
pub const RHODACTIS: DiscStyle = DiscStyle {
    tentacle: Tentacle::Finger,
    apart_mm: [1.45, 1.10],
    bulge: 0.12,
    droop: 0.14,
    folds: 0.15,
    bare: [0.945, 0.97],
};

/// *Ricordea florida*: packed with beads (up to 18 in each of 40 to 100 rows, den Hartog 1980), a
/// sunken middle and a rim that rolls under.
pub const RICORDEA: DiscStyle = DiscStyle {
    tentacle: Tentacle::Bead,
    apart_mm: [1.27, 1.15],
    bulge: 0.18,
    droop: 0.18,
    folds: 0.14,
    bare: [2.0, 2.0],
};

pub struct MushroomShape<'a> {
    pub seed: u32,
    pub anchor: [f32; 3],
    /// Way off the rock, and way the disc looks.
    pub normal: [f32; 3],
    pub axis: [f32; 3],
    /// Radius and length of the column, radius of the disc (m).
    pub radius: f32,
    pub length: f32,
    pub disc: f32,
    pub mouths: usize,
    /// Middle and radius of the discs around it, which it does not grow through.
    pub near: &'a [([f32; 3], f32)],
}

const SIDES: usize = 72;
const W: usize = SIDES + 1;
/// Rings on top, below, and down the column.
const TOP: usize = 22;
const UNDER: usize = 7;
const COLUMN: usize = 8;
/// Flesh between disc and underside (m).
const THICK: f32 = 0.0013;
const MOST_TENTACLES: usize = 1700;
const M_PER_MM: f32 = 1e-3;

/// The disc, by eye. Sizes relative to its radius unless noted.
mod disc {
    /// Way between the mouths of one that has several, and how much longer it is for each more than one.
    pub const MOUTHS_APART: f32 = 0.62;
    pub const LONGER: f32 = 0.13;
    /// Discs further above each other than this pass; others meet halfway, where each goes on under the
    /// other for a little (relative to the way there), but ends no nearer than so many radii of the column.
    /// Only the sides that face the other one (cosine) are cut.
    pub const PASS: f32 = 0.7;
    pub const OVERLAP: f32 = 1.04;
    pub const LEAST: f32 = 1.1;
    pub const FACES: f32 = 0.05;
    /// Power that brings the rings closer together at the rim.
    pub const RINGS: f32 = 0.85;
    /// Width of a mouth and height of its lips: at the least (m), and per radius of the disc.
    pub const MOUTH_M: f32 = 0.0011;
    pub const MOUTH: f32 = 0.035;
    pub const LIPS_M: f32 = 0.0008;
    pub const LIPS: f32 = 0.045;
    /// Height over the rock that it keeps (m); steps out of the rock, how much of the missing way each covers,
    /// and at most (m); how much it is pushed the way it looks, against the way out of the rock.
    pub const OVER_ROCK_M: f32 = 0.0030;
    pub const STEPS: usize = 8;
    pub const COVERS: f32 = 0.8;
    pub const STEP_M: f32 = 0.003;
    pub const KEEPS: f32 = 1.2;
    /// How many times it is smoothed after that.
    pub const SMOOTHED: usize = 3;
}

/// The column, by eye.
mod column {
    /// It meets the underside at so many of its radii, in a round that takes this share of its length.
    pub const JOINS: f32 = 1.15;
    pub const ROUND: f32 = 0.35;
    /// How deep the foot sits in rock, and on glass (m).
    pub const SUNK_M: f32 = 0.006;
    pub const ON_GLASS_M: f32 = 0.0003;
}

/// The tentacles, by eye.
mod stubs {
    /// Places tried for each square of the least way between them.
    pub const TRIES: f32 = 12.0;
    /// They stand up to here, on the way from the middle (0) to the rim (1), and not where a mouth is nearer
    /// than this (1 = in it).
    pub const OUT_TO: f32 = 0.985;
    pub const OFF_MOUTH: f32 = 0.22;
    /// How much they lean at random (slope, from side to side).
    pub const LEANS: f32 = 0.35;
    /// Size of the smallest, and how much larger the largest is; the same for the fringe at the rim.
    pub const SIZES: [f32; 2] = [0.76, 0.44];
    pub const FRINGE_SIZES: [f32; 2] = [0.70, 0.25];
    /// How deep they are rooted (m).
    pub const ROOT_M: f32 = 0.0002;
    /// Length of the wavy rim against a circle, and where the fringe stands on it.
    pub const RIM: f32 = 1.05;
    pub const FRINGE_AT: f32 = 0.992;
}

/// Skin of a mushroom, and its tentacles. `rock` is the distance to the rock (m), over which the
/// disc lies.
pub fn mushroom_mesh(
    style: &DiscStyle,
    shape: &MushroomShape,
    rock: &dyn Fn([f32; 3]) -> f32,
) -> (ProcMesh, Vec<Polyp>) {
    let (rs, l, big) = (shape.radius, shape.length, shape.disc);
    let rand = |k: i32| hash_f32(hash3(k, 41, 9, shape.seed));
    let up = shape.axis;
    let (u, v) = frame(up);
    let top = add(shape.anchor, scale3(up, l));
    let on_rock = rock(shape.anchor).abs() < ON_ROCK_M;

    // Mouths in a row, along which the disc is stretched
    let mouths: Vec<f32> = (0..shape.mouths.max(1))
        .map(|k| (k as f32 - 0.5 * (shape.mouths.max(1) - 1) as f32) * disc::MOUTHS_APART * big)
        .collect();
    let long = disc::LONGER * (mouths.len() - 1).min(2) as f32;
    let tilt = rand(1) * PI;
    // How far it reaches, and how much of it has to be folded away, by angle. Where two discs meet,
    // both end and stand up
    let reach: Vec<(f32, f32)> = (0..SIDES)
        .map(|j| {
            let a = j as f32 / SIDES as f32 * TAU;
            let r = big
                * (1.0
                    + long * (2.0 * (a - tilt)).cos()
                    + 0.05 * (2.0 * a + TAU * rand(2)).sin()
                    + 0.035 * (3.0 * a + TAU * rand(3)).sin()
                    + 0.02 * (5.0 * a + TAU * rand(4)).sin());
            let way = add(scale3(u, a.cos()), scale3(v, a.sin()));
            let mut ends = r;
            for &(q, other) in shape.near {
                let d = sub(q, top);
                // Far above or below, they pass over each other
                if dot(d, up).abs() > disc::PASS * big.max(other) {
                    continue;
                }
                let d = sub(d, scale3(up, dot(d, up)));
                let away = length(d).max(1e-4);
                let line = ((away * away + big * big - other * other) / (2.0 * away))
                    .max(disc::LEAST * rs);
                let facing = dot(way, d) / away;
                if facing > disc::FACES {
                    ends = ends.min(line * disc::OVERLAP / facing);
                }
            }
            (ends, (r / ends - 1.0).clamp(0.0, 1.0))
        })
        .collect();
    // Without corners where one neighbour follows on the next
    let reach: Vec<(f32, f32)> = (0..SIDES)
        .map(|j| {
            let near = [
                (SIDES - 2, 1.0),
                (SIDES - 1, 2.0),
                (0, 2.0),
                (1, 2.0),
                (2, 1.0),
            ];
            near.iter().fold((0.0, 0.0), |s, (k, w)| {
                let r = reach[(j + k) % SIDES];
                (s.0 + w / 8.0 * r.0, s.1 + w / 8.0 * r.1)
            })
        })
        .collect();

    let ring = |i: usize| (i as f32 / TOP as f32).powf(disc::RINGS);
    // How near a mouth is
    let lips = |x: f32, y: f32| -> f32 {
        let (s, c) = tilt.sin_cos();
        let (along, across) = (x * c + y * s, y * c - x * s);
        let wide = disc::MOUTH_M + disc::MOUTH * big;
        mouths
            .iter()
            .map(|m| (-((along - m).powi(2) + across.powi(2)) / (wide * wide)).exp())
            .fold(0.0, f32::max)
    };
    let out_of = |p: [f32; 3]| -> [f32; 3] {
        let g = uphill(rock, p);
        // Mostly the way the disc looks, so that it does not fold
        if length(g) < 1e-7 {
            up
        } else {
            normalize(add(normalize(g), scale3(up, disc::KEEPS)))
        }
    };
    let mut disc = Vec::with_capacity((TOP + 1) * W);
    let mut lip = Vec::with_capacity((TOP + 1) * W);
    for i in 0..=TOP {
        let f = ring(i);
        for j in 0..W {
            let a = (j % SIDES) as f32 / SIDES as f32 * TAU;
            let (ends, tight) = reach[j % SIDES];
            let (x, y) = (ends * f * a.cos(), ends * f * a.sin());
            let folds = 0.45 * (3.0 * a + TAU * rand(5)).sin()
                + 0.45 * (5.0 * a + TAU * rand(6) + 1.2 * f).sin()
                + 0.30 * (8.0 * a + TAU * rand(7) - 1.5 * f).sin();
            let near = lips(x, y);
            let z = big
                * (4.0 * style.bulge * f * f * (1.0 - f * f) - style.droop * f.powi(4)
                    + style.folds * f.powi(3) * folds * (1.0 + 1.2 * tight)
                    + 0.55 * tight * f.powi(3))
                + (disc::LIPS_M + disc::LIPS * big) * near;
            let mut p = add(top, add(add(scale3(u, x), scale3(v, y)), scale3(up, z)));
            if on_rock {
                // It lies over what is in its way
                let clear = disc::OVER_ROCK_M * smoothstep(0.0, 0.3, f);
                for _ in 0..disc::STEPS {
                    let short = clear - rock(p);
                    if short <= 0.0 {
                        break;
                    }
                    p = add(
                        p,
                        scale3(out_of(p), (disc::COVERS * short).min(disc::STEP_M)),
                    );
                }
            }
            disc.push(p);
            lip.push(near);
        }
    }
    // Pushed off the rock by itself, a point would stand out as a spike: each keeps six parts of its place and
    // takes one of each of its four neighbours
    for _ in 0..disc::SMOOTHED {
        let was = disc.clone();
        for i in 2..=TOP {
            for j in 0..W {
                let at = |i: usize, j: usize| was[i * W + j % SIDES];
                let out = if i < TOP { at(i + 1, j) } else { at(i, j) };
                let sum = add(
                    add(at(i, j + 1), at(i, j + SIDES - 1)),
                    add(at(i - 1, j), out),
                );
                disc[i * W + j] = add(scale3(at(i, j), 0.6), scale3(sum, 0.1));
            }
        }
    }

    // Rings of the whole skin, from the mouth over the rim to the foot
    let mut rows: Vec<Vec<[f32; 3]>> = disc.chunks(W).map(<[_]>::to_vec).collect();
    let mut tags: Vec<(f32, f32)> = (0..=TOP).map(|i| (PART_DISC, ring(i))).collect();
    let within = (rs * column::JOINS / big).min(0.8);
    let below = |f: f32, j: usize| {
        let at = (f.powf(1.0 / disc::RINGS) * TOP as f32).min(TOP as f32 - 1e-3);
        let (i, t) = (at as usize, at.fract());
        let p = add(
            scale3(disc[i * W + j], 1.0 - t),
            scale3(disc[(i + 1) * W + j], t),
        );
        // Thin at the rim, thicker towards the column
        let thick = THICK * (1.0 - 0.75 * f.powi(6)) + 0.12 * l * (1.0 - f).powi(2);
        add(p, scale3(up, -thick))
    };
    for i in 0..=UNDER {
        let f = lerp(0.995, within, i as f32 / UNDER as f32);
        rows.push((0..W).map(|j| below(f, j)).collect());
        tags.push((PART_UNDER, f));
    }
    // The column bends from the disc to the rock and widens at its foot, which is sunk in it
    let deep = if on_rock {
        column::SUNK_M
    } else {
        column::ON_GLASS_M
    };
    let foot = add(shape.anchor, scale3(shape.normal, -deep));
    let knee = add(shape.anchor, scale3(shape.normal, KNEE * l));
    let head = add(top, scale3(up, -THICK));
    let last = rows[rows.len() - 1].clone();
    for i in 1..=COLUMN {
        let t = i as f32 / COLUMN as f32;
        let s = 1.0 - t;
        let centre = bow(head, knee, foot, t);
        let n = normalize(add(scale3(up, s), scale3(shape.normal, t)));
        let row = (0..W).map(|j| {
            let a = (j % SIDES) as f32 / SIDES as f32 * TAU;
            let side = add(scale3(u, a.cos()), scale3(v, a.sin()));
            let side = normalize(sub(side, scale3(n, dot(side, n))));
            // Narrowest in the middle
            let r = rs
                * (0.86 + 0.40 * (2.0 * t - 0.8).max(0.0).powi(2) + 0.12 * s)
                * (1.0 + 0.05 * (4.0 * a + TAU * rand(8)).sin() + 0.03 * (9.0 * a).sin());
            let p = add(centre, scale3(side, r));
            // It leaves the underside in a round
            let blend = smoothstep(0.0, column::ROUND, t);
            let from = add(last[j], sub(centre, head));
            add(scale3(from, 1.0 - blend), scale3(p, blend))
        });
        rows.push(row.collect());
        tags.push((PART_COLUMN, s));
    }

    let mut m = ProcMesh::default();
    let count = rows.len();
    for (i, row) in rows.iter().enumerate() {
        for j in 0..W {
            let (before, after) = (&rows[i.saturating_sub(1)], &rows[(i + 1).min(count - 1)]);
            let along = sub(after[j], before[j]);
            let round = sub(row[(j + 1) % SIDES], row[(j + SIDES - 1) % SIDES]);
            let n = if i == 0 {
                up
            } else {
                normalize(cross(along, round))
            };
            let near = if i <= TOP { lip[i * W + j] } else { 0.0 };
            let (part, f) = tags[i];
            let turn = j as f32 / SIDES as f32;
            m.push_vertex(row[j], n, [part, f], [turn, near], [1.0; 4]);
        }
    }
    for i in 0..count as u32 - 1 {
        for j in 0..SIDES as u32 {
            let w = W as u32;
            let q = i * w + j;
            m.push_tri_oriented(q, q + 1, q + w + 1);
            m.push_tri_oriented(q, q + w + 1, q + w);
        }
    }

    // Between the four vertices around a place on the disc: where it is, the way it looks, and
    // how near a mouth is
    let on = |f: f32, turn: f32| {
        let a = f.clamp(0.0, 1.0).powf(1.0 / disc::RINGS) * TOP as f32;
        let b = turn.rem_euclid(1.0) * SIDES as f32;
        let (i, j) = ((a as usize).min(TOP - 1), (b as usize).min(SIDES - 1));
        let (a, b) = (a - i as f32, b - j as f32);
        let q = i * W + j;
        let mix = |of: &[[f32; 3]]| {
            let row = |q: usize| add(scale3(of[q], 1.0 - b), scale3(of[q + 1], b));
            add(scale3(row(q), 1.0 - a), scale3(row(q + W), a))
        };
        (mix(&m.positions), normalize(mix(&m.normals)), lip[q])
    };
    let mean = reach.iter().map(|r| r.0 * r.0).sum::<f32>() / SIDES as f32;
    let room = style.apart_mm.map(|a| a * M_PER_MM);
    // Strewn over the skin evenly, at least so far apart: the folded and drooping rim has more skin
    // than the disc is wide, and so more tentacles
    let mut skin = vec![0.0_f32; TOP * SIDES + 1];
    for k in 0..TOP * SIDES {
        let at = |i: usize, j: usize| disc[i * W + j];
        let (i, j) = (k / SIDES, k % SIDES);
        let across = [
            sub(at(i + 1, j + 1), at(i, j)),
            sub(at(i + 1, j), at(i, j + 1)),
        ];
        skin[k + 1] = skin[k] + 0.5 * length(cross(across[0], across[1]));
    }
    let all = skin[TOP * SIDES];
    let tries = (stubs::TRIES * all / (room[0] * room[0])) as usize;
    let mut list: Vec<Polyp> = Vec::with_capacity(MOST_TENTACLES);
    let mut taken: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let cell = |p: [f32; 3]| p.map(|x| (x / room[0]).floor() as i32);
    for i in 0..tries {
        if list.len() >= MOST_TENTACLES {
            break;
        }
        let r = |k: i32| hash_f32(hash3(i as i32, k, 73, shape.seed));
        let share = (i as f32 * GOLDEN_SHARE + rand(9)).fract() * all;
        let k = skin.partition_point(|a| *a < share).clamp(1, TOP * SIDES) - 1;
        let (a, b) = (ring(k / SIDES), ring(k / SIDES + 1));
        let f = (a * a + (b * b - a * a) * r(1)).sqrt().min(stubs::OUT_TO);
        let (pos, normal, near) = on(f, ((k % SIDES) as f32 + r(2)) / SIDES as f32);
        if near > stubs::OFF_MOUTH || (style.bare[0]..style.bare[1]).contains(&f) {
            continue;
        }
        let c = cell(pos);
        let crowded = (0..27).any(|q| {
            let at = [c[0] + q % 3 - 1, c[1] + q / 3 % 3 - 1, c[2] + q / 9 - 1];
            let there = taken.get(&at).map_or(&[][..], |v| v);
            there
                .iter()
                .any(|&o| length(sub(list[o].pos, pos)) < room[0])
        });
        if crowded {
            continue;
        }
        taken.entry(c).or_default().push(list.len());
        let lean = stubs::LEANS * (r(3) - 0.5);
        list.push(Polyp {
            pos,
            normal: normalize(add(
                normal,
                add(scale3(u, lean), scale3(v, stubs::LEANS * (r(4) - 0.5))),
            )),
            size: stubs::SIZES[0] + stubs::SIZES[1] * r(5),
            height: f,
            random: r(6),
        });
    }
    for t in &mut list {
        t.pos = sub(t.pos, scale3(t.normal, stubs::ROOT_M));
    }
    if room[1] > 0.0 {
        let n = (TAU * mean.sqrt() * stubs::RIM / room[1]) as usize;
        for i in 0..n {
            let r = |k: i32| hash_f32(hash3(i as i32, k, 79, shape.seed));
            let turn = (i as f32 + 0.3 * (r(1) - 0.5)) / n as f32;
            let (pos, normal, _) = on(stubs::FRINGE_AT, turn);
            let (inner, _, _) = on(0.90, turn);
            let out = normalize(sub(pos, inner));
            list.push(Polyp {
                pos,
                normal: normalize(add(scale3(out, 0.8 + 0.4 * r(2)), scale3(normal, 0.55))),
                size: stubs::FRINGE_SIZES[0] + stubs::FRINGE_SIZES[1] * r(3),
                height: 1.0,
                random: r(4),
            });
        }
    }
    (m, list)
}

/// One tentacle. `detail`: 2 for a view close by, 0 from afar.
pub fn tentacle_mesh(kind: Tentacle, detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [3, 6, 10][detail];
    // Radius and height (mm) from the root to the tip, drawn after photographs
    let profile: Vec<(f32, f32)> = match (kind, detail) {
        (Tentacle::Wart, 0) => vec![(0.62, -0.05), (0.30, 0.42)],
        (Tentacle::Wart, _) => vec![(0.75, -0.08), (0.56, 0.16), (0.42, 0.40), (0.20, 0.55)],
        (Tentacle::Finger, 0) => vec![(0.80, -0.2), (0.66, 3.0)],
        (Tentacle::Finger, 1) => vec![(0.82, -0.2), (0.55, 1.2), (0.53, 2.6), (0.40, 3.4)],
        (Tentacle::Finger, _) => vec![
            (0.84, -0.2),
            (0.62, 0.6),
            (0.53, 1.3),
            (0.50, 2.0),
            (0.54, 2.7),
            (0.50, 3.2),
            (0.30, 3.5),
        ],
        (Tentacle::Bead, 0) => vec![(0.45, -0.1), (0.95, 1.05), (0.45, 1.80)],
        (Tentacle::Bead, _) => {
            let rings = [0, 5, 8][detail];
            let ball = (0..rings).map(|i| {
                let a = lerp(0.45, 2.85, i as f32 / (rings - 1) as f32);
                (0.93 * a.sin(), 1.12 - 0.93 * a.cos())
            });
            std::iter::once((0.46, -0.1)).chain(ball).collect()
        }
    };
    lathe(
        &mut m,
        &profile,
        sides,
        [0.0; 3],
        [0.0, 1.0, 0.0],
        [0.0, 1.0],
    );
    if kind == Tentacle::Finger && detail > 0 {
        // Knobs of a forked one; the shader draws them in on the others
        for (turn, y, out) in [(0.1_f32, 1.3, 1.45), (0.55, 1.9, 1.20)] {
            let way = normalize([(turn * TAU).cos(), 0.75, (turn * TAU).sin()]);
            let twig: Vec<(f32, f32)> = [(0.50, 0.0), (0.46, 0.6), (0.43, 0.85), (0.22, 1.0)]
                .iter()
                .map(|(r, l)| (*r, l * out))
                .collect();
            let base = m.vertex_count();
            lathe(&mut m, &twig, sides - 1, [0.0, y, 0.0], way, [0.6, 1.0]);
            for i in base..m.vertex_count() {
                m.uv2s[i][1] = y;
            }
        }
    }
    m
}

/// A round body with the given (radius, height), closed at the tip.
fn lathe(
    m: &mut ProcMesh,
    profile: &[(f32, f32)],
    sides: usize,
    root: [f32; 3],
    way: [f32; 3],
    along: [f32; 2],
) {
    let (u, v) = frame(way);
    let high = profile[profile.len() - 1].1 + 0.4 * profile[profile.len() - 1].0;
    let base = m.vertex_count() as u32;
    let place = |y: f32| lerp(along[0], along[1], (y / high).clamp(0.0, 1.0));
    for (i, &(r, y)) in profile.iter().enumerate() {
        let (a, b) = (
            profile[i.saturating_sub(1)],
            profile[(i + 1).min(profile.len() - 1)],
        );
        let (dr, dy) = (b.0 - a.0, b.1 - a.1);
        for k in 0..sides {
            let turn = k as f32 / sides as f32;
            let (sin, cos) = (turn * TAU).sin_cos();
            let side = add(scale3(u, cos), scale3(v, sin));
            let p = add(root, add(scale3(side, r), scale3(way, y)));
            let n = normalize(add(scale3(side, dy), scale3(way, -dr)));
            m.push_vertex(p, n, [PART_TENTACLE, place(y)], [turn, 0.0], [1.0; 4]);
        }
    }
    let s = sides as u32;
    for i in 0..profile.len() as u32 - 1 {
        for k in 0..s {
            let (a, b) = (base + i * s, base + (i + 1) * s);
            let k1 = (k + 1) % s;
            m.push_tri_oriented(a + k, b + k, b + k1);
            m.push_tri_oriented(a + k, b + k1, a + k1);
        }
    }
    let tip = add(root, scale3(way, high));
    let tip = m.push_vertex(tip, way, [PART_TENTACLE, along[1]], [0.0; 2], [1.0; 4]);
    let last = base + (profile.len() as u32 - 1) * s;
    for k in 0..s {
        m.push_tri_oriented(last + k, last + (k + 1) % s, tip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(near: &[([f32; 3], f32)]) -> MushroomShape<'_> {
        MushroomShape {
            seed: 11,
            anchor: [0.0, 0.1, 0.0],
            normal: [0.0, 1.0, 0.0],
            axis: [0.0, 1.0, 0.0],
            radius: 0.009,
            length: 0.010,
            disc: 0.024,
            mouths: 1,
            near,
        }
    }

    #[test]
    fn a_disc_lies_over_the_rock_with_tentacles_on_it() {
        // A flat rock with a boulder beside the foot
        let rock = |p: [f32; 3]| (p[1] - 0.1).min(length(sub(p, [0.019, 0.104, 0.0])) - 0.009);
        for (style, most) in [(DISCOSOMA, 600), (RHODACTIS, 1100), (RICORDEA, 1500)] {
            let (m, list) = mushroom_mesh(&style, &shape(&[]), &rock);
            m.validate().unwrap();
            assert!((150..most).contains(&list.len()), "{}", list.len());
            let tops = (TOP + 1) * W;
            for p in &m.positions[..tops] {
                assert!(rock(*p) > 0.0005, "disc in the rock: {}", rock(*p));
            }
            // The foot ends in the rock
            assert!(m.positions[m.vertex_count() - W..]
                .iter()
                .all(|p| p[1] < 0.1));
            let out = (0..tops).filter(|&i| m.normals[i][1] > 0.0).count();
            assert!(out * 10 > tops * 9, "{out} of {tops} look up");
            for t in &list {
                assert!((length(t.normal) - 1.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn neighbours_do_not_grow_through_each_other() {
        let rock = |p: [f32; 3]| p[1] - 0.1;
        let other = [([0.032, 0.110, 0.0], 0.024)];
        let (m, _) = mushroom_mesh(&DISCOSOMA, &shape(&other), &rock);
        let far = m.positions.iter().map(|p| p[0]).fold(0.0, f32::max);
        assert!((0.013..0.0185).contains(&far), "{far}");
        let back = m.positions.iter().map(|p| -p[0]).fold(0.0, f32::max);
        assert!(back > 0.021, "{back}");
    }

    #[test]
    fn tentacles_are_light_from_afar() {
        for kind in [Tentacle::Wart, Tentacle::Finger, Tentacle::Bead] {
            for (detail, most) in [(0, 20), (1, 120), (2, 260)] {
                let m = tentacle_mesh(kind, detail);
                m.validate().unwrap();
                let tris = m.indices.len() / 3;
                assert!(tris < most, "{kind:?} {detail}: {tris}");
            }
        }
    }
}
