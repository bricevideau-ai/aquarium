//! Grain of reef rock too fine for its mesh: a picture that repeats, seen from above, of broken coral skeleton baked
//! together, from a tenth of a millimetre to a few.
//!
//! Each texel holds the slope of the surface (red, green), how open it is, from 0 deep in a pit to 1 on a crest
//! (blue), and the tone of the fragment it is on (alpha).

use rayon::prelude::*;
use reef_kernels::sdf_math::{hash3, hash_f32, hash_u32};

/// Texels along each side, and how large that is on the rock (m).
pub const SIDE: usize = 2048;
pub const SIDE_M: f32 = 0.080;
/// Slope that the ends of red and green stand for.
pub const STEEPEST: f32 = 4.0;

const MM: f32 = SIDE as f32 / (SIDE_M * 1000.0);

/// Fragments of one size: how many, half their length and width (mm), how high they stand and how much that varies (mm),
/// and how much they lean.
struct Shards {
    count: u32,
    long: [f32; 2],
    wide: [f32; 2],
    high: [f32; 2],
    lean: f32,
    salt: u32,
}

const SHARDS: [Shards; 4] = [
    Shards {
        count: 900,
        long: [1.6, 3.4],
        wide: [0.8, 1.7],
        high: [0.25, 1.00],
        lean: 0.34,
        salt: 1,
    },
    Shards {
        count: 5200,
        long: [0.7, 1.7],
        wide: [0.35, 0.75],
        high: [0.10, 1.00],
        lean: 0.45,
        salt: 2,
    },
    Shards {
        count: 26000,
        long: [0.30, 0.75],
        wide: [0.14, 0.34],
        high: [0.05, 0.95],
        lean: 0.6,
        salt: 3,
    },
    Shards {
        count: 90000,
        long: [0.12, 0.28],
        wide: [0.08, 0.16],
        high: [0.05, 0.85],
        lean: 0.6,
        salt: 4,
    },
];

/// Pits: how many, radius (mm), depth (mm).
const PITS: [(u32, [f32; 2], f32, u32); 2] =
    [(420, [0.25, 0.85], 1.0, 11), (3600, [0.10, 0.26], 0.45, 12)];
/// Waves under the fragments, and grit on them: cells along a side, and height (mm).
const WAVES: [(i32, f32, u32); 3] = [(14, 0.75, 21), (37, 0.40, 22), (90, 0.18, 23)];
const GRIT: [(i32, f32, u32); 2] = [(420, 0.045, 31), (900, 0.030, 32)];
/// Radii (mm) over which a texel is compared with what is around it, and how far below (mm) it counts as shut in.
const AROUND: [(f32, f32); 3] = [(0.20, 0.16), (0.7, 0.50), (2.2, 1.1)];

/// Random number `k` of thing `i`.
fn roll(i: u32, k: u32, salt: u32) -> f32 {
    hash_f32(hash_u32(hash3(i as i32, k as i32, 0, salt)))
}

fn between([a, b]: [f32; 2], t: f32) -> f32 {
    a + (b - a) * t
}

/// Noise (-1 to 1) that repeats after `cells`, at `x, y` in cells.
fn noise(x: f32, y: f32, cells: i32, salt: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - ix as f32), ease(y - iy as f32));
    let at = |i: i32, j: i32| hash_f32(hash3(i.rem_euclid(cells), j.rem_euclid(cells), 0, salt));
    let low = at(ix, iy) + u * (at(ix + 1, iy) - at(ix, iy));
    let high = at(ix, iy + 1) + u * (at(ix + 1, iy + 1) - at(ix, iy + 1));
    2.0 * (low + v * (high - low)) - 1.0
}

/// Sum of `waves` at each texel.
fn waves(waves: &[(i32, f32, u32)]) -> Vec<f32> {
    let at = |i: usize| {
        let (x, y) = (
            (i % SIDE) as f32 / SIDE as f32,
            (i / SIDE) as f32 / SIDE as f32,
        );
        let one = |&(cells, high, salt): &(i32, f32, u32)| {
            high * noise(x * cells as f32, y * cells as f32, cells, salt)
        };
        waves.iter().map(one).sum()
    };
    (0..SIDE * SIDE).into_par_iter().map(at).collect()
}

