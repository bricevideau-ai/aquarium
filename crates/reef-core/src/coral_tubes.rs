//! Corals built of separate tubes, each with one large polyp on top (a phaceloid colony): the candy
//! cane *Caulastrea*, the branching *Euphyllia* and the lobed brain *Lobophyllia*.
//!
//! Only the polyps live, with a skirt of flesh that hangs over the rim of the tube; the tubes below
//! are bare. A polyp lays its aragonite down at the rim, so that its tube gets longer and, as the
//! polyp grows, wider. A wide polyp gets a second mouth and pulls apart into two, each of which
//! goes on with a tube of its own. The two start out from one point and drift apart, so that for a
//! while they share one calice in the shape of an 8, as real ones do.
//!
//! Tubes are the branches of the colony ([`Branch`]); one that nothing grows out of carries a polyp.

use std::collections::HashSet;
use std::f32::consts::{FRAC_1_SQRT_2, PI};

use reef_procgen::BakedAquascape;

use crate::coral::{
    widen_base, young_branch, Colony, Node, StonySpecies, Traits, GLASS_GAP_M, MOST_ROUNDS,
    ROUND_M, SPROUT_M,
};
use crate::vec3::{beside, cross, dist, dot, normalize, sub, V3};

/// Open tentacles stay this far under the surface (m).
const SURFACE_GAP_M: f32 = 0.010;
/// A tube stops when less than this lies free ahead of it (m), whatever the gap of its species.
const LEAST_GAP_M: f32 = 0.003;
/// Ways that a polyp may pull apart.
const FORK_WAYS: usize = 8;

/// How a tube chooses its way, relative to going straight on. By eye.
mod steer {
    /// Away from a point this much of its height below the foot of the colony.
    pub const OUT: f32 = 0.22;
    pub const BELOW: f32 = 0.6;
    pub const UP: f32 = 0.10;
    /// Away from other polyps, and from rock nearer than `SHY_M`.
    pub const APART: f32 = 0.9;
    pub const OFF_ROCK: f32 = 0.5;
    pub const SHY_M: f32 = 0.010;
    pub const CHANCE: f32 = 0.10;
}

/// What a species with tubes has on top of them.
#[derive(Clone, Copy, Debug)]
pub struct Calice {
    /// Radius of a tube whose polyp is about to divide; the two halves share its area (m).
    pub widest_r: f32,
    /// How far down the drawn skirt ends, in radii of the tube.
    pub skirt_r: f32,
    /// How far the flesh reaches down the outside (m).
    pub skirt_m: f32,
    /// Radius of the crown of an open polyp, and how high it stands above the tube (m).
    pub crown_r: f32,
    pub crown_m: f32,
    /// Share of the light that a crown takes away from what is below it.
    pub opaque: f32,
    /// Height of the pieces put in, relative to those of branching corals.
    pub young_height: f32,
}

impl Calice {
    /// Radius of the tube of a polyp that has just divided off.
    pub fn young_r(&self) -> f32 {
        self.widest_r * FRAC_1_SQRT_2
    }
}

fn calice(t: &Traits) -> &Calice {
    t.calice.as_ref().expect("a coral with tubes has calices")
}

/// For each tube, whether it carries a polyp: nothing grows out of it.
pub fn with_polyp(c: &Colony) -> Vec<bool> {
    let key = |p: V3| p.map(f32::to_bits);
    // The halves of a polyp start where the tube of the whole one ends
    let parents: HashSet<[u32; 3]> = c.branches.iter().map(|b| key(b.nodes[0].pos)).collect();
    let ends = c.branches.iter().map(|b| key(b.tip().pos));
    ends.map(|end| !parents.contains(&end)).collect()
}

/// Ends of the tubes with polyps on them: which tube, and its last point.
fn tops(c: &Colony) -> Vec<(usize, Node)> {
    let polyp = with_polyp(c);
    let on = c.branches.iter().enumerate().filter(|(i, _)| polyp[*i]);
    on.map(|(i, b)| (i, *b.tip())).collect()
}

