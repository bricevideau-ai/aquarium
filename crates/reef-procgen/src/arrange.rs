//! Laying rocks by hand: a draft of the rockwork in which rocks are slid over the sand, turned, lifted,
//! added and taken out, and in which they fall onto what lies below them.
//!
//! Rocks that lie on a rock go along when it is moved. A rock rests if it is held as firmly as
//! [`RockAttachment`](crate::RockAttachment) asks for, or else it would be cut away when the draft is
//! built.

use std::collections::HashMap;

use rayon::prelude::*;
use reef_kernels::sdf_math::{quat_inv_rotate, quat_rotate};

use crate::aquascape::{AquascapeField, SplitMix64, BUMPS_M, CLUSTERS, SEED_BITS};
use crate::proc_mesh::ProcMesh;
use crate::{AquascapeConfig, JaubertBedConfig, RockArchetype, RockPiece, TankDimensions};

type V3 = [f32; 3];

/// Spacing of the points on a rock that are tested against the others (m).
const POINT_M: f32 = 0.012;
/// How deep a rock settles into the sand or against the rock it comes to lie on (m).
const BED_IN_M: f32 = 0.005;
/// Kept free along the glass (m).
const GLASS_GAP_M: f32 = 0.012;
/// A rock has to come out of the sand by this much (m).
const SHOWING_M: f32 = 0.01;
/// Rock ends this far below the water (m).
const COVER_M: f32 = 0.015;
/// Most a rock is pushed into its bed until it is held firmly, and in what steps (m).
const PRESS_M: f32 = 0.004;
const PRESSES: usize = 5;
/// The middle of a rock may be this far beside what it lies on (m): rough rock wedges.
const BALANCE_M: f32 = 0.008;
/// Deeper than this in other rock, a rock is fixed to it (m).
const FIXED_M: f32 = 0.012;
/// A rock on the plenum stands on the screen, not in it: this share of `BED_IN_M` above it.
const ON_SCREEN: f32 = 0.8;
/// Rocks of one kind differ in size by up to this factor to either side.
const SIZES: [f32; 2] = [0.9, 1.1];
/// The first rock of a tank is this much larger than others, and stands this much deeper in the sand (m).
const FIRST_LARGER: f32 = 1.2;
const FIRST_DEEPER_M: f32 = 0.012;
/// A rock falls by this share of what is free below it, since distances to rough rock are not exact, and at least by
/// this (m) in each of so many steps.
const FALL: f32 = 0.8;
const FALL_M: f32 = 0.0015;
const FALLS: usize = 200;
/// A rock that stands in others is lifted in at most so many steps of this height (m).
const LIFT_M: f32 = 0.004;
const LIFTS: usize = 120;
/// Points of a rock this near to others or to the sand carry it (m). Whether it tips is looked up in so many
/// directions.
const CARRIES_M: f32 = 0.003;
const TIP_WAYS: usize = 24;
/// It slides off in at most so many steps of this length (m). If a step takes it nowhere (less than the next, in
/// m), it turns by this much (rad).
const SLIDE_M: f32 = 0.006;
const SLIDES: usize = 80;
const NOWHERE_M: f32 = 1e-3;
const SLIDE_TURN: f32 = 0.35;
/// Half-size of a rock along its thinnest axis at least, and along its longest at most (m).
const SMALLEST_M: f32 = 0.010;
const LARGEST_M: f32 = 0.16;
/// Room for a new rock is looked for at so many places along the tank and across, turned to so many sides over half
/// a turn, with every third of its points. If there is none, it shrinks by this factor, at most so many times.
const SPOTS: [usize; 2] = [15, 10];
const TURNS: usize = 8;
const EVERY: usize = 3;
const SHRINK: f32 = 0.85;
const SHRINKS: usize = 4;
/// In the glass: nearer to it than this (m).
const IN_GLASS_M: f32 = 0.004;
/// Whether a rock would be cut away is looked up below its surface: at this share of the way out from its middle,
/// where it is at least this deep (m).
const INNER: f32 = 0.7;
const INNER_M: f32 = 0.002;
/// A ray meets a rock at this distance from it (m), and goes on by this share of what is free around it.
const HIT_M: f32 = 0.001;
const RAY: f32 = 0.7;

/// What is wrong with the way a rock lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The sand covers it, or would once it is poured.
    Buried,
    /// Not held by the sand or other rock: it would be cut away.
    Loose,
    /// Neither in balance nor fixed to other rock.
    Tips,
    AboveWater,
    InTheGlass,
}

#[derive(Clone)]
pub struct Arrangement {
    tank: TankDimensions,
    bed: JaubertBedConfig,
    config: AquascapeConfig,
    pub pieces: Vec<RockPiece>,
    /// Points on the surface of each rock in its own frame, with the rock they were taken from.
    points: HashMap<u32, (RockPiece, Vec<V3>)>,
    /// Without any support worked out: for the height of the sand.
    sand: AquascapeField,
    /// The sand is in. Before that, rocks come to stand on the plenum.
    poured: bool,
    next_id: u32,
}

