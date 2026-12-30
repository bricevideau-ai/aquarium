//! Finding what is closest among thousands of things without looking at every one.

use std::collections::BTreeMap;

use crate::vec3::{dist, V3};

/// Things are put together in cubes of this size (m).
const CUBE_M: f32 = 0.04;
/// Rounding of the distances to the cubes (m).
const ROUNDING_M: f32 = 1e-5;

/// Balls in cubes: those in a cube that is far off are passed over together. What it finds is exactly what a
/// look at every ball finds.
#[derive(Clone, Debug, Default)]
pub(crate) struct Nearby {
    /// The balls cube by cube, with their numbers.
    balls: Vec<(V3, f32, u32)>,
    /// A ball around each cube's balls, and where they are in the list.
    cubes: Vec<(V3, f32, std::ops::Range<usize>)>,
}

impl Nearby {
    pub(crate) fn new(all: impl IntoIterator<Item = (V3, f32)>) -> Self {
        let mut cubes: BTreeMap<[i32; 3], Vec<(V3, f32, u32)>> = BTreeMap::new();
        for (k, (c, r)) in all.into_iter().enumerate() {
            let at = c.map(|x| (x / CUBE_M).floor() as i32);
            cubes.entry(at).or_default().push((c, r, k as u32));
        }
        let mut near = Self::default();
        for (at, balls) in cubes {
            let middle = at.map(|i| (i as f32 + 0.5) * CUBE_M);
            let reach = (balls.iter()).fold(f32::MIN, |o, (c, r, _)| o.max(dist(*c, middle) + r));
            let from = near.balls.len();
            near.balls.extend(balls);
            near.cubes.push((middle, reach, from..near.balls.len()));
        }
        near
    }

    /// Distance (m) from `q` to the closest ball, or `most` if none is closer.
    pub(crate) fn room(&self, q: V3, most: f32) -> f32 {
        self.closest(q, most).0
    }

    /// Number of the closest ball; the first one if several are as close.
    pub(crate) fn which(&self, q: V3) -> Option<usize> {
        self.closest(q, f32::INFINITY).1
    }

    /// Numbers, in order, of the balls that one of radius `within` around `q` touches. Some that it only nearly
    /// touches are among them.
    pub(crate) fn around(&self, q: V3, within: f32) -> Vec<usize> {
        let close = |c: &V3, r: f32| dist(*c, q) - r <= within + ROUNDING_M;
        let mut found: Vec<usize> = (self.cubes.iter())
            .filter(|(middle, reach, _)| dist(*middle, q) - reach <= within + 2.0 * ROUNDING_M)
            .flat_map(|(_, _, list)| &self.balls[list.clone()])
            .filter(|(c, r, _)| close(c, *r))
            .map(|(_, _, k)| *k as usize)
            .collect();
        found.sort_unstable();
        found
    }

    fn closest(&self, q: V3, most: f32) -> (f32, Option<usize>) {
        let mut best = (most, u32::MAX);
        for (middle, reach, list) in &self.cubes {
            if dist(*middle, q) - reach > best.0 + ROUNDING_M {
                continue;
            }
            for (c, r, k) in &self.balls[list.clone()] {
                let d = dist(*c, q) - r;
                if d < best.0 || (d == best.0 && *k < best.1) {
                    best = (d, *k);
                }
            }
        }
        (best.0, (best.1 != u32::MAX).then_some(best.1 as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::roll;

    #[test]
    fn it_finds_what_a_look_at_every_ball_finds() {
        let mut rng = 7;
        let mut point =
            |size: f32| -> V3 { std::array::from_fn(|_| size * (roll(&mut rng) - 0.1)) };
        let mut balls: Vec<(V3, f32)> = (0..3000).map(|_| (point(0.8), point(0.02)[0])).collect();
        // Two in the same place
        balls.push(balls[5]);
        let near = Nearby::new(balls.iter().copied());
        for k in 0..500 {
            let q = if k == 0 { balls[5].0 } else { point(1.0) };
            let away = |b: &(V3, f32)| dist(b.0, q) - b.1;
            let first =
                (0..balls.len()).min_by(|&a, &b| away(&balls[a]).total_cmp(&away(&balls[b])));
            assert_eq!(near.which(q), first);
            assert_eq!(near.room(q, 9.0), away(&balls[first.unwrap()]));
            assert_eq!(near.room(q, -1.0), -1.0);
            let inside = (0..balls.len()).filter(|&k| away(&balls[k]) <= 0.01 + ROUNDING_M);
            assert_eq!(near.around(q, 0.01), inside.collect::<Vec<_>>());
        }
        assert_eq!(Nearby::default().which([0.0; 3]), None);
    }
}
