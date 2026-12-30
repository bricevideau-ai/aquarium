//! *Stylophora*: atoms and charge kept, growth from what it calcifies, a colony that keeps clear of
//! itself, and what slows it down.

use reef_core::coral::{carbonate_response, Colony, Node, ReefSite, StonySpecies};
use reef_core::coral_dome;
use reef_core::coral_tubes::{heads, with_polyp};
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
                photoperiod: &w.config.light.photoperiod,
                ecology: &mut w.ecology,
                macroalga: &mut w.macroalga,
            },
            3600.0,
            &mut flux,
        );
        w.corals.settle(&mut [], |_| [0.0; 3], nb);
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

/// Water that passes everything at `speed` (m/s).
fn stream(w: &mut ReefWorld, speed: f32) {
    w.flow.vel_mag.fill(speed);
    w.flow.tke_m2s2.fill(0.0);
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn a_coral_keeps_atoms_and_charge() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Stylophora, 1);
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
    // Half of the solid mucus floats up; it may eat of the half that drifts off
    let mucus = 2.0 * w.ecology.film_g as f64;
    assert!(mucus > 0.0);
    let eaten = w.corals.eaten_g - dropped - mucus;
    let p = w.ecology.detritus_params;
    assert!(laid > 0.0 && eaten > 0.0);

    let c =
        eaten * p.mol_c_per_g as f64 - water[SP_DIC] - laid - water[SP_DOC] - w.ecology.mucus_c_mol;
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
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    let young = w.corals.telemetry(StonySpecies::Stylophora);
    assert!(
        (3.3..4.2).contains(&young.height_cm),
        "{} cm",
        young.height_cm
    );
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    live(&mut w, 180, 0.02);
    let t = w.corals.telemetry(StonySpecies::Stylophora);
    assert_eq!(t.alive, 1);
    // Tips of this species lengthen 15 to 35 mm a year
    let mm_year =
        (t.height_cm - young.height_cm) * 10.0 * reef_kernels::units::DAYS_PER_YEAR / 180.0;
    assert!((8.0..40.0).contains(&mm_year), "{mm_year} mm/year");
    assert!(t.branches > 2 * young.branches, "{} branches", t.branches);
    // Measured in the light: 1.5 to 3.5 mg/cm^2/day
    assert!((1.0..3.5).contains(&t.calcification), "{}", t.calcification);
    let c = &w.corals.colonies[0];
    let grams = c.volume_m3() * 2.6e6;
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
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    live(&mut w, 5, 0.01);
    let good = w.corals.calcified_mol;
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    // Half the alkalinity
    set(&mut w, SP_TA, 1.2);
    set(&mut w, SP_DIC, 1.1);
    live(&mut w, 5, 0.01);
    let poor = w.corals.calcified_mol;
    assert!(poor < 0.8 * good && poor > 0.0, "{poor} against {good}");

    // Too hot: it bleaches, and calcifies less
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    w.thermal.temp_c.fill(33.0);
    live(&mut w, 8, 0.01);
    let t = w.corals.telemetry(StonySpecies::Stylophora);
    assert_eq!(t.alive, 1);
    assert!(
        t.symbionts < 0.45,
        "{} of its symbionts at 33 C",
        t.symbionts
    );

    w.light.bulk_peak_par.fill(0.0);
    live(&mut w, 200, 0.0);
    assert_eq!(w.corals.telemetry(StonySpecies::Stylophora).alive, 0);
    assert!(!w.corals.fallen.is_empty());
    let grams = w.corals.telemetry(StonySpecies::Stylophora).skeleton_g;
    assert!(grams > 1.0, "the skeleton stays");
}

