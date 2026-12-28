//! How *Acropora* builds: each branch has one leading polyp at its tip, the axial one, that keeps
//! going, while side branches bud from the small polyps below it. The other branching corals
//! ([`crate::coral`]) fork their tips in two instead.
//!
//! There are two kinds of branches. Limbs carry the colony outwards and never stop by themselves.
//! Branchlets stand up from them towards the light and end at a set length. How steep the limbs
//! are, how far apart the buds sit and how long the branchlets get ([`Habit`]) makes a thicket of
//! staghorn, a cushion, a table or a cluster of fingers.
//!
//! The numbers of a [`Habit`] are set by eye after pictures of each species.

use reef_procgen::BakedAquascape;
use std::f32::consts::{PI, TAU};

use crate::coral::{
    boxes_beside, free_among, lerp, things_near, young_branch, Bounds, Branch, Colony, Node,
    SPROUT_M,
};
use crate::vec3::{beside, cross, dist, dot, normalize, sub};

/// The way a species grows.
#[derive(Clone, Copy, Debug)]
pub struct Habit {
    /// Limbs that start from the foot.
    pub limbs: usize,
    /// Height of the stem they start from (m).
    pub stem_m: f32,
    /// How steeply a limb climbs (rad), and how firmly it holds that way (per step).
    pub climb: f32,
    pub hold: f32,
    /// How firmly branchlets turn upwards (per step).
    pub upright: f32,
    /// Way between the limbs, and between the branchlets, that bud from a limb, and between
    /// branchlets that bud from a branchlet (m).
    pub limb_every_m: f32,
    pub branchlet_every_m: f32,
    pub twig_every_m: f32,
    /// Angle between a bud and the branch it grows from (rad).
    pub bud_angle: f32,
    /// Shortest and longest branchlets (m).
    pub branchlet_m: [f32; 2],
    /// How fast branchlets lengthen, relative to limbs.
    pub branchlet_pace: f32,
    /// Limbs do not grow over or under each other, which makes a table of one layer.
    pub one_layer: bool,
    /// How crooked it all is.
    pub crooked: f32,
}

/// A limb never comes to the length at which it would end.
const NEVER: f32 = f32::MAX;
/// A branch this short is still too close to the one it buds from to keep clear of it (m).
const CLOSE_M: f32 = 0.014;
/// A bud comes out this many points behind the tip.
const BEHIND: usize = 3;
/// Limbs of one layer stop within this of another above or below them, seen from above (m).
const UNDER_M: f32 = 0.004;
/// Branches turn away from others nearer than this (m).
const SHY_M: f32 = 0.013;
/// How strongly, and how strongly from rock nearer than this (m).
const APART: f32 = 0.25;
const OFF_ROCK: f32 = 0.4;
const ROCK_SHY_M: f32 = 0.012;
/// Nearer to the axis of the colony than this (m) a limb keeps its way.
const OVER_FOOT_M: f32 = 0.003;
/// How much a limb of a table keeps to its own way, relative to the way outwards.
const ASKEW: f32 = 2.0;
/// First limbs climb at least this steeply (rad), and lean this much with the normal of the rock, more if they
/// would run into it.
const LEAST_CLIMB: f32 = 0.35;
const LEANS: f32 = 0.3;
const LEANS_OFF: f32 = 1.3;
/// Of the gap that its species keeps, what a branch this close to its foot needs.
const GAP_AT_FOOT: f32 = 0.3;
/// Ways for a bud that are tried, and gaps it needs free. Room beyond the first counts no more (m); the way it
/// likes is worth as much as the second.
const BUD_WAYS: usize = 10;
const BUD_ROOM: f32 = 2.0;
const ENOUGH_ROOM_M: f32 = 0.012;
const LIKED_WAY_M: f32 = 0.010;

/// Buds keep coming on this much of the outer end of a branch (m, by eye: below it an old colony is bare
/// stems).
const FILLS_M: f32 = 0.05;

fn is_limb(b: &Branch) -> bool {
    b.fork_at == NEVER
}

/// How fast this branch lengthens, relative to a limb.
pub(crate) fn pace(h: &Habit, b: &Branch) -> f32 {
    if is_limb(b) {
        1.0
    } else {
        h.branchlet_pace
    }
}

/// A unit vector that leans by `angle` from `axis`, turned by `turn` around it.
fn leaning(axis: [f32; 3], angle: f32, turn: f32) -> [f32; 3] {
    let u = normalize(cross(axis, beside(axis)));
    let v = cross(axis, u);
    normalize(std::array::from_fn(|a| {
        axis[a] * angle.cos() + angle.sin() * (turn.cos() * u[a] + turn.sin() * v[a])
    }))
}

