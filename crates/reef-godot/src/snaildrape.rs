//! Snail bodies moulded to the ground. The shell is stiff, the foot is not: a chain of points is
//! laid over rock, glass and sand along the length of every snail, and `snail_body.gdshader`
//! bends the body along it.

use std::collections::HashMap;
use std::sync::OnceLock;

use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture};
use godot::prelude::*;
use reef_core::{ReefWorld, SnailAgent, SnailSpecies};
use reef_procgen::loose_sand::{Block, Work};
use reef_procgen::proc_mesh::{add, cross, dot, length, normalize, scale3, sub};

/// Points along a body from tail to head, the middle one under the shell.
const LINKS: usize = 9;
const MIDDLE: usize = LINKS / 2;
/// Two pixels of four numbers for each point: its place and its up. The fourth numbers of the first three pixels
/// tell how deep the shell is, how far it has walked, and whether it is busy; that of the fourth how far its foot is
/// stretched out.
const NUMBERS: usize = 8;
/// The texture gets a row for each snail of a kind, and grows by this many when there are more.
const ROWS: usize = 256;
/// A body is laid afresh every so many frames, and eases into its new shape.
const EVERY: u32 = 3;
const EASE: f32 = 0.35;
/// Most that a snail comes out of the sand or sinks into it in a frame (share of the way).
const RISE: f32 = 0.02;
/// How deep a buried *Nassarius* sits at scale 1 (m), and how steeply it digs (rad).
const BURIED_M: f32 = 0.017;
const DIGGING_TILT: f32 = 0.45;

/// The distance walked starts again at zero after this many metres (whole strides of
/// `hermit_crab.gdshader`).
const WALK_WRAP_M: f32 = 0.7;
/// How fast a snail starts to rasp once it moves, and stops at rest (share of the way in a frame).
const BUSY_EASE: f32 = 0.03;
/// The same for the foot, which stretches out of the shell as it sets off, and is drawn in at rest.
const STRETCH_EASE: f32 = 0.008;
/// Shells and crawlers beside a pane keep this far off it (m).
const BESIDE_GLASS_M: f32 = 0.0005;
/// How far the foot is drawn off a pane (m): only clear of what is painted on the glass.
const OFF_GLASS_M: f32 = 0.0003;

use crate::loose_sand::Digger;

type V3 = [f32; 3];

/// How one snail lies: where its middle rests, its posture, and the chain as seen from there
/// (position and up, in units of the snail's scale).
#[derive(Clone)]
struct Lie {
    links: [(V3, V3); LINKS],
    normal: V3,
    /// How far it is out of the sand.
    out: f32,
    age: u32,
    /// Where it was last, and how far it has walked since it was first seen (lengths of scale 1).
    pos: V3,
    walked: f32,
    /// How far it is drawn beside where the simulation has it, for its shell to clear the panes (m).
    aside: V3,
    /// Whether it is about (1) or rests (0), easing from one to the other.
    busy: f32,
    /// How far its foot is stretched out, 0 to 1.
    stretched: f32,
}

#[derive(Default)]
pub struct Drapes {
    lies: HashMap<u32, Lie>,
    /// *Nassarius* that are not at rest deep in the sand, as the grains feel them.
    pub diggers: Vec<Digger>,
    /// The other snails on the sand, by species.
    treads: [Vec<Digger>; reef_core::snail_life::N_SNAILS],
    textures: [Option<Gd<ImageTexture>>; reef_core::snail_life::N_SNAILS],
}

/// Half the length of the foot at scale 1 (m).
pub fn half_length(species: SnailSpecies) -> f32 {
    0.5 * crate::procvis::snail_model(model_of(species) as i32).foot_length
}

/// Which model of `procvis` a species has.
fn model_of(species: SnailSpecies) -> usize {
    let k = SnailSpecies::SHELLED.iter().position(|&s| s == species);
    k.expect("a shell")
}

