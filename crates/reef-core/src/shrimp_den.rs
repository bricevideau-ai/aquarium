//! What a pistol shrimp does in its burrow, for the viewer: load after load of sand up the ramp, pushed ahead with
//! its claws, and out only while a goby keeps watch, if there is one.
//!
//! In the wild the shrimp hardly sees. It comes out once the goby lies at the entrance, keeps an antenna on it, and
//! runs back in as soon as the fish does (docs/sources/shrimps.md). Speeds and times are by eye. Lengths without a
//! unit are in body lengths.

use reef_procgen::BakedAquascape;

use crate::burrow::Burrow;
use crate::fish_chart::Chart;
use crate::random::Dice;
use crate::shrimp::Shrimp;
use crate::vec3::{dist, normalize, tangent, V3};

/// It walks at this pace, and runs back in at this one (1/s); it turns this fast (rad/s).
const WALKS: f32 = 0.45;
const RUNS: f32 = 5.0;
const TURNS: f32 = 3.0;
/// It turns round when it wants to go this much the other way (cosine).
const TURNS_ROUND: f32 = -0.5;
/// It is there when it is this near.
const THERE: f32 = 0.06;
/// How far its claws reach ahead of its middle, and where they hold the sand.
const REACH: f32 = 0.80;
const HOLDS: f32 = 0.66;
const HOLDS_HIGH: f32 = 0.05;
/// It rests this far out of the innermost place, with its face to the way out.
const RESTS_AT: f32 = 0.75;
/// It scrapes a load together for this long, and drops it in this time (s).
const DIGS_S: (f32, f32) = (2.0, 4.0);
const DROPS_S: f32 = 0.9;
/// Pause between two outings while there is much to dig, and otherwise (s).
const PAUSE_S: (f32, f32) = (1.0, 5.0);
const REST_S: (f32, f32) = (25.0, 90.0);
/// It drops the sand this far beyond the ramp, and to the side.
const BEYOND: (f32, f32) = (-0.2, 0.5);
const ASIDE: f32 = 0.6;
/// Half the width of a goby and of the shrimp, in lengths of each.
const GOBY_WIDE: f32 = 0.10;
const WIDE: f32 = 0.16;
/// Half the length of a goby, and how far ahead the shrimp begins to give way to it, in lengths of each.
const GOBY_LONG: f32 = 0.5;
const GIVES_WAY: f32 = 0.80;
/// Room beside a goby to turn round in once the sand is dropped, instead of half its width.
const TURNS_IN: f32 = 0.55;
/// It goes no further out of its way than this, but waits for the goby to turn.
const DETOUR: f32 = 1.2;
/// The slope of the ground is felt over this.
const FEELS: f32 = 0.35;
/// The antenna reaches this far to the tail of a goby, which ends this far behind the middle of the fish.
const FEELER: f32 = 2.0;
const TAIL: f32 = 0.45;
/// How soon the body follows the ground (1/s).
const LEANS: f32 = 6.0;

/// A goby at the burrow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guard {
    pub pos: V3,
    pub nose: V3,
    pub length_m: f32,
    /// It lies there at ease and looks out.
    pub watches: bool,
}

impl Guard {
    fn tail(&self) -> V3 {
        std::array::from_fn(|k| self.pos[k] - TAIL * self.length_m * self.nose[k])
    }
}

/// The burrow as the shrimp finds it now.
pub(crate) struct Den<'a> {
    pub burrow: &'a Burrow,
    pub baked: &'a BakedAquascape,
    pub chart: &'a Chart,
    /// There is much to dig, and it is day.
    pub works: bool,
    pub day: bool,
    pub gobies: Vec<Guard>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Act {
    #[default]
    Rests,
    /// Scrapes sand together at the end of what is open.
    Digs,
    Carries,
    Drops,
}

/// What it is doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Digging {
    act: Act,
    left_s: f32,
    /// Where it takes the sand: along the way out and beside it (m).
    to: [f32; 2],
    holds: bool,
    /// Loads it has dropped.
    loads: u32,
    /// The goby that it feels.
    pub(crate) touches: Option<V3>,
}

