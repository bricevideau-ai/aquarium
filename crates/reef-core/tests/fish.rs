//! Fishes that eat, grow, starve, hide and get cleaned, without losing any matter.

use reef_core::coral::StonySpecies;
use reef_core::fish::Waters;
use reef_core::matter::Cnp;
use reef_core::shrimp::{Haunt, Remains, RemainsOf};
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{
    FishSpecies, FlowSolveOptions, LightSolveOptions, ReefWorld, ShrimpSpecies, TankConfig,
};
use reef_kernels::chem::{N_SPECIES, SP_DIC, SP_DOC, SP_O2, SP_PO4, SP_TAN};
use reef_kernels::ecology::ALGAE_TURF;
use reef_procgen::fish_rig::place;
use reef_procgen::visual_rock::{visual_rock_sdf, VisualRockOptions};

/// A tank with only firefish and cleaner shrimps.
fn tank(firefish: usize, cleaners: usize) -> ReefWorld {
    let mut cfg = TankConfig::default();
    cfg.cleanup_crew.trochus_count = 0;
    cfg.cleanup_crew.cerith_count = 0;
    cfg.cleanup_crew.shrimps = [cleaners, 0, 0, 0, 0];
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
            salinity_ppt: w.thermal.current_salinity_ppt,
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
            assert!(
                pace < 14.0,
                "{pace} lengths per second, {:?} {pos:?} to {:?} {:?} {:?}",
                f.species,
                f.pos,
                f.motion,
                f.home
            );
            assert!(
                gap(f.nose, nose) < 0.35,
                "{:?} spun round from {nose:?} to {:?}: {:?}",
                f.species,
                f.nose,
                f.motion
            );
            let room = w.baked.field.eval_rock_sdf(f.pos);
            assert!(
                room > 0.003,
                "the middle of {:?} is {room} m from the rock at {:?}, {:?}, {:?}",
                f.species,
                f.pos,
                f.home,
                f.motion
            );
            let over_sand = |p: [f32; 3]| p[1] - w.baked.field.sand_height(p[0], p[2]);
            // Right over its bed in the sand it may go down
            let bed = over_sand(f.home.hole) < 0.0
                && (f.pos[0] - f.home.hole[0]).hypot(f.pos[2] - f.home.hole[2]) < 0.02;
            let sand = over_sand(f.pos);
            assert!(
                bed || sand > 0.003,
                "{:?} is {sand} m over the sand",
                f.species
            );
            assert!(f.pos[1] < 0.36);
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
    let mut flicks = 0;
    let mut last = ([0.0; 3], [0.0; 3]);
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
        // The head flicks aside after a bite
        let still = gap(a.pos, last.0) < 0.05 * a.length_m / 60.0 * 4.0;
        let turned: f32 = (0..3).map(|k| a.nose[k] * last.1[k]).sum();
        flicks += (still && turned.clamp(-1.0, 1.0).acos() * 60.0 > 5.0) as usize;
        last = (a.pos, a.nose);
    });
    assert!(flicks > 40, "{flicks} steps of tearing");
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
fn wrasses_go_to_bed_before_tangs() {
    let mut w = tank(1, 0);
    w.set_fishes(FishSpecies::YellowTang, 1);
    w.set_fishes(FishSpecies::Wrasse, 1);
    // Dusk
    let photo = w.config.light.photoperiod;
    let mut minutes = (12 * 60..24 * 60).map(|m| m as f32 / 60.0);
    let hour = minutes
        .find(|h| *h > 12.0 && photo.intensity_at_hour(*h) < 0.04)
        .expect("the lamp goes out");
    let mut hours_on = hour - w.hour_of_day();
    if hours_on < 0.0 {
        hours_on += 24.0;
    }
    w.sim_time_s += (hours_on * 3600.0) as f64;
    swim(&mut w, 60, |_| {});
    for f in &w.fishes.fishes {
        let late = f.species == FishSpecies::YellowTang;
        assert_eq!(f.motion.in_hole(), !late, "{:?}", f.species);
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
    // The wrasse would also find these
    w.ecology.pods_density.fill(0.0);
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

/// Set the oxygen of all water to `mg_l`.
fn hold_o2(w: &mut ReefWorld, mg_l: f32) {
    let nb = w.baked.bulk_dims.len();
    w.bulk_chem.conc[SP_O2 * nb..][..nb].fill(mg_l / 32.0);
}

#[test]
fn fishes_suffocate_where_oxygen_runs_out() {
    let mut w = groups(0);
    let mut short = groups(0);
    let dead = |w: &ReefWorld| {
        w.telemetry()
            .fishes
            .map(|f| f.suffocated)
            .iter()
            .sum::<u32>()
    };
    // The least that Brice's overfed tank had in the morning
    hold_o2(&mut w, 2.8);
    let calm = keep(&mut w, 3, 0.05);
    assert_eq!(dead(&w), 0);
    // In no danger yet, but one sees it breathe hard
    assert!(w.fishes.fishes.iter().all(|f| f.breathless == 0.0));
    let hard = |w: &ReefWorld| {
        w.telemetry()
            .fishes
            .map(|f| f.labouring)
            .iter()
            .sum::<usize>()
    };
    assert_eq!(hard(&w), 6);
    hold_o2(&mut short, 4.9);
    keep(&mut short, 1, 0.0);
    assert_eq!(hard(&short), 0);
    assert!(short.fishes.fishes.iter().all(|f| f.effort < 0.05));

    // Below what they need: they gasp, breathe less and do not eat
    hold_o2(&mut w, 1.55);
    let ate = w.fishes.eaten.c;
    hold_o2(&mut short, 1.55);
    keep(&mut w, 1, 0.05);
    assert_eq!(w.fishes.eaten.c, ate);
    assert!(w.telemetry().fishes[FishSpecies::Clownfish as usize].gasping > 0);
    let flux = keep(&mut short, 1, 0.0);
    assert!(-flux[SP_O2] < -calm[SP_O2] / 3.0);
    assert_balanced(&w);

    // No fish outlives a night in nearly dead water
    let left = w.fishes.fishes.len();
    hold_o2(&mut w, 0.3);
    keep(&mut w, 1, 0.0);
    assert!(left >= 4 && w.fishes.fishes.is_empty());
    assert_eq!(dead(&w), 6);
    assert_eq!(
        w.shrimps
            .remains
            .iter()
            .filter(|r| r.of.fish().is_some())
            .count(),
        6
    );
    assert_balanced(&w);
    let back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.telemetry().fishes, w.telemetry().fishes);
}

/// A dead fish of 1 kg in water of `temp_c`, hour by hour: what it gave off after `days` (mol per
/// species), and what is left of it.
fn rot(w: &mut ReefWorld, temp_c: f32, days: f32) -> (Vec<f64>, Cnp) {
    let c = 9.5;
    let fish = Cnp {
        c,
        n: c / 4.4,
        p: c / 42.0,
    };
    w.thermal.temp_c.fill(temp_c);
    hold_o2(w, 6.0);
    let top = |&i: &usize| w.baked.patches.norm_y[i] > 0.9;
    let patch = (0..w.baked.patches.len()).find(top).unwrap();
    w.shrimps.remains = vec![Remains {
        of: RemainsOf::Fish(FishSpecies::YellowTang),
        patch,
        normal: [0.0, 1.0, 0.0],
        heading: [1.0, 0.0, 0.0],
        length_m: 0.3,
        food: fish,
        lime_mol: 0.0,
        age: 0.0,
    }];
    let nb = w.baked.bulk_dims.len();
    let mut flux = vec![0.0; N_SPECIES * nb];
    for _ in 0..(24.0 * days) as usize {
        let mut haunt = Haunt {
            baked: &w.baked,
            chem: &w.bulk_chem,
            temp_c: &w.thermal.temp_c,
            ecology: &mut w.ecology,
            macroalga: &mut w.macroalga,
        };
        w.shrimps.step(&mut haunt, 0.0, 3600.0, &mut flux);
    }
    let sum = |sp: usize| flux[sp * nb..][..nb].iter().map(|v| *v as f64).sum();
    let left = w.shrimps.remains.first().map_or(Cnp::default(), |r| r.food);
    ((0..N_SPECIES).map(sum).collect(), left)
}

/// Sources in `docs/sources/reef-fishes.md`.
#[test]
fn a_dead_fish_rots_as_measured() {
    let mut w = tank(0, 0);
    let (all_n, all_p) = (9.5 / 4.4, 9.5 / 42.0);
    // Carp in ponds at 21 C: three quarters of the nitrogen is in the water after 7 to 9 days
    let (f, _) = rot(&mut w, 21.0, 8.0);
    assert!((0.65..0.85).contains(&(f[SP_TAN] / all_n)), "{}", f[SP_TAN]);
    // Trout at about 9 C lost 80% of it within 15 to 30 days
    let gone = [15.0, 30.0].map(|days| rot(&mut w, 9.0, days).0[SP_TAN] / all_n);
    assert!(gone[0] < 0.8 && gone[1] > 0.8, "{gone:?}");
    // Carp at 18 C hardly use oxygen at first: 1.0 mg per kg and minute over the first 59 hours
    let (f, _) = rot(&mut w, 18.0, 2.5);
    let g_o2 = -f[SP_O2] * 32.0;
    assert!((1.5..6.0).contains(&g_o2), "{g_o2} g per kg of fish");
    // In a reef tank a week leaves little but bones, and those go to the litter in the end
    let litter = w.macroalga.litter.p;
    let (f, left) = rot(&mut w, 25.5, 8.0);
    assert!(left.n < 0.05 * all_n && left.p > 0.45 * all_p);
    assert!((f[SP_DIC] + f[SP_DOC] + left.c - 9.5).abs() < 1e-3);
    let (f, _) = rot(&mut w, 25.5, 20.0);
    assert!(w.shrimps.remains.is_empty());
    assert!((f[SP_TAN] - all_n).abs() < 1e-3);
    let bones = w.macroalga.litter.p - litter;
    assert!((bones + f[SP_PO4] - all_p).abs() < 1e-3 * all_p);
}

/// Day after day with `pods` (relative density) and the waste they live in on rock and sand.
fn keep_with_pods(w: &mut ReefWorld, days: usize, pods: f32) {
    for _ in 0..days {
        w.ecology.pods_density.fill(pods);
        w.ecology.detritus_g_m2.fill(0.3);
        keep(w, 1, 0.0);
    }
}

#[test]
fn a_mandarin_lives_on_copepods_and_nothing_else() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::Mandarin, 1);
    w.set_daily_nori_grams(0.0);
    // Drifting food and nori are no use to it
    w.ecology.pods_density.fill(0.0);
    w.ecology.life.nori_g = 1.0;
    keep(&mut w, 1, 0.2);
    assert_eq!(w.fishes.telemetry(FishSpecies::Mandarin).eaten_g, 0.0);

    w.ecology.pods_density.fill(0.5);
    w.ecology.detritus_g_m2.fill(0.3);
    let waste = |w: &ReefWorld| -> f32 {
        let area = &w.baked.patches.area_m2;
        w.ecology
            .detritus_g_m2
            .iter()
            .zip(area)
            .map(|(d, a)| d * a)
            .sum()
    };
    let before = waste(&w);
    keep(&mut w, 1, 0.0);
    let eaten = w.fishes.telemetry(FishSpecies::Mandarin).eaten_g;
    assert!((0.01..0.07).contains(&eaten), "{eaten} g on the first day");
    let fewest = w.ecology.pods_density.iter().copied().fold(1.0, f32::min);
    assert!((0.0..0.5).contains(&fewest), "{fewest} are left");
    assert!(waste(&w) < before);
    assert_balanced(&w);

    keep_with_pods(&mut w, 40, 0.5);
    let t = w.fishes.telemetry(FishSpecies::Mandarin);
    assert!(t.alive == 1 && t.condition > 0.95, "{t:?}");
    // Eaten up and not coming back
    w.ecology.pods_density.fill(0.0);
    keep(&mut w, 60, 0.2);
    let t = w.fishes.telemetry(FishSpecies::Mandarin);
    assert_eq!(t.starved, 1, "{t:?}");
    assert_balanced(&w);
}

