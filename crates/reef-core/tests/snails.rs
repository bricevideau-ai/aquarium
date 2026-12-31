//! Snails that eat, starve, grow and breed, without losing any matter on the way.

use reef_core::matter::Cnp;
use reef_core::shrimp::{Remains, RemainsOf};
use reef_core::snail_life::STARVED;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{
    FishSpecies, FlowSolveOptions, LightSolveOptions, ReefWorld, SnailSpecies, TankConfig,
};
use reef_kernels::chem::N_SPECIES;
use reef_kernels::ecology::{ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::PatchMaterial;

/// A tank with only the given numbers of Trochus, ceriths, Stomatella, dove snails, Nassarius, hermit
/// crabs and Collonista.
fn tank<const N: usize>(snails: [usize; N]) -> ReefWorld {
    let mut cfg = TankConfig::default();
    for (species, n) in SnailSpecies::ALL.into_iter().zip(snails) {
        *cfg.cleanup_crew.snails_mut(species) = n;
    }
    ReefWorld::build(
        cfg,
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

/// Set how much film covers rock and glass and how much detritus lies on rock and sand.
fn lay_table(w: &mut ReefWorld, film: f32, detritus: f32) {
    let n = w.ecology.n_patches;
    w.ecology.algae_cover.fill(0.0);
    for i in 0..n {
        let sand = PatchMaterial::from_u8(w.baked.patches.material[i]) == PatchMaterial::SandTop;
        w.ecology.algae_cover[ALGAE_DIATOM * n + i] = film;
        if !sand {
            w.ecology.algae_cover[ALGAE_TURF * n + i] = film;
        }
        w.ecology.algae_total[i] = 2.0 * film;
        w.ecology.detritus_g_m2[i] = detritus;
        // Nothing but what the test puts there
        w.ecology.life.film_g_m2[i] = 0.0;
    }
    w.ecology.hair_g_m2.fill(0.0);
    w.ecology.suspended_detritus_g = 0.0;
}

/// Step only the ecology, by `hours`; the water stays as it is.
fn live(w: &mut ReefWorld, hours: f32) {
    let mut flux = vec![0.0; N_SPECIES * w.baked.bulk_dims.len()];
    let (hour, day) = (w.hour_of_day(), w.sim_days());
    w.ecology.feed(
        &w.baked,
        &w.flow,
        &w.config.light,
        w.config.feeding,
        hour,
        day,
        hours * 3600.0,
    );
    w.ecology.step(
        &w.baked,
        &w.config.bed,
        &w.flow,
        &w.light,
        &w.config.light,
        w.config.feeding,
        w.config.glass_algae_policy,
        &w.bulk_chem,
        &mut w.sand_chem,
        &w.cca,
        &w.thermal.temp_c,
        hour,
        day,
        hours * 3600.0,
        &mut flux,
    );
    w.sim_time_s += hours as f64 * 3600.0;
}

/// Run for `days` with the table laid afresh every day.
fn keep(w: &mut ReefWorld, days: usize, film: f32, detritus: f32) {
    for _ in 0..days {
        lay_table(w, film, detritus);
        for _ in 0..8 {
            live(w, 3.0);
        }
    }
}

#[test]
fn snails_without_food_weaken_and_die() {
    let mut w = tank([3, 3, 3, 3, 0]);
    w.set_daily_feed_grams(0.0);
    keep(&mut w, 25, 0.0, 0.0);
    let t = w.telemetry().ecology;
    assert_eq!(w.ecology.snails.len(), 12, "gone within 25 days");
    for c in &t.snail_condition[..4] {
        assert!((STARVED..0.85).contains(c), "condition {c} after 25 days");
    }
    let weak = t.mean_snail_health;
    assert!(weak < 0.9, "health {weak}");

    keep(&mut w, 60, 0.0, 0.0);
    assert!(w.ecology.snails.is_empty(), "still alive after 85 days");
    assert_eq!(w.telemetry().ecology.snails_died[..4], [3; 4]);
}

#[test]
fn what_snails_are_made_of_is_all_accounted_for() {
    let mut w = tank([3, 6, 4, 4, 0, 4]);
    keep(&mut w, 40, 0.10, 1.0);
    let life = &w.ecology.life;
    // Absorbed food and stocked animals are either still there, respired, or fell apart
    let left = life.imported_g + life.absorbed_g - life.respired_g - w.ecology.snail_tissue_g();
    assert!(life.eaten_g > 0.3, "ate only {} g", life.eaten_g);
    assert!(
        left > -1e-4,
        "{left} g of snail out of nothing (ate {})",
        life.eaten_g
    );
    assert!(life.died.iter().all(|&n| n == 0));
    // Sperm of the Stomatella is all that may have left
    assert!(left < 0.05 * life.imported_g + 0.02, "{left} g lost");
    assert!(life.shell_mol > 0.0);
}

#[test]
fn well_fed_ceriths_and_stomatella_breed_and_trochus_do_not() {
    let mut w = tank([2, 4, 4, 0, 0]);
    keep(&mut w, 110, 0.10, 1.0);
    let t = w.telemetry().ecology;
    assert_eq!(t.alive(SnailSpecies::Trochus), 2);
    assert_eq!(t.snails_born[0], 0);
    assert!(
        t.alive(SnailSpecies::Cerith) > 4,
        "{} ceriths",
        t.alive(SnailSpecies::Cerith)
    );
    assert!(
        t.alive(SnailSpecies::Stomatella) > 4,
        "{} Stomatella",
        t.alive(SnailSpecies::Stomatella)
    );
    // The young are small and grow
    let smallest = |w: &ReefWorld| {
        let of_kind = w.ecology.snails.iter();
        of_kind.map(|s| s.shell_scale).fold(f32::MAX, f32::min)
    };
    let small = smallest(&w);
    assert!((0.15..0.6).contains(&small), "smallest {small}");

    // Eggs are stuck to glass or rock, and are gone long before the young show up
    let broods = &w.ecology.life.broods;
    let laid: Vec<_> = broods
        .iter()
        .filter(|b| b.species == SnailSpecies::Cerith)
        .collect();
    assert!(!laid.is_empty());
    for b in laid {
        let sand = reef_kernels::PatchMaterial::SandTop as u8;
        assert_ne!(w.baked.patches.material[b.patch], sand);
        assert_eq!(b.eggs_visible(), b.days_left > 75.0 - 16.0);
    }

    // Broods, eggs and food reserves survive a save
    let bytes = checkpoint_to_bytes(&w).unwrap();
    let mut back = checkpoint_from_bytes(&bytes).unwrap();
    assert_eq!(back.ecology.life.broods.len(), w.ecology.life.broods.len());
    w.step_days(0.2);
    back.step_days(0.2);
    assert_eq!(back.ecology.snail_tissue_g(), w.ecology.snail_tissue_g());
    assert_eq!(back.ecology.algae_cover, w.ecology.algae_cover);
}

#[test]
fn a_lone_cerith_does_not_breed() {
    let mut w = tank([0, 1, 0, 0, 0]);
    keep(&mut w, 60, 0.10, 1.0);
    assert!(w.ecology.life.broods.is_empty());
}

#[test]
fn stomatella_hide_by_day_and_graze_by_night() {
    hide_by_day_and_graze_by_night(tank([0, 0, 6]));
}

#[test]
fn collonista_hide_by_day_and_graze_by_night() {
    hide_by_day_and_graze_by_night(tank([0, 0, 0, 0, 0, 0, 12]));
}

fn hide_by_day_and_graze_by_night(mut w: ReefWorld) {
    keep(&mut w, 1, 0.05, 0.3);
    let (mut day_g, mut night_g) = (0.0, 0.0);
    let mut in_shade = 0;
    let mut seen = 0;
    for _ in 0..48 {
        let light = w
            .config
            .light
            .photoperiod
            .mean_intensity(w.hour_of_day(), 1.0);
        let before = w.ecology.life.eaten_g;
        live(&mut w, 1.0);
        let ate = w.ecology.life.eaten_g - before;
        if light > 0.05 {
            day_g += ate;
        } else {
            night_g += ate;
        }
        // Late in the day all have found a place
        if (15.0..17.0).contains(&w.hour_of_day()) {
            for s in &w.ecology.snails {
                seen += 1;
                in_shade += (w.light.peak_patch_par[s.patch_idx] < 40.0) as usize;
            }
        }
    }
    assert_eq!(day_g, 0.0);
    assert!(night_g > 0.0);
    assert!(
        in_shade * 4 >= seen * 3,
        "{in_shade} of {seen} in the shade"
    );
}

#[test]
fn nori_keeps_trochus_alive() {
    let mut w = tank([3, 0, 0, 0, 0]);
    w.set_daily_feed_grams(0.0);
    w.set_daily_nori_grams(0.06);
    keep(&mut w, 60, 0.0, 0.0);
    let c = w.telemetry().ecology.snail_condition[0];
    assert!(w.ecology.snails.len() == 3 && c > 0.8, "condition {c}");
    let life = &w.ecology.life;
    let eaten = life.nori_in_g - life.nori_out_g - life.nori_g as f64;
    assert!(eaten > 0.3, "ate {eaten} g of nori");
}

#[test]
fn dove_snails_multiply_from_capsules_on_rock_and_glass() {
    let mut w = tank([0, 0, 0, 4, 0]);
    keep(&mut w, 60, 0.10, 1.0);
    let t = w.telemetry().ecology;
    assert!(
        t.alive(SnailSpecies::Columbella) > 6,
        "{} dove snails",
        t.alive(SnailSpecies::Columbella)
    );
    let broods = &w.ecology.life.broods;
    assert!(broods.iter().any(|b| b.eggs_visible()));
    for b in broods {
        assert_ne!(
            w.baked.patches.material[b.patch],
            PatchMaterial::SandTop as u8
        );
        // Nothing to see once the young have crawled out
        assert_eq!(b.eggs_visible(), b.days_left > 45.0 - 33.0);
    }
}

#[test]
fn a_few_collonista_from_live_rock_become_many() {
    let mut w = tank([0, 0, 0, 0, 0, 0, 10]);
    keep(&mut w, 100, 0.40, 0.3);
    let e = &w.ecology;
    let many = e.snail_count(SnailSpecies::Collonista);
    assert!((30..=1000).contains(&many), "{many} Collonista");
    // They stay tiny
    let longest = e.snails.iter().map(|s| s.length_m()).fold(0.0, f32::max);
    assert!((0.004..0.0065).contains(&longest), "{longest} m");
    // And are gone without food
    keep(&mut w, 40, 0.0, 0.0);
    assert_eq!(w.ecology.snail_count(SnailSpecies::Collonista), 0);
}

#[test]
fn nassarius_come_out_for_food_and_dig_in_again() {
    let mut w = tank([0, 0, 0, 0, 4]);
    w.set_daily_feed_grams(0.0);
    let up = |w: &ReefWorld| w.ecology.snails.iter().filter(|s| s.emerged > 0.5).count();
    lay_table(&mut w, 0.0, 0.0);
    live(&mut w, 1.0);
    assert_eq!(up(&w), 0, "nothing to come out for");
    // Hungry enough to eat
    w.ecology.snails.iter_mut().for_each(|s| s.condition = 0.95);

    let feed = |w: &ReefWorld| {
        let on_sand: f32 = w.ecology.life.morsels.iter().map(|m| m.grams).sum();
        on_sand as f64 + w.ecology.life.eaten_g
    };
    let before = w.ecology.life.eaten_g;
    w.feed_pinch(0.2);
    assert!((feed(&w) - before - 0.08).abs() < 1e-5);
    live(&mut w, 0.1);
    // At the viewer's pace they dig themselves out within seconds
    for s in &mut w.ecology.snails {
        s.emerged = 0.0;
    }
    for _ in 0..60 {
        w.advance_snails_visual(0.05);
    }
    assert!(up(&w) >= 3, "only {} smelled it", up(&w));

    for _ in 0..12 {
        live(&mut w, 1.0);
    }
    let life = &w.ecology.life;
    assert!(life.eaten_g - before > 0.015, "ate {} g", life.eaten_g);
    for _ in 0..72 {
        live(&mut w, 1.0);
    }
    assert!(w.ecology.life.morsels.is_empty(), "the rest falls apart");
    assert_eq!(up(&w), 0, "still up without food");
}

#[test]
fn nassarius_live_on_the_daily_meal_and_outlast_a_month_without() {
    let mut w = tank([0, 0, 0, 0, 3]);
    let day = |w: &mut ReefWorld| (0..24).for_each(|_| live(w, 1.0));
    for _ in 0..40 {
        lay_table(&mut w, 0.0, 0.0);
        day(&mut w);
    }
    let fed = w.telemetry().ecology.snail_condition[4];
    assert!(fed > 0.9, "condition {fed} on the daily meal");
    w.set_daily_feed_grams(0.0);
    // One may die of age and feed the others, so look at how thin each gets rather than count them
    let mut thinnest = f32::MAX;
    for _ in 0..30 {
        lay_table(&mut w, 0.0, 0.0);
        day(&mut w);
        let conditions = w.ecology.snails.iter().map(|s| s.condition);
        thinnest = conditions.fold(thinnest, f32::min);
    }
    assert!(w.telemetry().ecology.alive(SnailSpecies::Nassarius) > 0);
    assert!(
        (STARVED + 0.2..fed - 0.1).contains(&thinnest),
        "condition {thinnest} without meals"
    );
}

#[test]
fn nassarius_eat_the_dead() {
    let mut w = tank([1, 0, 0, 0, 2]);
    w.set_daily_feed_grams(0.0);
    lay_table(&mut w, 0.0, 0.0);
    let snails = &mut w.ecology.snails;
    snails[0].health = 0.0;
    snails.iter_mut().for_each(|s| s.condition = 0.9);
    live(&mut w, 1.0);
    assert_eq!(w.ecology.life.died[0], 1);
    let body: f32 = w.ecology.life.morsels.iter().map(|m| m.grams).sum();
    assert!(body > 0.05, "{body} g of dead Trochus");
    let before = w.ecology.life.eaten_g;
    (0..12).for_each(|_| live(&mut w, 1.0));
    assert!(w.ecology.life.eaten_g - before > 0.01);
}

#[test]
fn nassarius_make_room_for_each_other_at_a_meal() {
    let mut w = tank([0, 0, 0, 0, 5]);
    lay_table(&mut w, 0.0, 0.0);
    w.feed_pinch(0.2);
    // A single piece, which all of them smell
    let w = &mut w;
    let patch = w.ecology.snails[0].patch_idx;
    w.ecology.life.morsels.truncate(1);
    w.ecology.life.morsels[0].patch = patch;
    w.feed_pinch(0.0);
    for _ in 0..3000 {
        w.advance_snails_visual(0.05);
    }
    let p = &w.baked.patches;
    let food = [p.pos_x[patch], p.pos_z[patch]];
    let gap = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let at: Vec<_> = w
        .ecology
        .snails
        .iter()
        .map(|s| [s.pos[0], s.pos[2]])
        .collect();
    let near = at.iter().filter(|a| gap(**a, food) < 0.04).count();
    assert!(near >= 2, "only {near} got there");
    for i in 0..at.len() {
        for j in 0..i {
            let d = gap(at[i], at[j]);
            assert!(d > 0.009, "{j} and {i} are {} mm apart", 1000.0 * d);
        }
    }
}

#[test]
fn hermit_crabs_clear_hair_algae_from_rock_and_sand() {
    // Three cannot keep up with what grows back, and with four it is down to where they happen to walk
    let mut w = tank([0, 0, 0, 0, 0, 5]);
    let level = |w: &ReefWorld| w.ecology.hair_g_m2.iter().map(|&g| g as f64).sum::<f64>();
    lay_table(&mut w, 0.0, 0.2);
    let n = w.ecology.n_patches;
    for i in 0..n {
        let p = &w.baked.patches;
        let sand_or_rock = PatchMaterial::from_u8(p.material[i]);
        let flat = matches!(
            sand_or_rock,
            PatchMaterial::SandTop | PatchMaterial::LiveRock
        ) && p.norm_y[i] > 0.6;
        w.ecology.hair_g_m2[i] = if flat { 10.0 } else { 0.0 };
    }
    let start = level(&w);
    let (mut rock, mut sand) = (0, 0);
    for _ in 0..80 {
        live(&mut w, 3.0);
        for s in &w.ecology.snails {
            match PatchMaterial::from_u8(w.baked.patches.material[s.patch_idx]) {
                PatchMaterial::LiveRock => rock += 1,
                PatchMaterial::SandTop => sand += 1,
                glass => panic!("a hermit crab on {glass:?}"),
            }
        }
    }
    let left = level(&w) / start;
    assert!(left < 0.5, "{left} of the hair algae left after 10 days");
    assert!(rock > 20 && sand > 20, "{rock} on rock, {sand} on sand");
    assert!(w.telemetry().ecology.snail_condition[5] > 0.95);
}

#[test]
fn hermit_crabs_and_nassarius_gnaw_a_dead_fish() {
    let left = |nassarius, hermits| {
        let mut w = tank([0, 0, 0, 0, nassarius, hermits]);
        w.set_daily_feed_grams(0.0);
        lay_table(&mut w, 0.0, 0.0);
        let p = &w.baked.patches;
        let sand = |&i: &usize| {
            PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop
                && w.flow.bulk_fluid_frac[p.bulk_cell_idx[i] as usize] > 0.5
        };
        let patch = (0..p.len()).filter(sand).nth(100).unwrap();
        // 4 g fresh
        let c = 4.0 * 0.0095;
        w.shrimps.remains.push(Remains {
            of: RemainsOf::Fish(FishSpecies::Clownfish),
            patch,
            normal: [0.0, 1.0, 0.0],
            heading: [1.0, 0.0, 0.0],
            length_m: 0.06,
            food: Cnp {
                c,
                n: c / 4.4,
                p: c / 42.0,
            },
            lime_mol: 0.0,
            age: 0.0,
        });
        w.step_days(2.0);
        assert!(w.ecology.life.morsels.is_empty());
        let kept = w.shrimps.remains.iter().map(|r| r.food.c).sum::<f64>();
        kept / c
    };
    let (alone, gnawed) = (left(0, 0), left(5, 6));
    println!("left {alone} without, {gnawed} with");
    assert!(alone > 0.9 && gnawed < alone - 0.05, "{alone} {gnawed}");
}

#[test]
fn hermit_crabs_eat_the_dead_and_starve_without_food() {
    let mut w = tank([1, 0, 0, 0, 0, 3]);
    w.set_daily_feed_grams(0.0);
    lay_table(&mut w, 0.0, 0.0);
    let snails = &mut w.ecology.snails;
    snails[0].health = 0.0;
    snails.iter_mut().for_each(|s| s.condition = 0.9);
    live(&mut w, 1.0);
    let body: f32 = w.ecology.life.morsels.iter().map(|m| m.grams).sum();
    assert!(body > 0.05, "{body} g of dead Trochus");
    let before = w.ecology.life.eaten_g;
    (0..12).for_each(|_| live(&mut w, 1.0));
    assert!(w.ecology.life.eaten_g - before > 0.01);
    keep(&mut w, 40, 0.0, 0.0);
    assert_eq!(w.ecology.life.died[5], 3);
}

/// A tank with only `n` animals of one species.
fn tank_of(species: SnailSpecies, n: usize) -> ReefWorld {
    let mut counts = [0; SnailSpecies::ALL.len()];
    counts[species as usize] = n;
    tank(counts)
}

#[test]
fn emerald_crabs_hide_by_day_and_graze_by_night() {
    hide_by_day_and_graze_by_night(tank_of(SnailSpecies::EmeraldCrab, 4));
}

#[test]
fn brittle_stars_hide_by_day_and_graze_by_night() {
    hide_by_day_and_graze_by_night(tank_of(SnailSpecies::BrittleStar, 4));
}

#[test]
fn serpent_stars_hide_by_day_and_graze_by_night() {
    hide_by_day_and_graze_by_night(tank_of(SnailSpecies::SerpentStar, 4));
}

#[test]
fn a_crab_grows_only_when_it_slips_out_of_its_shell() {
    let mut w = tank_of(SnailSpecies::EmeraldCrab, 1);
    let start = w.ecology.snails[0].length_m();
    let (mut size, mut steps) = (start, 0);
    for _ in 0..140 {
        keep(&mut w, 1, 0.5, 3.0);
        let now = w.ecology.snails[0].length_m();
        steps += (now > size) as usize;
        assert!(now >= size && now < 1.15 * size, "from {size} to {now}");
        size = now;
    }
    println!(
        "{:.1} mm to {:.1} mm in {steps} molts",
        1e3 * start,
        1e3 * size
    );
    assert!((1..=4).contains(&steps), "{steps} molts in 140 days");
    let life = &w.ecology.life;
    assert_eq!(life.died[SnailSpecies::EmeraldCrab as usize], 0);
    let left = life.imported_g + life.absorbed_g
        - life.respired_g
        - life.exported_g
        - w.ecology.snail_tissue_g();
    assert!(left.abs() < 1e-3, "{left} g lost");
}

#[test]
fn hermit_crabs_cast_their_skin() {
    let mut w = tank_of(SnailSpecies::HermitCrab, 1);
    let size = w.ecology.snails[0].length_m();
    keep(&mut w, 1, 0.5, 3.0);
    assert_eq!(w.ecology.snails[0].length_m(), size);
    w.ecology.snails[0].rested_days = 1000.0;
    w.step_seconds(3600.0);
    assert_eq!(w.shrimps.remains[0].of, RemainsOf::HermitMolt);
    assert!(w.ecology.snails[0].shell_is_soft());
    assert!(w.ecology.snails[0].length_m() >= size);
}

#[test]
fn small_patches_do_not_hold_a_trochus_back() {
    /// A thin film, too little to fill it (share of the ground covered).
    const THIN: f32 = 0.02;
    let mut w = tank_of(SnailSpecies::Trochus, 1);
    let grazed = |w: &ReefWorld| w.ecology.cumulative_grazed_m2;
    let (mut hours, mut m2) = (0, 0.0);
    while hours < 24 {
        // The same everywhere, whatever it has eaten
        w.ecology.algae_cover.fill(0.0);
        let n = w.baked.patches.pos_x.len();
        w.ecology.algae_cover[ALGAE_TURF * n..(ALGAE_TURF + 1) * n].fill(THIN);
        let before = grazed(&w);
        w.step_seconds(3600.0);
        m2 += (grazed(&w) - before) / THIN as f64;
        hours += 1;
    }
    let sheet = SnailSpecies::Trochus.traits();
    let size = w.ecology.snails[0].shell_scale;
    let should = (sheet.graze_m2_per_day * size * size) as f64;
    println!("{m2:.4} m2 of {should:.4}");
    // Part of its way leads over ground that it has just grazed
    assert!(m2 > 0.5 * should && m2 < should, "{m2} of {should}");
}

#[test]
fn the_shed_shell_of_a_crab_lies_about_and_dissolves() {
    let mut w = tank_of(SnailSpecies::EmeraldCrab, 1);
    let crab = &mut w.ecology.snails[0];
    crab.rested_days = 1000.0;
    let at = crab.patch_idx;
    w.step_seconds(3600.0);
    let shed = &w.shrimps.remains[0];
    assert_eq!(shed.of, RemainsOf::CrabMolt);
    assert!(shed.food.c > 0.0 && shed.lime_mol > 0.0);
    assert!(w.ecology.snails[0].shell_is_soft());
    let lime = shed.lime_mol;
    let p = &w.baked.patches;
    let (a, b) = (shed.patch, at);
    let d = (p.pos_x[a] - p.pos_x[b]).hypot(p.pos_z[a] - p.pos_z[b]);
    assert!(d < 0.2, "{d} m away");
    // Its new shell takes lime from the water while the old one gives some back
    w.step_days(1.0);
    let laid = w.ecology.life.shell_mol;
    assert!(laid > 0.6 * lime && laid < 1.4 * lime, "{laid} of {lime}");
    assert!(w.shrimps.remains[0].lime_mol < lime);
}

#[test]
fn brittle_stars_live_on_waste_and_never_climb_glass() {
    live_on_waste_and_never_climb_glass(SnailSpecies::BrittleStar);
}

#[test]
fn serpent_stars_live_on_waste_and_never_climb_glass() {
    live_on_waste_and_never_climb_glass(SnailSpecies::SerpentStar);
}

fn live_on_waste_and_never_climb_glass(species: SnailSpecies) {
    let mut w = tank_of(species, 4);
    for _ in 0..30 {
        keep(&mut w, 1, 0.02, 1.0);
        for s in &w.ecology.snails {
            let on = PatchMaterial::from_u8(w.baked.patches.material[s.patch_idx]);
            assert!(matches!(
                on,
                PatchMaterial::LiveRock | PatchMaterial::SandTop
            ));
        }
    }
    let t = w.telemetry().ecology;
    let fed = t.snail_condition[species as usize];
    assert!(fed > 1.0, "condition {fed}");
    keep(&mut w, 60, 0.0, 0.0);
    // Those that are left live on what the dead leave
    let left = w.telemetry().ecology.alive(species);
    assert!(left < 4, "{left} left without food");
}

#[test]
fn a_turbo_eats_more_hair_algae_than_an_astraea() {
    let eaten = |species| {
        let mut w = tank_of(species, 4);
        lay_table(&mut w, 0.0, 0.0);
        for i in 0..w.ecology.n_patches {
            let p = &w.baked.patches;
            let rock = PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock;
            w.ecology.hair_g_m2[i] = if rock && p.norm_y[i] > 0.6 { 10.0 } else { 0.0 };
        }
        (0..40).for_each(|_| live(&mut w, 3.0));
        w.ecology.life.eaten_g
    };
    let (turbo, astraea) = (eaten(SnailSpecies::Turbo), eaten(SnailSpecies::Astraea));
    println!("{turbo} g eaten by Turbo, {astraea} g by Astraea");
    assert!(
        astraea > 0.1 && turbo > 1.1 * astraea,
        "{turbo} against {astraea}"
    );
}

#[test]
fn star_snails_live_on_algae_and_starve_without() {
    let mut w = tank_of(SnailSpecies::StarSnail, 4);
    keep(&mut w, 20, 1.0, 0.0);
    let t = w.telemetry().ecology;
    let fed = t.snail_condition[SnailSpecies::StarSnail as usize];
    assert!(fed > 1.0, "condition {fed}");
    keep(&mut w, 90, 0.0, 0.0);
    let left = w.telemetry().ecology.alive(SnailSpecies::StarSnail);
    assert!(left < 4, "{left} left without food");
}

#[test]
fn crabs_and_stars_survive_a_save() {
    let mut w = tank([1; SnailSpecies::ALL.len()]);
    w.step_days(0.5);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    for w in [&mut w, &mut back] {
        w.step_days(1.0);
    }
    let of = |w: &ReefWorld| -> Vec<_> {
        let all = w.ecology.snails.iter();
        all.map(|s| (s.species, s.patch_idx, s.condition, s.rested_days))
            .collect()
    };
    assert_eq!(of(&w), of(&back));
}
