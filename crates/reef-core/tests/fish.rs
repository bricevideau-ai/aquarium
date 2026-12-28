//! Fishes that eat, grow, starve, hide and get cleaned, without losing any matter.

use reef_core::coral::StonySpecies;
use reef_core::fish::Waters;
use reef_core::matter::Cnp;
use reef_core::shrimp::RemainsOf;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{
    FishSpecies, FlowSolveOptions, LightSolveOptions, ReefWorld, ShrimpSpecies, TankConfig,
};
use reef_kernels::chem::{N_SPECIES, SP_DIC, SP_O2, SP_TAN};
use reef_kernels::ecology::ALGAE_TURF;

/// A tank with only firefish and cleaner shrimps.
fn tank(firefish: usize, cleaners: usize) -> ReefWorld {
    let mut cfg = TankConfig::default();
    cfg.cleanup_crew.trochus_count = 0;
    cfg.cleanup_crew.cerith_count = 0;
    cfg.cleanup_crew.shrimps = [cleaners, 0, 0];
    cfg.cleanup_crew.fishes[FishSpecies::Firefish as usize] = firefish;
    ReefWorld::build(
        cfg,
        FlowSolveOptions {
            coarse_steps: 300,
            warmup_steps: 80,
            average_steps: 30,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 8,
            bounce_samples: 8,
            volume_samples: 4,
            ..Default::default()
        },
    )
}

fn tangs(yellow: usize, purple: usize, nori_g: f32) -> ReefWorld {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::YellowTang, yellow);
    w.set_fishes(FishSpecies::PurpleTang, purple);
    w.set_daily_nori_grams(nori_g);
    w
}

/// Three clownfish and three anthias, with a few torch corals or none.
fn groups(torches: usize) -> ReefWorld {
    let mut w = tank(0, 0);
    w.set_stony_coral(StonySpecies::Torch, torches);
    w.set_fishes(FishSpecies::Clownfish, 3);
    w.set_fishes(FishSpecies::Anthias, 3);
    assert_eq!(w.fishes.fishes.len(), 6);
    w
}

/// Step only the fishes, hour by hour, with `drifting` g of food in the water; returns what they
/// gave to the water (mol per species).
fn keep(w: &mut ReefWorld, days: usize, drifting: f32) -> Vec<f64> {
    let nb = w.baked.bulk_dims.len();
    let mut flux = vec![0.0; N_SPECIES * nb];
    for _ in 0..24 * days {
        w.ecology.suspended_detritus_g = drifting;
        let photo = &w.config.light.photoperiod;
        let light = photo.mean_intensity(w.hour_of_day(), 1.0);
        let mut waters = Waters {
            flow: &w.flow,
            baked: &w.baked,
            chem: &w.bulk_chem,
            temp_c: &w.thermal.temp_c,
            light: &w.light,
            ecology: &mut w.ecology,
            macroalga: &mut w.macroalga,
            shrimps: &mut w.shrimps,
        };
        w.fishes.step(&mut waters, light, 3600.0, &mut flux);
        w.sim_time_s += 3600.0;
    }
    (0..N_SPECIES)
        .map(|sp| flux[sp * nb..][..nb].iter().map(|v| *v as f64).sum())
        .collect()
}