/// Living surface of each polyp, laid out flat over its calice and the skirt (m^2).
fn polyp_areas(c: &Colony) -> Vec<(usize, f32)> {
    let skirt = calice(c.traits()).skirt_m;
    let tops = tops(c);
    let area = |&(i, n): &(usize, Node)| {
        // Two that have not pulled apart yet have one skirt around both
        let near = tops.iter().filter(|o| o.0 != i);
        let near = near.map(|o| dist(o.1.pos, n.pos) / (n.radius + o.1.radius));
        let apart = near.fold(1.0, f32::min);
        let shared = (1.0 - FRAC_1_SQRT_2) * 2.0 * apart.acos() / PI;
        let r = n.radius;
        (i, PI * r * r + 2.0 * PI * r * skirt * (1.0 - shared))
    };
    tops.iter().map(area).collect()
}

/// Living surface (m^2).
pub(crate) fn area(c: &Colony) -> f32 {
    polyp_areas(c).iter().map(|a| a.1).sum()
}

/// Living surface of each point (m^2): all of a polyp counts at the end of its tube.
pub(crate) fn node_areas(c: &Colony) -> Vec<Vec<f32>> {
    let mut a: Vec<Vec<f32>> = c
        .branches
        .iter()
        .map(|b| vec![0.0; b.nodes.len()])
        .collect();
    for (i, area) in polyp_areas(c) {
        *a[i].last_mut().expect("nodes") = area;
    }
    a
}

/// Middle and radius of the crown of each polyp, and the way it faces.
pub fn crowns(c: &Colony) -> impl Iterator<Item = (V3, f32, V3)> + '_ {
    let calice = calice(c.traits());
    tops(c).into_iter().map(move |(i, n)| {
        let dir = c.branches[i].dir;
        // Of a young one, smaller
        let size = n.radius / calice.widest_r;
        let up = 0.5 * size * calice.crown_m;
        let at = std::array::from_fn(|k| n.pos[k] + up * dir[k]);
        (at, size * calice.crown_r, dir)
    })
}

/// A polyp to draw: round, or drawn out along a line while it divides.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// Middle of the calice, and the way it faces.
    pub at: V3,
    pub dir: V3,
    /// From the middle to each of its two mouths; no length for a round one (m).
    pub half: V3,
    /// Radius around the line between the mouths (m).
    pub r: f32,
    pub open: f32,
    /// Where the skirt ends, [`Calice::skirt_r`] below the rim: middle of the tubes there, half the
    /// way between the two of a dividing polyp, and their radius (m).
    pub foot: V3,
    pub foot_half: f32,
    pub foot_r: f32,
}

impl Head {
    /// Middle and radius of its crown of tentacles.
    pub fn crown(&self, c: &Colony) -> (V3, f32) {
        let calice = calice(c.traits());
        let size = self.r / calice.widest_r;
        let up = 0.5 * size * calice.crown_m;
        let at = std::array::from_fn(|k| self.at[k] + up * self.dir[k]);
        (at, size * calice.crown_r + dist(self.half, [0.0; 3]))
    }
}

/// Place and radius of the tube `depth` below the end of branch `i`, on into the one it grew from.
fn down(c: &Colony, mut i: usize, mut depth: f32) -> (V3, f32) {
    loop {
        let nodes = &c.branches[i].nodes;
        for w in nodes.windows(2).rev() {
            let l = dist(w[0].pos, w[1].pos);
            if l > depth {
                let t = depth / l;
                let at = std::array::from_fn(|k| w[1].pos[k] + t * (w[0].pos[k] - w[1].pos[k]));
                return (at, w[1].radius + t * (w[0].radius - w[1].radius));
            }
            depth -= l;
        }
        // Tubes come after the one they grow out of
        match c.branches[..i]
            .iter()
            .position(|b| b.tip().pos == nodes[0].pos)
        {
            Some(parent) => i = parent,
            None => return (nodes[0].pos, nodes[0].radius),
        }
    }
}

