//! The corals that grow as mats, one sheet each: what they are made of, how fast they live and how they spread.
//! [`crate::mat_coral`] runs them.

use crate::coral_tissue::UMOL_CM2_H;
use crate::current::CurrentTaste;
use crate::matter::{Cnp, NH3_LC50_SOFT_CORAL};
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, SECONDS_PER_HOUR};
use reef_procgen::leather::Leather;
use serde::{Deserialize, Serialize};

/// `mg O2/m^2/h` in `mol/m^2/s`.
const MG_O2_H: f32 = 1.0e-3 / molar_mass::O2 / SECONDS_PER_HOUR;

/// How the heads of a species are built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A fleshy stalk with a crown of polyps.
    Stalk,
    /// A pad of a thin crust with polyps all over: `stalk_radius_m` is its radius, `stalk_m` how
    /// thick it is.
    Crust,
    /// One disc with a mouth in the middle on a short column. `polyps` is its area in cm^2, and
    /// `crown` the radius of the disc relative to the column's.
    Disc,
    /// A stalk under a crown of this build. `polyps` is the ground under the crown in cm^2, and
    /// `crown` its radius relative to the stalk's. It grows at its rim.
    Leather(Leather),
}

/// Needles of calcite (sclerites) in the flesh.
#[derive(Clone, Copy, Debug)]
pub struct Lime {
    /// Share of one polyp and the crust around it (mol CaCO3).
    pub mol_per_polyp: f32,
    /// How fast new polyps come at an alkalinity (`mol/m^3`), relative to their best.
    pub by_alkalinity: &'static [(f32, f32)],
    /// Needles of flesh that is drawn in or rots fall to the sand, and are not followed there;
    /// otherwise they dissolve at once.
    pub falls: bool,
}

/// What sets one species apart. A new one needs an entry in [`MatSpecies`], its numbers here and a
/// polyp to draw (`reef_procgen::xenia` is the example).
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    pub name: &'static str,
    pub form: Form,
    /// Surface of one open polyp with its tentacles (m^2).
    pub polyp_area_m2: f32,
    /// Gross photosynthesis (`mol/m^2/s`) in saturating light of a coral used to
    /// `ik_ref / IK_RATIO`, and respiration at 25 C.
    pub pmax: f32,
    pub resp: f32,
    /// Saturation light at which `pmax` holds, and the limits between which it follows the light a
    /// head lives in (`umol/m^2/s`).
    pub ik_ref: f32,
    pub ik_range: [f32; 2],
    /// Healthy tissue per polyp surface, the share of the stalk included (`mol/m^2`).
    pub tissue: Cnp,
    /// Most new polyps (`1/day`); of a leather coral with `sized_at` polyps, whose radius then grows
    /// at the same speed whatever its size.
    pub budding_per_day: f32,
    /// Fastest uptake (`mol/m^2/s`) and half-saturation (`mol/m^3`) of ammonium, nitrate, phosphate
    /// and dissolved organic carbon.
    pub uptake: [(f32, f32); 4],
    /// Water cleared of particles (m/s).
    pub clearance: f32,
    /// Bleaching starts above and below these (C).
    pub hot_c: f32,
    pub cold_c: f32,
    /// `NH3` (mg/L) that kills half of them in four days.
    pub nh3_lc50: f32,
    /// Polyps that beat, if they do.
    pub pulse: Option<Pulse>,
    pub lime: Option<Lime>,
    /// When it draws its polyps in, if it does.
    pub hides: Option<Hides>,
    /// Radius and length of the stalk of a head with `sized_at` polyps (m), the crown's radius
    /// relative to the stalk's, and how far open polyps reach out of it (m).
    pub sized_at: f32,
    pub stalk_radius_m: f32,
    pub stalk_m: f32,
    pub crown: f32,
    pub reach_m: f32,
    /// Polyps of a head that is about to divide, and at which one without room stops growing.
    pub divides_at: [f32; 2],
    pub most_polyps: f32,
    /// Share of its polyps that a dividing head gives to the new one.
    pub daughter: f32,
    /// Polyps below which a head rots, and polyps of a loose piece.
    pub fewest: f32,
    pub piece: f32,
    /// Fragments that can be put in, and heads of each.
    pub most_fragments: usize,
    pub fragment: usize,
    /// Heads stand at least the first apart, and a daughter settles at most the second away (m).
    pub spacing_m: [f32; 2],
    /// It packs as close as its discs allow, `lift_m` above the rock, anywhere on it and not only in
    /// the middle of a surface patch. `spacing_m` is then that of the discs.
    pub packs: bool,
    pub lift_m: f32,
    /// Chance per day that a head of full size loses a piece that takes hold elsewhere.
    pub loose_per_day: f32,
    /// Chance per day that a head large enough to divide does so, if there is room.
    pub divides_per_day: f32,
    /// Midday light above which it bleaches, and which it avoids when it settles (`umol/m^2/s`).
    pub glare_par: f32,
    /// It does not settle where less light than this arrives at midday (`umol/m^2/s`).
    pub dim_par: f32,
    /// It also spreads onto sand, where its grains are heavy enough to hold it.
    pub on_sand: bool,
    /// The current it likes, see [`crate::current`].
    pub current: CurrentTaste,
}

