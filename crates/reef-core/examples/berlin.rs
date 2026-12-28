//! A Berlin tank: little sand, live rock, a skimmer, water changes, dosing. The garden tank with its grown
//! corals, its water no longer held: `berlin -- days change_%_a_week salt_dkh limewater_% two_part_dkh_per_day food_g_per_day refugium_L/h [state.reef]`: `h2s_budget` looks
//! into the sand of the tank it leaves.
use reef_core::refugium::RefugiumConfig;
use reef_core::showcase::Showcase;
use reef_core::skimmer::SkimmerConfig;
use reef_core::snapshot::checkpoint_to_bytes;
use reef_core::water_care::{DosingConfig, WaterChangeConfig};
use reef_core::{FlowSolveOptions, LightSolveOptions, ReefWorld};
use reef_kernels::chem::SP_NO3;

fn main() {
    let args: Vec<f32> = std::env::args()
        .skip(1)
        .take(7)
        .map(|x| x.parse().expect("a number"))
        .collect();
    let [days, percent, kh_dkh, limewater, two_part_dkh_per_day, food_g, refugium_lph] = args[..]
    else {
        panic!("seven numbers");
    };
    let garden = Showcase::named("euphyllia-garden").expect("the garden tank");
    let mut config = (garden.config)();
    config.set_pump_turn_s(None);
    config.held_water = None;
    config.feeding.daily_feed_grams = food_g;
    // As in the beds of docs/sources/sand-bed.md
    config.bed.live_permeability_fraction = 0.2;
    config.skimmer = Some(SkimmerConfig {
        flow_lph: 900.0,
        overflow: true,
    });
    config.water_change = (percent > 0.0).then_some(WaterChangeConfig {
        share: 0.01 * percent,
        every_days: 7.0,
        kh_dkh,
    });
    config.dosing = Some(DosingConfig {
        limewater: 0.01 * limewater,
        two_part_dkh_per_day,
    });
    if refugium_lph > 0.0 {
        let mut refugium = RefugiumConfig {
            flow_lph: refugium_lph,
            ..Default::default()
        };
        refugium.light_opposite(&config.light.photoperiod);
        refugium.tank.macroalga.start_dry_g = 5.0;
        config.refugium = Some(Box::new(refugium));
    }
    let mut w = ReefWorld::build(
        config,
        FlowSolveOptions::default(),
        LightSolveOptions::default(),
    );
    for day in 1..=days as u32 {
        let mut ph = [f32::MAX, f32::MIN];
        let mut t = w.telemetry();
        for _ in 0..24 {
            t = w.step_seconds(ReefWorld::MACRO_STEP_S);
            ph = [ph[0].min(t.chem.ph), ph[1].max(t.chem.ph)];
        }
        let taken = w.refugium.as_ref().map_or(0.0, |r| r.taken_mol[SP_NO3]);
        let c = &t.chem;
        println!(
            "day {day}: NO3 {:.2} PO4 {:.3} mg/L, kH {:.2} dKH, Ca {:.0} mg/L, pH {:.2} to {:.2}, H2S {:.3} mg/L, evaporated {:.2} L/day, skimmed {:.2} g, leanest fish {:.2}, nitrate into the refugium {:.1} mmol",
            c.no3_mg_l,
            c.po4_mg_l,
            c.ta_dkh,
            c.ca_mg_l,
            ph[0],
            ph[1],
            c.sand_max_h2s_mg_l,
            1e-3 * w.thermal.last_evap_rate_ml_per_day,
            w.skimmate.waste_g,
            w.fishes.fishes.iter().map(|f| f.condition()).fold(9.0, f32::min),
            1e3 * taken
        );
    }
    if let Some(path) = std::env::args().nth(8) {
        std::fs::write(path, checkpoint_to_bytes(&w).expect("a tank")).expect("written");
    }
}
