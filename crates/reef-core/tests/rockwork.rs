//! Rocks can be moved, taken out and put in while the tank runs, and what lives on them goes along.

use reef_core::coral::StonySpecies;
use reef_core::rockwork::Rider;
use reef_core::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
use reef_core::stock::Kind;
use reef_core::urchin::UrchinSpecies;
use reef_core::{
    FishSpecies, FlowSolveOptions, LightSolveOptions, ReefWorld, ShrimpSpecies, TankConfig,
};
use reef_kernels::PatchMaterial;
use reef_procgen::{AquascapeField, RockArchetype, RockPiece};

fn quick() -> (FlowSolveOptions, LightSolveOptions) {
    (
        FlowSolveOptions {
            coarse_steps: 60,
            warmup_steps: 40,
            average_steps: 20,
            ..Default::default()
        },
        LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 2,
            volume_samples: 2,
            ..Default::default()
        },
    )
}

fn rearrange(w: &mut ReefWorld, pieces: Vec<RockPiece>, riders: &[Rider]) {
    let (flow, light) = quick();
    w.rearrange_rocks(pieces, riders, flow, light);
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len() as f32
}

/// Everything that names a patch names one that is there, and nothing has gone wrong in the water.
fn check(w: &ReefWorld) {
    let n = w.baked.patches.len();
    assert_eq!(w.ecology.n_patches, n);
    assert_eq!(w.cca.n_patches, n);
    assert_eq!(w.light.n_patches, n);
    assert!(w.ecology.snails.iter().all(|s| s.patch_idx < n));
    assert!(w.urchins.urchins.iter().all(|u| u.patch_idx < n));
    assert!(w
        .shrimps
        .shrimps
        .iter()
        .all(|s| s.patch_idx < n && s.home < n));
    assert!(w.bulk_chem.conc.iter().all(|c| c.is_finite() && *c >= 0.0));
    assert!(w.thermal.temp_c.iter().all(|t| (20.0..32.0).contains(t)));
    let rock = PatchMaterial::LiveRock as u8;
    for c in &w.corals.colonies {
        assert_eq!(w.baked.patches.material[c.patch], rock);
        let gap = w.baked.field.eval_rock_sdf(c.anchor).abs();
        assert!(gap < 0.006, "{gap} m between a colony and its rock");
    }
}