#[test]
fn a_blenny_scrapes_films_and_leaves_the_nori() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::Blenny, 1);
    let n = w.baked.patches.len();
    for _ in 0..30 {
        w.ecology.algae_cover[ALGAE_TURF * n..][..n].fill(0.2);
        w.ecology.life.nori_g = 0.5;
        keep(&mut w, 1, 0.1);
        assert_eq!(w.ecology.life.nori_g, 0.5);
    }
    let t = w.fishes.telemetry(FishSpecies::Blenny);
    assert!(t.condition > 0.95 && t.eaten_g > 1.0, "{t:?}");
    w.ecology.algae_cover.fill(0.0);
    w.ecology.hair_g_m2.fill(0.0);
    keep(&mut w, 90, 0.1);
    assert_eq!(w.fishes.telemetry(FishSpecies::Blenny).starved, 1);
    assert_balanced(&w);
}

#[test]
fn added_fishes_live_on_what_they_are_said_to_need() {
    let mut w = tank(0, 0);
    let kinds = [
        (FishSpecies::BlueTang, 1, 0.25),
        (FishSpecies::Foxface, 1, 0.22),
        (FishSpecies::FlameAngel, 1, 0.09),
        (FishSpecies::RoyalGramma, 1, 0.03),
        (FishSpecies::Chromis, 7, 0.025),
        (FishSpecies::YellowWrasse, 2, 0.04),
        (FishSpecies::WatchmanGoby, 2, 0.03),
        (FishSpecies::PinkGoby, 2, 0.05),
    ];
    for (s, n, _) in kinds {
        w.set_fishes(s, n + 1);
        assert_eq!(w.fishes.count(s), n, "{s:?}");
    }
    for _ in 0..30 {
        w.ecology.life.nori_g = 2.0;
        keep(&mut w, 1, 0.3);
    }
    for (s, n, about) in kinds {
        let t = w.fishes.telemetry(s);
        assert!(t.alive == n && t.condition > 0.9, "{s:?} {t:?}");
        let each = t.eaten_g / 30.0 / n as f64;
        println!("{s:?} eats {each:.3} g a day");
        assert!(
            (0.6 * about..1.5 * about).contains(&each),
            "{s:?} eats {each:.3} g a day"
        );
    }
    assert_balanced(&w);
}

