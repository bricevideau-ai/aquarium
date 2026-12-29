//! Plating stony corals: one thin sheet that winds up a short column like a loose scroll.
//!
//! The spokes of the sheet are the branches of the colony ([`crate::coral::Branch`]) after the
//! first, which is the column. They start one above the other along a spiral and run outwards;
//! neighbours are joined by triangles as they lengthen, and where they drift apart a new spoke
//! starts between them. The rim grows fastest in the light and in lobes, rises and falls in soft
//! waves, and stops where something is in its way. When the last spoke is long enough the next one
//! starts above it, so the scroll winds on while its older turns widen.
//!
//! The coral lives on the upper face; the lower one carries thin tissue with hardly a polyp, which
//! counts as [`UNDERSIDE`] of its surface (assumed).

use reef_kernels::sdf_math::fbm_3d;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

use crate::coral::{free_way, widen_base, young_branch, Branch, Colony, Node, ROUND_M, SPROUT_M};
use crate::vec3::{cross, dist, dot, normalize, sub};

/// Living surface of the lower face relative to the upper one.
const UNDERSIDE: f32 = 0.3;
/// Angle between spokes at the column (rad), how much higher each turn of the scroll starts (m),
/// and the radius of the column (m). All assumed, by the look of the coral.
const SPOKE_TURN: f32 = 0.24;
const TURN_RISE: f32 = 0.0115;
const COLUMN_R: f32 = 0.0050;
/// The first spokes start this far above the rock, and as many turns are there at the start.
const FIRST_RISE: f32 = 0.0060;
const FIRST_TURNS: f32 = 1.15;
/// The next spoke starts when the last one is this long (m), up to so many turns.
const NEXT_AT: f32 = 0.0016;
const MOST_TURNS: f32 = 4.0;
/// A spoke starts between two whose rims are further apart than this many steps; the sheet tears
/// where they are further apart than the second.
const PART: f32 = 1.7;
const TEAR: f32 = 3.4;
const MAX_NODES: usize = 6000;
/// Most rounds of growth of a piece before it is put in.
const MOST_ROUNDS: usize = 600;
/// A spoke starts this far out, relative to the radius of the column, and rises this much for each metre out. The
/// column ends this far above it (m).
const ROOT: f32 = 0.7;
const START_RISE: f32 = 0.75;
const COLUMN_ABOVE_M: f32 = 0.001;
/// Room that the column needs to go on: to the surface, and at this height above it to the rock (m).
const SURFACE_M: f32 = 0.03;
const LOOK_UP_M: f32 = 0.012;
const ROCK_M: f32 = 0.010;
/// How fast a part of the sheet with its full thickness still thickens, relative to a thin one.
const STILL_THICKENS: f32 = 0.05;

/// The outline and the waves of the sheet. By eye.
mod shape {
    /// Lobes of the rim: how many waves there are to a metre, how strong they are, and the limits of what they
    /// change.
    pub const LOBES_PER_M: f32 = 32.0;
    pub const LOBES: f32 = 1.1;
    pub const LOBE_LIMITS: [f32; 2] = [0.35, 1.7];
    /// A spoke that lags one step behind its neighbours grows this much faster, within these limits.
    pub const CATCHES_UP: f32 = 1.5;
    pub const PACE_LIMITS: [f32; 2] = [0.3, 2.0];
    /// Neighbours on each side that share their light and their way.
    pub const NEIGHBOURS: usize = 2;
    /// Waves up and down: how many to a metre across and up, and how strong (rad).
    pub const WAVES_PER_M: [f32; 2] = [26.0, 13.0];
    pub const WAVES: f32 = 1.5;
    /// How steeply a spoke rises at the column (rad), and how much less so from this length on (m).
    pub const STEEP: f32 = 0.62;
    pub const FLATTENS: f32 = 0.36;
    pub const FLAT_FROM_M: f32 = 0.030;
    /// It turns away from rock nearer than this (m), this strongly.
    pub const SHY_M: f32 = 0.012;
    pub const OFF_ROCK: f32 = 1.2;
    /// And away from other turns of the scroll nearer than this (m): spokes this many places on.
    pub const TURN_GAP_M: f32 = 0.009;
    pub const OFF_TURN: f32 = 0.25;
    pub const SAME_TURN: usize = 8;
    /// The next step: the way it had, that of its neighbours, and the way it should have.
    pub const KEEPS: f32 = 0.4;
    pub const FOLLOWS: f32 = 0.6;
    pub const TURNS: f32 = 0.45;
}

