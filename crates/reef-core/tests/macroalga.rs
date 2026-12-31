//! The Sargassum: closed carbon, nitrogen and phosphorus budgets, growth in light and decline in
//! the dark, and saves from before it existed.

use reef_core::matter::Cnp;
use reef_core::seaweed::Grazer;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes, FORMAT_VERSION};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_DIC, SP_DOC, SP_NO3, SP_PO4, SP_TA, SP_TAN};

fn fast_world() -> ReefWorld {
    ReefWorld::build(
        TankConfig::default(),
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

/// Step only the plant for `days` in water of constant composition that supplies all but
/// `missing` of what is asked. Returns what the plant took from the water in all (mol).
fn grow(w: &mut ReefWorld, days: usize, missing: f32) -> Cnp {
    let nb = w.baked.bulk_dims.len();
    let ground = vec![1.0; w.baked.patches.len()];
    let mut taken = Cnp::default();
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
        let missed = w.macroalga.settle(
            &mut short,
            nb,
            &w.config.pumps,
            &ground,
            &w.baked,
            &w.light,
            3600.0,
        );
        let sum = |sp: usize| {
            flux[sp * nb..(sp + 1) * nb]
                .iter()
                .map(|f| *f as f64)
                .sum::<f64>()
                + missed
                    .iter()
                    .filter(|m| m.0 == sp)
                    .map(|m| m.1)
                    .sum::<f64>()
        };
        taken.c -= sum(SP_DIC) + sum(SP_DOC);
        taken.n -= sum(SP_TAN) + sum(SP_NO3);
        taken.p -= sum(SP_PO4);
    }
    taken
}

#[test]
fn plant_grows_in_light_dies_in_the_dark_and_loses_no_atoms() {
    let mut w = fast_world();
    let start = w.macroalga.telemetry();
    assert!(start.dry_g > 0.2 && start.branches >= 2);

    let close = |w: &ReefWorld, before: Cnp, taken: Cnp| {
        let after = w.macroalga.total();
        for (what, a, b, t) in [
            ("C", before.c, after.c, taken.c),
            ("N", before.n, after.n, taken.n),
            ("P", before.p, after.p, taken.p),
        ] {
            let err = (b - a - t).abs() / b.max(a);
            assert!(err < 1e-4, "{what}: held {a:.3e} -> {b:.3e}, took {t:.3e}");
        }
    };

    let before = w.macroalga.total();
    let taken = grow(&mut w, 30, 0.2);
    close(&w, before, taken);
    let grown = w.macroalga.telemetry();
    // Tropical Sargassum gains up to ~3% a day (Schaffelke & Klumpp 1998)
    let rate = (grown.dry_g / start.dry_g).ln() / 30.0;
    assert!((0.01..0.045).contains(&rate), "grew {rate} per day");
    assert!(grown.length_cm > start.length_cm + 1.0);
    assert!(w.macroalga.canopy_light.iter().any(|t| *t < 0.8));

    // Lights off: it lives off its tissue, dies, and the remains go back to the water
    w.light.bulk_peak_par.iter_mut().for_each(|p| *p = 0.0);
    let before = w.macroalga.total();
    let taken = grow(&mut w, 150, 0.0);
    close(&w, before, taken);
    assert!(
        w.macroalga.plants.is_empty(),
        "a plant cannot live in the dark"
    );
    assert!(w.macroalga.total().n < 0.3 * before.n);
}

/// Without nitrate, ammonium or phosphate it stops growing once its own stores are thinned out.
#[test]
fn plant_needs_nutrients_from_the_water() {
    let mut fed = fast_world();
    let mut starved = fed.clone();
    let nb = fed.baked.bulk_dims.len();
    for sp in [SP_TAN, SP_NO3, SP_PO4] {
        starved.bulk_chem.conc[sp * nb..(sp + 1) * nb].fill(0.0);
    }
    grow(&mut fed, 60, 0.0);
    grow(&mut starved, 60, 0.0);
    let (f, s) = (fed.macroalga.telemetry(), starved.macroalga.telemetry());
    assert!(
        f.dry_g > 1.3 * s.dry_g,
        "fed {} g, starved {} g",
        f.dry_g,
        s.dry_g
    );
    assert!(s.n_pct < 0.5 * f.n_pct);
    assert!(s.growth_pct_day < 0.3, "still growing {}", s.growth_pct_day);
}

#[test]
fn taking_the_plant_out_exports_what_it_holds() {
    let mut w = fast_world();
    w.step_days(1.0);
    let held = w.macroalga.plants[0].n_mol;
    let kept_out = w.macroalga.exported.n;
    w.set_sargassum(false);
    assert!(w.macroalga.plants.is_empty() && w.macroalga.canopy_light.is_empty());
    assert!((w.macroalga.exported.n - kept_out - held).abs() < 1e-12);
    w.step_days(0.1);
    w.set_sargassum(true);
    assert!(w.macroalga.telemetry().dry_g > 0.2);
}

/// Version 7 saves end where the macroalga now starts: they load as the plantless tanks they were.
#[test]
fn saves_from_before_the_macroalga_load_without_one() {
    let mut w = fast_world();
    w.set_sargassum(false);
    let with_none = checkpoint_to_bytes(&w).unwrap();
    let tail = postcard::to_stdvec(&(&w.macroalga, &w.urchins))
        .unwrap()
        .len();
    let mut old = with_none[..with_none.len() - tail].to_vec();
    assert_eq!(old[4..8], FORMAT_VERSION.to_le_bytes());
    old[4..8].copy_from_slice(&7u32.to_le_bytes());
    let mut loaded = checkpoint_from_bytes(&old).expect("version 7");
    assert!(loaded.macroalga.plants.is_empty() && !loaded.config.macroalga.sargassum);
    let nb = w.baked.bulk_dims.len();
    assert_eq!(loaded.bulk_chem.conc, w.bulk_chem.conc);
    loaded.set_sargassum(true);
    loaded.step_seconds(3600.0);
    assert!(!loaded.macroalga.plants.is_empty());
    assert!(loaded.bulk_chem.conc[SP_TA * nb..]
        .iter()
        .all(|c| c.is_finite()));
}

/// A grown plant bitten down to its holdfast comes back from it, and seeds others around it.
#[test]
fn grazed_plants_resprout_and_fertile_ones_reproduce() {
    let mut w = fast_world();
    w.config.macroalga.start_dry_g = 5.0;
    w.set_sargassum(false);
    w.set_sargassum(true);
    let first = w.macroalga.total();
    let taken = grow(&mut w, 120, 0.0);
    let m = &w.macroalga;
    assert!(m.settled > 0 && m.plants.len() > 1, "no recruits");
    let anchor = m.plants[0].anchor;
    for p in &m.plants[1..] {
        let d: f32 = (0..3).map(|k| (p.anchor[k] - anchor[k]).powi(2)).sum();
        assert!(d.sqrt() < 0.35);
    }
    assert!((m.total().n - first.n - taken.n).abs() < 1e-4 * m.total().n);

    let (before, tall) = (w.macroalga.total(), w.macroalga.telemetry());
    let eaten = w
        .macroalga
        .browse(anchor, 1.0, 1e3, Grazer::Fish, &w.baked, &w.light);
    assert!((before.n - w.macroalga.total().n - eaten.n).abs() < 1e-9);
    assert!((before.c - w.macroalga.total().c - eaten.c).abs() < 1e-7);
    let bare = w.macroalga.telemetry();
    assert!(
        bare.plants >= 1 && bare.dry_g < 0.15 * tall.dry_g,
        "{bare:?}"
    );
    grow(&mut w, 60, 0.0);
    assert!(w.macroalga.telemetry().dry_g > 1.5 * bare.dry_g);
}

/// A grazer may eat a seedling whole between the plant's request for nutrients and the answer.
#[test]
fn a_seedling_eaten_whole_is_gone_with_nothing_lost() {
    let mut w = fast_world();
    let nb = w.baked.bulk_dims.len();
    let before = w.macroalga.total();
    let mut flux = vec![0.0_f32; N_SPECIES * nb];
    w.macroalga.step(
        &w.flow,
        &w.light,
        &w.config.light,
        &w.bulk_chem,
        &w.thermal.temp_c,
        &|_| 1.0,
        12.0,
        3600.0,
        &mut flux,
    );
    // Its hold on the rock is still soft
    w.macroalga.plants[0].holdfast_g = 0.0;
    let anchor = w.macroalga.plants[0].anchor;
    let eaten = w
        .macroalga
        .browse(anchor, 1.0, 1e3, Grazer::Fish, &w.baked, &w.light);
    let ground = vec![1.0; w.baked.patches.len()];
    w.macroalga.settle(
        &mut [],
        nb,
        &w.config.pumps,
        &ground,
        &w.baked,
        &w.light,
        3600.0,
    );
    assert!(w.macroalga.plants.is_empty() && w.macroalga.died == 1);
    let taken: f64 = [SP_TAN, SP_NO3]
        .iter()
        .flat_map(|sp| &flux[sp * nb..(sp + 1) * nb])
        .map(|f| -*f as f64)
        .sum();
    let after = w.macroalga.total().n + eaten.n;
    assert!((after - before.n - taken).abs() < 1e-6 * before.n);
}

/// Leaves out of a small grazer's reach stay where they are: it bares the stems low down and the
/// rest of a tall plant lives on.
#[test]
fn a_small_grazer_cannot_drain_a_tall_plant() {
    let mut w = fast_world();
    w.config.macroalga.start_dry_g = 12.0;
    w.set_sargassum(false);
    w.set_sargassum(true);
    let before = w.macroalga.telemetry().dry_g;
    let anchor = w.macroalga.plants[0].anchor;
    let mut eaten = 0.0;
    for _ in 0..500 {
        let got = w
            .macroalga
            .browse(anchor, 0.04, 0.1, Grazer::Fish, &w.baked, &w.light);
        eaten += got.n;
    }
    let after = w.macroalga.telemetry().dry_g;
    assert!(
        eaten > 0.0 && after > 0.6 * before,
        "{before} g -> {after} g"
    );
    assert!(w.macroalga.leaves_within(anchor, 0.03) < 0.01 * after);
}
