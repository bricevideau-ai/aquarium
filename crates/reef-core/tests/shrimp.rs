//! Lysmata shrimps that eat, starve, molt, fight, breed and hunt, without losing any matter.

use reef_core::matter::Cnp;
use reef_core::shrimp::{RemainsOf, ShrimpSpecies};
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::urchin::UrchinSpecies;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, SnailSpecies, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::PatchMaterial;

/// A tank with only the given numbers of cleaner, fire, peppermint and coral banded shrimps.
fn tank(shrimps: [usize; 4]) -> ReefWorld {
    let mut cfg = TankConfig::default();
    cfg.cleanup_crew.trochus_count = 0;
    cfg.cleanup_crew.cerith_count = 0;
    cfg.cleanup_crew.shrimps[..4].copy_from_slice(&shrimps);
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

/// Step only the shrimps, by one hour, with `drifting` g of food in the water and nothing on the
/// ground; returns what they took from and gave to the water (mol per species).
fn live(w: &mut ReefWorld, drifting: f32) -> Vec<f64> {
    let nb = w.baked.bulk_dims.len();
    let mut flux = vec![0.0; N_SPECIES * nb];
    w.ecology.detritus_g_m2.fill(0.0);
    w.ecology.suspended_detritus_g = drifting;
    let light = w
        .config
        .light
        .photoperiod
        .mean_intensity(w.hour_of_day(), 1.0);
    let mut haunt = reef_core::shrimp::Haunt {
        baked: &w.baked,
        chem: &w.bulk_chem,
        temp_c: &w.thermal.temp_c,
        ecology: &mut w.ecology,
        macroalga: &mut w.macroalga,
    };
    w.shrimps.step(&mut haunt, light, 3600.0, &mut flux);
    w.sim_time_s += 3600.0;
    (0..N_SPECIES)
        .map(|sp| flux[sp * nb..][..nb].iter().map(|v| *v as f64).sum())
        .collect()
}

fn keep(w: &mut ReefWorld, days: usize, drifting: f32) {
    for _ in 0..24 * days {
        live(w, drifting);
    }
}

/// What came in and was eaten is still there, was taken out, or went back to the tank.
fn assert_balanced(w: &ReefWorld) {
    let s = &w.shrimps;
    let pick = |f: fn(&Cnp) -> f64| {
        let left = f(&s.imported) + f(&s.eaten) - f(&s.exported) - f(&s.returned);
        let there = f(&s.total());
        let err = (left - there).abs() / (f(&s.imported) + f(&s.eaten));
        assert!(err < 1e-6, "left {left}, there {there}");
    };
    pick(|m| m.c);
    pick(|m| m.n);
    pick(|m| m.p);
}

#[test]
fn fed_shrimps_molt_grow_and_carry_eggs() {
    let mut w = tank([2, 2, 4, 0]);
    let before: Vec<f32> = w.shrimps.shrimps.iter().map(|s| s.length_m).collect();
    keep(&mut w, 60, 0.3);
    assert_balanced(&w);
    assert_eq!(w.shrimps.shrimps.len(), 8);
    for (s, was) in w.shrimps.shrimps.iter().zip(&before) {
        let max = s.species.traits().max_m;
        assert!(s.length_m > 1.02 * was, "{:?} did not grow", s.species);
        assert!(s.length_m < max);
        assert!((0.9..1.3).contains(&s.condition()), "{}", s.condition());
    }
    for t in &w.telemetry().shrimps[..3] {
        // Every two to three weeks: 0.049 to 0.065 molts a day in adult L. amboinensis
        let per_day = t.molts as f32 / t.alive as f32 / 60.0;
        assert!((0.04..0.10).contains(&per_day), "{per_day} molts a day");
        assert!(t.larvae > 0, "no larvae");
        assert_eq!((t.killed, t.starved), (0, 0));
    }
    // Hundreds to two thousand eggs, by size
    for c in w.shrimps.shrimps.iter().filter_map(|s| s.clutch) {
        assert!((100..2500).contains(&c.eggs), "{} eggs", c.eggs);
    }
}

#[test]
fn a_lone_shrimp_carries_no_eggs() {
    let mut w = tank([1, 0, 0, 0]);
    keep(&mut w, 45, 0.3);
    let t = w.telemetry().shrimps[0];
    assert!(t.molts >= 2);
    assert_eq!((t.with_eggs, t.larvae), (0, 0));
}

#[test]
fn shrimps_without_food_die_and_rot() {
    let mut w = tank([1, 0, 1, 0]);
    keep(&mut w, 10, 0.0);
    assert_eq!(w.shrimps.shrimps.len(), 2, "dead within 10 days");
    keep(&mut w, 60, 0.0);
    assert!(w.shrimps.shrimps.is_empty());
    assert_balanced(&w);
    assert!(w.shrimps.remains.is_empty(), "the dead rot");
    let t = w.telemetry().shrimps;
    assert_eq!([t[0].starved, t[2].starved], [1, 1]);
}

#[test]
fn cleaners_end_up_in_pairs_and_peppermints_do_not() {
    let mut w = tank([4, 3, 5, 0]);
    keep(&mut w, 150, 0.4);
    let t = w.telemetry().shrimps;
    assert_eq!(t.map(|t| t.alive), [2, 2, 5, 0, 0]);
    assert_eq!(t.map(|t| t.killed), [2, 1, 0, 0, 0]);
    assert_balanced(&w);
}

#[test]
fn a_molt_borrows_lime_and_leaves_a_shell() {
    let mut w = tank([1, 0, 0, 0]);
    let shell = |w: &ReefWorld| {
        w.shrimps.shrimps[0].shell_mol + w.shrimps.remains.iter().map(|r| r.lime_mol).sum::<f64>()
    };
    let before = shell(&w);
    let (mut ca, mut ta, mut seen) = (0.0, 0.0, false);
    for _ in 0..24 * 40 {
        let f = live(&mut w, 0.3);
        ca += f[SP_CA];
        // What it excretes carries alkalinity too
        ta += f[SP_TA] - f[SP_TAN] + f[SP_PO4];
        seen |= w
            .shrimps
            .remains
            .iter()
            .any(|r| r.of == RemainsOf::Molt(ShrimpSpecies::Amboinensis));
    }
    assert!(seen);
    let gained = shell(&w) - before;
    assert!((gained + ca).abs() < 0.02 * before, "{gained} {ca}");
    assert!((ta - 2.0 * ca).abs() < 0.05 * before, "{ta} {ca}");
}

#[test]
fn hungry_shrimps_eat_stomatella() {
    let mut w = tank([2, 0, 0, 0]);
    w.set_snails(SnailSpecies::Stomatella, 8);
    w.set_snails(SnailSpecies::Cerith, 4);
    keep(&mut w, 40, 0.01);
    let eaten = w.telemetry().shrimps[0].snails_eaten as usize;
    assert!(eaten > 0);
    assert_eq!(w.ecology.snail_count(SnailSpecies::Stomatella), 8 - eaten);
    assert_eq!(w.ecology.snail_count(SnailSpecies::Cerith), 4);
    assert_balanced(&w);
}

#[test]
fn fire_shrimps_hide_by_day_and_all_stand_where_they_fit() {
    let mut w = tank([2, 2, 3, 0]);
    let (mut hidden, mut seen) = (0, 0);
    for _ in 0..24 * 4 {
        live(&mut w, 0.05);
        for s in &w.shrimps.shrimps {
            let m = PatchMaterial::from_u8(w.baked.patches.material[s.patch_idx]);
            assert!(matches!(
                m,
                PatchMaterial::LiveRock | PatchMaterial::SandTop
            ));
            let over: [f32; 3] = std::array::from_fn(|k| s.pos[k] + 0.014 * s.normal[k]);
            assert!(w.baked.field.eval_rock_sdf(over) > 0.008);
            if s.species == ShrimpSpecies::Debelius && (13.0..15.0).contains(&w.hour_of_day()) {
                seen += 1;
                hidden += (w.light.peak_patch_par[s.patch_idx] < 40.0) as usize;
            }
        }
    }
    assert!(seen > 0 && hidden * 3 >= seen * 2, "{hidden} of {seen}");
}

#[test]
fn a_saved_tank_goes_on_the_same() {
    let mut w = tank([2, 1, 3, 0]);
    w.set_snails(SnailSpecies::Stomatella, 4);
    w.step_days(3.0);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    w.step_days(1.0);
    back.step_days(1.0);
    assert_eq!(
        format!("{:?}", back.shrimps.shrimps),
        format!("{:?}", w.shrimps.shrimps)
    );
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);
    assert_balanced(&w);
}