/// How much faster the flesh of a dividing polyp pulls apart than its two tubes grow away from each
/// other: a polyp divides within weeks (seen by the owner of the project), the skeleton follows.
const PULL: f32 = 3.0;

/// The rims to draw: middle, the way they face, and radius (m).
pub fn rims(c: &Colony) -> Vec<(V3, V3, f32)> {
    tops(c)
        .into_iter()
        .map(|(i, n)| (n.pos, c.branches[i].dir, n.radius))
        .collect()
}

/// The polyps of a colony. Two halves that still share most of their calice are one, whose area is
/// that of both, so that nothing jumps when a polyp begins to divide or parts. Only for looks: the
/// halves are [`PULL`] times as far apart as their tubes until they stand side by side.
pub fn heads(c: &Colony) -> Vec<Head> {
    let skirt = calice(c.traits()).skirt_r;
    let tops = tops(c);
    let mut out = Vec::new();
    for (i, n) in &tops {
        let b = &c.branches[*i];
        let twin = tops.iter().find(|o| {
            let start = c.branches[o.0].nodes[0].pos;
            o.0 != *i && start == b.nodes[0].pos
        });
        let (foot, foot_r) = down(c, *i, skirt * n.radius);
        let round = Head {
            foot,
            foot_half: 0.0,
            foot_r,
            at: n.pos,
            dir: b.dir,
            half: [0.0; 3],
            r: n.radius,
            open: n.open,
        };
        let Some((j, o)) = twin else {
            out.push(round);
            continue;
        };
        let tubes = dist(o.pos, n.pos);
        let r = 0.5 * (n.radius + o.radius);
        let d = tubes.max((PULL * tubes).min(2.0 * r));
        let from: V3 = std::array::from_fn(|k| 0.5 * (n.pos[k] + o.pos[k]));
        let way = sub(n.pos, o.pos).map(|x| x / tubes.max(1e-9));
        if d >= 0.5 * PI * r {
            let at = std::array::from_fn(|k| from[k] + 0.5 * d * way[k]);
            out.push(Head { at, ..round });
            continue;
        }
        if j < i {
            continue;
        }
        let (other, other_r) = down(c, *j, skirt * o.radius);
        let both = PI * PI * (n.radius.powi(2) + o.radius.powi(2));
        let mean = |k: usize| b.dir[k] + c.branches[*j].dir[k];
        out.push(Head {
            at: from,
            dir: normalize(std::array::from_fn(mean)),
            half: way.map(|x| -0.5 * d * x),
            foot: std::array::from_fn(|k| 0.5 * (foot[k] + other[k])),
            foot_half: 0.5 * dist(foot, other),
            foot_r: 0.5 * (foot_r + other_r),
            r: ((d * d + both).sqrt() - d) / PI,
            open: 0.5 * (n.open + o.open),
        });
    }
    out
}

/// Turn the aragonite that colony `k` laid down (`volume`, m^3) into longer tubes.
/// How closely a colony is packed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crowd {
    pub most_nodes: usize,
    /// Room between its tubes and the length after which a polyp divides, relative to those of a young
    /// colony. An old one has filled its gaps.
    pub near: f32,
}