/// Polyps that disappear into the crust. How far they are out is one number, from 0 (closed, only
/// bumps on the crust) over short stars to 1 (long strings), see [`Head::reaching`].
#[derive(Clone, Copy, Debug)]
pub struct Hides {
    /// How far they come out by condition.
    pub by_condition: &'static [(f32, f32)],
    pub sheds: Option<Sheds>,
    /// How far they stay out in the dark, relative to the day.
    pub by_night: f32,
    /// Animals closer than this to the polyps make them hide (m).
    pub shy_m: f32,
}

/// A colony sheds its skin once in so many days, stays shut for some and then opens slowly (d).
#[derive(Clone, Copy, Debug)]
pub struct Sheds {
    pub every: f32,
    pub shut: f32,
    pub reopens_in: f32,
}

/// Beat of the polyps.
#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    pub beats_per_min: f32,
    /// How the rate changes with temperature (C), pH and condition.
    pub by_temp: &'static [(f32, f32)],
    pub by_ph: &'static [(f32, f32)],
    pub by_condition: &'static [(f32, f32)],
    /// Photosynthesis and respiration at rest, relative to those of a coral that beats.
    pub at_rest: [f32; 2],
}

/// *Xenia umbellata*; sources at the top of this file.
const XENIA: Traits = Traits {
    name: "Xenia",
    form: Form::Stalk,
    polyp_area_m2: 1.15e-4,
    // Gives the measured 74 mg O2 at 115 umol/m^2/s
    pmax: 87.0 * MG_O2_H,
    resp: 36.0 * MG_O2_H,
    ik_ref: 92.0,
    // Assumed; reaches the highest rates in the literature
    ik_range: [40.0, 240.0],
    // ~1 mg of organic matter a polyp (assumed), C:N 9, C:P 200 (assumed)
    tissue: Cnp {
        c: 0.32,
        n: 0.32 / 9.0,
        p: 0.32 / 200.0,
    },
    // Twice as many in ~20 days at best
    budding_per_day: 0.035,
    uptake: [
        // Nutrients assumed, like a stony coral's per tissue
        (0.012 * UMOL_CM2_H, 4.0e-3),
        (0.010 * UMOL_CM2_H, 3.0e-3),
        (0.0008 * UMOL_CM2_H, 0.8e-3),
        // Gives the measured uptake at ~1.2 mg C/L; the half-saturation is assumed
        (2.2e-7, 0.10),
    ],
    // 0.32 mg C/m^2/h out of ~0.1 mg C/L
    clearance: 9.0e-7,
    // It held out to ~31 C
    hot_c: 30.5,
    cold_c: 19.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    pulse: Some(Pulse {
        beats_per_min: 40.0,
        by_temp: &[
            (14.0, 0.0),
            (22.0, 0.9),
            (26.0, 1.0),
            (27.5, 1.0),
            (32.0, 0.44),
            (34.5, 0.0),
        ],
        by_ph: &[
            (7.0, 0.30),
            (7.6, 0.68),
            (7.8, 0.74),
            (8.0, 0.83),
            (8.2, 1.0),
        ],
        by_condition: &[(0.2, 0.0), (0.6, 0.54), (0.95, 1.0)],
        at_rest: [1.0 / 7.11, 1.0 / 2.06],
    }),
    lime: None,
    hides: None,
    sized_at: 50.0,
    stalk_radius_m: 0.0062,
    stalk_m: 0.022,
    crown: 1.45,
    reach_m: 0.017,
    // Assumed, for crowns of ~5 cm
    divides_at: [42.0, 72.0],
    most_polyps: 90.0,
    daughter: 0.35,
    fewest: 3.0,
    piece: 8.0,
    most_fragments: 4,
    fragment: 1,
    spacing_m: [0.020, 0.040],
    packs: false,
    lift_m: 0.0,
    loose_per_day: 0.004,
    divides_per_day: f32::INFINITY,
    glare_par: f32::INFINITY,
    dim_par: 45.0,
    // The current made no difference to it (Hill et al. 2023), as it stirs the water itself. In a
    // strong one it pulses less (Capman); how strong is assumed
    on_sand: false,
    current: CurrentTaste {
        still: 1.0,
        best: [0.02, 0.15],
        harsh: 0.30,
    },
};