#[test]
fn blenny_goby_and_mandarin_rest_on_the_ground() {
    let mut w = tank(0, 0);
    let kinds = [
        FishSpecies::Blenny,
        FishSpecies::WatchmanGoby,
        FishSpecies::Mandarin,
    ];
    for s in kinds {
        w.set_fishes(s, 1);
    }
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 40, |_| {});
    let mut sat = [0; 3];
    let mut on = [[0; 2]; 3];
    let mut went = [0.0_f32; 3];
    let from: Vec<_> = w.fishes.fishes.iter().map(|f| f.pos).collect();
    let seconds = 240;
    swim(&mut w, seconds, |w| {
        for (k, f) in w.fishes.fishes.iter().enumerate() {
            let field = &w.baked.field;
            let rock = field.eval_rock_sdf(f.pos);
            let sand = f.pos[1] - field.sand_height(f.pos[0], f.pos[2]);
            if rock.min(sand) < 0.16 * f.length_m {
                sat[k] += 1;
                on[k][(sand < rock) as usize] += 1;
            }
            went[k] = went[k].max(gap(f.pos, from[k]));
        }
    });
    for (k, s) in kinds.into_iter().enumerate() {
        assert!(
            sat[k] > seconds / 2,
            "{s:?} rests {} of {seconds} s",
            sat[k]
        );
        assert!(went[k] > 0.05, "{s:?} stays where it is");
        let [rock, sand] = on[k];
        let right = if s == FishSpecies::WatchmanGoby {
            sand > rock
        } else {
            rock > sand
        };
        assert!(right, "{s:?} rests on rock {rock} s, on sand {sand} s");
    }
}

