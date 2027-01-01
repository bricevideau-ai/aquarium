//! Corals that spread as a mat of heads or crust with polyps on top: *Xenia umbellata*, a soft
//! coral whose polyps open and close all day long ("pulsing Xenia"), *Briareum violaceum*, a
//! purple crust under a lawn of long polyps, and *Zoanthus sansibaricus*, a mat of button polyps
//! (not a soft coral but a zoantharian, which grows the same way). Mushroom corals (corallimorphs) too:
//! *Discosoma nummiforme*, *Rhodactis indosinensis* and *Ricordea florida*; and leather corals, which
//! hardly spread but grow large: *Sarcophyton glaucum*, *Lobophytum pauciflorum* and *Sinularia
//! flexibilis*.
//!
//! A head ([`Head`]) is a fleshy stalk with a crown of polyps; one that has grown large divides,
//! and the new head settles next to it, so that a fragment becomes a mat that creeps over the rock
//! and up the back glass. A "head" of a crust ([`Form::Crust`]) is a pad of it as wide as a coin,
//! and the pads close up into one skin. A "head" of *Zoanthus* is a single large polyp on its own
//! piece of that skin, which buds a small one next to it. A "head" of a mushroom is one broad disc on
//! a short column ([`Form::Disc`]), whose `polyps` are square centimetres of disc. A "head" of a leather
//! coral ([`Form::Leather`]) is a whole colony, whose `polyps` are square centimetres of ground under its
//! crown. Heads of all species share the room and the light. What sets
//! a species apart is in its [`Traits`]. Every step a head
//! - photosynthesizes (its symbiotic algae) and breathes, in the light its neighbours leave it,
//! - takes up dissolved organic carbon, ammonium, nitrate and phosphate, and a few particles,
//! - beats its tentacles, if it is of a kind that does, which renews the water around them. How
//!   fast depends on temperature, pH and how well it is; it photosynthesizes much less when it
//!   cannot beat.
//!
//! None of them builds a skeleton. *Xenia* needs neither calcium nor alkalinity, its tiny sclerites
//! are left out. The crust of *Briareum* is packed with needles of calcite ([`Lime`]): each new polyp
//! takes one calcium and two alkalinity for each mole of its share. Plankton is not caught, which
//! *Xenia* hardly does; not known for *Briareum violaceum*.
//! Carbon, nitrogen and phosphorus of the tissue are conserved exactly ([`MatCoralState::total`]).
//!
//! Sources for *Xenia*, on this species unless noted:
//! - gross photosynthesis 74 and respiration 36 mg O2/m^2/h at 100 to 135 umol photons/m^2/s
//!   (PMC9780247; literature range 22 to 140 and 11 to 60); 7.4 to 9.7 and 3.7 to 4.9 ug
//!   O2/polyp/h (peerj 12589), which makes ~1.15 cm^2 of a polyp;
//! - uptake of 4.8 mg dissolved organic carbon and 0.32 mg particulate carbon per m^2 and hour
//!   (Bednarz et al. 2012);
//! - 35 to 44 beats a minute at 26 C, 56% fewer at 32 C (PMC7316076); 17, 26 and 32% fewer at pH
//!   8.0, 7.8 and 7.6 (Tilstra et al. 2023); 21 instead of 39 when it goes hungry (PMC10472534),
//!   while the speed of the current made no difference;
//! - at rest photosynthesis is 7.1 and respiration 2.06 times lower (Kremien et al. 2013, on the
//!   related *Heteroxenia fuscescens*);
//! - C:N 9 (Tilstra et al. 2023); stalks 1 to 2 cm wide under crowns of ~5 cm (Nadir et al. 2023);
//! - healthy stands double in about a month (Capman, aquarium observations).
//!
//! Sources for *Zoanthus*:
//! - *Z. sansibaricus*: 40 to 58 tentacles, polyps 3 to 12 mm across and up to 20 mm high, well
//!   clear of a thin crust, discs of many colours (Reimer & Hickman, Galapagos Research 66, 2009);
//! - *Z. sociatus*, polyps 2 to 6 mm wide and 5 to 15 mm high, 27 to 28 C: the animal breathes
//!   14.75 ug C a day per polyp and gets 48% of that from its algae, whose photosynthesis still
//!   rises at 360 umol/m^2/s (Steen & Muscatine 1984);
//! - zoantharians with algae breathe 0.6 to 3.0% of their carbon a day, and can catch 10 to 100% of
//!   their need as food; 9 mg C per polyp in *Z. sociatus* (Mar. Freshw. Res. 42, 1991);
//! - small colonies in aquaria double in one to two months (aquarium guides, no measurement).
//!
//! Sources for the mushrooms (no rates per area have been found for any corallimorph):
//! - *Rhodactis indosinensis* in Taiwan: discs of 4 to 5 cm on average; of the polyps seen
//!   multiplying, 74% split in two, all over 5 cm and mostly 6 to 7 cm across, and 23% budded a small
//!   one off at the foot (Chen et al. 1995, Zool. Stud. 34); a relative covered 25% more of a reef in
//!   half a year (Lakshadweep, researchsquare rs-244068); *R. howesii* closes over its prey in 10 to
//!   45 s (Hamner & Dunn 1980);
//! - *Discosoma nummiforme*: discs rarely over 5 cm; at 31.5 C the yield of its algae halves (Hoadley
//!   et al. 2016). Members of the genus leave pieces of their foot behind (*D. neglecta*), and
//!   *D. unguja* suffers in strong light and moves into the shade (Kuguru et al. 2008, 2010);
//! - *Ricordea florida*: discs up to ~8 cm with hundreds of beads and one or several mouths (den
//!   Hartog 1980); does best at 40 to 60 umol/m^2/s and holds out from 22 to 31 C (Auburn
//!   University thesis 10415/7063); splits every one to two months in a good tank (aquarists).
//!
//! Sources for the leather corals (details in `docs/sources/leather-corals.md`):
//! - *Sarcophyton*, aquarium-grown, at 29 C and 192 umol/m^2/s: gross photosynthesis 21.9 and
//!   respiration 6.8 umol O2/g chlorophyll a/s, with 0.45 g of it on each m^2 of cap; photosynthesis
//!   is best at 299 (tank) to 353 umol/m^2/s (reef) and half of that at 82 (ScienceAsia 49, 2023);
//! - caps of young *S. glaucum* widen by 1.13 cm a year in tanks, 1.0 on the Great Barrier Reef; 26 to
//!   33% of the dry mass is organic, the rest needles (Sci. Rep. 10, 2020, s41598-020-77071-5); the
//!   radius of *Sarcophyton* and *Sinularia* grows ~0.5 cm a year, and *Sinularia* splits 0.035 times
//!   a year (Fabricius 1995, MEPS 126);
//! - octocorals hold 15 to 30 mg C per g of living colony, and breathe 0.6 to 3.0% of it a day (Mar.
//!   Freshw. Res. 42, 1991);
//! - *Sinularia flexibilis*: photosynthesis full between 100 and 200 umol/m^2/s, 111 to 127% of what the
//!   animal breathes, 6 to 12% of it goes into growth (Khalesi et al. 2011); grows best at 11 cm/s;
//! - *S. ehrenbergi*: its algae begin to die at 32 C within 12 h, not at 30 C (PLoS ONE 8, 2013).
//!
//! Constants marked "assumed" have no measurement behind them.

use std::cell::OnceCell;

use rayon::prelude::*;
use reef_kernels::chem::{
    solve_carbonate_system, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN,
};
use reef_kernels::granular::{G, RHO_GRAIN, RHO_W};
use reef_kernels::rates::{best_at, q10_from};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, SECONDS_PER_DAY};
use reef_kernels::PatchMaterial;
use reef_procgen::leather::{self, LeatherShape};
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::config::PumpConfig;
use crate::coral::{CoralState, ReefSite};
use crate::coral_tissue::{
    self as tissue_of, pigment, surplus, ABSORBED, BEST_C, IK_RATIO, RESP_AT_C, RESP_Q10,
};
use crate::current::speed_at;
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{fluid_cell, MacroalgaState};
pub use crate::mat_coral_traits::{Form, Hides, Lime, MatSpecies, Pulse, Sheds, Traits};
use crate::matter::{
    asked_by_cell, asked_of, nh3_wasting, uptake_dues, BulkFlux, Cnp, Request, Shortfall,
};
use crate::nearby::Nearby;
use crate::random::{roll, unit_24};
use crate::rockwork::Moves;
use crate::sandbed::{SandSurface, FINES_D_M};
use crate::vec3::{dist, normalize};

// The rest holds for all of them, assumed where no source is given

/// How far from `BEST_C` photosynthesis is down to `exp(-1)` (C).
const WARMTH_WIDTH_C: f32 = 6.5;
/// Least light, relative to that at which `pmax` holds, down to which respiration falls, and the part of it that is
/// left in tissue that has thinned out to nothing.
const SHADE_LEAST: f32 = 0.4;
const UPKEEP_THIN: f32 = 0.3;
const UPKEEP_COVERED: f32 = 0.7;
/// Relative to healthy tissue: too thin to make polyps, and thick enough to make them freely.
const THIN: f32 = 0.70;
const GROWS: f32 = 1.0;
/// Below this a head lives off its polyps, and draws them in, at most this fast (`1/day`).
const HUNGRY: f32 = 0.60;
const RESORB_PER_DAY: f32 = 0.20;
/// Bleaching (`1/day` per C) and recovery.
const BLEACH_PER_C: f32 = 0.06;
const RECOVERY_DAYS: f32 = 15.0;
/// Bleaching in twice the light a species bears (`1/day`).
const BLEACH_BY_GLARE: f32 = 0.05;
/// It gets no worse from this much light beyond what it bears, relative to that.
const MOST_GLARE: f32 = 1.5;
/// How the work of a beat saturates: at this many times the usual rate it is half of the most.
const BEAT_HALF: f32 = 0.4;
/// No species may have more fragments than this in the tank.
const FRAGMENTS: usize = 8;
/// How far apart, at the least, the polyps of a garden are sprinkled (m).
const SPRINKLED_M: f32 = 0.013;
/// Shade, room and new heads are worked out this often (s).
const REFRESH_S: f32 = SECONDS_PER_DAY;