/// A rock at the origin, not turned.
fn at_home(piece: &RockPiece) -> RockPiece {
    RockPiece {
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        ..piece.clone()
    }
}

/// How far a rock can reach from its middle (m), with its bumps.
fn reach(piece: &RockPiece) -> f32 {
    piece.scale.iter().map(|s| s * s).sum::<f32>().sqrt() + BUMPS_M
}

fn turned(by: [f32; 4], q: [f32; 4]) -> [f32; 4] {
    let ([ax, ay, az, aw], [bx, by_, bz, bw]) = (by, q);
    let r = [
        aw * bx + ax * bw + ay * bz - az * by_,
        aw * by_ - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by_ - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by_ - az * bz,
    ];
    let l = r.iter().map(|x| x * x).sum::<f32>().sqrt();
    r.map(|x| x / l)
}

/// Surface of a rock in its own frame, `inset` inside the real one, meshed with cells of `cell_m`
/// (Surface Nets). Normals point outwards.
pub fn rock_mesh(piece: &RockPiece, cell_m: f32, inset: f32) -> ProcMesh {
    let home = at_home(piece);
    let r = reach(piece);
    let n = (2.0 * r / cell_m).ceil() as usize + 2;
    let node = |i: usize, j: usize, k: usize| [i, j, k].map(|x| x as f32 * cell_m - r - cell_m);
    let values: Vec<f32> = (0..n * n * n)
        .into_par_iter()
        .map(|c| AquascapeField::eval_piece_sdf(&home, node(c % n, c / n % n, c / n / n)) + inset)
        .collect();
    let at = |i: usize, j: usize, k: usize| values[i + n * (j + n * k)];
    let mut mesh = ProcMesh::default();
    let mut vertex = vec![u32::MAX; n * n * n];
    for k in 0..n - 1 {
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let corner = |c: usize| (i + (c & 1), j + (c >> 1 & 1), k + (c >> 2));
                let d: [f32; 8] = std::array::from_fn(|c| {
                    let (i, j, k) = corner(c);
                    at(i, j, k)
                });
                if d.iter().all(|&x| x < 0.0) || d.iter().all(|&x| x >= 0.0) {
                    continue;
                }
                let (mut sum, mut crossings) = ([0.0_f32; 3], 0.0);
                for a in 0..8 {
                    for bit in [1, 2, 4] {
                        let b = a | bit;
                        if a == b || (d[a] < 0.0) == (d[b] < 0.0) {
                            continue;
                        }
                        let t = d[a] / (d[a] - d[b]);
                        let of = |c: usize| {
                            let (i, j, k) = corner(c);
                            node(i, j, k)
                        };
                        let (p, q) = (of(a), of(b));
                        for x in 0..3 {
                            sum[x] += p[x] + t * (q[x] - p[x]);
                        }
                        crossings += 1.0;
                    }
                }
                let side = |bit: usize| -> f32 {
                    (0..8)
                        .map(|c| if c & bit != 0 { d[c] } else { -d[c] })
                        .sum()
                };
                let g = [side(1), side(2), side(4)];
                let l = g.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
                vertex[i + n * (j + n * k)] = mesh.positions.len() as u32;
                mesh.positions.push(sum.map(|x| x / crossings));
                mesh.normals.push(g.map(|x| x / l));
            }
        }
    }
    // A quad for each edge of the grid that crosses the surface
    for k in 1..n - 1 {
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let here = at(i, j, k) < 0.0;
                for (axis, there) in [at(i + 1, j, k), at(i, j + 1, k), at(i, j, k + 1)]
                    .into_iter()
                    .enumerate()
                {
                    if here == (there < 0.0) {
                        continue;
                    }
                    let (u, v) = match axis {
                        0 => ([0, 1, 0], [0, 0, 1]),
                        1 => ([0, 0, 1], [1, 0, 0]),
                        _ => ([1, 0, 0], [0, 1, 0]),
                    };
                    let q = |a: usize, b: usize| {
                        vertex[(i - a * u[0] - b * v[0])
                            + n * ((j - a * u[1] - b * v[1]) + n * (k - a * u[2] - b * v[2]))]
                    };
                    let quad = [q(1, 1), q(0, 1), q(0, 0), q(1, 0)];
                    let order = if here {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [0, 2, 1, 0, 3, 2]
                    };
                    mesh.indices.extend(order.map(|x| quad[x]));
                }
            }
        }
    }
    let count = mesh.positions.len();
    mesh.uvs = vec![[0.0; 2]; count];
    mesh.uv2s = vec![[0.0; 2]; count];
    mesh.colors = vec![[0.0, 0.0, 0.0, 1.0]; count];
    mesh
}

