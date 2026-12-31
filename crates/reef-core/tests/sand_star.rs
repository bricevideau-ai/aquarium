//! Sand-sifting stars: atoms kept, buried and out with the tide, on open sand only, the worms they eat, hunger, saves.

use reef_core::cucumber::SandFlat;
use reef_core::matter::Cnp;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_MG, SP_O2, SP_PO4, SP_TAN};
use reef_kernels::PatchMaterial;

const HOUR: f32 = 1.0 / 24.0;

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

/// Step only the stars by an hour at `day`, with `waste` (g/m2) on the sand first; what they gave to the water goes to
/// `given`, per species (mol).
fn hour(w: &mut ReefWorld, day: f32, waste: f32, given: &mut [f64; N_SPECIES]) {
    let nb = w.baked.bulk_dims.len();
    for i in sand_patches(w) {
        w.ecology.detritus_g_m2[i] += waste;
    }
    let mut flux = vec![0.0; N_SPECIES * nb];
    w.sand_stars.step(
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
        day,
        3600.0,
        &mut flux,
    );
    for (sp, g) in given.iter_mut().enumerate() {
        let of = flux[sp * nb..(sp + 1) * nb].iter();
        *g += of.map(|f| *f as f64).sum::<f64>();
    }
}

fn days(w: &mut ReefWorld, n: usize, waste_a_day: f32) -> [f64; N_SPECIES] {
    let mut given = [0.0; N_SPECIES];
    for h in 0..24 * n {
        hour(w, h as f32 * HOUR, waste_a_day * HOUR, &mut given);
    }
    given
}

/// Food on and in the sand (mol).
fn food(w: &ReefWorld) -> Cnp {
    let e = &w.ecology;
    let n = e.n_patches;
    let buried = w.sand_chem.buried_detritus_g.iter();
    let mut waste: f64 = buried.map(|g| *g as f64).sum();
    let mut film = 0.0;
    for i in 0..n {
        let a = w.baked.patches.area_m2[i] as f64;
        waste += e.detritus_g_m2[i] as f64 * a;
        film += (e.algae_cover[i] * 1.8 + e.algae_cover[2 * n + i] * 4.2) as f64 * a;
    }
    let p = e.detritus_params;
    Cnp {
        c: (waste + film) * p.mol_c_per_g as f64,
        n: (waste + 0.7 * film) * p.mol_n_per_g as f64,
        p: (waste + 0.7 * film) * p.mol_p_per_g as f64,
    }
}

#[test]
fn a_star_loses_no_atoms_and_stirs_the_sand() {
    let mut w = fast_world();
    for i in sand_patches(&w) {
        w.ecology.detritus_g_m2[i] = 0.5;
    }
    w.ecology.infauna_density.fill(0.6);
    // What the worms live in
    w.sand_chem.buried_detritus_g.fill(0.01);
    w.set_sand_stars(1);
    let star = &w.sand_stars.stars[0];
    assert!((4.0..6.0).contains(&star.fresh_g()));
    let (before, held, litter) = (food(&w), w.sand_stars.total(), w.macroalga.litter);
    let (volume, stirred) = (w.sand.total_volume_m3(), w.sand.counters.animals_m3);
    let worms: f32 = w.ecology.infauna_density.iter().sum();

    let water = days(&mut w, 10, 0.0);
    let (after, holds, l) = (food(&w), w.sand_stars.total(), w.macroalga.litter);
    for (what, eaten, held, out) in [
        (
            "C",
            before.c - after.c,
            holds.c - held.c,
            // Carbon that goes into its skeleton comes from the water
            water[SP_DIC] - water[SP_CA] - water[SP_MG] + l.c - litter.c,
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
            (eaten - held - out).abs() < 0.01 * eaten.max(1e-5),
            "{what}: food lost {eaten:.3e}, holds {held:.3e}, gave {out:.3e}"
        );
    }
    assert!(water[SP_O2] < 0.0);
    let t = w.sand_stars.telemetry();
    let left: f32 = w.ecology.infauna_density.iter().sum();
    println!("{} g of worms, {:.3} of them left", t.worms_g, left / worms);
    assert!(t.worms_g > 0.0 && left < worms);
    assert!((w.sand.total_volume_m3() - volume).abs() < 1e-5 * volume);
    // It stirs the sand, but digs no holes
    let change = w.sand.stats().change_max_mm;
    let turned = (w.sand.counters.animals_m3 - stirred) * 1e6;
    println!("{turned:.0} cm3 stirred, change at most {change:.1} mm");
    assert!(turned > 100.0 && change < 6.0, "{turned} cm3, {change} mm");
}