#[test]
fn the_viewer_walks_them_smoothly_over_the_ground() {
    let mut w = tank([2, 0, 2, 0]);
    w.step_days(0.1);
    // They must walk in a tank fresh from a save, too
    let mut w = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    let (mut moved, mut swam) = (0.0, 0.0);
    let mut left: Vec<_> = w.shrimps.shrimps.iter().map(|s| s.pos).collect();
    for _ in 0..60 * 600 {
        let before: Vec<[f32; 3]> = w.shrimps.shrimps.iter().map(|s| s.pos).collect();
        w.advance_snails_visual(1.0 / 60.0);
        for (k, (s, b)) in w.shrimps.shrimps.iter().zip(before).enumerate() {
            let d = (0..3)
                .map(|k| (s.pos[k] - b[k]).powi(2))
                .sum::<f32>()
                .sqrt();
            // A walk, or a swim of at most two body lengths per second
            let most = if s.swim.is_some() { 0.0025 } else { 0.0015 };
            assert!(d < most, "jumped {d} m");
            if s.swim.is_some() {
                swam += d;
                clear_of_rock(&w, k, left[k]);
            } else {
                left[k] = s.pos;
            }
            moved += d;
            let across: f32 = (0..3).map(|k| s.normal[k] * s.heading[k]).sum();
            assert!(across.abs() < 1e-3);
        }
    }
    assert!(moved > 0.05, "hardly moved: {moved} m");
    assert!(swam > 0.05, "hardly swam: {swam} m");
}

