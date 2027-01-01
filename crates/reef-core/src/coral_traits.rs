//! The stony corals, one sheet each: what they are made of, how fast they live and how they branch.
//! [`crate::coral`] runs them.

use crate::coral_axial::Habit;
use crate::coral_tissue::UMOL_CM2_H;
use crate::coral_tubes::Calice;
use crate::current::CurrentTaste;
use crate::matter::{Cnp, NH3_LC50_ACROPORA, NH3_LC50_LARGE_POLYPS, NH3_LC50_PORITID};
use reef_kernels::units::{DAYS_PER_YEAR, SECONDS_PER_DAY};
use serde::{Deserialize, Serialize};

/// How a colony grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Branching,
    /// One thin sheet that winds up a short column, see [`crate::coral_sheet`].
    Plating,
    /// Separate tubes with one large polyp on each, see [`crate::coral_tubes`].
    Tubes,
    /// A dome that is alive all over, see [`crate::coral_dome`].
    Massive,
}

/// What sets one species apart. A new one needs an entry in [`StonySpecies`], its numbers here and
/// a look (`reef_procgen::stony`).
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    pub name: &'static str,
    pub form: Form,
    /// Calcification in the dark and in saturating light (`mol/m^2/s`), measured at a midday light
    /// of `par_ref` (`umol/m^2/s`).
    pub calc_dark: f32,
    pub calc_light: f32,
    pub par_ref: f32,
    /// Gross photosynthesis in saturating light, and respiration at 25 C (`mol/m^2/s`).
    pub pmax: f32,
    pub resp: f32,
    /// Limits of the saturation light (`umol/m^2/s`).
    pub ik_range: [f32; 2],
    /// Tissue per living surface (`mol/m^2`).
    pub tissue: Cnp,
    /// Bleaching starts above and below these (C).
    pub hot_c: f32,
    pub cold_c: f32,
    /// `NH3` (mg/L) that kills half of them in four days.
    pub nh3_lc50: f32,
    /// Bulk density of the skeleton (`g/m^3`).
    pub skeleton_g_m3: f32,
    /// Share of the aragonite that goes to the tips, and the fastest these lengthen (m/s).
    pub tip_share: f32,
    pub tip_max: f32,
    /// Radius of a new tip, or half the thickness of a new rim (m).
    pub tip_r: f32,
    /// Girth that tapering branches fill up to first (m), while their ends stay pointed; `None`:
    /// all thicken alike.
    pub full_r: Option<f32>,
    /// Spacing of the points along a branch (m).
    pub step_m: f32,
    /// A tip stops when less than this lies free ahead of it (m), and keeps this from rock and
    /// sand.
    pub gap_m: f32,
    /// Half the angle between the two halves of a forking tip (rad), and the shortest and longest
    /// way between forks (m).
    pub fork: f32,
    pub fork_every_m: [f32; 2],
    /// Chance per point of a side branch.
    pub side_branches: f32,
    /// How fast the crust that grips the rock spreads (m/s), and how far (m).
    pub base_spread: f32,
    pub base_max_m: f32,
    /// Branches led by one polyp at the tip, see [`crate::coral_axial`]; `None`: tips fork.
    pub habit: Option<Habit>,
    /// The current it likes, see [`crate::current`].
    pub current: CurrentTaste,
    /// The calices and polyps on its tubes, if it has any.
    pub calice: Option<Calice>,
    /// How far the open polyps of a massive coral stand off its skeleton (m). On a branching one, how much
    /// of the light beside a branch its polyps or their tubes take (by eye, from their length and spacing).
    pub polyp_m: f32,
}

const M_YEAR: f32 = 1.0 / DAYS_PER_YEAR / SECONDS_PER_DAY;