/// A point of a colony: branch and node.
type At = (u32, u32);

/// How the spokes hang together.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Sheet {
    /// Spokes from the lowest along the spiral (indices into the branches).
    order: Vec<u32>,
    /// Between each spoke and the next, the points where the sheet between them ends for now.
    seams: Vec<Option<(At, At)>>,
    /// Triangles between the points.
    pub tris: Vec<[At; 3]>,
    /// Angle of the next spoke (rad).
    next_turn: f32,
    first_turn: f32,
}

fn node(c: &Colony, at: At) -> &Node {
    &c.branches[at.0 as usize].nodes[at.1 as usize]
}

/// Middle, one-sided area and normal of each triangle.
pub(crate) fn pieces(c: &Colony) -> impl Iterator<Item = ([f32; 3], f32, [f32; 3])> + '_ {
    c.sheet.tris.iter().map(|t| {
        let [p, q, r] = t.map(|at| node(c, at).pos);
        let n = cross(sub(q, p), sub(r, p));
        let twice = dot(n, n).sqrt();
        (
            std::array::from_fn(|k| (p[k] + q[k] + r[k]) / 3.0),
            0.5 * twice,
            normalize(n),
        )
    })
}

/// The sheet in small pieces: middle, one-sided area and normal. A triangle can be longer than a cell
/// of the flow grid, so each is split in four.
pub(crate) fn crumbs(c: &Colony) -> impl Iterator<Item = ([f32; 3], f32, [f32; 3])> + '_ {
    c.sheet
        .tris
        .iter()
        .zip(pieces(c))
        .flat_map(|(t, (mid, face, normal))| {
            let outer = t.map(|at| {
                let p = node(c, at).pos;
                std::array::from_fn(|k| 0.5 * (mid[k] + p[k]))
            });
            [mid, outer[0], outer[1], outer[2]].map(|p| (p, 0.25 * face, normal))
        })
}

/// Side of the column.
fn column_area(c: &Colony) -> f32 {
    let nodes = &c.branches[0].nodes;
    nodes
        .windows(2)
        .map(|w| PI * (w[0].radius + w[1].radius) * dist(w[0].pos, w[1].pos))
        .sum()
}

/// Living surface without the crust on the rock (m^2).
pub(crate) fn area(c: &Colony) -> f32 {
    let top: f32 = pieces(c).map(|p| p.1).sum();
    (1.0 + UNDERSIDE) * top + column_area(c)
}

/// Surface that each node stands for (m^2); sums to [`area`].
pub(crate) fn node_areas(c: &Colony) -> Vec<Vec<f32>> {
    let mut a: Vec<Vec<f32>> = c
        .branches
        .iter()
        .map(|b| vec![0.0; b.nodes.len()])
        .collect();
    let share = column_area(c) / a[0].len() as f32;
    a[0].fill(share);
    for (t, (_, face, _)) in c.sheet.tris.iter().zip(pieces(c)) {
        for at in t {
            a[at.0 as usize][at.1 as usize] += (1.0 + UNDERSIDE) * face / 3.0;
        }
    }
    a
}

/// Skeleton of sheet and column (m^3).
pub(crate) fn volume(c: &Colony) -> f32 {
    let column: f32 = c.branches[0]
        .nodes
        .windows(2)
        .map(|w| PI * w[0].radius * w[1].radius * dist(w[0].pos, w[1].pos))
        .sum();
    let faces = c.sheet.tris.iter().zip(pieces(c));
    column
        + faces
            .map(|(t, (_, face, _))| {
                let thick: f32 = t.iter().map(|at| 2.0 * node(c, *at).radius).sum();
                face * thick / 3.0
            })
            .sum::<f32>()
}