#[test]
fn stony_corals_want_a_current_but_not_a_jet() {
    // Lime laid down in 60 days at 1, 20 and 55 cm/s
    for (species, calm_share) in [
        (StonySpecies::Stylophora, 0.67..0.85),
        (StonySpecies::Seriatopora, 0.67..0.85),
        (StonySpecies::Montipora, 0.42..0.65),
    ] {
        let [calm, fair, harsh] = [0.01, 0.20, 0.55].map(|speed| {
            let mut w = fast_world();
            w.set_stony_coral(species, 1);
            set(&mut w, SP_NO3, 0.02);
            set(&mut w, SP_PO4, 0.0005);
            stream(&mut w, speed);
            live(&mut w, 60, 0.02);
            let t = w.corals.telemetry(species);
            println!("{species:?} {speed} m/s: {t:?}");
            assert!(t.alive == 1 && t.condition > 0.5);
            w.corals.calcified_mol as f32
        });
        assert!(calm_share.contains(&(calm / fair)), "{}", calm / fair);
        assert!(harsh < 0.6 * fair, "{}", harsh / fair);
    }
}

#[test]
fn corals_are_saved_shade_the_rock_and_are_taken_out() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Stylophora, 2);
    assert_eq!(w.corals.colonies.len(), 2);
    let on = w.corals.blocked.iter().filter(|b| **b).count();
    assert!(on > 0, "nothing stands on the rock");
    assert!(w.corals.patch_light.iter().any(|l| *l < 0.6));
    let foot = w.corals.patch_light.iter().filter(|l| **l == 0.0).count();
    assert!(foot > 0, "light under the foot of a coral");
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
    w.set_stony_coral(StonySpecies::Stylophora, 0);
    assert!((w.corals.exported.n - held.n).abs() < 1e-15);
    assert!(w.corals.blocked.is_empty());
}

#[test]
fn hystrix_grows_thin_tapering_branches() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Seriatopora, 1);
    let young = w.corals.telemetry(StonySpecies::Seriatopora);
    assert!((3.3..4.2).contains(&young.height_cm), "{young:?}");
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    live(&mut w, 180, 0.02);
    let t = w.corals.telemetry(StonySpecies::Seriatopora);
    assert_eq!(t.alive, 1);
    assert_eq!(w.corals.telemetry(StonySpecies::Stylophora).alive, 0);
    let mm_year =
        (t.height_cm - young.height_cm) * 10.0 * reef_kernels::units::DAYS_PER_YEAR / 180.0;
    println!("{young:?}\n{t:?}\n{mm_year} mm/year");
    assert!((10.0..60.0).contains(&mm_year), "{mm_year} mm/year");
    assert!(t.branches > 2 * young.branches, "{} branches", t.branches);
    let c = &w.corals.colonies[0];
    let grams = c.volume_m3() * 2.6e6;
    assert!(
        (grams / t.skeleton_g - 1.0).abs() < 0.12,
        "{grams} g drawn, {t:?}"
    );
    // Needles at the ends, 3 to 6 mm thick further down
    for b in c.branches.iter().filter(|b| b.growing) {
        assert!(b.tip().radius < 0.0010, "{}", b.tip().radius);
    }
    let thick = c.branches[0].nodes[2].radius;
    assert!((0.0015..0.0033).contains(&thick), "{thick}");
}

#[test]
fn montipora_grows_a_scroll_of_thin_plates() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Montipora, 1);
    let young = w.corals.telemetry(StonySpecies::Montipora);
    assert!((5.0..5.8).contains(&young.width_cm), "{young:?}");
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    live(&mut w, 180, 0.02);
    let t = w.corals.telemetry(StonySpecies::Montipora);
    println!("{young:?}\n{t:?}");
    assert_eq!(t.alive, 1);
    let mm_year =
        0.5 * (t.width_cm - young.width_cm) * 10.0 * reef_kernels::units::DAYS_PER_YEAR / 180.0;
    assert!(
        (10.0..60.0).contains(&mm_year),
        "rim moves {mm_year} mm/year"
    );
    let c = &w.corals.colonies[0];
    let grams = c.volume_m3() * 1.8e6;
    assert!(
        (grams / t.skeleton_g - 1.0).abs() < 0.15,
        "{grams} g drawn, {t:?}"
    );
    // Every corner is a point of a spoke, and no triangle is torn
    for tri in &c.sheet.tris {
        let p = tri.map(|(b, n)| &c.branches[b as usize].nodes[n as usize]);
        for k in 0..3 {
            assert!(dist(p[k].pos, p[(k + 1) % 3].pos) < 0.020);
            assert!(p[k].radius < 0.0040);
        }
    }
}