/// The outermost points of a shell at scale 1, as it sits on the foot. What hangs below the sole does not count, or a
/// snail on a pane would be held off it.
fn outline(species: SnailSpecies) -> &'static [V3] {
    /// Ways in which the outermost point is looked for: so many heights, and so many round each.
    const HEIGHTS: usize = 7;
    const ROUND: usize = 16;
    static ALL: [OnceLock<Vec<V3>>; reef_core::snail_life::N_SNAILS] =
        [const { OnceLock::new() }; reef_core::snail_life::N_SNAILS];
    let k = model_of(species);
    ALL[k].get_or_init(|| {
        let shell = &crate::procvis::snail_model(k as i32).shell.positions;
        let ways = (0..HEIGHTS * ROUND).map(|i| {
            let y = 2.0 * (i / ROUND) as f32 / (HEIGHTS - 1) as f32 - 1.0;
            let (sin, cos) = (std::f32::consts::TAU * (i % ROUND) as f32 / ROUND as f32).sin_cos();
            let level = (1.0 - y * y).sqrt();
            [level * cos, y, level * sin]
        });
        let furthest = |way: V3| {
            let far = |p: &&V3| dot(**p, way);
            shell.iter().max_by(|a, b| far(a).total_cmp(&far(b)))
        };
        let mut all: Vec<V3> = ways.filter_map(furthest).copied().collect();
        for p in &mut all {
            p[1] = p[1].max(0.0);
        }
        all
    })
}

/// How far something must be moved in all to be between the panes, when it reaches from `low` to `high` and has been
/// moved by `moved` (m).
fn between_panes(w: &ReefWorld, low: V3, high: V3, moved: V3) -> V3 {
    let tank = &w.baked.field.tank;
    let mut to = [0.0; 3];
    for (k, most) in [(0, tank.length_x), (2, tank.depth_z)] {
        let up = moved[k] + BESIDE_GLASS_M - low[k];
        let down = moved[k] + most - BESIDE_GLASS_M - high[k];
        to[k] = if up > 0.0 { up } else { down.min(0.0) };
    }
    to
}

/// Where an animal as wide as a ball of radius `r` stands that the simulation has at `p`, on ground that faces
/// `normal`: beside a pane rather than through it. One that sits on a pane stays there.
pub fn beside_glass(w: &ReefWorld, p: V3, normal: V3, r: f32) -> V3 {
    let middle = add(p, scale3(normal, r));
    let move_by = between_panes(w, middle.map(|v| v - r), middle.map(|v| v + r), [0.0; 3]);
    if length(move_by) == 0.0 {
        return p;
    }
    settle(w, add(p, move_by), normal).0
}

/// Distance (m) to the nearest rock, sand or pane.
pub fn ground(w: &ReefWorld, p: V3) -> f32 {
    to_rough(w, p).min(to_glass(w, p))
}

fn to_glass(w: &ReefWorld, p: V3) -> f32 {
    let tank = &w.baked.field.tank;
    let x = p[0].min(tank.length_x - p[0]);
    x.min(p[2]).min(tank.depth_z - p[2])
}

fn to_rough(w: &ReefWorld, p: V3) -> f32 {
    let sand = p[1] - w.sand.height_at(p[0], p[2]);
    w.baked.field.eval_rock_sdf(p).min(sand)
}

/// How far to draw a foot off the ground at `p`: `rough` (m) on rock and sand, whose drawn surface
/// is bumpier than the simulated one, but close to the glass, through which one sees it.
pub fn lift(w: &ReefWorld, p: V3, rough: f32) -> f32 {
    /// Glass counts once it is nearer than the rest by the first, and alone from the second further on (m).
    const NEARER_M: [f32; 2] = [0.002, 0.006];
    let glass = ((to_rough(w, p) - to_glass(w, p) - NEARER_M[0]) / NEARER_M[1]).clamp(0.0, 1.0);
    rough + (OFF_GLASS_M.min(rough) - rough) * glass
}

/// Where `s` is, on the sand as it lies now: the simulation keeps its animals on the sand of the first day.
pub fn whereabouts(w: &ReefWorld, s: &SnailAgent) -> V3 {
    let sand = reef_kernels::PatchMaterial::SandTop as u8;
    let [x, mut y, z] = s.pos;
    if w.baked.patches.material[s.patch_idx] == sand {
        y += w.sand.change_at(x, z);
    }
    [x, y, z]
}