/// Sizes that fragments come in when nothing else is asked for: width of a leather coral (m), and polyps on the
/// others, of which there are never fewer than `FEWEST_POLYPS`.
const DEFAULT_LEATHER_M: f32 = 0.07;
const DEFAULT_POLYPS: f32 = 25.0;
const FEWEST_POLYPS: f32 = 5.0;
/// The other polyps of a piece are smaller than the first: the smallest, and what chance adds. They stand within
/// this many spacings of it.
const SMALLEST: f32 = 0.55;
const SMALLER_RANGE: f32 = 0.45;
const PIECE_SPACINGS: f32 = 3.0;
/// How two places for them compare: a metre too near to another in a sprinkled garden counts as much as so many
/// metres of gap, and a metre from the middle as this many.
const SPRINKLED: f32 = 4.0;
const OFF_MIDDLE: f32 = 0.5;

/// How a head grows with its polyps: powers for the radius of a disc or leather crown, which grow in area,
/// and of others, which get more crowded too; and for the length of a stalk and of a leather stalk.
mod scaling {
    pub const RADIUS_BY_AREA: f32 = 0.5;
    pub const RADIUS: f32 = 0.4;
    pub const STALK: f32 = 0.33;
    pub const LEATHER_STALK: f32 = 0.4;
}
/// Room around the foot of a leather coral, relative to its stalk, and beyond that (m).
const FOOT: f32 = 1.4;
const FOOT_MARGIN_M: f32 = 0.004;
/// The middle of a crown is this far over the end of its stalk (m), and half its rise.
const CROWN_UP_M: f32 = 0.004;

/// When it draws its polyps in. All that came from one fragment sheds together: how far into the cycle it
/// starts, and what chance adds; and by how many days heads differ.
const SHED_PHASE: f32 = 0.35;
const SHED_PHASE_RANGE: f32 = 0.6;
const SHED_APART_DAYS: f32 = 0.5;
/// Light, relative to midday, between which its polyps come out.
const DAWN: [f32; 2] = [0.15, 0.35];
/// Discs that give this much to a daughter split in two, and show a second mouth from this share of the size at
/// which they do.
const SPLITS: f32 = 0.3;
const SECOND_MOUTH: f32 = 0.85;

/// How places for a new fragment or a daughter compare. Good light and a good current count up to 1 each.
mod choice {
    /// Plenty of light for a new fragment, and for a daughter (`umol/m^2/s`).
    pub const PLENTY_PAR: f32 = 180.0;
    pub const PLENTY_PAR_DAUGHTER: f32 = 150.0;
    /// Level ground for a new fragment (y of its normal).
    pub const LEVEL: f32 = 0.6;
    /// Each metre from other heads, up to `FAR_M`, and being in front.
    pub const APART_PER_M: f32 = 6.0;
    pub const FAR_M: f32 = 0.12;
    pub const FRONT: f32 = 0.4;
    /// Free room for the crown of a leather coral.
    pub const ROOM: f32 = 3.0;
    /// A daughter: chance, and each metre from its mother.
    pub const CHANCE: f32 = 0.5;
    pub const NEAR_PER_M: f32 = 12.0;
    /// A daughter of a species that packs: good light and current, chance, and each metre of gap.
    pub const PACKED_GOOD: f32 = 0.15;
    pub const PACKED_CHANCE: f32 = 0.05;
    pub const GAP_PER_M: f32 = 150.0;
    /// Light starts to do harm from this share of what a species bears on.
    pub const GLARE: f32 = 0.8;
}

/// Room for the crown of a new leather coral: looked at in so many directions on each of three rings, whose radii
/// are relative to the crown: under it, at its rim and on top.
const RING_WAYS: usize = 8;
const RING_UNDER: f32 = 0.6;
const RING_TOP: f32 = 0.8;
/// How far it stays from rock and glass, from the surface and from other heads (m).
const CROWN_GAP_M: f32 = 0.006;
const CROWN_SURFACE_M: f32 = 0.03;
const CROWN_HEADS_M: f32 = 0.005;
/// A piece of a leather coral settles between these distances, relative to the crown, and up to this much further
/// (m).
const SHADE_EDGE: [f32; 2] = [0.8, 1.5];
const SHADE_EDGE_M: f32 = 0.02;
/// The middle of a patch may lie this much further off than a disc on it (m).
const PATCH_MARGIN_M: f32 = 0.006;
/// Two heads whose feet are further apart than this (m) never touch, nor does one polyp of a mat lie next to the
/// other.
const BESIDE_M: f32 = 0.08;

/// Shade. One crown shades another in full from this far above it (m), and a little if level with it; a wider one more,
/// up to `MOST_WIDER` times, and a smaller one only by the share of its area. `CROWN_DEPTH` is the optical depth for that.
const SHADES_OVER_M: f32 = 0.02;
const SHADES_LEVEL: f32 = 0.3;
const MOST_WIDER: f32 = 1.5;
const CROWN_DEPTH: f32 = 0.5;
/// Optical depth under the middle of a crown, and the most under several.
const GROUND_DEPTH: f32 = 2.2;
const MOST_GROUND_DEPTH: f32 = 3.5;
/// How far from a foot its shade is looked for (m), for a leather coral beyond its crown and stalk; ground up to
/// this far above a crown is still below it (m); and a stalk covers this much more than its radius (m).
const SHADE_REACH_M: f32 = 0.08;
const LEATHER_REACH_M: f32 = 0.04;
const BELOW_CROWN_M: f32 = 0.005;
const STALK_MARGIN_M: f32 = 0.003;
/// Ground that gets less light than this share counts as covered.
const COVERED_LIGHT: f32 = 0.6;

/// Ground where a head can stand: distance (m) to the sand, the surface, the side and front panes, the pumps, seaweed
/// and stony corals, and how far it may overhang (y of its normal).
mod ground {
    pub const SAND_M: f32 = 0.010;
    pub const SURFACE_M: f32 = 0.06;
    pub const SIDE_M: f32 = 0.020;
    pub const FRONT_M: f32 = 0.025;
    pub const PUMP_M: f32 = 0.06;
    pub const SEAWEED_M: f32 = 0.025;
    pub const TUFT_M: f32 = 0.012;
    pub const CORAL_M: f32 = 0.018;
    pub const OVERHANG: f32 = -0.1;
    /// A point this far off the ground and this much higher is this far from other rock.
    pub const OFF_M: f32 = 0.008;
    pub const UP_M: f32 = 0.022;
    pub const FREE_M: f32 = 0.010;
    /// Light is looked up this far off the ground.
    pub const LIGHT_M: f32 = 0.025;
}

/// Mushrooms on loose sand. What holds them is the weight of the grains their foot sticks to.
mod loose {
    /// Drag of a disc in water that streams over it, from its area seen from above (assumed).
    pub const DRAG: f32 = 0.5;
    /// How fast a disc works its way up through sand that came to lie on it (m/day, assumed).
    pub const CLIMBS_M_PER_DAY: f32 = 0.002;
    /// They stand up to this far from the middle of their 2 cm of sand, either way (m).
    pub const ASIDE_M: f32 = 0.008;
    /// The slope of the sand is taken over this far to each side (m), about the width of a foot.
    pub const SLOPE_OVER_M: f32 = 0.010;
}

/// How heads stand on sloping ground: how much of its normal, and of the way up, there is in their axis (by
/// eye).
mod axis {
    pub const STALK: [f32; 2] = [0.55, 0.6];
    pub const PACKED: [f32; 2] = [1.0, 0.35];
    pub const DISC: [f32; 2] = [0.75, 0.45];
    pub const LEATHER: [f32; 2] = [0.35, 0.75];
}

/// Places tried on each patch for a polyp that packs, and how each is brought onto the rock: rounds, share of the
/// distance (that to eroded rock is not exact) and longest way (m) in each.
const SPOTS: u32 = 24;
const ONTO_ROCK_ROUNDS: usize = 4;
const ONTO_ROCK: f32 = 0.6;
const ONTO_ROCK_M: f32 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatCoralConfig {
    /// Fragments of *Xenia umbellata* put in at the start.
    pub xenia: usize,
    /// Fragments of *Briareum violaceum* put in at the start.
    pub briareum: usize,
    /// Fragments of *Zoanthus sansibaricus*, seven polyps each, put in at the start.
    pub zoanthus: usize,
    /// Pieces of *Zoanthus* put in from now on are a garden: single polyps of different colour forms
    /// sprinkled over one place, that grow into each other. Otherwise a piece is of one form.
    pub zoanthus_mixed: bool,
    /// Mushrooms put in at the start: *Discosoma nummiforme*, *Rhodactis indosinensis* and *Ricordea
    /// florida*.
    pub discosoma: usize,
    pub rhodactis: usize,
    pub ricordea: usize,
    /// Leather corals put in at the start: *Sarcophyton glaucum*, *Lobophytum pauciflorum* and
    /// *Sinularia flexibilis*.
    pub sarcophyton: usize,
    pub lobophytum: usize,
    pub sinularia: usize,
    /// *Sinularia* that grow as small trees.
    pub tree_sinularia: usize,
    /// How wide the crown of a leather coral is that is put in from now on (m).
    pub leather_m: f32,
    /// Polyps on each fragment of the others.
    pub polyps: f32,
}

impl MatCoralConfig {
    /// Widths that a leather coral can be put in with (m).
    pub const LEATHER_M: [f32; 2] = [0.03, 0.20];

    /// Size of a new fragment of a species.
    fn start(&self, t: &Traits) -> f32 {
        if let Form::Leather(_) = t.form {
            let [least, most] = Self::LEATHER_M;
            return std::f32::consts::FRAC_PI_4
                * (100.0 * self.leather_m.clamp(least, most)).powi(2);
        }
        self.polyps.max(FEWEST_POLYPS).min(t.divides_at[0])
    }

    pub fn fragments(&mut self, species: MatSpecies) -> &mut usize {
        match species {
            MatSpecies::Xenia => &mut self.xenia,
            MatSpecies::Briareum => &mut self.briareum,
            MatSpecies::Zoanthus => &mut self.zoanthus,
            MatSpecies::Discosoma => &mut self.discosoma,
            MatSpecies::Rhodactis => &mut self.rhodactis,
            MatSpecies::Ricordea => &mut self.ricordea,
            MatSpecies::Sarcophyton => &mut self.sarcophyton,
            MatSpecies::Lobophytum => &mut self.lobophytum,
            MatSpecies::Sinularia => &mut self.sinularia,
            MatSpecies::TreeSinularia => &mut self.tree_sinularia,
        }
    }
}

impl Default for MatCoralConfig {
    fn default() -> Self {
        Self {
            xenia: 0,
            briareum: 0,
            zoanthus: 0,
            zoanthus_mixed: false,
            discosoma: 0,
            rhodactis: 0,
            ricordea: 0,
            sarcophyton: 0,
            lobophytum: 0,
            sinularia: 0,
            tree_sinularia: 0,
            leather_m: DEFAULT_LEATHER_M,
            polyps: DEFAULT_POLYPS,
        }
    }
}