/// *Stylophora pistillata*; sources at the top of this file.
const STYLOPHORA: Traits = Traits {
    name: "Stylophora",
    form: Form::Branching,
    calc_dark: 0.549 * UMOL_CM2_H,
    calc_light: 1.427 * UMOL_CM2_H,
    par_ref: 195.0,
    pmax: 1.40 * UMOL_CM2_H,
    resp: 0.45 * UMOL_CM2_H,
    // Assumed
    ik_range: [50.0, 300.0],
    // Carbon from ~1 mg of protein and the usual share of lipid and algae per cm^2 (1.2 mg C), C:N
    // 8.5 and C:P 200 (assumed)
    tissue: Cnp {
        c: 1.0,
        n: 1.0 / 8.5,
        p: 1.0 / 200.0,
    },
    // Typical of Indo-Pacific reefs
    hot_c: 30.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_ACROPORA,
    // Aragonite, ~11% porous
    skeleton_g_m3: 2.6e6,
    tip_share: 0.70,
    tip_max: 0.045 * M_YEAR,
    tip_r: 0.0032,
    full_r: None,
    step_m: 0.0025,
    gap_m: 0.0030,
    // From here on assumed
    fork: 0.50,
    fork_every_m: [0.007, 0.012],
    side_branches: 0.07,
    base_spread: 0.010 * M_YEAR,
    base_max_m: 0.020,
    // Growth of its relative *Pocillopora acuta*; where the best ends is assumed
    current: CurrentTaste {
        still: 0.67,
        best: [0.10, 0.30],
        harsh: 0.50,
    },
    calice: None,
    polyp_m: 0.0007,
    habit: None,
};

/// *Seriatopora hystrix*; sources at the top of this file.
const SERIATOPORA: Traits = Traits {
    name: "Seriatopora",
    form: Form::Branching,
    // Assumed: a little below its relative *Stylophora*
    calc_dark: 0.45 * UMOL_CM2_H,
    calc_light: 1.20 * UMOL_CM2_H,
    par_ref: 180.0,
    // Gives the measured 0.93 umol/cm^2/h at 180 umol/m^2/s
    pmax: 1.09 * UMOL_CM2_H,
    resp: 0.30 * UMOL_CM2_H,
    ik_range: [45.0, 280.0],
    // Assumed: thinner than that of *Stylophora*, as its respiration is lower
    tissue: Cnp {
        c: 0.70,
        n: 0.70 / 8.5,
        p: 0.70 / 200.0,
    },
    // Among the first to bleach (assumed half a degree)
    hot_c: 29.5,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_ACROPORA,
    skeleton_g_m3: 2.6e6,
    // Needles: the tip needs little, the branch behind it most
    tip_share: 0.24,
    tip_max: 0.060 * M_YEAR,
    tip_r: 0.00045,
    full_r: Some(0.0019),
    step_m: 0.0020,
    gap_m: 0.0022,
    fork: 0.62,
    fork_every_m: [0.005, 0.010],
    side_branches: 0.16,
    base_spread: 0.010 * M_YEAR,
    base_max_m: 0.015,
    // Like *Stylophora*, but it is the finer of the two and also at home in lagoons (assumed)
    current: CurrentTaste {
        still: 0.67,
        best: [0.08, 0.25],
        harsh: 0.45,
    },
    calice: None,
    polyp_m: 0.0004,
    habit: None,
};

