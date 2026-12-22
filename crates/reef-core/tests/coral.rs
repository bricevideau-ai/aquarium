//! *Stylophora*: atoms and charge kept, growth from what it calcifies, a colony that keeps clear of
//! itself, and what slows it down.

use reef_core::coral::{carbonate_response, ReefSite, BASE_THICK_M};
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_PO4, SP_TA, SP_TAN};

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

/// Step only the corals for `days`, 12 h of light a day, in water that stays as it is; `food` g of
/// particles drift in the tank. Returns what they gave to the water, per species (mol).
fn live(w: &mut ReefWorld, days: usize, food: f32) -> [f64; N_SPECIES] {
    let nb = w.baked.bulk_dims.len();
    let mut given = [0.0; N_SPECIES];
    for h in 0..24 * days {
        w.ecology.suspended_detritus_g = food;
        let mut flux = vec![0.0; N_SPECIES * nb];
        w.corals.step(
            &mut ReefSite {
                baked: &w.baked,
                flow: &w.flow,
                light: &w.light,
                chem: &w.bulk_chem,
                temp_c: &w.thermal.temp_c,
                salinity_ppt: w.thermal.current_salinity_ppt,
                light_mult: if h % 24 < 12 { 1.0 } else { 0.0 },
                ecology: &mut w.ecology,
                macroalga: &mut w.macroalga,
            },
            3600.0,
            &mut flux,
        );
        w.corals.settle(&mut [], &w.macroalga, nb);
        for (sp, g) in given.iter_mut().enumerate() {
            *g += flux[sp * nb..(sp + 1) * nb]
                .iter()
                .map(|f| *f as f64)
                .sum::<f64>();
        }
    }
    given
}