/// In the water it keeps off the rock, save where it leaves and lands.
fn clear_of_rock(w: &ReefWorld, k: usize, start: [f32; 3]) {
    let s = &w.shrimps.shrimps[k];
    let p = &w.baked.patches;
    let i = s.patch_idx;
    let end = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
    let gap = |q: [f32; 3]| {
        (0..3)
            .map(|k| (q[k] - s.pos[k]).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    if gap(start).min(gap(end)) > 0.015 {
        let room = w.baked.field.eval_rock_sdf(s.pos);
        assert!(room > 0.004, "shrimp {k} swam {room} m from the rock");
    }
}

#[test]
fn a_frightened_shrimp_flicks_away_and_lands() {
    let mut w = tank([2, 2, 2, 0]);
    w.step_days(0.1);
    w.advance_snails_visual(0.01);
    for k in 0..6 {
        let start = w.shrimps.shrimps[k].pos;
        let ahead = w.shrimps.shrimps[k].heading;
        let fright = std::array::from_fn(|i| start[i] + 0.03 * ahead[i]);
        w.shrimps.startle(k, &w.baked, fright);
        let mut fold: f32 = 0.0;
        for _ in 0..12 {
            w.advance_snails_visual(1.0 / 60.0);
            let swim = w.shrimps.shrimps[k].swim.as_ref().expect("in the water");
            fold = fold.max(swim.fold());
        }
        assert!(fold > 0.9);
        // Saved in the middle of it, it still finds its feet
        if k == 0 {
            w = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
        }
        let mut landed = false;
        for _ in 0..60 * 20 {
            w.advance_snails_visual(1.0 / 60.0);
            landed |= w.shrimps.shrimps[k].swim.is_none();
            if !landed {
                clear_of_rock(&w, k, start);
            }
        }
        assert!(landed, "shrimp {k} never landed");
    }
}

#[test]
fn an_urchin_that_comes_too_close_startles_a_shrimp() {
    let mut w = tank([1, 0, 0, 0]);
    w.step_days(0.1);
    w.set_urchins(UrchinSpecies::Tripneustes, 1);
    w.advance_snails_visual(0.01);
    let mut flicked = false;
    for _ in 0..60 * 10 {
        w.urchins.urchins[0].pos = w.shrimps.shrimps[0].pos;
        w.advance_snails_visual(1.0 / 60.0);
        let swim = w.shrimps.shrimps[0].swim.as_ref();
        flicked |= swim.is_some_and(|s| s.flicking());
    }
    assert!(flicked);
}

/// A pair of coral banded shrimps: one of each sex, a molt about every 25 days, and only the female lays.
#[test]
fn coral_banded_shrimps_live_as_a_pair_of_both_sexes() {
    let mut w = tank([0, 0, 0, 2]);
    let females = |w: &ReefWorld| w.shrimps.shrimps.iter().filter(|s| s.female()).count();
    assert_eq!((w.shrimps.shrimps.len(), females(&w)), (2, 1));
    for _ in 0..120 {
        keep(&mut w, 1, 0.3);
        assert!(w
            .shrimps
            .shrimps
            .iter()
            .all(|s| s.female() || s.clutch.is_none()));
    }
    assert_balanced(&w);
    let t = w.telemetry().shrimps[ShrimpSpecies::Hispidus as usize];
    assert_eq!((t.alive, t.killed, t.starved), (2, 0, 0));
    // 25.5 days at 26 C and 40 mm; larger ones take longer
    let every = 2.0 * 120.0 / t.molts as f32;
    assert!((22.0..36.0).contains(&every), "a molt every {every} days");
    assert!(
        (1000..12_000).contains(&t.larvae),
        "{} larvae hatched",
        t.larvae
    );

    // A second pair is one too many: each has a rival of its own sex
    w.set_shrimps(ShrimpSpecies::Hispidus, 4);
    assert_eq!(females(&w), 2);
    keep(&mut w, 150, 0.3);
    let t = w.telemetry().shrimps[ShrimpSpecies::Hispidus as usize];
    assert!(t.killed > 0 && t.alive >= 2, "{t:?}");
    assert_balanced(&w);
}

/// It kills other shrimps that live near it when they are soft.
#[test]
fn a_coral_banded_shrimp_kills_its_neighbours() {
    let mut w = tank([0, 0, 4, 1]);
    // All within its reach
    let home = w.shrimps.shrimps.last().expect("there").home;
    for s in &mut w.shrimps.shrimps {
        s.home = home;
    }
    keep(&mut w, 60, 0.3);
    let [_, _, peppermint, banded, _] = w.telemetry().shrimps;
    assert!(peppermint.killed > 0, "none killed");
    assert_eq!(banded.alive, 1);
    assert_balanced(&w);
}