/// *Montipora capricornis*; sources at the top of this file.
const MONTIPORA: Traits = Traits {
    name: "Montipora",
    form: Form::Plating,
    calc_dark: 0.50 * UMOL_CM2_H,
    calc_light: 1.30 * UMOL_CM2_H,
    par_ref: 195.0,
    pmax: 1.30 * UMOL_CM2_H,
    resp: 0.40 * UMOL_CM2_H,
    // It also lives deeper than the others
    ik_range: [40.0, 260.0],
    tissue: Cnp {
        c: 1.0,
        n: 1.0 / 8.5,
        p: 1.0 / 200.0,
    },
    hot_c: 30.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_ACROPORA,
    // Its skeleton is porous (assumed how much)
    skeleton_g_m3: 1.8e6,
    tip_share: 0.75,
    tip_max: 0.060 * M_YEAR,
    tip_r: 0.0009,
    full_r: Some(0.0019),
    step_m: 0.0045,
    gap_m: 0.0040,
    // Not used by a sheet
    fork: 0.0,
    fork_every_m: [1.0, 1.0],
    side_branches: 0.0,
    base_spread: 0.015 * M_YEAR,
    base_max_m: 0.018,
    // Growth of *M. capitata*, which gained most from a strong current
    current: CurrentTaste {
        still: 0.40,
        best: [0.15, 0.35],
        harsh: 0.50,
    },
    calice: None,
    polyp_m: 0.0,
    habit: None,
};

/// *Caulastrea furcata*; sources at the top of this file.
const CAULASTREA: Traits = Traits {
    name: "Caulastrea",
    form: Form::Tubes,
    // Gives the measured growth, day against night as in *Stylophora*
    calc_dark: 0.38 * UMOL_CM2_H,
    calc_light: 1.00 * UMOL_CM2_H,
    par_ref: 150.0,
    // Assumed: large polyps breathe a little more per surface than small ones (Re et al. 2026)
    pmax: 1.45 * UMOL_CM2_H,
    resp: 0.34 * UMOL_CM2_H,
    // Kept in anything from 50 to 180 umol/m^2/s
    ik_range: [40.0, 160.0],
    // Thick flesh (assumed how much)
    tissue: Cnp {
        c: 2.0,
        n: 2.0 / 8.5,
        p: 2.0 / 200.0,
    },
    hot_c: 30.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_LARGE_POLYPS,
    // Assumed, like *Euphyllia*
    skeleton_g_m3: 1.44e6,
    tip_share: 0.97,
    tip_max: 0.030 * M_YEAR,
    tip_r: 0.0037,
    full_r: None,
    step_m: 0.0015,
    gap_m: 0.0050,
    fork: 0.95,
    // Assumed: a polyp divides once in half a year to a year
    fork_every_m: [0.008, 0.014],
    side_branches: 0.0,
    base_spread: 0.004 * M_YEAR,
    base_max_m: 0.012,
    // Low to moderate, it draws in when it is strong (kept in tanks; speeds assumed)
    current: CurrentTaste {
        still: 0.65,
        best: [0.04, 0.15],
        harsh: 0.30,
    },
    calice: Some(Calice {
        widest_r: 0.0052,
        skirt_r: 1.35,
        skirt_m: 0.008,
        crown_r: 0.0085,
        crown_m: 0.006,
        opaque: 1.0,
        young_height: 1.0,
    }),
    polyp_m: 0.0,
    habit: None,
};

/// What the three *Euphyllia* share; sources at the top of this file. Per polyp measured on *E.
/// paradivisa*, here on its calice and skirt, 12 cm^2 together.
const EUPHYLLIA: Traits = Traits {
    name: "",
    form: Form::Tubes,
    // 1.56 g a year on each cm^2 of calice; day against night as in *Stylophora*
    calc_dark: 0.37 * UMOL_CM2_H,
    calc_light: 0.97 * UMOL_CM2_H,
    par_ref: 144.0,
    pmax: 1.32 * UMOL_CM2_H,
    resp: 0.25 * UMOL_CM2_H,
    // Saturated at 115 after a year in bright light, at 64 after one at 50 umol/m^2/s
    ik_range: [50.0, 115.0],
    // Assumed
    tissue: Cnp {
        c: 2.5,
        n: 2.5 / 8.5,
        p: 2.5 / 200.0,
    },
    hot_c: 30.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_LARGE_POLYPS,
    skeleton_g_m3: 1.44e6,
    tip_share: 0.98,
    tip_max: 0.025 * M_YEAR,
    tip_r: 0.0099,
    full_r: None,
    step_m: 0.0025,
    // Calices stand 15 to 30 mm apart
    gap_m: 0.0150,
    fork: 1.00,
    // Assumed: a polyp divides once in one to two years
    fork_every_m: [0.012, 0.022],
    side_branches: 0.0,
    base_spread: 0.005 * M_YEAR,
    base_max_m: 0.018,
    // Growth of *Galaxea*, of the same family: 0.0094 a day at 1.2 cm/s, 0.0119 to 0.0128 at 9 to
    // 25. Its long flesh tears in a jet (kept in tanks; where that starts is assumed)
    current: CurrentTaste {
        still: 0.58,
        best: [0.06, 0.25],
        harsh: 0.40,
    },
    calice: None,
    polyp_m: 0.0,
    habit: None,
};