#[test]
fn acropora_grow_as_fast_as_published_each_in_its_own_shape() {
    // Rim of the colony, mm a year: 44 in staghorns and tables and 30 in cushions (used by a model of
    // the Great Barrier Reef); staghorn branches 50 to 96. No rate was found for A. humilis
    for (species, mm_year, tall) in [
        (StonySpecies::Staghorn, 40.0..90.0, 0.35..0.80),
        (StonySpecies::Tenuis, 22.0..40.0, 0.35..0.75),
        (StonySpecies::Table, 30.0..56.0, 0.25..0.70),
        (StonySpecies::Humilis, 10.0..30.0, 0.50..1.05),
    ] {
        let mut w = fast_world();
        w.set_stony_coral(species, 1);
        let young = w.corals.telemetry(species);
        set(&mut w, SP_NO3, 0.02);
        set(&mut w, SP_PO4, 0.0005);
        stream(&mut w, 0.20);
        live(&mut w, 180, 0.02);
        let t = w.corals.telemetry(species);
        let wider =
            0.5 * (t.width_cm - young.width_cm) * 10.0 * reef_kernels::units::DAYS_PER_YEAR / 180.0;
        println!("{species:?}: rim {wider} mm/year\n  {young:?}\n  {t:?}");
        assert!(t.alive == 1 && t.condition > 0.7 && t.symbionts > 0.7);
        assert!(mm_year.contains(&wider), "{species:?}: {wider} mm/year");
        assert!(t.branches > young.branches);
        let shape = t.height_cm / t.width_cm;
        assert!(
            tall.contains(&shape),
            "{species:?}: {shape} as tall as wide"
        );
        // Light at the tips, filled up behind them
        let c = &w.corals.colonies[0];
        let dense = t.skeleton_g / c.volume_m3() / 1e6;
        assert!((0.85..2.2).contains(&dense), "{species:?}: {dense} g/cm3");
        // Branches end in the thin leading polyp and are thicker behind it, and none is a bulb
        let full = c.traits().full_r.expect("they taper");
        for b in c.branches.iter().filter(|b| b.growing) {
            assert!(b.tip().radius < 0.55 * full);
        }
        assert!(c.nodes().all(|n| n.radius < 1.4 * full));
    }
}

#[test]
fn stony_corals_of_all_kinds_are_saved_and_taken_out() {
    // This small tank has no room for all at once
    for some in StonySpecies::ALL.chunks(4) {
        let mut w = fast_world();
        for s in some {
            w.set_stony_coral(*s, 1);
        }
        let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
        let kinds =
            |w: &ReefWorld| -> Vec<_> { w.corals.colonies.iter().map(|c| c.species).collect() };
        assert_eq!(kinds(&w), some);
        assert_eq!(kinds(&back), some);
        w.step_days(1.0);
        back.step_days(1.0);
        assert_eq!(back.corals.calcified_mol, w.corals.calcified_mol);
        let middle = some.len() / 2;
        w.set_stony_coral(some[middle], 0);
        let mut left = some.to_vec();
        left.remove(middle);
        assert_eq!(kinds(&w), left);
    }
}

/// Mean way along the tubes from the rock to each polyp (m).
fn reach(c: &Colony) -> f32 {
    let on = with_polyp(c);
    let mut way: Vec<f32> = Vec::new();
    for b in &c.branches {
        // Tubes come after the one they grow out of
        let mut parent = c.branches[..way.len()].iter();
        let parent = parent.position(|p| p.tip().pos == b.nodes[0].pos);
        way.push(b.length_m() + parent.map_or(0.0, |p| way[p]));
    }
    let ends: Vec<f32> = way
        .into_iter()
        .zip(on)
        .filter(|(_, on)| *on)
        .map(|(l, _)| l)
        .collect();
    ends.iter().sum::<f32>() / ends.len() as f32
}

