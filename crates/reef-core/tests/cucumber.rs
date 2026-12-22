//! Black sea cucumbers: sand and atoms kept, clean tracks, slow growth, shrinking when hungry.

use reef_core::cucumber::SandFlat;
use reef_core::macroalga::Cnp;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::ALGAE_DIATOM;
use reef_kernels::PatchMaterial;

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

fn sand_patches(w: &ReefWorld) -> Vec<usize> {
    let m = &w.baked.patches.material;
    (0..m.len())
        .filter(|&i| PatchMaterial::from_u8(m[i]) == PatchMaterial::SandTop)
        .collect()
}

/// Step only the cucumbers, with `detritus` (g/m^2) raining on the sand every hour; returns what
/// they gave to the water, per species (mol).
fn feed(w: &mut ReefWorld, hours: usize, detritus: f32) -> [f64; N_SPECIES] {
    let nb = w.baked.bulk_dims.len();
    let sand = sand_patches(w);
    let mut given = [0.0; N_SPECIES];
    for h in 0..hours {
        for &i in &sand {
            w.ecology.detritus_g_m2[i] += detritus;
        }
        let mut flux = vec![0.0; N_SPECIES * nb];
        w.cucumbers.step(
            &mut SandFlat {
                baked: &w.baked,
                bed: &w.config.bed,
                chem: &w.bulk_chem,
                temp_c: &w.thermal.temp_c,
                sand: &mut w.sand,
                sand_chem: &mut w.sand_chem,
                ecology: &mut w.ecology,
                macroalga: &mut w.macroalga,
            },
            h as f32 / 24.0,
            3600.0,
            &mut flux,
        );
        for (sp, g) in given.iter_mut().enumerate() {
            *g += flux[sp * nb..(sp + 1) * nb]
                .iter()
                .map(|f| *f as f64)
                .sum::<f64>();
        }
    }
    given
}

/// Carbon, nitrogen and phosphorus in detritus and films on and in the sand (mol).
fn food(w: &ReefWorld) -> Cnp {
    let e = &w.ecology;
    let n = e.n_patches;
    let mut detritus: f64 = w
        .sand_chem
        .buried_detritus_g
        .iter()
        .map(|g| *g as f64)
        .sum();
    let mut film = 0.0;
    for i in 0..n {
        let a = w.baked.patches.area_m2[i] as f64;
        detritus += e.detritus_g_m2[i] as f64 * a;
        film += (e.algae_cover[i] * 1.8 + e.algae_cover[2 * n + i] * 4.2) as f64 * a;
    }
    let p = e.detritus_params;
    Cnp {
        c: (detritus + film) * p.mol_c_per_g as f64,
        n: (detritus + 0.7 * film) * p.mol_n_per_g as f64,
        p: (detritus + 0.7 * film) * p.mol_p_per_g as f64,
    }
}

fn all_sand(w: &ReefWorld) -> [f64; 2] {
    let held = w.cucumbers.sand_m3();
    [
        w.sand.total_volume_m3() + held[0],
        w.sand.total_fines_m3() + held[1],
    ]
}

#[test]
fn a_cucumber_moves_sand_and_loses_none_of_it_nor_any_atoms() {
    let mut w = fast_world();
    for i in sand_patches(&w) {
        w.ecology.algae_cover[ALGAE_DIATOM * w.ecology.n_patches + i] = 0.4;
        w.ecology.detritus_g_m2[i] = 0.5;
    }
    w.set_cucumbers(1);
    let start = w.cucumbers.cucumbers[0].clone();
    assert!((start.length_m() - 0.08).abs() < 1e-4);
    assert!((18.0..24.0).contains(&start.fresh_g()));
    let (sand, before) = (all_sand(&w), food(&w));
    let (held, litter) = (w.cucumbers.total(), w.macroalga.litter);
    let surface = w.sand.h.clone();

    let days = 10;
    let water = feed(&mut w, 24 * days, 0.0);
    let t = w.cucumbers.telemetry(w.sand.porosity);
    let g_day = t.sand_kg * 1000.0 / days as f32;
    assert!((17.0..26.0).contains(&g_day), "{g_day} g of sand per day");
    assert!((300..500).contains(&t.pellets), "{} pellets", t.pellets);
    let turned = (0..surface.len())
        .filter(|&c| (surface[c] - w.sand.h[c]).abs() > 1e-4)
        .count();
    assert!(turned * 5 > surface.len(), "{turned} cells touched");

    let now = all_sand(&w);
    for k in 0..2 {
        // Against what went through the gut, not the whole bed
        assert!(
            (now[k] - sand[k]).abs() < 0.02 * w.cucumbers.sand_eaten_m3,
            "sand {sand:?} -> {now:?}"
        );
    }

    let after = food(&w);
    let holds = w.cucumbers.total();
    let l = w.macroalga.litter;
    let dissolved = w.cucumbers.dissolved_mol;
    for (what, eaten, held, out) in [
        (
            "C",
            before.c - after.c,
            holds.c - held.c,
            water[SP_DIC] - dissolved + l.c - litter.c,
        ),
        (
            "N",
            before.n - after.n,
            holds.n - held.n,
            water[SP_TAN] + l.n - litter.n,
        ),
        (
            "P",
            before.p - after.p,
            holds.p - held.p,
            water[SP_PO4] + l.p - litter.p,
        ),
    ] {
        assert!(eaten > 0.0);
        assert!(
            (eaten - held - out).abs() < 5e-3 * w.cucumbers.eaten.c.min(eaten.abs().max(1e-5)),
            "{what}: food lost {eaten:.3e}, holds {held:.3e}, gave {out:.3e}"
        );
    }
    // The gut dissolves aragonite: one calcium and two alkalinity each
    assert!(dissolved > 0.0 && (water[SP_CA] - dissolved).abs() < 1e-3 * dissolved);
    let ta = water[SP_TAN] - water[SP_PO4] + 2.0 * dissolved;
    assert!((water[SP_TA] - ta).abs() < 1e-2 * ta);
    assert!((water[SP_O2] + water[SP_DIC] - dissolved).abs() < 1e-3 * water[SP_DIC]);
}