/// The torch, *Euphyllia glabrescens*: long tentacles that end in a round knob.
const TORCH: Traits = Traits {
    name: "Torch",
    calice: Some(Calice {
        widest_r: 0.0140,
        skirt_r: 0.80,
        skirt_m: 0.010,
        crown_r: 0.040,
        crown_m: 0.042,
        opaque: 0.7,
        young_height: 1.0,
    }),
    ..EUPHYLLIA
};

/// The branching hammer, *Euphyllia* (*Fimbriaphyllia*) *paraancora*: shorter tentacles, each with
/// a cross-piece at its end.
const HAMMER: Traits = Traits {
    name: "Hammer",
    calice: Some(Calice {
        widest_r: 0.0150,
        skirt_r: 0.80,
        skirt_m: 0.010,
        crown_r: 0.031,
        crown_m: 0.026,
        opaque: 0.8,
        young_height: 1.0,
    }),
    ..EUPHYLLIA
};

/// The branching frogspawn, *Euphyllia* (*Fimbriaphyllia*) *paradivisa*: tentacles that branch, a
/// knob on every end.
const FROGSPAWN: Traits = Traits {
    name: "Frogspawn",
    calice: Some(Calice {
        widest_r: 0.0140,
        skirt_r: 0.80,
        skirt_m: 0.010,
        crown_r: 0.030,
        crown_m: 0.026,
        opaque: 0.8,
        young_height: 1.0,
    }),
    ..EUPHYLLIA
};

/// The wall hammer, *Euphyllia* (*Fimbriaphyllia*) *ancora*: its polyps divide without parting, in
/// winding walls. Here they are tubes that stand so close that the flesh closes over them. Rates of
/// *E. paradivisa*; the narrow walls are assumed.
const WALL_HAMMER: Traits = Traits {
    name: "Wall hammer",
    tip_r: 0.0078,
    gap_m: 0.0015,
    fork: 0.70,
    fork_every_m: [0.008, 0.014],
    calice: Some(Calice {
        widest_r: 0.0110,
        skirt_r: 0.80,
        skirt_m: 0.012,
        crown_r: 0.020,
        crown_m: 0.015,
        opaque: 0.95,
        young_height: 1.0,
    }),
    ..EUPHYLLIA
};