impl Den<'_> {
    fn ground(&self, x: f32, z: f32) -> f32 {
        self.chart.sand_y(self.baked, x, z)
    }

    /// Whether it may come out: a goby lies on guard, or none lives here.
    fn is_safe(&self) -> bool {
        self.day && (self.gobies.is_empty() || self.gobies.iter().any(|g| g.watches))
    }

    /// The way up from the ground at `p`.
    fn up(&self, p: V3, feels: f32) -> V3 {
        let [x, _, z] = p;
        let slope = |dx: f32, dz: f32| {
            (self.ground(x + dx, z + dz) - self.ground(x - dx, z - dz)) / (2.0 * feels)
        };
        normalize([-slope(feels, 0.0), 1.0, -slope(0.0, feels)])
    }

    /// How far beside the middle it passes at `s`, if it would rather be at `aside` (m): clear of the gobies, however
    /// they lie, with `room` (body lengths) for itself. None if one bars the way.
    fn lane(&self, s: f32, aside: f32, side: f32, l: f32, room: f32) -> Option<f32> {
        let mut lane = aside;
        for g in &self.gobies {
            let body = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|t| {
                let at = t * GOBY_LONG * g.length_m;
                self.burrow
                    .along(std::array::from_fn(|k| g.pos[k] + at * g.nose[k]))
            });
            let near = GOBY_WIDE * g.length_m + GIVES_WAY * l;
            let in_way = body.iter().filter(|p| (p[0] - s).abs() < near);
            let Some((low, high)) = in_way.fold(None, |m: Option<(f32, f32)>, p| {
                let (low, high) = m.unwrap_or((p[1], p[1]));
                Some((low.min(p[1]), high.max(p[1])))
            }) else {
                continue;
            };
            let gap = GOBY_WIDE * g.length_m + room * l;
            if lane > low - gap && lane < high + gap {
                // The outer side, where two lie beside each other
                let to = if self.gobies.len() > 1 {
                    self.burrow.along(g.pos)[1].signum()
                } else {
                    side
                };
                lane = if to > 0.0 { high + gap } else { low - gap };
            }
        }
        (lane.abs() < DETOUR * l).then_some(lane)
    }
}

/// Move `s`, the shrimp number `k` of its burrow, on by `dt` seconds.
pub(crate) fn advance(s: &mut Shrimp, k: usize, den: &Den, dt: f32) {
    let l = s.length_m;
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    let ground = |x: f32, z: f32| den.ground(x, z);
    let open = den.burrow.open_to(ground).max(0.0);
    let inside = [open + RESTS_AT * l, 0.0];
    let mut dice = Dice(s.rng());
    let fresh = s.den.is_none();
    let mut d = s.den.unwrap_or(Digging {
        left_s: dice.within(PAUSE_S),
        ..Digging::default()
    });
    if fresh {
        s.pos = den.burrow.at(inside[0], side * WIDE * l, 0.0, ground);
        s.normal = den.up(s.pos, FEELS * l);
        s.heading = tangent(s.normal, [den.burrow.out[0], 0.0, den.burrow.out[1]]);
    }
    let safe = den.is_safe() && !s.shell_is_soft();
    d.left_s -= dt;
    let (at_m, facing) = match d.act {
        Act::Rests => (inside, 1.0),
        Act::Digs => ([open + REACH * l, 0.0], -1.0),
        Act::Carries | Act::Drops => (d.to, 1.0),
    };
    let outside = matches!(d.act, Act::Carries | Act::Drops);
    if !safe && outside {
        // Whatever it holds it keeps for the next time
        d.act = Act::Rests;
        d.left_s = dice.within(PAUSE_S);
    }
    let run = !safe && den.burrow.along(s.pos)[0] > inside[0] + THERE * l;
    let room = if outside { TURNS_IN } else { WIDE };
    let there = walk(s, den, at_m, facing, (side, room), run, dt);
    match d.act {
        Act::Rests => {
            if there && safe && d.left_s <= 0.0 {
                d.act = if d.holds { Act::Carries } else { Act::Digs };
                d.left_s = dice.within(DIGS_S);
                d.to = place(den, l, &mut dice);
            }
        }
        Act::Digs => {
            if !there {
                d.left_s = d.left_s.max(DIGS_S.0);
            } else if d.left_s <= 0.0 {
                d.holds = true;
                d.act = Act::Carries;
                d.to = place(den, l, &mut dice);
            }
        }
        Act::Carries => {
            if there {
                d.act = Act::Drops;
                d.left_s = DROPS_S;
            }
        }
        Act::Drops => {
            if d.left_s < 0.6 * DROPS_S && d.holds {
                d.holds = false;
                d.loads += 1;
            }
            if d.left_s <= 0.0 {
                d.act = Act::Rests;
                d.left_s = dice.within(if den.works { PAUSE_S } else { REST_S });
            }
        }
    }
    let feels = |g: &&Guard| dist(g.tail(), s.pos) < FEELER * l;
    d.touches = den.gobies.iter().filter(feels).map(|g| g.tail()).next();
    s.set_rng(dice.0);
    s.den = Some(d);
}

