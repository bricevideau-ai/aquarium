//! Mat corals: atoms and charge kept; *Xenia*, a mat that spreads over the rock without touching the
//! calcium, and what slows its beat and starves it; *Briareum*, a crust that creeps outwards and needs
//! alkalinity for the lime in it; *Zoanthus*, single polyps that bud next to each other;
//! the mushrooms *Discosoma*, *Rhodactis* and *Ricordea*, which split or leave pieces of their foot;
//! the leather corals *Sarcophyton*, *Lobophytum* and *Sinularia*, single colonies that grow wide.

mod common;

use common::{dist, fast_world, fast_world_of, sand_patches, set, stream};
use reef_core::coral::ReefSite;
use reef_core::mat_coral::MatSpecies;
use reef_core::planting::Refusal;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::stock::Kind;
use reef_core::{ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};

/// Step only the Xenia for `days`, 12 h of light a day, in water that stays as it is; `food` g of
/// particles drift in the tank. Returns what it gave to the water, per species (mol).
fn live(w: &mut ReefWorld, days: usize, food: f32) -> [f64; N_SPECIES] {
    let nb = w.baked.bulk_dims.len();
    let mut given = [0.0; N_SPECIES];
    for h in 0..24 * days {
        w.ecology.suspended_detritus_g = food;
        let mut flux = vec![0.0; N_SPECIES * nb];
        w.mat_corals.step(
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
                sand: &w.sand,
            },
            &w.corals,
            &w.config.pumps,
            true,
            3600.0,
            &mut flux,
        );
        w.mat_corals.settle(&mut [], &w.macroalga, nb);
        for (sp, g) in given.iter_mut().enumerate() {
            *g += flux[sp * nb..(sp + 1) * nb]
                .iter()
                .map(|f| *f as f64)
                .sum::<f64>();
        }
    }
    given
}

#[test]
fn it_keeps_atoms_and_charge() {
    MatSpecies::ALL.into_iter().for_each(keeps_atoms_and_charge);
}

fn keeps_atoms_and_charge(species: MatSpecies) {
    let mut w = fast_world();
    w.set_mat_coral(species, 2);
    set(&mut w, SP_NO3, 0.01);
    set(&mut w, SP_TAN, 0.001);
    set(&mut w, SP_DOC, 0.1);
    let detritus = |w: &ReefWorld| -> f64 {
        w.ecology
            .detritus_g_m2
            .iter()
            .zip(&w.baked.patches.area_m2)
            .map(|(g, a)| (g * a) as f64)
            .sum()
    };
    let lime = |w: &ReefWorld| -> f64 { w.mat_corals.heads.iter().map(|h| h.lime_mol()).sum() };
    let (held, floor, hard) = (w.mat_corals.total(), detritus(&w), lime(&w));
    let water = live(&mut w, 20, 0.01);
    let now = w.mat_corals.total();
    let eaten = w.mat_corals.eaten_g - (detritus(&w) - floor);
    let p = w.ecology.detritus_params;
    assert!(eaten > 0.0 && w.mat_corals.doc_mol > 0.0);

    let laid = lime(&w) - hard;
    assert_eq!(laid > 0.0, species.traits().lime.is_some());
    let c =
        eaten * p.mol_c_per_g as f64 - water[SP_DIC] - water[SP_DOC] - laid - w.ecology.mucus_c_mol;
    assert!((now.c - held.c - c).abs() < 0.01 * held.c, "C {c:.3e}");
    let n = eaten * p.mol_n_per_g as f64 - water[SP_TAN] - water[SP_NO3];
    assert!((now.n - held.n - n).abs() < 0.01 * held.n, "N {n:.3e}");
    let ph = eaten * p.mol_p_per_g as f64 - water[SP_PO4];
    assert!((now.p - held.p - ph).abs() < 0.01 * held.p, "P {ph:.3e}");
    // Calcium only for lime, and alkalinity for that and the nutrients (the last hour of that is
    // still owed)
    assert!((water[SP_CA] + laid).abs() < 1e-3 * laid + 1e-12);
    let ta = water[SP_TAN] - water[SP_NO3] - water[SP_PO4] - 2.0 * laid;
    assert!(
        (water[SP_TA] - ta).abs() < 0.02 * ta.abs(),
        "{} {ta}",
        water[SP_TA]
    );
}