/// *Goniopora columna*; sources at the top of this file.
const GONIOPORA: Traits = Traits {
    name: "Goniopora",
    form: Form::Massive,
    // Gives 1.6 mg/cm^2 on a day with 12 h of light; day against night as in *Stylophora*
    calc_dark: 0.36 * UMOL_CM2_H,
    calc_light: 0.95 * UMOL_CM2_H,
    par_ref: 100.0,
    // Assumed, per surface of the skeleton: the long polyps add much flesh to it
    pmax: 1.60 * UMOL_CM2_H,
    resp: 0.38 * UMOL_CM2_H,
    // Kept at 75 to 150 umol/m^2/s
    ik_range: [40.0, 130.0],
    // Assumed
    tissue: Cnp {
        c: 2.5,
        n: 2.5 / 8.5,
        p: 2.5 / 200.0,
    },
    // At 20 C its polyps came out to 60 to 75%, at 30 C to a third or not at all
    hot_c: 29.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_PORITID,
    // Assumed: a light, porous skeleton
    skeleton_g_m3: 1.3e6,
    tip_share: 0.98,
    tip_max: 0.015 * M_YEAR,
    tip_r: 0.0040,
    full_r: None,
    // Not used by a dome
    step_m: 0.0025,
    fork: 0.0,
    fork_every_m: [1.0, 1.0],
    side_branches: 0.0,
    // Its polyps sting; how much room it keeps is assumed
    gap_m: 0.020,
    base_spread: 0.005 * M_YEAR,
    base_max_m: 0.012,
    // Low to moderate and changing, it draws in when it is strong (kept in tanks; speeds assumed)
    current: CurrentTaste {
        still: 0.65,
        best: [0.04, 0.15],
        harsh: 0.30,
    },
    calice: None,
    // Up to 10 cm in the wild; in tanks mostly 3 to 5 (by eye)
    polyp_m: 0.040,
    habit: None,
};

/// A brain coral with common walls, *Favites*; sources at the top of this file.
const FAVITES: Traits = Traits {
    name: "Favites",
    // 1.9 mg/cm^2 on a day with 12 h of light; day against night as in *Stylophora*
    calc_dark: 0.43 * UMOL_CM2_H,
    calc_light: 1.13 * UMOL_CM2_H,
    par_ref: 110.0,
    pmax: 1.50 * UMOL_CM2_H,
    resp: 0.34 * UMOL_CM2_H,
    ik_range: [40.0, 160.0],
    hot_c: 30.5,
    cold_c: 18.0,
    nh3_lc50: NH3_LC50_LARGE_POLYPS,
    skeleton_g_m3: 1.6e6,
    tip_max: 0.010 * M_YEAR,
    // Sweeper tentacles come out at night; how far is assumed
    gap_m: 0.030,
    current: CurrentTaste {
        still: 0.62,
        best: [0.06, 0.20],
        harsh: 0.38,
    },
    // Flesh only: its tentacles are short, and in by day
    polyp_m: 0.003,
    ..GONIOPORA
};

/// *Lobophyllia hemprichii*; sources at the top of this file.
const LOBOPHYLLIA: Traits = Traits {
    name: "Lobophyllia",
    form: Form::Tubes,
    // Assumed, near those of *Caulastrea*
    calc_dark: 0.40 * UMOL_CM2_H,
    calc_light: 1.05 * UMOL_CM2_H,
    par_ref: 150.0,
    pmax: 1.45 * UMOL_CM2_H,
    resp: 0.36 * UMOL_CM2_H,
    // Seldom needs more than 100 umol/m^2/s in a tank
    ik_range: [35.0, 160.0],
    // Assumed: the thickest flesh of all
    tissue: Cnp {
        c: 3.0,
        n: 3.0 / 8.5,
        p: 3.0 / 200.0,
    },
    hot_c: 30.0,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_LARGE_POLYPS,
    // Assumed
    skeleton_g_m3: 1.7e6,
    tip_share: 0.97,
    tip_max: 0.030 * M_YEAR,
    tip_r: 0.0095,
    full_r: None,
    step_m: 0.0025,
    // Its flesh spreads over the rim
    gap_m: 0.0090,
    fork: 0.95,
    // Assumed: a polyp divides once in two years or so
    fork_every_m: [0.016, 0.028],
    side_branches: 0.0,
    base_spread: 0.006 * M_YEAR,
    base_max_m: 0.018,
    // Slow to moderate, it shrinks onto its skeleton when it is strong (kept in tanks; speeds assumed)
    current: CurrentTaste {
        still: 0.70,
        best: [0.03, 0.12],
        harsh: 0.28,
    },
    calice: Some(Calice {
        widest_r: 0.0134,
        skirt_r: 0.80,
        skirt_m: 0.010,
        crown_r: 0.019,
        crown_m: 0.008,
        opaque: 1.0,
        young_height: 0.55,
    }),
    polyp_m: 0.0,
    habit: None,
};

