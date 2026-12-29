//! Massive corals, a dome of skeleton that is alive all over and set with small polyps: *Goniopora*.
//!
//! The dome is held as rays from one centre on the rock. Each ray is a [`Branch`] of two points, the
//! centre and a ball inside the dome that touches its surface where the ray ends, so that the balls
//! together fill the dome. Aragonite is laid down all over the surface: a ray gets longer by the
//! thickness of the new layer, thicker in the light than in the shade, and stops where rock, sand,
//! glass or another coral is in its way.

use std::f32::consts::{PI, TAU};

use reef_kernels::sdf_math::{hash3, hash_f32};
use reef_procgen::BakedAquascape;

use crate::coral::{widen_base, Branch, Colony, Node, GLASS_GAP_M, MOST_ROUNDS, ROUND_M};
use crate::vec3::{add_scaled, dist, dot, normalize, V3};

/// Rays all around, of which those that point into the rock are left out.
const RAYS: usize = 160;
/// Solid angle that each stands for.
const SHARE: f32 = 4.0 * PI / RAYS as f32;
/// Radius of the ball at the end of a ray, relative to the ray: balls of neighbours overlap well.
const BALL: f32 = 0.32;
/// Length of the rays of the smallest piece (m).
const SPROUT_M: f32 = 0.004;
/// Radius of the skeleton at which the polyps are as long as they get (m; assumed).
const GROWN_M: f32 = 0.040;
/// Length of the polyps of the smallest piece, relative to that.
const YOUNG_POLYP: f32 = 0.25;
/// Radius of the balls that stand for the open polyps, relative to their length.
const LAWN: f32 = 0.4;
/// Room at the end of a ray: how far its ball may sink into the rock, relative to the ball, how far it stays from
/// the sand (m), the polyps from the surface (m), and how much of their length from the glass.
const INTO_ROCK: f32 = 0.3;
const SAND_GAP_M: f32 = 0.002;
const SURFACE_GAP_M: f32 = 0.010;
const POLYPS_TO_GLASS: f32 = 0.3;
/// Growth in complete shade, relative to that in full light (assumed).
const SHADE_GROWTH: f32 = 0.3;
/// Sides differ in how fast they grow: the slowest, and what chance adds (by eye).
const SLOWEST_SIDE: f32 = 0.90;
const SIDES_RANGE: f32 = 0.20;
/// Rays that point further into the rock than this (cosine of the angle to its normal) are left out.
const INTO_GROUND: f32 = -0.12;
/// Turns from one ray to the next that spread them evenly over a sphere: the golden ratio.
const GOLDEN_TURN: f32 = 0.618_034;
/// Time for one round of growth before it is put in, relative to the shortest.
const ROUND_TIME: f32 = 1.5;

/// Length of a ray, from the centre to the surface (m).
pub fn ray_m(b: &Branch) -> f32 {
    dist(b.nodes[0].pos, b.tip().pos) + b.tip().radius
}

/// Where a ray comes out of the skeleton.
pub fn surface(b: &Branch) -> V3 {
    add_scaled(b.nodes[0].pos, b.dir, ray_m(b))
}

fn set_ray(b: &mut Branch, r: f32) {
    let c = b.nodes[0].pos;
    b.nodes[0].radius = BALL * r;
    b.nodes[1].pos = add_scaled(c, b.dir, (1.0 - BALL) * r);
    b.nodes[1].radius = BALL * r;
}

fn ray_area(b: &Branch) -> f32 {
    SHARE * ray_m(b).powi(2)
}

/// Living surface, polyps drawn in (m^2).
pub(crate) fn area(c: &Colony) -> f32 {
    c.branches.iter().map(ray_area).sum()
}

/// Living surface of each point (m^2): all of it at the ends of the rays.
pub(crate) fn node_areas(c: &Colony) -> Vec<Vec<f32>> {
    c.branches.iter().map(|b| vec![0.0, ray_area(b)]).collect()
}

/// Volume of the skeleton (m^3).
pub(crate) fn volume(c: &Colony) -> f32 {
    let rays = c.branches.iter();
    rays.map(|b| SHARE * ray_m(b).powi(3) / 3.0).sum()
}

/// How far its open polyps stand off the skeleton (m): those of a small piece are shorter.
pub fn polyp_m(c: &Colony) -> f32 {
    let r = c.branches.iter().map(ray_m).fold(0.0, f32::max);
    c.traits().polyp_m * (YOUNG_POLYP + (1.0 - YOUNG_POLYP) * r / GROWN_M).min(1.0)
}

/// Pieces of the surface around which the open polyps close: middle, area (m^2) and way out.
pub(crate) fn pieces(c: &Colony) -> impl Iterator<Item = (V3, f32, V3)> + '_ {
    let out = 0.5 * polyp_m(c);
    c.branches.iter().map(move |b| {
        let face = SHARE * (ray_m(b) + out).powi(2);
        (add_scaled(surface(b), b.dir, out), face, b.dir)
    })
}