#[test]
fn a_fragment_becomes_a_mat() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Xenia, 1);
    assert_eq!(w.mat_corals.heads.len(), 1);
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    set(&mut w, SP_DOC, 0.1);
    let young = w.mat_corals.telemetry(MatSpecies::Xenia, &w.baked);
    let water = live(&mut w, 90, 0.02);
    let t = w.mat_corals.telemetry(MatSpecies::Xenia, &w.baked);
    // Healthy stands double in about a month
    let doubling = 90.0 * 2.0_f32.ln() / (t.polyps / young.polyps).ln();
    assert!(
        (18.0..40.0).contains(&doubling),
        "doubles in {doubling} days"
    );
    assert!(t.heads >= 3 && t.divisions as usize == t.heads - 1);
    assert!((34.0..41.0).contains(&t.beats), "{} beats/min", t.beats);
    assert!(t.cover_cm2 > 1.5 * young.cover_cm2);
    // Its algae feed it: it gives off more oxygen than it uses
    assert!(water[SP_O2] > 0.0);
    let heads = &w.mat_corals.heads;
    for (i, a) in heads.iter().enumerate() {
        assert!(w.baked.field.sand_height(a.anchor[0], a.anchor[2]) < a.anchor[1]);
        for b in &heads[..i] {
            assert!(dist(a.anchor, b.anchor) >= 0.0199);
        }
    }
    let on = w.mat_corals.blocked.iter().filter(|b| **b).count();
    assert!(on >= t.heads, "{on} patches under {} stalks", t.heads);
    assert!(w.mat_corals.patch_light.iter().any(|l| *l < 0.3));
    // No light, so no algae, on the ground under a foot
    let m = &w.mat_corals;
    assert!((m.blocked.iter().zip(&m.patch_light)).all(|(b, l)| !b || *l == 0.0));
}

#[test]
fn briareum_creeps_over_the_rock_unless_alkalinity_runs_out() {
    // Farthest rim (m) after two months, and the lime in the crust (g)
    let crust = |alkalinity: f32| {
        let mut w = fast_world();
        w.set_mat_coral(MatSpecies::Briareum, 1);
        let from = w.mat_corals.heads[0].anchor;
        let rim = |w: &ReefWorld| {
            let far = |h: &reef_core::mat_coral::Head| dist(h.anchor, from) + h.stalk_radius_m();
            w.mat_corals.heads.iter().map(far).fold(0.0, f32::max)
        };
        let start = rim(&w);
        set(&mut w, SP_NO3, 0.05);
        set(&mut w, SP_PO4, 0.001);
        set(&mut w, SP_DOC, 0.1);
        set(&mut w, SP_TA, alkalinity);
        stream(&mut w, 0.10);
        live(&mut w, 60, 0.02);
        let t = w.mat_corals.telemetry(MatSpecies::Briareum, &w.baked);
        assert!(t.beats == 0.0 && t.divisions as usize == t.heads - 1);
        (rim(&w) - start, t.lime_g, t.polyps)
    };
    let (creep, lime, polyps) = crust(2.4);
    // Kept in tanks a patch gets some 2.5 cm wider a month
    assert!((0.018..0.045).contains(&creep), "{creep} m in 60 days");
    assert!(lime > 0.3 && polyps > 60.0, "{lime} g, {polyps} polyps");
    let (slow, less, _) = crust(0.8);
    assert!(
        slow < 0.6 * creep && less < 0.5 * lime,
        "{slow} m, {less} g"
    );
}

