//! The burrow of a goby: a chamber below a rock, whose underside is its roof, and a ramp down to it.
//!
//! In a few centimetres of loose sand nothing holds a hole open: it slides in at its angle of repose. Below a
//! rock only the sides are sand. The animal carries the sand out by the mouthful and strews it around; what slides
//! back in it digs out again. It would go on down to the bottom of the bed: a screen in the sand
//! ([`SandSurface::deepest_y`]) stops it there.
//!
//! Lengths without a unit are in body lengths. The numbers are assumed, see docs/sources/more-reef-fishes.md.

use reef_kernels::idx_2d;
use reef_kernels::units::SECONDS_PER_DAY;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::random::Dice;
use crate::sandbed::SandSurface;
use crate::vec3::V3;

/// Radius of the chamber, and half the width of the way in with the least of it (m).
const CHAMBER: f32 = 0.34;
const HALF_WIDE: f32 = 0.20;
const HALF_WIDE_M: f32 = 0.010;
/// The middle of the animal lies this far before the middle of the chamber.
const LIES_AT: f32 = 0.30;
/// Least height of the way in, also in m.
const HIGH: f32 = 0.25;
const HIGH_M: f32 = 0.012;
/// It digs this far below the rock, if nothing stops it.
const DEEP: f32 = 1.0;
/// Way from the middle of the chamber to the edge of the rock.
const UNDER: std::ops::Range<f32> = 0.5..1.3;
/// Slope of the ramp (degrees), a little less than that at which the sand comes to rest.
const RAMP_DEG: f32 = 31.0;
/// The drawn rock may bulge out this much (m).
const BULGE_M: f32 = 0.003;
/// How much of what is to be dug under the rock may be blocked by it.
const BLOCKED: f32 = 0.15;
/// The upper end of the ramp keeps this far from the panes (m).
const FROM_PANE_M: f32 = 0.010;
/// The sand is strewn over a ring this wide around the ramp, which begins this far from it (m).
const STREWN_M: f32 = 0.07;
const STREWN_FROM_M: f32 = 0.004;
/// Places looked at: every so many cells, in so many directions.
const EVERY: usize = 3;
const WAYS: usize = 16;
/// The way out looks to the front rather than back, and what chance adds.
const TO_FRONT: f32 = 1.0;
const AT_FRONT: f32 = 0.6;
const CHANCE: f32 = 0.5;
/// Far from the burrows of others rather than near, for each tank length (or width, if that is more) in between.
const FROM_OTHERS: f32 = 3.0;
const SEED: u32 = 0x51ed_270b;
/// Samples along the axis (m).
const STEP_M: f32 = 0.004;

/// A mouthful of sand with its pores (m^3 for each m^3 of body length cubed), and how many a day it carries by
/// daylight while there is much to do.
const MOUTHFUL: f32 = 5.0e-4;
const MOUTHFULS_PER_DAY: f32 = 1800.0;
/// It gets to work when this much sand is in the way (m^3), or more than this share of the burrow.
const WORTH_IT: f32 = 0.02;

/// Sand with its pores that a pistol shrimp carries out in a day of light, and in one load (m^3 for each m^3 of body
/// length cubed). *Alpheus bellulus* some 4 cm long made burrows of 0.16 to 0.26 L in 90 to 210 minutes
/// (docs/sources/shrimps.md).
const SHRIMP_A_DAY: f32 = 20.0;
const SHRIMP_LOAD: f32 = 7.0e-3;

/// What a goby and a pistol shrimp `length_m` long carry out in 24 hours of light (m^3).
pub(crate) fn goby_digs_m3_day(length_m: f32) -> f32 {
    mouthful_m3(length_m) * MOUTHFULS_PER_DAY
}

pub(crate) fn shrimp_digs_m3_day(length_m: f32) -> f32 {
    SHRIMP_A_DAY * length_m.powi(3)
}

/// Sand with its pores (m^3) that a pistol shrimp `length_m` long pushes ahead of it.
pub fn shrimp_load_m3(length_m: f32) -> f32 {
    SHRIMP_LOAD * length_m.powi(3)
}

