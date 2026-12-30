//! Anemones, giant clams and feather dusters that feed, grow, split, starve and move, without losing any
//! matter.

use reef_core::coral::StonySpecies;
use reef_core::matter::Cnp;
use reef_core::settled::{Reef, SettledSpecies};
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_NO3, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::PatchMaterial;

use SettledSpecies::{BubbleTip, Crocea, FeatherDuster};

const HOUR_S: f32 = 3600.0;

/// A tank with only the given numbers of anemones, clams and worms.
fn tank(settled: [usize; 3]) -> ReefWorld {
    let mut cfg = TankConfig::default();
    cfg.cleanup_crew.trochus_count = 0;
    cfg.cleanup_crew.cerith_count = 0;
    cfg.cleanup_crew.settled = settled;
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

/// Step only them, for `days` in water that stays as it is, with `drifting` g of food in it and the lamp at
/// `lamp` times its strength. Returns what they took from (-) and gave to the water (mol per species).
fn keep(w: &mut ReefWorld, days: usize, drifting: f32, lamp: f32) -> Vec<f64> {
    let nb = w.baked.bulk_dims.len();
    let mut sum = vec![0.0; N_SPECIES];
    for _ in 0..24 * days {
        let mut flux = vec![0.0; N_SPECIES * nb];
        w.ecology.suspended_detritus_g = drifting;
        w.ecology.drifting_waste_g = 0.0;
        let light = (w.config.light.photoperiod).mean_intensity(w.hour_of_day(), 1.0);
        let mut settled = std::mem::take(&mut w.settled);
        settled.step(
            &mut Reef {
                baked: &w.baked,
                flow: &w.flow,
                light: &w.light,
                chem: &w.bulk_chem,
                temp_c: &w.thermal.temp_c,
                light_mult: lamp * light,
                shade: [&[], &[]],
                ecology: &mut w.ecology,
                macroalga: &mut w.macroalga,
            },
            HOUR_S,
            &mut flux,
        );
        settled.settle_all(nb);
        w.settled = settled;
        w.settled_look_around();
        w.sim_time_s += HOUR_S as f64;
        for (sp, s) in sum.iter_mut().enumerate() {
            *s += flux[sp * nb..][..nb].iter().map(|v| *v as f64).sum::<f64>();
        }
    }
    sum
}

/// What came in and was gained is still there or was taken out.
fn assert_balanced(w: &ReefWorld) {
    let s = &w.settled;
    let pick = |f: fn(&Cnp) -> f64| {
        let left = f(&s.imported) + f(&s.gained) - f(&s.exported);
        let there = f(&s.total());
        let err = (left - there).abs() / f(&s.imported);
        assert!(err < 1e-6, "left {left}, there {there}");
    };
    pick(|m| m.c);
    pick(|m| m.n);
    pick(|m| m.p);
}

#[test]
fn fed_and_lit_they_grow_as_fast_as_published() {
    let mut w = tank([1, 2, 2]);
    assert_eq!(w.settled.animals.len(), 5, "all find a place");
    let nb = w.baked.bulk_dims.len();
    // Water as in a stocked tank: 2 umol/L of ammonium, 20 of nitrate, 0.5 of phosphate
    for (sp, c) in [(SP_TAN, 2e-3), (SP_NO3, 20e-3), (SP_PO4, 0.5e-3)] {
        w.bulk_chem.conc[sp * nb..][..nb].fill(c);
    }
    let was: Vec<_> = w.settled.animals.clone();
    let flux = keep(&mut w, 30, 0.1, 1.0);
    assert_balanced(&w);
    let mut shell = 0.0;
    for (a, b) in w.settled.animals.iter().zip(&was) {
        let mm = 1000.0 * (a.size_m - b.size_m);
        println!(
            "{:?} {:.1} cm: +{mm:.2} mm, condition {:.2}, algae {:.2}",
            a.species,
            100.0 * a.size_m,
            a.condition(),
            a.symbionts
        );
        let range = match a.species {
            // Some millimetres
            BubbleTip => 2.0..15.0,
            // 1.4 mm in a good month
            Crocea => 0.5..1.6,
            // At most 4.3 cm in 16 weeks from nothing
            FeatherDuster => 1.0..8.0,
        };
        assert!(range.contains(&mm), "{:?}: {mm} mm", a.species);
        assert!((0.9..1.2).contains(&a.condition()));
        shell += a.shell_mol - b.shell_mol;
    }
    // Lime of the shells came from the water
    assert!(shell > 0.0 && (flux[SP_CA] + shell).abs() < 1e-3 * shell);
    assert!(flux[SP_TA] < 0.0);
}

#[test]
fn a_starved_anemone_shrinks_and_a_worm_throws_off_its_crown() {
    let mut w = tank([1, 0, 1]);
    let was = w.settled.animals[0].size_m;
    keep(&mut w, 25, 0.0, 0.0);
    assert_balanced(&w);
    let a = &w.settled.animals[0];
    assert_eq!(a.species, BubbleTip);
    println!("anemone {was} to {}", a.size_m);
    assert!(a.size_m < 0.9 * was, "{was} to {}", a.size_m);
    assert!(a.condition() > 0.8);
    let mut days = 25;
    while w.settled.crowns_lost == 0 && days < 200 {
        keep(&mut w, 5, 0.0, 0.0);
        days += 5;
    }
    println!("crown lost after {days} days");
    assert!((30..150).contains(&days), "{days}");
    let worm = |w: &ReefWorld| {
        let mut worms = w.settled.animals.iter();
        worms.find(|a| a.species == FeatherDuster).cloned().unwrap()
    };
    assert!(worm(&w).crown < 0.5);
    // Fed again it recovers
    keep(&mut w, 40, 0.3, 1.0);
    assert_eq!(worm(&w).crown, 1.0);
    assert!(worm(&w).condition() > 0.6, "{}", worm(&w).condition());
    assert_balanced(&w);
}

#[test]
fn a_clam_dies_in_the_dark_and_rots() {
    let mut w = tank([0, 1, 0]);
    let mut days = 0;
    while w.settled.count(Crocea) > 0 && days < 300 {
        keep(&mut w, 5, 0.0, 0.02);
        days += 5;
    }
    println!("dead after {days} days");
    assert!((15..200).contains(&days), "{days}");
    assert_eq!(w.settled.telemetry(Crocea).died, 1);
    assert_eq!(w.settled.fallen.len(), 1);
    assert_balanced(&w);
}

#[test]
fn a_large_anemone_splits_in_two() {
    let mut w = tank([1, 0, 0]);
    let a = &mut w.settled.animals[0];
    let k = 8.0;
    a.soft = a.soft.scaled(k);
    a.size_m *= (k as f32).powf(1.0 / a.traits().mass[2]);
    let more = a.soft.scaled(1.0 - 1.0 / k);
    w.settled.imported.add(more);
    let was = w.settled.total();
    keep(&mut w, 2, 0.1, 1.0);
    assert_eq!(w.settled.count(BubbleTip), 2);
    assert_eq!(w.settled.telemetry(BubbleTip).splits, 1);
    let [a, b] = &w.settled.animals[..] else {
        unreachable!()
    };
    assert!((a.size_m - b.size_m).abs() < 0.01);
    assert!((w.settled.total().c / was.c - 1.0).abs() < 0.05);
    assert_balanced(&w);
}

#[test]
fn an_anemone_creeps_away_from_a_bad_place() {
    let mut w = tank([1, 0, 0]);
    // Upright rock with little light
    let p = &w.baked.patches;
    let par: Vec<f32> = (p.bulk_cell_idx.iter())
        .map(|&c| w.light.bulk_peak_par[c as usize])
        .collect();
    let dim = (0..p.len())
        .filter(|&i| p.material[i] == PatchMaterial::LiveRock as u8 && p.norm_y[i] > 0.3)
        .filter(|&i| p.pos_y[i] > 0.12 && par[i] > 5.0)
        .min_by(|&i, &j| par[i].total_cmp(&par[j]))
        .unwrap();
    let a = &mut w.settled.animals[0];
    a.patch = dim;
    a.pos = [p.pos_x[dim], p.pos_y[dim], p.pos_z[dim]];
    a.up = [p.norm_x[dim], p.norm_y[dim], p.norm_z[dim]];
    keep(&mut w, 20, 0.05, 1.0);
    let now = w.settled.animals[0].patch;
    println!("from {} to {} umol/m2/s", par[dim], par[now]);
    assert!(par[now] > 1.5 * par[dim], "stays in the dark");
}

#[test]
fn corals_make_them_move_and_a_save_keeps_them() {
    let mut w = tank([1, 2, 2]);
    let before = w.settled.revision;
    w.set_stony_coral(StonySpecies::Stylophora, 4);
    let corals = w.corals.obstacles();
    for (c, r) in w.settled.obstacles() {
        for (q, s) in &corals {
            let d: f32 = (0..3).map(|k| (c[k] - q[k]).powi(2)).sum::<f32>().sqrt();
            assert!(d > r + s, "a coral stands in a settled animal");
        }
    }
    println!("revision {before} to {}", w.settled.revision);
    w.step_seconds(HOUR_S);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.settled.animals.len(), 5);
    w.step_seconds(HOUR_S);
    back.step_seconds(HOUR_S);
    assert_eq!(
        format!("{:?}", w.settled.animals),
        format!("{:?}", back.settled.animals)
    );
    w.set_settled(BubbleTip, 0);
    assert_eq!(w.settled.count(BubbleTip), 0);
    assert_balanced(&w);
}

#[test]
fn the_tank_loses_no_nitrogen_to_them() {
    let mut w = tank([2, 2, 3]);
    w.step_seconds(HOUR_S);
    let of = |w: &ReefWorld| w.settled.gained;
    let was = of(&w);
    for _ in 0..24 {
        w.step_seconds(HOUR_S);
    }
    let now = of(&w);
    println!("gained in a day: {was:?} to {now:?}");
    assert_balanced(&w);
}
