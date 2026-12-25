//! The flow follows corals that grow and sand that moves: through and around branches, on a thread
//! of its own, and the same way after a save.

use std::time::{Duration, Instant};

use reef_core::coral::StonySpecies;
use reef_core::mat_coral::MatSpecies;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::stock::Kind;
use reef_core::worker::{Job, JobKind, SimSession, Tweak};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig, WaterShape};
use reef_kernels::chem::N_SPECIES;
use reef_kernels::CellKind;

fn quick() -> (FlowSolveOptions, LightSolveOptions) {
    (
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

/// Without other animals and plants.
fn quiet_config() -> TankConfig {
    let mut cfg = TankConfig::default();
    cfg.macroalga.sargassum = false;
    cfg.corals.fragment_m = 0.07;
    cfg
}

fn world() -> ReefWorld {
    let (flow, light) = quick();
    ReefWorld::build(quiet_config(), flow, light)
}

fn hours(w: &mut ReefWorld, n: usize) {
    for _ in 0..n {
        w.step_seconds(3600.0);
    }
}

#[test]
fn water_slows_inside_a_coral_and_the_flow_takes_over_after_a_day() {
    let mut w = world();
    hours(&mut w, 2);
    assert!(!w.upkeep.is_solving(), "nothing has changed yet");
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    let bare = w.flow.clone();
    hours(&mut w, 1);
    assert!(w.upkeep.is_solving());
    hours(&mut w, 10);
    // However fast it was solved, it waits for its time
    assert_eq!(w.flow.vel_x, bare.vel_x);

    let mut resumed = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert!(resumed.upkeep.is_solving());
    hours(&mut w, 16);
    hours(&mut resumed, 16);
    assert_eq!(w.upkeep.revision, 1);
    assert_eq!(resumed.flow.vel_x, w.flow.vel_x);
    assert_eq!(resumed.bulk_chem.conc, w.bulk_chem.conc);
    assert_eq!(resumed.upkeep.shape(), w.upkeep.shape());

    let cells: Vec<usize> = (w.upkeep.shape().canopy.iter())
        .filter(|(_, d)| d.b.iter().sum::<f32>() > 30.0)
        .map(|(i, _)| *i as usize)
        .filter(|&i| w.flow.cell_kind[i] == CellKind::Fluid as u8)
        .collect();
    assert!(cells.len() > 20, "{} cells", cells.len());
    let inside = |v: &[f32]| cells.iter().map(|&i| v[i]).sum::<f32>() / cells.len() as f32;
    let (before, after) = (inside(&bare.vel_mag), inside(&w.flow.vel_mag));
    // It seeps through still
    assert!(
        after < 0.75 * before && after > 0.05 * before,
        "{before} to {after}"
    );
    assert!(w.flow.mass_drift_rel < 0.01);
    assert!(w.flow.bulk_flux_divergence_rel < 1e-6);
    // No water went away: branches do not close cells
    assert_eq!(w.flow.bulk_fluid_frac, bare.bulk_fluid_frac);

    // Taken out again, and the water flows as before
    w.set_stony_coral(StonySpecies::Stylophora, 0);
    hours(&mut w, 26);
    assert_eq!(w.upkeep.shape(), &WaterShape::default());
    assert!(inside(&w.flow.vel_mag) > 0.8 * before);
}

#[test]
fn a_dug_pit_fills_with_water_and_keeps_what_is_dissolved() {
    let mut w = world();
    // Open sand far from rock and glass
    let c = (0..w.sand.len())
        .filter(|&c| w.sand.open[c])
        .max_by_key(|&c| {
            let [x, z] = w.sand.cell_xz(c % w.sand.nx, c / w.sand.nx);
            let wall = x.min(0.6 - x).min(z).min(0.4 - z);
            let rock = w.baked.field.eval_rock_sdf([x, w.sand.h[c] + 0.01, z]);
            (1e4 * wall.min(rock)) as i32
        })
        .unwrap();
    let [x, z] = w.sand.cell_xz(c % w.sand.nx, c / w.sand.nx);
    hours(&mut w, 1);
    w.sand.excavate([x, z], 0.04, 0.03, [0.08, 0.0]);
    let was_open = w.flow.bulk_fluid_frac.clone();
    // The look at the end of the first day starts it, the end of the second takes it
    while w.upkeep.revision == 0 {
        assert!(w.sim_days() < 3.0, "the flow did not follow");
        let before: Vec<f64> = (0..N_SPECIES).map(|sp| w.total_species_mol(sp)).collect();
        let mut stepped = w.clone();
        stepped.step_seconds(1.0);
        if stepped.upkeep.revision > 0 {
            // One second of life changes next to nothing
            for (sp, was) in before.iter().enumerate() {
                let is = stepped.total_species_mol(sp);
                assert!(
                    (is - was).abs() < 1e-3 * was.abs() + 1e-9,
                    "{sp}: {was} to {is}"
                );
            }
        }
        hours(&mut w, 1);
    }
    let shape = w.upkeep.shape();
    let lowest = shape.sand.iter().copied().fold(0.0, f32::min);
    assert!(lowest < -0.008, "{lowest}");
    assert_ne!(w.flow.bulk_fluid_frac, was_open);
    // Every patch gives to a cell that holds water, as far as it did before
    for (i, &cell) in w.baked.patches.bulk_cell_idx.iter().enumerate() {
        let cell = cell as usize;
        assert!(
            w.flow.bulk_fluid_frac[cell] > 0.0 || was_open[cell] <= 0.0,
            "patch {i}"
        );
    }
    let resumed = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(
        resumed.baked.patches.bulk_cell_idx,
        w.baked.patches.bulk_cell_idx
    );
    assert_eq!(resumed.sand.bed_shear_pa(c), w.sand.bed_shear_pa(c));
}

#[test]
fn the_viewer_gets_the_new_flow_without_asking_or_waiting() {
    let (flow_opts, light_opts) = quick();
    let mut s = SimSession::new();
    s.submit(Job::Build {
        config: Box::new(quiet_config()),
        flow_opts,
        light_opts,
        start_hour_of_day: 12.0,
        riders: Vec::new(),
    });
    s.wait_idle().unwrap();
    s.tweak(Tweak::Stock(Kind::Stony(StonySpecies::Stylophora), 1));
    let snails = s.view.as_ref().unwrap().ecology.snails.clone();
    let start = Instant::now();
    loop {
        assert!(!s.is_busy(), "no job is running");
        if let Some(e) = s.poll().unwrap() {
            assert_eq!(e.kind, JobKind::FlowFollowed);
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(300));
        std::thread::sleep(Duration::from_millis(5));
    }
    let view = s.view.as_ref().unwrap();
    assert_eq!(view.upkeep.revision, 1);
    assert_eq!(view.corals.colonies.len(), 1);
    assert!(!view.upkeep.shape().canopy.is_empty());
    assert_eq!(view.ecology.snails.len(), snails.len());
    // Jobs go on as before
    s.submit(Job::AdvanceDays(0.1));
    let events = s.wait_idle().unwrap();
    assert_eq!(events.last().unwrap().kind, JobKind::AdvancedDays);
}

/// A large leather coral slows the water in and under its crown; one of a few centimetres does not
/// count, nor do the thin mat corals.
#[test]
fn a_big_leather_coral_turns_the_water() {
    let mut w = world();
    w.set_mat_coral(MatSpecies::Xenia, 2);
    hours(&mut w, 1);
    assert!(!w.upkeep.is_solving(), "Xenia is not in the way");
    w.config.mat_corals.leather_m = 0.12;
    w.set_mat_coral(MatSpecies::Sarcophyton, 1);
    let bare = w.flow.clone();
    hours(&mut w, 1);
    assert!(w.upkeep.is_solving());
    hours(&mut w, 26);
    assert_eq!(w.upkeep.revision, 1);
    let cells: Vec<usize> = (w.upkeep.shape().canopy.iter())
        .filter(|(_, d)| d.b.iter().sum::<f32>() > 30.0)
        .map(|(i, _)| *i as usize)
        .filter(|&i| w.flow.cell_kind[i] == CellKind::Fluid as u8)
        .collect();
    assert!(cells.len() > 40, "{} cells", cells.len());
    let inside = |v: &[f32]| cells.iter().map(|&i| v[i]).sum::<f32>() / cells.len() as f32;
    let (before, after) = (inside(&bare.vel_mag), inside(&w.flow.vel_mag));
    println!("{before} {after} m/s in {} cells", cells.len());
    assert!(
        (0.02 * before..0.7 * before).contains(&after),
        "{before} {after}"
    );
    // Taken out, the water comes back
    w.set_mat_coral(MatSpecies::Sarcophyton, 0);
    hours(&mut w, 1);
    assert!(w.upkeep.is_solving());
}