#[test]
fn corals_on_tubes_lengthen_and_their_polyps_divide() {
    // Published: Euphyllia paradivisa 10.8 mm a year in bright light, Caulastrea furcata 14.6
    for (species, mm_year, calice_mm) in [
        (StonySpecies::Caulastrea, 9.0..20.0, 7.0..11.0),
        (StonySpecies::Torch, 7.0..14.0, 19.0..30.0),
        (StonySpecies::Hammer, 7.0..14.0, 20.0..40.0),
        (StonySpecies::Frogspawn, 7.0..14.0, 19.0..30.0),
        (StonySpecies::WallHammer, 7.0..16.0, 15.0..24.0),
        // Calices 16.5 to 26.8 mm wide; pieces gain 10 to 12 mm in half a year, both ends together
        (StonySpecies::Lobophyllia, 6.0..14.0, 16.0..27.5),
    ] {
        let mut w = fast_world();
        w.set_stony_coral(species, 1);
        set(&mut w, SP_NO3, 0.02);
        set(&mut w, SP_PO4, 0.0005);
        stream(&mut w, 0.10);
        let polyps = |w: &ReefWorld| {
            let on = with_polyp(&w.corals.colonies[0]);
            on.iter().filter(|p| **p).count()
        };
        let (young, had) = (w.corals.telemetry(species), polyps(&w));
        let was = reach(&w.corals.colonies[0]);
        let base = w.corals.colonies[0].anchor;
        live(&mut w, 365, 0.02);
        let (t, has) = (w.corals.telemetry(species), polyps(&w));
        println!("{species:?}: {had} polyps, {young:?}\n  {has} polyps, {t:?}");
        assert_eq!(t.alive, 1);
        assert!(t.condition > 0.7 && t.symbionts > 0.7);
        let longer = 1000.0 * (reach(&w.corals.colonies[0]) - was);
        println!("  {longer} mm");
        assert!(mm_year.contains(&longer), "{longer} mm in a year");
        assert!(has > had && has <= 4 * had, "{had} polyps, then {has}");

        let c = &w.corals.colonies[0];
        let grams = c.volume_m3() * c.traits().skeleton_g_m3;
        assert!(
            (grams / t.skeleton_g - 1.0).abs() < 0.15,
            "{grams} g drawn, {t:?}"
        );
        let on = with_polyp(c);
        let tips: Vec<_> = c
            .branches
            .iter()
            .zip(&on)
            .filter(|(_, on)| **on)
            .map(|(b, _)| b)
            .collect();
        for (i, a) in tips.iter().enumerate() {
            assert!(
                calice_mm.contains(&(2000.0 * a.tip().radius)),
                "{}",
                a.tip().radius
            );
            assert!(a.tip().pos[1] > base[1]);
            // Halves of one polyp share a calice for a while, all others stand clear of each other
            for b in &tips[..i] {
                let twins = a.nodes[0].pos == b.nodes[0].pos;
                let apart = dist(a.tip().pos, b.tip().pos) - a.tip().radius - b.tip().radius;
                assert!(
                    twins || apart > -0.002,
                    "{species:?}: {apart} m between polyps"
                );
            }
        }
    }
}

#[test]
fn a_polyp_that_divides_keeps_its_flesh() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Torch, 1);
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    stream(&mut w, 0.10);
    let mut before = w.corals.colonies[0].area_m2();
    let mut divided = 0;
    for _ in 0..500 {
        let tubes = w.corals.colonies[0].branches.len();
        live(&mut w, 1, 0.02);
        let c = &w.corals.colonies[0];
        divided += (c.branches.len() > tubes) as usize;
        let area = c.area_m2();
        assert!((area / before - 1.0).abs() < 0.03, "{before} to {area} m2");
        before = area;
    }
    assert!(divided > 0);
}