/// One stalk with its crown of polyps.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Head {
    pub species: MatSpecies,
    pub seed: u32,
    /// The fragment of its species it descends from (see [`Head::fragment`]) and, times
    /// `FRAGMENTS`, how many colour forms on from that of the fragment it is.
    pub founder: u8,
    pub anchor: [f32; 3],
    pub normal: [f32; 3],
    pub patch: usize,
    pub polyps: f32,
    pub tissue: Cnp,
    /// Symbiotic algae relative to a healthy coral.
    pub symbionts: f32,
    /// Beats per minute now.
    pub beats: f32,
    /// Share of the light its neighbours let through.
    pub open: f32,
    /// Polyps at which it divides.
    divides_at: f32,
    rng: u32,
}

impl Head {
    pub fn traits(&self) -> &'static Traits {
        self.species.traits()
    }

    /// The fragment of its species it descends from.
    pub fn fragment(&self) -> usize {
        self.founder as usize % FRAGMENTS
    }

    /// Colour form, passed on to all that grow from it.
    pub fn form(&self) -> usize {
        self.fragment() + self.founder as usize / FRAGMENTS
    }

    /// Number of the colour form. Steps from the fragment's own wrap round the first [`FRAGMENTS`] forms;
    /// those after them are kept as steps past two rounds.
    pub fn look(&self) -> usize {
        match self.form() {
            f if f >= 2 * FRAGMENTS => f - FRAGMENTS,
            f => f % FRAGMENTS,
        }
    }

    pub fn area_m2(&self) -> f32 {
        self.polyps * self.traits().polyp_area_m2
    }

    pub fn stalk_radius_m(&self) -> f32 {
        let t = self.traits();
        let by = match t.form {
            Form::Disc | Form::Leather(_) => scaling::RADIUS_BY_AREA,
            _ => scaling::RADIUS,
        };
        t.stalk_radius_m * (self.polyps / t.sized_at).powf(by)
    }

    /// Length of the stalk up to the crown (m).
    pub fn stalk_m(&self) -> f32 {
        let t = self.traits();
        match t.form {
            Form::Stalk => t.stalk_m * (self.polyps / t.sized_at).powf(scaling::STALK),
            Form::Crust => t.stalk_m,
            Form::Disc => t.stalk_m * (self.polyps / t.sized_at).sqrt(),
            Form::Leather(_) => t.stalk_m * (self.polyps / t.sized_at).powf(scaling::LEATHER_STALK),
        }
    }

    /// Radius of the crown with its polyps open (m).
    pub fn crown_m(&self) -> f32 {
        self.traits().crown * self.stalk_radius_m() + self.traits().reach_m
    }

    /// Way the stalk points: off the surface and up to the light.
    pub fn axis(&self) -> [f32; 3] {
        axis_on(self.normal, self.traits())
    }

    /// Middle of the disc of a polyp that packs.
    fn disc(&self) -> [f32; 3] {
        disc_over(self.anchor, self.normal, self.traits())
    }

    /// How far the crown of a leather coral reaches above its stalk (m), 0 for the others.
    pub fn rise_m(&self) -> f32 {
        match self.traits().form {
            Form::Leather(kind) => kind.rise_m(self.crown_m()),
            _ => 0.0,
        }
    }

    /// The build of a leather coral, to draw it and to let the water and animals go around it.
    pub fn leather(&self) -> Option<LeatherShape> {
        let Form::Leather(kind) = self.traits().form else {
            return None;
        };
        Some(LeatherShape {
            kind,
            seed: self.seed,
            anchor: self.anchor,
            normal: self.normal,
            axis: self.axis(),
            radius: self.stalk_radius_m(),
            length: self.stalk_m(),
            crown: self.crown_m(),
        })
    }

    /// Room it takes on the rock, half the way to a neighbour of the same kind (m).
    pub fn foot_m(&self) -> f32 {
        let half = 0.5 * self.traits().spacing_m[0];
        match self.traits().form {
            Form::Leather(_) => half.max(FOOT * self.stalk_radius_m() + FOOT_MARGIN_M),
            _ => half,
        }
    }

    /// Middle of the crown.
    pub fn top(&self) -> [f32; 3] {
        let (a, l) = (
            self.axis(),
            self.traits()
                .lift_m
                .max(self.stalk_m() + CROWN_UP_M + 0.5 * self.rise_m()),
        );
        std::array::from_fn(|k| self.anchor[k] + l * a[k])
    }

    /// How much of it lies under sand, 0 to 1, of one that stands on sand.
    pub fn buried(&self, sand: &SandSurface) -> f32 {
        let [x, y, z] = self.anchor;
        ((sand.height_at(x, z) - y) / self.stalk_m()).clamp(0.0, 1.0)
    }

    /// Go with the sand it stands on for `days`: down with the grains at its foot, and slowly up through
    /// what falls on it.
    fn follow(&mut self, sand: &SandSurface, days: f32) {
        let [x, y, z] = self.anchor;
        self.anchor[1] = sand.height_at(x, z).min(y + loose::CLIMBS_M_PER_DAY * days);
    }

    /// Speed of the water that passes it (m/s).
    pub fn speed(&self, flow: &FlowFieldCache) -> f32 {
        let Form::Leather(_) = self.traits().form else {
            return speed_at(flow, self.anchor, self.normal);
        };
        // It stands clear of the rock: the water above its crown
        let (a, l) = (self.axis(), self.stalk_m() + self.rise_m());
        speed_at(flow, std::array::from_fn(|k| self.anchor[k] + l * a[k]), a)
    }

    /// Scarcest of carbon, nitrogen and phosphorus relative to healthy tissue.
    pub fn condition(&self) -> f32 {
        let (a, t) = (self.area_m2().max(1e-9) as f64, &self.tissue);
        let full = self.traits().tissue;
        ((t.c / full.c).min(t.n / full.n).min(t.p / full.p) / a) as f32
    }

    /// How far its polyps are out of the crust now, 0 (closed) to 1 (fully extended): the worse it
    /// feels the less, less or not at all at night, and not while it sheds, or with an animal upon it. `light` is
    /// relative to midday, `animal_m` how far the nearest one is from its rim. Only for looks: what
    /// it takes up follows light and condition alone.
    pub fn reaching(&self, day: f64, light: f32, animal_m: f32) -> f32 {
        let Some(t) = &self.traits().hides else {
            return 1.0;
        };
        let rise = |a: f32, b: f32, x: f32| {
            let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let feels = curve(self.condition().min(self.symbionts), t.by_condition);
        let shed = t.sheds.map_or(1.0, |t| {
            // All that grew from one fragment sheds together, within half a day. A new one waits
            let share = |k: u32| unit_24(hash_u32(k));
            let phase = SHED_PHASE + SHED_PHASE_RANGE * share(self.founder as u32 + 77);
            let day = day as f32 + SHED_APART_DAYS * share(self.seed) + phase * t.every;
            let since = day.rem_euclid(t.every);
            (1.0 - rise(0.0, 1.0, since)).max(rise(t.shut, t.shut + t.reopens_in, since))
        });
        let lit = t.by_night + (1.0 - t.by_night) * rise(DAWN[0], DAWN[1], light);
        feels * shed * lit * rise(0.0, t.shy_m, animal_m)
    }

    /// Mouths on a disc: a second one before it splits.
    pub fn mouths(&self) -> usize {
        let t = self.traits();
        let splits = t.form == Form::Disc && t.daughter > SPLITS;
        1 + (splits && self.polyps > SECOND_MOUTH * self.divides_at) as usize
    }

    /// Calcite in its flesh (`mol CaCO3`).
    pub fn lime_mol(&self) -> f64 {
        let each = self.traits().lime.as_ref().map_or(0.0, |l| l.mol_per_polyp);
        each as f64 * self.polyps as f64
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MatCoralState {
    pub heads: Vec<Head>,
    /// Fragments put in of each species; all heads descend from one of them.
    founders: Vec<usize>,
    /// Tissue brought in and taken out with corals, and gained from (+) or given to (-) the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub gained: Cnp,
    /// Tissue that has come off since it was last laid out to rot, and the surface patch it lies on.
    #[serde(skip)]
    pub fallen: Vec<(usize, Cnp)>,
    /// Dissolved organic carbon it has taken up (`mol`) and particles it has eaten (`g` dry).
    pub doc_mol: f64,
    pub eaten_g: f64,
    pub divisions: u32,
    pub died: u32,
    /// Alkalinity and oxygen owed to the water for the nutrients it gave (`mol`).
    due_ta: f64,
    due_o2: f64,
    /// Changes whenever shade and room were worked out again.
    pub revision: u32,
    since_refresh_s: f32,
    /// Share of the light left for each surface patch (none below a foot), and whether a stalk stands on it
    /// (empty = none).
    pub patch_light: Vec<f32>,
    pub blocked: Vec<bool>,
    #[serde(skip)]
    /// What each head asked of the water: ammonium, nitrate, phosphate, organic carbon.
    pending: Vec<Request<4>>,
    /// Rock and glass under the crowns of each species (cm^2), see [`MatCoralState::covers`].
    #[serde(skip)]
    cover_cm2: Option<[f32; MatSpecies::ALL.len()]>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MatCoralTelemetry {
    pub heads: usize,
    pub polyps: f32,
    /// Rock, glass and sand under its crowns (cm^2).
    pub cover_cm2: f32,
    /// Mean beats per minute.
    pub beats: f32,
    /// Mean condition and symbiont level (1 = healthy).
    pub condition: f32,
    pub symbionts: f32,
    pub divisions: u32,
    pub died: u32,
    pub doc_mmol: f32,
    /// Calcite in its flesh (g).
    pub lime_g: f32,
}

impl MatCoralTelemetry {
    /// How wide discs and crowns are on average, for species whose `polyps` are square centimetres (cm).
    pub fn mean_width_cm(&self) -> f32 {
        2.0 * (self.polyps / self.heads.max(1) as f32 / std::f32::consts::PI).sqrt()
    }
}

/// What a new head has to keep clear of.
struct Ground<'a> {
    baked: &'a BakedAquascape,
    light: &'a LightFieldCache,
    flow: &'a FlowFieldCache,
    pumps: &'a [PumpConfig],
    macroalga: &'a MacroalgaState,
    sand: &'a SandSurface,
    corals: &'a [([f32; 3], f32)],
    corals_near: Nearby,
    /// Nobody scrapes the back glass clean.
    glass: bool,
    /// The surface patches, and what is known of each once it was asked for (see [`Ground::free`] and
    /// [`Ground::out`]).
    patches: Nearby,
    free: Vec<OnceCell<bool>>,
    out: Vec<OnceCell<[f32; 3]>>,
}

impl Pulse {
    /// How fast it beats in water of `temp` C and `ph`, relative to its best, when its condition is
    /// `condition`.
    pub fn rate(&self, temp: f32, ph: f32, condition: f32) -> f32 {
        curve(temp, self.by_temp) * curve(ph, self.by_ph) * curve(condition, self.by_condition)
    }

    /// Photosynthesis and respiration relative to a coral that beats `x` times its normal rate. The
    /// ends are measured; the way between them, saturating, is assumed.
    pub fn benefit(&self, x: f32) -> [f32; 2] {
        self.at_rest
            .map(|rest| rest + (1.0 - rest) * (1.0 + BEAT_HALF) * x / (x + BEAT_HALF))
    }
}

/// Straight lines between points, flat outside.
fn curve(x: f32, points: &[(f32, f32)]) -> f32 {
    let last = points[points.len() - 1];
    if x <= points[0].0 {
        return points[0].1;
    }
    points.windows(2).find(|w| x <= w[1].0).map_or(last.1, |w| {
        w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0)
    })
}

impl MatCoralState {
    /// Put fragments in, or take the last ones out with all their descendants, until there are
    /// `count`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_count(
        &mut self,
        species: MatSpecies,
        count: usize,
        config: &MatCoralConfig,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        macroalga: &MacroalgaState,
        sand: &SandSurface,
        corals: &CoralState,
        glass: bool,
        seed: u64,
    ) {
        let count = count.min(species.traits().most_fragments);
        let already = self.founders(species);
        if count == already {
            return;
        }
        let exported = &mut self.exported;
        self.heads.retain(|h| {
            let stays = h.species != species || h.fragment() < count;
            if !stays {
                exported.add(h.tissue);
            }
            stays
        });
        let mut founders = already.min(count);
        let stony = corals.obstacles();
        let ground = Ground::new(baked, light, flow, pumps, macroalga, sand, &stony, glass);
        let traits = species.traits();
        while founders < count {
            let k = founders;
            // On the bright, open top of the rock, in the current it likes, away from the others
            let standing = self.standing();
            let site = (0..baked.patches.len())
                .filter(|&i| baked.patches.norm_y[i] > choice::LEVEL && ground.suits(i, traits))
                .filter(|&i| baked.patches.material[i] == PatchMaterial::LiveRock as u8)
                .map(|i| {
                    let q = baked.patches.pos(i);
                    let near = self
                        .heads
                        .iter()
                        .map(|h| dist(h.anchor, q))
                        .fold(choice::FAR_M, f32::min);
                    let front = q[2] / baked.field.tank.depth_z;
                    (
                        ground.likes(i, traits, choice::PLENTY_PAR.min(traits.glare_par))
                            + ground.current(i, traits)
                            + choice::APART_PER_M * near
                            + choice::FRONT * front
                            + self.space(i, traits, config, baked),
                        i,
                    )
                })
                .filter(|&(_, i)| self.has_room(&standing, baked.patches.pos(i), traits))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, i)) = site else {
                break;
            };
            self.add(species, i, k, None, traits.fragment, config, &ground, seed);
            founders += 1;
        }
        self.set_founders(species, founders);
        self.refresh(baked);
    }

    /// How much of the room that the crown of a new leather coral needs on patch `i` is free of rock,
    /// glass and the crowns of others, weighed against light and current; 0 for the other corals.
    fn space(
        &self,
        i: usize,
        t: &'static Traits,
        config: &MatCoralConfig,
        baked: &BakedAquascape,
    ) -> f32 {
        let Form::Leather(kind) = t.form else {
            return 0.0;
        };
        let size = config.start(t) / t.sized_at;
        let crown = t.crown * t.stalk_radius_m * size.sqrt();
        let (p, q) = (&baked.patches, baked.patches.pos(i));
        let axis = axis_on(p.normal(i), t);
        let stalk = t.stalk_m * size.powf(scaling::LEATHER_STALK);
        let tank = &baked.field.tank;
        let free = (0..3 * RING_WAYS).filter(|k| {
            let (sin, cos) = (*k as f32 * std::f32::consts::TAU / RING_WAYS as f32).sin_cos();
            let (r, up) = match k / RING_WAYS {
                0 => (RING_UNDER * crown, stalk),
                1 => (crown, stalk),
                _ => (RING_TOP * crown, stalk + kind.rise_m(crown)),
            };
            let c: [f32; 3] = std::array::from_fn(|a| q[a] + up * axis[a] + r * [cos, 0.0, sin][a]);
            let wall = c[0]
                .min(tank.length_x - c[0])
                .min(c[2])
                .min(tank.depth_z - c[2]);
            baked.field.eval_rock_sdf(c) > CROWN_GAP_M
                && wall > CROWN_GAP_M
                && c[1] < tank.water_surface_y - CROWN_SURFACE_M
                && self
                    .heads
                    .iter()
                    .all(|h| dist(h.top(), c) > h.crown_m() + CROWN_HEADS_M)
        });
        choice::ROOM * free.count() as f32 / (3 * RING_WAYS) as f32
    }

    /// A new fragment, the `k`th of its species, around patch `i`, in colour form `form` or its own, of
    /// `pieces` heads.
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        species: MatSpecies,
        i: usize,
        k: usize,
        form: Option<u8>,
        pieces: usize,
        config: &MatCoralConfig,
        ground: &Ground,
        seed: u64,
    ) {
        let (traits, baked) = (species.traits(), ground.baked);
        let mixed = config.zoanthus_mixed && species == MatSpecies::Zoanthus && form.is_none();
        let polyps = config.start(traits);
        let tissue = traits.tissue.scaled((polyps * traits.polyp_area_m2) as f64);
        self.imported.add(tissue);
        // Each fragment of each species has its own; those past the fourth were added later
        let line = (k + 4 * species as usize + if k < 4 { 0 } else { 64 }) as u32 + 1;
        // Seeds tell heads apart, also after a fragment in the middle was taken out
        let seed = (line..)
            .step_by(256)
            .map(|line| hash_u32(seed as u32 ^ line.wrapping_mul(0x51ab_3e17)))
            .find(|&seed| self.heads.iter().all(|h| h.seed != seed))
            .expect("a free seed");
        let founder = form.map_or(k, |f| {
            let steps = f as usize + FRAGMENTS - k;
            let later = f as usize >= FRAGMENTS;
            k + FRAGMENTS * if later { steps } else { steps % FRAGMENTS }
        });
        let mut h = settle(species, baked, i, founder as u8, polyps, tissue, seed);
        if traits.packs || ground.is_sand(i) {
            h.normal = ground.out(i);
        }
        h.anchor = ground.onto(i, h.anchor);
        self.heads.push(h);
        // The other polyps of the piece, close around the first and no two of a size
        let middle = baked.patches.pos(i);
        let standing = self.standing();
        for j in 1..pieces as u32 {
            let wide = PIECE_SPACINGS * traits.spacing_m[1];
            let site = (ground.patches.around(middle, wide).into_iter())
                .filter(|&i| dist(baked.patches.pos(i), middle) < wide)
                .filter(|&i| ground.suits(i, traits))
                .flat_map(|i| {
                    let n = ground.out(i);
                    let beside = self.beside_patch(&standing, baked, i);
                    spots(baked, i, seed ^ j)
                        .map(move |q| ground.onto(i, q))
                        .filter_map(move |q| Some((Self::fit(&beside, q, n, traits)?, i, q, n)))
                })
                .map(|(gap, i, q, n)| {
                    let off = if mixed {
                        let near = self.heads.iter().map(|h| dist(h.anchor, q));
                        SPRINKLED * (SPRINKLED_M - near.fold(f32::MAX, f32::min)).max(0.0)
                    } else {
                        gap
                    };
                    (off + OFF_MIDDLE * dist(q, middle), i, q, n)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, i, q, n)) = site else {
                break;
            };
            let seed = hash_u32(seed ^ j.wrapping_mul(0x9e37_79b9));
            let polyps = polyps * (SMALLEST + SMALLER_RANGE * unit_24(seed));
            let tissue = traits.tissue.scaled((polyps * traits.polyp_area_m2) as f64);
            self.imported.add(tissue);
            let founder = if mixed {
                k + FRAGMENTS * j as usize
            } else {
                founder
            };
            let mut h = settle(species, baked, i, founder as u8, polyps, tissue, seed);
            (h.anchor, h.normal) = (q, n);
            self.heads.push(h);
        }
    }

    fn set_founders(&mut self, species: MatSpecies, n: usize) {
        let at = species as usize;
        self.founders.resize(self.founders.len().max(at + 1), 0);
        self.founders[at] = n;
    }

    /// Whether anything is left of fragment `k`.
    fn lives(&self, species: MatSpecies, k: usize) -> bool {
        let mut heads = self.heads.iter();
        heads.any(|h| h.species == species && h.fragment() == k)
    }

    /// Fragments of which something is left.
    pub fn living_fragments(&self, species: MatSpecies) -> usize {
        let all = 0..self.founders(species);
        all.filter(|&k| self.lives(species, k)).count()
    }

    /// Forget the fragments of which nothing is left. The later ones move up, each keeping its colour.
    fn close_ranks(&mut self, species: MatSpecies) {
        for k in (0..self.founders(species)).rev() {
            if self.lives(species, k) {
                continue;
            }
            for h in self.heads.iter_mut().filter(|h| h.species == species) {
                if h.fragment() > k {
                    let on = h.founder as usize / FRAGMENTS + 1;
                    let later = h.look() >= FRAGMENTS;
                    let on = if later { on } else { on % FRAGMENTS };
                    h.founder = (h.fragment() - 1 + FRAGMENTS * on) as u8;
                }
            }
            self.set_founders(species, self.founders(species) - 1);
        }
    }

    /// Put a fragment of `pieces` heads on patch `i`, wherever that is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plant(
        &mut self,
        species: MatSpecies,
        i: usize,
        form: Option<u8>,
        pieces: usize,
        config: &MatCoralConfig,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        macroalga: &MacroalgaState,
        sand: &SandSurface,
        corals: &CoralState,
        glass: bool,
        seed: u64,
    ) {
        self.close_ranks(species);
        let k = self.founders(species);
        if k >= species.traits().most_fragments {
            return;
        }
        let stony = corals.obstacles();
        let ground = Ground::new(baked, light, flow, pumps, macroalga, sand, &stony, glass);
        self.add(species, i, k, form, pieces, config, &ground, seed);
        self.set_founders(species, k + 1);
        self.refresh(baked);
    }

    /// Cut the head with this seed off and let it take hold on patch `i`.
    pub(crate) fn relocate(
        &mut self,
        seed: u32,
        i: usize,
        baked: &BakedAquascape,
        sand: &SandSurface,
    ) {
        for h in self.heads.iter_mut().filter(|h| h.seed == seed) {
            let p = &baked.patches;
            h.anchor = baked.patches.pos(i);
            if is_sand(baked, i) {
                let [x, _, z] = h.anchor;
                h.anchor[1] = sand.height_at(x, z);
                h.normal = off_sand(sand, x, z);
                h.patch = i;
                continue;
            }
            h.normal = if h.traits().packs {
                smooth_normal(baked, h.anchor, 0..p.len())
            } else {
                p.normal(i)
            };
            h.patch = i;
        }
        self.refresh(baked);
    }

    /// The rocks were moved: each head goes with the one it stands on, or is gone if that was taken out
    /// or it is buried now.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        let exported = &mut self.exported;
        self.heads.retain_mut(|h| {
            let was = h.patch;
            let Some(i) = moves.spot(was) else {
                exported.add(h.tissue);
                return false;
            };
            h.patch = i;
            h.anchor = moves.point(was, h.anchor);
            h.normal = moves.direction(was, h.normal);
            true
        });
        for species in MatSpecies::ALL {
            self.close_ranks(species);
        }
        self.refresh(moves.new);
    }

    /// Take out the head with this seed, or `all` that has grown from the same fragment.
    pub(crate) fn take_out(&mut self, seed: u32, all: bool, baked: &BakedAquascape) {
        let Some(h) = self.heads.iter().find(|h| h.seed == seed) else {
            return;
        };
        let (species, k) = (h.species, h.fragment());
        let exported = &mut self.exported;
        self.heads.retain(|h| {
            let goes = h.seed == seed || (all && h.species == species && h.fragment() == k);
            if goes {
                exported.add(h.tissue);
            }
            !goes
        });
        self.close_ranks(species);
        self.refresh(baked);
    }

    /// Fragments of `species` put in.
    pub fn founders(&self, species: MatSpecies) -> usize {
        self.founders.get(species as usize).copied().unwrap_or(0)
    }

    /// Take out the heads that stand in the way of `balls` (a stony coral put in, say).
    pub fn clear_around(&mut self, balls: &[([f32; 3], f32)], baked: &BakedAquascape) {
        let before = self.heads.len();
        let exported = &mut self.exported;
        self.heads.retain(|h| {
            let stays = !balls.iter().any(|b| touches(h.anchor, b));
            if !stays {
                exported.add(h.tissue);
            }
            stays
        });
        if self.heads.len() != before {
            self.refresh(baked);
        }
    }

    /// How much there is to eat of `species` on each patch: 1 where a head of ordinary size stands.
    pub(crate) fn stands_of(&self, species: &[MatSpecies], n_patches: usize) -> Vec<f32> {
        let mut on = vec![0.0_f32; n_patches];
        for h in self.heads.iter().filter(|h| species.contains(&h.species)) {
            on[h.patch] = (on[h.patch] + h.polyps / h.traits().sized_at).min(1.0);
        }
        on
    }

    /// An animal at `at` eats of the heads of `species` within `reach`, up to `most` mol of carbon. Returns what
    /// it got; what is left of a head bitten down to a stump dies at the next step.
    pub(crate) fn bite(
        &mut self,
        species: &[MatSpecies],
        at: [f32; 3],
        reach: f32,
        most: f64,
    ) -> Cnp {
        let mut got = Cnp::default();
        for h in &mut self.heads {
            if !species.contains(&h.species) || dist(h.anchor, at) > reach {
                continue;
            }
            let part = ((most - got.c) / h.tissue.c.max(1e-12)).clamp(0.0, 1.0);
            let bite = h.tissue.split_off(part);
            h.polyps *= 1.0 - part as f32;
            got.add(bite);
        }
        self.gained.take_off(got);
        got
    }

    /// Carbon, nitrogen and phosphorus in all living tissue (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for h in &self.heads {
            t.add(h.tissue);
        }
        t
    }

    /// Mean beats per minute of the polyps of a species.
    pub fn beats(&self, species: MatSpecies) -> f32 {
        let heads = || self.heads.iter().filter(|h| h.species == species);
        let polyps: f32 = heads().map(|h| h.polyps).sum();
        heads().map(|h| h.beats * h.polyps).sum::<f32>() / polyps.max(1e-6)
    }

    /// Rock and glass under the crowns of each species (cm^2). Ground in the shade of several belongs to the
    /// head that stands closest.
    fn covers(&self, baked: &BakedAquascape) -> [f32; MatSpecies::ALL.len()] {
        let nearby = Nearby::new(self.heads.iter().map(|h| (h.anchor, 0.0)));
        let of: Vec<_> = (self.patch_light.par_iter().enumerate())
            .map(|(i, l)| {
                let covered = *l < COVERED_LIGHT;
                let nearest = covered
                    .then(|| nearby.which(baked.patches.pos(i)))
                    .flatten();
                nearest.map(|k| self.heads[k].species)
            })
            .collect();
        MatSpecies::ALL.map(|species| {
            (of.iter().enumerate())
                .filter(|(_, s)| **s == Some(species))
                .map(|(i, _)| baked.patches.area_m2[i] * 1e4)
                .sum()
        })
    }

    /// State of one species; divisions, deaths and carbon are those of all.
    pub fn telemetry(&self, species: MatSpecies, baked: &BakedAquascape) -> MatCoralTelemetry {
        let heads = || self.heads.iter().filter(|h| h.species == species);
        if heads().next().is_none() {
            return MatCoralTelemetry::default();
        }
        let polyps: f32 = heads().map(|h| h.polyps).sum();
        let mean = |f: fn(&Head) -> f32| {
            heads().map(|h| f(h) * h.polyps).sum::<f32>() / polyps.max(1e-6) + 0.0
        };
        MatCoralTelemetry {
            heads: heads().count(),
            polyps,
            cover_cm2: self.cover_cm2.unwrap_or_else(|| self.covers(baked))[species as usize],
            beats: self.beats(species),
            condition: mean(Head::condition),
            symbionts: mean(|h| h.symbionts),
            divisions: self.divisions,
            died: self.died,
            doc_mmol: self.doc_mol as f32 * 1e3,
            lime_g: heads().map(Head::lime_mol).sum::<f64>() as f32 * molar_mass::CACO3,
        }
    }

    /// The light field below the crowns, or `None` when there are none.
    pub fn shaded_light(&self, light: &LightFieldCache) -> Option<LightFieldCache> {
        if self.patch_light.len() != light.n_patches {
            return None;
        }
        Some(light.dimmed(|i| self.patch_light[i]))
    }

    /// Spheres that fill the stalks, and all of a leather coral, for animals to keep clear of.
    pub fn obstacles(&self) -> Vec<([f32; 3], f32)> {
        self.heads
            .iter()
            .flat_map(|h| {
                if let Some(shape) = h.leather() {
                    return leather::body(&shape).balls();
                }
                let (a, r) = (h.axis(), h.stalk_radius_m());
                [0.5, 1.0]
                    .map(|t| {
                        let l = t * h.stalk_m();
                        (std::array::from_fn(|k| h.anchor[k] + l * a[k]), r)
                    })
                    .to_vec()
            })
            .collect()
    }

    /// Ammonium, nitrate and phosphate (`mol`) that the heads in cell `bulk` still ask for.
    pub(crate) fn asked_of(&self, bulk: usize) -> [f32; 3] {
        let [tan, no3, po4, _] = asked_of(&self.pending, bulk);
        [tan, no3, po4]
    }

    /// Photosynthesize, breathe, beat, bud and divide. Nutrients and organic carbon are only asked
    /// for here; [`Self::settle`] must follow once the water has been transported.
    pub fn step(
        &mut self,
        tank: &mut ReefSite,
        corals: &CoralState,
        pumps: &[PumpConfig],
        glass: bool,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        self.pending.clear();
        let nb = tank.chem.bulk_dims.len();
        let mut fluxes = BulkFlux::new(flux, nb);
        let days = dt_s / SECONDS_PER_DAY;
        if self.due_ta != 0.0 || self.due_o2 != 0.0 {
            // What the water is owed for the last step's nutrients
            let at = self.heads.first().map_or(0, |h| h.patch);
            let cell = tank.baked.patches.bulk_cell_idx[at] as usize;
            fluxes.give(SP_TA, cell, std::mem::take(&mut self.due_ta) as f32);
            fluxes.give(SP_O2, cell, std::mem::take(&mut self.due_o2) as f32);
        }
        if self.heads.is_empty() {
            return;
        }
        let water_m3 =
            tank.flow.bulk_fluid_frac.iter().sum::<f32>() * tank.chem.bulk_dims.dx.powi(3);
        let food = tank.ecology.detritus_params;

        for (k, h) in self.heads.iter_mut().enumerate() {
            let t = h.traits();
            let home = tank.baked.patches.bulk_cell_idx[h.patch] as usize;
            let i = fluid_cell(tank.flow, tank.chem, h.top()).unwrap_or(home);
            let conc = |sp: usize| tank.chem.conc[sp * nb + i].max(0.0);
            let temp = tank.temp_c[i];
            let area = h.area_m2();
            let a_s = area * dt_s;
            let mut gain = Cnp::default();
            // What sand covers gets neither light nor fresh water
            let clear = if is_sand(tank.baked, h.patch) {
                h.follow(tank.sand, days);
                1.0 - h.buried(tank.sand)
            } else {
                1.0
            };
            let speed = h.speed(tank.flow);
            let (exchange, open) = (t.current.exchange(speed), clear * t.current.open(speed));

            // Particles that stick to it
            let part = 1.0 - (-t.clearance * exchange * open * a_s / water_m3).exp();
            let caught = tank.ecology.take_drifting(part);
            self.eaten_g += caught as f64;
            gain.add(Cnp::per_gram(&food).scaled(caught as f64 * ABSORBED));
            tank.ecology.detritus_g_m2[h.patch] +=
                caught * (1.0 - ABSORBED as f32) / tank.baked.patches.area_m2[h.patch].max(1e-6);

            let water = solve_carbonate_system(
                conc(SP_DIC),
                conc(SP_TA),
                conc(SP_CA),
                temp,
                tank.salinity_ppt,
            );
            let [more_light, more_breath] = t.pulse.map_or([1.0; 2], |p| {
                let rate = p.rate(temp, water.ph, h.condition());
                // A strong current stills the beat, but does its work
                h.beats = p.beats_per_min * rate * open;
                p.benefit(rate)
            });

            // A cell with its middle inside the rock holds no light value: look in the one above
            let above = i + tank.chem.bulk_dims.nx as usize;
            let dark = tank.light.bulk_peak_par[i] <= 0.0 && above < tank.light.bulk_peak_par.len();
            let lit = if dark { above } else { i };
            let canopy = tank.macroalga.canopy_light.get(lit).unwrap_or(&1.0);
            let peak = tank.light.bulk_peak_par[lit] * canopy * h.open * clear;
            let ik = (IK_RATIO * peak).clamp(t.ik_range[0], t.ik_range[1]);
            let pigment = pigment(h.symbionts);
            let f_t = best_at(temp, BEST_C, WARMTH_WIDTH_C);
            let gross = t.pmax
                * (ik / t.ik_ref).sqrt()
                * (peak * tank.light_mult / ik).tanh()
                * pigment
                * f_t
                * more_light
                * exchange
                * t.current.lit(speed)
                * a_s;
            // Shaded and thin tissue lives slower (assumed)
            let cover = (h.tissue.c / (t.tissue.c * area as f64)).clamp(0.0, 1.0) as f32;
            let resp = t.resp
                * (ik / t.ik_ref).clamp(SHADE_LEAST, 1.0).sqrt()
                * (UPKEEP_THIN + UPKEEP_COVERED * cover)
                * q10_from(RESP_Q10, temp, RESP_AT_C)
                * more_breath
                * exchange
                * a_s;
            let net = gross - resp;
            gain.c += net as f64;
            fluxes.fix_carbon(i, net);

            // Organic carbon and nutrients, as far as it has room for them
            let room = |have: f64, per_m2: f64| tissue_of::room(have, per_m2, area as f64);
            let rooms = [
                room(h.tissue.n, t.tissue.n),
                room(h.tissue.n, t.tissue.n),
                room(h.tissue.p, t.tissue.p),
                room(h.tissue.c, t.tissue.c),
            ];
            let want: [f32; 4] = std::array::from_fn(|s| {
                let (v, ks) = t.uptake[s];
                let c = conc(ASKED[s]);
                v * c / (c + ks) * rooms[s] * f_t * more_breath * exchange * open * a_s
            });
            for (sp, w) in ASKED.into_iter().zip(want) {
                fluxes.take(sp, i, w);
            }
            self.pending.push(Request {
                who: k,
                bulk: i,
                want,
            });

            // Ammonia wastes the tissue
            let nh3 = tank.chem.nh3_mg_l(i, temp);
            let lost = h.tissue.scaled(nh3_wasting(nh3, t.nh3_lc50, HUNGRY, days));
            gain.take_off(lost);
            fluxes.at(i).take_up(lost, 0.0);

            // Surplus carbon leaves as mucus, surplus nutrients as ammonium and phosphate
            h.tissue.add(gain);
            let out = surplus(&h.tissue, &t.tissue, area as f64, days);
            h.tissue.take_off(out);
            gain.take_off(out);
            self.gained.add(gain);
            let dissolved_c = tank.ecology.shed_mucus(out.c);
            let mut add = |sp: usize, v: f64| fluxes.give(sp, i, v as f32);
            add(SP_DOC, dissolved_c);
            add(SP_TAN, out.n);
            add(SP_PO4, out.p);
            add(SP_TA, out.n - out.p);

            let stress = BLEACH_PER_C * ((temp - t.hot_c).max(0.0) + (t.cold_c - temp).max(0.0))
                + BLEACH_BY_GLARE * (peak / t.glare_par - 1.0).clamp(0.0, MOST_GLARE);
            let fed = h.tissue.n / (t.tissue.n * area as f64);
            h.symbionts = tissue_of::symbionts(h.symbionts, fed, RECOVERY_DAYS, stress, days);

            // New polyps out of thick tissue; a hungry head draws some in
            let state = h.condition();
            let thriving = ((state - THIN) / (GROWS - THIN)).clamp(0.0, 1.0);
            let crowded = (1.0 - (h.polyps / t.most_polyps).powi(4)).max(0.0);
            let hunger = ((HUNGRY - state) / HUNGRY).clamp(0.0, 1.0);
            let lime = t.lime.as_ref();
            let hard = lime.map_or(1.0, |l| curve(conc(SP_TA), l.by_alkalinity));
            let before = h.polyps;
            let rim = match t.form {
                Form::Leather(_) => (t.sized_at / h.polyps).sqrt(),
                _ => 1.0,
            };
            h.polyps *=
                ((t.budding_per_day * rim * t.current.growth(speed) * thriving * crowded * hard
                    - RESORB_PER_DAY * hunger)
                    * days)
                    .exp();
            // The needles of polyps drawn in dissolve again
            let laid = lime.map_or(0.0, |l| l.mol_per_polyp) * (h.polyps - before);
            let falls = lime.is_some_and(|l| l.falls);
            let laid = if falls { laid.max(0.0) } else { laid };
            fluxes.calcify(i, laid);
        }

        // Too few polyps left: what remains rots
        let died = self.died;
        let mut k = 0;
        while k < self.heads.len() {
            if self.heads[k].polyps >= self.heads[k].traits().fewest {
                k += 1;
                continue;
            }
            let h = self.heads.remove(k);
            let home = tank.baked.patches.bulk_cell_idx[h.patch];
            self.fallen.push((h.patch, h.tissue));
            // Its needles, of the most soluble kind of lime, dissolve
            let falls = h.traits().lime.is_some_and(|l| l.falls);
            let left = if falls { 0.0 } else { h.lime_mol() as f32 };
            fluxes.calcify(home as usize, -left);
            self.gained.take_off(h.tissue);
            self.died += 1;
            // The nutrients it asked for are still taken: its neighbours get them
            for r in &mut self.pending {
                if r.who > k && r.who != usize::MAX {
                    r.who -= 1;
                } else if r.who == k {
                    r.who = usize::MAX;
                }
            }
        }
        for r in self.pending.iter().filter(|r| r.who == usize::MAX) {
            for (sp, w) in ASKED.into_iter().zip(r.want) {
                fluxes.give(sp, r.bulk, w);
            }
        }
        self.pending.retain(|r| r.who != usize::MAX);

        self.since_refresh_s += dt_s;
        if self.since_refresh_s >= REFRESH_S - 1.0 {
            let stony = corals.obstacles();
            let ground = Ground::new(
                tank.baked,
                tank.light,
                tank.flow,
                pumps,
                tank.macroalga,
                tank.sand,
                &stony,
                glass,
            );
            self.spread(&ground, self.since_refresh_s / SECONDS_PER_DAY);
            self.refresh(tank.baked);
        } else if self.died != died || self.cover_cm2.is_none() {
            self.cover_cm2 = Some(self.covers(tank.baked));
        }
    }

    /// Book what the water really gave. `shortfall` holds the part of each cell's net loss that it
    /// could not supply (`sp * n_bulk + cell`, mol); mat corals and macroalgae share it by what they
    /// asked for, and what these corals bear is taken off it. Returns that per species.
    pub fn settle(
        &mut self,
        shortfall: &mut [f32],
        macroalga: &MacroalgaState,
        n_bulk: usize,
    ) -> [(usize, f64); 4] {
        let pending = std::mem::take(&mut self.pending);
        let asked = asked_by_cell(&pending, |cell| {
            let [tan, no3, po4] = macroalga.asked_of(cell);
            [tan, no3, po4, 0.0]
        });
        let mut shortfall = Shortfall::new(ASKED, n_bulk, shortfall);
        for r in &pending {
            let [tan, no3, po4, doc] = shortfall.bear(r.bulk, r.want, asked[&r.bulk]);
            let mut got = Cnp::of_nutrients(tan, no3, po4);
            got.c = doc;
            self.heads[r.who].tissue.add(got);
            self.gained.add(got);
            self.doc_mol += doc;
            let (ta, o2) = uptake_dues(tan, no3, po4);
            self.due_ta += ta;
            self.due_o2 += o2;
        }
        shortfall.missed()
    }

    /// Which head stands where, to be asked with [`Self::beside`]. Heads may shrink and new ones may be added
    /// at the end of the list while it is in use.
    fn standing(&self) -> Standing {
        Standing {
            known: self.heads.len(),
            near: Nearby::new(self.heads.iter().map(|h| (h.anchor, h.foot_m()))),
        }
    }

    /// All heads that something within `off` (m) of `q` could touch, and some more.
    fn beside<'a>(
        &'a self,
        all: &Standing,
        q: [f32; 3],
        off: f32,
    ) -> impl Iterator<Item = &'a Head> {
        let old = all.near.around(q, off + BESIDE_M).into_iter();
        old.chain(all.known..self.heads.len())
            .map(|k| &self.heads[k])
    }

    fn has_room(&self, all: &Standing, q: [f32; 3], t: &Traits) -> bool {
        self.beside(all, q, 0.0)
            .all(|h| dist(h.anchor, q) >= 0.5 * t.spacing_m[0] + h.foot_m())
    }

    /// The heads that a polyp on any of the [`spots`] of patch `i` could touch, and some more.
    fn beside_patch(&self, all: &Standing, baked: &BakedAquascape, i: usize) -> Vec<&Head> {
        let off = baked.patches.area_m2[i].sqrt();
        self.beside(all, baked.patches.pos(i), off).collect()
    }

    /// Room for a polyp that packs, among the heads `beside` it, at `q` on ground that faces `n`: none, or
    /// how loosely it would lie against the two discs next to it (m, 0 = touching both, as in a honeycomb).
    fn fit(beside: &[&Head], q: [f32; 3], n: [f32; 3], t: &Traits) -> Option<f32> {
        let disc = disc_over(q, n, t);
        let mut near = [f32::MAX; 2];
        for h in beside {
            let other = h.traits();
            if !other.packs {
                if dist(h.anchor, q) < 0.5 * t.spacing_m[0] + h.foot_m() {
                    return None;
                }
                continue;
            }
            let d = dist(h.disc(), disc);
            // Feet can stand closer than discs, on a bump
            let apart = 0.5 * (t.spacing_m[0] + other.spacing_m[0]);
            if d < apart || dist(h.anchor, q) < 0.5 * apart {
                return None;
            }
            if d < near[0] {
                near = [d, near[0]];
            } else if d < near[1] {
                near[1] = d;
            }
        }
        // One without a second neighbour lies loose
        let gap = |d: f32| (d - t.spacing_m[0]).clamp(0.0, t.spacing_m[1]);
        Some(gap(near[0]) + gap(near[1]))
    }

    /// Heads on sand whose grains do not hold them in the current come to rest at the nearest place that will do.
    fn roll(&mut self, ground: &Ground) {
        for k in 0..self.heads.len() {
            let h = &mut self.heads[k];
            let t = h.traits();
            if !ground.is_sand(h.patch) {
                continue;
            }
            h.normal = off_sand(ground.sand, h.anchor[0], h.anchor[2]);
            if ground.holds(h.patch, t) {
                continue;
            }
            let h = &self.heads[k];
            let (from, standing) = (h.anchor, self.standing());
            let site = (0..ground.baked.patches.len())
                .filter(|&i| i != h.patch && ground.suits(i, t))
                .map(|i| (i, ground.place(i, h.seed)))
                .filter(|&(_, q)| self.has_room(&standing, q, t))
                .min_by(|a, b| dist(a.1, from).total_cmp(&dist(b.1, from)));
            if let Some((i, q)) = site {
                let h = &mut self.heads[k];
                (h.patch, h.anchor, h.normal) = (i, q, ground.facing(i));
            }
        }
    }

    /// Large heads divide where there is room next to them, and now and then lose a piece that
    /// takes hold somewhere else.
    fn spread(&mut self, ground: &Ground, days: f32) {
        let (baked, p) = (ground.baked, &ground.baked.patches);
        self.roll(ground);
        let standing = self.standing();
        for k in 0..self.heads.len() {
            let t = self.heads[k].traits();
            let full = (self.heads[k].polyps / t.divides_at[0]).min(1.0);
            let luck = self.heads[k].random();
            let loose = full >= 1.0 && luck < t.loose_per_day * days;
            let h = &self.heads[k];
            if !loose && (h.polyps < h.divides_at || 1.0 - luck > t.divides_per_day * days) {
                continue;
            }
            let (from, seed) = (h.anchor, h.rng);
            // A piece of a leather coral comes to stand at the edge of its shade
            let next_to = match t.form {
                Form::Leather(_) => {
                    let [near, far] = SHADE_EDGE;
                    (near * h.crown_m()).max(h.foot_m())..far * h.crown_m() + SHADE_EDGE_M
                }
                _ => t.spacing_m[0]..t.spacing_m[1],
            };
            let chance = |i: usize| unit_24(hash_u32(seed ^ i as u32));
            let good =
                |i: usize| ground.likes(i, t, choice::PLENTY_PAR_DAUGHTER) + ground.current(i, t);
            // Where a polyp that packs has room on patch `i`, no further from this one than `far`
            let disc = h.disc();
            let (corals, all) = (&*self, &standing);
            let packed = |i: usize, far: f32| {
                let n = ground.out(i);
                let beside = corals.beside_patch(all, baked, i);
                spots(baked, i, seed)
                    .filter(move |&q| dist(disc_over(q, n, t), disc) < far)
                    .filter_map(move |q| Some((Self::fit(&beside, q, n, t)?, q, n)))
            };
            let out = |i: usize| ground.facing(i);
            let site = if loose {
                // Wherever chance takes it: the first place that will do, in the order of its luck
                let mut order: Vec<_> = (0..p.len()).map(|i| (chance(i), i)).collect();
                order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
                (order.into_iter().map(|(_, i)| i))
                    .filter(|&i| ground.suits(i, t))
                    .find_map(|i| {
                        if t.packs {
                            return packed(i, f32::INFINITY).last().map(|(_, q, n)| (i, q, n));
                        }
                        let q = ground.place(i, seed);
                        self.has_room(&standing, q, t).then(|| (i, q, out(i)))
                    })
            } else if t.packs {
                let near = t.spacing_m[1] + PATCH_MARGIN_M;
                (ground.patches.around(from, near).into_iter())
                    .filter(|&i| dist(baked.patches.pos(i), from) < near && ground.suits(i, t))
                    .flat_map(|i| packed(i, t.spacing_m[1]).map(move |(gap, q, n)| (i, gap, q, n)))
                    // Snug against its neighbours, a little towards light and a good current
                    .map(|(i, gap, q, n)| {
                        let score = choice::PACKED_GOOD * good(i)
                            + choice::PACKED_CHANCE * chance(i)
                            - choice::GAP_PER_M * gap;
                        (score, (i, q, n))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, site)| site)
            } else {
                (ground.patches.around(from, next_to.end + loose::ASIDE_M))
                    .into_iter()
                    .map(|i| (i, ground.place(i, seed)))
                    .filter(|&(i, q)| {
                        next_to.contains(&dist(q, from))
                            && ground.suits(i, t)
                            && self.has_room(&standing, q, t)
                    })
                    // Close by, towards the light and a good current
                    .map(|(i, q)| {
                        let score = good(i) + choice::CHANCE * chance(i)
                            - choice::NEAR_PER_M * dist(q, from);
                        (score, (i, q, out(i)))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, site)| site)
            };
            let Some((i, q, n)) = site else {
                continue;
            };
            let h = &mut self.heads[k];
            let share = if loose {
                (t.piece / h.polyps).min(0.5)
            } else {
                t.daughter
            };
            let polyps = share * h.polyps;
            let tissue = h.tissue.scaled(share as f64);
            h.polyps -= polyps;
            h.tissue.take_off(tissue);
            h.random();
            let seed = hash_u32(h.rng ^ 0x7a3d_10c5);
            let mut young = settle(h.species, baked, i, h.founder, polyps, tissue, seed);
            (young.anchor, young.normal) = (q, n);
            young.symbionts = h.symbionts;
            young.beats = h.beats;
            self.heads.push(young);
            self.divisions += 1;
        }
    }

    /// Work out the shade the crowns cast, on each other and below, and what the stalks stand on.
    fn refresh(&mut self, baked: &BakedAquascape) {
        self.since_refresh_s = 0.0;
        self.revision = self.revision.wrapping_add(1);
        if self.heads.is_empty() {
            self.patch_light.clear();
            self.blocked.clear();
            self.cover_cm2 = None;
            return;
        }
        let crowns: Vec<([f32; 3], f32)> =
            self.heads.iter().map(|h| (h.top(), h.crown_m())).collect();
        let flat = Nearby::new(crowns.iter().map(|(q, r)| ([q[0], 0.0, q[2]], *r)));
        self.heads.par_iter_mut().enumerate().for_each(|(k, h)| {
            let (q, r) = crowns[k];
            // Those whose crowns overlap it, seen from above
            let over: f32 = (flat.around([q[0], 0.0, q[2]], r).into_iter())
                .filter(|&j| j != k)
                .map(|j| {
                    let (p, s) = crowns[j];
                    let aside = ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
                    crown_shade(r, s, aside, p[1] - q[1])
                })
                .sum();
            h.open = (-CROWN_DEPTH * over).exp();
        });
        let far = |h: &Head| match h.traits().form {
            Form::Leather(_) => LEATHER_REACH_M + h.crown_m() + h.stalk_m(),
            _ => SHADE_REACH_M,
        };
        let shades = Nearby::new(self.heads.iter().map(|h| (h.anchor, far(h))));
        let p = &baked.patches;
        (self.patch_light, self.blocked) = (0..p.len())
            .into_par_iter()
            .map(|i| {
                let q = baked.patches.pos(i);
                let mut depth = 0.0_f32;
                let mut hit = false;
                for k in shades.around(q, 0.0) {
                    let (h, (top, r)) = (&self.heads[k], crowns[k]);
                    let d = dist(h.anchor, q);
                    if d > far(h) {
                        continue;
                    }
                    hit |= d < h.stalk_radius_m() + STALK_MARGIN_M;
                    let aside = ((top[0] - q[0]).powi(2) + (top[2] - q[2]).powi(2)).sqrt();
                    if top[1] > q[1] - BELOW_CROWN_M {
                        depth += GROUND_DEPTH * (1.0 - (aside / r).powi(4)).max(0.0);
                    }
                }
                // Nothing grows under a foot, nor can a snail get there
                let light = if hit {
                    0.0
                } else {
                    (-depth.min(MOST_GROUND_DEPTH)).exp()
                };
                (light, hit)
            })
            .unzip();
        self.cover_cm2 = Some(self.covers(baked));
    }
}