#[test]
fn zoanthus_buds_polyp_by_polyp_into_a_mat() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Zoanthus, 1);
    let first = w.mat_corals.heads.len();
    assert_eq!(first, 7, "a piece of seven polyps");
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    set(&mut w, SP_DOC, 0.1);
    stream(&mut w, 0.10);
    live(&mut w, 120, 0.02);
    let heads = &w.mat_corals.heads;
    let doubling = 120.0 * 2.0_f32.ln() / (heads.len() as f32 / first as f32).ln();
    // One to two months in a good tank
    assert!((28.0..62.0).contains(&doubling), "{doubling} days");
    let t = w.mat_corals.telemetry(MatSpecies::Zoanthus, &w.baked);
    assert_eq!(t.divisions as usize, heads.len() - first);
    assert!(
        t.died == 0 && t.lime_g == 0.0 && t.condition > 0.85,
        "{t:?}"
    );
    // As dense as discs can be: well inside the mat, each has about six around it
    let around = |a: &reef_core::mat_coral::Head, r: f32| {
        heads.iter().filter(|b| dist(a.top(), b.top()) < r).count() - 1
    };
    let mut six: Vec<usize> = heads.iter().map(|a| around(a, 1.45 * 0.0076)).collect();
    six.sort();
    assert!(six[six.len() * 3 / 4] >= 5, "{six:?}");
    // Room for every disc, and one mat: each polyp has a neighbour
    for (i, a) in heads.iter().enumerate() {
        let near = heads.iter().enumerate().filter(|(j, _)| *j != i);
        let near = near.map(|(_, b)| dist(a.top(), b.top()));
        let near = near.fold(f32::MAX, f32::min);
        assert!((0.0075..0.0191).contains(&near), "{near}");
    }

    // When touched it closes, not at night, and it does not shed
    let h = &heads[0];
    assert!((0..100).all(|day| h.reaching(day as f64, 1.0, 1.0) > 0.9));
    assert!(h.reaching(0.0, 0.05, 1.0) > 0.75);
    assert_eq!(h.reaching(0.0, 1.0, 0.0), 0.0);

    // Taken out as a whole
    w.set_mat_coral(MatSpecies::Zoanthus, 0);
    assert!(w.mat_corals.heads.is_empty());
}

#[test]
fn some_like_it_calm_and_some_in_a_current() {
    // Growth over a month, and how far the polyps are out, at 1, 8 and 40 cm/s
    let grown = |species: MatSpecies| {
        [0.01, 0.08, 0.40].map(|speed| {
            let mut w = fast_world();
            w.set_mat_coral(species, 1);
            set(&mut w, SP_NO3, 0.05);
            set(&mut w, SP_PO4, 0.001);
            set(&mut w, SP_DOC, 0.1);
            stream(&mut w, speed);
            let polyps = |w: &ReefWorld| w.mat_corals.telemetry(species, &w.baked).polyps;
            let young = polyps(&w);
            live(&mut w, 30, 0.02);
            w.ecology.snails.clear();
            (
                (polyps(&w) / young).ln(),
                w.polyps_reach(&w.mat_corals.heads[0], 1.0),
                w.mat_corals.beats(species),
            )
        })
    };
    let [calm, fair, harsh] = grown(MatSpecies::Briareum);
    println!("Briareum {calm:?} {fair:?} {harsh:?}");
    assert!(calm.0 < 0.85 * fair.0 && harsh.0 < 0.5 * fair.0);
    assert!(calm.1 > 0.9 * fair.1 && harsh.1 < 0.5 * fair.1);

    // A mushroom shuns what the others like
    let [calm, fair, harsh] = grown(MatSpecies::Discosoma);
    println!("Discosoma {calm:?} {fair:?} {harsh:?}");
    assert!(calm.0 > fair.0 && harsh.0 < 0.8 * calm.0);
    assert!(harsh.1 < 0.2);

    // Xenia stirs the water itself; only a strong current stills it
    let [calm, fair, harsh] = grown(MatSpecies::Xenia);
    println!("Xenia {calm:?} {fair:?} {harsh:?}");
    assert!((calm.0 / fair.0 - 1.0).abs() < 0.03);
    assert!(harsh.0 < fair.0 && harsh.2 < 0.5 * fair.2);
}