/// Bring `p` onto the ground; returns it with the direction away from the ground there.
fn settle(w: &ReefWorld, mut p: V3, up: V3) -> (V3, V3) {
    const E: f32 = 0.002;
    /// Rounds, the share of the way down in each, and the most (m): the distance to rock is not exact.
    const ROUNDS: usize = 3;
    const SHARE: f32 = 0.8;
    const MOST_M: f32 = 0.004;
    /// With less difference over `2 E` than this (m), the ground has no direction.
    const FLAT: f32 = 1e-6;
    let mut n = up;
    for _ in 0..ROUNDS {
        let d = |k: usize| {
            let (mut a, mut b) = (p, p);
            a[k] += E;
            b[k] -= E;
            ground(w, a) - ground(w, b)
        };
        let g = [d(0), d(1), d(2)];
        if length(g) > FLAT {
            n = normalize(g);
        }
        p = sub(p, scale3(n, SHARE * ground(w, p).clamp(-MOST_M, MOST_M)));
    }
    (p, n)
}

/// The part of `v` along the ground whose normal is `n`.
fn along(v: V3, n: V3) -> V3 {
    normalize(sub(v, scale3(n, dot(v, n))))
}

/// Lay a snail on the ground at `pos`.
fn lay(w: &ReefWorld, s: &SnailAgent, pos: V3, step: f32) -> ([(V3, V3); LINKS], V3) {
    /// How far one link follows the ground against the one before it.
    const BENDS: f32 = 0.8;
    /// Rounds of evening out.
    const SMOOTHED: usize = 2;
    /// How firmly the shell holds the body square to it: under its middle, and one link before and after.
    const GRIP: [f32; 2] = [0.9, 0.6];
    let (mid, up) = settle(w, pos, s.normal);
    let ahead = along(s.heading, up);
    let mut at = [(mid, up); LINKS];
    for (way, sign) in [(1isize, 1.0), (-1, -1.0)] {
        let (mut p, mut n, mut f) = (mid, up, scale3(ahead, sign));
        for k in 1..=MIDDLE as isize {
            let (q, m) = settle(w, add(p, scale3(f, step)), n);
            // Soft, but not a hinge
            n = normalize(add(n, scale3(m, BENDS)));
            f = along(sub(q, p), n);
            p = q;
            at[(MIDDLE as isize + way * k) as usize] = (p, n);
        }
    }
    // Muscle evens out the small bumps
    let mix = |a: V3, b: V3, c: V3| scale3(add(add(a, c), scale3(b, 2.0)), 0.25);
    let mut soft = at;
    for _ in 0..SMOOTHED {
        let from = soft;
        for k in 1..LINKS - 1 {
            let [a, b, c] = [from[k - 1], from[k], from[k + 1]];
            soft[k] = (mix(a.0, b.0, c.0), normalize(mix(a.1, b.1, c.1)));
        }
    }
    // The shell rests on the whole middle of the body, which holds it by a broad muscle and
    // stays square to it
    let rest = soft[MIDDLE - 2..=MIDDLE + 2].iter();
    let normal = normalize(rest.fold([0.0; 3], |sum, (_, n)| add(sum, *n)));
    for (k, grip) in [
        (MIDDLE - 1, GRIP[1]),
        (MIDDLE, GRIP[0]),
        (MIDDLE + 1, GRIP[1]),
    ] {
        let free = soft[k].1;
        soft[k].1 = normalize(add(free, scale3(sub(normal, free), grip)));
    }
    (soft, normal)
}

fn ease(a: V3, b: V3) -> V3 {
    add(a, scale3(sub(b, a), EASE))
}

/// A *Nassarius* of size `scale` as the grains feel it.
fn in_sand(id: u32, scale: f32, [foot, right, up, nose]: &[V3; 4], work: Work) -> Digger {
    /// Middle and half the size of the shell at scale 1 (m), round as it is.
    static SHELL: OnceLock<[V3; 2]> = OnceLock::new();
    let [middle, half] = SHELL.get_or_init(|| {
        const ROUND: f32 = 0.85;
        let shell = &crate::procvis::snail_model(SnailSpecies::Nassarius as i32).shell;
        let ends = |k: usize| {
            let all = shell.positions.iter().map(|p| p[k]);
            all.fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)])
        };
        let ends = [ends(0), ends(1), ends(2)];
        [
            ends.map(|[a, b]| 0.5 * (a + b)),
            ends.map(|[a, b]| ROUND * 0.5 * (b - a)),
        ]
    });
    /// Sets its numbers apart from those of the sand stars.
    const SNAILS: u64 = 1 << 32;
    let level = add(scale3(*right, middle[0]), scale3(*nose, middle[2]));
    let over = add(level, scale3(*up, middle[1]));
    let shell = Block {
        at: add(*foot, scale3(over, scale)),
        axes: [*right, *up, *nose],
        half: scale3(*half, scale),
    };
    Digger {
        key: SNAILS | id as u64,
        at: shell.at,
        radius: half[2] * scale,
        deepest: BURIED_M * scale,
        blocks: vec![shell],
        round: 0.0,
        work,
    }
}