/// Shade on a crown of radius `r` by one of radius `s`, `aside` and `over` it (m); 1 in full.
fn crown_shade(r: f32, s: f32, aside: f32, over: f32) -> f32 {
    let above = (over / SHADES_OVER_M + SHADES_LEVEL).clamp(0.0, 1.0);
    let wider = s / r;
    let share = if wider < 1.0 {
        wider * wider
    } else {
        wider.min(MOST_WIDER)
    };
    above * (1.0 - aside / (r + s)).max(0.0) * share
}

/// See [`MatCoralState::standing`].
struct Standing {
    known: usize,
    near: Nearby,
}

/// The species of [`Request::want`].
const ASKED: [usize; 4] = [SP_TAN, SP_NO3, SP_PO4, SP_DOC];

impl<'a> Ground<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        baked: &'a BakedAquascape,
        light: &'a LightFieldCache,
        flow: &'a FlowFieldCache,
        pumps: &'a [PumpConfig],
        macroalga: &'a MacroalgaState,
        sand: &'a SandSurface,
        corals: &'a [([f32; 3], f32)],
        glass: bool,
    ) -> Self {
        let n = baked.patches.len();
        Self {
            baked,
            light,
            flow,
            pumps,
            macroalga,
            sand,
            corals,
            corals_near: Nearby::new(corals.iter().copied()),
            glass,
            patches: Nearby::new((0..n).map(|i| (baked.patches.pos(i), 0.0))),
            free: vec![OnceCell::new(); n],
            out: vec![OnceCell::new(); n],
        }
    }

    /// Midday light (`umol/m^2/s`) for a crown over patch `i`.
    fn par(&self, i: usize) -> f32 {
        let (q, p) = (self.baked.patches.pos(i), &self.baked.patches);
        let n = [p.norm_x[i], p.norm_y[i] + 1.0, p.norm_z[i]];
        let n = normalize(n);
        let d = self.light.bulk_dims;
        let (x, y, z) =
            d.world_to_clamped_cell(std::array::from_fn(|k| q[k] + ground::LIGHT_M * n[k]));
        let c = d.idx(x, y, z);
        self.light.bulk_peak_par[c] * self.macroalga.canopy_light.get(c).unwrap_or(&1.0)
    }

    /// How good the light over patch `i` is for a species, 0 to 1: the more the better, `enough` being
    /// plenty, up to what it bears.
    fn likes(&self, i: usize, t: &Traits, enough: f32) -> f32 {
        let par = self.par(i);
        (par / enough).tanh() / (1.0 + (par / (choice::GLARE * t.glare_par)).powi(4))
    }

    /// How fast a species grows in the current over patch `i`, relative to its best.
    fn current(&self, i: usize, t: &Traits) -> f32 {
        let p = &self.baked.patches;
        let out = p.normal(i);
        t.current
            .growth(speed_over(self.flow, t, self.baked.patches.pos(i), out))
    }

    fn is_sand(&self, i: usize) -> bool {
        is_sand(self.baked, i)
    }

    /// `q` on patch `i`, at the height at which the sand lies now if it is one of sand.
    fn onto(&self, i: usize, q: [f32; 3]) -> [f32; 3] {
        if self.is_sand(i) {
            [q[0], self.sand.height_at(q[0], q[2]), q[2]]
        } else {
            q
        }
    }

    /// Where a head comes to stand on patch `i`: in its middle, but anywhere on sand.
    fn place(&self, i: usize, seed: u32) -> [f32; 3] {
        let mut q = self.baked.patches.pos(i);
        if self.is_sand(i) {
            for (k, axis) in [0, 2].into_iter().enumerate() {
                let roll = unit_24(hash_u32(seed ^ (2 * i + k) as u32));
                q[axis] += loose::ASIDE_M * (2.0 * roll - 1.0);
            }
        }
        self.onto(i, q)
    }

    /// Way off the ground on patch `i`.
    fn facing(&self, i: usize) -> [f32; 3] {
        if self.is_sand(i) {
            let [x, _, z] = self.baked.patches.pos(i);
            off_sand(self.sand, x, z)
        } else {
            self.baked.patches.normal(i)
        }
    }

    /// Whether the grains at the foot of a disc on sand patch `i` are heavy enough to hold it in the current.
    fn holds(&self, i: usize, t: &Traits) -> bool {
        let [x, _, z] = self.baked.patches.pos(i);
        let fines = self.sand.fines_at(x, z);
        let grain = fines * FINES_D_M + (1.0 - fines) * self.sand.d_coarse_m;
        let speed = speed_over(self.flow, t, self.place(i, 0), self.facing(i));
        speed < held_to(grain, self.sand.porosity, t.crown)
    }

    /// Ground with light and room for a head (other heads apart): rock, back glass, and for some species sand.
    fn suits(&self, i: usize, t: &Traits) -> bool {
        if self.is_sand(i) && !(t.on_sand && self.holds(i, t)) {
            return false;
        }
        self.par(i) > t.dim_par && *self.free[i].get_or_init(|| self.is_free(i))
    }

    /// Way out of the rock around patch `i`, over the bumps smaller than a polyp.
    fn out(&self, i: usize) -> [f32; 3] {
        if self.is_sand(i) {
            return self.facing(i);
        }
        *self.out[i].get_or_init(|| {
            let q = self.baked.patches.pos(i);
            smooth_normal(self.baked, q, self.patches.around(q, SMOOTH_OVER_M))
        })
    }

    /// Rock, sand or back glass with room for a head (other heads apart).
    fn is_free(&self, i: usize) -> bool {
        let (p, field) = (&self.baked.patches, &self.baked.field);
        let on = match PatchMaterial::from_u8(p.material[i]) {
            PatchMaterial::LiveRock => p.norm_y[i] > ground::OVERHANG,
            PatchMaterial::GlassBack => self.glass,
            PatchMaterial::SandTop => true,
            _ => false,
        };
        let q = self.baked.patches.pos(i);
        let tank = &field.tank;
        on && (self.is_sand(i) || q[1] > field.sand_height(q[0], q[2]) + ground::SAND_M)
            && q[1] < tank.water_surface_y - ground::SURFACE_M
            && q[0].min(tank.length_x - q[0]) > ground::SIDE_M
            && tank.depth_z - q[2] > ground::FRONT_M
            && self
                .pumps
                .iter()
                .all(|c| dist(c.position, q) > ground::PUMP_M)
            && self
                .macroalga
                .plants
                .iter()
                .all(|m| dist(m.anchor, q) > ground::SEAWEED_M)
            && !(self.macroalga.seaweeds).is_near(q, ground::TUFT_M)
            && !(self.corals_near.around(q, ground::CORAL_M).into_iter())
                .any(|k| touches(q, &self.corals[k]))
            && field.eval_rock_sdf([
                q[0] + ground::OFF_M * p.norm_x[i],
                q[1] + ground::OFF_M * p.norm_y[i] + ground::UP_M,
                q[2] + ground::OFF_M * p.norm_z[i],
            ]) > ground::FREE_M
    }
}