/// What the *Acropora* share; sources at the top of this file.
const ACROPORA: Traits = Traits {
    name: "",
    form: Form::Branching,
    // By day as measured on *A. hyacinthus*; day against night as in *A. tenuis*
    calc_dark: 0.37 * UMOL_CM2_H,
    calc_light: 0.87 * UMOL_CM2_H,
    par_ref: 175.0,
    // Between the two that were measured
    pmax: 1.50 * UMOL_CM2_H,
    resp: 0.35 * UMOL_CM2_H,
    // At home in bright water; kept at 200 to 350 umol/m^2/s
    ik_range: [80.0, 350.0],
    // Assumed: thin tissue, as in *Seriatopora*
    tissue: Cnp {
        c: 0.80,
        n: 0.80 / 8.5,
        p: 0.80 / 200.0,
    },
    // Among the first to bleach (assumed half a degree)
    hot_c: 29.5,
    cold_c: 20.0,
    nh3_lc50: NH3_LC50_ACROPORA,
    // Bulk density of branch tips of *A. muricata*; older parts fill up, see [`MOST_FILLED`]
    skeleton_g_m3: 0.88e6,
    tip_share: 0.45,
    tip_max: 0.046 * M_YEAR,
    tip_r: 0.0012,
    full_r: Some(0.0030),
    step_m: 0.0025,
    gap_m: 0.0030,
    // Its tips do not fork
    fork: 0.0,
    fork_every_m: [1.0, 1.0],
    side_branches: 0.0,
    // Assumed
    base_spread: 0.015 * M_YEAR,
    base_max_m: 0.025,
    // Metabolism of *A. formosa* in still water; the rest is hobby: strong and changing
    current: CurrentTaste {
        still: 0.67,
        best: [0.12, 0.35],
        harsh: 0.55,
    },
    calice: None,
    habit: None,
    polyp_m: 0.0012,
};

/// The staghorn, *Acropora muricata* (once *A. formosa*): long branches with room between them.
const STAGHORN: Traits = Traits {
    name: "Staghorn",
    // Up to 48 mm in half a year
    tip_max: 0.096 * M_YEAR,
    tip_r: 0.0015,
    full_r: Some(0.0046),
    step_m: 0.0030,
    gap_m: 0.0080,
    habit: Some(Habit {
        limbs: 4,
        stem_m: 0.010,
        climb: 0.75,
        hold: 0.05,
        upright: 0.05,
        limb_every_m: 0.040,
        branchlet_every_m: 0.030,
        twig_every_m: 0.040,
        bud_angle: 0.95,
        branchlet_m: [0.012, 0.040],
        branchlet_pace: 0.6,
        one_layer: false,
        crooked: 0.16,
    }),
    ..ACROPORA
};

/// *Acropora tenuis*: a cushion of slender upright branchlets.
const TENUIS: Traits = Traits {
    name: "Tenuis",
    // This species
    calc_dark: 0.18 * UMOL_CM2_H,
    calc_light: 0.45 * UMOL_CM2_H,
    par_ref: 370.0,
    pmax: 1.32 * UMOL_CM2_H,
    resp: 0.30 * UMOL_CM2_H,
    tip_max: 0.035 * M_YEAR,
    tip_r: 0.0011,
    full_r: Some(0.0028),
    gap_m: 0.0032,
    habit: Some(Habit {
        limbs: 7,
        stem_m: 0.008,
        climb: 0.60,
        hold: 0.08,
        upright: 0.10,
        limb_every_m: 0.020,
        branchlet_every_m: 0.009,
        twig_every_m: 0.016,
        bud_angle: 0.85,
        branchlet_m: [0.012, 0.030],
        branchlet_pace: 0.8,
        one_layer: false,
        crooked: 0.14,
    }),
    ..ACROPORA
};