/// *Briareum violaceum*; sources at the top of this file. No rates have been published for it.
const BRIAREUM: Traits = Traits {
    name: "Briareum",
    form: Form::Crust,
    // Eight arms half stretched (7 mm long, 0.5 mm wide), and 13 mm^2 of crust
    polyp_area_m2: 1.05e-4,
    // Assumed: gross per surface near that of Xenia, less respiration without the beat, and enough
    // left over for the growth below
    pmax: 100.0 * MG_O2_H,
    resp: 22.0 * MG_O2_H,
    ik_ref: 110.0,
    ik_range: [40.0, 260.0],
    // Assumed, like Xenia
    tissue: Cnp {
        c: 0.32,
        n: 0.32 / 8.0,
        p: 0.32 / 180.0,
    },
    // A patch then gets ~2.5 cm wider a month, as in a good tank
    budding_per_day: 0.080,
    // Assumed, like Xenia's; organic carbon a third of it
    uptake: [
        (0.012 * UMOL_CM2_H, 4.0e-3),
        (0.010 * UMOL_CM2_H, 3.0e-3),
        (0.0008 * UMOL_CM2_H, 0.8e-3),
        (0.7e-7, 0.10),
    ],
    clearance: 9.0e-7,
    // Assumed
    hot_c: 30.5,
    cold_c: 18.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    pulse: None,
    lime: Some(Lime {
        // ~0.05 g/cm^2 of crust (assumed) and 7.5 polyps on each cm^2
        mol_per_polyp: 6.7e-5,
        // Said to slow down below 3 meq/l; how much is assumed
        by_alkalinity: &[(0.5, 0.0), (1.5, 0.5), (3.0, 1.0)],
        falls: false,
    }),
    // It closes at night, when touched and while it sheds, for days, and comes out less the worse
    // it feels (kept in tanks; the numbers are assumed)
    hides: Some(Hides {
        by_condition: &[(0.35, 0.0), (0.60, 0.35), (0.78, 0.65), (0.92, 1.0)],
        sheds: Some(Sheds {
            every: 60.0,
            shut: 4.0,
            reopens_in: 3.0,
        }),
        by_night: 0.0,
        shy_m: 0.015,
    }),
    sized_at: 50.0,
    stalk_radius_m: 0.0150,
    stalk_m: 0.0025,
    crown: 1.0,
    reach_m: 0.008,
    // A pad of 26 polyps is ~2.3 cm wide; its rim gives the next one
    divides_at: [20.0, 32.0],
    most_polyps: 44.0,
    daughter: 0.35,
    fewest: 3.0,
    piece: 8.0,
    most_fragments: 4,
    fragment: 1,
    spacing_m: [0.015, 0.027],
    packs: false,
    lift_m: 0.0,
    loose_per_day: 0.0005,
    divides_per_day: f32::INFINITY,
    glare_par: f32::INFINITY,
    dim_par: 30.0,
    // Kept in moderate to strong currents, it draws in when these are too strong (kept in tanks);
    // numbers near those of the soft coral *Sinularia*, assumed
    on_sand: false,
    current: CurrentTaste {
        still: 0.65,
        best: [0.06, 0.20],
        harsh: 0.35,
    },
};