/// What came in and was eaten is still there, was taken out, or went back to the tank.
fn assert_balanced(w: &ReefWorld) {
    let s = &w.fishes;
    for f in [|m: &Cnp| m.c, |m: &Cnp| m.n, |m: &Cnp| m.p] {
        let left = f(&s.imported) + f(&s.eaten) - f(&s.exported) - f(&s.returned);
        let err = (left - f(&s.total())).abs() / (f(&s.imported) + f(&s.eaten));
        assert!(err < 1e-6, "left {left}, there {}", f(&s.total()));
    }
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn a_fed_fish_grows_and_breathes() {
    let mut w = tank(1, 0);
    let was = w.fishes.fishes[0].length_m;
    let mass = w.fishes.fishes[0].fresh_g();
    assert!((0.8..1.3).contains(&mass), "{mass} g");
    let flux = keep(&mut w, 100, 0.05);
    let f = &w.fishes.fishes[0];
    assert!((1.05 * was..1.30 * was).contains(&f.length_m));
    assert!((0.95..1.25).contains(&f.condition()), "{}", f.condition());
    // A reef fish of this size breathes out half a millimole of carbon a day or somewhat more
    let c_day = flux[SP_DIC] / 100.0;
    assert!((3e-4..1.2e-3).contains(&c_day), "{c_day} mol C a day");
    assert!((flux[SP_O2] + flux[SP_DIC]).abs() < 1e-3 * flux[SP_DIC]);
    assert!(flux[SP_TAN] > 0.0);
    // Nobody there to clean it
    assert_eq!(w.telemetry().fishes[0].cleanings, 0);
    assert!(f.itch > 0.95);
    assert_balanced(&w);
}

#[test]
fn a_fish_without_food_starves_within_weeks_and_lies_there() {
    let mut w = tank(1, 0);
    keep(&mut w, 8, 0.0);
    assert_eq!(w.fishes.fishes.len(), 1, "dead within 8 days");
    keep(&mut w, 60, 0.0);
    assert!(w.fishes.fishes.is_empty());
    assert_eq!(w.telemetry().fishes[0].starved, 1);
    assert_eq!(w.shrimps.remains.len(), 1);
    assert_eq!(
        w.shrimps.remains[0].of,
        RemainsOf::Fish(FishSpecies::Firefish)
    );
    assert!(w.shrimps.remains[0].food.c > 1e-3);
    assert_balanced(&w);
}

#[test]
fn cleaners_keep_a_pair_clean() {
    let mut w = tank(5, 1);
    assert_eq!(w.fishes.count(FishSpecies::Firefish), 2, "a pair at most");
    let holes: Vec<_> = w.fishes.fishes.iter().map(|f| f.home.hole).collect();
    assert!((0.025..0.14).contains(&gap(holes[0], holes[1])));
    let fed = w.shrimps.eaten;
    keep(&mut w, 20, 0.05);
    assert!(w.telemetry().fishes[0].cleanings > 10);
    assert!(w.shrimps.eaten.c > fed.c);
    assert!(w.fishes.fishes.iter().all(|f| f.itch < 0.9));
    assert_balanced(&w);
    w.set_fishes(FishSpecies::Firefish, 0);
    assert_balanced(&w);
}

#[test]
fn a_saved_tank_with_fishes_goes_on_the_same() {
    let mut w = tank(2, 2);
    w.step_days(2.0);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    w.step_days(1.0);
    back.step_days(1.0);
    assert_eq!(
        format!("{:?}", back.fishes.fishes),
        format!("{:?}", w.fishes.fishes)
    );
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);
    assert_balanced(&w);
}

/// Swim on for `s` seconds; checks every step.
fn swim(w: &mut ReefWorld, s: usize, mut each: impl FnMut(&ReefWorld)) {
    const DT: f32 = 1.0 / 60.0;
    for _ in 0..60 * s {
        let before: Vec<_> = w.fishes.fishes.iter().map(|f| (f.pos, f.nose)).collect();
        w.advance_snails_visual(DT);
        for (f, (pos, nose)) in w.fishes.fishes.iter().zip(before) {
            let pace = gap(f.pos, pos) / DT / f.length_m;
            assert!(pace < 14.0, "{pace} lengths per second");
            assert!(gap(f.nose, nose) < 0.35, "spun round");
            let room = w.baked.field.eval_rock_sdf(f.pos);
            assert!(room > 0.003, "its middle is {room} m from the rock");
            let sand = f.pos[1] - w.baked.field.sand_height(f.pos[0], f.pos[2]);
            assert!(sand > 0.003 && f.pos[1] < 0.36);
        }
        each(w);
    }
}

