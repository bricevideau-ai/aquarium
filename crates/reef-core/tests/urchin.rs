//! Collector urchins: bare trails, closed budgets, growth and starvation.

use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_MG, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::PatchMaterial;

use reef_core::matter::Cnp;
use reef_core::urchin::{Pasture, UrchinSpecies};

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

/// Every rock and glass patch covered with half coralline, half algae.
fn overgrow(w: &mut ReefWorld) {
    let n = w.baked.patches.len();
    for i in 0..n {
        if PatchMaterial::from_u8(w.baked.patches.material[i]) == PatchMaterial::SandTop {
            continue;
        }
        for m in 0..3 {
            w.cca.cover[m * n + i] = 0.2;
        }
        w.cca.total_cover[i] = 0.6;
        for (a, c) in [0.1, 0.2, 0.0].into_iter().enumerate() {
            w.ecology.algae_cover[a * n + i] = c;
        }
        w.ecology.algae_total[i] = 0.3;
    }
}

/// Step only the urchins, by 12 hours of light and 12 of darkness in turn; returns what they gave to the water, per
/// species (mol).
fn graze(w: &mut ReefWorld, hours: usize) -> [f64; N_SPECIES] {
    graze_in(w, hours, |h| if h % 24 < 12 { 1.0 } else { 0.0 })
}

/// The same in the dark.
fn dark(w: &mut ReefWorld, hours: usize) {
    graze_in(w, hours, |_| 0.0);
}