/// Where it takes a load: beyond the ramp, in the open.
fn place(den: &Den, l: f32, dice: &mut Dice) -> [f32; 2] {
    const TRIES: usize = 8;
    let b = den.burrow;
    let free = |to: &[f32; 2]| {
        // Its claws too
        [0.0, REACH].iter().all(|ahead| {
            let p = b.at(to[0] + ahead * l, to[1], 0.25 * l, |x, z| den.ground(x, z));
            den.chart.solid_at(den.baked, p) > 0.15 * l
        })
    };
    (0..TRIES)
        .map(|_| {
            let to = b.lip_m + dice.within(BEYOND) * l;
            [to, dice.between(-ASIDE, ASIDE) * l]
        })
        .find(free)
        .unwrap_or([b.lip_m - REACH * l, 0.0])
}

/// A step towards `to` (along the way out, and beside it). It turns to face the way it goes, and once there out
/// (`facing` 1) or in (-1); running, it goes backwards if need be. Returns whether it is there.
fn walk(
    s: &mut Shrimp,
    den: &Den,
    to: [f32; 2],
    facing: f32,
    (side, room): (f32, f32),
    run: bool,
    dt: f32,
) -> bool {
    let l = s.length_m;
    let out = den.burrow.out;
    let [along, aside] = den.burrow.along(s.pos);
    let mut left = to[0] - along;
    let there = left.abs() < THERE * l;
    let lane = den.lane(along, to[1], side, l, room);
    if lane.is_none() && !run && !there {
        // Its feet stay where they are
        left = 0.0;
    }
    let off = lane.unwrap_or(aside) - aside;
    // Sideways only as it goes ahead, more steeply the further it is off
    let go = [left, off.clamp(-0.8 * left.abs(), 0.8 * left.abs())];
    let level = |v: [f32; 2]| {
        [
            v[0] * out[0] + v[1] * out[1],
            0.0,
            v[0] * out[1] - v[1] * out[0],
        ]
    };
    let want = if there || left == 0.0 {
        level([facing, 0.0])
    } else {
        normalize(level(go))
    };
    let want = tangent(s.normal, want);
    let cos: f32 = (0..3).map(|k| want[k] * s.heading[k]).sum();
    if !run {
        let up = s.normal;
        let left_of = crate::vec3::cross(up, s.heading);
        let sin: f32 = (0..3).map(|k| want[k] * left_of[k]).sum();
        let mut turn = sin.atan2(cos);
        let beside = den.gobies.iter().map(|g| den.burrow.along(g.pos));
        let beside = beside.filter(|g| (g[0] - along).abs() < 2.0 * l);
        if let Some(g) = beside.last().filter(|_| cos < TURNS_ROUND) {
            // Its claws go round on the side away from the goby
            let away = level([0.0, (aside - g[1]).signum()]);
            let to: f32 = (0..3).map(|k| away[k] * left_of[k]).sum();
            turn = turn.abs() * to.signum();
        }
        let turn = turn.clamp(-TURNS * dt, TURNS * dt);
        let (sn, cs) = turn.sin_cos();
        s.heading = std::array::from_fn(|k| s.heading[k] * cs + left_of[k] * sn);
    }
    if !there {
        let pace = if run {
            RUNS
        } else {
            WALKS * ((cos - 0.5) / 0.4).clamp(0.0, 1.0)
        };
        let far = go[0].hypot(go[1]).max(1e-6);
        let step = (pace * l * dt).min(far);
        let (a, b) = (along + go[0] / far * step, aside + go[1] / far * step);
        s.pos = den.burrow.at(a, b, 0.0, |x, z| den.ground(x, z));
    } else {
        s.pos[1] = den.ground(s.pos[0], s.pos[2]);
    }
    let up = den.up(s.pos, FEELS * l);
    let ease = 1.0 - (-LEANS * dt).exp();
    s.normal = normalize(std::array::from_fn(|k| {
        s.normal[k] + (up[k] - s.normal[k]) * ease
    }));
    s.heading = tangent(s.normal, s.heading);
    let turned = cos > 0.9;
    there && turned
}

