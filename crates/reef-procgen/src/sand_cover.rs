//! The pebbles on top of the sand, of a whole tank: poured over the bed and settled against each other, the rock and the
//! glass by `grain_pack`, then tipped as the grains below them make them lie (render only).

use crate::grain_pack::{settle, Grain, PackDomain};
use crate::loose_sand::{unit, FILLS};
use crate::proc_mesh::{cross, direction, dot};

type V3 = [f32; 3];

/// Pebbles are drawn whose middle lies less deep than this (m): one sees no deeper between those on top.
pub const SEEN_M: f32 = 0.0085;

/// Where to pour.
pub struct Bed<'a> {
    /// The sand reaches from 0 to here (x, z; m).
    pub size: [f32; 2],
    /// Its surface at a place (m).
    pub height: &'a (dyn Fn(f32, f32) -> f32 + Sync),
    /// Signed distance to rock, negative inside (m).
    pub rock_sdf: &'a (dyn Fn(V3) -> f32 + Sync),
}

/// A pebble at rest.
#[derive(Clone, Copy, Debug)]
pub struct Pebble {
    /// Middle, and height of the bed there when it was poured (m).
    pub pos: V3,
    pub bed: f32,
    /// Its own axes (long, up, short) and half its size along them (m).
    pub axes: [V3; 3],
    pub half: V3,
    /// Random numbers for its looks (0..1).
    pub looks: [f32; 3],
}

/// The pebbles of a bed: the first `on_top` are seen from above, the others lie under them.
#[derive(Clone, Debug, Default)]
pub struct Cover {
    pub pebbles: Vec<Pebble>,
    pub on_top: usize,
}

/// Pour pebbles over a bed; `radius` gives the mean radius (m) of one by a random number.
pub fn cover(bed: &Bed, radius: &dyn Fn(f32) -> f32) -> Cover {
    /// They fall on an even floor so far under the surface: what lies on it does not show.
    const FLOOR_M: f32 = 0.014;
    /// They are let go in a loose lattice, sideways and upwards this far apart (m), so many layers of it.
    const APART_M: f32 = 0.0062;
    const RISE_M: f32 = 0.0066;
    const LAYERS: i32 = 6;
    /// Width against the mean radius, and height: the least, and so much more.
    const WIDE: [f32; 2] = [1.0, 0.3];
    const HIGH: [f32; 2] = [0.58, 0.34];
    /// Least gap to the glass (m).
    const GAP_M: f32 = 0.0012;
    const STEPS: usize = 160;
    const STEP_S: f32 = 0.002;
    let [nx, nz] = bed.size.map(|l| (l / APART_M).floor().max(1.0) as i32);
    let floor = |x: f32, z: f32| (bed.height)(x, z) - FLOOR_M;
    let mut grains = Vec::new();
    let mut looks = Vec::new();
    for k in 0..LAYERS {
        for j in 0..nz {
            for i in 0..nx {
                let r = |n| unit([i, k, j], n);
                let base = radius(r(0));
                let rh = base * (WIDE[0] + WIDE[1] * r(1));
                let h = base * (HIGH[0] + HIGH[1] * r(2));
                let x = (i as f32 + r(3)) / nx as f32 * bed.size[0];
                let z = (j as f32 + r(4)) / nz as f32 * bed.size[1];
                let y = floor(x, z) + (k as f32 + 0.5 + 0.5 * r(5)) * RISE_M;
                if (bed.rock_sdf)([x, y, z]) < 0.0 {
                    continue;
                }
                grains.push(Grain {
                    pos: [x, y, z],
                    rh,
                    h,
                });
                looks.push([0, 1, 2, 3, 4].map(|n| r(6 + n)));
            }
        }
    }
    let lowest = grains.iter().map(|g| floor(g.pos[0], g.pos[2]));
    let dom = PackDomain {
        length_x: bed.size[0],
        depth_z: bed.size[1],
        y_floor: lowest.fold(f32::MAX, f32::min),
        floor: Some(&floor),
        band_m: f32::MAX,
        glass_gap_m: GAP_M,
        rock_sdf: bed.rock_sdf,
    };
    settle(&mut grains, &dom, STEPS, STEP_S);
    let ups = lean(&grains);
    let pebble = |((g, l), up): ((&Grain, &[f32; 5]), &V3)| {
        /// Length against width.
        const LONG: [f32; 2] = [1.15, 0.45];
        let e = (LONG[0] + LONG[1] * l[0]).sqrt();
        let a = l[1] * std::f32::consts::TAU;
        let short = direction(cross([a.cos(), 0.0, a.sin()], *up));
        Pebble {
            pos: g.pos,
            bed: (bed.height)(g.pos[0], g.pos[2]),
            axes: [cross(*up, short), *up, short],
            half: [g.rh * e, g.h, g.rh / e],
            looks: [l[2], l[3], l[4]],
        }
    };
    let mut pebbles: Vec<Pebble> = grains.iter().zip(&looks).zip(&ups).map(pebble).collect();
    let held = held(&grains, &pebbles);
    let mut of_each = held.into_iter();
    pebbles.retain(|_| of_each.next() == Some(true));
    let (stands, seen) = from_above(&pebbles, bed.size);
    /// Mean height of what one sees, over the surface (m).
    const PROUD_M: f32 = 0.0012;
    for p in &mut pebbles {
        p.pos[1] += PROUD_M - stands;
    }
    let of = |top: bool| {
        let deep = |p: &Pebble| p.bed - p.pos[1];
        let all = pebbles.iter().zip(&seen);
        all.filter(move |(p, s)| **s == top && (top || deep(p) < SEEN_M))
            .map(|(p, _)| *p)
    };
    let mut all: Vec<Pebble> = of(true).collect();
    let on_top = all.len();
    all.extend(of(false));
    Cover {
        pebbles: all,
        on_top,
    }
}