/// Balls among the open polyps, over each ray.
pub(crate) fn lawn(c: &Colony) -> impl Iterator<Item = (V3, f32)> + '_ {
    let r = LAWN * polyp_m(c);
    c.branches
        .iter()
        .map(move |b| (add_scaled(surface(b), b.dir, r), r))
}

/// Whether a ray may end at `at`, from where the polyps look towards `dir`.
fn free(colonies: &[Colony], k: usize, at: V3, ball: f32, baked: &BakedAquascape) -> bool {
    let (field, tank) = (&baked.field, &baked.field.tank);
    let c = &colonies[k];
    let polyp = polyp_m(c);
    let others = colonies.iter().enumerate().filter(|(j, _)| *j != k);
    // Along the rock it goes on, into it not
    field.eval_rock_sdf(at) > -INTO_ROCK * ball
        && at[1] > field.sand_height(at[0], at[2]) + SAND_GAP_M
        && at[1] + polyp + SURFACE_GAP_M < tank.water_surface_y
        && at[0].min(tank.length_x - at[0]) > POLYPS_TO_GLASS * polyp + GLASS_GAP_M
        && at[2].min(tank.depth_z - at[2]) > POLYPS_TO_GLASS * polyp + GLASS_GAP_M
        && others
            .flat_map(|(_, o)| o.nodes())
            .all(|n| dist(n.pos, at) - n.radius > c.traits().gap_m)
}

/// Turn the aragonite that colony `k` laid down (`volume`, m^3) into a new layer.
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
    let rest = volume * t.tip_share + widen_base(c, volume * (1.0 - t.tip_share), dt_s);
    let layer = |b: &Branch| {
        if b.growing {
            b.fork_at * (SHADE_GROWTH + (1.0 - SHADE_GROWTH) * b.tip().open)
        } else {
            0.0
        }
    };
    let c = &colonies[k];
    let sum: f32 = c.branches.iter().map(|b| layer(b) * ray_area(b)).sum();
    if sum <= 0.0 {
        return;
    }
    let deepest = t.tip_max * dt_s;
    for i in 0..colonies[k].branches.len() {
        let b = &colonies[k].branches[i];
        let thick = (rest * layer(b) / sum).min(deepest);
        if thick <= 0.0 {
            continue;
        }
        let r = ray_m(b) + thick;
        let at = add_scaled(b.nodes[0].pos, b.dir, r);
        let ok = free(colonies, k, at, BALL * r, baked);
        let b = &mut colonies[k].branches[i];
        if ok {
            set_ray(b, r);
        } else {
            b.growing = false;
        }
    }
}

/// The rays of a dome at `centre` that faces `up`, each `r_m` long, more or less.
pub fn rays(centre: V3, up: V3, r_m: f32, seed: u32) -> Vec<Branch> {
    let ray = |i: usize| {
        // Evenly spread over the sphere
        let y = 1.0 - (2.0 * i as f32 + 1.0) / RAYS as f32;
        let (sin, cos) = (TAU * GOLDEN_TURN * i as f32).sin_cos();
        let flat = (1.0 - y * y).sqrt();
        // No two sides grow alike, which leaves it a little lumpy
        let own = SLOWEST_SIDE + SIDES_RANGE * hash_f32(hash3(i as i32, 0, 7, seed));
        let node = Node {
            pos: centre,
            radius: 0.0,
            open: 1.0,
            flesh: 1.0,
        };
        let mut b = Branch {
            nodes: vec![node, node],
            dir: [flat * cos, y, flat * sin],
            growing: true,
            // How vigorous this side is; a dome never forks
            fork_at: own,
            order: 1,
        };
        set_ray(&mut b, own * r_m);
        b
    };
    let up = normalize(up);
    let all = (0..RAYS).map(ray);
    all.filter(|b| dot(b.dir, up) > INTO_GROUND).collect()
}

/// Let the sprout that `colonies[k]` starts as grow until it is `done`.
pub(crate) fn plant(
    colonies: &mut [Colony],
    k: usize,
    done: impl Fn(&Colony) -> bool,
    baked: &BakedAquascape,
) {
    let c = &mut colonies[k];
    c.branches = rays(c.anchor, c.normal, SPROUT_M, c.seed);
    let t = c.traits();
    for _ in 0..MOST_ROUNDS {
        let c = &colonies[k];
        if done(c) || !c.branches.iter().any(|b| b.growing) {
            break;
        }
        let volume = ROUND_M * area(c);
        grow(colonies, k, volume, ROUND_TIME * ROUND_M / t.tip_max, baked);
    }
}