#[test]
fn each_is_put_where_the_current_suits_it() {
    let mut w = fast_world();
    // A tank with a strong current on the left and a calm right half
    let d = w.flow.lbm_dims;
    stream(&mut w, 0.0);
    for z in 0..d.nz as usize {
        for y in 0..d.ny as usize {
            for x in 0..d.nx as usize {
                w.flow.vel_mag[d.idx(x, y, z)] = if x < d.nx as usize / 2 { 0.12 } else { 0.02 };
            }
        }
    }
    let middle = 0.5 * w.baked.field.tank.length_x;
    w.set_mat_coral(MatSpecies::Briareum, 1);
    w.set_mat_coral(MatSpecies::Discosoma, 1);
    let at = |s: MatSpecies| {
        let h = w.mat_corals.heads.iter().find(|h| h.species == s);
        h.unwrap().anchor[0]
    };
    assert!(at(MatSpecies::Briareum) < middle && at(MatSpecies::Discosoma) > middle);
}

/// Area of the discs (cm^2) and number of mushrooms after `days` in good water, from one.
fn mushrooms(species: MatSpecies, days: usize) -> (ReefWorld, f32, usize) {
    let mut w = fast_world();
    w.set_mat_coral(species, 1);
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    set(&mut w, SP_DOC, 0.1);
    live(&mut w, days, 0.02);
    let t = w.mat_corals.telemetry(species, &w.baked);
    assert!(
        t.died == 0 && t.condition > 0.8 && t.symbionts > 0.8,
        "{species:?} {t:?}"
    );
    (w, t.polyps, t.heads)
}

#[test]
fn mushrooms_split_or_leave_pieces_of_their_foot() {
    let smallest = |w: &ReefWorld| {
        let sizes = w.mat_corals.heads.iter().map(|h| 2.0 * h.crown_m());
        sizes.fold(f32::MAX, f32::min)
    };
    for species in [MatSpecies::Rhodactis, MatSpecies::Ricordea] {
        let (w, area, heads) = mushrooms(species, 150);
        let from = species.traits().divides_at[0].min(25.0);
        let doubling = 150.0 * 2.0_f32.ln() / (area / from).ln();
        println!("{species:?}: {heads}, {area} cm2, doubles in {doubling} days");
        assert!((35.0..90.0).contains(&doubling), "{doubling} days");
        // Halves, not crumbs
        assert!(heads >= 3 && smallest(&w) > 0.022, "{}", smallest(&w));
    }
    let (w, area, heads) = mushrooms(MatSpecies::Discosoma, 150);
    println!("Discosoma: {heads}, {area} cm2, smallest {}", smallest(&w));
    assert!(heads >= 4, "{heads} Discosoma");
    let widest = w.mat_corals.heads.iter().map(|h| 2.0 * h.crown_m());
    let widest = widest.fold(0.0, f32::max);
    // Rarely over 5 cm across, and its young start small
    assert!((0.036..0.056).contains(&widest), "{widest}");
    assert!(smallest(&w) < 0.025, "{}", smallest(&w));
}

/// A tank with sand of this grain, and a *Rhodactis* on an open patch of it.
fn mushroom_on_sand(grain_mm: f32) -> (ReefWorld, usize) {
    let mut config = TankConfig::default();
    config.bed.grain_diameter_mm = grain_mm;
    let mut w = fast_world_of(config);
    stream(&mut w, 0.04);
    let kind = Kind::Mat(MatSpecies::Rhodactis);
    let middle = [
        0.5 * w.config.dimensions.length_x,
        0.0,
        0.75 * w.config.dimensions.depth_z,
    ];
    let site = sand_patches(&w)
        .into_iter()
        .filter(|&i| w.spot_for(kind, i, None).unwrap().refusal.is_none())
        .min_by(|&a, &b| {
            let far = |i: usize| dist(w.baked.patches.pos(i), middle);
            far(a).total_cmp(&far(b))
        })
        .expect("open sand");
    assert!(w.plant_coral(kind, site, 0));
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    set(&mut w, SP_DOC, 0.1);
    (w, site)
}