/// A rock of the usual size of its kind, turned any way about the vertical.
fn shaped(archetype: RockArchetype, rng: &mut SplitMix64) -> RockPiece {
    let (scale, cavity_strength, strata_bias) = match archetype {
        RockArchetype::Boulder => ([0.062, 0.046, 0.054], 0.90, 0.5),
        RockArchetype::Shelf => ([0.085, 0.020, 0.058], 0.55, 0.8),
        RockArchetype::Arch => ([0.080, 0.056, 0.046], 0.50, 0.4),
        RockArchetype::Branch => ([0.056, 0.062, 0.046], 0.40, 0.2),
        RockArchetype::Rubble => ([0.022, 0.016, 0.019], 0.35, 0.2),
    };
    let (s, c) = (0.5 * rng.range(0.0, std::f32::consts::TAU)).sin_cos();
    RockPiece {
        id: 1,
        seed: rng.next_u64() & SEED_BITS,
        archetype,
        position: [0.0; 3],
        rotation: [0.0, s, 0.0, c],
        scale: scale.map(|v| v * rng.range(SIZES[0], SIZES[1])),
        cavity_strength,
        strata_bias,
        cluster_id: 1,
    }
}

impl Arrangement {
    /// A draft that starts as the rocks of `config` (or those of its preset).
    pub fn new(tank: TankDimensions, bed: JaubertBedConfig, config: &AquascapeConfig) -> Self {
        Self::of(&AquascapeField::from_config(tank, bed, config), config)
    }

    /// The same for rockwork that is built already.
    pub fn of(field: &AquascapeField, config: &AquascapeConfig) -> Self {
        let config = AquascapeConfig {
            pieces: field.pieces.clone(),
            // Rocks laid by hand stay as they are, whatever they cover
            max_sand_coverage: 1.0,
            ..config.clone()
        };
        let next_id = field.pieces.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let mut all = Self {
            tank: field.tank,
            bed: field.bed.clone(),
            pieces: field.pieces.clone(),
            config,
            points: HashMap::new(),
            sand: field.clone(),
            poured: true,
            next_id,
        };
        all.sample();
        all
    }

    /// An empty tank with its plenum, for rocks to be laid before the sand is poured. Their ids are not
    /// those of rocks in `config`.
    pub fn empty(tank: TankDimensions, bed: JaubertBedConfig, config: &AquascapeConfig) -> Self {
        let mut all = Self::new(tank, bed, config);
        all.poured = false;
        all.restore(Vec::new());
        all
    }

    /// Whether the sand is in, and the bed that it makes or will make.
    pub fn bed(&self) -> (bool, &JaubertBedConfig) {
        (self.poured, &self.bed)
    }

    /// Pour the sand of `bed` around the rocks, or take it out again. If the plenum is of another height
    /// than before, the rocks go up or down with it.
    pub fn lay_bed(&mut self, poured: bool, bed: JaubertBedConfig) {
        let all: Vec<usize> = (0..self.pieces.len()).collect();
        let up = bed.plenum_height_m - self.bed.plenum_height_m;
        self.shift(&all, [0.0, up, 0.0]);
        self.poured = poured;
        self.bed = bed;
        self.sand = AquascapeField::from_config(self.tank, self.bed.clone(), &self.config);
    }

    /// Height of what a rock comes to lie on at `(x, z)`: the sand, or the plenum before it is poured.
    fn ground(&self, x: f32, z: f32) -> f32 {
        if self.poured {
            self.sand.sand_height(x, z)
        } else {
            self.bed.plenum_height_m + ON_SCREEN * BED_IN_M
        }
    }

    /// One rock in the middle of the sand, by the seed of `config`, to start a tank from.
    pub fn single(tank: TankDimensions, bed: JaubertBedConfig, config: &AquascapeConfig) -> Self {
        let mut rng = SplitMix64::new(config.seed);
        let middle = [0.5 * tank.length_x, 0.5 * tank.depth_z];
        let mut piece = shaped(RockArchetype::Boulder, &mut rng);
        piece.position = [middle[0], tank.water_surface_y, middle[1]];
        piece.scale = piece.scale.map(|s| FIRST_LARGER * s);
        let one = AquascapeConfig {
            pieces: vec![piece],
            max_sand_coverage: 1.0,
            ..config.clone()
        };
        let mut all = Self::new(tank, bed, &one);
        all.slide(all.pieces[0].id, middle[0], middle[1]);
        all.pieces[0].position[1] -= FIRST_DEEPER_M;
        all
    }

    /// Go back to `pieces`, an earlier state of this draft.
    pub fn restore(&mut self, pieces: Vec<RockPiece>) {
        self.pieces = pieces;
        self.sample();
    }