/// *Zoanthus sansibaricus*; sources at the top of this file. A head is one polyp, and `polyps` its
/// size: 1 is full-grown, with a disc 8 mm wide.
const ZOANTHUS: Traits = Traits {
    name: "Zoanthus",
    form: Form::Crust,
    // Column 7.5 mm high and 5 mm wide, disc, and 52 tentacles 2.7 mm long
    polyp_area_m2: 4.4e-4,
    // Assumed: about a stony coral's per area of rock at a polyp on 0.8 cm^2, enough for the growth
    // below
    pmax: 88.0 * MG_O2_H,
    // 1.2% of its carbon a day at 27 C
    resp: 10.5 * MG_O2_H,
    ik_ref: 150.0,
    ik_range: [50.0, 400.0],
    // 4 mg C a polyp (assumed, less than the 9 measured on a relative), C:N 7, C:P 150 (assumed)
    tissue: Cnp {
        c: 0.76,
        n: 0.76 / 7.0,
        p: 0.76 / 150.0,
    },
    // A bud is full-grown in one to two months, and so is the number doubled
    budding_per_day: 0.055,
    // Assumed, like Xenia's; organic carbon a third of it
    uptake: [
        (0.012 * UMOL_CM2_H, 4.0e-3),
        (0.010 * UMOL_CM2_H, 3.0e-3),
        (0.0008 * UMOL_CM2_H, 0.8e-3),
        (0.7e-7, 0.10),
    ],
    // Assumed: a better catcher of particles than the soft corals
    clearance: 2.0e-6,
    // Assumed; it lives as far north as Kagoshima
    hot_c: 30.5,
    cold_c: 15.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    pulse: None,
    lime: None,
    // It closes when touched and when it feels bad (kept in tanks; numbers assumed)
    hides: Some(Hides {
        by_condition: &[(0.35, 0.0), (0.60, 0.45), (0.80, 1.0)],
        sheds: None,
        // They stay open under night lights (kept in tanks)
        by_night: 0.85,
        shy_m: 0.004,
    }),
    sized_at: 1.0,
    // The piece of crust it stands on
    stalk_radius_m: 0.0088,
    stalk_m: 0.0012,
    crown: 0.75,
    reach_m: 0.0,
    divides_at: [0.80, 1.00],
    most_polyps: 1.25,
    daughter: 0.20,
    fewest: 0.06,
    piece: 0.20,
    most_fragments: 8,
    fragment: 7,
    // Discs then touch, with the tentacles of neighbours between each other; the skin bridges small
    // gaps
    spacing_m: [0.0076, 0.0190],
    packs: true,
    lift_m: 0.0085,
    loose_per_day: 0.0001,
    divides_per_day: f32::INFINITY,
    glare_par: f32::INFINITY,
    dim_par: 35.0,
    // "Moderate, steady" in tanks, where it shuts in a strong one; relatives live in the surf
    // (numbers assumed)
    on_sand: false,
    current: CurrentTaste {
        still: 0.75,
        best: [0.05, 0.20],
        harsh: 0.40,
    },
};