impl Digging {
    /// Loads of sand it has dropped so far.
    pub fn loads(&self) -> u32 {
        self.loads
    }

    /// Whether it carries one.
    pub fn holds(&self) -> bool {
        self.holds
    }
}

impl Shrimp {
    /// Where it holds the sand that it carries (m).
    pub fn claws(&self) -> V3 {
        let l = self.length_m;
        std::array::from_fn(|k| {
            self.pos[k] + l * (HOLDS * self.heading[k] + HOLDS_HIGH * self.normal[k])
        })
    }

    /// The tail of the goby that it keeps an antenna on.
    pub fn touches(&self) -> Option<V3> {
        self.den.and_then(|d| d.touches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TankConfig;
    use crate::fish::FishSpecies;
    use crate::flow::FlowSolveOptions;
    use crate::light::LightSolveOptions;
    use crate::shrimp::ShrimpSpecies;
    use crate::world::ReefWorld;

    fn tank(gobies: usize, shrimps: usize) -> ReefWorld {
        let mut cfg = TankConfig::default();
        cfg.cleanup_crew.fishes[FishSpecies::WatchmanGoby as usize] = gobies;
        cfg.cleanup_crew.shrimps[ShrimpSpecies::Bellulus as usize] = shrimps;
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
        w.sim_time_s = 9.0 * 3600.0;
        w
    }

    fn hours(w: &mut ReefWorld, n: usize) {
        for _ in 0..n {
            w.step_seconds(3600.0);
        }
    }

    /// Watch for some seconds; returns how many frames each shrimp was beyond the edge of the rock.
    fn watch(w: &mut ReefWorld, seconds: usize) -> Vec<usize> {
        const DT: f32 = 1.0 / 60.0;
        let burrow = w.fishes.burrows().next().expect("a place").clone();
        let mut out = vec![0; w.shrimps.shrimps.len()];
        let mut touched = 0;
        w.advance_snails_visual(DT);
        for _ in 0..60 * seconds {
            let was: Vec<_> = w.shrimps.shrimps.iter().map(|s| s.pos).collect();
            w.advance_snails_visual(DT);
            for (k, s) in w.shrimps.shrimps.iter().enumerate() {
                let pace = dist(s.pos, was[k]) / DT / s.length_m;
                assert!(pace < 7.0, "{pace} lengths per second, {:?}", s.den);
                let over = s.pos[1] - w.sand.height_at(s.pos[0], s.pos[2]);
                assert!(over.abs() < 0.004, "{over} m over the ground");
                let back = std::array::from_fn(|k| s.pos[k] + 0.12 * s.length_m * s.normal[k]);
                let rock = w.baked.field.eval_rock_sdf(back);
                assert!(rock > 0.0, "{rock} m from the rock at {back:?} {:?}", s.den);
                out[k] += (burrow.along(s.pos)[0] > burrow.door_m + 0.02) as usize;
                for f in &w.fishes.fishes {
                    let near = |a: f32, b: f32| {
                        let of_shrimp: V3 =
                            std::array::from_fn(|k| s.pos[k] + a * s.length_m * s.heading[k]);
                        let of_goby: V3 =
                            std::array::from_fn(|k| f.pos[k] + b * f.length_m * f.nose[k]);
                        dist(of_shrimp, of_goby)
                    };
                    let bodies = [-0.4, 0.0, 0.4, 0.7].map(|a| {
                        let along = [-0.4, -0.2, 0.0, 0.2, 0.4];
                        along.map(|b| near(a, b)).into_iter().fold(1.0, f32::min)
                    });
                    let closest = bodies.into_iter().fold(1.0, f32::min);
                    touched += (closest < 0.10 * f.length_m) as usize;
                }
            }
        }
        // For a moment, when a goby comes by from behind or flees
        let frames = 60 * seconds;
        assert!(
            30 * touched <= frames + 200,
            "in the goby in {touched} of {frames} frames"
        );
        out
    }

    fn loads(w: &ReefWorld) -> u32 {
        let of = |s: &Shrimp| s.den.map_or(0, |d| d.loads());
        w.shrimps.shrimps.iter().map(of).sum()
    }

    /// On its own it digs a burrow in two days, where a goby needs several, and a goby that comes moves in.
    #[test]
    fn it_digs_fast_and_shares_with_a_goby() {
        let mut w = tank(0, 1);
        w.step_seconds(60.0);
        let out = watch(&mut w, 90);
        assert!(loads(&w) >= 2 && out[0] > 60, "{} loads {out:?}", loads(&w));
        hours(&mut w, 40);
        let b = w.fishes.burrows().next().expect("a place").clone();
        let left = w.sand.left_to_dig(b.goals()) / b.size_m3;
        assert!(left < 0.05, "{left} of {} L left", 1e3 * b.size_m3);
        w.set_fishes(FishSpecies::WatchmanGoby, 1);
        hours(&mut w, 1);
        assert_eq!(w.fishes.burrows().count(), 1);
        let shared = w.fishes.burrow(FishSpecies::WatchmanGoby);
        assert_eq!(shared.expect("moved in").chamber, b.chamber);
    }

    /// It comes out while a goby is on guard, runs in when that takes fright, and stays in at night.
    #[test]
    fn it_trusts_the_goby() {
        let mut w = tank(1, 2);
        hours(&mut w, 24);
        watch(&mut w, 20);
        let before = loads(&w);
        let out = watch(&mut w, 200);
        assert!(
            loads(&w) > before + 2,
            "{} loads, {out:?} {:?}",
            loads(&w),
            w.shrimps.shrimps[0].den
        );
        w.fishes.startle(0);
        watch(&mut w, 3);
        let out = watch(&mut w, 1);
        assert_eq!(out, [0, 0], "out without the goby");
        w.sim_time_s += 14.0 * 3600.0;
        watch(&mut w, 5);
        assert_eq!(watch(&mut w, 60), [0, 0], "out at night");
        // The digging of the pair is saved with the rest
        let bytes = crate::snapshot::checkpoint_to_bytes(&w).unwrap();
        let back = crate::snapshot::checkpoint_from_bytes(&bytes).unwrap();
        assert_eq!(back.shrimps.count(ShrimpSpecies::Bellulus), 2);
        assert_eq!(back.fishes.burrows().count(), 1);
    }

    /// A large fish that comes near makes the goby quiver its tail, and the shrimp goes in without the goby.
    #[test]
    fn it_heeds_the_warning_of_the_goby() {
        let mut w = tank(1, 1);
        w.set_fishes(FishSpecies::YellowTang, 1);
        hours(&mut w, 24);
        watch(&mut w, 5);
        let of = |w: &ReefWorld, s| w.fishes.fishes.iter().position(|f| f.species == s);
        let goby = of(&w, FishSpecies::WatchmanGoby).unwrap();
        let tang = of(&w, FishSpecies::YellowTang).unwrap();
        // Once the goby lies on guard
        let sits = |w: &ReefWorld| w.fishes.fishes[goby].drive().sits;
        let waited = (0..60).take_while(|_| {
            watch(&mut w, 1);
            !sits(&w)
        });
        assert!(waited.count() < 60, "never on guard");
        let warned = w.fishes.fishes[goby].drive().warnings;
        let [x, y, z] = w.fishes.fishes[goby].pos;
        w.fishes.fishes[tang].pos = [x, y + 0.05, z];
        w.advance_snails_visual(1.0 / 60.0);
        w.advance_snails_visual(1.0 / 60.0);
        assert_eq!(w.fishes.fishes[goby].drive().warnings, warned + 1);
        watch(&mut w, 2);
        assert_eq!(watch(&mut w, 1), [0], "out in spite of the warning");
    }

    /// A goby sifts sand for food: all over the tank alone, and nearer home with a shrimp, to which it brings some.
    #[test]
    fn a_goby_shifts_sand_for_food() {
        for (shrimps, days) in [(0, 7), (1, 3)] {
            let mut w = tank(1, shrimps);
            hours(&mut w, 24 * days);
            let burrow = w.fishes.burrows().next().expect("a place").clone();
            assert!(!burrow.needs_work(&w.sand), "not done yet");
            watch(&mut w, 5);
            const MINUTES: usize = 3;
            const FRAMES: usize = 60 * 60 * MINUTES;
            let (mut near, mut far, mut away) = (0, 0.0_f32, 0);
            let mut spat = w.fishes.fishes[0].motion.spits();
            let before = spat;
            for _ in 0..FRAMES {
                w.advance_snails_visual(1.0 / 60.0);
                let f = &w.fishes.fishes[0];
                let at_home = burrow.is_near(f.pos[0], f.pos[2], 0.6 * f.length_m);
                near += at_home as usize;
                far = far.max(burrow.along(f.pos)[0].hypot(burrow.along(f.pos)[1]));
                away += (f.motion.spits() > spat && !at_home) as usize;
                spat = f.motion.spits();
            }
            let brought = w.fishes.fishes[0].motion.brought();
            let share = near as f32 / FRAMES as f32;
            let spat = spat - before;
            println!("{shrimps} shrimps: {spat} mouthfuls, {away} away, up to {far} m; home {share}; brought {brought}");
            assert!(spat as usize >= 2 * MINUTES, "{spat} mouthfuls");
            assert!(away > 0, "none away from home");
            if shrimps > 0 {
                assert!(share > 0.5, "on guard for {share} of the time");
                assert!(brought > 0);
            } else {
                assert!(far > 0.2, "never further than {far} m");
                assert_eq!(brought, 0);
            }
        }
    }

    /// A hungry shrimp gets what its goby catches, and no carbon is lost on the way.
    #[test]
    fn the_goby_feeds_the_shrimp() {
        let mut w = tank(1, 1);
        hours(&mut w, 26);
        let g_c = w.ecology.detritus_params.mol_c_per_g;
        let s = &mut w.shrimps.shrimps[0];
        let held = s.gut.c + s.waste.c;
        let food = crate::matter::Cnp {
            c: 0.1 * held,
            ..Default::default()
        };
        (w.shrimps.shrimps[0].gut, w.shrimps.shrimps[0].waste) = Default::default();
        assert_eq!(w.shrimps.be_brought(food, g_c), 1.0);
        let s = &w.shrimps.shrimps[0];
        assert!((s.gut.c + s.waste.c - food.c).abs() < 1e-3 * food.c);

        let f = &w.fishes;
        let left = f.imported.c + f.eaten.c - f.exported.c - f.returned.c;
        assert!((left - f.total().c).abs() < 1e-6 * f.eaten.c.max(f.imported.c));
    }
}