fn set(w: &mut ReefWorld, sp: usize, mol_m3: f32) {
    let nb = w.baked.bulk_dims.len();
    w.bulk_chem.conc[sp * nb..(sp + 1) * nb].fill(mol_m3);
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Skeleton volume from the branch geometry (m^3), leaving out what lies inside the forks.
fn volume(c: &reef_core::coral::Colony) -> f32 {
    let branches: f32 = c
        .branches
        .iter()
        .flat_map(|b| b.nodes.windows(2))
        .map(|w| {
            let r2 = (w[0].radius.powi(2) + w[0].radius * w[1].radius + w[1].radius.powi(2)) / 3.0;
            std::f32::consts::PI * r2 * dist(w[0].pos, w[1].pos)
        })
        .sum();
    branches + std::f32::consts::PI * c.base_m.powi(2) * BASE_THICK_M
}

#[test]
fn a_coral_keeps_atoms_and_charge() {
    let mut w = fast_world();
    w.set_corals(1);
    set(&mut w, SP_NO3, 0.01);
    set(&mut w, SP_TAN, 0.001);
    let held = w.corals.total();
    let detritus = |w: &ReefWorld| -> f64 {
        w.ecology
            .detritus_g_m2
            .iter()
            .zip(&w.baked.patches.area_m2)
            .map(|(g, a)| (g * a) as f64)
            .sum()
    };
    let floor = detritus(&w);
    let water = live(&mut w, 20, 0.01);
    let now = w.corals.total();
    let laid = w.corals.calcified_mol;
    let dropped = detritus(&w) - floor;
    let eaten = w.corals.eaten_g - dropped;
    let p = w.ecology.detritus_params;
    assert!(laid > 0.0 && eaten > 0.0);

    let c = eaten * p.mol_c_per_g as f64 - water[SP_DIC] - laid - water[SP_DOC];
    assert!((now.c - held.c - c).abs() < 0.01 * held.c, "C {c:.3e}");
    let n = eaten * p.mol_n_per_g as f64 - water[SP_TAN] - water[SP_NO3];
    assert!((now.n - held.n - n).abs() < 0.01 * held.n, "N {n:.3e}");
    let ph = eaten * p.mol_p_per_g as f64 - water[SP_PO4];
    assert!((now.p - held.p - ph).abs() < 0.01 * held.p, "P {ph:.3e}");
    // One calcium and two alkalinity for each aragonite; nutrients change alkalinity as well (the
    // last hour of that is still owed)
    assert!((water[SP_CA] + laid).abs() < 1e-3 * laid);
    let ta = -2.0 * laid + water[SP_TAN] - water[SP_NO3] - water[SP_PO4];
    assert!(
        (water[SP_TA] - ta).abs() < 0.005 * laid,
        "{} {ta}",
        water[SP_TA]
    );
}

#[test]
fn it_grows_a_round_branching_colony_that_never_touches_itself() {
    let mut w = fast_world();
    w.set_corals(1);
    let young = w.corals.telemetry();
    assert!(
        (3.3..4.2).contains(&young.height_cm),
        "{} cm",
        young.height_cm
    );
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    live(&mut w, 180, 0.02);
    let t = w.corals.telemetry();
    assert_eq!(t.alive, 1);
    // Tips of this species lengthen 15 to 35 mm a year
    let mm_year = (t.height_cm - young.height_cm) * 10.0 * 365.0 / 180.0;
    assert!((8.0..40.0).contains(&mm_year), "{mm_year} mm/year");
    assert!(t.branches > 2 * young.branches, "{} branches", t.branches);
    // Measured in the light: 1.5 to 3.5 mg/cm^2/day
    assert!((1.0..3.5).contains(&t.calcification), "{}", t.calcification);
    let c = &w.corals.colonies[0];
    let grams = volume(c) * 2.6e6;
    assert!(
        (grams / t.skeleton_g - 1.0).abs() < 0.12,
        "{grams} g drawn, {} g laid down",
        t.skeleton_g
    );
    for (i, a) in c.branches.iter().enumerate() {
        for n in &a.nodes {
            assert!(w.baked.field.sand_height(n.pos[0], n.pos[2]) < n.pos[1]);
        }
        let tip = a.tip();
        for (j, b) in c.branches.iter().enumerate() {
            // Joined branches share their first or last points
            if i == j || dist(a.nodes[0].pos, b.nodes[0].pos) < 0.016 {
                continue;
            }
            for n in &b.nodes {
                if dist(n.pos, a.nodes[0].pos) < 0.012 || dist(b.nodes[0].pos, tip.pos) < 0.012 {
                    continue;
                }
                let gap = dist(tip.pos, n.pos) - tip.radius - n.radius;
                assert!(gap > 0.0, "branches {i} and {j} overlap by {gap} m");
            }
        }
    }
}

#[test]
fn it_slows_down_in_poor_water_and_dies_in_the_dark() {
    assert!((carbonate_response(4.0, 1.9) - 1.0).abs() < 1e-3);
    assert!(carbonate_response(2.0, 1.9) < 0.97);
    assert!(carbonate_response(1.0, 1.9) < 0.6);

    let mut w = fast_world();
    w.set_corals(1);
    live(&mut w, 5, 0.01);
    let good = w.corals.calcified_mol;
    let mut w = fast_world();
    w.set_corals(1);
    // Half the alkalinity
    set(&mut w, SP_TA, 1.2);
    set(&mut w, SP_DIC, 1.1);
    live(&mut w, 5, 0.01);
    let poor = w.corals.calcified_mol;
    assert!(poor < 0.8 * good && poor > 0.0, "{poor} against {good}");

    // Too hot: it bleaches, and calcifies less
    let mut w = fast_world();
    w.set_corals(1);
    w.thermal.temp_c.fill(33.0);
    live(&mut w, 8, 0.01);
    let t = w.corals.telemetry();
    assert_eq!(t.alive, 1);
    assert!(
        t.symbionts < 0.45,
        "{} of its symbionts at 33 C",
        t.symbionts
    );

    w.light.bulk_peak_par.fill(0.0);
    let litter = w.macroalga.litter.c;
    live(&mut w, 200, 0.0);
    assert_eq!(w.corals.telemetry().alive, 0);
    assert!(w.macroalga.litter.c > litter);
    let grams = w.corals.telemetry().skeleton_g;
    assert!(grams > 1.0, "the skeleton stays");
}

#[test]
fn corals_are_saved_shade_the_rock_and_are_taken_out() {
    let mut w = fast_world();
    w.set_corals(2);
    assert_eq!(w.corals.colonies.len(), 2);
    let on = w.corals.blocked.iter().filter(|b| **b).count();
    assert!(on > 0, "nothing stands on the rock");
    assert!(w.corals.patch_light.iter().any(|l| *l < 0.6));
    w.step_days(1.0);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.corals.colonies.len(), 2);
    w.step_days(1.0);
    back.step_days(1.0);
    assert_eq!(back.corals.calcified_mol, w.corals.calcified_mol);
    assert_eq!(
        back.corals.colonies[1].size_m(),
        w.corals.colonies[1].size_m()
    );
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);
    assert_eq!(
        back.ecology.snails.iter().map(|s| s.patch_idx).max(),
        w.ecology.snails.iter().map(|s| s.patch_idx).max()
    );

    let held = w.corals.total();
    w.set_corals(0);
    assert!((w.corals.exported.n - held.n).abs() < 1e-15);
    assert!(w.corals.blocked.is_empty());
}