/// Turn the only branch of a new colony into a column with the first turn of the scroll, and let
/// it grow until it is `width_m` across.
pub(crate) fn plant(colonies: &mut [Colony], k: usize, width_m: f32, baked: &BakedAquascape) {
    let c = &mut colonies[k];
    let t = c.traits();
    let turn = TAU * c.random();
    c.sheet = Sheet {
        next_turn: turn,
        first_turn: turn,
        ..Default::default()
    };
    let column = &mut c.branches[0];
    column.growing = false;
    for n in &mut column.nodes {
        n.radius = COLUMN_R;
    }
    while colonies[k].sheet.next_turn < turn + FIRST_TURNS * TAU {
        add_spoke(&mut colonies[k]);
    }
    let step = ROUND_M;
    for _ in 0..MOST_ROUNDS {
        if colonies[k].size_m()[1] >= width_m {
            break;
        }
        let rim: f32 = rims(&colonies[k]).iter().map(|r| r.1 * r.2).sum();
        let volume = step * rim * 2.0 * t.tip_r / t.tip_share;
        grow(colonies, k, volume, step / t.tip_max, baked);
    }
}

/// Start the next spoke at the upper end of the scroll.
fn add_spoke(c: &mut Colony) {
    let t = c.traits();
    let turn = c.sheet.next_turn;
    c.sheet.next_turn += SPOKE_TURN;
    let rise = FIRST_RISE + TURN_RISE * (turn - c.sheet.first_turn) / TAU;
    let out = [turn.cos(), 0.0, turn.sin()];
    let at = |r: f32, up: f32| {
        let mut p = c.anchor;
        p[0] += r * out[0];
        p[1] += up;
        p[2] += r * out[2];
        p
    };
    let dir = normalize([out[0], START_RISE, out[2]]);
    let root = Node {
        pos: at(ROOT * COLUMN_R, rise),
        radius: t.tip_r,
        open: 1.0,
        flesh: 1.0,
    };
    // The column reaches just above it
    let top = at(0.0, rise + COLUMN_ABOVE_M);
    let column = &mut c.branches[0];
    if column.tip().pos[1] < top[1] {
        let next = Node {
            pos: top,
            ..*column.tip()
        };
        column.nodes.push(next);
    }
    c.branches
        .push(young_branch(root, dir, t.tip_r, f32::MAX, 1));
    let new = c.branches.len() as u32 - 1;
    if let Some(&last) = c.sheet.order.last() {
        let tip = c.branches[last as usize].nodes.len() as u32 - 1;
        c.sheet.tris.push([(last, 0), (last, tip), (new, 0)]);
        c.sheet.tris.push([(last, tip), (new, 1), (new, 0)]);
        c.sheet.seams.push(Some(((last, tip), (new, 1))));
    }
    c.sheet.order.push(new);
}

/// Per spoke: place in the spiral, share in the growth of the rim, and width of the rim it stands
/// for (m).
fn rims(c: &Colony) -> Vec<(usize, f32, f32)> {
    let order = &c.sheet.order;
    let spoke = |i: usize| &c.branches[order[i] as usize];
    let lit = |i: usize| {
        let b = spoke(i);
        let p = b.tip().pos;
        let k = shape::LOBES_PER_M;
        // Lobes: a slow wave along the rim, the same for years
        let lobe = 1.0 + shape::LOBES * fbm_3d(p[0] * k, p[1] * k, p[2] * k, 2, c.seed);
        b.tip().open * lobe.clamp(shape::LOBE_LIMITS[0], shape::LOBE_LIMITS[1])
    };
    let n = order.len();
    (0..n)
        .filter(|&i| spoke(i).growing)
        .map(|i| {
            // Neighbours share their means, and one that lags behind catches up
            let near = i.saturating_sub(shape::NEIGHBOURS)..(i + shape::NEIGHBOURS + 1).min(n);
            let count = near.len() as f32;
            let mean = near.clone().map(lit).sum::<f32>() / count;
            let out = |i: usize| {
                let d = sub(spoke(i).tip().pos, c.anchor);
                (d[0] * d[0] + d[2] * d[2]).sqrt()
            };
            let lag = near.map(out).sum::<f32>() / count - out(i);
            let share = mean
                * (1.0 + shape::CATCHES_UP * lag / c.traits().step_m)
                    .clamp(shape::PACE_LIMITS[0], shape::PACE_LIMITS[1]);
            let half = |j: Option<usize>| {
                let gap = j
                    .filter(|j| *j < n)
                    .map_or(0.0, |j| dist(spoke(i).tip().pos, spoke(j).tip().pos));
                0.5 * gap.min(PART * c.traits().step_m)
            };
            (i, share, half(i.checked_sub(1)) + half(Some(i + 1)))
        })
        .collect()
}