/// Which pebbles something holds: the bed, or a pebble under them that is held itself. The others were thrown up by rock, in
/// a narrow gap of it: they hang in the water, or lie on its steep sides where nothing would stay.
fn held(grains: &[Grain], pebbles: &[Pebble]) -> Vec<bool> {
    /// Grains touch up to this distance, against their size.
    const TOUCH: f32 = 1.12;
    /// One rests on another if it lies so much higher, as a share of both their heights.
    const OVER: f32 = 0.35;
    let mut under = vec![Vec::new(); grains.len()];
    crate::grain_pack::each_pair(grains, TOUCH, &mut |i, j, d| {
        if d[1].abs() > OVER * (grains[i].h + grains[j].h) {
            let (low, high) = if d[1] > 0.0 { (i, j) } else { (j, i) };
            under[high].push(low);
        }
    });
    let mut upwards: Vec<usize> = (0..grains.len()).collect();
    upwards.sort_by(|a, b| grains[*a].pos[1].total_cmp(&grains[*b].pos[1]));
    let mut held = vec![false; grains.len()];
    for g in upwards {
        let p = &pebbles[g];
        held[g] = match p.pos[1] - p.bed {
            up if up > PILED_M => false,
            up if up < BED_M => true,
            _ => under[g].iter().any(|u| held[*u]),
        };
    }
    held
}

/// Lower than this over the surface a pebble is part of the bed, and higher than this none is piled up (m).
const BED_M: f32 = 0.003;
const PILED_M: f32 = 0.007;

/// Which way is up for each grain: away from those it rests on.
fn lean(grains: &[Grain]) -> Vec<V3> {
    /// Grains touch up to this distance, against their size, and tip no further than this (sine).
    const TOUCH: f32 = 1.06;
    const MOST: f32 = 0.5;
    let mut push = vec![[0.0_f32; 3]; grains.len()];
    crate::grain_pack::each_pair(grains, TOUCH, &mut |i, j, d| {
        // The one above leans away from the one below
        let (up, d) = if d[1] < 0.0 {
            (i, d.map(|v| -v))
        } else {
            (j, d)
        };
        let n = direction(d);
        (0..3).for_each(|k| push[up][k] += n[k]);
    });
    let tipped = |p: &V3| {
        if p[1] <= 0.0 {
            return [0.0, 1.0, 0.0];
        }
        let n = direction(*p);
        let side = n[0].hypot(n[2]);
        let less = (MOST / side.max(1e-6)).min(1.0);
        let (x, z) = (n[0] * less, n[2] * less);
        [x, (1.0 - x * x - z * z).sqrt(), z]
    };
    push.iter().map(tipped).collect()
}