/// Sand with its pores (m^3) that an animal `length_m` long carries at once.
pub fn mouthful_m3(length_m: f32) -> f32 {
    MOUTHFUL * length_m.powi(3)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Burrow {
    /// Middle of the chamber, and the way out (`x, z`).
    pub chamber: [f32; 2],
    pub out: [f32; 2],
    /// Its floor (m).
    pub floor_y: f32,
    /// How far along the way out the rock ends, and the ramp (m).
    pub door_m: f32,
    pub lip_m: f32,
    /// Height that the way in needs (m).
    high_m: f32,
    /// Cells of the sand and the heights they are dug down to (m).
    goals: Vec<(u32, f32)>,
    /// Cells that the sand is strewn over.
    heap: Vec<u32>,
    /// The underside of the rock along the way out, every `STEP_M`; `f32::MAX` in the open.
    roof: Vec<f32>,
    /// Sand that lay in it at first (m^3), and what has been carried out so far (m^3).
    pub size_m3: f32,
    pub carried_m3: f32,
}

/// The underside of the rock over the sand at `(x, z)`, looked for from `from` to `to` (m).
fn underside(baked: &BakedAquascape, x: f32, z: f32, from: f32, to: f32) -> Option<f32> {
    const LEAST_STEP_M: f32 = 0.001;
    let mut y = from;
    while y < to {
        let d = baked.field.eval_rock_sdf([x, y, z]);
        if d < 0.0 {
            return Some(y - BULGE_M);
        }
        y += d.max(LEAST_STEP_M);
    }
    None
}

impl Burrow {
    /// The best place for an animal `length_m` long, below the edge of a rock that does not reach too deep, and out of
    /// the way of the burrows of `others`. `None` if there is none.
    pub(crate) fn find(
        baked: &BakedAquascape,
        sand: &SandSurface,
        length_m: f32,
        seed: u32,
        others: &[&Burrow],
    ) -> Option<Self> {
        let deepest = sand.deepest_y();
        let high = (HIGH * length_m).max(HIGH_M);
        let half = (HALF_WIDE * length_m).max(HALF_WIDE_M);
        // The rock over each cell of closed sand
        let under: Vec<Option<f32>> = {
            use rayon::prelude::*;
            (0..sand.len())
                .into_par_iter()
                .map(|c| {
                    if sand.open[c] {
                        return None;
                    }
                    let [x, z] = sand.cell_xz(c % sand.nx, c / sand.nx);
                    underside(baked, x, z, deepest, sand.h[c] + high)
                })
                .collect()
        };
        let mut dice = Dice(seed ^ SEED);
        let mut best: Option<(f32, Self)> = None;
        for k in (0..sand.nz).step_by(EVERY) {
            for i in (0..sand.nx).step_by(EVERY) {
                let c = idx_2d(i, k, sand.nx);
                if under[c].is_none_or(|roof| roof < deepest + high) {
                    continue;
                }
                let chamber = sand.cell_xz(i, k);
                let away = others
                    .iter()
                    .map(|o| (chamber[0] - o.chamber[0]).hypot(chamber[1] - o.chamber[1]));
                let away =
                    away.reduce(f32::min).unwrap_or(0.0) / (sand.nx.max(sand.nz) as f32 * sand.dx);
                for w in 0..WAYS {
                    let turn = std::f32::consts::TAU * w as f32 / WAYS as f32;
                    let out = [turn.sin(), turn.cos()];
                    let score = TO_FRONT * out[1]
                        + AT_FRONT * chamber[1] / (sand.nz as f32 * sand.dx)
                        + CHANCE * dice.roll()
                        + FROM_OTHERS * away;
                    if best.as_ref().is_some_and(|b| b.0 >= score) {
                        continue;
                    }
                    let place = (chamber, out);
                    if let Some(b) = Self::here(sand, &under, place, deepest, high, half, length_m)
                        .filter(|b| others.iter().all(|o| b.is_apart(o)))
                    {
                        best = Some((score, b));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    fn here(
        sand: &SandSurface,
        under: &[Option<f32>],
        (chamber, out): ([f32; 2], [f32; 2]),
        deepest: f32,
        high: f32,
        half: f32,
        length_m: f32,
    ) -> Option<Self> {
        let at = |s: f32| [chamber[0] + s * out[0], chamber[1] + s * out[1]];
        let cell = |p: [f32; 2]| {
            let (i, k) = sand.cell_at(p[0], p[1]);
            idx_2d(i, k, sand.nx)
        };
        let mut door = 0.0;
        while !sand.open[cell(at(door))] {
            under[cell(at(door))].filter(|roof| *roof >= deepest + high)?;
            door += STEP_M;
            if door > UNDER.end * length_m {
                return None;
            }
        }
        if door < UNDER.start * length_m {
            return None;
        }
        // What is below the rock
        let radius = CHAMBER * length_m;
        let mut below = Vec::new();
        for c in 0..sand.len() {
            let [x, z] = sand.cell_xz(c % sand.nx, c / sand.nx);
            let d = [x - chamber[0], z - chamber[1]];
            let s = d[0] * out[0] + d[1] * out[1];
            let aside = (d[0] * out[1] - d[1] * out[0]).abs();
            let inside =
                d[0].hypot(d[1]) < radius || (0.0..door + half).contains(&s) && aside < half;
            if inside && !sand.open[c] {
                below.push((c, under[c].unwrap_or(sand.h[c])));
            }
        }
        let mut roofs: Vec<f32> = below.iter().map(|b| b.1).collect();
        roofs.sort_by(f32::total_cmp);
        let lowest = roofs[(BLOCKED * roofs.len() as f32) as usize];
        let floor_y = (lowest - DEEP * length_m).max(deepest);
        if lowest < floor_y + high {
            return None;
        }
        // The ramp up from there
        let slope = RAMP_DEG.to_radians().tan();
        let mut lip = door + half;
        loop {
            let p = at(lip);
            let edge =
                |v: f32, n: usize| (FROM_PANE_M..n as f32 * sand.dx - FROM_PANE_M).contains(&v);
            if !edge(p[0], sand.nx) || !edge(p[1], sand.nz) || !sand.open[cell(p)] {
                return None;
            }
            if floor_y + slope * (lip - door - half) >= sand.h[cell(p)] {
                break;
            }
            lip += STEP_M;
        }
        // Sand beside it, below the rock as well, slides in until it lies at that slope. Rock that reaches down keeps
        // the sand behind it in place.
        let far = |c: usize| {
            let [x, z] = sand.cell_xz(c % sand.nx, c / sand.nx);
            let d = [x - chamber[0], z - chamber[1]];
            let s = (d[0] * out[0] + d[1] * out[1]).clamp(0.0, door);
            let beside = (d[0] - s * out[0]).hypot(d[1] - s * out[1]);
            (beside - half).min(d[0].hypot(d[1]) - radius)
        };
        let goal = |c: usize| floor_y + slope * far(c).max(0.0);
        let to_dig = |c: usize| goal(c) < under[c].map_or(sand.h[c], |roof| roof.min(sand.h[c]));
        let mut goals = Vec::new();
        let mut seen = vec![false; sand.len()];
        let mut next: Vec<usize> = below.iter().map(|b| b.0).collect();
        while let Some(c) = next.pop() {
            if std::mem::replace(&mut seen[c], true) || !to_dig(c) {
                continue;
            }
            goals.push((c as u32, goal(c)));
            let (i, k) = (c % sand.nx, c / sand.nx);
            next.extend((i > 0).then(|| c - 1));
            next.extend((i + 1 < sand.nx).then(|| c + 1));
            next.extend((k > 0).then(|| c - sand.nx));
            next.extend((k + 1 < sand.nz).then(|| c + sand.nx));
        }
        goals.sort_by_key(|g| g.0);
        let edge = lip - door - half + STREWN_FROM_M;
        let heap: Vec<u32> = (0..sand.len())
            .filter(|&c| sand.open[c] && !to_dig(c) && (edge..edge + STREWN_M).contains(&far(c)))
            .map(|c| c as u32)
            .collect();
        if heap.is_empty() {
            return None;
        }
        let roof = (0..=(door / STEP_M) as usize)
            .map(|k| under[cell(at(k as f32 * STEP_M))].unwrap_or(f32::MAX))
            .collect();
        Some(Self {
            chamber,
            out,
            floor_y,
            door_m: door,
            lip_m: lip,
            high_m: high,
            goals,
            heap,
            roof,
            size_m3: 0.0,
            carried_m3: 0.0,
        })
    }

    /// Whether neither is dug where the other is, nor strews its sand there.
    fn is_apart(&self, other: &Self) -> bool {
        let digs = |b: &Self, c: u32| b.goals.binary_search_by_key(&c, |g| g.0).is_ok();
        let clear = |a: &Self, b: &Self| {
            let cells = a.goals.iter().map(|g| g.0).chain(a.heap.iter().copied());
            cells.into_iter().all(|c| !digs(b, c))
        };
        clear(self, other) && clear(other, self)
    }

    #[cfg(test)]
    pub(crate) fn goals(&self) -> &[(u32, f32)] {
        &self.goals
    }

    /// Begin: the sand under the rock may be taken out from now on.
    pub(crate) fn begin(&mut self, baked: &BakedAquascape, sand: &mut SandSurface) {
        for &(c, goal) in &self.goals {
            let c = c as usize;
            if !sand.open[c] {
                let [x, z] = sand.cell_xz(c % sand.nx, c / sand.nx);
                let roof = underside(baked, x, z, goal, sand.h[c] + self.high_m);
                sand.open_under(c, roof.unwrap_or(sand.h[c]).max(goal));
            }
        }
        self.size_m3 = sand.left_to_dig(&self.goals);
    }

    /// Whether there is enough to do.
    pub fn needs_work(&self, sand: &SandSurface) -> bool {
        sand.left_to_dig(&self.goals) > WORTH_IT * self.size_m3
    }

    /// Animals that carry out `a_day` (m^3) in 24 hours work on it for `dt_s`.
    pub(crate) fn dig(&mut self, sand: &mut SandSurface, a_day: f32, dt_s: f32) {
        if !self.needs_work(sand) {
            return;
        }
        let heap: Vec<(usize, f32)> = self.heap.iter().map(|&c| (c as usize, 1.0)).collect();
        self.carried_m3 += sand.dig_to(&self.goals, a_day * dt_s / SECONDS_PER_DAY, &heap);
    }

    /// The point `s` (m) along the way out, `aside` (m) to its left, and `up` (m) over the ground there, given by `ground`.
    pub(crate) fn at(&self, s: f32, aside: f32, up: f32, ground: impl Fn(f32, f32) -> f32) -> V3 {
        let x = self.chamber[0] + s * self.out[0] + aside * self.out[1];
        let z = self.chamber[1] + s * self.out[1] - aside * self.out[0];
        [x, ground(x, z) + up, z]
    }

    /// How far along the way out `p` is, and how far beside it (m).
    pub(crate) fn along(&self, p: V3) -> [f32; 2] {
        let d = [p[0] - self.chamber[0], p[2] - self.chamber[1]];
        [
            d[0] * self.out[0] + d[1] * self.out[1],
            d[0] * self.out[1] - d[1] * self.out[0],
        ]
    }

    /// How far down it one can get, as a distance along the way out (m); 0 or less once the chamber is open.
    pub(crate) fn open_to(&self, ground: impl Fn(f32, f32) -> f32) -> f32 {
        for (k, &roof) in self.roof.iter().enumerate().rev() {
            let s = k as f32 * STEP_M;
            let y = self.at(s, 0.0, 0.0, &ground)[1];
            if roof - y < self.high_m {
                return s + STEP_M;
            }
        }
        0.0
    }

    /// Where an animal `length_m` long lies in it, as a distance along the way out (m).
    pub(crate) fn lies_at(&self, length_m: f32) -> f32 {
        LIES_AT * length_m
    }

    /// The pit as a whole, for drawing the rock that it bares.
    pub fn bared(&self) -> reef_procgen::visual_rock::Bared {
        /// The rock is drawn this much further around it (m).
        const AROUND_M: f32 = 0.02;
        let deep = self.lip_m - self.door_m;
        reef_procgen::visual_rock::Bared {
            at: self.chamber,
            radius_m: self.lip_m + AROUND_M,
            depth_m: deep * RAMP_DEG.to_radians().tan(),
        }
    }

    /// Whether `(x, z)` lies in the pit or its ramp, or closer to it than `near` (m).
    pub(crate) fn is_near(&self, x: f32, z: f32, near: f32) -> bool {
        let [s, aside] = self.along([x, 0.0, z]);
        (s - s.clamp(0.0, self.door_m)).hypot(aside) < self.lip_m - self.door_m + near
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TankConfig;
    use crate::fish::FishSpecies;
    use crate::flow::FlowSolveOptions;
    use crate::light::LightSolveOptions;
    use crate::world::ReefWorld;
    use reef_procgen::config::AquascapePreset;

    fn tank(gobies: usize, screen: Option<f32>) -> ReefWorld {
        tank_with(TankConfig::default().aquascape.preset, gobies, 0, screen)
    }

    fn tank_with(
        preset: AquascapePreset,
        gobies: usize,
        pink: usize,
        screen: Option<f32>,
    ) -> ReefWorld {
        let mut cfg = TankConfig::default();
        cfg.aquascape.preset = preset;
        cfg.cleanup_crew.fishes[FishSpecies::PinkGoby as usize] = pink;
        cfg.bed.mid_screen_depth_m = screen;
        cfg.cleanup_crew.fishes[FishSpecies::WatchmanGoby as usize] = gobies;
        let flow = FlowSolveOptions {
            coarse_steps: 300,
            warmup_steps: 80,
            average_steps: 30,
            ..Default::default()
        };
        let light = LightSolveOptions {
            direct_samples: 8,
            bounce_samples: 8,
            volume_samples: 4,
            ..Default::default()
        };
        let mut w = ReefWorld::build(cfg, flow, light);
        w.sim_time_s = 5.0 * 3600.0;
        w.prepare_fishes();
        w
    }

    /// `days` of digging without a break, and sand that slides.
    fn dig(w: &mut ReefWorld, days: usize) {
        for _ in 0..24 * days {
            w.fishes
                .dig(&w.baked, &mut w.sand, &w.shrimps.diggers(), 1.0, 3600.0);
            w.sand.avalanche(200);
        }
    }

    #[test]
    fn it_digs_below_a_rock_down_to_the_screen() {
        for (screen, deep) in [(Some(0.045), false), (None, true)] {
            let mut w = tank(1, screen);
            dig(&mut w, 0);
            w.fishes.dig(&w.baked, &mut w.sand, &[], 0.0, 1.0);
            let before = w.sand.total_volume_m3();
            let b = w
                .fishes
                .burrow(FishSpecies::WatchmanGoby)
                .expect("a place")
                .clone();
            assert!(
                b.open_to(|x, z| w.sand.height_at(x, z)) > 0.0,
                "open from the start"
            );
            dig(&mut w, if deep { 20 } else { 8 });
            let after = w.sand.total_volume_m3();
            assert!(
                (after / before - 1.0).abs() < 1e-4,
                "{before} to {after} m3 of sand"
            );
            let b = w
                .fishes
                .burrow(FishSpecies::WatchmanGoby)
                .expect("still there")
                .clone();
            let left = w.sand.left_to_dig(&b.goals) / b.size_m3;
            println!(
                "{screen:?}: size {} L, carried {} L, {left} left",
                1e3 * b.size_m3,
                1e3 * b.carried_m3
            );
            if !deep {
                assert!(left < 0.05, "{left} of it left to dig");
                let ground = |x: f32, z: f32| w.sand.height_at(x, z);
                assert!(b.open_to(ground) <= 0.0, "closed at {}", b.open_to(ground));
                let [x, z] = b.chamber;
                let rock = underside(&w.baked, x, z, ground(x, z), 0.2).expect("a roof");
                assert!(
                    rock - ground(x, z) > 0.012,
                    "{} m high",
                    rock - ground(x, z)
                );
            }
            let screen_y = w.config.bed.plenum_height_m + 0.045;
            let lowest = w.sand.h.iter().copied().fold(f32::MAX, f32::min);
            assert_eq!(lowest < screen_y, deep, "down to {lowest} m");
        }
    }

    #[test]
    fn a_pair_lives_in_the_burrow_it_digs() {
        const DT: f32 = 1.0 / 60.0;
        let mut w = tank(2, Some(0.045));
        dig(&mut w, 3);
        let burrow = w
            .fishes
            .burrow(FishSpecies::WatchmanGoby)
            .expect("a place")
            .clone();
        // It is seen at work: in the pit, and spitting sand beyond the ramp
        let (mut down, mut out, mut home) = (0, 0, 0);
        let mut check = |w: &mut ReefWorld, seconds: usize| {
            for _ in 0..60 * seconds {
                let was: Vec<_> = w.fishes.fishes.iter().map(|f| f.pos).collect();
                w.advance_snails_visual(DT);
                for (f, was) in w.fishes.fishes.iter().zip(was) {
                    let pace = crate::vec3::dist(f.pos, was) / DT / f.length_m;
                    assert!(pace < 14.0, "{pace} lengths per second, {:?}", f.motion);
                    let over = f.pos[1] - w.sand.height_at(f.pos[0], f.pos[2]);
                    assert!(
                        over > 0.002,
                        "{over} m over the ground at {:?} {:?}",
                        f.pos,
                        f.motion
                    );
                    let rock = w.baked.field.eval_rock_sdf(f.pos);
                    assert!(
                        rock > 0.002,
                        "{rock} m from the rock at {:?} {:?}",
                        f.pos,
                        f.motion
                    );
                    let [s, _] = burrow.along(f.pos);
                    down += (over < 0.02 && s < burrow.door_m + 0.02) as usize;
                    out += (s > burrow.lip_m) as usize;
                }
            }
        };
        check(&mut w, 90);
        dig(&mut w, 6);
        check(&mut w, 30);
        // A fright, and the night
        w.fishes.startle(0);
        w.fishes.startle(1);
        check(&mut w, 6);
        for f in &w.fishes.fishes {
            home += f.motion.in_hole() as usize;
            let [s, aside] = burrow.along(f.pos);
            assert!(
                s < burrow.door_m && aside.abs() < 0.03,
                "{s} m along, {aside} m beside"
            );
        }
        assert_eq!(home, 2, "in the burrow");
        w.sim_time_s = 16.0 * 3600.0;
        check(&mut w, 40);
        assert!(
            w.fishes.fishes.iter().all(|f| f.motion.in_hole()),
            "awake at night"
        );
        w.sim_time_s = 29.0 * 3600.0;
        check(&mut w, 60);
        assert!(
            !w.fishes.fishes.iter().all(|f| f.motion.in_hole()),
            "asleep by day"
        );
        assert!(
            down > 60 && out > 60,
            "{down} steps down there, {out} beyond the ramp"
        );
    }

    /// The yellow and the pink-spotted goby in one tank, and what a save keeps of it.
    #[test]
    fn each_species_digs_its_own_burrow() {
        // Two islands, each with a rock to dig under
        let mut w = tank_with(AquascapePreset::TwinIslandCanyon, 1, 1, Some(0.045));
        dig(&mut w, 8);
        let of = [FishSpecies::WatchmanGoby, FishSpecies::PinkGoby];
        let [yellow, pink] = of.map(|s| w.fishes.burrow(s).expect("a place").clone());
        assert!(yellow.is_apart(&pink));
        for (b, s) in [&yellow, &pink].into_iter().zip(of) {
            let left = w.sand.left_to_dig(&b.goals) / b.size_m3;
            println!("{s:?}: {:?}, {} L, {left} left", b.chamber, 1e3 * b.size_m3);
            assert!(left < 0.05, "{left} of it left to dig");
            let f = w.fishes.fishes.iter().find(|f| f.species == s).unwrap();
            assert!(
                b.along(f.home.hole)[0].abs() < 0.05,
                "{s:?} lives elsewhere"
            );
        }
        let bytes = crate::snapshot::checkpoint_to_bytes(&w).unwrap();
        let back = crate::snapshot::checkpoint_from_bytes(&bytes).unwrap();
        for (b, s) in [&yellow, &pink].into_iter().zip(of) {
            assert_eq!(back.fishes.burrow(s).expect("saved").chamber, b.chamber);
        }
        // With the shared burrow of an older save, the second one goes to look for its own
        w.fishes.set_only_burrow(Some(yellow.clone()));
        assert!(w.fishes.burrow(FishSpecies::PinkGoby).is_none());
        assert_eq!(w.fishes.burrows().next().unwrap().chamber, yellow.chamber);
    }
}