fn is_sand(baked: &BakedAquascape, i: usize) -> bool {
    baked.patches.material[i] == PatchMaterial::SandTop as u8
}

/// Way off the sand at a foot.
fn off_sand(sand: &SandSurface, x: f32, z: f32) -> [f32; 3] {
    let e = loose::SLOPE_OVER_M;
    normalize([
        sand.height_at(x - e, z) - sand.height_at(x + e, z),
        2.0 * e,
        sand.height_at(x, z - e) - sand.height_at(x, z + e),
    ])
}

/// Fastest water (m/s) in which a disc `crown` times as wide as its foot stays put on loose grains of this size
/// (m). It lies there by the weight of the layer of grains that its foot sticks to, against the drag on the disc.
fn held_to(grain_m: f32, porosity: f32, crown: f32) -> f32 {
    let weight_pa = (RHO_GRAIN - RHO_W) * G * (1.0 - porosity) * grain_m;
    (2.0 * weight_pa / (loose::DRAG * RHO_W)).sqrt() / crown
}

fn touches(q: [f32; 3], ball: &([f32; 3], f32)) -> bool {
    dist(q, ball.0) < ball.1 + ground::CORAL_M
}

/// Way the heads of a species point on ground that faces `n`.
fn axis_on(n: [f32; 3], t: &Traits) -> [f32; 3] {
    let [out, up] = match t.form {
        Form::Stalk => axis::STALK,
        Form::Crust if t.packs => axis::PACKED,
        Form::Crust => return n,
        Form::Disc => axis::DISC,
        Form::Leather(_) => axis::LEATHER,
    };
    normalize([out * n[0], out * n[1] + up, out * n[2]])
}

