//! A tank started with dry sand and fresh live rock, stocked step by step or all at once.
//! `cargo run --release -p reef-core --example new_tank -- <days> [out.csv]`
//!
//! 1. Nothing but rock, sand and light until ammonia and nitrite are gone.
//! 2. Then four *Trochus* and four ceriths, and light feeding (0.02 g/day), for two weeks.
//! 3. Then a pair of firefish and four *Stylophora*, and 0.1 g of food a day.
//!
//! Settings: `ALL_AT_ONCE=1` (animals, corals and food on the first day), `CREW=0` (nothing is ever
//! put in), `DIE_OFF` (g dry), `LIVE_SAND=1`, `ROCK_BACTERIA` (share of those of settled rock).
use reef_core::{
    coral::StonySpecies, flow::FlowSolveOptions, light::LightSolveOptions, FishSpecies, ReefWorld,
    SnailSpecies, TankConfig,
};
use std::io::Write;

/// Days between the clean-up crew and the fishes.
const SETTLING_IN_DAYS: usize = 14;

fn crew(w: &mut ReefWorld) {
    w.set_snails(SnailSpecies::Trochus, 4);
    w.set_snails(SnailSpecies::Cerith, 4);
    w.set_daily_feed_grams(0.02);
}

fn fishes_and_corals(w: &mut ReefWorld) {
    w.set_fishes(FishSpecies::Firefish, 2);
    w.set_stony_coral(StonySpecies::Stylophora, 4);
    w.set_daily_feed_grams(0.1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let days: usize = args.get(1).map_or(90, |d| d.parse().expect("days"));
    let env = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|v| v.parse::<f32>().expect("number"))
    };
    let mut cfg = TankConfig::default();
    cfg.start_fresh();
    if let Some(g) = env("DIE_OFF") {
        cfg.start.die_off_g = g;
    }
    if let Some(share) = env("ROCK_BACTERIA") {
        cfg.start.rock_bacteria = share;
    }
    cfg.start.live_sand = env("LIVE_SAND") == Some(1.0);
    let mut w = ReefWorld::build(
        cfg,
        FlowSolveOptions::default(),
        LightSolveOptions::default(),
    );
    let mut out = args
        .get(2)
        .map(|p| std::fs::File::create(p).expect("create csv"));
    let mut say = |line: String| {
        println!("{line}");
        if let Some(f) = &mut out {
            writeln!(f, "{line}").expect("write csv");
        }
    };
    let bare = env("CREW") == Some(0.0);
    let mut cycled = None;
    let all_at_once = env("ALL_AT_ONCE") == Some(1.0);
    if all_at_once {
        crew(&mut w);
        fishes_and_corals(&mut w);
    }
    say("day,tan_mg_l,nh3_mg_l,no2_mg_l,no3_mg_l,po4_mg_l,diatom_pct,turf_pct,cyano_pct,rock_ammonium,rock_nitrite,sand_ammonium,sand_nitrite,sand_anaerobes,plenum_o2_mg_l,infauna,snails,snail_condition,snail_health,fishes,fish_condition,corals,coral_condition,dkh".into());
    for day in 1..=days {
        let t = w.step_days(1.0);
        if !bare && !all_at_once {
            match cycled {
                None if t.cycled() => {
                    cycled = Some(day);
                    crew(&mut w);
                }
                Some(since) if day == since + SETTLING_IN_DAYS => fishes_and_corals(&mut w),
                _ => {}
            }
        }
        let (c, e, b) = (&t.chem, &t.ecology, &t.bacteria);
        let nh3 = c.tan_mg_l / 14.007
            * 17.03
            * reef_kernels::chem::nh3_fraction(c.ph, t.thermal.mean_water_temp_c);
        let (fish, coral) = (
            &t.fishes[FishSpecies::Firefish as usize],
            &t.corals[StonySpecies::Stylophora as usize],
        );
        say(format!(
            "{day},{:.3},{nh3:.4},{:.3},{:.2},{:.3},{:.2},{:.2},{:.2},{:.3},{:.3},{:.4},{:.4},{:.3},{:.2},{:.3},{},{:.2},{:.2},{},{:.2},{},{:.2},{:.2}",
            c.tan_mg_l, c.no2_mg_l, c.no3_mg_l, c.po4_mg_l,
            e.diatom_cover_pct, e.turf_cover_pct, e.cyano_cover_pct,
            b.rock[1], b.rock[2], b.sand[1], b.sand[2], b.sand[3],
            c.plenum_o2_mg_l, e.mean_infauna_density,
            e.snails_alive[0] + e.snails_alive[1], e.snail_condition[0].min(e.snail_condition[1]), e.mean_snail_health,
            fish.alive, fish.condition, coral.alive, coral.condition, c.ta_dkh,
        ));
    }
}
