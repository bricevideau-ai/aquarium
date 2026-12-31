//! Stony corals of shallow Indo-Pacific reefs: *Stylophora pistillata* with its blunt branches, the
//! needle coral *Seriatopora hystrix*, and *Montipora capricornis*, a rising whorl of thin plates. Of
//! the brightest water, *Acropora* in four shapes ([`crate::coral_axial`]): the staghorn *A. muricata*, the
//! cushion *A. tenuis*, the table *A. hyacinthus* and the fingers of *A. humilis*. Of
//! calmer places, with large fleshy polyps on tubes of their own ([`crate::coral_tubes`]): the candy
//! cane *Caulastrea furcata*, and what aquarists call *Euphyllia*, the torch *E. glabrescens*, the
//! hammer *E. paraancora* and the frogspawn *E. paradivisa* (the last two now in *Fimbriaphyllia*),
//! and the lobed brain coral *Lobophyllia hemprichii*. And the flowerpot *Goniopora columna*, a dome set
//! with flowers on long stalks ([`crate::coral_dome`]).
//!
//! A colony is a tree of branches ([`Branch`]) covered by a thin film of living tissue. In a plating
//! coral the branches are the spokes of one spiral sheet ([`crate::coral_sheet`]). What sets a
//! species apart is in its [`Traits`]. Every step the tissue
//! - photosynthesizes (its symbiotic algae) and breathes, in the light left over by the branches
//!   and plants above it,
//! - strains drifting particles out of the water and takes up ammonium, nitrate and phosphate,
//! - lays down aragonite: one calcium, one carbon and two alkalinity per mole.
//!
//! The aragonite is what makes it grow: most of it lengthens the branch tips, the rest thickens
//! the branches. Tips fork as they go, keep clear of each other and of the rock, and stop where
//! there is no room, which rounds the colony off into a ball. New skeleton has to be covered by
//! new tissue, so a coral short of food, light or nutrients grows slowly whatever the water holds.
//!
//! Carbon, nitrogen and phosphorus of the tissue are conserved exactly ([`CoralState::total`]).
//!
//! Sources for *Stylophora*, on this species unless noted:
//! - calcification 23.7 umol/cm^2/day at 195 umol photons/m^2/s, 12 h of light (Holcomb et al.
//!   2014); 2.6 times faster by day than by night (Moya et al. 2006);
//! - response to aragonite saturation (Gattuso et al. 1998) and to bicarbonate (Marubini et al.
//!   2008);
//! - respiration 0.44 umol O2/cm^2/h (Houlbreque et al. 2004), gross photosynthesis 14 ug
//!   C/cm^2/h (Ezzat et al. 2015);
//! - plankton 1.2 ng N and dissolved nitrogen 1.55 ng N per polyp and hour (Houlbreque et al.
//!   2004, MEPS 282);
//! - colonies gain 23 to 35 mm of length a year, fork at the tip, colonies round, branches of a colony avoid
//!   each other (Shaish & Rinkevich 2009; Shaish et al. 2007; Rinkevich & Loya 1983);
//! - tissue protein ~1 mg/cm^2 (Tambutte et al. 2015); skeleton 8 to 16% porous (Kramer et al. 2022).
//!
//! Sources for *Seriatopora hystrix*:
//! - gross photosynthesis 29.6 and respiration 9.65 ug O2/cm^2/h at 180 umol photons/m^2/s
//!   (icesjms 73, 715);
//! - branchlets 4 to 6 mm thick, calices ~1 mm wide (fmars.2025.1548482); tips tapering, polyps in
//!   rows along the branch (Indo-Malayan Reef Corals, Naturalis).
//!
//! Sources for *Montipora capricornis* (no rates found, they are assumed to be near those of
//! *Stylophora*):
//! - tiers, whorls or spirals of plates with immersed corallites and no bumps between them (CORAL
//!   Magazine 2018); wild ones up to 8 to 10 mm thick (Reef Builders 2019), in tanks thinner;
//! - plates of the genus are one-faced: the polyps are on top (AIMS, Corals of the World).
//!
//! Sources for *Euphyllia*. One year of *E. paradivisa* in bright light (Eyal et al. 2019) stands for all
//! three:
//! - it lengthens by 10.8 mm a year and lays down 1.56 g/cm^2 of calice, at a bulk density of 1.44;
//! - net photosynthesis per polyp 12.9 at most, saturating at 115 and balancing respiration at 25
//!   umol photons/m^2/s, so that respiration is 2.9 (the unit is not given, umol O2/h assumed);
//! - calices 20 to 30 mm wide in *E. glabrescens* (Corals of the World), 20 to 40 in *E.
//!   paraancora* (Luzon et al. 2017); a wide polyp divides in two.
//!
//! Sources for *Caulastrea furcata* (its metabolism is assumed, near that of *Galaxea* and
//! *Stylophora*):
//! - calices of just under 10 mm (Corals of the World); polyps divide in the middle (Reef Builders
//!   2018);
//! - fragments gain 6.4 mm in height in 160 days (fragmentation study, ResearchGate 329066373).
//!
//! Sources for *Lobophyllia hemprichii* (its metabolism is assumed):
//! - calices 16.5 to 26.8 mm wide (Coral Trait Database);
//! - transplanted pieces gain 10 to 12 mm in length in half a year (Pramuka Island, IOP Conf. Ser. 1033).
//!
//! Sources for *Goniopora columna* (its photosynthesis and respiration per surface are assumed):
//! - pieces of 1.9 g with five polyps gain 0.13% of their weight a day at 25 C (Biology 11, 436), on some
//!   0.8 to 2 cm^2, so 1.2 to 3 mg/cm^2/day;
//! - they grow well at 67 to 100 umol photons/m^2/s, and stay shut in the dark (Animals 12, 306);
//! - calices 3 to 5 mm wide, polyps up to 10 cm long.
//!
//! Sources for *Favites* (measured on its relative *Dipsastraea speciosa*; metabolism assumed):
//! - at Iriomote it gets 4.5 mm thicker a year at 1.6 g/cm^3, 0.7 g/cm^2 a year or 1.9 mg/cm^2/day (J. Jap.
//!   Coral Reef Soc. 15, 37);
//! - kept at 75 to 150 umol photons/m^2/s in a moderate current, with sweeper tentacles at night.
//!
//! Sources for *Acropora* (more in `docs/sources/acropora.md`):
//! - *A. hyacinthus* lays down 87 ug/cm^2/h at 175 umol photons/m^2/s (Venn et al. 2019); *A.
//!   tenuis* 0.45 umol/cm^2/h by day and 0.18 at night, and fixes 1.32 (Kurihara et al. 2018);
//! - *A. millepora* fixes 1.73 umol/cm^2/h, 1.24 of it net (journal.pone.0149598);
//! - tips of *A. muricata* gain up to 48 mm in half a year, at a bulk density of 0.88 (Anderson et
//!   al. 2017); tables widen by 44 mm a year all around, cushions by 30 (table S1 of ReefMod-GBR);
//! - *A. humilis*: branches 8 to 24 mm thick, axial corallites 3 to 7 mm wide (van der Meij &
//!   Visser 2011).
//!
//! Constants marked "assumed" have no measurement behind them.

use rayon::prelude::*;
use reef_kernels::chem::{
    solve_carbonate_system, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN,
};
use reef_kernels::rates::{best_at, q10_from};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::config::{RockArchetype, RockPiece};
use reef_procgen::{bake_aquascape, AquascapeField, BakedAquascape};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::chemistry::BulkChemState;
use crate::config::{PhotoperiodConfig, PumpConfig, TankConfig};
use crate::coral_axial::{self, Habit};
use crate::coral_dome;
use crate::coral_sheet::{self, Sheet};
use crate::coral_tissue::{
    self as tissue_of, pigment, surplus, ABSORBED, BEST_C, IK_RATIO, RESP_AT_C, RESP_Q10,
    UMOL_CM2_H,
};
use crate::coral_tubes::{self, Calice, Crowd};
use crate::current::{speed_at, CurrentTaste};
use crate::ecology::EcologyState;
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{fluid_cell, MacroalgaState};
use crate::matter::{
    nh3_wasting, uptake_dues, Cnp, Shortfall, Surroundings, NH3_LC50_ACROPORA,
    NH3_LC50_LARGE_POLYPS, NH3_LC50_PORITID,
};
use crate::nearby::Nearby;
use crate::random::roll;
use crate::rockwork::Moves;
use crate::surface_film::MUCUS_N;
use crate::vec3::{add_scaled, beside, cross, dist, dot, normalize, sub};

/// Bicarbonate half-saturation (`mol/m^3`): doubling 2 mM speeds calcification up by ~28%.
const K_HCO3: f32 = 1.55;
const HCO3_REF: f32 = 1.9;
/// Aragonite saturation of the reef water that growth is given for.
const OMEGA_REF: f32 = 4.0;

/// How far from `BEST_C` photosynthesis and growth are down to `exp(-1)` (C, assumed).
const WARMTH_WIDTH_C: f32 = 6.0;
/// Photosynthetic capacity goes with this power of the light that a branch is used to (assumed).
const CAPACITY_EXP: f32 = 0.3;
/// Least light, relative to that of a well-lit branch, down to which respiration falls, and the part of it that
/// is left in tissue that has thinned out to nothing (see [`upkeep`]).
const SHADE_LEAST: f32 = 0.25;
const UPKEEP_THIN: f32 = 0.2;
const UPKEEP_COVERED: f32 = 0.8;
/// Relative to healthy tissue, tissue too thin to grow, and thick enough to grow freely.
const THIN: f32 = 0.50;
const GROWS: f32 = 0.90;
/// Below this share of its normal carbon the tissue dies and leaves the bare skeleton.
const STARVED: f32 = 0.25;

/// Water strained of particles (m^3 per m^2 of coral and s): 10 mL/cm^2/h, which gives the
/// measured nitrogen intake at 7 ug/L of particulate nitrogen (assumed for reef water).
const CLEARANCE: f32 = 0.10 / SECONDS_PER_HOUR;
/// Fastest uptake and half-saturation (`mol/m^3`) of ammonium, nitrate and phosphate. Assumed,
/// set to give ~7 nmol N/cm^2/h at ~1 uM.
const UPTAKE: [(f32, f32); 3] = [
    (0.025 * UMOL_CM2_H, 4.0e-3),
    (0.010 * UMOL_CM2_H, 3.0e-3),
    (0.0015 * UMOL_CM2_H, 0.8e-3),
];

/// Most of its nitrogen that a colony sheds with solid mucus in one step.
const MOST_MUCUS: f64 = 0.1;

/// Molar mass (`g/mol`).
const CACO3_G: f32 = molar_mass::CACO3;
/// A tip keeps this much more from other colonies than from its own (m).
const COLONY_GAP_M: f32 = 0.007;
/// Thickness of the crust that grips the rock (m).
pub const BASE_THICK_M: f32 = 0.0020;

/// Bleaching: symbionts are lost above and below the temperatures in [`Traits`] (`1/day` per C,
/// assumed), and grow back over weeks.
const BLEACH_PER_C: f32 = 0.08;
const RECOVERY_DAYS: f32 = 20.0;

/// A part of a branching coral is given up if in a day it makes less than this times what it burns: that leaves
/// nothing for lime and mucus, which the others would have to pay for. For the corals here it is a midday light
/// of about 50 `umol/m^2/s`, the commonest inside living colonies on the reef (sources in
/// `docs/sources/stony-corals.md`; that flesh is given up below it is assumed).
const GIVEN_UP: f32 = 1.3;
/// But not if it makes more than this share of the mean of all living parts (assumed): a colony that is in
/// the shade as a whole goes hungry as a whole.
const POOR: f32 = 0.65;
/// Living parts of a branch this close to each other (m) share what they make (assumed). Around its girth
/// they do so anyway: the underside of a branch in the light stays alive.
const SHARES_M: f32 = 0.010;
/// A dead part is grown over again from its living edge if it makes this much more than it would have to
/// (assumed).
const TAKEN_BACK: f32 = 1.2;
/// How long the flesh lasts in complete darkness, and how long it takes to cover a part again (days, assumed).
const DIES_BACK_DAYS: f32 = 30.0;
const HEALS_DAYS: f32 = 60.0;
/// A colony that has lost this share of its flesh is dead.
const LAST_BIT: f32 = 0.98;

