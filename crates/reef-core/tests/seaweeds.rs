//! Seaweeds other than the Sargassum: closed budgets, growth as fast as measured, decline without light or food,
//! spread, spawning, who eats them, and saves.

use reef_core::ecology::SnailSpecies;
use reef_core::macroalga::MacroalgaConfig;
use reef_core::matter::Cnp;
use reef_core::seaweed::{Form, Grazer, SeaweedSpecies, Spreads};
use reef_core::shrimp::ShrimpSpecies;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};

fn bare_world() -> ReefWorld {
    let mut w = ReefWorld::build(
        TankConfig {
            macroalga: MacroalgaConfig {
                sargassum: false,
                ..Default::default()
            },
            ..Default::default()
        },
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
    );
    // 10 uM nitrate, some ammonium, 0.5 uM phosphate
    set(&mut w, SP_NO3, 0.010);
    set(&mut w, SP_TAN, 0.001);
    set(&mut w, SP_PO4, 0.0005);
    w
}

fn set(w: &mut ReefWorld, sp: usize, to: f32) {
    let nb = w.baked.bulk_dims.len();
    w.bulk_chem.conc[sp * nb..(sp + 1) * nb].fill(to);
}

/// Step only the seaweeds for `days` in water that stays as it is and gives all but `missing` of what is asked.
/// Returns what the water has given of each species (mol).
fn grow(w: &mut ReefWorld, days: usize, missing: f32) -> [f64; N_SPECIES] {
    let nb = w.baked.bulk_dims.len();
    let ground = vec![1.0; w.baked.patches.len()];
    let mut given = [0.0; N_SPECIES];
    for h in 0..24 * days {
        let mut flux = vec![0.0_f32; N_SPECIES * nb];
        w.macroalga.step(
            &w.flow,
            &w.light,
            &w.config.light,
            &w.bulk_chem,
            &w.thermal.temp_c,
            &|_| 1.0,
            (h % 24) as f32,
            3600.0,
            &mut flux,
        );
        let mut short: Vec<f32> = flux.iter().map(|f| (-f).max(0.0) * missing).collect();
        let pumps = &w.config.pumps;
        let missed = w
            .macroalga
            .settle(&mut short, nb, pumps, &ground, &w.baked, &w.light, 3600.0);
        for (sp, sum) in given.iter_mut().enumerate() {
            *sum -= (flux[sp * nb..(sp + 1) * nb].iter())
                .map(|f| *f as f64)
                .sum::<f64>();
        }
        for (sp, mol) in missed {
            given[sp] -= mol;
        }
    }
    given
}

fn atoms(given: &[f64; N_SPECIES]) -> Cnp {
    Cnp {
        c: given[SP_DIC] + given[SP_DOC],
        n: given[SP_TAN] + given[SP_NO3],
        p: given[SP_PO4],
    }
}

fn assert_closed(what: &str, before: Cnp, after: Cnp, taken: Cnp) {
    for (atom, a, b, t) in [
        ("C", before.c, after.c, taken.c),
        ("N", before.n, after.n, taken.n),
        ("P", before.p, after.p, taken.p),
    ] {
        let err = (b - a - t).abs() / b.max(a);
        assert!(
            err < 1e-3,
            "{what} {atom}: {a:.4e} -> {b:.4e}, took {t:.4e}"
        );
    }
}

/// Fastest and slowest growth over the first ten days in rich water (`1/day`), see `docs/sources/seaweeds.md`.
fn measured(species: SeaweedSpecies) -> [f32; 2] {
    match species {
        SeaweedSpecies::Halimeda => [0.010, 0.05],
        SeaweedSpecies::Racemosa | SeaweedSpecies::Prolifera => [0.010, 0.08],
        SeaweedSpecies::Chaetomorpha => [0.02, 0.15],
        SeaweedSpecies::Gracilaria => [0.02, 0.06],
        SeaweedSpecies::Ulva => [0.04, 0.155],
        SeaweedSpecies::Valonia => [0.005, 0.05],
    }
}

