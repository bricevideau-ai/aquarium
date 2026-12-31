//! What limits each seaweed: put one in, step only the seaweeds in water that stays as it is, and print how it
//! does. `NO3`, `TAN` and `PO4` set the water (umol/L), `DAYS` how long, `ONLY` one species by its key.

use reef_core::macroalga::MacroalgaConfig;
use reef_core::seaweed::SeaweedSpecies;
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};
use reef_kernels::chem::{N_SPECIES, SP_NO3, SP_PO4, SP_TAN};

fn env(name: &str, or: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

fn main() {
    let config = TankConfig {
        macroalga: MacroalgaConfig {
            sargassum: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut start = ReefWorld::build(
        config,
        FlowSolveOptions::default(),
        LightSolveOptions::default(),
    );
    let nb = start.baked.bulk_dims.len();
    for (sp, name, um) in [
        (SP_NO3, "NO3", 10.0),
        (SP_TAN, "TAN", 1.0),
        (SP_PO4, "PO4", 0.5),
    ] {
        start.bulk_chem.conc[sp * nb..(sp + 1) * nb].fill(env(name, um) * 1e-3);
    }
    let ground = vec![1.0; start.baked.patches.len()];
    let only = std::env::var("ONLY").ok();
    for species in SeaweedSpecies::ALL {
        let t = species.traits();
        if only.as_ref().is_some_and(|o| o != t.key) {
            continue;
        }
        let mut w = start.clone();
        w.set_seaweed(species, 1);
        println!("{}", t.name);
        let days = env("DAYS", 60.0) as usize;
        for h in 0..=24 * days {
            if h % (24 * (days / 6).max(1)) == 0 {
                let s = &w.macroalga.seaweeds;
                let m = s.telemetry(species);
                let n = m.tufts.max(1) as f32;
                let mean = |f: &dyn Fn(&reef_core::seaweed::Tuft) -> f32| {
                    s.tufts.iter().map(f).sum::<f32>() / n
                };
                let sugar = mean(&|x| x.sugar_mol as f32 / (x.mass_g * t.carbon / 12.011));
                let par = mean(&|x| {
                    let c = w.baked.patches.bulk_cell_idx[x.patch] as usize;
                    w.light.bulk_peak_par[c] * w.macroalga.canopy_light.get(c).unwrap_or(&1.0)
                });
                let bare = mean(&|x| w.light.peak_patch_par[x.patch]);
                println!(
                    "day {:3}: {:3} tufts {:7.3} g {:5.1} cm  N {:4.2}% P {:5.3}%  {:5.2}%/day  fed {:.2} sugar {:.2}  light {:4.0} of {:4.0}",
                    h / 24, m.tufts, m.dry_g, m.height_cm, m.n_pct, m.p_pct, m.growth_pct_day,
                    mean(&|x| x.nutrient_status()), sugar, par, bare
                );
            }
            let mut flux = vec![0.0_f32; N_SPECIES * nb];
            w.macroalga.step(
                &w.flow,
                &w.light,
                &w.config.light,
                &w.bulk_chem,
                &w.thermal.temp_c,
                &|_| 1.0,
                (h % 24) as f32,
                3600.0,
                &mut flux,
            );
            w.macroalga.settle(
                &mut vec![0.0; N_SPECIES * nb],
                nb,
                &w.config.pumps,
                &ground,
                &w.baked,
                &w.light,
                3600.0,
            );
        }
    }
}
