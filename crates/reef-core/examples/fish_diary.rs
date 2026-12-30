//! What each fish does with its time in the viewer: a table to hold against descriptions of the real
//! ones. `cargo run --release -p reef-core --example fish_diary -- [seed] [seconds]`

use reef_core::coral::StonySpecies;
use reef_core::fish::FishSpecies;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

/// One firefish pair, both tangs, and the usual groups of the others.
const STOCK: [(FishSpecies, usize); 7] = [
    (FishSpecies::Firefish, 2),
    (FishSpecies::YellowTang, 1),
    (FishSpecies::PurpleTang, 1),
    (FishSpecies::Clownfish, 2),
    (FishSpecies::Anthias, 3),
    (FishSpecies::Cardinalfish, 3),
    (FishSpecies::Wrasse, 1),
];
const ACTS: [&str; 7] = ["Hover", "Snap", "Pick", "Flee", "Retire", "InHole", "Visit"];

#[derive(Clone, Default)]
struct Day {
    acts: [usize; ACTS.len()],
    still: usize,
    way: f32,
    bites: usize,
    open: bool,
    lo: [f32; 3],
    hi: [f32; 3],
    rock: f32,
    home: f32,
    mate: f32,
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

fn main() {
    let arg = |k: usize| std::env::args().nth(k).and_then(|a| a.parse::<u32>().ok());
    let (seed, seconds) = (arg(1).unwrap_or(42), arg(2).unwrap_or(240));
    let mut cfg = TankConfig::default();
    cfg.aquascape.seed = seed as _;
    for (species, n) in STOCK {
        cfg.cleanup_crew.fishes[species as usize] = n;
    }
    let mut w = ReefWorld::build(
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
    );
    w.set_stony_coral(StonySpecies::Torch, 3);
    // Noon
    w.sim_time_s = 5.0 * 3600.0;
    const DT: f32 = 1.0 / 30.0;
    for _ in 0..30 * 10 {
        w.advance_snails_visual(DT);
    }
    let n = w.fishes.fishes.len();
    let mut days = vec![Day::default(); n];
    for (d, f) in days.iter_mut().zip(&w.fishes.fishes) {
        (d.lo, d.hi) = (f.pos, f.pos);
    }
    let steps = 30 * seconds as usize;
    for _ in 0..steps {
        let before: Vec<_> = w.fishes.fishes.iter().map(|f| f.pos).collect();
        w.advance_snails_visual(DT);
        for (i, f) in w.fishes.fishes.iter().enumerate() {
            let d = &mut days[i];
            let act = format!("{:?}", f.motion);
            let act = ACTS.iter().position(|a| act.contains(&format!("act: {a}")));
            d.acts[act.expect("an act")] += 1;
            let step = gap(f.pos, before[i]) / f.length_m;
            d.way += step;
            d.still += (step / DT < 0.2) as usize;
            let open = f.drive().gape > 0.5;
            d.bites += (open && !d.open) as usize;
            d.open = open;
            for k in 0..3 {
                d.lo[k] = d.lo[k].min(f.pos[k]);
                d.hi[k] = d.hi[k].max(f.pos[k]);
            }
            d.rock += w.baked.field.eval_rock_sdf(f.pos);
            d.home += gap(f.pos, f.home.hole);
            let mates = w.fishes.fishes.iter().enumerate();
            let mates = mates.filter(|(j, o)| *j != i && o.species == f.species);
            let near = mates
                .map(|(_, o)| gap(o.pos, f.pos))
                .fold(f32::NAN, f32::min);
            d.mate += near / f.length_m;
        }
    }
    println!("fish            lengths/s still% bites/min span(cm: x y z)   rock cm  home cm  mate(l)  acts %: {ACTS:?}");
    let part = |k: usize| 100.0 * k as f32 / steps as f32;
    for (d, f) in days.iter().zip(&w.fishes.fishes) {
        let span: Vec<_> = (0..3)
            .map(|k| format!("{:3.0}", 100.0 * (d.hi[k] - d.lo[k])))
            .collect();
        let acts: Vec<_> = d.acts.iter().map(|k| format!("{:3.0}", part(*k))).collect();
        let mean = |x: f32| x / steps as f32;
        println!(
            "{:15} {:8.2} {:6.0} {:8.1}   {}   {:7.1} {:8.1} {:8.1}  {}",
            format!("{:?}", f.species),
            d.way / seconds as f32,
            part(d.still),
            60.0 * d.bites as f32 / seconds as f32,
            span.join(" "),
            100.0 * mean(d.rock),
            100.0 * mean(d.home),
            mean(d.mate),
            acts.join(" "),
        );
    }
    // Evening: who goes in at which light
    let mut inside = vec![None; n];
    let photo = w.config.light.photoperiod;
    let mut t = 9.5 * 3600.0;
    while t < 11.5 * 3600.0 {
        w.sim_time_s = t;
        for _ in 0..30 * 10 {
            w.advance_snails_visual(DT);
        }
        for (i, f) in w.fishes.fishes.iter().enumerate() {
            if !f.motion.in_hole() {
                inside[i] = None;
            } else if inside[i].is_none() {
                inside[i] = Some((t / 3600.0, photo.intensity_at_hour(w.hour_of_day())));
            }
        }
        t += 300.0;
    }
    for (at, f) in inside.iter().zip(&w.fishes.fishes) {
        println!("{:?}: in at {at:?} (h, light)", f.species);
    }
}
