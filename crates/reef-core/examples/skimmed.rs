//! How much of the food a skimmer takes out: `skimmed -- skimmer_lph days`
use reef_core::{FishSpecies as F, *};
fn main() {
    let a: Vec<f32> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let mut c = TankConfig::default();
    c.bed.live_permeability_fraction = 0.2;
    c.skimmer = (a[0] > 0.0).then_some(skimmer::SkimmerConfig {
        flow_lph: a[0],
        overflow: true,
    });
    let mut w = ReefWorld::build(c, FlowSolveOptions::default(), LightSolveOptions::default());
    w.set_fishes(F::Clownfish, 2);
    w.set_daily_feed_grams(0.13);
    let mut was = w.skimmate;
    for d in 1..=a[1] as u32 {
        let t = w.step_days(1.0);
        if d % 5 == 0 {
            let s = w.skimmate;
            println!("skimmer {} day {d}: waste {:.1}% of food, DOC {:.1}% of its carbon, NO3 {:.2} PO4 {:.3} DOC {:.3} mg C/L pH {:.2}", a[0],
                (s.waste_g - was.waste_g) / 0.65 * 100.0,
                (s.doc_mol - was.doc_mol) / (0.65 * w.ecology.detritus_params.mol_c_per_g as f64) * 100.0,
                t.chem.no3_mg_l, t.chem.po4_mg_l, t.chem.doc_mg_l, t.chem.ph);
            was = s;
        }
    }
}