#[test]
fn a_yellow_wrasse_sleeps_under_the_sand() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::YellowWrasse, 2);
    w.set_fishes(FishSpecies::WatchmanGoby, 1);
    let depth = |w: &ReefWorld, k: usize| {
        let p = w.fishes.fishes[k].pos;
        w.baked.field.sand_height(p[0], p[2]) - p[1]
    };
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 60, |_| {});
    for k in 0..3 {
        assert!(depth(&w, k) < 0.0, "in the sand by day");
    }
    // A fright sends the goby into the sand
    w.fishes.startle(2);
    swim(&mut w, 5, |_| {});
    assert!(depth(&w, 2) > 0.008, "{} m deep", depth(&w, 2));

    w.sim_time_s = 16.0 * 3600.0;
    swim(&mut w, 90, |_| {});
    for (k, f) in w.fishes.fishes.iter().enumerate() {
        assert!(
            f.motion.in_hole(),
            "{:?} is awake at {:?}",
            f.species,
            f.pos
        );
        assert!(depth(&w, k) > 0.008, "{} m deep", depth(&w, k));
    }
    // It breathes there, and comes out again in the morning
    keep(&mut w, 2, 0.1);
    assert_eq!(w.fishes.fishes.len(), 3);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 60, |_| {});
    for k in 0..3 {
        assert!(depth(&w, k) < 0.0, "still in the sand");
    }
}