/// Speed of the water that a new head on ground at `q` that faces `n` would feel (m/s).
pub(crate) fn speed_over(flow: &FlowFieldCache, t: &Traits, q: [f32; 3], n: [f32; 3]) -> f32 {
    let Form::Leather(kind) = t.form else {
        return speed_at(flow, q, n);
    };
    let (a, l) = (
        axis_on(n, t),
        t.stalk_m + kind.rise_m(t.crown * t.stalk_radius_m),
    );
    speed_at(flow, std::array::from_fn(|k| q[k] + l * a[k]), a)
}

fn disc_over(q: [f32; 3], n: [f32; 3], t: &Traits) -> [f32; 3] {
    let a = axis_on(n, t);
    std::array::from_fn(|k| q[k] + t.lift_m * a[k])
}

/// Bumps up to about this size do not turn a polyp (m).
const SMOOTH_OVER_M: f32 = 0.014;

/// Way out of the rock around `q`, over the bumps smaller than a polyp. `near` holds, in order, at least all
/// patches within [`SMOOTH_OVER_M`].
fn smooth_normal(
    baked: &BakedAquascape,
    q: [f32; 3],
    near: impl IntoIterator<Item = usize>,
) -> [f32; 3] {
    let p = &baked.patches;
    let mut n = [0.0, 1e-6, 0.0];
    for i in near {
        let w = 1.0 - dist(baked.patches.pos(i), q) / SMOOTH_OVER_M;
        if w > 0.0 {
            let w = w * p.area_m2[i];
            n = [
                n[0] + w * p.norm_x[i],
                n[1] + w * p.norm_y[i],
                n[2] + w * p.norm_z[i],
            ];
        }
    }
    normalize(n)
}