#[test]
fn each_grows_as_fast_as_measured_spreads_and_loses_no_atoms() {
    let start = bare_world();
    for species in SeaweedSpecies::ALL {
        let mut w = start.clone();
        w.set_seaweed(species, 1);
        let first = w.macroalga.seaweeds.telemetry(species);
        assert_eq!((first.plants, first.tufts), (1, 1), "{species:?}");
        let before = w.macroalga.total();
        let a = grow(&mut w, 10, 0.1);
        let then = w.macroalga.seaweeds.telemetry(species);
        let rate = (then.dry_g / first.dry_g).ln() / 10.0;
        let b = grow(&mut w, 50, 0.1);
        let last = w.macroalga.seaweeds.telemetry(species);
        println!("{species:?}: {rate:.3}/day, {then:?}\n   {last:?}");
        let [low, high] = measured(species);
        assert!((low..high).contains(&rate), "{species:?} grew {rate} a day");
        assert!(last.dry_g > 1.3 * first.dry_g);
        if species != SeaweedSpecies::Chaetomorpha {
            assert!(last.tufts > 1, "{species:?} has not spread");
        }
        let given: [f64; N_SPECIES] = std::array::from_fn(|s| a[s] + b[s]);
        let after = w.macroalga.total();
        assert_closed(species.traits().name, before, after, atoms(&given));
        // Lime takes two alkalinity with each calcium; nitrate gives one back, ammonium takes one
        let lime = given[SP_CA];
        let alkalinity = 2.0 * lime - given[SP_NO3] + given[SP_TAN] - given[SP_PO4];
        let off = (given[SP_TA] - alkalinity).abs();
        assert!(off < 0.02 * (lime + given[SP_NO3]), "{species:?}: {off}");
        assert_eq!(species.traits().lime > 0.0, lime > 0.0);
        assert!(given[SP_O2] < 0.0, "{species:?} makes oxygen");
        for t in &w.macroalga.seaweeds.tufts {
            assert!(t.traits().spreads == Spreads::Runner || t.parent == 0);
        }
    }
}

#[test]
fn they_wane_without_light_or_food() {
    let start = bare_world();
    for species in SeaweedSpecies::ALL {
        let mut fed = start.clone();
        fed.set_seaweed(species, 1);
        let mut dark = fed.clone();
        dark.light.bulk_peak_par.fill(0.0);
        let before = dark.macroalga.total();
        let given = grow(&mut dark, 150, 0.0);
        assert!(dark.macroalga.seaweeds.tufts.is_empty(), "{species:?}");
        let after = dark.macroalga.total();
        assert_closed(species.traits().name, before, after, atoms(&given));

        let mut starved = fed.clone();
        for sp in [SP_TAN, SP_NO3, SP_PO4] {
            set(&mut starved, sp, 0.0);
        }
        grow(&mut fed, 40, 0.0);
        grow(&mut starved, 40, 0.0);
        let dry = |w: &ReefWorld| w.macroalga.seaweeds.telemetry(species);
        let (f, s) = (dry(&fed), dry(&starved));
        assert!(f.dry_g > 1.1 * s.dry_g, "{species:?}: {f:?} {s:?}");
        assert!(s.n_pct < f.n_pct);
    }
}

#[test]
fn taking_one_out_exports_all_that_has_grown_from_it() {
    let mut w = bare_world();
    w.set_seaweed(SeaweedSpecies::Racemosa, 2);
    let given = atoms(&grow(&mut w, 60, 0.0));
    let (came, held) = (w.macroalga.imported, w.macroalga.total());
    assert_closed("grapes", came, held, given);
    w.set_seaweed(SeaweedSpecies::Racemosa, 0);
    let m = &w.macroalga;
    assert!(m.seaweeds.tufts.is_empty() && m.canopy_light.is_empty());
    assert!((m.exported.n + m.total().n - held.n).abs() < 1e-9);
    assert!(m.exported.n > 0.5 * held.n);
}

#[test]
fn a_spawning_plant_dies_and_feeds_the_water() {
    let mut w = bare_world();
    w.set_seaweed(SeaweedSpecies::Racemosa, 1);
    grow(&mut w, 60, 0.0);
    let was = w.macroalga.seaweeds.tufts.len();
    let before = w.macroalga.total();
    let plant = w.macroalga.seaweeds.tufts[0].plant;
    w.macroalga.seaweeds.spawn_plant(plant);
    let left = w.macroalga.seaweeds.tufts.len();
    assert!(was > 5 && left < was / 2, "{was} tufts, {left} left");
    let given = grow(&mut w, 3, 0.0);
    assert!(
        given[SP_TAN] < 0.0 && given[SP_O2] > 0.0,
        "it clouds the water"
    );
    assert_closed("spawned", before, w.macroalga.total(), atoms(&given));
}