#[test]
fn a_royal_gramma_turns_its_belly_to_the_rock() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::RoyalGramma, 1);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 20, |_| {});
    let (mut near, mut belly, mut rolled) = (0, 0, 0);
    swim(&mut w, 300, |w| {
        let f = &w.fishes.fishes[0];
        let field = &w.baked.field;
        let rock = field.eval_rock_sdf(f.pos);
        let sand = f.pos[1] - field.sand_height(f.pos[0], f.pos[2]);
        let lean = f.drive().lean;
        rolled += (lean.abs() > 1.0) as usize;
        if rock < 0.5 * f.length_m && rock < sand {
            near += 1;
            // A point under its belly is nearer to the rock than one over its back
            let d = f.drive();
            let at = |y: f32| field.eval_rock_sdf(reef_procgen::fish_rig::place(&d, [0.0, y, 0.0]));
            belly += (at(-0.2) < at(0.2)) as usize;
        }
    });
    assert!(near > 60, "near the rock for {near} s only");
    assert!(4 * belly > 3 * near, "belly to it for {belly} of {near} s");
    assert!(rolled > 15, "never on its side: {rolled} s");
}

#[test]
fn chromis_keep_together() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::Chromis, 7);
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 30, |_| {});
    let mut apart = Vec::new();
    swim(&mut w, 60, |w| {
        let f = &w.fishes.fishes;
        let mid: [f32; 3] =
            std::array::from_fn(|k| f.iter().map(|f| f.pos[k]).sum::<f32>() / f.len() as f32);
        apart.extend(f.iter().map(|f| gap(f.pos, mid)));
    });
    apart.sort_by(f32::total_cmp);
    let usual = apart[apart.len() / 2];
    assert!((0.04..0.25).contains(&usual), "{usual} m from their middle");
}

#[test]
fn chromis_dive_as_one_and_the_largest_chases_the_others() {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::Chromis, 7);
    w.sim_time_s = 5.0 * 3600.0;
    let mut chases = 0;
    let mut last = None;
    swim(&mut w, 180, |w| {
        let fishes = &w.fishes.fishes;
        for f in fishes.iter().filter(|f| f.motion.chases().is_some()) {
            assert!(w.fishes.leads(f), "a small one chases");
            chases += (last != f.motion.chases()) as usize;
        }
        last = fishes.iter().find_map(|f| f.motion.chases());
    });
    assert!((2..20).contains(&chases), "{chases} chases in 3 minutes");

    w.fishes.startle(3);
    swim(&mut w, 2, |_| {});
    let hidden = w.fishes.fishes.iter().filter(|f| f.motion.in_hole());
    assert!(hidden.count() >= 6, "they do not follow the one in fright");
}