/// A snail that crawls on the sand, as the grains feel it: what is under its shell, `lift` (m) over the sand.
fn on_sand(
    species: SnailSpecies,
    s: &SnailAgent,
    [foot, right, up, nose]: &[V3; 4],
    lift: f32,
) -> Digger {
    /// The outline is that of a box, the shell is round: so much of it counts.
    const ROUND: f32 = 0.8;
    /// Sets its numbers apart from those of the diggers.
    const TREADS: u64 = 4 << 32;
    let ends = |k: usize| {
        let all = outline(species).iter().map(|p| p[k]);
        all.fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)])
    };
    let ends = [ends(0), ends(1), ends(2)];
    let middle = ends.map(|[a, b]| 0.5 * (a + b));
    let half = ends.map(|[a, b]| ROUND * 0.5 * (b - a) * s.shell_scale);
    let round = half.iter().fold(f32::MAX, |a, h| a.min(0.9 * h));
    let level = add(scale3(*right, middle[0]), scale3(*nose, middle[2]));
    // It stands on the sole of its foot
    let over = add(scale3(level, s.shell_scale), scale3(*up, lift + half[1]));
    Digger {
        key: TREADS | s.id as u64,
        at: add(*foot, over),
        radius: length(half),
        deepest: 0.0,
        blocks: vec![Block {
            at: add(*foot, over),
            axes: [*right, *up, *nose],
            half: half.map(|h| h - round),
        }],
        round,
        work: Work::Rests,
    }
}

impl Drapes {
    /// The snails that crawl on the sand without digging in, as the grains feel them.
    pub fn treads(&self) -> impl Iterator<Item = &Digger> {
        self.treads.iter().flatten()
    }

    /// Note those of `snails` that are on the sand: where each sits, and how far its foot is drawn above it (m).
    pub fn tread(
        &mut self,
        w: &ReefWorld,
        species: SnailSpecies,
        snails: impl Iterator<Item = (SnailAgent, [V3; 4], f32)>,
    ) {
        if species == SnailSpecies::Nassarius {
            return;
        }
        let sand = reef_kernels::PatchMaterial::SandTop as u8;
        let all = snails.filter(|(s, ..)| w.baked.patches.material[s.patch_idx] == sand);
        self.treads[model_of(species)] = all
            .map(|(s, seat, lift)| on_sand(species, &s, &seat, lift))
            .collect();
    }