    fn sample(&mut self) {
        for p in &self.pieces {
            let same = |q: &RockPiece| q.scale == p.scale && q.seed == p.seed;
            if self.points.get(&p.id).is_some_and(|(q, _)| same(q)) {
                continue;
            }
            let points = rock_mesh(p, POINT_M, 0.0).positions;
            self.points.insert(p.id, (p.clone(), points));
        }
    }

    pub fn index(&self, id: u32) -> Option<usize> {
        self.pieces.iter().position(|p| p.id == id)
    }

    fn surface(&self, k: usize) -> impl Iterator<Item = V3> + '_ {
        let p = &self.pieces[k];
        self.points[&p.id].1.iter().map(move |q| {
            let v = quat_rotate(p.rotation, *q);
            std::array::from_fn(|a| v[a] + p.position[a])
        })
    }

    /// Lowest and highest corner of a rock.
    pub fn bounds(&self, k: usize) -> (V3, V3) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for q in self.surface(k) {
            for a in 0..3 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
        (lo, hi)
    }

    /// Distance from `q` to the nearest of the `rocks`.
    fn gap(&self, rocks: &[usize], q: V3) -> f32 {
        let mut best = f32::MAX;
        for &k in rocks {
            let p = &self.pieces[k];
            let away: f32 = (0..3).map(|a| (q[a] - p.position[a]).powi(2)).sum();
            let least = away.sqrt() - reach(p);
            if least < best {
                best = best.min(AquascapeField::eval_piece_sdf(p, q).max(least));
            }
        }
        best
    }

    /// How far `rocks` are from the sand and from `others`; negative if they stand in them.
    fn clearance(&self, rocks: &[usize], others: &[usize]) -> f32 {
        let points: Vec<V3> = rocks.iter().flat_map(|&k| self.surface(k)).collect();
        points
            .par_iter()
            .map(|&q| (q[1] - self.ground(q[0], q[2])).min(self.gap(others, q)))
            .reduce(|| f32::MAX, f32::min)
    }

    fn touch(&self, a: usize, b: usize) -> bool {
        let (p, q) = (&self.pieces[a], &self.pieces[b]);
        let away: f32 = (0..3)
            .map(|k| (p.position[k] - q.position[k]).powi(2))
            .sum();
        away.sqrt() < reach(p) + reach(q) && self.surface(a).any(|x| self.gap(&[b], x) < 0.0)
    }

    /// The rock and all that lie on it and nothing else.
    pub fn group(&self, id: u32) -> Vec<usize> {
        let n = self.pieces.len();
        let Some(me) = self.index(id) else {
            return Vec::new();
        };
        let mut held: Vec<bool> = (0..n)
            .map(|k| k != me && self.clearance(&[k], &[]) < 0.0)
            .collect();
        let mut check: Vec<usize> = (0..n).filter(|&k| held[k]).collect();
        while let Some(a) = check.pop() {
            for b in 0..n {
                if b != me && !held[b] && (self.touch(a, b) || self.touch(b, a)) {
                    held[b] = true;
                    check.push(b);
                }
            }
        }
        // First the rock itself
        std::iter::once(me)
            .chain((0..n).filter(|&k| k != me && !held[k]))
            .collect()
    }

    fn others(&self, group: &[usize]) -> Vec<usize> {
        (0..self.pieces.len())
            .filter(|k| !group.contains(k))
            .collect()
    }

    fn shift(&mut self, group: &[usize], by: V3) {
        for &k in group {
            for a in 0..3 {
                self.pieces[k].position[a] += by[a];
            }
        }
    }

    /// Let a group fall from where it is until it lies on something, a little way in. Rock that it only
    /// brushes against on its way does not hold it.
    fn fall(&mut self, group: &[usize], others: &[usize]) {
        for _ in 0..FALLS {
            let gap = self.clearance(group, others);
            if gap < -BED_IN_M {
                break;
            }
            self.shift(group, [0.0, -(FALL * gap).max(FALL_M), 0.0]);
        }
    }

    /// Bring a group to rest near its height: up until nothing stands in it deeper than `deep`, or down
    /// until it lies on something.
    fn rest(&mut self, group: &[usize], deep: f32) {
        let others = self.others(group);
        for _ in 0..LIFTS {
            if self.clearance(group, &others) >= -deep {
                break;
            }
            self.shift(group, [0.0, LIFT_M, 0.0]);
        }
        self.fall(group, &others);
    }

    /// Which way a group tips over, if its middle is not above what it lies on.
    fn tips(&self, group: &[usize]) -> Option<[f32; 2]> {
        let others = self.others(group);
        let points: Vec<V3> = group.iter().flat_map(|&k| self.surface(k)).collect();
        let held: Vec<V3> = points
            .into_par_iter()
            .filter(|&q| {
                q[1] - self.ground(q[0], q[2]) < CARRIES_M || self.gap(&others, q) < CARRIES_M
            })
            .collect();
        let (mut middle, mut mass) = ([0.0; 2], 0.0);
        for &k in group {
            let p = &self.pieces[k];
            let m: f32 = p.scale.iter().product();
            middle[0] += m * p.position[0];
            middle[1] += m * p.position[2];
            mass += m;
        }
        let middle = middle.map(|x| x / mass);
        (0..TIP_WAYS)
            .map(|k| (k as f32 / TIP_WAYS as f32 * std::f32::consts::TAU).sin_cos())
            .map(|(s, c)| {
                let ahead = held
                    .iter()
                    .map(|q| (q[0] - middle[0]) * c + (q[2] - middle[1]) * s)
                    .fold(-1.0, f32::max);
                (ahead, [c, s])
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(ahead, _)| *ahead < -BALANCE_M)
            .map(|(_, way)| way)
    }

    /// Let a group that is only laid down slide off what does not carry it, until it lies in balance.
    /// One that is pressed deeper into other rock is taken to be fixed there.
    fn slide_off(&mut self, group: &[usize]) {
        for _ in 0..SLIDES {
            if self.depth(group) > FIXED_M {
                return;
            }
            let Some(way) = self.tips(group) else { return };
            let before = self.pieces[group[0]].position;
            self.shift(group, [SLIDE_M * way[0], 0.0, SLIDE_M * way[1]]);
            self.keep_in(group);
            self.rest(group, BED_IN_M);
            let now = self.pieces[group[0]].position;
            if (0..3).all(|a| (now[a] - before[a]).abs() < NOWHERE_M) {
                // The glass is in the way: see whether there is room for it the other way round
                self.turn(self.pieces[group[0]].id, [0.0, 1.0, 0.0], SLIDE_TURN);
            }
        }
    }

    /// How deep a group stands in the sand or in other rock (m), at least as deep as one that fell.
    fn depth(&self, group: &[usize]) -> f32 {
        BED_IN_M.max(-self.clearance(group, &self.others(group)))
    }

    /// Keep a group within the glass.
    fn keep_in(&mut self, group: &[usize]) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &k in group {
            let (a, b) = self.bounds(k);
            for x in 0..3 {
                lo[x] = lo[x].min(a[x]);
                hi[x] = hi[x].max(b[x]);
            }
        }
        let mut by = [0.0; 3];
        for (x, size) in [(0, self.tank.length_x), (2, self.tank.depth_z)] {
            by[x] = (GLASS_GAP_M - lo[x]).max(0.0) - (hi[x] - size + GLASS_GAP_M).max(0.0);
        }
        self.shift(group, by);
    }

    /// Put the rock `id`, with those that lie on it, at `(x, z)`: under or on top of what is there.
    pub fn slide(&mut self, id: u32, x: f32, z: f32) {
        let group = self.group(id);
        self.slide_group(&group, x, z);
    }

    /// [`Self::slide`] for a [`Self::group`] that is known already.
    pub fn slide_group(&mut self, group: &[usize], x: f32, z: f32) {
        let Some(&me) = group.first() else { return };
        let at = self.pieces[me].position;
        self.shift(group, [x - at[0], 0.0, z - at[2]]);
        self.keep_in(group);
        self.rest(group, BED_IN_M);
    }

    /// Turn the rock by `angle` (rad) about an `axis` through its middle, with those that lie on it.
    pub fn turn(&mut self, id: u32, axis: V3, angle: f32) {
        let group = self.group(id);
        let Some(&me) = group.first() else { return };
        let deep = self.depth(&group);
        let l = axis.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        let (s, c) = (0.5 * angle).sin_cos();
        let by = [axis[0] / l * s, axis[1] / l * s, axis[2] / l * s, c];
        let middle = self.pieces[me].position;
        for &k in &group {
            let p = &mut self.pieces[k];
            let v = quat_rotate(by, std::array::from_fn(|a| p.position[a] - middle[a]));
            p.position = std::array::from_fn(|a| middle[a] + v[a]);
            p.rotation = turned(by, p.rotation);
        }
        self.keep_in(&group);
        self.rest(&group, deep);
    }

    /// Raise (or lower) the rock with those that lie on it.
    pub fn lift(&mut self, id: u32, by_m: f32) {
        let group = self.group(id);
        self.shift(&group, [0.0, by_m, 0.0]);
    }

    /// Make the rock `factor` times as large.
    pub fn resize(&mut self, id: u32, factor: f32) {
        let Some(k) = self.index(id) else { return };
        let deep = self.depth(&[k]);
        let p = &mut self.pieces[k];
        let largest = p.scale.iter().fold(0.0_f32, |a, &b| a.max(b));
        let smallest = p.scale.iter().fold(f32::MAX, |a, &b| a.min(b));
        let factor = factor.clamp(SMALLEST_M / smallest, LARGEST_M / largest);
        p.scale = p.scale.map(|s| s * factor);
        self.sample();
        self.keep_in(&[k]);
        self.rest(&[k], deep);
    }

    /// Give the rock another shape of the same kind.
    pub fn reshape(&mut self, id: u32, seed: u64) {
        let Some(k) = self.index(id) else { return };
        let deep = self.depth(&[k]);
        self.pieces[k].seed = seed & SEED_BITS;
        self.sample();
        self.keep_in(&[k]);
        self.rest(&[k], deep);
    }

    /// Move a rock to where it has the most room on the sand, turned as it needs to be.
    /// Returns how much that is (m), below 0 if it stands in others there.
    fn seek_room(&mut self, id: u32) -> f32 {
        let Some(k) = self.index(id) else { return 0.0 };
        let others = self.others(&[k]);
        let start = self.pieces[k].clone();
        let ground = self.ground(0.5 * self.tank.length_x, 0.5 * self.tank.depth_z);
        let mut best = (f32::MIN, start.clone());
        for turn in 0..TURNS {
            let (s, c) = (turn as f32 * 0.5 * (std::f32::consts::PI / TURNS as f32)).sin_cos();
            self.pieces[k].rotation = turned([0.0, s, 0.0, c], start.rotation);
            let points: Vec<V3> = {
                self.pieces[k].position = [0.0; 3];
                self.surface(k).collect()
            };
            let (lo, hi) = self.bounds(k);
            let spots: Vec<V3> = (0..SPOTS[0] * SPOTS[1])
                .map(|n| {
                    [
                        (n % SPOTS[0]) as f32 / (SPOTS[0] - 1) as f32,
                        (n / SPOTS[0]) as f32 / (SPOTS[1] - 1) as f32,
                    ]
                })
                .map(|[u, v]| {
                    let along = |t: f32, a: usize, size: f32| {
                        let (from, to) = (GLASS_GAP_M - lo[a], size - GLASS_GAP_M - hi[a]);
                        from + t * (to - from)
                    };
                    let x = along(u, 0, self.tank.length_x);
                    [x, ground - lo[1], along(v, 2, self.tank.depth_z)]
                })
                .collect();
            let at = |spot: V3, q: V3| std::array::from_fn(|a| spot[a] + q[a]);
            let room = spots
                .par_iter()
                .map(|&spot| {
                    let gap = points
                        .iter()
                        .step_by(EVERY)
                        .map(|&q| self.gap(&others, at(spot, q)))
                        .fold(f32::MAX, f32::min);
                    (gap, spot)
                })
                .reduce(
                    || (f32::MIN, [0.0; 3]),
                    |a, b| if b.0 > a.0 { b } else { a },
                );
            if room.0 > best.0 {
                self.pieces[k].position = room.1;
                best = (room.0, self.pieces[k].clone());
            }
        }
        self.pieces[k] = best.1;
        self.keep_in(&[k]);
        self.rest(&[k], BED_IN_M);
        best.0
    }

    /// Put a new rock in where the sand is open, its shape by `seed`. Returns its id.
    pub fn add(&mut self, archetype: RockArchetype, seed: u64) -> u32 {
        self.put(shaped(archetype, &mut SplitMix64::new(seed)))
    }

    /// Put a rock in like the one there is, where the sand is most open.
    pub fn copy(&mut self, id: u32) -> Option<u32> {
        let piece = self.pieces[self.index(id)?].clone();
        Some(self.put(piece))
    }

    fn put(&mut self, piece: RockPiece) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.pieces.push(RockPiece {
            id,
            // Not fused with the rocks it touches
            cluster_id: (id % CLUSTERS as u32) as u16,
            ..piece
        });
        // Where there is not enough room, a smaller one has to do
        for _ in 0..SHRINKS {
            self.sample();
            if self.seek_room(id) > 0.0 {
                break;
            }
            if let Some(p) = self.pieces.last_mut() {
                p.scale = p.scale.map(|s| SHRINK * s);
            }
        }
        self.sample();
        id
    }

    /// Take a rock out; those that lay on it fall.
    pub fn remove(&mut self, id: u32) {
        let mut above: Vec<u32> = (self.group(id).iter().skip(1))
            .map(|&k| self.pieces[k].id)
            .collect();
        self.pieces.retain(|p| p.id != id);
        self.points.remove(&id);
        // From the lowest
        let height = |id: &u32| self.index(*id).map_or(0.0, |k| self.pieces[k].position[1]);
        above.sort_by(|a, b| height(a).total_cmp(&height(b)));
        for (i, id) in above.iter().enumerate() {
            let Some(k) = self.index(*id) else { continue };
            // Those that have yet to fall are not in the way
            let waiting: Vec<usize> = above[i..].iter().filter_map(|id| self.index(*id)).collect();
            let others = self.others(&waiting);
            self.fall(&[k], &others);
        }
    }

    /// The rocks as they would be built.
    fn field(&self) -> AquascapeField {
        let config = AquascapeConfig {
            pieces: self.pieces.clone(),
            ..self.config.clone()
        };
        AquascapeField::from_config(self.tank, self.bed.clone(), &config)
    }

    /// Let rocks slide off what does not carry them, press those that are held too weakly into their bed
    /// as long as that helps, then say what is
    /// still wrong, by id, and which share of the sand stays open.
    pub fn settle(&mut self) -> (Vec<(u32, Fault)>, f32) {
        if self.pieces.is_empty() {
            return (Vec::new(), 1.0);
        }
        let mut order: Vec<(f32, u32)> =
            self.pieces.iter().map(|p| (p.position[1], p.id)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, id) in order {
            let group = self.group(id);
            self.slide_off(&group);
        }
        let mut field = self.field();
        // There is nothing to press them into before the sand is in
        for _ in 0..if self.poured { PRESSES } else { 0 } {
            let loose = self.loose(&field);
            if loose.is_empty() {
                break;
            }
            for id in loose {
                let group = self.group(id);
                self.shift(&group, [0.0, -PRESS_M, 0.0]);
            }
            field = self.field();
        }
        let mut faults: Vec<(u32, Fault)> = Vec::new();
        for id in self.loose(&field) {
            faults.push((id, Fault::Loose));
        }
        for p in &self.pieces {
            let group = self.group(p.id);
            if self.depth(&group) < FIXED_M && self.tips(&group).is_some() {
                faults.push((p.id, Fault::Tips));
            }
        }
        for (k, p) in self.pieces.iter().enumerate() {
            let (lo, hi) = self.bounds(k);
            let sand = self.sand.sand_height(p.position[0], p.position[2]);
            if hi[1] < sand + SHOWING_M {
                faults.push((p.id, Fault::Buried));
            }
            if hi[1] > self.tank.water_surface_y - COVER_M {
                faults.push((p.id, Fault::AboveWater));
            }
            let glass = lo[0]
                .min(lo[2])
                .min(self.tank.length_x - hi[0])
                .min(self.tank.depth_z - hi[2]);
            if glass < IN_GLASS_M {
                faults.push((p.id, Fault::InTheGlass));
            }
        }
        (faults, 1.0 - field.estimate_sand_coverage())
    }

    /// Rocks of which most would be cut away.
    fn loose(&self, field: &AquascapeField) -> Vec<u32> {
        (0..self.pieces.len())
            .filter(|&k| {
                let p = &self.pieces[k];
                let inner: Vec<V3> = self.points[&p.id]
                    .1
                    .iter()
                    .map(|q| {
                        let v = quat_rotate(p.rotation, q.map(|x| INNER * x));
                        std::array::from_fn(|a| v[a] + p.position[a])
                    })
                    .filter(|q| AquascapeField::eval_piece_sdf(p, *q) < -INNER_M)
                    .collect();
                let cut = inner.iter().filter(|q| field.eval_rock_sdf(**q) > 0.0);
                2 * cut.count() > inner.len()
            })
            .map(|k| self.pieces[k].id)
            .collect()
    }

    /// Which rock a ray meets first.
    pub fn point_at(&self, from: V3, dir: V3, reach_m: f32) -> Option<(u32, V3)> {
        let l = dir.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        let all: Vec<usize> = (0..self.pieces.len()).collect();
        let mut t = 0.0;
        while t < reach_m {
            let q: V3 = std::array::from_fn(|a| from[a] + t * dir[a] / l);
            let gap = self.gap(&all, q);
            if gap < HIT_M {
                let near = |k: &usize| AquascapeField::eval_piece_sdf(&self.pieces[*k], q);
                let k = all
                    .iter()
                    .copied()
                    .min_by(|a, b| near(a).total_cmp(&near(b)))?;
                return Some((self.pieces[k].id, q));
            }
            t += (RAY * gap).max(HIT_M);
        }
        None
    }

    /// `p` of the tank in the frame of a rock.
    pub fn local(piece: &RockPiece, p: V3) -> V3 {
        quat_inv_rotate(
            piece.rotation,
            std::array::from_fn(|a| p[a] - piece.position[a]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Arrangement {
        Arrangement::new(
            TankDimensions::default(),
            JaubertBedConfig::default(),
            &AquascapeConfig::default(),
        )
    }

    #[test]
    fn rocks_come_to_lie_on_what_is_below() {
        let mut a = draft();
        assert!(a.settle().0.is_empty());

        // On the open sand
        let id = a.add(RockArchetype::Boulder, 5);
        let (faults, _) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");
        let k = a.index(id).unwrap();
        let deep = a.clearance(&[k], &a.others(&[k]));
        assert!((-0.030..0.0).contains(&deep), "{deep}");

        // On top of the others, and along with the one it lies on
        let top = a.add(RockArchetype::Rubble, 6);
        let at = a.pieces[a.index(id).unwrap()].position;
        a.slide(top, at[0], at[2]);
        let (faults, open) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");
        assert!((0.5..0.9).contains(&open), "{open}");
        assert_eq!(a.group(id).len(), 2);
        let was = a.pieces[a.index(top).unwrap()].position;
        a.slide(id, at[0] - 0.02, at[2]);
        let now = a.pieces[a.index(top).unwrap()].position;
        assert!((now[0] - was[0] + 0.02).abs() < 1e-3, "{was:?} {now:?}");
        a.turn(id, [0.0, 1.0, 0.0], 0.5);
        assert!(a.settle().0.is_empty());

        // The one on top falls when the one below is gone
        a.remove(id);
        let (faults, _) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");
        assert!(a.pieces[a.index(top).unwrap()].position[1] < now[1] - 0.02);

        // Lifted into the water, it falls again
        a.lift(top, 0.08);
        let (faults, _) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");

        // Laid half over the edge of the reef, a shelf slides down, or is said not to hold
        let shelf = a.add(RockArchetype::Shelf, 7);
        a.slide(shelf, 0.44, 0.20);
        let high = a.pieces[a.index(shelf).unwrap()].position[1];
        let (faults, _) = a.settle();
        assert!(faults.iter().all(|f| *f == (shelf, Fault::Tips)));
        assert!(a.pieces[a.index(shelf).unwrap()].position[1] < high);
        a.remove(shelf);

        // A long one finds its place between the reef and the glass
        a.add(RockArchetype::Shelf, 8);
        let (faults, _) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn rocks_laid_before_the_sand_stand_on_the_plenum() {
        let (tank, bed) = (TankDimensions::default(), JaubertBedConfig::default());
        let mut all = Arrangement::empty(tank, bed.clone(), &AquascapeConfig::default());
        assert!(all.pieces.is_empty());
        assert_eq!(all.settle(), (Vec::new(), 1.0));

        let small = all.add(RockArchetype::Rubble, 3);
        let id = all.add(RockArchetype::Boulder, 5);
        for _ in 0..8 {
            all.resize(id, 1.1);
        }
        let k = all.index(id).unwrap();
        let on_plenum = |all: &Arrangement| all.bounds(k).0[1] - bed.plenum_height_m;
        assert!(on_plenum(&all).abs() < 0.004, "{}", on_plenum(&all));
        assert_eq!(all.settle().0, vec![(small, Fault::Buried)]);
        all.remove(small);

        // The sand goes around it, and the next rock on top of the sand
        let deep = JaubertBedConfig {
            sand_mean_depth_m: 0.08,
            ..bed.clone()
        };
        all.lay_bed(true, deep);
        let k = all.index(id).unwrap();
        assert!((all.bounds(k).0[1] - bed.plenum_height_m).abs() < 0.004);
        let next = all.add(RockArchetype::Boulder, 7);
        let low = all.bounds(all.index(next).unwrap()).0[1];
        assert!(low > bed.plenum_height_m + 0.05, "{low}");
        assert_eq!(all.settle().0, vec![]);
        assert!((all.bounds(k).0[1] - bed.plenum_height_m).abs() < 0.004);
    }

    #[test]
    fn rocks_that_nobody_touched_stay() {
        use crate::AquascapePreset::*;
        for preset in [CentralBommie, TwinIslandCanyon, ReefSlopeLedge] {
            for seed in [42, 43] {
                let config = AquascapeConfig {
                    preset,
                    seed,
                    ..AquascapeConfig::default()
                };
                let mut a = Arrangement::new(
                    TankDimensions::default(),
                    JaubertBedConfig::default(),
                    &config,
                );
                let was = a.pieces.clone();
                let (faults, _) = a.settle();
                let moved: Vec<u32> = (0..was.len())
                    .filter(|&k| a.pieces[k] != was[k])
                    .map(|k| was[k].id)
                    .collect();
                assert!(
                    faults.is_empty() && moved.is_empty(),
                    "{preset:?} {seed}: {faults:?} {moved:?}"
                );
            }
        }
    }

    #[test]
    fn a_tank_can_start_from_one_rock() {
        let mut a = Arrangement::single(
            TankDimensions::default(),
            JaubertBedConfig::default(),
            &AquascapeConfig::default(),
        );
        let at = a.pieces[0].position;
        let (faults, open) = a.settle();
        assert!(faults.is_empty(), "{faults:?}");
        assert!(open > 0.9, "{open}");
        assert_eq!(a.pieces[0].position, at, "it lies firmly from the start");
    }

    #[test]
    fn mesh_closes_and_faces_out() {
        let a = draft();
        let m = rock_mesh(&a.pieces[0], 0.006, 0.0);
        assert!(m.indices.len() > 1000);
        let mut volume = 0.0;
        for t in m.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        let ellipsoid = 4.19 * a.pieces[0].scale.iter().product::<f32>();
        assert!(
            (0.6..2.2).contains(&(volume / ellipsoid)),
            "{volume} {ellipsoid}"
        );
    }
}