#[test]
fn it_hovers_by_day_flees_and_sleeps_in_its_hole() {
    let mut w = tank(2, 0);
    // Noon
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 60, |_| {});
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut hidden = 0;
    let mut speed = Vec::new();
    let mut last = w.fishes.fishes[0].pos;
    swim(&mut w, 240, |w| {
        let f = &w.fishes.fishes[0];
        hidden += f.motion.in_hole() as usize;
        speed.push(gap(f.pos, last) * 60.0 / f.length_m);
        last = f.pos;
        for k in 0..3 {
            lo[k] = lo[k].min(f.pos[k]);
            hi[k] = hi[k].max(f.pos[k]);
        }
    });
    assert_eq!(hidden, 0, "hid without a reason");
    assert!(gap(lo, hi) > 0.04, "hung about in one spot");
    speed.sort_by(f32::total_cmp);
    let (mid, top) = (speed[speed.len() / 2], speed[speed.len() - 1]);
    assert!(mid < 0.4, "restless: {mid} lengths per second");
    assert!(top > 1.5, "never snapped at anything: {top}");

    // A fright: gone within two seconds, back within a minute or so
    w.fishes.startle(0);
    swim(&mut w, 3, |_| {});
    let f = &w.fishes.fishes[0];
    assert!(f.motion.in_hole(), "at {:?}, hole {:?}", f.pos, f.home);
    swim(&mut w, 60, |_| {});
    assert!(!w.fishes.fishes[0].motion.in_hole());

    // Midnight
    w.sim_time_s = 16.0 * 3600.0;
    swim(&mut w, 60, |_| {});
    for f in &w.fishes.fishes {
        assert!(f.motion.in_hole(), "awake at {:?}, {:?}", f.pos, f.home);
        assert!(gap(f.pos, f.home.hole) < 0.005);
        let ahead: f32 = (0..3).map(|k| f.nose[k] * f.home.out[k]).sum();
        assert!(ahead > 0.9, "looks into the rock");
    }
}

#[test]
fn a_cleaner_swims_to_a_fish_that_asks_and_back() {
    let mut w = tank(1, 2);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 5, |_| {});
    let mut served = 0;
    for _ in 0..4 {
        w.fishes.seek_cleaner(0);
        let (mut on, mut far) = (0, 0.0_f32);
        swim(&mut w, 90, |w| {
            let f = &w.fishes.fishes[0];
            for s in &w.shrimps.shrimps {
                assert_eq!(s.species, ShrimpSpecies::Amboinensis);
                if s.client.is_some_and(|c| c.on) {
                    on += 1;
                    far = far.max(gap(s.pos, f.pos));
                }
            }
        });
        assert!(far < 0.02, "cleans from {far} m off");
        served += (on > 60 * 8) as usize;
        for s in &w.shrimps.shrimps {
            assert!(s.client.is_none(), "still on it");
        }
    }
    assert!(served >= 3, "cleaned {served} times of 4");
}

#[test]
fn a_pair_does_not_crowd_one_cleaner() {
    let mut w = tank(2, 1);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 5, |_| {});
    let mut asked = 0;
    for _ in 0..2 {
        w.fishes.seek_cleaner(0);
        w.fishes.seek_cleaner(1);
        swim(&mut w, 60, |w| {
            let f = &w.fishes.fishes;
            asked += f.iter().any(|f| f.asks().is_some()) as usize;
            assert!(f[0].asks().is_none() || f[1].asks().is_none());
            assert!(gap(f[0].pos, f[1].pos) > 0.008, "one inside the other");
        });
    }
    assert!(asked > 0, "neither went");
}