#[test]
fn rocks_move_with_what_lives_on_them() {
    let (flow, light) = quick();
    let mut w = ReefWorld::build(TankConfig::default(), flow, light);
    w.set_stony_coral(StonySpecies::Stylophora, 2);
    w.set_shrimps(ShrimpSpecies::Amboinensis, 1);
    w.set_fishes(FishSpecies::Firefish, 1);
    w.set_urchins(UrchinSpecies::Tripneustes, 1);
    w.set_cucumbers(1);
    w.step_seconds(3600.0);
    let nitrate = mean(&w.bulk_chem.conc);

    // The same rocks again: nothing on them changes
    let rocks = w.config.aquascape.pieces.clone();
    let before = w.clone();
    rearrange(&mut w, rocks.clone(), &[]);
    check(&w);
    assert_eq!(w.cca.cover, before.cca.cover);
    assert_eq!(w.ecology.algae_cover, before.ecology.algae_cover);
    assert_eq!(w.sand.h, before.sand.h);
    assert_eq!(
        w.corals.colonies[0].anchor,
        before.corals.colonies[0].anchor
    );
    assert_eq!(w.corals.total().c, before.corals.total().c);
    assert_eq!(w.bulk_chem.conc, before.bulk_chem.conc);

    // All of them 2 cm to the left and turned a little: corals and crusts go with them
    let by = [-0.02, 0.0, 0.0];
    let mut moved = rocks.clone();
    for p in &mut moved {
        for k in 0..3 {
            p.position[k] += by[k];
        }
    }
    rearrange(&mut w, moved.clone(), &[]);
    check(&w);
    assert_eq!(w.corals.colonies.len(), 2);
    for (now, was) in w.corals.colonies.iter().zip(&before.corals.colonies) {
        assert!((now.anchor[0] - was.anchor[0] - by[0]).abs() < 1e-4);
        assert!((now.anchor[1] - was.anchor[1]).abs() < 1e-4);
    }
    let cover = |w: &ReefWorld| -> f32 {
        let p = &w.baked.patches;
        (0..p.len())
            .map(|i| w.cca.total_cover[i] * p.area_m2[i])
            .sum()
    };
    assert!((cover(&w) / cover(&before) - 1.0).abs() < 0.25);
    assert!((mean(&w.bulk_chem.conc) / nitrate - 1.0).abs() < 0.02);
    for _ in 0..3 {
        w.step_seconds(3600.0);
    }
    check(&w);

    // It can be saved as it lies now
    let again = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
    assert_eq!(again.baked.patches.len(), w.baked.patches.len());
    assert_eq!(again.baked.field.pieces, moved);

    // Taking a rock out takes the corals on it out
    let foot = w.corals.colonies[0].anchor;
    let gap = |p: &RockPiece| AquascapeField::eval_piece_sdf(p, foot);
    let under = moved
        .iter()
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
        .unwrap()
        .id;
    let seed = w.corals.colonies[0].seed;
    let mut fewer = moved.clone();
    fewer.retain(|p| p.id != under);
    rearrange(&mut w, fewer, &[]);
    check(&w);
    assert!(w.corals.colonies.iter().all(|c| c.seed != seed));

    // One rock alone, and then another that comes with a coral
    let mut one = vec![moved[0].clone()];
    rearrange(&mut w, one.clone(), &[]);
    check(&w);
    let mut other = moved[1].clone();
    other.id = 99;
    other.position[0] = 0.45;
    one.push(other);
    let rider = Rider {
        rock: 99,
        kind: Kind::Stony(StonySpecies::Montipora),
        form: 2,
    };
    let had = w.corals.colonies.len();
    rearrange(&mut w, one, &[rider]);
    check(&w);
    assert_eq!(w.corals.colonies.len(), had + 1);
    let c = w.corals.colonies.last().unwrap();
    assert_eq!((c.species, c.form), (StonySpecies::Montipora, 2));
    assert!(c.anchor[0] > 0.35);
    w.step_seconds(3600.0);
    check(&w);
}

/// Bed cells without sand below the underside of a rock.
fn hollows(centre_y: f32) -> usize {
    let mut config = TankConfig::default();
    let stone = RockPiece {
        id: 1,
        seed: 0x5eed,
        archetype: RockArchetype::Boulder,
        position: [0.30, centre_y, 0.20],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [0.10, 0.06, 0.10],
        cavity_strength: 0.8,
        strata_bias: 0.4,
        cluster_id: 0,
    };
    config.aquascape.pieces = vec![stone];
    let (flow, light) = quick();
    let w = ReefWorld::build(config, flow, light);
    let (bed, d) = (&w.config.bed, w.sand_chem.dims);
    let cols = d.columns();
    let dy = bed.sand_mean_depth_m / d.n_sand_layers as f32;
    (cols..w.sand_chem.rock.len())
        .filter(|&i| {
            let y = bed.plenum_height_m + ((i / cols) as f32 - 0.5) * dy;
            w.sand_chem.rock[i] && y < w.baked.rock_in_bed_2d[i % cols][0]
        })
        .count()
}

#[test]
fn poured_sand_does_not_fill_the_hollow_under_a_rock() {
    let bed = TankConfig::default().bed;
    let surface = bed.plenum_height_m + bed.sand_mean_depth_m;
    let on_the_plenum = hollows(bed.plenum_height_m + 0.055);
    let on_the_sand = hollows(surface + 0.05);
    assert!(on_the_plenum > 5, "{on_the_plenum} cells without sand");
    assert_eq!(on_the_sand, 0);
}