/// Colonies of each species.
pub const MAX_COLONIES: usize = 4;
/// Points a colony may grow to, and one that is put in full-grown (it then only gets stouter, as if
/// its keeper trimmed it).
pub(crate) const MAX_NODES: usize = 6000;
pub(crate) const MAX_NODES_GROWN: usize = 40_000;
/// Shade, reach and resting places are worked out again this often (s).
const REFRESH_S: f32 = SECONDS_PER_DAY;
/// Colonies are put in at least this far from each other and from a Sargassum (m).
const SPACING_M: f32 = 0.10;
/// Length of the aragonite added to each tip in one round while a colony is grown before it is put in (m), and the
/// most rounds.
pub(crate) const ROUND_M: f32 = 0.0002;
pub(crate) const MOST_ROUNDS: usize = 2000;

/// Looks: condition from which its polyps come out, and how much more until they are all out (assumed).
const POLYPS_OUT_FROM: f32 = 0.35;
const POLYPS_OUT_RANGE: f32 = 0.45;
/// Tips that are this much thicker than those of a usual colony make a stout one: less comes with age.
const STOUT: f32 = 1.28;

/// The place of a new colony (m): distance to the glass, the surface, the sand and the pumps, and how level the
/// ground has to be (y of its normal).
mod site {
    pub const GLASS_M: f32 = 0.07;
    pub const SURFACE_M: f32 = 0.09;
    pub const SAND_M: f32 = 0.015;
    pub const PUMP_M: f32 = 0.10;
    pub const LEVEL: f32 = 0.7;
    /// Room for the first years: around it at this distance and height, this far from the rock; and above it.
    pub const AROUND_M: f32 = 0.03;
    pub const AROUND_UP_M: f32 = 0.035;
    pub const AROUND_FREE_M: f32 = 0.008;
    pub const ABOVE_M: f32 = 0.06;
    pub const ABOVE_FREE_M: f32 = 0.02;
    /// Heights at which light and current are looked up.
    pub const LIGHT_UP_M: f32 = 0.03;
    pub const CURRENT_UP_M: f32 = 0.02;
    /// How places compare (assumed): light, of which this is plenty (`umol/m^2/s`), counts 1; then the current,
    /// level ground, and being in front.
    pub const PLENTY_PAR: f32 = 150.0;
    pub const CURRENT: f32 = 1.2;
    pub const UPRIGHT: f32 = 0.2;
    pub const FRONT: f32 = 0.4;
}

/// A new fragment: heights it can have (m), radius of its stub relative to a full branch, how deep that is
/// set into the rock, how long until it forks, and radius of the crust it starts with (m).
const FRAGMENT_M: [f32; 2] = [0.015, 0.08];
const DEFAULT_FRAGMENT_M: f32 = 0.035;
const STUB_R: f32 = 1.25;
const STUB_DEPTH_M: f32 = 0.001;
const STUB_FORKS_M: f32 = 0.012;
const STUB_BASE_M: f32 = 0.008;
/// The same of a colony that has grown for years: length of its stem (m), and how near its tubes come
/// to each other (see [`Crowd`]). In tubes of young pieces and other species this is at least `LOOSE`.
const GROWN_STEM_M: f32 = 0.010;
const GROWN_NEAR: f32 = 0.4;
const LOOSE: f32 = 1.1;
/// Polyps longer than this (m) make a young dome lower, by this factor.
const LONG_POLYP_M: f32 = 0.01;
const LOW_DOME: f32 = 0.6;
/// A young table counts as this much of its width high; a plate gets this much wider than high.
const TABLE_HEIGHT: f32 = 0.6;
const PLATE_WIDTH: f32 = 1.5;

/// Shade and room around a colony. How far from the ground animals and algae need it free, and from its
/// skeleton (m); how far beyond its size it can reach (m), and the factor on that within which ground is looked at.
const OVER_GROUND_M: f32 = 0.008;
const CLOSED_M: f32 = 0.006;
const REACH_MARGIN_M: f32 = 0.02;
const REACH_FACTOR: f32 = 1.5;
/// Light is looked up at this many radii from the middle of a branch, just outside its polyps; and at this much
/// of the polyps of a dome. Its underside gets at least `DOME_LEAST_SKY` of the sky.
const OUTSIDE: f32 = 1.5;
const OUTSIDE_POLYPS: f32 = 1.05;
const DOME_LEAST_SKY: f32 = 0.1;
/// Least radius of the balls that stand for a plate, whose points lie further apart (m), and radius of those that
/// stand for a crown of tentacles, relative to it.
const PLATE_BALL_M: f32 = 0.0025;
const CROWN_BALL: f32 = 0.6;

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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoralConfig {
    /// Colonies of each species.
    pub stylophora: usize,
    pub seriatopora: usize,
    pub montipora: usize,
    pub caulastrea: usize,
    pub torch: usize,
    pub hammer: usize,
    pub frogspawn: usize,
    pub wall_hammer: usize,
    pub goniopora: usize,
    pub lobophyllia: usize,
    pub favites: usize,
    pub staghorn: usize,
    pub tenuis: usize,
    pub table_acropora: usize,
    pub humilis: usize,
    /// Height of the branching fragments that are put in; plates are half as wide again (m).
    pub fragment_m: f32,
}

impl CoralConfig {
    pub fn colonies(&mut self, species: StonySpecies) -> &mut usize {
        match species {
            StonySpecies::Stylophora => &mut self.stylophora,
            StonySpecies::Seriatopora => &mut self.seriatopora,
            StonySpecies::Montipora => &mut self.montipora,
            StonySpecies::Caulastrea => &mut self.caulastrea,
            StonySpecies::Torch => &mut self.torch,
            StonySpecies::Hammer => &mut self.hammer,
            StonySpecies::Frogspawn => &mut self.frogspawn,
            StonySpecies::WallHammer => &mut self.wall_hammer,
            StonySpecies::Goniopora => &mut self.goniopora,
            StonySpecies::Lobophyllia => &mut self.lobophyllia,
            StonySpecies::Favites => &mut self.favites,
            StonySpecies::Staghorn => &mut self.staghorn,
            StonySpecies::Tenuis => &mut self.tenuis,
            StonySpecies::Table => &mut self.table_acropora,
            StonySpecies::Humilis => &mut self.humilis,
        }
    }
}