/// *Acropora hyacinthus*: a table on a short stalk, a lawn of branchlets on top.
const TABLE: Traits = Traits {
    name: "Table Acropora",
    tip_r: 0.0013,
    full_r: Some(0.0032),
    step_m: 0.0032,
    gap_m: 0.0022,
    habit: Some(Habit {
        limbs: 8,
        stem_m: 0.020,
        climb: 0.12,
        hold: 0.30,
        upright: 0.35,
        limb_every_m: 0.008,
        branchlet_every_m: 0.0080,
        twig_every_m: 0.022,
        bud_angle: 0.95,
        branchlet_m: [0.011, 0.019],
        branchlet_pace: 0.6,
        one_layer: true,
        crooked: 0.10,
    }),
    ..ACROPORA
};

/// *Acropora humilis*: a cluster of thick fingers from a broad foot.
const HUMILIS: Traits = Traits {
    name: "Humilis",
    // Assumed: the slowest of the four
    tip_max: 0.025 * M_YEAR,
    tip_r: 0.0025,
    // Branches 8 to 24 mm thick, axial corallites 3 to 7
    full_r: Some(0.0062),
    step_m: 0.0030,
    gap_m: 0.0055,
    base_max_m: 0.032,
    habit: Some(Habit {
        limbs: 6,
        stem_m: 0.006,
        climb: 0.85,
        hold: 0.05,
        upright: 0.16,
        limb_every_m: 0.045,
        branchlet_every_m: 0.030,
        twig_every_m: 1.0,
        bud_angle: 0.75,
        branchlet_m: [0.025, 0.055],
        branchlet_pace: 0.9,
        one_layer: false,
        crooked: 0.09,
    }),
    ..ACROPORA
};

/// The stony corals. Append new ones: saves hold the number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StonySpecies {
    #[default]
    Stylophora,
    Seriatopora,
    Montipora,
    Caulastrea,
    Torch,
    Hammer,
    Frogspawn,
    Goniopora,
    Lobophyllia,
    Staghorn,
    Tenuis,
    Table,
    Humilis,
    WallHammer,
    Favites,
}

impl StonySpecies {
    pub const ALL: [StonySpecies; 15] = [
        StonySpecies::Stylophora,
        StonySpecies::Seriatopora,
        StonySpecies::Montipora,
        StonySpecies::Caulastrea,
        StonySpecies::Torch,
        StonySpecies::Hammer,
        StonySpecies::Frogspawn,
        StonySpecies::Goniopora,
        StonySpecies::Lobophyllia,
        StonySpecies::Staghorn,
        StonySpecies::Tenuis,
        StonySpecies::Table,
        StonySpecies::Humilis,
        StonySpecies::WallHammer,
        StonySpecies::Favites,
    ];

    pub const fn traits(self) -> &'static Traits {
        match self {
            StonySpecies::Stylophora => &STYLOPHORA,
            StonySpecies::Seriatopora => &SERIATOPORA,
            StonySpecies::Montipora => &MONTIPORA,
            StonySpecies::Caulastrea => &CAULASTREA,
            StonySpecies::Torch => &TORCH,
            StonySpecies::Hammer => &HAMMER,
            StonySpecies::Frogspawn => &FROGSPAWN,
            StonySpecies::WallHammer => &WALL_HAMMER,
            StonySpecies::Goniopora => &GONIOPORA,
            StonySpecies::Lobophyllia => &LOBOPHYLLIA,
            StonySpecies::Favites => &FAVITES,
            StonySpecies::Staghorn => &STAGHORN,
            StonySpecies::Tenuis => &TENUIS,
            StonySpecies::Table => &TABLE,
            StonySpecies::Humilis => &HUMILIS,
        }
    }
}