#[test]
fn grazers_have_their_likes() {
    let mut w = bare_world();
    w.set_seaweed(SeaweedSpecies::Gracilaria, 1);
    w.set_seaweed(SeaweedSpecies::Halimeda, 1);
    let mass = |w: &ReefWorld| {
        let g = |s| w.macroalga.seaweeds.telemetry(s).dry_g;
        [g(SeaweedSpecies::Gracilaria), g(SeaweedSpecies::Halimeda)]
    };
    let was = mass(&w);
    let held = w.macroalga.total();
    let mut eaten = Cnp::default();
    for _ in 0..10 {
        let (at, reach) = ([0.3, 0.2, 0.2], 5.0);
        eaten.add((w.macroalga).browse(at, reach, 0.1, Grazer::Urchin, &w.baked, &w.light));
    }
    let is = mass(&w);
    assert!(
        is[0] < 0.3 * was[0] && is[1] > 0.7 * was[1],
        "{was:?} {is:?}"
    );
    assert!((held.n - w.macroalga.total().n - eaten.n).abs() < 1e-9);
}

#[test]
fn emerald_crabs_eat_bubble_algae() {
    let mut w = bare_world();
    w.set_seaweed(SeaweedSpecies::Valonia, 6);
    let mut with_crabs = w.clone();
    with_crabs.set_snails(SnailSpecies::EmeraldCrab, 4);
    for _ in 0..24 * 6 {
        w.step_seconds(3600.0);
        with_crabs.step_seconds(3600.0);
    }
    let g = |w: &ReefWorld| {
        w.macroalga
            .seaweeds
            .telemetry(SeaweedSpecies::Valonia)
            .dry_g
    };
    let (alone, eaten) = (g(&w), g(&with_crabs));
    assert!(eaten < 0.9 * alone, "{alone} g alone, {eaten} g with crabs");
}

#[test]
fn a_tank_with_all_of_them_runs_on_from_its_save() {
    let mut w = bare_world();
    for s in SeaweedSpecies::ALL {
        w.set_seaweed(s, 1);
    }
    for t in &w.macroalga.seaweeds.tufts {
        assert!(t.traits().form != Form::Ball || t.up == [0.0, 1.0, 0.0]);
    }
    for _ in 0..12 {
        w.step_seconds(3600.0);
    }
    let bytes = checkpoint_to_bytes(&w).unwrap();
    let mut again = checkpoint_from_bytes(&bytes).unwrap();
    for _ in 0..6 {
        w.step_seconds(3600.0);
        again.step_seconds(3600.0);
    }
    assert_eq!(
        checkpoint_to_bytes(&w).unwrap(),
        checkpoint_to_bytes(&again).unwrap()
    );
}

#[test]
fn saves_from_before_them_still_load() {
    let mut w = bare_world();
    // A shrimp makes that part of the save easy to find
    w.set_shrimps(ShrimpSpecies::Amboinensis, 1);
    let mut old = checkpoint_to_bytes(&w).unwrap();
    // The format just before them has the same layout without their tail
    old[4..8].copy_from_slice(&43u32.to_le_bytes());
    let state = postcard::to_stdvec(&w.macroalga.seaweeds).unwrap();
    old.truncate(old.len() - state.len());
    // and without the counts (five zeros) of the fifth shrimp, which stand before the last number (one byte)
    let shrimps = postcard::to_stdvec(&w.shrimps).unwrap();
    let mut windows = old.windows(shrimps.len());
    let at = windows.position(|b| b == shrimps).expect("the shrimps");
    let end = at + shrimps.len() - 1;
    assert_eq!(old.drain(end - 5..end).sum::<u8>(), 0);
    let mut back = checkpoint_from_bytes(&old).unwrap();
    assert_eq!(back.shrimps.shrimps.len(), 1);
    back.set_seaweed(SeaweedSpecies::Ulva, 1);
    back.step_seconds(3600.0);
    assert_eq!(back.macroalga.seaweeds.tufts.len(), 1);
}