fn on_sand(w: &ReefWorld) -> usize {
    let sand = sand_patches(w);
    let heads = w.mat_corals.heads.iter();
    heads.filter(|h| sand.contains(&h.patch)).count()
}

#[test]
fn mushrooms_spread_over_coarse_sand_and_roll_off_fine_sand() {
    // Both in a current of 8 cm/s, which the weight of coarse grains withstands
    let after = |grain_mm: f32| {
        let (mut w, _) = mushroom_on_sand(grain_mm);
        stream(&mut w, 0.08);
        live(&mut w, 120, 0.02);
        (on_sand(&w), w.mat_corals.heads.len())
    };
    let (coarse, all) = after(3.5);
    println!("coarse: {coarse} of {all} on sand");
    assert!(coarse >= 3, "{coarse} of {all}");
    let (fine, all) = after(0.5);
    println!("fine: {fine} of {all} on sand");
    assert!(fine == 0 && all >= 1, "{fine} of {all}");
    // Other mats keep to the rock
    let (w, site) = mushroom_on_sand(3.5);
    let xenia = w.spot_for(Kind::Mat(MatSpecies::Xenia), site, None);
    assert_eq!(xenia.unwrap().refusal, Some(Refusal::NotOnRock));
}

#[test]
fn a_mushroom_goes_with_the_sand_it_stands_on() {
    let (mut w, _) = mushroom_on_sand(3.5);
    let [x, y, z] = w.mat_corals.heads[0].anchor;
    assert!((y - w.sand.height_at(x, z)).abs() < 1e-6);
    w.sand.excavate([x, z], 0.02, 0.01, [0.06, 0.0]);
    live(&mut w, 1, 0.0);
    let lower = w.mat_corals.heads[0].anchor[1];
    assert!(lower < y - 0.003, "{lower} {y}");
    assert!((lower - w.sand.height_at(x, z)).abs() < 1e-6);
    // Sand heaped on it takes its light, until it has worked its way up
    w.sand.h.iter_mut().for_each(|h| *h += 0.008);
    let h = &w.mat_corals.heads[0];
    assert!(h.buried(&w.sand) > 0.5, "{}", h.buried(&w.sand));
    live(&mut w, 2, 0.0);
    let half = w.mat_corals.heads[0].buried(&w.sand);
    assert!(half > 0.1 && half < 0.6, "{half}");
    live(&mut w, 3, 0.0);
    assert_eq!(w.mat_corals.heads[0].buried(&w.sand), 0.0);
}

#[test]
fn mushrooms_like_half_shade_and_bleach_in_glare() {
    let mut w = fast_world();
    let par = |w: &ReefWorld, k: usize| {
        let d = w.light.bulk_dims;
        let (x, y, z) = d.world_to_clamped_cell(w.mat_corals.heads[k].top());
        w.light.bulk_peak_par[d.idx(x, y, z)]
    };
    w.set_mat_coral(MatSpecies::Discosoma, 2);
    let brightest = w.light.bulk_peak_par.iter().fold(0.0_f32, |a, b| a.max(*b));
    for k in 0..2 {
        let here = par(&w, k);
        assert!((15.0..170.0).contains(&here) && here < 0.6 * brightest);
    }
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    w.light.bulk_peak_par.fill(400.0);
    live(&mut w, 25, 0.02);
    let burnt = w
        .mat_corals
        .telemetry(MatSpecies::Discosoma, &w.baked)
        .symbionts;
    w.set_mat_coral(MatSpecies::Discosoma, 0);
    w.set_mat_coral(MatSpecies::Rhodactis, 2);
    live(&mut w, 25, 0.02);
    let hardy = w
        .mat_corals
        .telemetry(MatSpecies::Rhodactis, &w.baked)
        .symbionts;
    assert!(burnt < 0.7 && hardy > burnt + 0.15, "{burnt} {hardy}");
}

