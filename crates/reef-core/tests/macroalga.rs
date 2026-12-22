//! The Sargassum: closed carbon, nitrogen and phosphorus budgets, growth in light and decline in
//! the dark, and saves from before it existed.

use reef_core::macroalga::Cnp;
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
    let mut taken = Cnp::default();
    for h in 0..24 * days {
        let mut flux = vec![0.0_f32; N_SPECIES * nb];
        w.macroalga.step(
            &w.flow,
            &w.light,
            &w.config.light,
            &w.bulk_chem,
            &w.thermal.temp_c,
            (h % 24) as f32,
            3600.0,
            &mut flux,
        );
        let short: Vec<f32> = flux.iter().map(|f| (-f).max(0.0) * missing).collect();
        let missed = w.macroalga.settle(&short, nb, &w.baked, &w.light, 3600.0);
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
        w.macroalga.plant.is_none(),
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
    let held = w.macroalga.plant.as_ref().unwrap().n_mol;
    let kept_out = w.macroalga.exported.n;
    w.set_sargassum(false);
    assert!(w.macroalga.plant.is_none() && w.macroalga.canopy_light.is_empty());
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
    let tail = postcard::to_stdvec(&w.macroalga).unwrap().len();
    let mut old = with_none[..with_none.len() - tail].to_vec();
    assert_eq!(old[4..8], FORMAT_VERSION.to_le_bytes());
    old[4..8].copy_from_slice(&7u32.to_le_bytes());
    let mut loaded = checkpoint_from_bytes(&old).expect("version 7");
    assert!(loaded.macroalga.plant.is_none() && !loaded.config.macroalga.sargassum);
    let nb = w.baked.bulk_dims.len();
    assert_eq!(loaded.bulk_chem.conc, w.bulk_chem.conc);
    loaded.set_sargassum(true);
    loaded.step_seconds(3600.0);
    assert!(loaded.macroalga.plant.is_some());
    assert!(loaded.bulk_chem.conc[SP_TA * nb..]
        .iter()
        .all(|c| c.is_finite()));
}
