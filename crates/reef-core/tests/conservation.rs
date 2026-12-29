//! Numerical invariants of the coupled transport: uniform fields stay uniform, conservative
//! tracers are conserved across bulk water / sand / plenum / live-rock pores, and results do
//! not depend strongly on the macro timestep.

use reef_core::config::TankConfig;
use reef_core::flow::FlowSolveOptions;
use reef_core::light::LightSolveOptions;
use reef_core::mat_coral::MatSpecies;
use reef_core::world::ReefWorld;
use reef_kernels::chem::{SP_CA, SP_DIC, SP_DOC, SP_H2S, SP_MG, SP_NO2, SP_NO3, SP_TA, SP_TAN};
use reef_kernels::scalar::{solve_scalar_implicit_3d, MIN_FLUID_FRAC};
use reef_procgen::arrange::Arrangement;

fn fast_world() -> ReefWorld {
    fast_world_of(TankConfig::default())
}

fn fast_world_of(config: TankConfig) -> ReefWorld {
    ReefWorld::build(
        config,
        FlowSolveOptions {
            coarse_steps: 900,
            warmup_steps: 160,
            average_steps: 45,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 4,
            volume_samples: 4,
            ..Default::default()
        },
    )
}

#[test]
fn bulk_flow_face_fluxes_are_divergence_free_and_keep_uniform_fields_uniform() {
    let w = fast_world();
    assert!(
        w.flow.bulk_flux_divergence_rel < 1e-4,
        "projected 2 cm face fluxes must be divergence-free, got {:.2e}",
        w.flow.bulk_flux_divergence_rel
    );

    let d = w.bulk_chem.bulk_dims;
    let n = d.len();
    let diff: Vec<f32> = w
        .flow
        .bulk_nu_turb
        .iter()
        .map(|&nt| 2.0e-9 + nt / 0.85)
        .collect();
    let src = vec![1.0_f32; n];
    let zero = vec![0.0_f32; n];
    for &dt in &[600.0_f32, 10_800.0] {
        let mut dst = src.clone();
        solve_scalar_implicit_3d(
            &d,
            &w.flow.bulk_fluid_frac,
            &w.flow.bulk_face_fluxes(),
            &diff,
            &zero,
            &src,
            &zero,
            dt,
            200,
            1e-10,
            &mut dst,
        );
        let worst = (0..n)
            .filter(|&i| w.flow.bulk_fluid_frac[i] > MIN_FLUID_FRAC)
            .map(|i| (dst[i] - 1.0).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            worst < 1e-4,
            "uniform field drifted by {worst} after dt={dt}s"
        );
    }
}