impl Default for CoralConfig {
    fn default() -> Self {
        Self {
            stylophora: 0,
            seriatopora: 0,
            montipora: 0,
            caulastrea: 0,
            torch: 0,
            hammer: 0,
            frogspawn: 0,
            wall_hammer: 0,
            goniopora: 0,
            lobophyllia: 0,
            favites: 0,
            staghorn: 0,
            tenuis: 0,
            table_acropora: 0,
            humilis: 0,
            fragment_m: DEFAULT_FRAGMENT_M,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Node {
    pub pos: [f32; 3],
    pub radius: f32,
    /// Share of the light that the branches above let through.
    pub open: f32,
    /// How much of the skeleton here is covered with living flesh, 0 (bare) to 1. Saved on its own
    /// ([`CoralState::flesh`]), so that older saves still load.
    #[serde(skip, default = "covered")]
    pub flesh: f32,
}

fn covered() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Branch {
    /// Centreline; starts inside the parent branch.
    pub nodes: Vec<Node>,
    pub dir: [f32; 3],
    /// Still lengthening: has not forked and has room ahead.
    pub growing: bool,
    /// Length at which it forks (m).
    pub(crate) fork_at: f32,
    pub(crate) order: u32,
}

impl Branch {
    pub fn tip(&self) -> &Node {
        self.nodes.last().expect("a branch has nodes")
    }

    pub fn length_m(&self) -> f32 {
        self.length_from(0)
    }

    /// Length from point `at` to the tip.
    pub(crate) fn length_from(&self, at: usize) -> f32 {
        self.nodes[at..]
            .windows(2)
            .map(|w| dist(w[0].pos, w[1].pos))
            .sum()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Colony {
    /// Saved on its own ([`CoralState::kinds`]), so that older saves still load.
    #[serde(skip)]
    pub species: StonySpecies,
    /// How the branches of a plating coral hang together.
    #[serde(skip)]
    pub sheet: Sheet,
    pub seed: u32,
    /// Colour form (see `LOOKS` in the viewer's `stony_coral_view.gd`).
    pub form: u8,
    pub anchor: [f32; 3],
    pub normal: [f32; 3],
    pub patch: usize,
    pub branches: Vec<Branch>,
    /// Radius of the crust on the rock (m).
    pub base_m: f32,
    pub tissue: Cnp,
    /// Aragonite it has laid down in this tank, and what it came with (`mol`).
    pub calcified_mol: f64,
    pub imported_mol: f64,
    /// Symbiotic algae relative to a healthy coral.
    pub symbionts: f32,
    pub alive: bool,
    /// Mean calcification of the last day (`mol/m^2/s`).
    pub calcification: f32,
    pub(crate) rng: u32,
}

impl Colony {
    pub fn traits(&self) -> &'static Traits {
        self.species.traits()
    }

    /// Living surface (m^2).
    pub fn area_m2(&self) -> f32 {
        let branches: f32 = match self.traits().form {
            Form::Branching => self.branches.iter().map(branch_area).sum(),
            Form::Plating => coral_sheet::area(self),
            Form::Tubes => coral_tubes::area(self),
            Form::Massive => coral_dome::area(self),
        };
        branches - self.bare_m2() + self.living_base_m2()
    }

    /// Surface of the branches that flesh has left (m^2).
    fn bare_m2(&self) -> f32 {
        if self.traits().form != Form::Branching {
            return 0.0;
        }
        let bare = |b: &Branch| -> f32 {
            let areas = node_areas(b).into_iter().zip(&b.nodes);
            areas.map(|(a, n)| a * (1.0 - n.flesh)).sum()
        };
        self.branches.iter().map(bare).sum()
    }

    /// Share of the surface of its branches that flesh has left.
    pub fn bare_share(&self) -> f32 {
        let all: f32 = self.branches.iter().map(branch_area).sum();
        self.bare_m2() / all.max(1e-12)
    }

    /// Living surface of the crust on the rock (m^2). Below tubes it is bare, and a dome covers it.
    fn living_base_m2(&self) -> f32 {
        match self.traits().form {
            Form::Tubes | Form::Massive => 0.0,
            // Alive as long as the foot of the stem is
            _ => PI * self.base_m * self.base_m * self.branches[0].nodes[0].flesh,
        }
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.branches.iter().flat_map(|b| &b.nodes)
    }

    /// Living surface that each node stands for (m^2), per branch.
    fn node_areas(&self) -> Vec<Vec<f32>> {
        let living = |b: &Branch| {
            let areas = node_areas(b).into_iter().zip(&b.nodes);
            areas.map(|(a, n)| a * n.flesh).collect()
        };
        match self.traits().form {
            Form::Branching => self.branches.iter().map(living).collect(),
            Form::Plating => coral_sheet::node_areas(self),
            Form::Tubes => coral_tubes::node_areas(self),
            Form::Massive => coral_dome::node_areas(self),
        }
    }

    /// Where the living skin over point `n` of branch `b` meets the water, and the way out of it.
    fn skin(&self, b: &Branch, n: &Node) -> ([f32; 3], [f32; 3]) {
        match self.traits().form {
            Form::Massive => (coral_dome::surface(b), b.dir),
            _ => (n.pos, [0.0, 1.0, 0.0]),
        }
    }

    /// How much thicker its tips are than those of a usual colony ([`Size::grown`]).
    pub fn stout(&self) -> f32 {
        let tips = self.branches.iter().map(|b| b.tip().radius);
        let by = tips.fold(f32::INFINITY, f32::min) / self.traits().tip_r;
        // Tips that have stopped thicken a little with age
        if self.traits().form == Form::Branching && by > STOUT {
            by
        } else {
            1.0
        }
    }

    pub(crate) fn node_count(&self) -> usize {
        self.branches.iter().map(|b| b.nodes.len()).sum()
    }

    /// Volume of the skeleton as drawn, what lies inside the forks counted twice (m^3).
    pub fn volume_m3(&self) -> f32 {
        let body: f32 = match self.traits().form {
            Form::Branching | Form::Tubes => self
                .branches
                .iter()
                .flat_map(|b| b.nodes.windows(2))
                .map(|w| {
                    let (a, b) = (w[0].radius, w[1].radius);
                    PI * (a * a + a * b + b * b) / 3.0 * dist(w[0].pos, w[1].pos)
                })
                .sum(),
            Form::Plating => coral_sheet::volume(self),
            Form::Massive => coral_dome::volume(self),
        };
        body + PI * self.base_m * self.base_m * BASE_THICK_M
    }

    pub fn skeleton_g(&self) -> f32 {
        (self.calcified_mol + self.imported_mol) as f32 * CACO3_G
    }

    /// Height above the anchor and greatest width (m).
    pub fn size_m(&self) -> [f32; 2] {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for n in self.nodes() {
            for k in 0..3 {
                lo[k] = lo[k].min(n.pos[k] - n.radius);
                hi[k] = hi[k].max(n.pos[k] + n.radius);
            }
        }
        [hi[1] - self.anchor[1], (hi[0] - lo[0]).max(hi[2] - lo[2])]
    }

    /// Scarcest of carbon, nitrogen and phosphorus relative to healthy tissue on all its surface.
    pub fn condition(&self) -> f32 {
        let a = self.area_m2() as f64;
        let (t, full) = (&self.tissue, self.traits().tissue);
        (t.c / full.c).min(t.n / full.n).min(t.p / full.p).max(0.0) as f32 / a as f32
    }

    /// How far its polyps are out by day, 0 (drawn in) to 1: less when it feels bad and in a harsh
    /// current. Only for looks, and assumed.
    pub fn expansion(&self, flow: &FlowFieldCache) -> f32 {
        let feels = ((self.condition().min(self.symbionts) - POLYPS_OUT_FROM) / POLYPS_OUT_RANGE)
            .clamp(0.0, 1.0);
        let speeds = self.branches.iter().map(|b| {
            let (at, out) = self.skin(b, b.tip());
            speed_at(flow, at, out)
        });
        let speed = speeds.sum::<f32>() / self.branches.len() as f32;
        feels * self.traits().current.open(speed)
    }

    /// Only the skeleton stays; what becomes of the tissue is for the caller to say.
    fn die(&mut self) {
        self.tissue = Cnp::default();
        self.alive = false;
        self.calcification = 0.0;
    }

    pub(crate) fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }
}

/// Side of a branch, and its dome-shaped tip while that is a tip.
fn branch_area(b: &Branch) -> f32 {
    let side: f32 = b
        .nodes
        .windows(2)
        .map(|w| PI * (w[0].radius + w[1].radius) * dist(w[0].pos, w[1].pos))
        .sum();
    let r = b.tip().radius;
    side + 2.0 * PI * r * r
}

/// Surface that each node stands for (m^2); sums to [`branch_area`].
fn node_areas(b: &Branch) -> Vec<f32> {
    let mut a = vec![0.0; b.nodes.len()];
    for (i, w) in b.nodes.windows(2).enumerate() {
        let s = 0.5 * PI * (w[0].radius + w[1].radius) * dist(w[0].pos, w[1].pos);
        a[i] += s;
        a[i + 1] += s;
    }
    let r = b.tip().radius;
    *a.last_mut().expect("nodes") += 2.0 * PI * r * r;
    a
}

/// How far a colony is grown before it is put in: until it is this high or this wide (m).
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub height_m: f32,
    pub width_m: f32,
    most_nodes: usize,
    /// Length of the stem it starts from.
    stem_m: f32,
    stout: f32,
    /// See [`Crowd`].
    near: f32,
}

impl Size {
    /// A young piece, as one buys them.
    pub fn fragment(height_m: f32) -> Self {
        Self {
            height_m: height_m.clamp(FRAGMENT_M[0], FRAGMENT_M[1]),
            width_m: f32::INFINITY,
            most_nodes: MAX_NODES,
            stem_m: 0.0,
            stout: 1.0,
            near: 1.0,
        }
    }

    /// A colony that has grown for years, its branches `stout` times as thick as usual and as far apart:
    /// species of a genus, and colonies of one species, differ that much.
    pub fn grown(height_m: f32, width_m: f32, stout: f32) -> Self {
        Self {
            stout,
            near: GROWN_NEAR,
            height_m,
            width_m,
            most_nodes: MAX_NODES_GROWN,
            stem_m: GROWN_STEM_M,
        }
    }
}

/// What a colony asked of one water cell: ammonium, nitrate, phosphate (`mol`).
#[derive(Clone, Copy, Debug)]
struct Request {
    colony: usize,
    bulk: usize,
    want: [f32; 3],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CoralState {
    pub colonies: Vec<Colony>,
    /// Tissue carbon, nitrogen and phosphorus brought in and taken out with colonies, and gained
    /// from (+) or given to (-) the tank (`mol`).
    pub imported: Cnp,
    pub exported: Cnp,
    pub gained: Cnp,
    /// Tissue that has come off since it was last laid out to rot, and the surface patch it lies on.
    #[serde(skip)]
    pub fallen: Vec<(usize, Cnp)>,
    /// Drifting particles eaten so far (`g` dry).
    pub eaten_g: f64,
    /// Aragonite laid down by all colonies so far (`mol`).
    pub calcified_mol: f64,
    pub died: u32,
    /// Alkalinity and oxygen owed to the water for the nutrients it gave (`mol`), and where.
    due_ta: f64,
    due_o2: f64,
    /// Changes whenever shade and reach were worked out again.
    pub revision: u32,
    since_refresh_s: f32,
    /// Share of the light left for each surface patch, and whether a colony stands in its way
    /// (empty = no corals).
    pub patch_light: Vec<f32>,
    pub blocked: Vec<bool>,
    #[serde(skip)]
    pending: Vec<Request>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CoralTelemetry {
    pub alive: usize,
    pub height_cm: f32,
    pub width_cm: f32,
    pub branches: usize,
    pub area_cm2: f32,
    pub skeleton_g: f32,
    /// Mean over the living surface (`mg CaCO3/cm^2/day`).
    pub calcification: f32,
    /// Lowest condition and symbiont level of any (1 = healthy).
    pub condition: f32,
    pub symbionts: f32,
    /// Share of the branches that flesh has left in the shade.
    pub bare: f32,
    pub eaten_g: f32,
}

/// The parts of the tank a coral lives on and gives back to.
pub struct ReefSite<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub light: &'a LightFieldCache,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub salinity_ppt: f32,
    /// Light now relative to midday.
    pub light_mult: f32,
    pub photoperiod: &'a PhotoperiodConfig,
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
}

/// A branch segment, a piece of plate or a crown of tentacles, as a small opaque body.
#[derive(Clone, Copy)]
struct Body {
    at: [f32; 3],
    r: f32,
    face: f32,
    /// A plate hides nothing when seen edge-on.
    normal: Option<[f32; 3]>,
    /// Piece of a closed surface: light that passes it from inside to outside meets it there only.
    closed: bool,
}

/// What stands in the light. With many bodies, those far off are taken together by blocks.
struct Shade {
    bodies: Vec<Body>,
    /// All that is in a block as one body, and which bodies these are.
    blocks: Vec<(Body, std::ops::Range<usize>)>,
}

impl Shade {
    /// More bodies than this are put in blocks.
    const MANY: usize = 20_000;
    const BLOCK_M: f32 = 0.02;
    /// From here on a block counts as one body (m).
    const FAR_M: f32 = 0.06;

    fn new(mut bodies: Vec<Body>) -> Self {
        let mut blocks: Vec<(Body, std::ops::Range<usize>)> = Vec::new();
        if bodies.len() > Self::MANY {
            let block = |b: &Body| b.at.map(|x| (x / Self::BLOCK_M).floor() as i32);
            bodies.sort_by_key(block);
            let mut from = 0;
            for of_one in bodies.chunk_by(|a, b| block(a) == block(b)) {
                let sum = |f: &dyn Fn(&Body) -> f32| of_one.iter().map(f).sum::<f32>();
                // A plate is seen from any side: half its face on average
                let seen = |b: &Body| match (b.normal, b.closed) {
                    (None, _) => b.face,
                    (_, false) => 0.5 * b.face,
                    // Its far side only
                    (_, true) => 0.25 * b.face,
                };
                let face = sum(&seen);
                let whole = Body {
                    at: std::array::from_fn(|k| sum(&|b| b.at[k] * seen(b)) / face.max(1e-12)),
                    r: 0.5 * Self::BLOCK_M,
                    face,
                    normal: None,
                    closed: false,
                };
                blocks.push((whole, from..from + of_one.len()));
                from += of_one.len();
            }
        }
        Self { bodies, blocks }
    }

    /// Share of the light that reaches `q`, on something of radius `own`. What stands in the light is
    /// added up for each part of the sky, so that a dense colony to one side leaves the rest open.
    fn open_at(&self, q: [f32; 3], own: f32) -> f32 {
        let mut depth = [0.0_f32; sky::PARTS];
        let mut pass = |b: &Body| {
            let d = sub(b.at, q);
            let d2 = dot(d, d);
            if d[1] <= 0.0 || d2 < (own + 0.5 * b.r).powi(2) {
                return;
            }
            let l = d2.sqrt();
            let turned = b.normal.map_or(1.0, |n| {
                let along = dot(n, d) / l;
                if b.closed {
                    along.max(0.0)
                } else {
                    along.abs()
                }
            });
            // Share of a sky that is brightest overhead
            let part = b.face * turned * d[1] / (d2 * l) / PI;
            sky::add(&mut depth, d.map(|x| x / l), b.r / l, part);
        };
        if self.blocks.is_empty() {
            self.bodies.iter().for_each(pass);
        } else {
            for (whole, range) in &self.blocks {
                if dist(whole.at, q) > Self::FAR_M {
                    pass(whole);
                } else {
                    self.bodies[range.clone()].iter().for_each(&mut pass);
                }
            }
        }
        // The rest of it is dark anyway
        let lit = &depth[..sky::LIT];
        let through = lit.iter().map(|d| (-(sky::PARTS as f32) * d).exp());
        through.sum::<f32>() / sky::LIT as f32
    }
}

/// The half-space above in parts that would give a level surface the same light if it were bright all over: rings
/// around the zenith, cut in sectors. Light from the air is bent towards the vertical at the surface, to
/// 49 degrees at most, so only the inner rings are lit (`1 / 1.33^2 = 0.565` of all; 4 of 7 are 0.571).
mod sky {
    use std::f32::consts::TAU;
    use std::sync::LazyLock;

    const RINGS: usize = 7;
    const LIT_RINGS: usize = 4;
    const SECTORS: usize = 8;
    pub const PARTS: usize = RINGS * SECTORS;
    /// The first so many parts are the bright ones.
    pub const LIT: usize = LIT_RINGS * SECTORS;
    /// About half the width of a part (radians): what looks larger is spread over several.
    const HALF: f32 = 0.18;

    static MIDDLES: LazyLock<[[f32; 3]; PARTS]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let sin2 = ((i / SECTORS) as f32 + 0.5) / RINGS as f32;
            let turn = ((i % SECTORS) as f32 + 0.5) / SECTORS as f32 * TAU;
            let (s, c) = turn.sin_cos();
            [sin2.sqrt() * c, (1.0 - sin2).sqrt(), sin2.sqrt() * s]
        })
    });

    /// What is nearer counts as this wide (radians): a little less than half of the sky.
    const WIDEST: f32 = 1.5;

    /// Add what hides `share` of the sky towards `dir` and looks `wide` (radius, radians).
    pub fn add(depth: &mut [f32; PARTS], dir: [f32; 3], wide: f32, share: f32) {
        let ring = ((1.0 - dir[1] * dir[1]) * RINGS as f32) as usize;
        let turn = (dir[2].atan2(dir[0]) / TAU).rem_euclid(1.0);
        let sector = (turn * SECTORS as f32) as usize;
        let at = ring.min(RINGS - 1) * SECTORS + sector.min(SECTORS - 1);
        if wide < HALF {
            depth[at] += share;
            return;
        }
        let least = wide.min(WIDEST).cos();
        let within = |i: usize| {
            let m = MIDDLES[i];
            i == at || m[0] * dir[0] + m[1] * dir[1] + m[2] * dir[2] > least
        };
        let n = (0..PARTS).filter(|&i| within(i)).count() as f32;
        for (i, d) in depth.iter_mut().enumerate() {
            if within(i) {
                *d += share / n;
            }
        }
    }
}

/// Calcification relative to reef water: the measured response to aragonite saturation (fit
/// after Gattuso et al. 1998, of which only the shape counts here) times that to bicarbonate.
pub fn carbonate_response(omega: f32, hco3: f32) -> f32 {
    let by_omega = |o: f32| 1214.0 * (1.0 - (-o / 0.72).exp()) - 732.0;
    let by_hco3 = |h: f32| h / (h + K_HCO3);
    (by_omega(omega) / by_omega(OMEGA_REF)).max(0.0) * by_hco3(hco3.max(0.0)) / by_hco3(HCO3_REF)
}

/// Saturation light and photosynthetic capacity of a branch used to a midday light of `peak`.
fn acclimate(t: &Traits, peak: f32) -> (f32, f32) {
    let ik = (IK_RATIO * peak).clamp(t.ik_range[0], t.ik_range[1]);
    // Shade-grown branches invest in pigment rather than in capacity
    (
        ik,
        t.pmax * (ik / (IK_RATIO * t.par_ref)).powf(CAPACITY_EXP),
    )
}