fn graze_in(w: &mut ReefWorld, hours: usize, light: fn(usize) -> f32) -> [f64; N_SPECIES] {
    let nb = w.baked.bulk_dims.len();
    let mut given = [0.0; N_SPECIES];
    for h in 0..hours {
        let mut flux = vec![0.0; N_SPECIES * nb];
        w.urchins.step(
            &mut Pasture {
                baked: &w.baked,
                light: &w.light,
                chem: &w.bulk_chem,
                temp_c: &w.thermal.temp_c,
                macroalga: &mut w.macroalga,
                cca: &mut w.cca,
                ecology: &mut w.ecology,
                mat_corals: &mut w.mat_corals,
            },
            h as f32 / 24.0,
            light(h),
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

fn detritus_g(w: &ReefWorld) -> f64 {
    (0..w.baked.patches.len())
        .map(|i| (w.ecology.detritus_g_m2[i] * w.baked.patches.area_m2[i]) as f64)
        .sum()
}

#[test]
fn an_urchin_leaves_a_bare_trail_and_loses_no_atoms() {
    let mut w = fast_world();
    overgrow(&mut w);
    w.set_urchins(UrchinSpecies::Tripneustes, 1);
    let start = w.urchins.urchins[0].clone();
    let n = w.baked.patches.len();
    let crust = w.cca.total_cover.clone();
    let held = w.urchins.total();
    let (litter, dirt) = (w.macroalga.litter, detritus_g(&w));

    let water = graze(&mut w, 24 * 20);
    let u = &w.urchins.urchins[0];
    assert!(u.condition() > 0.8, "condition {}", u.condition());
    let mm = (u.diameter_m - start.diameter_m) * 1000.0;
    assert!((3.0..9.0).contains(&mm), "grew {mm} mm in 20 days");

    // Along its latest path hardly anything is left, a hand's breadth away all of it
    let p = &w.baked.patches;
    let near = |i: usize, r: f32| {
        w.urchins.trail.iter().any(|t| {
            let d = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            (0..3)
                .map(|k| (d[k] - t.pos[k]).powi(2))
                .sum::<f32>()
                .sqrt()
                < r
        })
    };
    assert!(w.urchins.trail.len() > 20);
    let on: Vec<f32> = (0..n)
        .filter(|&i| crust[i] > 0.0 && near(i, 0.0015))
        .map(|i| w.cca.total_cover[i] + w.ecology.algae_total[i])
        .collect();
    let mean = on.iter().sum::<f32>() / on.len() as f32;
    assert!(mean < 0.3, "trail still covered {mean}");
    let off = (0..n)
        .filter(|&i| crust[i] > 0.0 && !near(i, 0.04))
        .collect::<Vec<_>>();
    assert!(off.iter().all(|&i| w.cca.total_cover[i] == crust[i]));

    // Eaten = held + excreted + feces + litter
    let e = w.urchins.eaten;
    let now = w.urchins.total();
    let dp = w.ecology.detritus_params;
    let dirt = detritus_g(&w) - dirt;
    let skeleton = w.urchins.urchins[0].skeleton_mol - start.skeleton_mol;
    let out = Cnp {
        c: water[SP_DIC] + skeleton + dirt * dp.mol_c_per_g as f64 + w.macroalga.litter.c
            - litter.c,
        n: water[SP_TAN] + dirt * dp.mol_n_per_g as f64 + w.macroalga.litter.n - litter.n,
        p: water[SP_PO4] + dirt * dp.mol_p_per_g as f64 + w.macroalga.litter.p - litter.p,
    };
    for (what, eaten, held, out) in [
        ("C", e.c, now.c - held.c, out.c),
        ("N", e.n, now.n - held.n, out.n),
        ("P", e.p, now.p - held.p, out.p),
    ] {
        assert!(
            (eaten - held - out).abs() < 2e-3 * eaten,
            "{what}: ate {eaten:.3e}, holds {held:.3e}, gave {out:.3e}"
        );
    }
    // Its skeleton comes out of the water's calcium, magnesium and alkalinity
    assert!((water[SP_CA] + water[SP_MG] + skeleton).abs() < 1e-3 * skeleton);
    let ta = water[SP_TAN] - water[SP_PO4] - 2.0 * skeleton;
    assert!((water[SP_TA] - ta).abs() < 1e-3 * skeleton);
}

#[test]
fn an_urchin_eats_a_young_plant_and_starves_in_a_bare_tank() {
    let mut w = fast_world();
    let n = w.baked.patches.len();
    w.cca.cover.iter_mut().for_each(|c| *c = 0.0);
    w.cca.total_cover[..n].fill(0.0);
    w.ecology.algae_cover.iter_mut().for_each(|c| *c = 0.0);
    w.ecology.algae_total[..n].fill(0.0);
    w.set_urchins(UrchinSpecies::Tripneustes, 2);
    let water = graze(&mut w, 24 * 20);
    assert!(w.urchins.browsed_g > 0.05, "ate {}", w.urchins.browsed_g);
    assert!(water[SP_TAN] > 0.0);
    let fed = w.urchins.telemetry(UrchinSpecies::Tripneustes);
    graze(&mut w, 24 * 150);
    let t = w.urchins.telemetry(UrchinSpecies::Tripneustes);
    assert!(
        t.alive == 0 || t.condition < 0.8 * fed.condition,
        "lives on nothing: {t:?}"
    );
    assert!(w.urchins.starved > 0);
}

#[test]
fn urchins_are_saved_and_taken_out() {
    let mut w = fast_world();
    w.set_urchins(UrchinSpecies::Tripneustes, 2);
    w.step_days(0.5);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.urchins.urchins.len(), 2);
    w.step_days(0.5);
    back.step_days(0.5);
    assert_eq!(back.urchins.urchins[1].pos, w.urchins.urchins[1].pos);
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);
    let held = w.urchins.total();
    w.set_urchins(UrchinSpecies::Tripneustes, 0);
    assert!((w.urchins.exported.n - held.n).abs() < 1e-12);
    w.step_seconds(3600.0);
    assert!(w.urchins.trail.is_empty());
}

/// In real time the viewer walks them a fraction of a millimetre per second, and the simulation
/// takes over from there.
#[test]
fn urchins_glide_in_real_time() {
    let mut w = fast_world();
    w.set_urchins(UrchinSpecies::Tripneustes, 1);
    w.step_seconds(3600.0);
    let mut view = w.clone();
    let mut last = view.urchins.urchins[0].pos;
    let mut walked = 0.0;
    for _ in 0..20 * 120 {
        view.advance_snails_visual(0.05);
        let u = &view.urchins.urchins[0];
        let d: f32 = (0..3).map(|k| (u.pos[k] - last[k]).powi(2)).sum();
        assert!(d.sqrt() < 0.001, "jumped {} m", d.sqrt());
        let up: f32 = u.normal.iter().map(|x| x * x).sum();
        assert!((up - 1.0).abs() < 1e-3);
        walked += d.sqrt();
        last = u.pos;
    }
    assert!(
        (0.005..0.08).contains(&walked),
        "walked {walked} m in 2 min"
    );
    w.urchins.adopt_motion(&view.urchins.urchins);
    assert_eq!(w.urchins.urchins[0].pos, last);
    w.step_seconds(60.0);
    assert!(w.urchins.telemetry(UrchinSpecies::Tripneustes).alive == 1);
}

/// Full-grown ones, too, find the coralline on the back glass when the rock is bare.
#[test]
fn a_large_urchin_climbs_the_glass() {
    let mut w = fast_world();
    overgrow(&mut w);
    let n = w.baked.patches.len();
    let glass: Vec<bool> = (0..n)
        .map(|i| PatchMaterial::from_u8(w.baked.patches.material[i]) == PatchMaterial::GlassBack)
        .collect();
    for i in (0..n).filter(|&i| !glass[i]) {
        w.cca.total_cover[i] = 0.0;
        for m in 0..3 {
            w.cca.cover[m * n + i] = 0.0;
            w.ecology.algae_cover[m * n + i] = 0.0;
        }
        w.ecology.algae_total[i] = 0.0;
    }
    w.set_sargassum(false);
    w.config.cleanup_crew.urchin_diameter_m = 0.045;
    w.set_urchins(UrchinSpecies::Tripneustes, 1);
    graze(&mut w, 24 * 15);
    let eaten = (0..n)
        .filter(|&i| glass[i] && w.cca.total_cover[i] < 0.3)
        .count();
    assert!(eaten > 20, "only {eaten} patches of glass grazed");
}

/// By day the long-spined urchin sits in a dark hole, at night it is about.
#[test]
fn a_long_spined_urchin_goes_out_at_night_and_is_home_by_day() {
    let mut w = fast_world();
    overgrow(&mut w);
    w.set_urchins(UrchinSpecies::Diadema, 1);
    graze(&mut w, 24);
    let (mut away, mut walked) = (0.0_f32, 0);
    for _ in 0..4 {
        graze(&mut w, 11);
        let u = &w.urchins.urchins[0];
        let hole = u.home.expect("a hole");
        assert_eq!(u.patch_idx, hole, "not home at noon");
        // Darker than most places
        let par = &w.light.peak_patch_par;
        let darker = par.iter().filter(|p| **p < par[hole]).count();
        assert!(darker < par.len() / 2, "home is a light place");
        let p = &w.baked.patches;
        let home = [p.pos_x[hole], p.pos_y[hole], p.pos_z[hole]];
        dark(&mut w, 10);
        let u = &w.urchins.urchins[0];
        let far = (0..3)
            .map(|k| (u.pos[k] - home[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        away = away.max(far);
        walked += (u.patch_idx != hole) as usize;
    }
    assert!(walked >= 3 && away > 0.05, "{walked} nights, {away} m");
    let u = &w.urchins.urchins[0];
    assert!(u.condition() > 0.8, "condition {}", u.condition());

    // It is still one after a save
    let loaded = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    let l = &loaded.urchins.urchins[0];
    assert_eq!((l.species, l.home), (u.species, u.home));
}

/// It eats *Xenia* and nothing gets lost; a collector urchin leaves it alone.
#[test]
fn a_long_spined_urchin_eats_xenia() {
    let grown = |species| {
        let mut w = fast_world();
        w.set_mat_coral(reef_core::mat_coral::MatSpecies::Xenia, 4);
        w.set_urchins(species, 2);
        let polyps = |w: &ReefWorld| w.mat_corals.heads.iter().map(|h| h.polyps).sum::<f32>();
        let before = (polyps(&w), w.mat_corals.total(), w.urchins.eaten);
        for _ in 0..10 {
            graze(&mut w, 24);
        }
        let lost = before.1.c - w.mat_corals.total().c;
        assert!(lost >= 0.0 && lost <= w.urchins.eaten.c - before.2.c + 1e-12);
        polyps(&w) / before.0
    };
    assert_eq!(grown(UrchinSpecies::Tripneustes), 1.0);
    let left = grown(UrchinSpecies::Diadema);
    assert!(left < 0.7, "{left} of the Xenia left");
}

/// Both kinds eat a sheet of nori that they come across, and all of it goes into them.
#[test]
fn urchins_eat_nori() {
    for species in UrchinSpecies::ALL {
        let mut w = fast_world();
        w.set_sargassum(false);
        w.set_urchins(species, 1);
        let sheet = w.ecology.nori_patch(&w.baked).expect("a place for it");
        let u = &mut w.urchins.urchins[0];
        let p = &w.baked.patches;
        // On the pane below the sheet, with nothing else to eat
        let below = (0..p.len())
            .filter(|&i| p.material[i] == p.material[sheet])
            .min_by_key(|&i| {
                let (y, z) = (
                    p.pos_y[sheet] - 0.10 - p.pos_y[i],
                    p.pos_z[sheet] - p.pos_z[i],
                );
                (y.hypot(z) * 1e6) as u32
            })
            .expect("a pane");
        u.patch_idx = below;
        u.target_patch_idx = below;
        u.pos = [p.pos_x[below], p.pos_y[below], p.pos_z[below]];
        w.cca.total_cover.fill(0.0);
        w.cca.cover.fill(0.0);
        w.ecology.algae_cover.fill(0.0);
        let sheet_g = 0.5;
        w.ecology.life.nori_g = sheet_g;
        dark(&mut w, 24);
        let gone = sheet_g - w.ecology.life.nori_g;
        let carbon = (gone * w.ecology.detritus_params.mol_c_per_g) as f64;
        assert!(gone > 0.02, "{species:?} ate {gone} g");
        assert!((w.urchins.eaten.c / carbon - 1.0).abs() < 1e-3);
    }
}

/// Urchins keep out of the tentacles of a torch coral, and one that comes near makes its polyps draw in.
#[test]
fn an_urchin_and_a_torch_coral_keep_apart() {
    use reef_core::coral::StonySpecies;
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Torch, 2);
    w.set_urchins(UrchinSpecies::Diadema, 2);
    // It learns where the corals are in a full step
    w.step_seconds(3600.0);
    let crowns = w.corals.tentacles();
    assert!(!crowns.is_empty());
    let nearest = |w: &ReefWorld| {
        let gaps = w.urchins.urchins.iter().flat_map(|u| {
            let up = 0.4 * u.diameter_m;
            let at: [f32; 3] = std::array::from_fn(|k| u.pos[k] + up * u.normal[k]);
            crowns.iter().map(move |(c, r)| {
                let d = (0..3).map(|k| (at[k] - c[k]).powi(2)).sum::<f32>();
                d.sqrt() - r - 0.5 * u.diameter_m
            })
        });
        gaps.fold(f32::MAX, f32::min)
    };
    for _ in 0..24 * 6 {
        graze(&mut w, 12);
        dark(&mut w, 1);
        assert!(nearest(&w) > 0.0, "{} m into the crown", -nearest(&w));
    }

    let u = w.urchins.urchins[0].pos;
    let beside = |gap: f32| ([u[0] + 0.03 + gap, u[1], u[2]], 0.015);
    let calm = [0.0, 0.02, 0.05].map(|g| w.polyp_calm(beside(g)));
    assert!(
        calm[0] < 0.1 && calm[0] < calm[1] && calm[1] < calm[2],
        "{calm:?}"
    );
}