#[test]
fn tangs_graze_the_glass_and_starve_without_more() {
    let mut w = tangs(1, 0, 0.0);
    let mass = w.fishes.fishes[0].fresh_g();
    assert!((14.0..24.0).contains(&mass), "{mass} g");
    let n = w.baked.patches.len();
    let turf = |w: &ReefWorld| -> f32 {
        let area = &w.baked.patches.area_m2;
        let cover = &w.ecology.algae_cover[ALGAE_TURF * n..][..n];
        cover.iter().zip(area).map(|(c, a)| c * a).sum()
    };
    w.ecology.algae_cover[ALGAE_TURF * n..][..n].fill(0.3);
    let before = turf(&w);
    keep(&mut w, 3, 0.0);
    let after = turf(&w);
    assert!(after < 0.8 * before, "{before} to {after} m2");
    // Some of it grows where no mouth reaches
    assert!(after > 0.03 * before);
    assert!(w.telemetry().fishes[FishSpecies::YellowTang as usize].eaten_g > 0.3);
    assert_balanced(&w);
    keep(&mut w, 90, 0.0);
    assert!(w.fishes.fishes.is_empty(), "lives on nothing");
    let dead = w.shrimps.remains[0].of.fish();
    assert_eq!(dead, Some(FishSpecies::YellowTang));
    assert_balanced(&w);
}

#[test]
fn nori_keeps_a_tang() {
    let mut w = tangs(1, 0, 0.0);
    let was = w.fishes.fishes[0].length_m;
    for _ in 0..40 {
        w.ecology.life.nori_g = 0.5;
        keep(&mut w, 1, 0.0);
    }
    let f = &w.fishes.fishes[0];
    assert!((0.95..1.25).contains(&f.condition()), "{}", f.condition());
    assert!(f.length_m > was);
    assert_balanced(&w);
}

#[test]
fn tangs_roam_the_reef_and_pick_at_it() {
    let mut w = tangs(1, 1, 0.0);
    assert_eq!(w.fishes.fishes.len(), 2);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 5, |_| {});
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut bites, mut near, mut tight) = (0, 0, 0);
    let mut open = false;
    let mut steps = 0;
    swim(&mut w, 240, |w| {
        steps += 1;
        let [a, b] = &w.fishes.fishes[..] else {
            panic!("one is gone")
        };
        near += (gap(a.pos, b.pos) < 0.03) as usize;
        for k in 0..3 {
            lo[k] = lo[k].min(a.pos[k]);
            hi[k] = hi[k].max(a.pos[k]);
        }
        let snout: [f32; 3] = std::array::from_fn(|k| a.pos[k] + 0.4 * a.length_m * a.nose[k]);
        let gape = a.drive().gape > 0.5;
        bites += (gape && !open) as usize;
        open = gape;
        tight += (w.baked.field.eval_rock_sdf(snout) < -0.004) as usize;
    });
    assert!(hi[0] - lo[0] > 0.25, "stays between {lo:?} and {hi:?}");
    assert!((20..400).contains(&bites), "{bites} bites in four minutes");
    assert!(near < steps / 50, "{near} of {steps} steps in each other");
    assert!(
        tight < steps / 50,
        "{tight} of {steps} steps with the snout in the rock"
    );

    // At night both lie in their crevices
    w.sim_time_s = 16.0 * 3600.0;
    swim(&mut w, 90, |_| {});
    for f in &w.fishes.fishes {
        assert!(f.motion.in_hole(), "awake at {:?}, {:?}", f.pos, f.home);
    }
}