/// The way a limb at `at` would like to go: out from the foot, and up by its climb.
fn outwards(h: &Habit, c: &Colony, at: [f32; 3], dir: [f32; 3]) -> [f32; 3] {
    let d = sub(at, c.anchor);
    // Right over the foot it keeps its way
    let (x, z) = if d[0].hypot(d[2]) > OVER_FOOT_M {
        (d[0], d[2])
    } else {
        (dir[0], dir[2])
    };
    let l = x.hypot(z).max(1e-6);
    // In a table it may also run askew, to fill the gaps between others
    let (x, z, l) = if h.one_layer {
        let own = dir[0].hypot(dir[2]).max(1e-6);
        let (x, z) = (x / l + ASKEW * dir[0] / own, z / l + ASKEW * dir[2] / own);
        (x, z, x.hypot(z).max(1e-6))
    } else {
        (x, z, l)
    };
    [x / l * h.climb.cos(), h.climb.sin(), z / l * h.climb.cos()]
}

/// Give a young colony, so far a stub, a short stem and its first limbs.
pub(crate) fn plant(colonies: &mut [Colony], k: usize, h: &Habit) {
    let c = &mut colonies[k];
    let t = c.traits();
    let start = c.random() * TAU;
    let end = lerp(h.branchlet_m, c.random());
    let stem = &mut c.branches[0];
    stem.fork_at = h.stem_m + end;
    let foot = stem.nodes[1];
    let steps = (h.stem_m / t.step_m).ceil() as usize;
    for i in 1..=steps {
        let up = i as f32 * t.step_m;
        stem.nodes.push(Node {
            pos: std::array::from_fn(|a| foot.pos[a] + up * stem.dir[a]),
            ..foot
        });
    }
    stem.nodes.last_mut().expect("nodes").radius = t.tip_r;
    let nodes = stem.nodes.clone();
    for i in 0..h.limbs {
        let turn = start + (i as f32 + 0.5 * (c.random() - 0.5)) * TAU / h.limbs as f32;
        let (sin, cos) = h.climb.max(LEAST_CLIMB).sin_cos();
        let out = [cos * turn.cos(), sin, cos * turn.sin()];
        // On a slope they lean with the rock
        let into = dot(out, c.normal).min(0.0);
        let dir = normalize(std::array::from_fn(|a| {
            out[a] + (LEANS - LEANS_OFF * into) * c.normal[a]
        }));
        // From the upper half of the stem, all around
        let from = nodes[nodes.len() - 1 - (i * 2) % (steps / 2 + 1)];
        let root = Node {
            radius: t.tip_r,
            ..from
        };
        c.branches.push(young_branch(root, dir, t.tip_r, NEVER, 2));
    }
}

/// The tip of branch `i` has moved on by one point: turn it, let a bud come out behind it, or stop
/// it.
pub(crate) fn advance_tip(
    colonies: &mut [Colony],
    k: usize,
    i: usize,
    h: &Habit,
    most_nodes: usize,
    boxes: &[Bounds],
    baked: &BakedAquascape,
) {
    let noise: [f32; 3] = std::array::from_fn(|_| colonies[k].random() - 0.5);
    let c = &colonies[k];
    let t = c.traits();
    let b = &c.branches[i];
    let limb = is_limb(b);
    let tip = *b.tip();
    let length = b.length_m();
    let root = b.nodes[0].pos;
    // Branches that bud close by, and the one this one grows from
    let kin: Vec<bool> = c
        .branches
        .iter()
        .map(|o| {
            length < CLOSE_M
                && (dist(o.nodes[0].pos, root) < CLOSE_M || o.nodes.iter().any(|n| n.pos == root))
        })
        .collect();

    let mut push = [0.0_f32; 3];
    for (j, o) in c.branches.iter().enumerate() {
        if j == i || kin[j] {
            continue;
        }
        for n in &o.nodes {
            let d = sub(tip.pos, n.pos);
            let l = dot(d, d).sqrt().max(1e-4);
            let near = SHY_M + n.radius;
            if l < near {
                for a in 0..3 {
                    push[a] += d[a] / l * (1.0 - l / near).powi(2);
                }
            }
        }
    }
    let pl = dot(push, push).sqrt().max(1.0);
    let rock = baked.field.eval_rock_sdf(tip.pos);
    let off = if rock < ROCK_SHY_M {
        OFF_ROCK * (1.0 - rock.max(0.0) / ROCK_SHY_M)
    } else {
        0.0
    };
    let away = baked.field.eval_rock_normal(tip.pos);
    let (wish, hold) = if limb {
        (outwards(h, c, tip.pos, b.dir), h.hold)
    } else {
        ([0.0, 1.0, 0.0], h.upright)
    };
    let dir = normalize(std::array::from_fn(|a| {
        b.dir[a] + hold * wish[a] + APART * push[a] / pl + off * away[a] + h.crooked * noise[a]
    }));
    let full = c.node_count() >= most_nodes;
    let ended = if limb {
        // In a table, over or under another limb
        h.one_layer
            && length > CLOSE_M
            && c.branches.iter().enumerate().any(|(j, o)| {
                j != i
                    && is_limb(o)
                    && o.nodes.iter().any(|n| {
                        let d = sub(tip.pos, n.pos);
                        d[0].hypot(d[2]) < UNDER_M
                            && d[1].abs() > n.radius
                            && dist(n.pos, root) > CLOSE_M
                    })
            })
    } else {
        length >= b.fork_at
    };
    // By the foot there is always rock near
    let gap = if length < CLOSE_M {
        GAP_AT_FOOT * t.gap_m
    } else {
        t.gap_m
    };
    let near = things_near(colonies, k, |j| kin[j], tip.pos, boxes);
    if full || ended || free_among(&near, tip.pos, dir, tip.radius, baked) < gap {
        colonies[k].branches[i].growing = false;
        return;
    }

    if colonies[k].branches[i].nodes.len() > BEHIND + 1 {
        // The odds that one buds on this step
        let buds: &[(f32, bool)] = if limb {
            &[(h.limb_every_m, true), (h.branchlet_every_m, false)]
        } else {
            &[(h.twig_every_m, false)]
        };
        for &(every, to_limb) in buds {
            if colonies[k].random() < t.step_m / every {
                let at = behind(&colonies[k].branches[i]);
                bud(colonies, k, [i, at], to_limb, h, boxes, baked);
            }
        }
    }
    let b = &mut colonies[k].branches[i];
    b.dir = dir;
    b.nodes.push(Node {
        pos: std::array::from_fn(|a| tip.pos[a] + SPROUT_M * dir[a]),
        ..tip
    });
}