#[test]
fn a_mushroom_draws_together_by_night_and_shuts_when_touched() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Ricordea, 1);
    let h = &w.mat_corals.heads[0];
    assert!(h.reaching(3.0, 1.0, 1.0) > 0.99);
    assert!((h.reaching(3.0, 0.0, 1.0) - 0.60).abs() < 0.01);
    assert_eq!(h.reaching(3.0, 1.0, 0.0), 0.0);
}

#[test]
fn a_zoanthus_garden_mixes_forms_and_comes_out_whole() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Zoanthus, 1);
    assert!(w.mat_corals.heads.iter().all(|h| h.form() == 0));
    w.config.mat_corals.zoanthus_mixed = true;
    w.set_mat_coral(MatSpecies::Zoanthus, 2);
    let garden = w.mat_corals.heads.iter().filter(|h| h.fragment() == 1);
    let garden: Vec<_> = garden.cloned().collect();
    let forms: std::collections::BTreeSet<_> = garden.iter().map(|h| h.form() % 8).collect();
    assert_eq!(forms.len(), 7, "one of each");
    // Sprinkled, but in one place
    for (i, a) in garden.iter().enumerate() {
        assert!(garden[..i].iter().all(|b| {
            let d = dist(a.anchor, b.anchor);
            d > 0.009 && d < 0.09
        }));
    }
    w.set_mat_coral(MatSpecies::Zoanthus, 1);
    assert_eq!(w.mat_corals.heads.len(), 7);
}

#[test]
fn briareum_hides_at_night_when_touched_when_ill_and_while_it_sheds() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Briareum, 1);
    let mut h = w.mat_corals.heads[0].clone();
    assert!(h.reaching(0.0, 1.0, 1.0) > 0.99);
    assert_eq!(h.reaching(0.0, 0.05, 1.0), 0.0);
    assert_eq!(h.reaching(0.0, 1.0, 0.0), 0.0);
    // Two months, by the hour: shut for some days, open for most, and never in a leap
    let days: Vec<f32> = (0..60 * 24)
        .map(|t| h.reaching(t as f64 / 24.0, 1.0, 1.0))
        .collect();
    let part = |f: &dyn Fn(f32) -> bool| days.iter().filter(|r| f(**r)).count() as f32 / 24.0;
    assert!((2.5..4.5).contains(&part(&|r| r < 0.05)));
    assert!(part(&|r| r > 0.95) > 50.0);
    assert!(days.windows(2).all(|d| (d[1] - d[0]).abs() < 0.08));
    // Hunger draws it in step by step
    let mut last = 1.1;
    for _ in 0..6 {
        let now = h.reaching(0.0, 1.0, 1.0);
        assert!(now < last || last == 0.0, "{now} after {last}");
        last = now;
        h.tissue = h.tissue.scaled(0.84);
    }
    assert!(last < 0.2);
    // A snail upon it
    let light = 1.0;
    let far = w.polyps_reach(&w.mat_corals.heads[0], light);
    let at = w.mat_corals.heads[0].anchor;
    w.ecology.snails[0].pos = at;
    assert!(w.polyps_reach(&w.mat_corals.heads[0], light) < 0.01 && far >= 0.0);
}