/// Shared by the mushrooms, all assumed: shade plants among the corals, thick flesh that grows slowly.
const MUSHROOM: Traits = Traits {
    name: "",
    form: Form::Disc,
    // A square centimetre of disc
    polyp_area_m2: 1.0e-4,
    pmax: 105.0 * MG_O2_H,
    resp: 24.0 * MG_O2_H,
    ik_ref: 80.0,
    ik_range: [25.0, 160.0],
    // 1 mg C/cm^2 of disc, the column included, C:N 7, C:P 160
    tissue: Cnp {
        c: 0.85,
        n: 0.85 / 7.0,
        p: 0.85 / 160.0,
    },
    budding_per_day: 0.020,
    uptake: [
        (0.012 * UMOL_CM2_H, 4.0e-3),
        (0.010 * UMOL_CM2_H, 3.0e-3),
        (0.0008 * UMOL_CM2_H, 0.8e-3),
        (1.2e-7, 0.10),
    ],
    clearance: 1.0e-6,
    hot_c: 30.5,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    pulse: None,
    lime: None,
    // It draws together by night, when touched and when it feels bad
    hides: Some(Hides {
        by_condition: &[(0.30, 0.0), (0.60, 0.45), (0.85, 1.0)],
        sheds: None,
        by_night: 0.60,
        shy_m: 0.004,
    }),
    sized_at: 20.0,
    // A disc of 20 cm^2 is 5 cm wide
    stalk_radius_m: 0.0252 / 2.8,
    stalk_m: 0.011,
    crown: 2.8,
    reach_m: 0.0,
    divides_at: [10.0, 16.0],
    most_polyps: 24.0,
    daughter: 0.45,
    fewest: 0.4,
    piece: 1.5,
    most_fragments: 8,
    fragment: 1,
    spacing_m: [0.024, 0.044],
    packs: false,
    lift_m: 0.0,
    loose_per_day: 0.0003,
    divides_per_day: 1.0 / 7.0,
    glare_par: 250.0,
    dim_par: 20.0,
    on_sand: true,
    current: CurrentTaste {
        still: 0.80,
        best: [0.03, 0.10],
        harsh: 0.25,
    },
};

/// *Discosoma nummiforme*; sources at the top of this file. It leaves bits of its foot behind that
/// grow into new ones.
const DISCOSOMA: Traits = Traits {
    name: "Discosoma",
    daughter: 0.12,
    divides_per_day: 1.0 / 18.0,
    spacing_m: [0.021, 0.040],
    glare_par: 170.0,
    dim_par: 15.0,
    // Opens widest in calm water, and comes off the rock in a strong current
    current: CurrentTaste {
        still: 1.0,
        best: [0.01, 0.06],
        harsh: 0.15,
    },
    // It hardly eats
    clearance: 4.0e-7,
    ..MUSHROOM
};

/// *Rhodactis indosinensis*, the largest; sources at the top of this file. It splits in two and
/// catches the most food.
const RHODACTIS: Traits = Traits {
    name: "Rhodactis",
    budding_per_day: 0.025,
    clearance: 3.0e-6,
    // One was photographed wide open at night
    hides: Some(Hides {
        by_condition: &[(0.30, 0.0), (0.60, 0.45), (0.85, 1.0)],
        sheds: None,
        by_night: 0.90,
        shy_m: 0.004,
    }),
    divides_at: [21.0, 36.0],
    most_polyps: 55.0,
    spacing_m: [0.030, 0.055],
    glare_par: 350.0,
    dim_par: 25.0,
    // Likes much more of it than *Discosoma*
    current: CurrentTaste {
        still: 0.80,
        best: [0.04, 0.15],
        harsh: 0.30,
    },
    ..MUSHROOM
};

/// *Ricordea florida*; sources at the top of this file.
const RICORDEA: Traits = Traits {
    name: "Ricordea",
    budding_per_day: 0.018,
    clearance: 1.5e-6,
    hot_c: 31.0,
    cold_c: 22.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    divides_at: [11.0, 24.0],
    most_polyps: 36.0,
    // Does best at 40 to 60, so its photosynthesis is full there (saturation light assumed), and is
    // stressed in the light of open shallow reefs; where harm starts is assumed
    ik_ref: 40.0,
    ik_range: [20.0, 60.0],
    glare_par: 100.0,
    ..MUSHROOM
};

const fn mg_c_g(per_g: f32, g_per_cm2: f32) -> f32 {
    per_g * g_per_cm2 * 1.0e-3 / molar_mass::C * 1.0e4
}