/// Respiration relative to a well-lit, well-covered branch: in deep shade tissue breathes half as much, as
/// *Stylophora* does in 8% of the light (McCloskey & Muscatine 1984), and thin tissue has less to keep up
/// (assumed).
fn upkeep(t: &Traits, ik: f32, cover: f32) -> f32 {
    (ik / (IK_RATIO * t.par_ref)).clamp(SHADE_LEAST, 1.0).sqrt()
        * (UPKEEP_THIN + UPKEEP_COVERED * cover.clamp(0.0, 1.0))
}

/// Light through a day relative to midday, by the half hour.
type Day = [f32; HALF_HOURS];
const HALF_HOURS: usize = 48;

fn day_of(photoperiod: &PhotoperiodConfig) -> Day {
    std::array::from_fn(|h| photoperiod.mean_intensity(0.5 * h as f32, 0.5))
}

/// What a well-covered part with a midday light of `peak` makes in a day relative to what it burns.
fn support(t: &Traits, peak: f32, day: &Day) -> f32 {
    let (ik, pmax) = acclimate(t, peak);
    let lit = day.iter().map(|l| (peak * l / ik).tanh()).sum::<f32>() / day.len() as f32;
    pmax * lit / (t.resp * upkeep(t, ik, 1.0))
}

/// What each point of a branch has to live on, if it makes `fed` and shares with the flesh close by.
fn shared(b: &Branch, fed: &[f32]) -> Vec<f32> {
    let mut along = vec![0.0; b.nodes.len()];
    for i in 1..along.len() {
        along[i] = along[i - 1] + dist(b.nodes[i - 1].pos, b.nodes[i].pos);
    }
    let of = |i: usize| {
        // The point itself counts whether it is alive or not: it may be grown over again
        let (mut sum, mut all) = (fed[i], 1.0);
        let mut take = |j: usize| {
            let near = 1.0 - (along[j] - along[i]).abs() / SHARES_M;
            let weight = near.max(0.0) * b.nodes[j].flesh;
            sum += weight * fed[j];
            all += weight;
            near > 0.0
        };
        let _ = (0..i).rev().all(&mut take);
        let _ = (i + 1..fed.len()).all(&mut take);
        sum / all
    };
    (0..fed.len()).map(of).collect()
}

/// Let flesh leave the parts of a branching coral that do not feed themselves, and grow back over those that
/// would. `peak` is the midday light on each node, `days` the time gone by. Returns the tissue that was lost.
fn die_back(c: &mut Colony, peak: &[Vec<f32>], day: &Day, days: f32) -> Cnp {
    let t = c.traits();
    let was = c.area_m2();
    let key = |p: [f32; 3]| p.map(f32::to_bits);
    // Branches start at a point of the one they grow out of
    let mut joints: HashMap<[u32; 3], f32> = HashMap::new();
    for b in &c.branches {
        for n in [&b.nodes[0], b.tip()] {
            let best = joints.entry(key(n.pos)).or_default();
            *best = best.max(n.flesh);
        }
    }
    let fed: Vec<Vec<f32>> = (peak.iter())
        .map(|p| p.iter().map(|&p| support(t, p, day)).collect())
        .collect();
    let fed: Vec<Vec<f32>> = (c.branches.iter().zip(&fed))
        .map(|(b, fed)| shared(b, fed))
        .collect();
    let areas = c.node_areas();
    let each = || areas.iter().flatten().zip(fed.iter().flatten());
    let mean = each().map(|(a, f)| a * f).sum::<f32>() / each().map(|(a, _)| a).sum::<f32>();
    let least = GIVEN_UP.min(POOR * mean);
    for (b, fed) in c.branches.iter_mut().zip(&fed) {
        let old: Vec<f32> = b.nodes.iter().map(|n| n.flesh).collect();
        for (i, n) in b.nodes.iter_mut().enumerate() {
            if fed[i] < least {
                n.flesh = (n.flesh - (1.0 - fed[i] / least) * days / DIES_BACK_DAYS).max(0.0);
            } else if fed[i] > TAKEN_BACK * least && n.flesh < 1.0 {
                let beside = old[i.saturating_sub(1)..(i + 2).min(old.len())].iter();
                let edge = beside.fold(joints.get(&key(n.pos)).copied().unwrap_or(0.0), |a, &f| {
                    a.max(f)
                });
                if edge > 0.5 {
                    n.flesh = (n.flesh + days / HEALS_DAYS).min(1.0);
                }
            }
        }
        // A tip without flesh does not lengthen again
        b.growing &= b.tip().flesh > 0.5;
    }
    let left = (c.area_m2() / was.max(1e-12)).min(1.0);
    let lost = c.tissue.scaled(1.0 - left as f64);
    c.tissue.add(lost.scaled(-1.0));
    lost
}

fn fragment_seed(species: StonySpecies, k: usize, seed: u64) -> u32 {
    let line = (k + 8 * species as usize) as u32;
    hash_u32(seed as u32 ^ (line + 1).wrapping_mul(0x2f6b_91d5))
}

impl Traits {
    /// Midday light between which it does well (`umol/m^2/s`): it can adapt down to the first, and no
    /// harm from too much is modelled.
    pub fn light_range(&self) -> [f32; 2] {
        [self.ik_range[0] / IK_RATIO, f32::INFINITY]
    }
}