#[test]
fn magnesium_is_conserved_across_all_compartments() {
    let mut w = fast_world();
    let mg0 = w.total_species_mol(SP_MG);
    w.step_days(10.0);
    let mg1 = w.total_species_mol(SP_MG);
    // Only sink: high-Mg calcite in CCA crusts (0.12 mol Mg / mol CaCO3)
    // (plus any requested uptake the water could not supply, tallied as a defect)
    let expected =
        -0.12 * w.cca.cumulative_calcification_mol + w.bulk_chem.exchange_defect_mol[SP_MG];
    let err = ((mg1 - mg0) - expected).abs() / mg0;
    assert!(
        err < 2e-4,
        "Mg budget not closed: start {mg0:.5} mol, change {:.6}, expected {expected:.6} (rel err {err:.2e})",
        mg1 - mg0
    );

    // ...and it must stay spatially uniform (it is not consumed anywhere in the water or sand)
    let ns = w.sand_chem.dims.len();
    let sand = &w.sand_chem.conc[SP_MG * ns..(SP_MG + 1) * ns];
    let (lo, hi) = sand
        .iter()
        .fold((f32::MAX, 0.0_f32), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(
        lo > 52.5 && hi < 54.5,
        "sand porewater Mg should stay ~53.5, got {lo:.2}..{hi:.2}"
    );
}

/// Every solve of the transport reaches its tolerance. The first day is the hardest: most of what is in
/// the water is far from its balance.
#[test]
fn transport_is_solved_to_its_tolerance_in_every_step() {
    let mut w = fast_world();
    for step in 0..48 {
        w.step_days(0.5 / 24.0);
        let left = w.bulk_chem.solver_left;
        assert!(left > 0.0 && left < 1e-9, "step {step}: {left:e} is left");
    }
}

/// A rock that was laid on the plenum before the sand was poured, and one that lies on the sand.
fn buried_rock() -> TankConfig {
    let mut config = TankConfig::default();
    let rocks = Arrangement::single(config.dimensions, config.bed.clone(), &config.aquascape);
    let on_sand = rocks.pieces[0].clone();
    let (mut pillar, mut stone) = (on_sand.clone(), on_sand);
    (pillar.id, stone.id) = (1, 2);
    (pillar.position, stone.position[0]) = ([0.18, 0.09, 0.2], 0.42);
    (pillar.scale, pillar.rotation) = ([0.06, 0.10, 0.06], [0.0, 0.0, 0.0, 1.0]);
    pillar.cavity_strength = 0.0;
    config.aquascape.pieces = vec![pillar, stone];
    config.aquascape.max_sand_coverage = 1.0;
    config
}

/// Nothing gets into rock that stands on the plenum: no water, solutes or waste. Sand is left
/// under one that lies on the bed.
#[test]
fn nothing_gets_into_rock_that_stands_on_the_plenum() {
    let mut w = fast_world_of(buried_rock());
    let (cols, n) = (w.sand_chem.dims.columns(), w.sand_chem.dims.len());
    let rock: Vec<usize> = (cols..n).filter(|&i| w.sand_chem.rock[i]).collect();
    let deep = rock.iter().filter(|&&i| i < 6 * cols);
    assert!(deep.clone().count() > 20);
    let left = |i: &usize| (i % w.sand_chem.dims.nx as usize) < 15;
    assert!(deep.clone().all(left), "sand under the rock on the bed");
    for &i in &rock {
        assert_eq!([w.darcy.q_x[i], w.darcy.q_z[i], w.darcy.q_up[i]], [0.0; 3]);
    }
    let seep: f32 = w.darcy.q_top.iter().map(|q| q.max(0.0)).sum();
    assert!(seep > 0.0, "the open sand still lets water through");

    let magnesium = |w: &ReefWorld| {
        w.bulk_chem.total_mol(&w.flow, SP_MG) + w.sand_chem.total_mol(&w.config.bed, SP_MG)
    };
    let before = magnesium(&w);
    let inside = |w: &ReefWorld| -> Vec<f32> {
        let of = |&i: &usize| [SP_NO3, SP_H2S, SP_MG].map(|sp| w.sand_chem.conc[sp * n + i]);
        rock.iter().flat_map(of).collect()
    };
    let at_start = inside(&w);
    w.step_days(1.0);
    assert_eq!(at_start, inside(&w));
    // What falls off the rock comes to lie beside it, not in it
    let waste = &w.sand_chem.buried_detritus_g;
    assert!(rock.iter().all(|&i| waste[i] == 0.0));
    assert!(waste.iter().any(|&g| g > 0.0));
    assert!((magnesium(&w) / before - 1.0).abs() < 1e-3);
}

/// Without a plenum the sand lies on the bottom: no water passes below it, and magnesium stays put.
#[test]
fn a_tank_without_a_plenum_keeps_its_solutes() {
    let mut config = TankConfig::default();
    config.bed.plenum_height_m = 0.0;
    let mut w = fast_world_of(config);
    let cols = w.sand_chem.dims.columns();
    assert!(w.darcy.q_up[..cols].iter().all(|&q| q == 0.0));
    assert!(w.darcy.q_x[..cols].iter().all(|&q| q == 0.0));
    let magnesium = |w: &ReefWorld| {
        w.bulk_chem.total_mol(&w.flow, SP_MG) + w.sand_chem.total_mol(&w.config.bed, SP_MG)
    };
    let before = magnesium(&w);
    let t = w.step_days(1.0);
    assert!((magnesium(&w) / before - 1.0).abs() < 1e-3);
    assert!(t.chem.plenum_o2_mg_l < t.chem.o2_mg_l);
}

/// Sand slides into the hole of a buried rock that is taken out, and none is lost.
#[test]
fn sand_fills_the_hole_of_a_buried_rock() {
    let mut w = fast_world_of(buried_rock());
    let open_cells = |w: &ReefWorld| w.sand_chem.rock.iter().filter(|r| !**r).count();
    let height = |w: &ReefWorld, x: f32| w.sand.height_at(x, 0.2);
    let (open, beside) = (open_cells(&w), height(&w, 0.25));
    let stone = w.config.aquascape.pieces[1].clone();
    w.rearrange_rocks(
        vec![stone],
        &[],
        FlowSolveOptions {
            coarse_steps: 900,
            warmup_steps: 160,
            average_steps: 50,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 4,
            volume_samples: 2,
            ..Default::default()
        },
    );
    assert!(open_cells(&w) > open + 100);
    assert!(height(&w, 0.25) < beside - 0.005, "sand has slid away");
    let pit = height(&w, 0.27) - height(&w, 0.18);
    assert!(pit > 0.02 && pit < 0.09 * 38f32.to_radians().tan() + 0.01);
    let floor = w.config.bed.plenum_height_m;
    assert!(
        height(&w, 0.18) > floor + 0.004,
        "{pit}: sand has slid into the hole"
    );
    w.step_days(0.25);
    assert!(w.sand_chem.conc.iter().all(|c| c.is_finite() && *c >= 0.0));
}

/// The default 1 h macro step stays close to a 20-minute reference over 3 days.
#[test]
fn hourly_macro_steps_match_a_twenty_minute_reference() {
    let base = fast_world();
    let run = |dt: f32| {
        let mut w = base.clone();
        let n = (3.0 * 86_400.0 / dt).round() as usize;
        let mut last = w.step_seconds(dt);
        for _ in 1..n {
            last = w.step_seconds(dt);
        }
        last
    };
    let coarse = run(ReefWorld::MACRO_STEP_S);
    let fine = run(1200.0);
    let rel = |a: f32, b: f32| ((a - b) / b.abs().max(1e-9)).abs();
    let (c, f) = (&coarse.chem, &fine.chem);
    assert!((c.ph - f.ph).abs() < 0.02, "pH {} vs {}", c.ph, f.ph);
    assert!(
        rel(c.ta_dkh, f.ta_dkh) < 0.01,
        "TA {} vs {}",
        c.ta_dkh,
        f.ta_dkh
    );
    assert!(
        rel(c.o2_mg_l, f.o2_mg_l) < 0.03,
        "O2 {} vs {}",
        c.o2_mg_l,
        f.o2_mg_l
    );
    assert!(
        rel(c.tan_mg_l, f.tan_mg_l) < 0.10,
        "TAN {} vs {}",
        c.tan_mg_l,
        f.tan_mg_l
    );
    assert!(
        rel(c.no2_mg_l, f.no2_mg_l) < 0.30,
        "NO2 {} vs {}",
        c.no2_mg_l,
        f.no2_mg_l
    );
    assert!(
        rel(c.no3_mg_l, f.no3_mg_l) < 0.05,
        "NO3 {} vs {}",
        c.no3_mg_l,
        f.no3_mg_l
    );
    // A change of 1e-6 at the start moves it by 0.001 mg/L, as an animal then eats at another hour
    assert!(
        (c.po4_mg_l - f.po4_mg_l).abs() < 0.003,
        "PO4 {} vs {}",
        c.po4_mg_l,
        f.po4_mg_l
    );
    // It falls from 6.7 to under 1 mg/L in these three days, so what counts is the difference itself:
    // with hourly steps it is about 0.09 higher from then on, and by 0.01 more or less on another computer
    assert!(
        (c.plenum_o2_mg_l - f.plenum_o2_mg_l).abs() < 0.15,
        "plenum O2 {} vs {}",
        c.plenum_o2_mg_l,
        f.plenum_o2_mg_l
    );
}

/// Alkalinity only changes with the ions that carry it (Wolf-Gladrow et al. 2007): every process
/// that moves ammonium, nitrite, nitrate, calcium, magnesium or sulfide has to book its share, so
/// `TA - NH4 + NO2 + NO3 - 2 Ca - 2 Mg - 2 H2S` stays put whatever lives in the tank.
/// Phosphate is left out: what sticks to the sand is not followed, and it is a 16th of the rest.
#[test]
fn alkalinity_follows_the_charge_of_what_the_tank_takes_up_and_gives_back() {
    let mut w = fast_world();
    w.set_daily_feed_grams(0.5);
    w.set_stony_coral(reef_core::coral::StonySpecies::Stylophora, 1);
    w.set_mat_coral(MatSpecies::Xenia, 2);
    w.set_mat_coral(MatSpecies::Briareum, 1);
    w.set_mat_coral(MatSpecies::Zoanthus, 1);
    w.set_mat_coral(MatSpecies::Discosoma, 1);
    w.set_mat_coral(MatSpecies::Rhodactis, 1);
    w.set_mat_coral(MatSpecies::Ricordea, 1);
    let charge = |w: &ReefWorld| {
        [
            (SP_TA, 1.0),
            (SP_TAN, -1.0),
            (SP_NO2, 1.0),
            (SP_NO3, 1.0),
            (SP_CA, -2.0),
            (SP_MG, -2.0),
            (SP_H2S, -2.0),
        ]
        .map(|(sp, z)| z * w.total_species_mol(sp))
        .iter()
        .sum::<f64>()
    };
    let (before, fed) = (charge(&w), w.ecology.cumulative_feed_g);
    w.step_days(4.0);
    let fed_n = (w.ecology.cumulative_feed_g - fed) * w.ecology.detritus_params.mol_n_per_g as f64;
    let drift = charge(&w) - before;
    assert!(
        drift.abs() < 0.05 * fed_n,
        "{:.3} mmol of alkalinity from nowhere, {:.3} mmol N fed",
        drift * 1e3,
        fed_n * 1e3
    );
}

/// The part of the corals' mucus that sinks feeds the small animals of the sand, and ends up in the
/// porewater to the last atom.
#[test]
fn mucus_on_the_sand_feeds_its_small_animals_and_dissolves() {
    let run = |mucus: f64| {
        let mut w = fast_world();
        w.set_daily_feed_grams(0.0);
        w.ecology.infauna_density.fill(0.1);
        w.ecology.mucus_c_mol = mucus;
        w.step_seconds(3600.0);
        w
    };
    let (without, with) = (run(0.0), run(0.05));
    let gone = 0.05 - with.ecology.mucus_c_mol;
    assert!((gone / 0.05 - 0.068).abs() < 0.002, "{gone} mol in an hour");
    let carbon = |w: &ReefWorld| w.total_species_mol(SP_DOC) + w.total_species_mol(SP_DIC);
    let found = carbon(&with) - carbon(&without);
    assert!((found - gone).abs() < 0.03 * gone, "{found} of {gone} mol");
    let worms = |w: &ReefWorld| w.ecology.infauna_density.iter().sum::<f32>();
    assert!(worms(&with) > worms(&without));
}

/// Bacteria in open water burn what algae leak, but not what no bacteria can eat.
#[test]
fn bacteria_in_the_water_burn_dissolved_leftovers() {
    let mut w = fast_world();
    let mut rich = reef_core::snapshot::checkpoint_from_bytes(
        &reef_core::snapshot::checkpoint_to_bytes(&w).unwrap(),
    )
    .unwrap();
    let n = rich.flow.bulk_fluid_frac.len();
    for (doc, &ff) in rich.bulk_chem.conc[SP_DOC * n..][..n]
        .iter_mut()
        .zip(&rich.flow.bulk_fluid_frac)
    {
        if ff > MIN_FLUID_FRAC {
            *doc += 0.4;
        }
    }
    let total = |w: &ReefWorld, sp| w.total_species_mol(sp);
    let more = |rich: &ReefWorld, w: &ReefWorld, sp| total(rich, sp) - total(w, sp);
    let given = more(&rich, &w, SP_DOC);
    w.step_days(1.0);
    rich.step_days(1.0);
    let left = more(&rich, &w, SP_DOC) / given;
    assert!((0.6..0.84).contains(&left), "{left} left after a day");
    let carbon = more(&rich, &w, SP_DOC) + more(&rich, &w, SP_DIC);
    assert!(more(&rich, &w, SP_DIC) > 0.0 && carbon < 1.01 * given);
}