/// Turn the aragonite that a plating colony `k` laid down (`volume`, m^3) into a wider and thicker
/// sheet.
pub(crate) fn grow(
    colonies: &mut [Colony],
    k: usize,
    volume: f32,
    dt_s: f32,
    baked: &BakedAquascape,
) {
    if volume <= 0.0 {
        return;
    }
    let c = &mut colonies[k];
    let t = c.traits();
    let mut thicken = widen_base(c, (1.0 - t.tip_share) * volume, dt_s);

    let rim = rims(c);
    let face = |width: f32| 2.0 * t.tip_r * width;
    let sum: f32 = rim.iter().map(|r| r.1 * face(r.2)).sum();
    let mut used = 0.0;
    let mut moved: Vec<usize> = Vec::new();
    for (i, share, width) in rim {
        let longer = (t.tip_share * volume * share / sum.max(1e-12)).min(t.tip_max * dt_s);
        used += longer * face(width);
        let b = &mut c.branches[c.sheet.order[i] as usize];
        let dir = b.dir;
        let tip = b.nodes.last_mut().expect("nodes");
        for (q, d) in tip.pos.iter_mut().zip(dir) {
            *q += longer * d;
        }
        moved.push(c.sheet.order[i] as usize);
    }
    thicken += t.tip_share * volume - used;

    // Thin parts first
    let full = t.full_r.unwrap_or(t.tip_r);
    let need = |r: f32| (1.0 - r / full).max(STILL_THICKENS);
    let areas = node_areas(c);
    let spokes = || c.branches.iter().zip(&areas).skip(1);
    let side: f32 = spokes()
        .flat_map(|(b, a)| {
            let n = b.nodes.len() - b.growing as usize;
            b.nodes[..n].iter().zip(a)
        })
        .map(|(q, a)| 2.0 * a / (1.0 + UNDERSIDE) * need(q.radius))
        .sum();
    let dr = thicken / side.max(1e-8);
    for b in &mut c.branches[1..] {
        let n = b.nodes.len() - b.growing as usize;
        for q in &mut b.nodes[..n] {
            q.radius += dr * need(q.radius);
        }
    }

    for i in moved {
        let b = &colonies[k].branches[i];
        let n = b.nodes.len();
        if dist(b.nodes[n - 2].pos, b.nodes[n - 1].pos) >= t.step_m {
            advance(colonies, k, i, baked);
        }
    }
    let c = &mut colonies[k];
    let last = *c.sheet.order.last().expect("planted") as usize;
    let turns = (c.sheet.next_turn - c.sheet.first_turn) / TAU;
    if (c.branches[last].length_m() > NEXT_AT || !c.branches[last].growing)
        && turns < MOST_TURNS
        && room_above(&colonies[k], baked)
    {
        add_spoke(&mut colonies[k]);
    }
}

/// The column can still rise.
fn room_above(c: &Colony, baked: &BakedAquascape) -> bool {
    let p = c.branches[0].tip().pos;
    let above = [p[0], p[1] + LOOK_UP_M, p[2]];
    baked.field.tank.water_surface_y - p[1] > SURFACE_M
        && baked.field.eval_rock_sdf(above) > ROCK_M
        && c.node_count() < MAX_NODES
}