#[test]
fn heat_acid_and_hunger_slow_the_beat_and_darkness_kills() {
    // Measured on this species
    let pulse = MatSpecies::Xenia.traits().pulse.unwrap();
    assert!((pulse.rate(26.0, 8.2, 1.0) - 1.0).abs() < 1e-3);
    assert!((pulse.rate(32.0, 8.2, 1.0) - 0.44).abs() < 0.02);
    assert!((pulse.rate(26.0, 7.6, 1.0) - 0.68).abs() < 0.02);
    assert!((pulse.rate(26.0, 8.2, 0.6) - 0.54).abs() < 0.02);
    let [gross, resp] = pulse.benefit(0.0);
    assert!((gross * 7.11 - 1.0).abs() < 1e-3 && (resp * 2.06 - 1.0).abs() < 1e-3);
    let [gross, resp] = pulse.benefit(1.0);
    assert!((gross - 1.0).abs() < 1e-3 && (resp - 1.0).abs() < 1e-3);

    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Xenia, 1);
    set(&mut w, SP_NO3, 0.02);
    w.thermal.temp_c.fill(33.5);
    live(&mut w, 12, 0.01);
    let t = w.mat_corals.telemetry(MatSpecies::Xenia, &w.baked);
    assert!(t.symbionts < 0.6 && t.beats < 20.0, "{t:?}");

    w.light.bulk_peak_par.fill(0.0);
    let held = w.mat_corals.total().c;
    set(&mut w, SP_DOC, 0.0);
    live(&mut w, 120, 0.0);
    assert!(w.mat_corals.heads.is_empty() && w.mat_corals.died >= 1);
    let left: f64 = w.mat_corals.fallen.iter().map(|(_, m)| m.c).sum();
    assert!(left > 0.0 && left < held);
}

#[test]
fn it_is_saved_makes_way_for_stony_corals_and_is_taken_out() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Xenia, 2);
    assert_eq!(w.mat_corals.founders(MatSpecies::Xenia), 2);
    w.step_days(1.0);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    w.step_days(1.0);
    back.step_days(1.0);
    assert_eq!(back.mat_corals.heads.len(), w.mat_corals.heads.len());
    assert_eq!(
        back.mat_corals.heads[1].polyps,
        w.mat_corals.heads[1].polyps
    );
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);

    // A stony coral put in the middle of it
    let ball = (w.mat_corals.heads[0].anchor, 0.005);
    w.mat_corals.clear_around(&[ball], &w.baked);
    assert_eq!(w.mat_corals.heads.len(), 1);
    let (held, out) = (w.mat_corals.total().n, w.mat_corals.exported.n);
    w.set_mat_coral(MatSpecies::Xenia, 0);
    assert!((w.mat_corals.exported.n - out - held).abs() < 1e-15);
    assert!(w.mat_corals.heads.is_empty() && w.mat_corals.blocked.is_empty());
}

#[test]
fn every_head_in_a_full_tank_can_be_told_from_the_others() {
    // The viewer finds heads by their seed
    let mut w = fast_world();
    for species in MatSpecies::ALL {
        w.set_mat_coral(species, species.traits().most_fragments);
    }
    let mut seeds: Vec<u32> = w.mat_corals.heads.iter().map(|h| h.seed).collect();
    assert!(seeds.len() > 35, "{}", seeds.len());
    let all = seeds.len();
    seeds.sort();
    seeds.dedup();
    assert_eq!(seeds.len(), all);
}

/// A leather coral put in `cm` wide, after `days` in water that passes at `speed`: the tank, and how
/// much the crown has widened (cm a year).
fn leather(species: MatSpecies, cm: f32, days: usize, speed: f32) -> (ReefWorld, f32) {
    let mut w = fast_world();
    w.config.mat_corals.leather_m = 0.01 * cm;
    w.set_mat_coral(species, 1);
    let wide = |w: &ReefWorld| 200.0 * w.mat_corals.heads[0].crown_m();
    let before = wide(&w);
    assert!((before - cm).abs() < 0.01, "{before}");
    set(&mut w, SP_NO3, 0.05);
    set(&mut w, SP_PO4, 0.001);
    set(&mut w, SP_DOC, 0.1);
    stream(&mut w, speed);
    live(&mut w, days, 0.02);
    let wider = (wide(&w) - before) * reef_kernels::units::DAYS_PER_YEAR / days as f32;
    (w, wider)
}