#[test]
fn it_keeps_to_open_sand_and_is_out_at_low_water_only() {
    let mut w = fast_world();
    w.set_sand_stars(2);
    let (lx, lz) = (w.baked.field.tank.length_x, w.baked.field.tank.depth_z);
    let (mut out, mut by_day) = (0, 0);
    let mut given = [0.0; N_SPECIES];
    const HOURS: usize = 24 * 10;
    for h in 0..HOURS {
        let was = w.sand_stars.stars[0].walked_m;
        hour(&mut w, h as f32 * HOUR, 0.02, &mut given);
        let up = w.sand_stars.stars[0].buried < 0.5;
        out += up as usize;
        by_day += (up && (8..20).contains(&(h % 24))) as usize;
        assert_eq!(up, w.sand_stars.stars[0].walked_m > was);
        for s in &w.sand_stars.stars {
            let [x, z] = s.pos;
            let r = 0.5 * s.arm_m;
            assert!(x > r && x < lx - r && z > r && z < lz - r, "{x} {z}");
            let y = w.sand.height_at(x, z);
            let rock = w.baked.field.eval_rock_sdf([x, y + 0.005, z]);
            assert!(rock > 0.35 * s.arm_m, "{rock} m from rock");
        }
    }
    let share = out as f32 / HOURS as f32;
    println!("out {share:.2} of the time, {by_day} of {out} hours by day");
    assert!((0.3..0.7).contains(&share));
    assert!(by_day * 4 > out && by_day * 4 < 3 * out);
    let walked = w.sand_stars.stars[0].walked_m;
    assert!((15.0..130.0).contains(&walked), "{walked} m in 10 days");
}

#[test]
fn it_grows_when_fed_and_starves_on_bare_sand() {
    let mut w = fast_world();
    w.set_sand_stars(1);
    days(&mut w, 60, 2.0);
    let fed = w.sand_stars.telemetry();
    println!("fed: {fed:?}");
    // 35 mm grow some 1.2 mm a month in the wild
    assert!((36.0..38.5).contains(&fed.arm_mm), "{} mm", fed.arm_mm);
    assert!(fed.condition > 0.95, "{}", fed.condition);

    let mut lasted = 0;
    while w.sand_stars.telemetry().alive > 0 && lasted < 400 {
        for i in 0..w.ecology.n_patches {
            w.ecology.detritus_g_m2[i] = 0.0;
        }
        w.ecology.algae_cover.fill(0.0);
        w.sand_chem.buried_detritus_g.fill(0.0);
        w.ecology.infauna_density.fill(0.0);
        days(&mut w, 1, 0.0);
        lasted += 1;
    }
    println!("starved after {lasted} days");
    // Keepers tell of months
    assert!((40..400).contains(&lasted), "{lasted} days");
    assert_eq!(w.sand_stars.telemetry().starved, 1);
}

#[test]
fn stars_are_saved_and_taken_out() {
    let mut w = fast_world();
    w.set_sand_stars(2);
    w.step_days(0.6);
    let mut back = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(back.sand_stars.stars.len(), 2);
    w.step_days(0.5);
    back.step_days(0.5);
    for (a, b) in back.sand_stars.stars.iter().zip(&w.sand_stars.stars) {
        assert_eq!((a.pos, a.arm_m, a.soft.c), (b.pos, b.arm_m, b.soft.c));
    }
    assert_eq!(back.sand.h, w.sand.h);
    assert_eq!(back.bulk_chem.conc, w.bulk_chem.conc);

    let held = w.sand_stars.total();
    w.set_sand_stars(0);
    assert!((w.sand_stars.exported.n - held.n).abs() < 1e-12);
    assert!(w.sand_stars.stars.is_empty());
}

#[test]
fn it_glides_between_steps() {
    let mut w = fast_world();
    w.set_sand_stars(1);
    // Low water at the start: it is out, and goes a little with every picture
    let mut before = w.sand_stars.stars[0].pos;
    let mut way = 0.0;
    for _ in 0..600 {
        w.advance_snails_visual(1.0 / 60.0);
        let now = w.sand_stars.stars[0].pos;
        let d = (now[0] - before[0]).hypot(now[1] - before[1]);
        assert!(d < 2e-5, "{d} m in a sixtieth of a second");
        way += d;
        before = now;
    }
    assert!(way > 5e-4, "{way} m in ten seconds");
}