#[test]
fn a_candy_cane_polyp_pulls_apart_within_weeks() {
    // "This takes days/weeks" (the owner of the project, of a polyp in a tank)
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Caulastrea, 1);
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    stream(&mut w, 0.10);
    let tubes = |w: &ReefWorld| w.corals.colonies[0].branches.len();
    let (before, mut oval) = (tubes(&w), 0);
    for _ in 0..365 {
        live(&mut w, 1, 0.02);
        let polyps = heads(&w.corals.colonies[0]);
        oval += polyps
            .iter()
            .filter(|h| dist(h.half, [0.0; 3]) > 0.0)
            .count();
        // However far apart, polyps are never drawn beside their tubes
        for b in &w.corals.colonies[0].branches {
            let near = polyps
                .iter()
                .map(|h| dist(h.at, b.tip().pos) - dist(h.half, [0.0; 3]));
            assert!(!b.growing || near.fold(f32::MAX, f32::min) < b.tip().radius);
        }
    }
    let days = oval as f32 / ((tubes(&w) - before) / 2) as f32;
    println!("{days} days");
    assert!((14.0..70.0).contains(&days), "{days} days to divide");
}

fn grows_as_a_closed_dome(
    species: StonySpecies,
    mg_cm2_day: std::ops::Range<f32>,
    mm_year: std::ops::Range<f32>,
) {
    let mut w = fast_world();
    w.set_stony_coral(species, 1);
    set(&mut w, SP_NO3, 0.02);
    set(&mut w, SP_PO4, 0.0005);
    stream(&mut w, 0.10);
    let widest = |w: &ReefWorld| {
        let rays = w.corals.colonies[0].branches.iter();
        rays.map(coral_dome::ray_m).fold(0.0, f32::max)
    };
    let (young, was) = (w.corals.telemetry(species), widest(&w));
    live(&mut w, 365, 0.02);
    let t = w.corals.telemetry(species);
    let mm = 1000.0 * (widest(&w) - was);
    println!("{young:?}\n{t:?}\n{mm} mm");
    assert_eq!(t.alive, 1);
    assert!(t.condition > 0.7 && t.symbionts > 0.7);
    assert!(mg_cm2_day.contains(&t.calcification), "{t:?}");
    assert!(mm_year.contains(&mm), "{mm} mm in a year");

    let c = &w.corals.colonies[0];
    let grams = c.volume_m3() * c.traits().skeleton_g_m3;
    assert!(
        (grams / t.skeleton_g - 1.0).abs() < 0.10,
        "{grams} g, {t:?}"
    );
    // No gaps in it: the ball of each ray that grows overlaps with others
    for (i, b) in c.branches.iter().enumerate().filter(|(_, b)| b.growing) {
        let others = c.branches.iter().enumerate().filter(|(j, _)| *j != i);
        let near = others.map(|(_, o)| dist(o.tip().pos, b.tip().pos));
        assert!(near.fold(f32::MAX, f32::min) < 1.2 * b.tip().radius);
    }
    // It stays out of the glass and the sand
    let tank = &w.baked.field.tank;
    for p in c.branches.iter().map(coral_dome::surface) {
        assert!(p[0] > 0.0 && p[0] < tank.length_x && p[2] > 0.0 && p[2] < tank.depth_z);
        assert!(p[1] < tank.water_surface_y - 0.02);
    }
}

#[test]
fn a_flowerpot_grows_as_a_closed_dome() {
    // Published: 1.2 to 3 mg/cm^2 a day, from the weight of small pieces
    grows_as_a_closed_dome(StonySpecies::Goniopora, 1.0..3.0, 2.0..9.0);
}

#[test]
fn a_brain_coral_grows_as_a_closed_dome() {
    // Published for its relative Dipsastraea speciosa: 2.7 to 4.5 mm and 0.4 to 0.7 g/cm^2 a year
    grows_as_a_closed_dome(StonySpecies::Favites, 1.1..2.1, 2.5..6.5);
}