/// *Sarcophyton glaucum*, the toadstool; sources at the top of this file.
const SARCOPHYTON: Traits = Traits {
    name: "Sarcophyton",
    form: Form::Leather(Leather::Cap),
    // A square centimetre of ground under the cap
    polyp_area_m2: 1.0e-4,
    // 9.9 and 3.1 umol O2/m^2/s at 29 C and 192 umol/m^2/s
    pmax: 12.7e-6,
    resp: 2.3e-6,
    ik_ref: 150.0,
    // Up to there it follows the light, so that its algae make about 2.5 times what it breathes in
    // a day; 1.4 to 2.7 in octocorals. The lower limit is assumed
    ik_range: [50.0, 155.0],
    // 0.9 g of cap and stalk under each cm^2 (a cap 5 mm thick), with 22 mg C in each. C:N 8 and
    // C:P 160 are assumed
    tissue: Cnp {
        c: mg_c_g(22.0, 0.9) as f64,
        n: mg_c_g(22.0, 0.9) as f64 / 8.0,
        p: mg_c_g(22.0, 0.9) as f64 / 160.0,
    },
    // It widens by 1.2 cm a year at best
    budding_per_day: 0.0009,
    // Assumed: four times those of the thin mat corals, for the thick flesh under each cm^2
    uptake: [
        (0.048 * UMOL_CM2_H, 4.0e-3),
        (0.040 * UMOL_CM2_H, 3.0e-3),
        (0.0032 * UMOL_CM2_H, 0.8e-3),
        (2.4e-7, 0.10),
    ],
    // Assumed; soft corals on the reef live to a good part on particles (Fabricius & Klumpp 1995)
    clearance: 3.0e-6,
    hot_c: 31.0,
    // Assumed
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_SOFT_CORAL,
    pulse: None,
    lime: Some(Lime {
        // 70% of the dry mass, the rest being organic and 45% carbon
        mol_per_polyp: 1.0e-3,
        // Assumed, near *Briareum*
        by_alkalinity: &[(0.5, 0.0), (1.5, 0.7), (2.5, 1.0)],
        falls: true,
    }),
    // It closes at night, when touched and when it feels bad, and for several days while it sheds
    // a waxy film (keepers; the numbers are assumed)
    hides: Some(Hides {
        by_condition: &[(0.35, 0.0), (0.60, 0.40), (0.85, 1.0)],
        sheds: Some(Sheds {
            every: 50.0,
            shut: 5.0,
            reopens_in: 2.0,
        }),
        by_night: 0.10,
        shy_m: 0.004,
    }),
    // A cap 7.1 cm wide
    sized_at: 40.0,
    stalk_radius_m: 0.0120,
    stalk_m: 0.030,
    crown: 0.03568 / 0.0120,
    reach_m: 0.0,
    // It drops a small piece, or buds one at its foot, now and then: about once in two years,
    // from a cap of 8 cm on (keepers; the numbers are assumed)
    divides_at: [50.0, 90.0],
    most_polyps: 700.0,
    daughter: 0.04,
    fewest: 0.5,
    piece: 2.0,
    most_fragments: 3,
    fragment: 1,
    spacing_m: [0.024, 0.060],
    packs: false,
    lift_m: 0.0,
    loose_per_day: 0.0,
    divides_per_day: 0.5 / DAYS_PER_YEAR,
    // Assumed, above what its photosynthesis likes best on the reef
    glare_par: 450.0,
    dim_par: 40.0,
    // "Moderate": it keeps the polyps moving and does not fold the cap. Young ones grew a little
    // faster at 5 than at 15 cm/s
    on_sand: false,
    current: CurrentTaste {
        still: 0.65,
        best: [0.04, 0.15],
        harsh: 0.35,
    },
};

/// *Lobophytum pauciflorum*, a devil's hand; no rates have been found for it, so that it shares those of
/// its close relative.
const LOBOPHYTUM: Traits = Traits {
    name: "Lobophytum",
    form: Form::Leather(Leather::Lobes),
    // Thicker flesh, which breathes more, and a little less made in the light: of its relative
    // *L. roxasi* the algae make less than it breathes (assumed)
    pmax: 10.5e-6,
    resp: 2.9e-6,
    tissue: Cnp {
        c: mg_c_g(22.0, 1.4) as f64,
        n: mg_c_g(22.0, 1.4) as f64 / 8.0,
        p: mg_c_g(22.0, 1.4) as f64 / 160.0,
    },
    lime: Some(Lime {
        mol_per_polyp: 1.6e-3,
        by_alkalinity: &[(0.5, 0.0), (1.5, 0.7), (2.5, 1.0)],
        falls: true,
    }),
    stalk_radius_m: 0.0190,
    stalk_m: 0.012,
    crown: 0.03568 / 0.0190,
    most_polyps: 500.0,
    daughter: 0.06,
    divides_per_day: 0.10 / DAYS_PER_YEAR,
    // Stronger light and a stronger current than *Sarcophyton* (keepers)
    dim_par: 60.0,
    current: CurrentTaste {
        still: 0.60,
        best: [0.06, 0.20],
        harsh: 0.40,
    },
    ..SARCOPHYTON
};