#[test]
fn clownfish_live_in_a_torch_and_anthias_in_the_open() {
    let mut w = groups(3);
    let crowns: Vec<_> = w
        .corals
        .colonies
        .iter()
        .flat_map(reef_core::coral_tubes::crowns)
        .collect();
    let to_torch = |p: [f32; 3]| {
        let d = crowns.iter().map(|(at, r, _)| gap(*at, p) - r);
        d.fold(f32::MAX, f32::min)
    };
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 5, |_| {});
    let (mut steps, mut far, mut tight) = (0, [0.0_f32; 6], 0);
    swim(&mut w, 120, |w| {
        steps += 1;
        for (i, f) in w.fishes.fishes.iter().enumerate() {
            far[i] += to_torch(f.pos).max(0.0);
            tight += (w.baked.field.eval_rock_sdf(f.pos) < 0.004) as usize;
            assert!(f.nose[1].abs() < 0.6, "stands on its head: {:?}", f.nose);
        }
    });
    let far = far.map(|d| d / steps as f32);
    assert!(far[..3].iter().all(|d| *d < 0.10), "{far:?} m from a torch");
    assert!(
        far[3..].iter().sum::<f32>() > far[..3].iter().sum::<f32>(),
        "{far:?} m from a torch"
    );
    assert_eq!(tight, 0, "steps in the rock");

    // At night the clownfish lie among the tentacles, side by side
    w.sim_time_s = 16.0 * 3600.0;
    swim(&mut w, 90, |_| {});
    for f in &w.fishes.fishes {
        assert!(f.motion.in_hole(), "awake at {:?}, {:?}", f.pos, f.home);
        if f.species == FishSpecies::Clownfish {
            assert!(to_torch(f.pos) < 0.03, "{:?} from a torch", to_torch(f.pos));
        }
    }

    // Without the corals they hide in the rocks
    w.set_stony_coral(StonySpecies::Torch, 0);
    swim(&mut w, 1, |_| {});
    for f in &w.fishes.fishes {
        assert!(w.baked.field.eval_rock_sdf(f.home.hole) < 0.06);
    }
}

#[test]
fn the_largest_leads_its_group() {
    let mut w = groups(0);
    let leaders = |w: &ReefWorld, s| {
        let of_kind = w.fishes.fishes.iter().filter(|f| f.species == s);
        of_kind.filter(|f| w.fishes.leads(f)).count()
    };
    for s in [FishSpecies::Clownfish, FishSpecies::Anthias] {
        assert_eq!(leaders(&w, s), 1);
        let first = w.fishes.fishes.iter().find(|f| f.species == s);
        assert!(w.fishes.leads(first.unwrap()));
        // One alone leads nobody
        w.set_fishes(s, 1);
        assert_eq!(leaders(&w, s), 0);
    }
}

#[test]
fn a_mixed_tank_lives_on_what_it_is_said_to_need() {
    let mut w = groups(0);
    w.set_fishes(FishSpecies::Cardinalfish, 2);
    w.set_fishes(FishSpecies::Wrasse, 1);
    assert_eq!(w.fishes.fishes.len(), 9);
    // Plenty: enough for the last one after all others have eaten
    keep(&mut w, 30, 0.2);
    assert_eq!(w.fishes.fishes.len(), 9);
    for (s, about) in [
        (FishSpecies::Clownfish, 0.037),
        (FishSpecies::Anthias, 0.08),
        (FishSpecies::Cardinalfish, 0.038),
        (FishSpecies::Wrasse, 0.03),
    ] {
        let t = w.fishes.telemetry(s);
        assert!(t.condition > 0.9, "{s:?} {t:?}");
        let each = t.eaten_g / 30.0 / t.alive as f64;
        assert!(
            (0.6 * about..1.5 * about).contains(&each),
            "{s:?} eats {each:.3} g a day"
        );
    }
    assert_balanced(&w);
}

#[test]
fn scarce_food_is_shared_by_all() {
    let mut w = tank(0, 0);
    // In the order of the list, alike in how they find food
    for s in [
        FishSpecies::Clownfish,
        FishSpecies::Cardinalfish,
        FishSpecies::Wrasse,
    ] {
        w.set_fishes(s, 1);
    }
    keep(&mut w, 2, 0.004);
    let each = |s: FishSpecies| {
        let t = w.fishes.telemetry(s);
        t.eaten_g / (t.length_mm as f64).powi(2)
    };
    let first = each(FishSpecies::Clownfish);
    for s in [FishSpecies::Cardinalfish, FishSpecies::Wrasse] {
        let part = each(s) / first;
        assert!(
            (0.9..1.1).contains(&part),
            "{s:?} gets {part:.2} times as much"
        );
    }
}