impl CoralState {
    /// Put in young colonies of a species, or take its last ones out, until there are `count`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_count(
        &mut self,
        species: StonySpecies,
        count: usize,
        fragment_m: f32,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        macroalga: &MacroalgaState,
        seed: u64,
    ) {
        let before = self.count(species);
        while self.count(species) > count {
            let last = self.colonies.iter().rposition(|c| c.species == species);
            let c = self.colonies.remove(last.expect("counted"));
            self.exported.add(c.tissue);
        }
        while self.count(species) < count.min(MAX_COLONIES) {
            let Some(site) = self.choose_site(species, baked, light, flow, pumps, macroalga) else {
                break;
            };
            self.add(species, site, None, Size::fragment(fragment_m), baked, seed);
        }
        if self.count(species) != before {
            self.refresh(baked);
        }
    }

    /// A young colony on patch `site`, in colour form `form` or the next one.
    fn add(
        &mut self,
        species: StonySpecies,
        site: usize,
        form: Option<u8>,
        size: Size,
        baked: &BakedAquascape,
        seed: u64,
    ) {
        // Seeds tell colonies apart, also after one in the middle was taken out
        let k = (self.count(species)..)
            .step_by(8 * StonySpecies::ALL.len())
            .find(|&k| {
                let seed = fragment_seed(species, k, seed);
                self.colonies.iter().all(|c| c.seed != seed)
            })
            .expect("a free seed");
        let mut c = self.fragment(species, site, k, size, baked, seed);
        c.form = form.unwrap_or(c.form);
        self.imported.add(c.tissue);
        self.colonies.push(c);
    }

    /// Put a colony on patch `site`, wherever that is. [`Self::refresh`] must follow.
    pub(crate) fn plant(
        &mut self,
        species: StonySpecies,
        site: usize,
        form: Option<u8>,
        size: Size,
        baked: &BakedAquascape,
        seed: u64,
    ) {
        self.add(species, site, form, size, baked, seed);
    }

    /// Break the colony with this seed off and glue it on patch `site`, standing as it did.
    pub(crate) fn relocate(&mut self, seed: u32, site: usize, baked: &BakedAquascape) {
        let p = &baked.patches;
        let to = [p.pos_x[site], p.pos_y[site], p.pos_z[site]];
        for c in self.colonies.iter_mut().filter(|c| c.seed == seed) {
            let by = sub(to, c.anchor);
            for n in c.branches.iter_mut().flat_map(|b| &mut b.nodes) {
                n.pos = std::array::from_fn(|k| n.pos[k] + by[k]);
            }
            c.anchor = to;
            c.normal = [p.norm_x[site], p.norm_y[site], p.norm_z[site]];
            c.patch = site;
        }
        self.refresh(baked);
    }

    /// The rocks were moved: each colony goes with the one it stands on. Those whose rock was taken out,
    /// or whose foot is buried now, are gone.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        let exported = &mut self.exported;
        self.colonies.retain_mut(|c| {
            let was = c.patch;
            let Some(i) = moves.spot(was) else {
                exported.add(c.tissue);
                return false;
            };
            c.patch = i;
            for b in &mut c.branches {
                b.dir = moves.direction(was, b.dir);
                for n in &mut b.nodes {
                    n.pos = moves.point(was, n.pos);
                }
            }
            c.anchor = moves.point(was, c.anchor);
            c.normal = moves.direction(was, c.normal);
            true
        });
        self.refresh(moves.new);
    }

    /// Take the colony with this seed out.
    pub(crate) fn take_out(&mut self, seed: u32, baked: &BakedAquascape) {
        let exported = &mut self.exported;
        self.colonies.retain(|c| {
            if c.seed == seed {
                exported.add(c.tissue);
            }
            c.seed != seed
        });
        self.refresh(baked);
    }

    pub fn count(&self, species: StonySpecies) -> usize {
        self.colonies
            .iter()
            .filter(|c| c.species == species)
            .count()
    }

    /// What a save keeps of each colony besides the colony itself.
    pub(crate) fn kinds(&self) -> Vec<(StonySpecies, Sheet)> {
        let kind = |c: &Colony| (c.species, c.sheet.clone());
        self.colonies.iter().map(kind).collect()
    }

    pub(crate) fn set_kinds(&mut self, kinds: Vec<(StonySpecies, Sheet)>) {
        for (c, (species, sheet)) in self.colonies.iter_mut().zip(kinds) {
            c.species = species;
            c.sheet = sheet;
        }
    }

    /// How much of each branching colony is covered with flesh, node by node.
    pub(crate) fn flesh(&self) -> Vec<Vec<f32>> {
        let of = |c: &Colony| match c.traits().form {
            Form::Branching => c.nodes().map(|n| n.flesh).collect(),
            _ => Vec::new(),
        };
        self.colonies.iter().map(of).collect()
    }

    pub(crate) fn set_flesh(&mut self, flesh: Vec<Vec<f32>>) {
        for (c, flesh) in self.colonies.iter_mut().zip(flesh) {
            let nodes = c.branches.iter_mut().flat_map(|b| &mut b.nodes);
            for (n, f) in nodes.zip(flesh) {
                n.flesh = f;
            }
        }
    }

    /// Midday light on each node of a colony (`umol/m^2/s`).
    fn peaks(
        c: &Colony,
        light: &LightFieldCache,
        canopy: &[f32],
        cell: impl Fn([f32; 3]) -> usize,
    ) -> Vec<Vec<f32>> {
        let on = |n: &Node| {
            let i = cell(n.pos);
            light.bulk_peak_par[i] * canopy.get(i).unwrap_or(&1.0) * n.open
        };
        let of = |b: &Branch| b.nodes.iter().map(on).collect();
        c.branches.iter().map(of).collect()
    }

    /// Colonies that are put in full-grown have long lost the flesh that their own branches shade.
    /// [`Self::refresh`] must have run.
    pub(crate) fn lay_bare(
        &mut self,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        chem: &BulkChemState,
        photoperiod: &PhotoperiodConfig,
    ) {
        let day = day_of(photoperiod);
        for c in &mut self.colonies {
            if c.traits().form != Form::Branching {
                continue;
            }
            let home = baked.patches.bulk_cell_idx[c.patch] as usize;
            let cell = |p| fluid_cell(flow, chem, p).unwrap_or(home);
            let peak = Self::peaks(c, light, &[], cell);
            let mut lost = die_back(c, &peak, &day, f32::INFINITY);
            if c.bare_share() > LAST_BIT {
                lost.add(c.tissue);
                c.die();
            }
            self.imported.add(lost.scaled(-1.0));
        }
    }

    /// Carbon, nitrogen and phosphorus in all living tissue (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for c in &self.colonies {
            t.add(c.tissue);
        }
        t
    }

    /// State of one species; what is eaten is that of all.
    pub fn telemetry(&self, species: StonySpecies) -> CoralTelemetry {
        let all = || self.colonies.iter().filter(move |c| c.species == species);
        let living = || all().filter(|c| c.alive);
        let area: f32 = living().map(Colony::area_m2).sum();
        let low = |f: fn(&Colony) -> f32| living().map(f).reduce(f32::min).unwrap_or(0.0);
        let most = |k: usize| all().map(|c| c.size_m()[k]).fold(0.0, f32::max) * 100.0;
        CoralTelemetry {
            alive: living().count(),
            height_cm: most(0),
            width_cm: most(1),
            branches: all()
                .map(|c| match c.traits().form {
                    // Its rays are no branches
                    Form::Massive => 1,
                    _ => c.branches.len(),
                })
                .sum(),
            area_cm2: area * 1e4,
            skeleton_g: all().map(Colony::skeleton_g).sum(),
            calcification: living().map(|c| c.calcification * c.area_m2()).sum::<f32>()
                / area.max(1e-9)
                * CACO3_G
                * 1e3
                * SECONDS_PER_DAY
                * 1e-4,
            condition: low(Colony::condition),
            symbionts: low(|c| c.symbionts),
            bare: living()
                .map(|c| c.bare_share() * c.skeleton_g())
                .sum::<f32>()
                / living().map(Colony::skeleton_g).sum::<f32>().max(1e-9),
            eaten_g: self.eaten_g as f32,
        }
    }

    /// The light field below the colonies, or `None` when there are none.
    pub fn shaded_light(&self, light: &LightFieldCache) -> Option<LightFieldCache> {
        if self.patch_light.len() != light.n_patches {
            return None;
        }
        Some(light.dimmed(|i| self.patch_light[i]))
    }

    /// The spread tentacles of the corals with large polyps on tubes: middle and radius of each crown.
    pub fn tentacles(&self) -> Vec<([f32; 3], f32)> {
        let tubes = self.colonies.iter();
        tubes
            .filter(|c| c.traits().form == Form::Tubes && c.alive)
            .flat_map(|c| coral_tubes::crowns(c).map(|(at, r, _)| (at, r)))
            .collect()
    }

    /// Spheres that fill the colonies, for animals to walk around.
    pub fn obstacles(&self) -> Vec<([f32; 3], f32)> {
        self.colonies
            .iter()
            .flat_map(|c| {
                // The points of a plate lie further apart
                let least = match c.traits().form {
                    Form::Branching | Form::Tubes | Form::Massive => 0.0,
                    Form::Plating => PLATE_BALL_M,
                };
                let skeleton = c.nodes().map(move |n| (n.pos, n.radius.max(least)));
                // Nothing settles or walks among stinging tentacles
                let crowns = (c.traits().form == Form::Tubes && c.alive)
                    .then(|| coral_tubes::crowns(c).map(|(at, r, _)| (at, CROWN_BALL * r)));
                let lawn =
                    (c.traits().form == Form::Massive && c.alive).then(|| coral_dome::lawn(c));
                skeleton
                    .chain(crowns.into_iter().flatten())
                    .chain(lawn.into_iter().flatten())
            })
            .collect()
    }

    /// Feed, photosynthesize, breathe, calcify and grow. Nutrients are only asked for here;
    /// [`Self::settle`] must follow once the water has been transported.
    pub fn step(&mut self, tank: &mut ReefSite, dt_s: f32, flux: &mut [f32]) {
        self.pending.clear();
        if self.colonies.is_empty() {
            return;
        }
        let nb = tank.chem.bulk_dims.len();
        let days = dt_s / SECONDS_PER_DAY;
        let water_m3 =
            tank.flow.bulk_fluid_frac.iter().sum::<f32>() * tank.chem.bulk_dims.dx.powi(3);
        let mut colonies = std::mem::take(&mut self.colonies);

        // What the water is owed for the last step's nutrients
        let cell0 = tank.baked.patches.bulk_cell_idx[colonies[0].patch] as usize;
        flux[SP_TA * nb + cell0] += std::mem::take(&mut self.due_ta) as f32;
        flux[SP_O2 * nb + cell0] += std::mem::take(&mut self.due_o2) as f32;

        for k in 0..colonies.len() {
            if !colonies[k].alive {
                continue;
            }
            let c = &mut colonies[k];
            let t = c.traits();
            let tissue = t.tissue;
            let areas = c.node_areas();
            let area = c.area_m2();
            let home = tank.baked.patches.bulk_cell_idx[c.patch] as usize;
            let mut gain = Cnp::default();

            // Drifting particles
            let part = 1.0 - (-CLEARANCE * area * dt_s / water_m3).exp();
            let caught = tank.ecology.take_drifting(part);
            self.eaten_g += caught as f64;
            let mol = tank.ecology.detritus_params;
            let food = Cnp::per_gram(&mol).scaled(caught as f64 * ABSORBED);
            gain.add(food);
            tank.ecology.detritus_g_m2[c.patch] +=
                caught * (1.0 - ABSORBED as f32) / tank.baked.patches.area_m2[c.patch].max(1e-6);

            // Tissue that covers the skeleton well enough lets it grow
            let cover = (c.tissue.c / (tissue.c * area as f64)) as f32;
            let healthy = ((c.condition() - THIN) / (GROWS - THIN)).clamp(0.0, 1.0);
            let pigment = pigment(c.symbionts);
            let full = |have: f64, per_m2: f64| tissue_of::room(have, per_m2, area as f64);
            let room = [full(c.tissue.n, tissue.n), full(c.tissue.p, tissue.p)];

            // Water chemistry around the colony, once per cell it reaches into
            struct Cell {
                bulk: usize,
                carb: f32,
                want: [f32; 3],
            }
            let mut cells: Vec<Cell> = Vec::new();
            let mut laid = 0.0_f32;
            let mut warm = 0.0;
            for (bi, b) in c.branches.iter().enumerate() {
                for (ni, (n, &a)) in b.nodes.iter().zip(&areas[bi]).enumerate() {
                    let mut a = a;
                    if bi == 0 && ni == 0 {
                        a += c.living_base_m2();
                    }
                    if a == 0.0 {
                        continue;
                    }
                    let (skin, out) = c.skin(b, n);
                    let i = fluid_cell(tank.flow, tank.chem, skin).unwrap_or(home);
                    let conc = |sp: usize| tank.chem.conc[sp * nb + i].max(0.0);
                    let temp = tank.temp_c[i];
                    warm += temp * a / area;
                    let at = match cells.iter().position(|q| q.bulk == i) {
                        Some(q) => q,
                        None => {
                            let w = solve_carbonate_system(
                                conc(SP_DIC),
                                conc(SP_TA),
                                conc(SP_CA),
                                temp,
                                tank.salinity_ppt,
                            );
                            cells.push(Cell {
                                bulk: i,
                                carb: carbonate_response(w.omega_arag, w.hco3_mol_m3),
                                want: [0.0; 3],
                            });
                            cells.len() - 1
                        }
                    };
                    let canopy = tank.macroalga.canopy_light.get(i).unwrap_or(&1.0);
                    let peak = tank.light.bulk_peak_par[i] * canopy * n.open;
                    let (ik, pmax) = acclimate(t, peak);
                    let lit = (peak * tank.light_mult / ik).tanh();
                    let f_t = best_at(temp, BEST_C, WARMTH_WIDTH_C);
                    let speed = speed_at(tank.flow, skin, out);
                    let exchange = t.current.exchange(speed);

                    let gross =
                        pmax * lit * pigment * f_t * exchange * t.current.lit(speed) * a * dt_s;
                    let resp = t.resp
                        * upkeep(t, ik, cover)
                        * exchange
                        * q10_from(RESP_Q10, temp, RESP_AT_C)
                        * a
                        * dt_s;
                    let net = gross - resp;
                    gain.c += net as f64;

                    let g = (t.calc_dark
                        + (t.calc_light - t.calc_dark) * lit / (1.0 / IK_RATIO).tanh() * pigment)
                        * cells[at].carb
                        * healthy
                        * f_t
                        * t.current.growth(speed)
                        * a
                        * dt_s;
                    laid += g;

                    let mut add = |sp: usize, v: f32| flux[sp * nb + i] += v;
                    add(SP_O2, net);
                    add(SP_DIC, -net - g);
                    add(SP_CA, -g);
                    add(SP_TA, -2.0 * g);
                    for (s, sp) in [SP_TAN, SP_NO3, SP_PO4].into_iter().enumerate() {
                        let (v, ks) = UPTAKE[s];
                        let r = room[(s == 2) as usize];
                        cells[at].want[s] +=
                            v * conc(sp) / (conc(sp) + ks) * r * f_t * exchange * a * dt_s;
                    }
                }
            }
            for q in cells {
                for (s, sp) in [SP_TAN, SP_NO3, SP_PO4].into_iter().enumerate() {
                    flux[sp * nb + q.bulk] -= q.want[s];
                }
                self.pending.push(Request {
                    colony: k,
                    bulk: q.bulk,
                    want: q.want,
                });
            }
            c.calcified_mol += laid as f64;
            self.calcified_mol += laid as f64;
            let blend = 1.0 - (-days).exp();
            c.calcification += (laid / area / dt_s - c.calcification) * blend;

            // Ammonia wastes the tissue
            let nh3 = tank.chem.nh3_mg_l(home, tank.temp_c[home]);
            let lost = c.tissue.scaled(nh3_wasting(nh3, t.nh3_lc50, STARVED, days));
            gain.add(lost.scaled(-1.0));
            Surroundings {
                flux,
                n_bulk: nb,
                cell: home,
            }
            .take_up(lost, 0.0);

            // Surplus carbon leaves as mucus, surplus nutrients as ammonium and phosphate
            c.tissue.add(gain);
            let out = surplus(&c.tissue, &tissue, area as f64, days);
            c.tissue.add(out.scaled(-1.0));
            gain.add(out.scaled(-1.0));
            self.gained.add(gain);
            // A healthy coral gives off solid mucus with nitrogen in it, one of thin tissue saves it
            let n = (MUCUS_N * (area * dt_s) as f64 * healthy as f64).min(MOST_MUCUS * c.tissue.n);
            let [mucus_c, mucus_p] = tank.ecology.shed_solid_mucus(n);
            // Its carbon comes out of the surplus, if there is enough
            let surplus = out.c.min(mucus_c);
            let shed = Cnp {
                c: surplus - mucus_c,
                n: -n,
                p: -mucus_p,
            };
            c.tissue.add(shed);
            self.gained.add(shed);
            let dissolved_c = tank.ecology.shed_mucus(out.c - surplus);
            let mut add = |sp: usize, v: f64| flux[sp * nb + home] += v as f32;
            add(SP_DOC, dissolved_c);
            add(SP_TAN, out.n);
            add(SP_PO4, out.p);
            add(SP_TA, out.n - out.p);

            // Symbionts: lost to heat and cold, kept up by nitrogen
            let stress = BLEACH_PER_C * ((warm - t.hot_c).max(0.0) + (t.cold_c - warm).max(0.0));
            let fed = c.tissue.n / (tissue.n * area as f64);
            c.symbionts = tissue_of::symbionts(c.symbionts, fed, RECOVERY_DAYS, stress, days);

            // Dead tissue rots, the skeleton stays
            if (c.tissue.c as f32) < STARVED * tissue.c as f32 * area {
                self.fallen.push((c.patch, c.tissue));
                self.gained.add(c.tissue.scaled(-1.0));
                c.die();
                self.died += 1;
                self.pending.retain(|r| r.colony != k);
                continue;
            }
            let laid = laid * CACO3_G / t.skeleton_g_m3;
            match t.form {
                Form::Branching => grow(&mut colonies, k, laid, dt_s, MAX_NODES, tank.baked),
                Form::Plating => coral_sheet::grow(&mut colonies, k, laid, dt_s, tank.baked),
                Form::Tubes => {
                    let crowd = Crowd {
                        most_nodes: MAX_NODES,
                        near: 1.0,
                    };
                    coral_tubes::grow(&mut colonies, k, laid, dt_s, crowd, tank.baked)
                }
                Form::Massive => coral_dome::grow(&mut colonies, k, laid, dt_s, tank.baked),
            }
        }
        self.colonies = colonies;
        self.since_refresh_s += dt_s;
        if self.since_refresh_s >= REFRESH_S - 1.0 {
            let days = self.since_refresh_s / SECONDS_PER_DAY;
            self.refresh(tank.baked);
            let day = day_of(tank.photoperiod);
            for c in &mut self.colonies {
                if !c.alive || c.traits().form != Form::Branching {
                    continue;
                }
                let home = tank.baked.patches.bulk_cell_idx[c.patch] as usize;
                let cell = |p| fluid_cell(tank.flow, tank.chem, p).unwrap_or(home);
                let peak = Self::peaks(c, tank.light, &tank.macroalga.canopy_light, cell);
                let mut lost = die_back(c, &peak, &day, days);
                if c.bare_share() > LAST_BIT {
                    lost.add(c.tissue);
                    c.die();
                    self.died += 1;
                }
                if lost.c > 0.0 {
                    self.fallen.push((c.patch, lost));
                    self.gained.add(lost.scaled(-1.0));
                }
            }
        }
    }

    /// Ammonium, nitrate and phosphate (`mol`) that they still ask of cell `bulk`.
    pub(crate) fn asked_of(&self, bulk: usize) -> [f32; 3] {
        (self.pending.iter().filter(|r| r.bulk == bulk))
            .fold([0.0; 3], |a, r| std::array::from_fn(|s| a[s] + r.want[s]))
    }

    /// Book the nutrients the water really gave. `shortfall` holds the part of each cell's net
    /// loss that it could not supply (`sp * n_bulk + cell`, mol); corals and whatever
    /// else asked (`others`, ammonium, nitrate and phosphate per cell) share it by what they asked
    /// for, and what the corals bear is taken off it. Returns that per species.
    pub fn settle(
        &mut self,
        shortfall: &mut [f32],
        others: impl Fn(usize) -> [f32; 3],
        n_bulk: usize,
    ) -> [(usize, f64); 3] {
        let pending = std::mem::take(&mut self.pending);
        // All that was asked of each cell, before any of it is settled
        let asked: Vec<[f32; 3]> = pending
            .iter()
            .map(|r| {
                let others = others(r.bulk);
                std::array::from_fn(|s| {
                    let corals: f32 = pending
                        .iter()
                        .filter(|o| o.bulk == r.bulk)
                        .map(|o| o.want[s])
                        .sum();
                    others[s] + corals
                })
            })
            .collect();
        let mut shortfall = Shortfall::new([SP_TAN, SP_NO3, SP_PO4], n_bulk, shortfall);
        for (r, asked) in pending.iter().zip(asked) {
            let got = shortfall.bear(r.bulk, r.want, asked);
            let c = Cnp {
                c: 0.0,
                n: got[0] + got[1],
                p: got[2],
            };
            self.colonies[r.colony].tissue.add(c);
            self.gained.add(c);
            let (ta, o2) = uptake_dues(got[0], got[1], got[2]);
            self.due_ta += ta;
            self.due_o2 += o2;
        }
        shortfall.missed()
    }

    /// Work out the shade the colonies cast, on themselves and below, and what they stand on.
    pub(crate) fn refresh(&mut self, baked: &BakedAquascape) {
        self.since_refresh_s = 0.0;
        self.revision = self.revision.wrapping_add(1);
        let p = &baked.patches;
        if self.colonies.is_empty() {
            self.patch_light.clear();
            self.blocked.clear();
            return;
        }
        let mut bodies: Vec<Body> = Vec::new();
        for c in &self.colonies {
            if c.traits().form == Form::Plating {
                bodies.extend(coral_sheet::pieces(c).map(|(at, face, normal)| Body {
                    at,
                    r: (face / PI).sqrt(),
                    face,
                    normal: Some(normal),
                    closed: false,
                }));
                continue;
            }
            if c.traits().form == Form::Massive {
                bodies.extend(coral_dome::pieces(c).map(|(at, face, normal)| Body {
                    at,
                    r: (face / PI).sqrt(),
                    face: if c.alive { face } else { 0.0 },
                    normal: Some(normal),
                    closed: true,
                }));
                continue;
            }
            if c.traits().form == Form::Tubes && c.alive {
                let opaque = c.traits().calice.map_or(1.0, |t| t.opaque);
                bodies.extend(coral_tubes::crowns(c).map(|(at, r, _)| Body {
                    at,
                    r,
                    face: opaque * PI * r * r,
                    normal: None,
                    closed: false,
                }));
            }
            let fringe = match c.traits().form {
                Form::Branching if c.alive => c.traits().polyp_m,
                _ => 0.0,
            };
            for w in c.branches.iter().flat_map(|b| b.nodes.windows(2)) {
                let flesh = 0.5 * (w[0].flesh + w[1].flesh);
                let r = 0.5 * (w[0].radius + w[1].radius) + flesh * fringe;
                bodies.push(Body {
                    at: std::array::from_fn(|k| 0.5 * (w[0].pos[k] + w[1].pos[k])),
                    r,
                    face: 2.0 * r * dist(w[0].pos, w[1].pos),
                    normal: None,
                    closed: false,
                });
            }
        }
        let shade = Shade::new(bodies);
        self.colonies.par_iter_mut().for_each(|c| {
            let dome = (c.traits().form == Form::Massive).then(|| 0.5 * coral_dome::polyp_m(c));
            // The flesh of a polyp on a tube spreads its tentacles above the skeleton
            let crown = (c.alive).then_some(c.traits().calice.as_ref()).flatten();
            c.branches.par_iter_mut().for_each(|b| {
                // Out among the open polyps of a dome, where each side sees its share of the sky
                let lit = dome.map(|out| {
                    let r = coral_dome::ray_m(b) + OUTSIDE_POLYPS * out;
                    let at = add_scaled(b.nodes[0].pos, b.dir, r);
                    shade.open_at(at, 0.0) * (0.5 + 0.5 * b.dir[1]).max(DOME_LEAST_SKY)
                });
                for n in &mut b.nodes {
                    n.open = lit.unwrap_or_else(|| match crown {
                        Some(k) => {
                            let up = k.crown_m * n.radius / k.widest_r;
                            shade.open_at(add_scaled(n.pos, b.dir, up), n.radius)
                        }
                        None => shade.open_at(n.pos, OUTSIDE * n.radius),
                    });
                }
            });
        });
        let reach: Vec<([f32; 3], f32)> = self
            .colonies
            .iter()
            .map(|c| {
                let s = c.size_m();
                (c.anchor, s[0].max(s[1]) + REACH_MARGIN_M)
            })
            .collect();
        let nodes: Vec<_> = (self.colonies.iter().flat_map(Colony::nodes))
            .map(|n| (n.pos, n.radius))
            .collect();
        let near = Nearby::new(nodes.iter().copied());
        (self.patch_light, self.blocked) = (0..p.len())
            .into_par_iter()
            .map(|i| {
                let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                if !reach.iter().any(|(a, r)| dist(*a, q) < REACH_FACTOR * r) {
                    return (1.0, false);
                }
                let above: [f32; 3] = [
                    q[0] + OVER_GROUND_M * p.norm_x[i],
                    q[1] + OVER_GROUND_M * p.norm_y[i],
                    q[2] + OVER_GROUND_M * p.norm_z[i],
                ];
                // Nothing grows under a foot
                if self.colonies.iter().any(|c| dist(q, c.anchor) < c.base_m) {
                    return (0.0, true);
                }
                let hit = (near.around(above, CLOSED_M).into_iter())
                    .any(|k| dist(nodes[k].0, above) < nodes[k].1 + CLOSED_M);
                (shade.open_at(q, 0.0), hit)
            })
            .unzip();
    }

    /// Where a coral would do well: on top of lit rock in the current it likes, room around and above
    /// it, away from the glass, the pumps, other corals and the Sargassum.
    fn choose_site(
        &self,
        species: StonySpecies,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        macroalga: &MacroalgaState,
    ) -> Option<usize> {
        let p = &baked.patches;
        let tank = &baked.field.tank;
        let mut best: Option<(f32, usize)> = None;
        for i in 0..p.len() {
            if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock
                || p.norm_y[i] < site::LEVEL
            {
                continue;
            }
            let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            let wall = q[0]
                .min(tank.length_x - q[0])
                .min(q[2])
                .min(tank.depth_z - q[2]);
            let headroom = tank.water_surface_y - q[1];
            let aside = |o: [f32; 3]| ((o[0] - q[0]).powi(2) + (o[2] - q[2]).powi(2)).sqrt();
            if wall < site::GLASS_M
                || headroom < site::SURFACE_M
                || q[1] < baked.field.sand_height(q[0], q[2]) + site::SAND_M
                || pumps.iter().any(|c| aside(c.position) < site::PUMP_M)
                || macroalga.plants.iter().any(|m| aside(m.anchor) < SPACING_M)
                || macroalga.seaweeds.is_near(q, SPACING_M)
                || self.colonies.iter().any(|c| dist(c.anchor, q) < SPACING_M)
            {
                continue;
            }
            // Room for the fragment and the first years of growth
            let clear = (0..8).all(|k| {
                let a = k as f32 * TAU / 8.0;
                baked.field.eval_rock_sdf([
                    q[0] + site::AROUND_M * a.cos(),
                    q[1] + site::AROUND_UP_M,
                    q[2] + site::AROUND_M * a.sin(),
                ]) > site::AROUND_FREE_M
            }) && baked
                .field
                .eval_rock_sdf([q[0], q[1] + site::ABOVE_M, q[2]])
                > site::ABOVE_FREE_M;
            if !clear {
                continue;
            }
            let above = [q[0], q[1] + site::LIGHT_UP_M, q[2]];
            let (x, y, z) = light.bulk_dims.world_to_clamped_cell(above);
            let i_bulk = light.bulk_dims.idx(x, y, z);
            let par =
                light.bulk_peak_par[i_bulk] * macroalga.canopy_light.get(i_bulk).unwrap_or(&1.0);
            let speed = speed_at(
                flow,
                [q[0], q[1] + site::CURRENT_UP_M, q[2]],
                [0.0, 1.0, 0.0],
            );
            let score = (par / site::PLENTY_PAR).tanh()
                + site::CURRENT * species.traits().current.growth(speed)
                + site::UPRIGHT * p.norm_y[i]
                + site::FRONT * q[2] / tank.depth_z;
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// A healthy fragment that has gripped the rock at patch `site`, grown by the same rules.
    fn fragment(
        &self,
        species: StonySpecies,
        site: usize,
        k: usize,
        size: Size,
        baked: &BakedAquascape,
        seed: u64,
    ) -> Colony {
        let p = &baked.patches;
        let t = species.traits();
        let seed = fragment_seed(species, k, seed);
        let anchor = [p.pos_x[site], p.pos_y[site], p.pos_z[site]];
        let normal = [p.norm_x[site], p.norm_y[site], p.norm_z[site]];
        let node = |up: f32| Node {
            pos: std::array::from_fn(|a| anchor[a] + up * normal[a]),
            radius: STUB_R * t.tip_r.max(0.5 * t.full_r.unwrap_or(0.0)),
            open: 1.0,
            flesh: 1.0,
        };
        let young = Colony {
            species,
            sheet: Sheet::default(),
            seed,
            form: (k % 4) as u8,
            anchor,
            normal,
            patch: site,
            branches: vec![Branch {
                nodes: vec![node(-STUB_DEPTH_M), node(size.stem_m.max(t.step_m))],
                dir: normalize([normal[0], normal[1] + 1.0, normal[2]]),
                growing: true,
                fork_at: STUB_FORKS_M,
                order: 1,
            }],
            base_m: STUB_BASE_M,
            tissue: Cnp::default(),
            calcified_mol: 0.0,
            imported_mol: 0.0,
            symbionts: 1.0,
            alive: true,
            calcification: 0.0,
            rng: hash_u32(seed ^ 0x6d2b_79f5),
        };
        let mut all: Vec<Colony> = self.colonies.clone();
        all.push(young);
        grow_up(&mut all, size, baked);
        let mut c = all.pop().expect("just added");
        if size.stout != 1.0 {
            for n in c.branches.iter_mut().flat_map(|b| &mut b.nodes) {
                n.pos =
                    std::array::from_fn(|a| c.anchor[a] + size.stout * (n.pos[a] - c.anchor[a]));
                n.radius *= size.stout;
            }
        }
        c.tissue = t.tissue.scaled(c.area_m2() as f64);
        let volume = c.volume_m3();
        c.imported_mol = (volume * t.skeleton_g_m3 / CACO3_G) as f64;
        c
    }
}

/// Rounds in which an old colony of *Acropora* fills up with branchlets.
const FILL_ROUNDS: usize = 4;

/// Let the last of the colonies, a bare stub, grow to `size` by the same rules as in the tank.
fn grow_up(all: &mut [Colony], size: Size, baked: &BakedAquascape) {
    let last = all.len() - 1;
    let t = all[last].traits();
    let young = size.width_m.is_infinite();
    // Young pieces of some corals are lower than others, and long polyps on a dome add to its height
    let low = match (t.form, t.calice) {
        (Form::Massive, _) if t.polyp_m > LONG_POLYP_M => LOW_DOME,
        (_, Some(calice)) if young => calice.young_height,
        _ => 1.0,
    };
    let done = |c: &Colony| {
        let [mut high, wide] = c.size_m();
        if young && t.habit.is_some() {
            // A table hardly rises: it counts by its width
            high = high.max(TABLE_HEIGHT * wide);
        }
        size.stout * high >= low * size.height_m || size.stout * wide >= size.width_m
    };
    match t.form {
        Form::Plating => {
            let wide = size.width_m.min(PLATE_WIDTH * size.height_m);
            coral_sheet::plant(all, last, wide, baked)
        }
        Form::Tubes => {
            let crowd = Crowd {
                most_nodes: size.most_nodes,
                near: if coral_tubes::kin(all[last].species) {
                    size.near
                } else {
                    size.near.max(LOOSE)
                },
            };
            coral_tubes::plant(all, last, done, crowd, baked)
        }
        Form::Massive => coral_dome::plant(all, last, done, baked),
        Form::Branching => {
            if let Some(habit) = &t.habit {
                coral_axial::plant(all, last, habit);
            }
            type Done<'a> = &'a dyn Fn(&Colony) -> bool;
            let lengthen = |all: &mut [Colony], done: Done, within: Option<[f32; 2]>| {
                for _ in 0..MOST_ROUNDS {
                    let b = &all[last].branches;
                    if done(&all[last]) || !b.iter().any(|b| b.growing) {
                        break;
                    }
                    // `ROUND_M` at a time on every tip, thickening the rest in proportion
                    let tips = b.iter().filter(|b| b.growing).count() as f32;
                    let volume = tips * ROUND_M * PI * t.tip_r * t.tip_r / t.tip_share;
                    let (dt, most) = (ROUND_M / t.tip_max, size.most_nodes);
                    grow(all, last, volume, dt, most, baked);
                    if let Some(shape) = within {
                        coral_axial::stay_within(&mut all[last], shape);
                    }
                }
            };
            lengthen(all, &done, None);
            if let (Some(habit), false) = (&t.habit, young) {
                let shape = all[last].size_m();
                for _ in 0..FILL_ROUNDS {
                    let beyond = beyond(&all[last].branches);
                    if coral_axial::fill_in(all, last, habit, &beyond, baked) == 0 {
                        break;
                    }
                    lengthen(all, &|_| false, Some(shape));
                }
            }
        }
    }
}

/// Midday light on the colonies of a gallery (`umol/m^2/s`).
const SAMPLE_PAR: f32 = 300.0;
/// The rock they stand on: height of its middle and half its size (m), and how near its middle they stand.
const SAMPLE_ROCK_Y_M: f32 = 0.13;
const SAMPLE_ROCK_M: [f32; 3] = [0.10, 0.04, 0.10];
const SAMPLE_ASIDE_M: f32 = 0.03;

/// A colony of `size_m` on a low rock, for a gallery.
pub fn sample(species: StonySpecies, size_m: f32, seed: u64) -> Colony {
    let tank = TankConfig::default();
    let d = tank.dimensions;
    let mut rocks = tank.aquascape.clone();
    rocks.pieces = vec![RockPiece {
        id: 0,
        seed: 1,
        archetype: RockArchetype::Shelf,
        position: [0.5 * d.length_x, SAMPLE_ROCK_Y_M, 0.5 * d.depth_z],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: SAMPLE_ROCK_M,
        cavity_strength: 0.0,
        strata_bias: 0.0,
        cluster_id: 0,
    }];
    let field = AquascapeField::from_config(d, tank.bed.clone(), &rocks);
    let baked = bake_aquascape(field);
    let p = &baked.patches;
    let aside = |i: usize| (p.pos_x[i] - 0.5 * d.length_x).hypot(p.pos_z[i] - 0.5 * d.depth_z);
    let site = (0..p.len())
        .filter(|&i| {
            PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock
                && aside(i) < SAMPLE_ASIDE_M
        })
        .max_by(|&a, &b| p.pos_y[a].total_cmp(&p.pos_y[b]))
        .expect("the top of the rock");
    let size = Size {
        height_m: size_m,
        ..Size::fragment(size_m)
    };
    let c = CoralState::default().fragment(species, site, 0, size, &baked, seed);
    let mut all = CoralState::default();
    all.colonies.push(c);
    all.refresh(&baked);
    let mut c = all.colonies.pop().expect("just added");
    if c.traits().form == Form::Branching {
        // Its own shade under a bright lamp has laid its inner parts bare
        let peak = |b: &Branch| b.nodes.iter().map(|n| SAMPLE_PAR * n.open).collect();
        let peak: Vec<Vec<f32>> = c.branches.iter().map(peak).collect();
        let day = day_of(&PhotoperiodConfig::default());
        die_back(&mut c, &peak, &day, f32::INFINITY);
    }
    c
}

/// Widen the crust on the rock out of `volume` (m^3); returns what is left of it.
pub(crate) fn widen_base(c: &mut Colony, volume: f32, dt_s: f32) -> f32 {
    let t = c.traits();
    let living = c.branches[0].nodes[0].flesh;
    let wider = (living * t.base_spread * dt_s).min((t.base_max_m - c.base_m).max(0.0));
    let crust = PI * ((c.base_m + wider).powi(2) - c.base_m.powi(2)) * BASE_THICK_M;
    if crust >= volume {
        return volume;
    }
    c.base_m += wider;
    volume - crust
}

/// How much thicker a needle is for each metre back from its point.
const TAPER: f32 = 0.13;

/// The skeleton of *Acropora* is light at the tips and fills up behind them, until it is this dense on
/// the whole (`g/m^3`, assumed; solid aragonite has 2.93e6).
const MOST_FILLED: f32 = 2.0e6;
/// How fast a branch that has its full girth still thickens, relative to a thin one.
const STILL_THICKENS: f32 = 0.04;

/// How far it is from the end of each branch to the last point that grows out of it (m).
fn beyond(branches: &[Branch]) -> Vec<f32> {
    let key = |p: [f32; 3]| p.map(f32::to_bits);
    let mut way = vec![0.0_f32; branches.len()];
    // By where they start: the furthest point of the branches that fork off there
    let mut from: HashMap<[u32; 3], f32> = HashMap::new();
    // Branches come after those they grow out of
    for (i, b) in branches.iter().enumerate().rev() {
        way[i] = from.get(&key(b.tip().pos)).copied().unwrap_or(0.0);
        let far = from.entry(key(b.nodes[0].pos)).or_default();
        *far = far.max(way[i] + b.length_m());
    }
    way
}

/// Turn the aragonite that a branching colony `k` laid down (`volume`, m^3) into length and girth.
/// Tissue shares its means across the colony.
fn grow(
    colonies: &mut [Colony],
    k: usize,
    volume: f32,
    dt_s: f32,
    most_nodes: usize,
    baked: &BakedAquascape,
) {
    let c = &mut colonies[k];
    if volume <= 0.0 {
        return;
    }
    let t = c.traits();
    let filled = c.skeleton_g() / c.volume_m3().max(1e-12);
    let mut thicken = widen_base(c, (1.0 - t.tip_share) * volume, dt_s);

    // Tips in the light lengthen fastest
    let share: Vec<f32> = c
        .branches
        .iter()
        .map(|b| match &t.habit {
            _ if !b.growing => 0.0,
            Some(habit) => b.tip().open * coral_axial::pace(habit, b),
            None => b.tip().open,
        })
        .collect();
    let sum: f32 = share.iter().sum();
    let mut moved: Vec<usize> = Vec::new();
    let mut used = 0.0;
    for (i, b) in c.branches.iter_mut().enumerate() {
        if share[i] <= 0.0 {
            continue;
        }
        let r = b.tip().radius;
        let face = PI * r * r;
        let fastest = t.tip_max * t.habit.map_or(1.0, |h| coral_axial::pace(&h, b));
        let longer = (t.tip_share * volume * share[i] / sum / face).min(fastest * dt_s);
        used += longer * face;
        let dir = b.dir;
        let tip = b.nodes.last_mut().expect("nodes");
        for (q, d) in tip.pos.iter_mut().zip(dir) {
            *q += longer * d;
        }
        moved.push(i);
    }
    thicken += t.tip_share * volume - used;

    // Thin parts first, where a species tapers
    let need = |r: f32| {
        t.full_r
            .map_or(1.0, |full| (1.0 - r / full).max(STILL_THICKENS))
    };
    // A growing point keeps its girth, and a needle its shape: the thicker, the further from the
    // last point beyond
    let beyond = if t.full_r.is_some() {
        beyond(&c.branches)
    } else {
        Vec::new()
    };
    let grows: Vec<Vec<f32>> = c
        .branches
        .iter()
        .enumerate()
        .map(|(k, b)| {
            let mut g: Vec<f32> = b.nodes.iter().map(|q| need(q.radius)).collect();
            if let Some(&end) = beyond.get(k) {
                let mut way = end;
                for i in (0..g.len()).rev() {
                    if b.nodes[i].radius >= t.tip_r + TAPER * way {
                        g[i] = g[i].min(STILL_THICKENS);
                    }
                    if i > 0 {
                        way += dist(b.nodes[i - 1].pos, b.nodes[i].pos);
                    }
                }
            }
            if b.growing || beyond.get(k) == Some(&0.0) {
                *g.last_mut().expect("nodes") = 0.0;
            }
            // Skeleton without flesh stays as it is
            for (g, n) in g.iter_mut().zip(&b.nodes) {
                *g *= n.flesh;
            }
            g
        })
        .collect();
    let side: f32 = c
        .branches
        .iter()
        .zip(&grows)
        .flat_map(|(b, g)| b.nodes.windows(2).zip(g.windows(2)))
        .map(|(w, g)| {
            let l = dist(w[0].pos, w[1].pos);
            PI * l * (w[0].radius * g[0] + w[1].radius * g[1])
        })
        .sum();
    let mut dr = thicken / side.max(1e-8);
    if t.habit.is_some() && filled < MOST_FILLED {
        // Branches of *Acropora* keep their shape; what is left over fills the pores further back
        dr = dr.min(TAPER * t.tip_max * dt_s);
    }
    for (q, g) in c
        .branches
        .iter_mut()
        .flat_map(|b| &mut b.nodes)
        .zip(grows.iter().flatten())
    {
        q.radius += dr * g;
    }

    let passed = |c: &Colony, i: usize| {
        let end = c.branches[i].nodes.last_chunk::<2>().expect("two nodes");
        dist(end[0].pos, end[1].pos) >= t.step_m
    };
    moved.retain(|&i| passed(&colonies[k], i));
    if moved.is_empty() {
        return;
    }
    let boxes = boxes_beside(colonies, k);
    for i in moved {
        match &t.habit {
            Some(habit) => {
                coral_axial::advance_tip(colonies, k, i, habit, most_nodes, &boxes, baked)
            }
            None => advance_tip(colonies, k, i, most_nodes, &boxes, baked),
        }
    }
}

/// What a tip may run into: place and radius, with the room it leaves around another colony (m).
pub(crate) type Thing = ([f32; 3], f32);

/// How far ahead a tip looks (m).
const LOOK_M: f32 = 0.03;
/// Points up to this much further (squared) are kept, so that rounding loses none.
const LOOK_MARGIN: f32 = 1.01;
/// What stands at a wider angle than this (its cosine) is beside a tip, not in front of it; what is nearer than
/// `ITSELF_M` is the tip.
const IN_FRONT: f32 = 0.35;
const ITSELF_M: f32 = 1e-4;
/// A tip looks this far ahead for the rock (m), and keeps this from sand, surface and glass.
const AHEAD_M: f32 = 0.003;
const SAND_GAP_M: f32 = 0.006;
const SURFACE_GAP_M: f32 = 0.012;
pub(crate) const GLASS_GAP_M: f32 = 0.006;

/// A new point starts out this far from the one before it (m), and is pushed on as the tip lengthens.
pub(crate) const SPROUT_M: f32 = 1e-5;

/// How a forking tip chooses its way, relative to going straight on. By eye.
mod steer {
    /// Away from the middle of the colony, which counts as this much of its height above its foot.
    pub const OUT: f32 = 0.14;
    pub const MIDDLE: f32 = 0.25;
    /// Towards the light.
    pub const UP: f32 = 0.06;
    /// Away from other branches and rock nearer than `SHY_M`.
    pub const APART: f32 = 0.25;
    pub const OFF_ROCK: f32 = 0.5;
    pub const SHY_M: f32 = 0.015;
    pub const CHANCE: f32 = 0.16;
}
/// Its own last points do not push a tip aside.
const OWN_POINTS: usize = 5;
/// Ways to fork, and to put out a side branch, that are tried.
const FORK_WAYS: usize = 6;
const SIDE_WAYS: usize = 8;
/// A tip that has no room to fork tries again after this (m).
const FORK_LATER_M: f32 = 0.004;
/// A side branch comes out at this angle (rad) this many points behind the tip, where more than `SIDE_ROOM`
/// gaps are free; of two ways the one away from the middle is as good as this much more room (m).
const SIDE_ANGLE: f32 = 1.25;
const SIDE_BEHIND: usize = 4;
const SIDE_ROOM: f32 = 2.7;
const SIDE_OUT_M: f32 = 0.004;
/// Gaps that both halves of a fork need.
const FORK_ROOM: f32 = 2.0;

/// Points of the colonies that a tip of colony `k` at `at` may run into. Nodes
/// that `skip` (by branch) names are not in the way.
pub(crate) fn things_near(
    colonies: &[Colony],
    k: usize,
    skip: impl Fn(usize) -> bool,
    at: [f32; 3],
    boxes: &[Bounds],
) -> Vec<Thing> {
    let mut out = Vec::new();
    for (j, c) in colonies.iter().enumerate() {
        if boxes.get(j).is_some_and(|b| b.away(at) > LOOK_M) {
            continue;
        }
        let extra = if j == k { 0.0 } else { COLONY_GAP_M };
        let ahead = c.branches.iter().enumerate();
        let ahead = ahead.filter(|(b, _)| j != k || !skip(*b));
        for n in ahead.flat_map(|(_, b)| &b.nodes) {
            let d = sub(n.pos, at);
            if dot(d, d) < LOOK_MARGIN * LOOK_M * LOOK_M {
                out.push((n.pos, n.radius + extra));
            }
        }
    }
    out
}

/// Boxes around the colonies. That of `k` has no end, as it grows meanwhile.
pub(crate) fn boxes_beside(colonies: &[Colony], k: usize) -> Vec<Bounds> {
    let everywhere = || Bounds([f32::MIN; 3], [f32::MAX; 3]);
    (colonies.iter().enumerate())
        .map(|(j, c)| if j == k { everywhere() } else { Bounds::of(c) })
        .collect()
}

/// Box around the points of a colony.
pub(crate) struct Bounds([f32; 3], [f32; 3]);

impl Bounds {
    fn of(c: &Colony) -> Self {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for n in c.nodes() {
            for k in 0..3 {
                lo[k] = lo[k].min(n.pos[k]);
                hi[k] = hi[k].max(n.pos[k]);
            }
        }
        Self(lo, hi)
    }

    /// The furthest any side is from `p` (m): no point inside is nearer than this.
    fn away(&self, p: [f32; 3]) -> f32 {
        (0..3)
            .map(|k| (self.0[k] - p[k]).max(p[k] - self.1[k]))
            .fold(0.0, f32::max)
    }
}

/// Free way (m) from `at` towards `dir` for a tip of radius `r`: to the nearest branch in front of
/// it, the rock, the sand, the glass and the surface.
/// Nodes that `skip` (by branch) names are not in the way.
pub(crate) fn free_way(
    colonies: &[Colony],
    k: usize,
    skip: impl Fn(usize) -> bool,
    at: [f32; 3],
    dir: [f32; 3],
    r: f32,
    baked: &BakedAquascape,
) -> f32 {
    let near = things_near(colonies, k, skip, at, &[]);
    free_among(&near, at, dir, r, baked)
}

/// [`free_way`] among the things that are `near`.
pub(crate) fn free_among(
    near: &[Thing],
    at: [f32; 3],
    dir: [f32; 3],
    r: f32,
    baked: &BakedAquascape,
) -> f32 {
    let mut gap = f32::MAX;
    for (pos, thick) in near {
        let d = [pos[0] - at[0], pos[1] - at[1], pos[2] - at[2]];
        let l = dot(d, d).sqrt();
        if l < LOOK_M && dot(d, dir) > IN_FRONT * l && l > ITSELF_M {
            gap = gap.min(l - r - thick);
        }
    }
    let t = &baked.field.tank;
    let q: [f32; 3] = std::array::from_fn(|a| at[a] + AHEAD_M * dir[a]);
    gap.min(baked.field.eval_rock_sdf(q) - r)
        .min(q[1] - baked.field.sand_height(q[0], q[2]) - r - SAND_GAP_M)
        .min(t.water_surface_y - q[1] - r - SURFACE_GAP_M)
        .min(q[0].min(t.length_x - q[0]) - r - GLASS_GAP_M)
        .min(q[2].min(t.depth_z - q[2]) - r - GLASS_GAP_M)
}

/// The tip of branch `i` has moved on by one node: turn it, let it fork, or stop it.
fn advance_tip(
    colonies: &mut [Colony],
    k: usize,
    i: usize,
    most_nodes: usize,
    boxes: &[Bounds],
    baked: &BakedAquascape,
) {
    let full = colonies[k].node_count() >= most_nodes;
    let noise: [f32; 3] = std::array::from_fn(|_| colonies[k].random() - 0.5);
    let chance = colonies[k].random();
    let length = colonies[k].branches[i].length_m();
    let c = &colonies[k];
    let t = c.traits();
    let b = &c.branches[i];
    let tip = *b.tip();
    let r = tip.radius;

    // Away from the middle of the colony, from its other branches and from the rock, and a
    // little towards the light
    let height = c.size_m()[0];
    let middle: [f32; 3] =
        std::array::from_fn(|a| c.anchor[a] + if a == 1 { steer::MIDDLE * height } else { 0.0 });
    let out = normalize(sub(tip.pos, middle));
    let mut push = [0.0_f32; 3];
    let own = b.nodes.len().saturating_sub(OWN_POINTS);
    for (j, o) in c.branches.iter().enumerate() {
        for (m, n) in o.nodes.iter().enumerate() {
            if j == i && m >= own {
                continue;
            }
            let d = sub(tip.pos, n.pos);
            let l = dot(d, d).sqrt().max(1e-4);
            if l < steer::SHY_M {
                for a in 0..3 {
                    push[a] += d[a] / l * (1.0 - l / steer::SHY_M).powi(2);
                }
            }
        }
    }
    let pl = dot(push, push).sqrt().max(1.0);
    let rock = baked.field.eval_rock_sdf(tip.pos);
    let off = if rock < steer::SHY_M {
        steer::OFF_ROCK * (1.0 - rock.max(0.0) / steer::SHY_M)
    } else {
        0.0
    };
    let nr = baked.field.eval_rock_normal(tip.pos);
    let dir = normalize(std::array::from_fn(|a| {
        let up = if a == 1 { steer::UP } else { 0.0 };
        b.dir[a]
            + steer::OUT * out[a]
            + up
            + steer::APART * push[a] / pl
            + off * nr[a]
            + steer::CHANCE * noise[a]
    }));

    let near = things_near(colonies, k, |_| false, tip.pos, boxes);
    if full || free_among(&near, tip.pos, dir, r, baked) < t.gap_m {
        colonies[k].branches[i].growing = false;
        return;
    }
    let order = b.order;

    // Of all ways to fork, the one with most room for both halves
    let split = |axis: [f32; 3], half: f32, turn: f32| -> [[f32; 3]; 2] {
        let u = normalize(cross(axis, beside(axis)));
        let v = cross(axis, u);
        [1.0, -1.0].map(|s| {
            normalize(std::array::from_fn(|a| {
                axis[a] * half.cos() + s * half.sin() * (turn.cos() * u[a] + turn.sin() * v[a])
            }))
        })
    };
    if length >= b.fork_at {
        let start = noise[0] * PI;
        let (room, ways) = (0..FORK_WAYS)
            .map(|n| {
                let ways = split(dir, t.fork, start + n as f32 * PI / FORK_WAYS as f32);
                let room = ways
                    .map(|w| free_among(&near, tip.pos, w, r, baked))
                    .into_iter()
                    .fold(f32::MAX, f32::min);
                (room, ways)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("six ways");
        let c = &mut colonies[k];
        if room > FORK_ROOM * t.gap_m {
            c.branches[i].growing = false;
            for w in ways {
                let fork_at = lerp(t.fork_every_m, c.random());
                c.branches
                    .push(young_branch(tip, w, t.tip_r, fork_at, order + 1));
            }
            return;
        }
        c.branches[i].fork_at += FORK_LATER_M;
    }
    // Now and then a side branch comes out a little way down
    let n = colonies[k].branches[i].nodes.len();
    if chance < t.side_branches && n > SIDE_BEHIND + 1 {
        let from = colonies[k].branches[i].nodes[n - SIDE_BEHIND];
        let near = things_near(colonies, k, |_| false, from.pos, boxes);
        let way = (0..SIDE_WAYS)
            .flat_map(|n| split(dir, SIDE_ANGLE, n as f32 * PI / SIDE_WAYS as f32))
            .map(|w| {
                (
                    free_among(&near, from.pos, w, t.tip_r, baked) + SIDE_OUT_M * dot(w, out),
                    w,
                )
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("ways");
        if way.0 > SIDE_ROOM * t.gap_m {
            let c = &mut colonies[k];
            let fork_at = lerp(t.fork_every_m, c.random());
            let root = Node {
                radius: t.tip_r,
                ..from
            };
            c.branches
                .push(young_branch(root, way.1, t.tip_r, fork_at, order + 1));
        }
    }
    let b = &mut colonies[k].branches[i];
    b.dir = dir;
    b.nodes.push(Node {
        pos: std::array::from_fn(|a| tip.pos[a] + SPROUT_M * dir[a]),
        ..tip
    });
}

pub(crate) fn young_branch(
    from: Node,
    dir: [f32; 3],
    radius: f32,
    fork_at: f32,
    order: u32,
) -> Branch {
    let tip = Node {
        pos: std::array::from_fn(|a| from.pos[a] + SPROUT_M * dir[a]),
        radius,
        open: from.open,
        flesh: from.flesh,
    };
    Branch {
        nodes: vec![from, tip],
        dir,
        growing: true,
        fork_at,
        order,
    }
}

pub(crate) fn lerp(range: [f32; 2], t: f32) -> f32 {
    range[0] + (range[1] - range[0]) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(at: [f32; 3], r: f32) -> Body {
        Body {
            at,
            r,
            face: PI * r * r,
            normal: None,
            closed: false,
        }
    }

    #[test]
    fn a_dense_neighbour_hides_no_more_than_its_part_of_the_sky() {
        // Hundreds of branches in a block of 16 cm, 20 cm to the side and a little higher
        let many = (0..2000_u32).map(|i| {
            let on = |k: u32| 0.16 * reef_kernels::sdf_math::hash_f32(hash_u32(3 * i + k)) - 0.08;
            ball([0.2 + on(0), 0.1 + on(1), on(2)], 0.004)
        });
        let beside = Shade::new(many.collect()).open_at([0.0; 3], 0.002);
        assert!((0.6..0.97).contains(&beside), "{beside}");
        // One thin branch overhead takes away what it covers, whatever the way of counting
        let one = Shade::new(vec![ball([0.0, 0.1, 0.0], 0.005)]).open_at([0.0; 3], 0.002);
        // (it covers 0.0025 of a sky that is bright all over)
        assert!((one - (1.0 - 0.0025 / 0.571)).abs() < 5e-4, "{one}");
        // Light comes steeply down through the surface: what stands low to the side takes none
        let low = Shade::new(vec![ball([0.1, 0.05, 0.0], 0.01)]).open_at([0.0; 3], 0.002);
        assert_eq!(low, 1.0);
    }

    #[test]
    fn flesh_is_given_up_in_dim_light_only() {
        let day = day_of(&crate::config::LightFixtureConfig::default().photoperiod);
        let branching = StonySpecies::ALL.map(StonySpecies::traits);
        for t in branching.iter().filter(|t| t.form == Form::Branching) {
            let least = (1..400).find(|&p| support(t, p as f32, &day) >= GIVEN_UP);
            println!("{}: {least:?}", t.name);
            assert!((30..=75).contains(&least.unwrap()), "{}: {least:?}", t.name);
        }
    }

    #[test]
    fn light_alone_feeds_every_coral_where_it_is_at_home() {
        let day = crate::config::LightFixtureConfig::default().photoperiod;
        for species in StonySpecies::ALL {
            let t = species.traits();
            let (ik, pmax) = acclimate(t, t.par_ref);
            let lit = |h: i32| t.par_ref * day.mean_intensity(0.5 * h as f32, 0.5) / ik;
            let made = pmax * (0..48).map(|h| lit(h).tanh()).sum::<f32>() / 48.0;
            let burnt = t.resp * upkeep(t, ik, 1.0);
            assert!(made > 1.1 * burnt, "{species:?}: {:.2}", made / burnt);
        }
    }
}