pub(crate) fn grow(
    colonies: &mut [Colony],
    k: usize,
    volume: f32,
    dt_s: f32,
    crowd: Crowd,
    baked: &BakedAquascape,
) {
    if volume <= 0.0 {
        return;
    }
    let c = &mut colonies[k];
    let t = c.traits();
    let calice = calice(t);
    let mut rest = volume * t.tip_share + widen_base(c, volume * (1.0 - t.tip_share), dt_s);

    // Each polyp works for its own tube, the better lit the more
    let polyp = with_polyp(c);
    let share: Vec<f32> = (c.branches.iter().zip(&polyp))
        .map(|(b, on)| {
            if *on && b.growing {
                b.tip().open * b.tip().radius.powi(2)
            } else {
                0.0
            }
        })
        .collect();
    let sum: f32 = share.iter().sum();
    let budget = rest;
    let mut moved = Vec::new();
    for (i, b) in c.branches.iter_mut().enumerate() {
        if share[i] <= 0.0 {
            continue;
        }
        let ripe = (b.length_m() / b.fork_at).clamp(0.0, 1.0);
        let r = calice.young_r() + (calice.widest_r - calice.young_r()) * ripe;
        let face = PI * r * r;
        let longer = (budget * share[i] / sum / face).min(t.tip_max * dt_s);
        rest -= longer * face;
        let dir = b.dir;
        let tip = b.nodes.last_mut().expect("nodes");
        for (q, d) in tip.pos.iter_mut().zip(dir) {
            *q += longer * d;
        }
        tip.radius = tip.radius.max(r);
        moved.push(i);
    }
    // What the rims cannot take, or all of it if no polyp has room, makes the tubes stouter
    let side: f32 = c
        .branches
        .iter()
        .map(|b| 2.0 * PI * b.tip().radius * b.length_m())
        .sum();
    let stouter = rest.max(0.0) / side.max(1e-8);
    for (b, on) in c.branches.iter_mut().zip(&polyp) {
        let end = b.nodes.len() - *on as usize;
        b.nodes[..end].iter_mut().for_each(|n| n.radius += stouter);
    }

    for i in moved {
        let b = &colonies[k].branches[i];
        let n = b.nodes.len();
        if dist(b.nodes[n - 2].pos, b.nodes[n - 1].pos) >= t.step_m {
            advance(colonies, k, i, crowd, baked);
        }
    }
}

/// Of the *Euphyllia*, which bear each other and crowd as they get old.
pub(crate) fn kin(s: StonySpecies) -> bool {
    use StonySpecies::{Frogspawn, Hammer, Torch, WallHammer};
    matches!(s, Torch | Hammer | Frogspawn | WallHammer)
}

/// How far a tube of radius `r` that ends at `at` is from what stands in its way (m): rock, sand,
/// glass, the surface and other colonies.
fn clearance(
    colonies: &[Colony],
    k: usize,
    at: V3,
    r: f32,
    near: f32,
    baked: &BakedAquascape,
) -> f32 {
    let tank = &baked.field.tank;
    let t = colonies[k].traits();
    let crown = calice(t);
    let others = colonies.iter().enumerate().filter(|(j, _)| *j != k);
    let others = others
        .flat_map(|(_, c)| {
            // It stings what its tentacles touch, and has none of it near; but the *Euphyllia* bear
            // each other, so that keepers let them grow into one
            let room = if kin(colonies[k].species) && kin(c.species) {
                near * t.gap_m
            } else {
                crown.crown_r
            };
            c.nodes().map(move |n| dist(n.pos, at) - n.radius - room)
        })
        .fold(f32::MAX, f32::min);
    others
        .min(baked.field.eval_rock_sdf(at) - r)
        .min(at[1] - baked.field.sand_height(at[0], at[2]) - r)
        .min(tank.water_surface_y - at[1] - crown.crown_m - SURFACE_GAP_M)
        .min(at[0].min(tank.length_x - at[0]) - r - GLASS_GAP_M)
        .min(at[2].min(tank.depth_z - at[2]) - r - GLASS_GAP_M)
}