/// The rim of spoke `i` has moved on by one step: join it to its neighbours, turn it, or stop it.
fn advance(colonies: &mut [Colony], k: usize, i: usize, baked: &BakedAquascape) {
    let c = &colonies[k];
    let t = c.traits();
    let b = &c.branches[i];
    let tip = *b.tip();
    let length = b.length_m();
    let place = c.sheet.order.iter().position(|o| *o as usize == i);
    let place = place.expect("a spoke is on the spiral");

    // Outwards; steep at first, then flatter, in waves that grow with the distance
    let away = [tip.pos[0] - c.anchor[0], 0.0, tip.pos[2] - c.anchor[2]];
    let away = normalize(away);
    let p = tip.pos;
    let [across, up] = shape::WAVES_PER_M;
    let wave = fbm_3d(p[0] * across, p[1] * up, p[2] * across, 2, c.seed ^ 0x5a);
    let settled = (length / shape::FLAT_FROM_M).min(1.0);
    let steep = shape::STEEP - shape::FLATTENS * settled + shape::WAVES * wave * settled;
    let mut goal = [away[0] * steep.cos(), steep.sin(), away[2] * steep.cos()];
    let rock = baked.field.eval_rock_sdf(p);
    if rock < shape::SHY_M {
        let off = shape::OFF_ROCK * (1.0 - rock.max(0.0) / shape::SHY_M);
        let n = baked.field.eval_rock_normal(p);
        for a in 0..3 {
            goal[a] += off * n[a];
        }
    }
    // Above the turn below, not into it
    for (j, o) in c.sheet.order.iter().enumerate() {
        if j.abs_diff(place) < shape::SAME_TURN {
            continue;
        }
        for n in &c.branches[*o as usize].nodes {
            let d = sub(p, n.pos);
            let l = dot(d, d).sqrt();
            if l < shape::TURN_GAP_M {
                goal[1] += shape::OFF_TURN * (1.0 - l / shape::TURN_GAP_M) * d[1].signum();
            }
        }
    }
    let goal = normalize(goal);
    // Neighbours go the same way, or the rim would fray
    let order = &c.sheet.order;
    let near =
        place.saturating_sub(shape::NEIGHBOURS)..(place + shape::NEIGHBOURS + 1).min(order.len());
    let near = near.map(|j| c.branches[order[j] as usize].dir);
    let mean = near.fold([0.0; 3], |m, d| std::array::from_fn(|a| m[a] + d[a]));
    let mean = normalize(mean);
    let dir = std::array::from_fn(|a| {
        shape::KEEPS * b.dir[a] + shape::FOLLOWS * mean[a] + shape::TURNS * goal[a]
    });
    let dir = normalize(dir);

    // Its neighbours in the sheet are not in its way
    let skip = |o: usize| {
        let at = c.sheet.order.iter().position(|q| *q as usize == o);
        at.is_none_or(|at| at.abs_diff(place) < shape::SAME_TURN)
    };
    let stuck = free_way(colonies, k, skip, p, dir, tip.radius, baked) < t.gap_m;
    let c = &mut colonies[k];
    if stuck || c.node_count() >= MAX_NODES {
        c.branches[i].growing = false;
        return;
    }
    let b = &mut c.branches[i];
    b.dir = dir;
    b.nodes.push(Node {
        pos: std::array::from_fn(|a| p[a] + SPROUT_M * dir[a]),
        ..tip
    });
    let new = (i as u32, b.nodes.len() as u32 - 1);

    // The sheet on both sides follows, and splits where the spokes have drifted apart
    if place + 1 < c.sheet.order.len() {
        follow(c, place, new, true);
    }
    if place > 0 {
        follow(c, place - 1, new, false);
    }
}

/// One of the two spokes at seam `s` has a `new` point (`first`: the earlier one along the spiral).
fn follow(c: &mut Colony, s: usize, new: At, first: bool) {
    let Some((a, b)) = c.sheet.seams[s] else {
        return;
    };
    let step = c.traits().step_m;
    let (old, other) = if first { (a, b) } else { (b, a) };
    let apart = dist(node(c, new).pos, node(c, other).pos);
    if apart > TEAR * step {
        c.sheet.seams[s] = None;
        return;
    }
    c.sheet.tris.push(if first {
        [old, new, other]
    } else {
        [old, other, new]
    });
    let (a, b) = if first { (new, b) } else { (a, new) };
    c.sheet.seams[s] = Some((a, b));
    let ends = [a, b].map(|at| &c.branches[at.0 as usize]);
    if apart < PART * step || !ends.iter().all(|e: &&Branch| e.growing) {
        return;
    }
    // A spoke between them
    let (na, nb) = (*node(c, a), *node(c, b));
    let mid =
        |p: [f32; 3], q: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| 0.5 * (p[k] + q[k])) };
    let root = Node {
        pos: mid(na.pos, nb.pos),
        radius: 0.5 * (na.radius + nb.radius),
        open: 0.5 * (na.open + nb.open),
        flesh: 1.0,
    };
    let dir = normalize(mid(ends[0].dir, ends[1].dir));
    let tip_r = c.traits().tip_r;
    c.branches.push(young_branch(root, dir, tip_r, f32::MAX, 1));
    let m = c.branches.len() as u32 - 1;
    c.sheet.tris.push([a, (m, 0), b]);
    c.sheet.tris.push([a, (m, 1), (m, 0)]);
    c.sheet.tris.push([(m, 0), (m, 1), b]);
    c.sheet.order.insert(s + 1, m);
    c.sheet.seams[s] = Some((a, (m, 1)));
    c.sheet.seams.insert(s + 1, Some(((m, 1), b)));
}