#[test]
fn shaded_parts_die_back_and_their_skeleton_stays() {
    let mut w = fast_world();
    w.config.corals.fragment_m = 0.08;
    w.set_stony_coral(StonySpecies::Stylophora, 1);
    set(&mut w, SP_NO3, 0.03);
    set(&mut w, SP_TAN, 0.001);
    set(&mut w, SP_PO4, 0.002);
    // Something large shades its left side
    let c = &w.corals.colonies[0];
    let d = w.baked.bulk_dims;
    let edge = (c.anchor[0] / d.dx).round() * d.dx;
    let light = |w: &mut ReefWorld, left: f32| {
        for i in 0..d.len() {
            let x = ((i % d.nx as usize) as f32 + 0.5) * d.dx;
            w.light.bulk_peak_par[i] = if x > edge { 500.0 } else { left };
        }
    };
    light(&mut w, 4.0);
    // How far a point is on the bright side
    let aside = |n: &Node| n.pos[0] - edge;
    let sum = |w: &ReefWorld| w.corals.total().n - w.corals.gained.n;
    let held = sum(&w);
    live(&mut w, 60, 0.02);
    assert!((sum(&w) / held - 1.0).abs() < 1e-3, "matter is lost");
    assert!(!w.corals.fallen.is_empty(), "dead flesh must rot");
    let t = w.corals.telemetry(StonySpecies::Stylophora);
    assert!(t.alive == 1 && (0.05..0.7).contains(&t.bare), "{t:?}");
    assert!(t.condition > 0.8, "the rest is well: {t:?}");
    let c = w.corals.colonies[0].clone();
    assert!(c
        .nodes()
        .filter(|n| aside(n) > 0.03)
        .any(|n| n.flesh == 1.0));
    let dead = |c: &Colony| -> Vec<(f32, f32)> {
        let low = c.nodes().filter(|n| aside(n) < -0.03);
        low.map(|n| (n.flesh, n.radius)).collect()
    };
    let bare = dead(&c);
    assert!(!bare.is_empty() && bare.iter().all(|n| n.0 == 0.0));

    // Saved and loaded, it goes on in the same way
    let back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    let flesh = |c: &Colony| c.nodes().map(|n| n.flesh).collect::<Vec<_>>();
    assert_eq!(flesh(&back.corals.colonies[0]), flesh(&c));

    // The top grows on, the bare skeleton does not change
    live(&mut w, 30, 0.02);
    let later = w.corals.colonies[0].clone();
    assert!(later.size_m()[0] > c.size_m()[0]);
    assert_eq!(dead(&later), bare);

    // In the light flesh spreads down again from the living edge
    light(&mut w, 500.0);
    live(&mut w, 90, 0.02);
    let healed = w.corals.telemetry(StonySpecies::Stylophora).bare;
    assert!(healed < 0.8 * t.bare, "{healed} of {}", t.bare);
}

#[test]
fn ammonia_kills_acropora_first_and_the_dead_make_more_of_it() {
    let mut w = fast_world();
    w.set_stony_coral(StonySpecies::Tenuis, 1);
    w.set_stony_coral(StonySpecies::Torch, 1);
    // 0.15 mg/L of NH3
    set(&mut w, SP_TAN, 0.2);
    let home = w.baked.patches.bulk_cell_idx[w.corals.colonies[0].patch] as usize;
    let nh3 = w.bulk_chem.nh3_mg_l(home, w.thermal.temp_c[home]);
    set(&mut w, SP_TAN, 0.2 * 0.15 / nh3);
    let before = w.corals.total();
    let given = live(&mut w, 3, 0.0);
    let alive = |s| w.corals.colonies.iter().any(|c| c.alive && c.species == s);
    assert!(!alive(StonySpecies::Tenuis) && alive(StonySpecies::Torch));

    // Its nitrogen is in the water or lies there to rot
    let fell: f64 = w.corals.fallen.iter().map(|(_, m)| m.n).sum();
    let gone = before.n - w.corals.total().n;
    assert!(fell > 0.0 && given[SP_TAN] > 0.0);
    assert!((fell + given[SP_TAN] + given[SP_NO3] - gone).abs() < 0.02 * gone);

    // What fell is ammonia within days
    let tissue = w.corals.fallen.iter().map(|(_, m)| m.c).sum::<f64>();
    w.set_stony_coral(StonySpecies::Torch, 0);
    w.step_seconds(ReefWorld::MACRO_STEP_S);
    let lies = |w: &ReefWorld| w.shrimps.remains.iter().map(|r| r.food.c).sum::<f64>();
    assert!(lies(&w) > 0.9 * tissue && w.corals.fallen.is_empty());
    w.step_days(3.0);
    assert!(lies(&w) < 0.1 * tissue, "{} of {tissue}", lies(&w));
}
