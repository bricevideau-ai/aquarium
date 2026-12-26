//! Start-up of a biofilter without any living rock, against the aquaria of Hovanec et al. (1998).

use reef_kernels::chem::*;

/// Ammonium chloride goes into 100 L of well aired water over 5 L of pores with hardly any bacteria.
/// Returns the days on which ammonia and nitrite peak and are gone again (below 5% of the peak).
fn cycle(seed: f32, days: usize) -> [[f32; 2]; 2] {
    let (params, dt) = (PoreReactionParams::default(), 900.0);
    let mut water = INDO_PACIFIC_BASELINE;
    water[SP_TAN] = 0.35;
    let mut guilds = [0.5, seed, seed, seed];
    let ratio = 0.05;
    let mut log = vec![];
    for _ in 0..days * 96 {
        let mut pore = water;
        step_pore_reactions_cell(&mut pore, &mut guilds, 26.0, 35.0, &params, dt);
        for sp in [SP_TAN, SP_NO2, SP_NO3] {
            water[sp] += ratio * (pore[sp] - water[sp]);
        }
        log.push([water[SP_TAN], water[SP_NO2]]);
    }
    std::array::from_fn(|s| {
        let peak = (0..log.len())
            .max_by(|&a, &b| log[a][s].total_cmp(&log[b][s]))
            .unwrap();
        let gone = (peak..log.len())
            .find(|&i| log[i][s] < 0.05 * log[peak][s])
            .unwrap_or(log.len());
        [peak as f32 / 96.0, gone as f32 / 96.0]
    })
}

/// A thousandth of a mature population is what new gravel seems to start with: it gives the days of
/// the unseeded aquaria, where ammonia was gone on day 12, and nitrite peaked on day 22 (or later) and
/// was gone between days 26 and 38.
#[test]
fn unseeded_filter_cycles_like_a_new_aquarium() {
    let [ammonia, nitrite] = cycle(1e-3, 60);
    assert!((9.0..=25.0).contains(&ammonia[1]), "{ammonia:?}");
    assert!((16.0..=32.0).contains(&nitrite[0]), "{nitrite:?}");
    assert!((26.0..=45.0).contains(&nitrite[1]), "{nitrite:?}");
}

/// The more bacteria come with the rock, the shorter it takes, but some wait always remains.
#[test]
fn seeding_shortens_the_cycle() {
    let gone = [1e-1, 1e-3, 1e-5].map(|seed| cycle(seed, 100)[1][1]);
    assert!(gone[0] > 7.0, "{gone:?}");
    assert!(
        gone[0] + 10.0 < gone[1] && gone[1] + 10.0 < gone[2],
        "{gone:?}"
    );
}

/// Nitrifiers are the slow ones. Denitrifiers multiply several times faster once they have nitrate and
/// no oxygen, and wait for as long as they have not.
#[test]
fn denitrifiers_outgrow_nitrifiers_only_without_oxygen() {
    let grown = |oxygen: f32, guild: usize| {
        let mut guilds = [0.5, 0.01, 0.01, 0.01];
        for _ in 0..96 {
            let mut pore = INDO_PACIFIC_BASELINE;
            pore[SP_O2] = oxygen;
            pore[SP_TAN] = 0.2;
            pore[SP_NO2] = 0.2;
            pore[SP_NO3] = 0.5;
            pore[SP_DOC] = 1.0;
            let params = PoreReactionParams::default();
            step_pore_reactions_cell(&mut pore, &mut guilds, 26.0, 35.0, &params, 900.0);
        }
        guilds[guild] / 0.01
    };
    let (aired, airless) = (0.21, 0.0);
    assert!(grown(airless, GUILD_DENIT) > 3.0 * grown(aired, GUILD_AOB));
    assert!(grown(aired, GUILD_AOB) > grown(aired, GUILD_NOB));
    assert!(grown(aired, GUILD_DENIT) < 1.3);
}