    /// Lay `snails` (all of one species) on the ground and return where the shell of each sits:
    /// its foot point and its right, up and forward directions.
    pub fn place(
        &mut self,
        w: &ReefWorld,
        species: SnailSpecies,
        snails: &[&SnailAgent],
    ) -> Vec<[V3; 4]> {
        /// More than this between two frames is not a walk (m), and less than this is a rest.
        const JUMP_M: f32 = 0.02;
        const STILL_M: f32 = 1e-7;
        /// Width of a snail that lives on sand, against its length.
        const WIDE: f32 = 0.4;
        let half = half_length(species);
        let rows = snails.len().max(1).next_multiple_of(ROWS);
        let mut pixels = vec![0.0_f32; rows * LINKS * NUMBERS];
        let mut seats = Vec::with_capacity(snails.len());
        if species == SnailSpecies::Nassarius {
            self.diggers.clear();
        }
        for (row, s) in snails.iter().enumerate() {
            let scale = s.shell_scale;
            let whereabouts = whereabouts(w, s);
            let step = half * scale / MIDDLE as f32;
            let known = self.lies.get(&s.id).cloned();
            let aside = known.as_ref().map_or([0.0; 3], |l| l.aside);
            let pos = add(whereabouts, aside);
            let due = known.as_ref().is_none_or(|l| l.age % EVERY == 0);
            let fresh = due.then(|| lay(w, s, pos, step));

            let target = fresh.as_ref().map(|(_, n)| *n);
            let normal = match (&known, target) {
                (Some(l), Some(n)) => normalize(ease(l.normal, n)),
                (Some(l), None) => l.normal,
                (None, n) => n.unwrap_or(s.normal),
            };
            let fwd = along(s.heading, normal);
            let right = normalize(cross(normal, fwd));
            let here = |v: V3| [dot(v, right), dot(v, normal), dot(v, fwd)];
            // The shell follows the crawl exactly, the ground under it is known at every laying
            let mut links = known.as_ref().map(|l| l.links);
            if let Some((world, _)) = &fresh {
                let mut seen = [([0.0; 3], [0.0; 3]); LINKS];
                for (to, (p, n)) in seen.iter_mut().zip(world) {
                    *to = (scale3(here(sub(*p, pos)), 1.0 / scale), here(*n));
                }
                links = Some(match links {
                    Some(mut old) => {
                        for (o, n) in old.iter_mut().zip(&seen) {
                            *o = (ease(o.0, n.0), normalize(ease(o.1, n.1)));
                        }
                        old
                    }
                    None => seen,
                });
            }
            let links = links.expect("laid at first sight");
            let sink = links[MIDDLE].0[1];
            let goal = match species {
                SnailSpecies::Nassarius => s.emerged,
                _ => 1.0,
            };
            let was = known.as_ref().map_or(goal, |l| l.out);
            let out = was;
            let out = out + (goal - out).clamp(-RISE, RISE);
            // Not through a screen in the sand
            let room = w.sand.room_below(pos[0], pos[2]) / scale;
            let deep = (BURIED_M * (1.0 - out)).min(room);
            // The siphon stretches by as much as the shell is under the sand
            pixels[row * LINKS * NUMBERS + 3] = deep;
            // Legs keep step with the ground
            let walked = known.as_ref().map_or(0.0, |l| {
                l.walked + length(sub(whereabouts, l.pos)).min(JUMP_M) / scale
            });
            pixels[row * LINKS * NUMBERS + 7] = walked % WALK_WRAP_M;
            // A snail that sits still does not rasp
            let moves = |l: &Lie| f32::from(length(sub(whereabouts, l.pos)) > STILL_M);
            let busy = known
                .as_ref()
                .map_or(1.0, |l| l.busy + BUSY_EASE * (moves(l) - l.busy));
            pixels[row * LINKS * NUMBERS + 11] = busy;
            let stretched = known.as_ref().map_or(0.5, |l| {
                l.stretched + STRETCH_EASE * (moves(l) - l.stretched)
            });
            pixels[row * LINKS * NUMBERS + 15] = stretched;
            for (k, (p, n)) in links.iter().enumerate() {
                let i = row * LINKS * NUMBERS + NUMBERS * k;
                pixels[i..i + 3].copy_from_slice(&[p[0], p[1] - sink, p[2]]);
                pixels[i + 4..i + 7].copy_from_slice(n);
            }
            // Head first out of the sand, and tail last into it
            let (sin, cos) = (DIGGING_TILT * (4.0 * out * (1.0 - out)).min(1.0)).sin_cos();
            let nose = add(scale3(fwd, cos), scale3(normal, sin));
            let back = add(scale3(normal, cos), scale3(fwd, -sin));
            let mut foot = add(pos, scale3(normal, (sink - deep) * scale));
            if species.on_sand() {
                // Beside the glass, not through it
                let tank = &w.baked.field.tank;
                for (k, most) in [(0, tank.length_x), (2, tank.depth_z)] {
                    let room = half * fwd[k].abs() + WIDE * half * right[k].abs();
                    foot[k] = foot[k].clamp(room * scale, most - room * scale);
                }
            }
            // The shell does not bend: where it would go through a pane, the snail sits further in
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in outline(species) {
                for k in 0..3 {
                    let at = p[0] * right[k] + p[1] * back[k] + p[2] * nose[k];
                    low[k] = low[k].min(foot[k] + scale * at);
                    high[k] = high[k].max(foot[k] + scale * at);
                }
            }
            let goes = between_panes(w, low, high, aside);
            foot = add(foot, sub(goes, aside));
            seats.push([foot, right, back, nose]);
            if species == SnailSpecies::Nassarius && (out > 0.0 || was > 0.0) {
                let work = match out - was {
                    d if d < 0.0 => Work::Digs,
                    d if d > 0.0 => Work::Sheds,
                    _ => Work::Rests,
                };
                let seat = [foot, right, back, nose];
                self.diggers.push(in_sand(s.id, scale, &seat, work));
            }
            let age = known.map_or(row as u32 % EVERY, |l| l.age) + 1;
            let lie = Lie {
                links,
                normal,
                out,
                age,
                pos: whereabouts,
                aside: goes,
                walked,
                busy,
                stretched,
            };
            self.lies.insert(s.id, lie);
        }
        self.show(species, &pixels);
        seats
    }