/// Call `draw` with the numbers of the texels within `reach` of a place (texels) and where they lie from it.
fn around(at: [f32; 2], reach: f32, mut draw: impl FnMut(usize, [f32; 2])) {
    let n = SIDE as i32;
    let from = at.map(|v| (v - reach).floor() as i32);
    let to = at.map(|v| (v + reach).ceil() as i32);
    for y in from[1]..=to[1] {
        for x in from[0]..=to[0] {
            let i = (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
            draw(i, [x as f32 - at[0], y as f32 - at[1]]);
        }
    }
}

/// Mean over a square of `2 r + 1` texels around each.
fn blurred(src: &[f32], r: usize) -> Vec<f32> {
    let lines = |src: &[f32]| -> Vec<f32> {
        let mut out = vec![0.0f32; src.len()];
        out.par_chunks_mut(SIDE)
            .zip(src.par_chunks(SIDE))
            .for_each(|(out, line)| {
                let at = |i: isize| line[i.rem_euclid(SIDE as isize) as usize] as f64;
                let r = r as isize;
                let mut sum: f64 = (-r..=r).map(at).sum();
                for (i, o) in out.iter_mut().enumerate() {
                    *o = (sum / (2 * r + 1) as f64) as f32;
                    sum += at(i as isize + r + 1) - at(i as isize - r);
                }
            });
        // Turned over, so that the next pass goes the other way
        (0..src.len())
            .into_par_iter()
            .map(|i| out[(i % SIDE) * SIDE + i / SIDE])
            .collect()
    };
    lines(&lines(src))
}

/// Draw it: four bytes for each texel, line by line.
pub fn rock_grain() -> Vec<u8> {
    let side = SIDE as f32;
    let mut high = waves(&WAVES);
    let mut tone = vec![0.5f32; high.len()];
    for s in &SHARDS {
        for i in 0..s.count {
            let r = |k: u32| roll(i, k, s.salt);
            let at = [r(0) * side, r(1) * side];
            let (sin, cos) = (std::f32::consts::TAU * r(2)).sin_cos();
            let size = r(3) * r(3);
            let (long, wide) = (between(s.long, size) * MM, between(s.wide, size) * MM);
            let [lx, ly] = [r(4) - 0.5, r(5) - 0.5].map(|v| 2.0 * s.lean * v / MM);
            let own = r(6);
            // It lies on what is there already
            let under = high[(at[1] as usize % SIDE) * SIDE + at[0] as usize % SIDE];
            let base = under - 0.25 + between(s.high, 1.0) * 0.35 * r(7);
            // Broken ends: three cuts at any angle
            let cuts: [[f32; 3]; 3] = std::array::from_fn(|c| {
                let (s, c_) = (std::f32::consts::TAU * r(10 + c as u32)).sin_cos();
                [c_, s, 0.55 + 0.4 * r(20 + c as u32)]
            });
            around(at, long, |t, [dx, dy]| {
                let (u, v) = ((cos * dx + sin * dy) / long, (cos * dy - sin * dx) / wide);
                let mut rim = u * u + v * v;
                for [a, b, most] in cuts {
                    rim = rim.max((a * u + b * v) / most);
                }
                if rim < 1.0 {
                    // Flat on top with a round edge
                    let edge = (1.0 - rim.powi(4)).sqrt();
                    let h = base + lx * dx + ly * dy + (edge - 1.0) * wide / MM * 0.55;
                    if h > high[t] {
                        high[t] = h;
                        tone[t] = own;
                    }
                }
            });
        }
    }
    for (count, radius, deep, salt) in PITS {
        for i in 0..count {
            let r = |k: u32| roll(i, k, salt);
            let radius = between(radius, r(2) * r(2)) * MM;
            let turn = r(3) * std::f32::consts::TAU;
            around([r(0) * side, r(1) * side], 1.4 * radius, |t, [dx, dy]| {
                let way = dy.atan2(dx);
                let uneven =
                    1.0 + 0.22 * (2.0 * way + turn).sin() + 0.12 * (5.0 * way - 3.0 * turn).sin();
                let far = dx.hypot(dy) / (radius * uneven);
                if far < 1.0 {
                    high[t] -= deep * (1.0 - far.powi(4)) * (0.5 + 0.5 * r(4));
                }
            });
        }
    }
    let grit = waves(&GRIT);
    high.par_iter_mut().zip(&grit).for_each(|(h, g)| *h += g);

    let mean = AROUND.map(|(mm, _)| blurred(&high, (mm * MM) as usize));
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    (0..high.len())
        .into_par_iter()
        .flat_map_iter(|i| {
            let (x, y) = (i % SIDE, i / SIDE);
            let at = |x: usize, y: usize| high[y % SIDE * SIDE + x % SIDE];
            let slope = [
                at(x + 1, y) - at(x + SIDE - 1, y),
                at(x, y + 1) - at(x, y + SIDE - 1),
            ]
            .map(|d| 0.5 + 0.5 * (0.5 * MM * d / STEEPEST));
            let open: f32 = AROUND
                .iter()
                .zip(&mean)
                .map(|((_, deep), mean)| (1.0 - ((mean[i] - high[i]) / deep).max(0.0)).max(0.0))
                .product();
            [byte(slope[0]), byte(slope[1]), byte(open), byte(tone[i])]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It repeats without a seam, and its slopes and shades use their range without running over it.
    #[test]
    fn grain_repeats_and_fits_its_range() {
        let px = rock_grain();
        assert_eq!(px.len(), 4 * SIDE * SIDE);
        let step = |x0: usize, x1: usize| -> f64 {
            let d = |y: usize| {
                let at = |x: usize| px[4 * (y * SIDE + x) + 2] as f64;
                (at(x0) - at(x1)).abs()
            };
            (0..SIDE).map(d).sum::<f64>() / SIDE as f64
        };
        let inside = (1..9).map(|k| step(200 * k, 200 * k + 1)).sum::<f64>() / 8.0;
        let seam = step(SIDE - 1, 0);
        assert!(seam < 1.6 * inside, "seam {seam}, inside {inside}");
        let share = |channel: usize, f: fn(u8) -> bool| {
            px.iter()
                .skip(channel)
                .step_by(4)
                .filter(|v| f(**v))
                .count() as f64
                / (SIDE * SIDE) as f64
        };
        let over = share(0, |v| v == 0 || v == 255);
        assert!(over < 0.05, "{over} of it is too steep");
        assert!(share(2, |v| v < 80) > 0.02 && share(2, |v| v > 180) > 0.4);
    }
}