/// The point of a growing branch that a bud comes out of.
fn behind(b: &Branch) -> usize {
    b.nodes.len() - 1 - BEHIND
}

/// What years do to a colony that has reached its size: its limbs end, and branchlets bud from the outer
/// part of every branch, where the light still comes, until there is no room for more. Gives the number
/// of new ones, still to be grown.
pub(crate) fn fill_in(
    colonies: &mut [Colony],
    k: usize,
    h: &Habit,
    beyond: &[f32],
    baked: &BakedAquascape,
) -> usize {
    let before = colonies[k].branches.len();
    let boxes = boxes_beside(colonies, k);
    for b in &mut colonies[k].branches {
        b.growing = false;
    }
    for (i, &end) in beyond.iter().enumerate().take(before) {
        let points = colonies[k].branches[i].nodes.len();
        for at in 1..points.saturating_sub(BEHIND) {
            let way = end + colonies[k].branches[i].length_from(at);
            if way < FILLS_M {
                bud(colonies, k, [i, at], false, h, &boxes, baked);
            }
        }
    }
    colonies[k].branches.len() - before
}

/// Stop the branches of an old colony that reach out of its shape, half an ellipsoid of this height and
/// width (m) over its foot.
pub(crate) fn stay_within(c: &mut Colony, [high, wide]: [f32; 2]) {
    let foot = c.anchor;
    for b in c.branches.iter_mut().filter(|b| b.growing) {
        let d = sub(b.tip().pos, foot);
        let out = (d[0].hypot(d[2]) / (0.5 * wide)).powi(2) + (d[1] / high).powi(2);
        b.growing = out < 1.0;
    }
}

/// A new branch at point `at` of branch `i`, on the side with room and in the way that its kind likes,
/// if there is any.
fn bud(
    colonies: &mut [Colony],
    k: usize,
    [i, at]: [usize; 2],
    limb: bool,
    h: &Habit,
    boxes: &[Bounds],
    baked: &BakedAquascape,
) {
    let start = colonies[k].random() * PI;
    let c = &colonies[k];
    let t = c.traits();
    let b = &c.branches[i];
    let from = b.nodes[at];
    let wish = if limb {
        outwards(h, c, from.pos, b.dir)
    } else {
        [0.0, 1.0, 0.0]
    };
    let near = things_near(colonies, k, |j| j == i, from.pos, boxes);
    let best = (0..BUD_WAYS)
        .map(|n| leaning(b.dir, h.bud_angle, start + n as f32 * TAU / BUD_WAYS as f32))
        .map(|w| {
            let room = free_among(&near, from.pos, w, t.tip_r, baked);
            (
                room,
                room.min(ENOUGH_ROOM_M) + LIKED_WAY_M * dot(w, wish),
                w,
            )
        })
        .filter(|(room, ..)| *room > BUD_ROOM * t.gap_m)
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((_, _, way)) = best else {
        return;
    };
    // Not right beside another that came out of the same branch
    let crowded = c.branches.iter().enumerate().any(|(j, o)| {
        j != i && o.nodes.len() > 1 && dist(o.nodes[1].pos, from.pos) < 2.0 * t.tip_r + t.gap_m
    });
    if crowded {
        return;
    }
    let order = b.order + 1;
    let c = &mut colonies[k];
    let end = if limb {
        NEVER
    } else {
        lerp(h.branchlet_m, c.random())
    };
    let root = Node {
        radius: t.tip_r,
        ..from
    };
    c.branches
        .push(young_branch(root, way, t.tip_r, end, order));
}