/// Condition and length (relative to the largest) of the most bullied chromis after some weeks.
fn last_of(chromis: usize, tangs: usize, days: usize, drifting: f32) -> (f32, f32) {
    let mut w = tank(0, 0);
    w.set_fishes(FishSpecies::Chromis, chromis);
    w.set_fishes(FishSpecies::YellowTang, tangs);
    for _ in 0..days {
        w.ecology.life.nori_g = 2.0;
        keep(&mut w, 1, drifting);
    }
    assert_balanced(&w);
    let of = w.fishes.fishes.iter();
    let of: Vec<_> = of.filter(|f| f.species == FishSpecies::Chromis).collect();
    assert_eq!(of.len(), chromis, "some have died");
    let last = of
        .iter()
        .max_by(|a, b| a.standing.bullied.total_cmp(&b.standing.bullied));
    let last = last.expect("a chromis");
    let largest = of.iter().map(|f| f.length_m).fold(0.0, f32::max);
    (last.condition(), last.length_m / largest)
}

#[test]
fn bullied_chromis_stay_thin_less_so_in_a_large_shoal() {
    const PLENTY: f32 = 0.3;
    let (pair, short) = last_of(2, 0, 60, PLENTY);
    let (shoal, shorter) = last_of(7, 0, 60, PLENTY);
    let (busy, _) = last_of(7, 2, 60, PLENTY);
    println!("pair {pair:.2} {short:.2}, shoal {shoal:.2} {shorter:.2}, with tangs {busy:.2}");
    // Thin, but far from starving
    assert!((0.7..0.95).contains(&pair), "{pair}");
    assert!(shoal > pair + 0.1 && busy > shoal + 0.01, "{shoal} {busy}");
    assert!(shorter > short, "{shorter} {short}");
}

/// Share of the time in which each fish, out of its shelter, has an end of its body or fins in the drawn rock or in
/// the sand, and how deep (m) at worst.
fn clips(species: &[FishSpecies]) -> Vec<(FishSpecies, f32, f32)> {
    const TOUCHES_M: f32 = 0.0015;
    let mut w = tank(0, 0);
    for &s in species {
        w.set_fishes(s, 1);
    }
    w.sim_time_s = 5.0 * 3600.0;
    swim(&mut w, 10, |_| {});
    let look = VisualRockOptions::default();
    let mut seen = vec![(0, 0, 0.0_f32); w.fishes.fishes.len()];
    swim(&mut w, 150, |w| {
        let field = &w.baked.field;
        for (f, (steps, inside, worst)) in w.fishes.fishes.iter().zip(&mut seen) {
            if f.motion.in_hole() {
                continue;
            }
            let d = f.drive();
            let deep = d.shape.ends().iter().map(|e| {
                let p = place(&d, e.with(d.fins));
                (field.sand_height(p[0], p[2]) - p[1]).max(-visual_rock_sdf(field, p, &look))
            });
            let deep = deep.fold(f32::MIN, f32::max);
            *steps += 1;
            *inside += (deep > TOUCHES_M) as usize;
            *worst = worst.max(deep);
        }
    });
    let all = w.fishes.fishes.iter().zip(seen);
    all.map(|(f, (n, k, worst))| (f.species, k as f32 / n.max(1) as f32, worst))
        .collect()
}

#[test]
fn fishes_keep_snout_tail_and_fins_out_of_the_rock() {
    use FishSpecies::*;
    let tanks: [&[FishSpecies]; 3] = [
        &[YellowTang, Clownfish, Anthias, Cardinalfish, Wrasse],
        &[PurpleTang, FlameAngel, RoyalGramma, Chromis, YellowWrasse],
        &[BlueTang, Foxface, Blenny, WatchmanGoby, Mandarin, PinkGoby],
    ];
    std::thread::scope(|s| {
        let all = tanks.map(|t| s.spawn(move || clips(t)));
        for (species, share, worst) in all.into_iter().flat_map(|t| t.join().expect("a tank")) {
            println!("{species:?}: {share:.3} of the time, {:.1} mm", 1e3 * worst);
            assert!(
                share < 0.05,
                "{species:?} is in the rock {share} of the time"
            );
        }
    });
}