/// *Sinularia flexibilis*, a finger leather; sources at the top of this file.
const SINULARIA: Traits = Traits {
    name: "Sinularia",
    form: Form::Leather(Leather::Fingers),
    // Full between 100 and 200 umol/m^2/s
    ik_ref: 110.0,
    ik_range: [50.0, 110.0],
    // So that its algae make 1.1 to 1.3 times what it breathes in a day
    pmax: 7.4e-6,
    // Assumed
    resp: 2.9e-6,
    tissue: Cnp {
        c: mg_c_g(22.0, 1.1) as f64,
        n: mg_c_g(22.0, 1.1) as f64 / 8.0,
        p: mg_c_g(22.0, 1.1) as f64 / 160.0,
    },
    // "Rapid" for a leather coral (keepers). Bounded by the 6 to 12% of its photosynthesis that go
    // into growth: 0.15 to 0.3% a day
    budding_per_day: 0.0024,
    lime: Some(Lime {
        mol_per_polyp: 1.2e-3,
        by_alkalinity: &[(0.5, 0.0), (1.5, 0.7), (2.5, 1.0)],
        falls: true,
    }),
    hides: Some(Hides {
        by_condition: &[(0.35, 0.0), (0.60, 0.40), (0.85, 1.0)],
        sheds: Some(Sheds {
            every: 60.0,
            shut: 3.0,
            reopens_in: 2.0,
        }),
        by_night: 0.30,
        shy_m: 0.004,
    }),
    stalk_radius_m: 0.0115,
    stalk_m: 0.018,
    crown: 0.03568 / 0.0115,
    most_polyps: 500.0,
    // It splits
    daughter: 0.40,
    divides_per_day: 0.035 / DAYS_PER_YEAR,
    glare_par: 500.0,
    current: CurrentTaste {
        still: 0.60,
        best: [0.07, 0.18],
        harsh: 0.35,
    },
    ..SARCOPHYTON
};

/// A *Sinularia* that grows as a small tree, as sold without the name of its species. Nothing was found
/// for it: it shares the rates of its relative.
const TREE_SINULARIA: Traits = Traits {
    name: "Tree Sinularia",
    form: Form::Leather(Leather::Tree),
    stalk_radius_m: 0.0100,
    stalk_m: 0.014,
    crown: 0.03568 / 0.0100,
    ..SINULARIA
};

/// The corals that grow this way. Append new ones: saves hold the number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatSpecies {
    Xenia,
    Briareum,
    Zoanthus,
    Discosoma,
    Rhodactis,
    Ricordea,
    Sarcophyton,
    Lobophytum,
    Sinularia,
    TreeSinularia,
}

impl MatSpecies {
    pub const ALL: [MatSpecies; 10] = [
        MatSpecies::Xenia,
        MatSpecies::Briareum,
        MatSpecies::Zoanthus,
        MatSpecies::Discosoma,
        MatSpecies::Rhodactis,
        MatSpecies::Ricordea,
        MatSpecies::Sarcophyton,
        MatSpecies::Lobophytum,
        MatSpecies::Sinularia,
        MatSpecies::TreeSinularia,
    ];

    pub const fn traits(self) -> &'static Traits {
        match self {
            MatSpecies::Xenia => &XENIA,
            MatSpecies::Briareum => &BRIAREUM,
            MatSpecies::Zoanthus => &ZOANTHUS,
            MatSpecies::Discosoma => &DISCOSOMA,
            MatSpecies::Rhodactis => &RHODACTIS,
            MatSpecies::Ricordea => &RICORDEA,
            MatSpecies::Sarcophyton => &SARCOPHYTON,
            MatSpecies::Lobophytum => &LOBOPHYTUM,
            MatSpecies::Sinularia => &SINULARIA,
            MatSpecies::TreeSinularia => &TREE_SINULARIA,
        }
    }
}