/// Where on patch `i` a polyp that packs may stand.
fn spots<'a>(
    baked: &'a BakedAquascape,
    i: usize,
    seed: u32,
) -> impl Iterator<Item = [f32; 3]> + 'a {
    let p = &baked.patches;
    let n = p.normal(i);
    let middle = baked.patches.pos(i);
    let half = 0.5 * p.area_m2[i].sqrt();
    let rock = p.material[i] == PatchMaterial::LiveRock as u8;
    (0..SPOTS).map(move |k: u32| {
        if k == 0 {
            return middle;
        }
        // Aside within the patch, and back onto the rock
        let off: [f32; 3] = std::array::from_fn(|a| {
            let h = hash_u32(seed ^ (i as u32 * 3 * SPOTS + k * 3 + a as u32));
            half * (2.0 * unit_24(h) - 1.0)
        });
        let up: f32 = (0..3).map(|a| off[a] * n[a]).sum();
        let mut q: [f32; 3] = std::array::from_fn(|a| middle[a] + off[a] - up * n[a]);
        for _ in 0..if rock { ONTO_ROCK_ROUNDS } else { 0 } {
            let d = (ONTO_ROCK * baked.field.eval_rock_sdf(q)).clamp(-ONTO_ROCK_M, ONTO_ROCK_M);
            q = std::array::from_fn(|a| q[a] - d * n[a]);
        }
        q
    })
}