#[test]
fn it_stays_on_open_sand_and_leaves_a_clean_track() {
    let mut w = fast_world();
    w.set_cucumbers(2);
    let radius = 0.01;
    let (lx, lz) = (w.baked.field.tank.length_x, w.baked.field.tank.depth_z);
    let mut seen = vec![false; w.sand.len()];
    for _ in 0..24 * 6 {
        feed(&mut w, 1, 0.002);
        for c in &w.cucumbers.cucumbers {
            for q in &c.path {
                assert!(
                    q[0] >= radius && q[0] <= lx - radius && q[1] >= radius && q[1] <= lz - radius
                );
                let y = w.sand.height_at(q[0], q[1]) + radius;
                let rock = w.baked.field.eval_rock_sdf([q[0], y, q[1]]);
                assert!(rock > 0.4 * radius, "body {rock} m from rock at {q:?}");
            }
            let (i, k) = w.sand.cell_at(c.head()[0], c.head()[1]);
            seen[i + w.sand.nx * k] = true;
            assert!(w.sand.fresh_at(c.head()[0], c.head()[1]) > 0.1);
        }
    }
    let places = seen.iter().filter(|s| **s).count();
    assert!(places > 150, "only {places} different places in 6 days");
    let walked = w.cucumbers.cucumbers[0].walked_m;
    assert!((6.0..16.0).contains(&walked), "{walked} m");
}

#[test]
fn it_grows_slowly_when_fed_and_shrinks_when_hungry() {
    let mut w = fast_world();
    w.set_cucumbers(1);
    // Plenty: half a gram of detritus per square metre and day
    feed(&mut w, 24 * 40, 0.5 / 24.0 * 2.0);
    let fed = w.cucumbers.telemetry(0.42);
    assert!(
        (8.1..8.6).contains(&fed.length_cm),
        "{} cm after 40 good days",
        fed.length_cm
    );
    for i in 0..w.ecology.n_patches {
        w.ecology.detritus_g_m2[i] = 0.0;
        w.ecology.algae_cover[i] = 0.0;
        w.ecology.algae_cover[2 * w.ecology.n_patches + i] = 0.0;
    }
    w.sand_chem.buried_detritus_g.fill(0.0);
    feed(&mut w, 24 * 60, 0.0);
    let t = w.cucumbers.telemetry(0.42);
    assert_eq!(t.alive, 1);
    assert!(
        (0.6..0.97).contains(&t.condition),
        "{} of its weight after 60 days on nothing",
        t.condition
    );
}

#[test]
fn cucumbers_are_saved_and_taken_out() {
    let mut w = fast_world();
    w.set_cucumbers(2);
    w.step_days(0.5);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.cucumbers.cucumbers.len(), 2);
    w.step_days(0.5);
    back.step_days(0.5);
    assert_eq!(
        back.cucumbers.cucumbers[1].path,
        w.cucumbers.cucumbers[1].path
    );
    assert_eq!(back.cucumbers.pellets, w.cucumbers.pellets);
    assert_eq!(back.sand.h, w.sand.h);
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);

    let (sand, held) = (all_sand(&w), w.cucumbers.total());
    w.set_cucumbers(0);
    assert!((w.cucumbers.exported.n - held.n).abs() < 1e-12);
    let now = all_sand(&w);
    assert!((now[0] - sand[0]).abs() < 1e-3 * sand[0]);
    // Their pellets outlast them for a while
    assert!(!w.cucumbers.pellets.is_empty());
    w.step_days(2.5);
    assert!(w.cucumbers.pellets.is_empty());
}