/// Tube `i` has got longer by one step: turn it, let its polyp divide, or stop it.
fn advance(colonies: &mut [Colony], k: usize, i: usize, crowd: Crowd, baked: &BakedAquascape) {
    let noise: V3 = std::array::from_fn(|_| colonies[k].random() - 0.5);
    let turn = colonies[k].random() * PI;
    let c = &colonies[k];
    let (t, b) = (c.traits(), &c.branches[i]);
    let (tip, order) = (*b.tip(), b.order);
    let others: Vec<Node> = tops(c)
        .into_iter()
        .filter(|o| o.0 != i)
        .map(|o| o.1)
        .collect();

    // Away from the foot of the colony, up, and off the other polyps and the rock
    let foot = [
        c.anchor[0],
        c.anchor[1] - steer::BELOW * c.size_m()[0],
        c.anchor[2],
    ];
    let out = normalize(sub(tip.pos, foot));
    let mut push = [0.0_f32; 3];
    for o in &others {
        let d = sub(tip.pos, o.pos);
        let l = dot(d, d).sqrt().max(1e-5);
        let room = tip.radius + o.radius + crowd.near * t.gap_m;
        if l < room {
            for a in 0..3 {
                push[a] += d[a] / l * (1.0 - l / room);
            }
        }
    }
    let rock = baked.field.eval_rock_sdf(tip.pos) - tip.radius;
    let off = steer::OFF_ROCK * (1.0 - rock / steer::SHY_M).clamp(0.0, 1.0);
    let normal = baked.field.eval_rock_normal(tip.pos);
    let dir = normalize(std::array::from_fn(|a| {
        let up = if a == 1 { steer::UP } else { 0.0 };
        b.dir[a]
            + steer::OUT * out[a]
            + up
            + steer::APART * push[a]
            + off * normal[a]
            + steer::CHANCE * noise[a]
    }));
    let ahead: V3 = std::array::from_fn(|a| tip.pos[a] + t.step_m * dir[a]);
    // Near the foot the rock is still close: what counts is that it does not get closer
    let clear = |p: V3| clearance(colonies, k, p, tip.radius, crowd.near, baked);
    let free = clear(ahead);
    let full = c.node_count() >= crowd.most_nodes;
    if full || (free < t.gap_m.min(LEAST_GAP_M) && free <= clear(tip.pos)) {
        colonies[k].branches[i].growing = false;
        return;
    }

    if b.length_m() >= b.fork_at {
        let u = normalize(cross(dir, beside(dir)));
        let v = cross(dir, u);
        let half = calice(t).young_r();
        // Of all ways to pull apart, the one with most room for both halves
        let (room, ways) = (0..FORK_WAYS)
            .map(|n| {
                let a = turn + n as f32 * PI / FORK_WAYS as f32;
                let ways = [1.0, -1.0].map(|s| -> V3 {
                    normalize(std::array::from_fn(|x| {
                        t.fork.cos() * dir[x] + s * t.fork.sin() * (a.cos() * u[x] + a.sin() * v[x])
                    }))
                });
                let room = ways.map(|w| {
                    let at: V3 = std::array::from_fn(|x| tip.pos[x] + 2.0 * half * w[x]);
                    let near = others.iter().map(|o| dist(o.pos, at) - o.radius - half);
                    near.fold(
                        clearance(colonies, k, at, half, crowd.near, baked),
                        f32::min,
                    )
                });
                (room[0].min(room[1]), ways)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("eight ways");
        if room > 0.0 {
            let c = &mut colonies[k];
            c.branches[i].growing = false;
            for w in ways {
                let [least, most] = t.fork_every_m;
                let fork_at = crowd.near * (least + (most - least) * c.random());
                c.branches
                    .push(young_branch(tip, w, half, fork_at, order + 1));
                let start = &mut c.branches.last_mut().expect("just added").nodes[0];
                start.radius = half;
            }
            return;
        }
    }
    let b = &mut colonies[k].branches[i];
    b.dir = dir;
    b.nodes.push(Node {
        pos: std::array::from_fn(|a| tip.pos[a] + SPROUT_M * dir[a]),
        ..tip
    });
}

/// Let the sprout that `colonies[k]` starts as grow until it is `done`.
pub(crate) fn plant(
    colonies: &mut [Colony],
    k: usize,
    done: impl Fn(&Colony) -> bool,
    crowd: Crowd,
    baked: &BakedAquascape,
) {
    let t = colonies[k].traits();
    for _ in 0..MOST_ROUNDS {
        let c = &colonies[k];
        if done(c) || !c.branches.iter().any(|b| b.growing) {
            break;
        }
        // `ROUND_M` at a time on every tube
        let faces: f32 = tops(c).iter().map(|o| PI * o.1.radius.powi(2)).sum();
        let dt = ROUND_M / t.tip_max;
        grow(colonies, k, ROUND_M * faces, dt, crowd, baked);
    }
}