#[test]
fn leather_corals_widen_by_about_a_centimetre_a_year_whatever_their_size() {
    for (species, a_year) in [
        // Reefs and tanks: 1.0 to 1.13 cm
        (MatSpecies::Sarcophyton, 0.9..1.3),
        (MatSpecies::Lobophytum, 0.9..1.3),
        (MatSpecies::Sinularia, 2.0..3.6),
        (MatSpecies::TreeSinularia, 2.0..3.6),
    ] {
        let (w, small) = leather(species, 6.0, 60, 0.08);
        let (_, large) = leather(species, 12.0, 60, 0.08);
        let t = w.mat_corals.telemetry(species, &w.baked);
        println!("{species:?}: {small:.2} and {large:.2} cm a year, {t:?}");
        assert!(a_year.contains(&small), "{species:?} {small}");
        assert!((large / small - 1.0).abs() < 0.15, "{species:?} {large}");
        assert!(t.condition > 0.85 && t.symbionts > 0.8, "{t:?}");
    }
}

#[test]
fn a_toadstool_folds_in_a_gale_hides_by_night_and_leaves_its_needles_behind() {
    let (w, fair) = leather(MatSpecies::Sarcophyton, 7.0, 30, 0.08);
    let (_, harsh) = leather(MatSpecies::Sarcophyton, 7.0, 30, 0.60);
    assert!(harsh < 0.6 * fair, "{harsh} {fair}");
    let h = &w.mat_corals.heads[0];
    let days = |light: f32| (0..200).map(move |d| h.reaching(d as f64, light, 0.08));
    // Out by day but for the days it sheds, a tenth of them, and in at night
    let shut = days(1.0).filter(|r| *r < 0.3).count();
    assert!((10..40).contains(&shut), "{shut} of 200 days");
    assert!(days(0.0).all(|r| r < 0.3));

    // In the dark it dwindles, and its needles do not go back into the water
    let mut w = w;
    w.light.bulk_peak_par.fill(0.0);
    set(&mut w, SP_DOC, 0.0);
    let hard = w.mat_corals.heads[0].lime_mol();
    let given = live(&mut w, 150, 0.0);
    let left: f64 = w.mat_corals.heads.iter().map(|h| h.lime_mol()).sum();
    assert!(left < 0.9 * hard, "{left} {hard}");
    assert!(given[SP_CA] < 1e-6 * hard, "{}", given[SP_CA]);
}

#[test]
fn a_leather_coral_stands_clear_shades_the_rock_and_is_saved() {
    for species in [
        MatSpecies::Sarcophyton,
        MatSpecies::Lobophytum,
        MatSpecies::Sinularia,
        MatSpecies::TreeSinularia,
    ] {
        let mut w = fast_world();
        w.config.mat_corals.leather_m = 0.12;
        w.set_mat_coral(species, 2);
        assert_eq!(w.mat_corals.heads.len(), 2);
        let [a, b] = [0, 1].map(|k| w.mat_corals.heads[k].clone());
        assert!(dist(a.top(), b.top()) > 0.8 * (a.crown_m() + b.crown_m()));
        let shade = |w: &ReefWorld| w.mat_corals.telemetry(species, &w.baked).cover_cm2;
        // Two crowns of 113 cm2 over rough rock with steep sides
        assert!((60.0..700.0).contains(&shade(&w)), "{}", shade(&w));
        // Snails keep out of the crown, or are gone from there
        assert!(w.mat_corals.obstacles().len() > 40);
        let back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
        assert_eq!(back.mat_corals.heads.len(), 2);
        assert_eq!(back.config.mat_corals.leather_m, 0.12);
        assert_eq!(shade(&back), shade(&w));
    }
}

#[test]
fn many_heads_can_die_at_once() {
    let mut w = fast_world();
    w.set_mat_coral(MatSpecies::Zoanthus, 1);
    assert!(w.mat_corals.heads.len() > 2);
    for h in &mut w.mat_corals.heads {
        h.polyps = 1e-3;
    }
    live(&mut w, 1, 0.0);
    assert!(w.mat_corals.heads.is_empty());
}