/// Look at the pebbles from above: how high over the bed what one sees is on average (m), and which ones one sees.
fn from_above(pebbles: &[Pebble], size: [f32; 2]) -> (f32, Vec<bool>) {
    /// One look for each square of this size (m), and a pebble counts as seen from so many looks on: 1 mm².
    const STEP_M: f32 = 0.0005;
    const LOOKS: u32 = 4;
    const NONE: u32 = u32::MAX;
    let [nx, nz] = size.map(|l| (l / STEP_M).ceil() as i32 + 1);
    let mut top = vec![(f32::MIN, NONE); (nx * nz) as usize];
    for (k, g) in pebbles.iter().enumerate() {
        let half = g.half.map(|h| h * FILLS);
        let scaled = |v: V3| -> V3 { std::array::from_fn(|m| dot(g.axes[m], v) / half[m]) };
        let up = scaled([0.0, 1.0, 0.0]);
        let reach = half[0].max(half[2]);
        let from = |c: f32| ((c - reach) / STEP_M).floor().max(0.0) as i32;
        let to = |c: f32, n: i32| (((c + reach) / STEP_M).ceil() as i32).min(n - 1);
        for i in from(g.pos[0])..=to(g.pos[0], nx) {
            for j in from(g.pos[2])..=to(g.pos[2], nz) {
                let v = scaled([
                    i as f32 * STEP_M - g.pos[0],
                    0.0,
                    j as f32 * STEP_M - g.pos[2],
                ]);
                // Where a line straight down meets the ellipsoid
                let (a, b, c) = (dot(up, up), dot(up, v), dot(v, v) - 1.0);
                let root = b * b - a * c;
                let at = &mut top[(i * nz + j) as usize];
                let y = g.pos[1] + (root.max(0.0).sqrt() - b) / a;
                if root > 0.0 && y > at.0 {
                    *at = (y, k as u32);
                }
            }
        }
    }
    let mut looks = vec![0; pebbles.len()];
    let (mut sum, mut n) = (0.0_f64, 0);
    for (y, k) in top.into_iter().filter(|t| t.1 != NONE) {
        looks[k as usize] += 1;
        sum += (y - pebbles[k as usize].bed) as f64;
        n += 1;
    }
    let seen = looks.into_iter().map(|l| l >= LOOKS).collect();
    ((sum / n.max(1) as f64) as f32, seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pebble_over_the_bed_needs_something_under_it() {
        const H: f32 = 0.002;
        let at = |ups: &[f32]| {
            let grain = |up: &f32| Grain {
                pos: [0.1, 0.1 + up, 0.1],
                rh: 0.003,
                h: H,
            };
            let pebble = |up: &f32| Pebble {
                pos: [0.1, 0.1 + up, 0.1],
                bed: 0.1,
                axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                half: [0.003, H, 0.003],
                looks: [0.0; 3],
            };
            let grains: Vec<Grain> = ups.iter().map(grain).collect();
            let pebbles: Vec<Pebble> = ups.iter().map(pebble).collect();
            held(&grains, &pebbles)
        };
        assert_eq!(at(&[0.001]), [true]);
        assert_eq!(at(&[0.015]), [false]);
        // On others, down to the bed, or on one that hangs itself
        assert_eq!(at(&[0.0060, 0.0010, 0.0035]), [true; 3]);
        assert_eq!(at(&[0.0065, 0.0015, 0.0200]), [false, true, false]);
        // None is piled up so high
        assert_eq!(
            at(&[0.0010, 0.0035, 0.0060, 0.0085]),
            [true, true, true, false]
        );
    }

    #[test]
    fn pebbles_cover_the_bed_and_keep_out_of_rock() {
        let height = |x: f32, _: f32| 0.1 + 0.1 * x;
        let rock = |p: V3| {
            ((p[0] - 0.1).powi(2) + (p[1] - 0.11).powi(2) + (p[2] - 0.1).powi(2)).sqrt() - 0.03
        };
        let bed = Bed {
            size: [0.2, 0.2],
            height: &height,
            rock_sdf: &rock,
        };
        let t = std::time::Instant::now();
        let c = cover(&bed, &|r| 0.00125 + r.powf(1.55) * 0.00295);
        eprintln!(
            "{} on top of {}, {:?}",
            c.on_top,
            c.pebbles.len(),
            t.elapsed()
        );
        let (stands, _) = from_above(&c.pebbles, bed.size);
        assert!((0.0005..0.002).contains(&stands), "{stands}");
        let sunk = c.pebbles.iter().filter(|p| rock(p.pos) < -0.001).count();
        assert!(sunk < c.pebbles.len() / 200, "{sunk} in the rock");
        // Under every place there is a pebble, but for the odd gap
        let gap = |x: f32, z: f32| {
            let near = |p: &&Pebble| (p.pos[0] - x).hypot(p.pos[2] - z) < p.half[2];
            rock([x, height(x, z), z]) > 0.006 && !c.pebbles.iter().any(|p| near(&p))
        };
        let spots = (5..35).flat_map(|i| (5..35).map(move |j| (i, j)));
        let gaps = spots.filter(|(i, j)| gap(*i as f32 * 0.005, *j as f32 * 0.005));
        let gaps = gaps.count();
        assert!(gaps < 40, "{gaps} gaps in 900");
    }
}