fn settle(
    species: MatSpecies,
    baked: &BakedAquascape,
    i: usize,
    founder: u8,
    polyps: f32,
    tissue: Cnp,
    seed: u32,
) -> Head {
    let p = &baked.patches;
    let t = species.traits();
    let mut h = Head {
        species,
        seed,
        founder,
        anchor: baked.patches.pos(i),
        normal: p.normal(i),
        patch: i,
        polyps,
        tissue,
        symbionts: 1.0,
        beats: t.pulse.map_or(0.0, |p| p.beats_per_min),
        open: 1.0,
        divides_at: 0.0,
        rng: hash_u32(seed ^ 0x6d2b_79f5),
    };
    h.divides_at = t.divides_at[0] + (t.divides_at[1] - t.divides_at[0]) * h.random();
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_crowns_shade_a_large_one_by_their_area() {
        let (cap, polyp, higher) = (0.10, 0.005, 0.15);
        // 200 polyps together cover half of the cap, half way to its edge
        let shade = 200.0 * crown_shade(cap, polyp, 0.5 * cap, higher);
        assert!((0.2..0.5).contains(&shade), "{shade}");
        assert_eq!(crown_shade(cap, cap, 0.0, higher), 1.0);
        assert_eq!(crown_shade(polyp, cap, 0.0, higher), MOST_WIDER);
        assert_eq!(crown_shade(cap, polyp, 0.0, -higher), 0.0);
    }
}
