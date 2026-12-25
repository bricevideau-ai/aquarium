//! Corals put in, moved and taken out by hand.

use reef_core::coral::StonySpecies;
use reef_core::mat_coral::MatSpecies;
use reef_core::planting::{CoralId, Refusal, Target};
use reef_core::stock::Kind;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

fn tank() -> ReefWorld {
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

/// Patches where `kind` can stand, well apart from each other.
fn spots(w: &ReefWorld, kind: Kind, n: usize) -> Vec<usize> {
    let mut found: Vec<([f32; 3], usize)> = Vec::new();
    for i in 0..w.baked.patches.len() {
        let s = w.spot_for(kind, i, None).expect("a coral");
        let far = |q: &[f32; 3]| (0..3).map(|k| (q[k] - s.at[k]).powi(2)).sum::<f32>() > 0.0064;
        if s.refusal.is_none() && found.iter().all(|(q, _)| far(q)) {
            found.push((s.at, i));
        }
    }
    assert!(found.len() >= n, "only {} spots", found.len());
    found.truncate(n);
    found.into_iter().map(|f| f.1).collect()
}

#[test]
fn corals_go_where_they_are_put() {
    let mut w = tank();
    let stony = Kind::Stony(StonySpecies::Seriatopora);
    let s = spots(&w, stony, 4);
    for (k, &i) in s[..3].iter().enumerate() {
        assert!(w.plant_coral(stony, i, 3 - k as u8));
        assert_eq!(w.corals.colonies[k].patch, i);
        assert_eq!(w.corals.colonies[k].form, 3 - k as u8);
    }
    // Not on top of each other, nor on sand
    let taken = w.spot_for(stony, s[0], None).unwrap();
    assert_eq!(taken.refusal, Some(Refusal::NoRoom));
    assert!(!w.plant_coral(stony, s[0], 0));

    // One in the middle goes, a new one is told apart from the others
    let id = CoralId::Stony(w.corals.colonies[1].seed);
    w.take_out_coral(id, false);
    assert_eq!(w.coral(id), None);
    assert!(w.plant_coral(stony, s[1], 1));
    let mut seeds: Vec<u32> = w.corals.colonies.iter().map(|c| c.seed).collect();
    seeds.sort();
    seeds.dedup();
    assert_eq!(seeds.len(), 3);
    assert_eq!(w.config.corals.seriatopora, 3);

    // Moved whole: same shape, other place, nothing gained or lost
    let before = w.corals.colonies[0].clone();
    let total = w.corals.total();
    assert!(w.move_coral(CoralId::Stony(before.seed), s[3]));
    let after = &w.corals.colonies[0];
    assert_eq!(after.patch, s[3]);
    let shape = |c: &reef_core::coral::Colony, b: usize, k: usize| {
        c.branches[b].nodes.last().unwrap().pos[k] - c.anchor[k]
    };
    for b in 0..before.branches.len() {
        for k in 0..3 {
            assert!((shape(&before, b, k) - shape(after, b, k)).abs() < 1e-5);
        }
    }
    assert_eq!(total, w.corals.total());

    // A mat: every fragment in its colour, also after an earlier one is gone
    let zoa = Kind::Mat(MatSpecies::Zoanthus);
    let z = spots(&w, zoa, 3);
    for (&i, form) in z.iter().zip([5, 0, 6]) {
        assert!(w.plant_coral(zoa, i, form));
    }
    let forms = |w: &ReefWorld| {
        let mut f: Vec<usize> = w.mat_corals.heads.iter().map(|h| h.form() % 8).collect();
        f.dedup();
        f
    };
    assert_eq!(forms(&w), [5, 0, 6]);
    let first = CoralId::Mat(w.mat_corals.heads[0].seed);
    w.take_out_coral(first, true);
    assert_eq!(forms(&w), [0, 6]);
    assert_eq!(w.mat_corals.founders(MatSpecies::Zoanthus), 2);
    let head = CoralId::Mat(w.mat_corals.heads[0].seed);
    assert!(w.move_coral(head, z[0]));
    assert_eq!(w.coral(head), Some((zoa, z[0])));

    // The pointer finds a coral from above, and next to it the rock
    let nodes = w.corals.colonies[0].nodes().map(|n| n.pos);
    let tip = nodes.max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    let down = [0.0, -1.0, 0.0];
    let hit = w.point_at([tip[0], tip[1] + 0.01, tip[2]], down, 2.0);
    assert!(matches!(hit, Some(Target::Coral(CoralId::Stony(_), _))));
    let corner = w.point_at([0.05, 0.6, 0.35], down, 2.0);
    let Some(Target::Patch(i, p)) = corner else {
        panic!("{corner:?}");
    };
    assert_eq!(
        w.spot_for(zoa, i, None).unwrap().refusal,
        Some(Refusal::NotOnRock)
    );
    assert!((p[1] - w.baked.field.sand_height(p[0], p[2])).abs() < 0.002);
    // They live on
    w.step_seconds(3600.0);
    assert_eq!(w.corals.colonies.len(), 3);
}