    fn show(&mut self, species: SnailSpecies, pixels: &[f32]) {
        let bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_le_bytes()).collect();
        let bytes = PackedByteArray::from(bytes.as_slice());
        let size = (2 * LINKS as i32, (pixels.len() / (LINKS * NUMBERS)) as i32);
        let format = Format::RGBAF;
        let Some(img) = Image::create_from_data(size.0, size.1, false, format, &bytes) else {
            return;
        };
        match &mut self.textures[species as usize] {
            Some(t) if t.get_height() == size.1 => t.update(&img),
            other => *other = ImageTexture::create_from_image(&img),
        }
    }

    pub fn texture(&self, species: SnailSpecies) -> Option<Gd<ImageTexture>> {
        self.textures[species as usize].clone()
    }

    /// Forget all snails, for another tank.
    pub fn clear(&mut self) {
        self.lies.clear();
        self.diggers.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::{FlowSolveOptions, LightSolveOptions, TankConfig};

    /// The foot follows the ground over its whole length, and the shell stands on it.
    #[test]
    fn bodies_lie_on_the_ground() {
        let mut cfg = TankConfig::default();
        cfg.cleanup_crew.snails[SnailSpecies::Stomatella as usize] = 6;
        let flow = FlowSolveOptions::steps(20, 5, 5);
        let light = LightSolveOptions::samples(1, 1, 1);
        let mut w = ReefWorld::build(cfg, flow, light);
        let (mut off, mut n) = (0.0, 0);
        for _ in 0..40 {
            for _ in 0..25 {
                w.advance_snails_visual(0.05);
            }
            for s in w.ecology.snails.iter().filter(|s| s.alive) {
                let step = half_length(s.species) * s.shell_scale / MIDDLE as f32;
                let (links, normal) = lay(&w, s, whereabouts(&w, s), step);
                assert!((length(normal) - 1.0).abs() < 1e-3);
                for (p, up) in links {
                    assert!((length(up) - 1.0).abs() < 1e-3 && p.iter().all(|x| x.is_finite()));
                    off += ground(&w, p).abs();
                    n += 1;
                }
            }
        }
        let mean_mm = 1000.0 * off / n as f32;
        assert!(mean_mm < 1.0, "foot {mean_mm} mm off the ground on average");
    }

    /// Something wide goes beside a pane, and what sits on one stays there.
    #[test]
    fn wide_ones_stand_beside_the_glass() {
        let flow = FlowSolveOptions::steps(5, 2, 2);
        let light = LightSolveOptions::samples(1, 1, 1);
        let w = ReefWorld::build(TankConfig::default(), flow, light);
        const R: f32 = 0.012;
        let z = 0.5 * w.baked.field.tank.depth_z;
        let floor = [0.003, w.sand.height_at(0.003, z), z];
        let moved = beside_glass(&w, floor, [0.0, 1.0, 0.0], R);
        assert!(to_glass(&w, moved) > R - 0.001, "still at {moved:?}");
        let on_pane = [0.001, w.baked.field.tank.water_surface_y - 0.05, z];
        assert_eq!(beside_glass(&w, on_pane, [1.0, 0.0, 0.0], R), on_pane);
    }
}
