//! *Sargassum ilicifolium*: a leafy brown reef macroalga that stands up on gas floats, grows from a
//! holdfast on the rock towards the surface and sways in the current. Urchins eat it
//! ([`MacroalgaState::browse`]).
//!
//! A plant is a set of primary branches ([`Branch`]) with a common store of carbon, nitrogen and
//! phosphorus. Every step it
//! - photosynthesizes along its branches in the light left over by the leaves above them,
//! - takes ammonium, nitrate and phosphate out of the water cells it reaches, limited by its
//!   uptake kinetics and by the boundary layer on its leaves,
//! - turns stored carbon into new tissue as fast as its nitrogen and phosphorus contents allow,
//! - sheds old leaves, which rot in the tank and give everything back.
//!
//! It persists in two ways. The holdfast is too tough to eat and sprouts again when the branches
//! are gone (Loffler & Hoey 2018, 2019: 1 holdfast of 53 lost in 24 days of herbivory). Grown
//! plants also shed embryos, nearly all of which land within a hand's breadth of the parent
//! (Kendrick & Walker 1995: ~98% within 1 m); one that lands on open, lit rock grows into a new
//! plant, until the reef carries about as many holdfasts as a natural bed.
//!
//! Carbon, nitrogen and phosphorus are conserved exactly: the plant is only credited with what the
//! water really gave up ([`MacroalgaState::settle`]).
//!
//! Main source: Schaffelke & Klumpp 1998 (MEPS 164:199-211), *S. baccularia* of the inshore Great
//! Barrier Reef: ammonium and phosphate kinetics, critical and subsistence tissue contents, growth
//! rates. Shape: Dixon & Huisman's *S. ilicifolium* (Florabase). Constants marked "assumed" have no
//! measurement behind them.

use reef_kernels::chem::{SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::rates::{best_at, q10_from};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::sargassum::leaf_density;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::chemistry::BulkChemState;
use crate::config::{LightFixtureConfig, PumpConfig};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::matter::Cnp;
use crate::random::{roll, unit_16};
use crate::rockwork::Moves;
use crate::seaweed::{Grazer, Ground, SeaweedSpecies, SeaweedState, Waters, N_SEAWEEDS};
use crate::vec3::dist;

/// Structural carbon (`mol/g` dry): 28% of dry mass.
const C_PER_G: f32 = 0.28 / molar_mass::C;
/// Tissue nitrogen (`mol/g` dry structure): no growth below, growth no longer limited above, and
/// full. 0.6, 0.86 and 2.5% of dry mass.
const QN: [f32; 3] = [
    0.0060 / molar_mass::N,
    0.0086 / molar_mass::N,
    0.025 / molar_mass::N,
];
/// Tissue phosphorus, the same three points: 0.06, 0.09 and 0.22% of dry mass.
const QP: [f32; 3] = [
    0.0006 / molar_mass::P,
    0.0009 / molar_mass::P,
    0.0022 / molar_mass::P,
];

/// Fastest nitrogen uptake (`mol/g/s`) and half-saturation (`mol/m^3`), measured on ammonium.
/// Nitrate is given the same values, as in the source's own nutrient budget.
const VMAX_N: f32 = 13.02e-6 / SECONDS_PER_HOUR;
const KS_N: f32 = 4.81e-3;
const VMAX_P: f32 = 0.43e-6 / SECONDS_PER_HOUR;
const KS_P: f32 = 0.26e-3;

/// Light-saturated gross photosynthesis at the best temperature (`mol C/g/s`), ~8.6 mg O2/g dry/h.
const PMAX: f32 = 270.0e-6 / SECONDS_PER_HOUR;
/// Light where photosynthesis starts to saturate (`umol/m^2/s`); it is full at about 300.
const IK: f32 = 110.0;
/// Respiration at 25 C (`mol C/g/s`), ~1 mg O2/g dry/h.
const RESP: f32 = 30.0e-6 / SECONDS_PER_HOUR;
const RESP_AT_C: f32 = 25.0;
const RESP_Q10: f32 = 2.0;
/// Growth, uptake and photosynthesis are best at this temperature, and down to `exp(-1)` this far from it (C).
const BEST_C: f32 = 27.5;
const WARMTH_WIDTH_C: f32 = 7.0;
/// Photosynthesis of tissue without nitrogen to spare, relative to replete tissue, and what nitrogen adds
/// (assumed).
const PMAX_POOR: f32 = 0.4;
const PMAX_BY_N: f32 = 0.6;
/// Inorganic carbon (`mol/m^3`) that half satisfies it (assumed), and the factor that makes `PMAX` hold in seawater
/// with 2 of it.
const HALF_DIC: f32 = 0.3;
const DIC_NORM: f32 = 1.15;
/// Diffusion of ammonium or nitrate, and of phosphate, in seawater (`m^2/s`).
pub(crate) const DIFFUSIVITY_N: f32 = 1.8e-9;
pub(crate) const DIFFUSIVITY_P: f32 = 0.8e-9;
/// Speed (m/s) that leaves feel at least, as they sway.
const LEAST_SPEED_M_S: f32 = 0.002;
/// Share of that respiration kept by leaves in deep shade (assumed; shade-grown tissue respires less).
const SHADE_RESP: f32 = 0.5;
/// Fraction of photosynthesis leaking out as dissolved organic carbon even when growth keeps up.
const DOC_LEAK: f32 = 0.10;
/// Fastest growth (`1/day`) of nutrient-replete tissue (field maximum ~3%/day net of losses).
const MU_MAX: f32 = 0.055;
/// Carbohydrate store relative to structural carbon: growth slows below the first, and what is
/// fixed above the second leaks out as dissolved organic carbon. Assumed.
const RESERVE_HALF: f32 = 0.03;
const RESERVE_MAX: f32 = 0.25;
/// Leaf turnover (`1/day`), assumed: a leaf lives about four months; faster when starved.
const SHED: f32 = 0.008;
const SHED_STARVED: f32 = 0.03;
/// Breakdown of shed leaves (`1/day`) and the part of their carbon that dissolves on the way.
const LITTER_DECAY: f32 = 0.03;
const LITTER_DOC: f32 = 0.35;

/// One-sided leaf area per dry mass (`m^2/g`) and canopy extinction per unit leaf area index.
pub const LEAF_AREA_M2_PER_G: f32 = 0.011;
const CANOPY_K: f32 = 0.5;
/// Leaf length for the boundary layer on it (m).
const LEAF_LEN_M: f32 = 0.03;
/// Dry mass of the carbohydrate store per mole of carbon (`g`): that of sugar, CH2O.
const STORE_G_PER_MOL_C: f32 = 30.0;

/// Dry mass of a branch of length `L` cm: `0.035 L (1 + L/20)`, i.e. the source's 0.23 g fresh/cm
/// (15% dry) for short shoots, bushier as side branches fill in.
pub const BRANCH_G_PER_CM: f32 = 0.035;
pub const BUSHY_LEN_CM: f32 = 20.0;
pub const MAX_BRANCHES: usize = 12;
/// A branch no longer lengthens beyond this (m); it only gets bushier.
const MAX_BRANCH_M: f32 = 0.60;
/// Plants the tank can hold at once.
pub const MAX_PLANTS: usize = 8;

/// Holdfast mass relative to the branches it was built for (assumed), and the share of growth it
/// gets until it is that large.
const HOLDFAST_RATIO: f32 = 0.08;
const HOLDFAST_SHARE: f32 = 0.12;
/// Below this mass (`g`) a holdfast is still soft: a grazer takes the whole plant.
const TOUGH_HOLDFAST_G: f32 = 0.015;
/// A stripped holdfast turns this share of itself into sprouts per day (assumed), and dies off at
/// this rate: 70% of bare holdfasts were gone after four months (Loffler 2019).
const RESPROUT: f32 = 0.03;
const HOLDFAST_LOSS: f32 = 0.010;
/// Branches lighter than this share of the holdfast count as stripped.
const STRIPPED: f32 = 1.5;
/// A plant with a soft holdfast is gone when a bite leaves less than this share of its leaves.
const TORN_OFF: f32 = 0.15;
/// Lightest plant that lives on (`g`).
const LEAST_PLANT_G: f32 = 0.004;
/// Lightest and heaviest plant to put in, and the usual one (`g` dry).
const START_G: [f32; 2] = [0.02, 20.0];
const DEFAULT_START_G: f32 = 0.25;
/// Carbohydrate store of a young plant, relative to its structural carbon.
const YOUNG_RESERVE: f32 = 0.10;

/// How a plant shares growth among its branches (assumed).
mod shoots {
    /// Growth of a tip in the dark, on what the others make, against 1 in full light.
    pub const IN_DARK: f32 = 0.2;
    /// Growth goes with this power of the mass: young branches catch up with their elders.
    pub const BY_MASS: f32 = 0.8;
    /// A new branch starts with this share of the others, at most so much (`g`).
    pub const NEW: f32 = 0.06;
    pub const NEW_MOST_G: f32 = 0.04;
    /// Stems do not shrink when leaves fall, unless less than this share is left.
    pub const SHRINKS: f32 = 0.8;
    /// Branches of a plant: so many, and so many more times the square root of its mass (`g`).
    pub const FEWEST: f32 = 2.0;
    pub const PER_ROOT_G: f32 = 2.2;
    /// How much lighter the last of several new ones is than the first.
    pub const UNEVEN: f32 = 0.25;
    /// Turn from one to the next around the stem.
    pub use reef_procgen::proc_mesh::GOLDEN_ANGLE;
    /// They differ in direction (rad), lean (rad) and vigour: the least, and what chance adds.
    pub const TURN_RANGE: f32 = 0.5;
    pub const LEAN: [f32; 2] = [0.25, 0.55];
    pub const VIGOUR: [f32; 2] = [0.75, 0.5];
}

/// A plant is fertile from this mass (`g`) on. Assumed, as is the share of growth spent on
/// receptacles; spent receptacles and dead embryos rot like shed leaves.
const FERTILE_G: f32 = 3.0;
const FERTILE_SHARE: f32 = 0.05;
/// It also has to be fed this well (0 to 1).
const FERTILE_FED: f32 = 0.3;
/// Embryos that get as far as gripping something, per fertile plant and day. Assumed: with ~8% of
/// the ground around a plant fit for them, a new plant every month and a half. Cleared plots in the
/// field refilled at ~0.005 per plant and day (Loffler 2019), but there most embryos wash away.
const SETTLE_PER_DAY: f32 = 0.30;
/// How fast stems eaten bare low down bear leaves there again (1/day, assumed: slow, it is shady).
const NEW_LOW_LEAVES: f32 = 0.015;
/// Decay length of the settling pattern (m): 96% within 25 cm of the parent.
const DISPERSAL_M: f32 = 0.05;
/// Dry mass of a new plant when it first shows (`g`).
const RECRUIT_G: f32 = 0.02;
/// Holdfasts per m^2 of a full bed (27-38 measured, Loffler 2019), counted within `CROWD_M`.
const FULL_BED: f32 = 35.0;
const CROWD_M: f32 = 0.15;
/// Spacing of the points of a branch path (m).
pub const PATH_STEP_M: f32 = 0.01;
/// How far under the surface a branch turns and trails along it (m).
const SURFACE_GAP_M: f32 = 0.008;

/// The path of a branch, by eye.
mod course {
    /// Distance to the glass at which it turns along it (m).
    pub const GLASS_M: f32 = 0.02;
    /// The floats pull it upright: this much of its lean is left far up, and the rest fades over this length (m).
    pub const LEAN_LEFT: f32 = 0.25;
    pub const LEAN_FADES: f32 = 0.75;
    pub const LEAN_FADES_M: f32 = 0.10;
    /// It is wavy: by this angle (rad), once around in this many metres times 2 pi.
    pub const WAVE: f32 = 0.10;
    pub const WAVE_M: f32 = 0.045;
    /// Within this distance of the surface it bends over (m).
    pub const BENDS_M: f32 = 0.04;
    /// It leaves the rock along its normal, over this length (m).
    pub const LEAVES_ROCK_M: f32 = 0.012;
    /// Beyond this length it keeps this far off the rock (m), turning away this strongly.
    pub const FREE_AFTER_M: f32 = 0.015;
    pub const SHY_M: f32 = 0.012;
    pub const OFF_ROCK: f32 = 1.5;
}

/// Ground where a plant can stand: height over the sand (m), and steps in which the water above is checked for
/// rock (m).
const SAND_M: f32 = 0.01;
const LOOK_STEP_M: f32 = 0.015;
/// Embryos: ground as level as this (y of its normal), with this much water above it, and free of rock by this
/// much (m).
/// Room that it needs beside another seaweed (m, assumed).
const BESIDE_TUFT_M: f32 = 0.015;
const EMBRYO_LEVEL: f32 = 0.2;
const EMBRYO_HEADROOM_M: f32 = 0.06;
const EMBRYO_FREE_M: f32 = 0.006;

/// Where the first plant is put. How places compare: light on it counts up to 1.
mod site {
    pub const LEVEL: f32 = 0.6;
    /// Distance to the glass, the surface, the pumps, and of the rock from the water above it (m).
    pub const GLASS_M: f32 = 0.08;
    pub const SURFACE_M: f32 = 0.08;
    pub const PUMP_M: f32 = 0.10;
    pub const FREE_M: f32 = 0.018;
    /// Water above it, up to this height (m).
    pub const HEIGHT: f32 = 0.8;
    pub const HEIGHT_M: f32 = 0.22;
    /// Each m/s of current beyond this (m/s).
    pub const TOO_FAST: f32 = 2.0;
    pub const FAST_M_S: f32 = 0.15;
    pub const UPRIGHT: f32 = 0.2;
    /// In front of the rest of the reef rather than hidden behind it.
    pub const FRONT: f32 = 0.3;
}
/// A cell with less water than this is taken for rock.
const OPEN_CELL_FRAC: f32 = 0.05;

const PLANT_SPECIES: [usize; 7] = [SP_O2, SP_DIC, SP_TA, SP_TAN, SP_NO3, SP_PO4, SP_DOC];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MacroalgaConfig {
    /// Keep *Sargassum ilicifolium* in the tank.
    pub sargassum: bool,
    /// Dry mass of the young plant that is put in (`g`).
    pub start_dry_g: f32,
    /// Pieces of each of [`SeaweedSpecies::ALL`] that are put in.
    pub seaweeds: [usize; N_SEAWEEDS],
}

impl Default for MacroalgaConfig {
    fn default() -> Self {
        Self {
            sargassum: true,
            start_dry_g: DEFAULT_START_G,
            seaweeds: [0; N_SEAWEEDS],
        }
    }
}

/// One primary branch, growing at its tip and bearing leaves, floats and side branches.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Branch {
    /// Individual variation (leaf shapes, vigour, direction).
    pub seed: u32,
    /// Compass direction it leans to (rad) and how far from upright it leaves the holdfast (rad).
    pub azimuth: f32,
    pub lean: f32,
    /// Growth relative to its sisters.
    pub vigour: f32,
    /// Structural dry mass (`g`).
    pub mass_g: f32,
    pub length_m: f32,
    /// Up to this distance from the holdfast the leaves have been eaten (m).
    pub bare_m: f32,
    /// Undisturbed centreline from the holdfast to the tip, points `PATH_STEP_M` apart.
    pub path: Vec<[f32; 3]>,
}

impl Branch {
    fn structural_length(mass_g: f32) -> f32 {
        // Solve 0.035 L (1 + L/20) = m for L (cm)
        let b = BUSHY_LEN_CM;
        let l = 0.5 * (-b + (b * b + 4.0 * b * mass_g.max(0.0) / BRANCH_G_PER_CM).sqrt());
        (l * 0.01).min(MAX_BRANCH_M)
    }

    /// Share of the branch's leaves within `reach` of `at`.
    fn share_within(&self, at: [f32; 3], reach: f32) -> f32 {
        let near = |q: &&[f32; 3]| dist(**q, at) < reach;
        if !self.path.iter().any(|q| near(&q)) {
            return 0.0;
        }
        self.path
            .iter()
            .zip(self.leaf_weights())
            .filter(|(q, _)| near(q))
            .map(|(_, w)| w)
            .sum()
    }

    /// Lose `share` of the leaves from the lowest up.
    fn strip(&mut self, share: f32) {
        let step = self.length_m / (self.path.len() - 1).max(1) as f32;
        let mut left = share;
        for (i, w) in self.leaf_weights().into_iter().enumerate() {
            if left <= 0.0 {
                break;
            }
            // The stretch of stem this point of the path stands for, as far as it is still leafy
            let end = (i as f32 + 0.5) * step;
            if w > 0.0 && self.bare_m < end {
                let from = self.bare_m.max(end - step);
                self.bare_m = from + (left / w).min(1.0) * (end - from);
            }
            left -= w;
        }
    }

    /// Share of the branch's leaves at each point of its path (sums to 1): lower down, where they
    /// are old and shaded, many have fallen.
    fn leaf_weights(&self) -> Vec<f32> {
        let n = self.path.len();
        let raw: Vec<f32> = (0..n)
            .map(|i| {
                let from_base = i as f32 / (n - 1).max(1) as f32;
                let step = self.length_m / (n - 1).max(1) as f32;
                let eaten = ((self.bare_m - from_base * self.length_m) / step.max(1e-6) + 0.5)
                    .clamp(0.0, 1.0);
                // The growing tip always carries some
                let left = if i + 1 == n { 1.0 } else { 1.0 - eaten };
                leaf_density(self.length_m * (1.0 - from_base)) * left
            })
            .collect();
        let sum: f32 = raw.iter().sum();
        raw.iter().map(|w| w / sum).collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sargassum {
    pub seed: u32,
    /// Holdfast position and the rock's outward normal there.
    pub anchor: [f32; 3],
    pub normal: [f32; 3],
    pub branches: Vec<Branch>,
    /// Structural dry mass of the holdfast (`g`).
    pub holdfast_g: f32,
    /// Stored carbohydrate (`mol C`).
    pub reserve_c_mol: f64,
    /// Nitrogen and phosphorus in the whole plant (`mol`).
    pub n_mol: f64,
    pub p_mol: f64,
    /// Net growth over the last day or so (`1/day`).
    pub growth_per_day: f32,
}

impl Sargassum {
    /// Structural dry mass (`g`) of the branches, without the carbohydrate store.
    pub fn structural_g(&self) -> f32 {
        self.branches.iter().map(|b| b.mass_g).sum()
    }

    /// Structural dry mass (`g`) of branches and holdfast.
    pub fn tissue_g(&self) -> f32 {
        self.structural_g() + self.holdfast_g
    }

    /// Dry mass (`g`) with the carbohydrate store.
    pub fn dry_g(&self) -> f32 {
        self.tissue_g() + self.reserve_c_mol as f32 * STORE_G_PER_MOL_C
    }

    /// Longest branch (m).
    pub fn length_m(&self) -> f32 {
        self.branches.iter().fold(0.0, |m, b| m.max(b.length_m))
    }

    /// Nutrient status `0..1` (1 = growth not limited): drives colour as well as growth.
    pub fn nutrient_status(&self) -> f32 {
        let s = self.tissue_g().max(1e-9);
        quota_limit(self.n_mol as f32 / s, QN).min(quota_limit(self.p_mol as f32 / s, QP))
    }

    fn content(&self) -> Cnp {
        Cnp {
            c: (self.tissue_g() * C_PER_G) as f64 + self.reserve_c_mol,
            n: self.n_mol,
            p: self.p_mol,
        }
    }
}

/// What the plant asked of the water in the current step, per water cell it occupies.
#[derive(Clone, Copy, Debug)]
struct CellShare {
    plant: usize,
    bulk: usize,
    /// Share of all plants' leaves that this plant has in this cell.
    frac: f32,
    /// Requested uptake: carbon (net of respiration), ammonium, nitrate, phosphate (`mol`).
    c: f32,
    nh4: f32,
    no3: f32,
    po4: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MacroalgaState {
    pub plants: Vec<Sargassum>,
    /// Shed leaves rotting in the tank (`mol`), and where they lie (bulk cell).
    pub litter: Cnp,
    litter_cell: u32,
    /// Carbon, nitrogen and phosphorus taken out of the tank with removed plants, and brought in
    /// with planted ones (`mol`).
    pub exported: Cnp,
    pub imported: Cnp,
    /// Moles per species still to be given to the water (settled after the last transport step).
    due_mol: Vec<f64>,
    rng: u32,
    /// New plants that settled from embryos, and plants that died, since the start.
    pub settled: u32,
    pub died: u32,
    /// Light passing the canopy, per bulk cell (1 = unshaded). Empty = no shade.
    pub canopy_light: Vec<f32>,
    /// All others than the *Sargassum* (saved on their own, see [`crate::snapshot`]).
    #[serde(skip)]
    pub seaweeds: SeaweedState,
    #[serde(skip)]
    pending: Vec<CellShare>,
    #[serde(skip)]
    pending_gross_c: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MacroalgaTelemetry {
    pub plants: usize,
    pub dry_g: f32,
    pub length_cm: f32,
    pub branches: usize,
    /// Tissue nitrogen and phosphorus (% of dry mass).
    pub n_pct: f32,
    pub p_pct: f32,
    /// Net growth (%/day).
    pub growth_pct_day: f32,
}

/// Growth limitation by one nutrient: 0 at the subsistence content, 1 from the critical one.
pub(crate) fn quota_limit(q: f32, [sub, crit, _]: [f32; 3]) -> f32 {
    ((q - sub) / (crit - sub)).clamp(0.0, 1.0)
}

/// Uptake slows as the tissue fills up.
pub(crate) fn room(q: f32, [sub, _, max]: [f32; 3]) -> f32 {
    ((max - q) / (max - sub)).clamp(0.0, 1.0)
}

/// Uptake (`mol/g/s`) from bulk concentration `c` through the boundary layer of leaves, which lets
/// `through` pass one of their two faces (transfer velocity times leaf area, `m^3/g/s`): the flux
/// through the layer equals Michaelis-Menten uptake at the surface.
pub(crate) fn uptake(vmax: f32, ks: f32, c: f32, through: f32) -> f32 {
    let g = (2.0 * through) as f64;
    let (v, ks, c) = (vmax as f64, ks as f64, c.max(0.0) as f64);
    if v <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    // J^2 - (g(c + ks) + v) J + g c v = 0, smaller root
    let b = g * (c + ks) + v;
    let disc = (b * b - 4.0 * g * c * v).max(0.0).sqrt();
    (2.0 * g * c * v / (b + disc)) as f32
}

/// Boundary-layer transfer velocity (m/s) over a leaf of length `leaf_m` (laminar flat plate).
pub(crate) fn leaf_transfer(speed_ms: f32, diffusivity: f32, leaf_m: f32) -> f32 {
    /// Viscosity of warm seawater (`m^2/s`), and the factor of a laminar flat plate.
    const NU: f32 = 0.95e-6;
    const LAMINAR_PLATE: f32 = 0.664;
    let re = speed_ms.max(LEAST_SPEED_M_S) * leaf_m / NU;
    LAMINAR_PLATE * re.sqrt() * (NU / diffusivity).cbrt() * diffusivity / leaf_m
}

fn unit(seed: u32, k: u32) -> f32 {
    unit_16(hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)))
}

impl MacroalgaState {
    pub fn new(
        cfg: &MacroalgaConfig,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        seed: u64,
    ) -> Self {
        let mut s = Self::default();
        if cfg.sargassum {
            s.plant_sargassum(cfg, baked, light, flow, pumps, seed);
        }
        s
    }

    /// Put a young plant on the rock (does nothing if there is one, or no place for it).
    pub fn plant_sargassum(
        &mut self,
        cfg: &MacroalgaConfig,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        seed: u64,
    ) {
        if !self.plants.is_empty() {
            return;
        }
        let Some(site) = choose_site(baked, light, flow, pumps) else {
            return;
        };
        let p = &baked.patches;
        let seed = hash_u32(seed as u32 ^ 0x5a26_a550);
        let mass = cfg.start_dry_g.clamp(START_G[0], START_G[1]);
        self.rng = hash_u32(seed ^ 0x71c9_2e35);
        let plant = young_plant(baked, site, seed, mass);
        self.imported.add(plant.content());
        self.litter_cell = p.bulk_cell_idx[site];
        self.plants.push(plant);
        self.refresh_canopy(light);
    }

    /// The rocks were moved: each plant goes with the one it holds on to, or is gone if that was taken
    /// out or its holdfast is buried now.
    pub(crate) fn rearranged(&mut self, moves: &Moves, light: &LightFieldCache) {
        let exported = &mut self.exported;
        let mut litter_cell = None;
        self.plants.retain_mut(|plant| {
            let was = moves.holding(plant.anchor);
            let Some(i) = moves.spot(was) else {
                exported.add(plant.content());
                return false;
            };
            litter_cell.get_or_insert(moves.new.patches.bulk_cell_idx[i]);
            plant.anchor = moves.point(was, plant.anchor);
            plant.normal = moves.direction(was, plant.normal);
            // They find their way up around the rocks as these lie now
            for b in &mut plant.branches {
                b.path.clear();
            }
            plant.refresh_shape(moves.new);
            true
        });
        if let Some(cell) = litter_cell {
            self.litter_cell = cell;
        }
        self.seaweeds.rearranged(moves);
        self.refresh_canopy(light);
    }

    /// Take all plants out of the tank, with everything they hold.
    pub fn remove_sargassum(&mut self, light: &LightFieldCache) {
        for plant in self.plants.drain(..) {
            self.exported.add(plant.content());
        }
        self.pending.clear();
        self.refresh_canopy(light);
    }

    /// Put pieces of a seaweed in, or take the largest out with all that has grown from them, until
    /// there are `count`. `open` is how far each patch is open to them.
    #[allow(clippy::too_many_arguments)]
    pub fn set_seaweed(
        &mut self,
        species: SeaweedSpecies,
        count: usize,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        pumps: &[PumpConfig],
        open: &[f32],
        seed: u64,
    ) {
        let anchors = self.anchors();
        let ground = Ground {
            baked,
            light,
            canopy: &self.canopy_light,
            pumps,
            open,
            sargassum: &anchors,
        };
        let [came, went] = self.seaweeds.set_count(species, count, &ground, seed);
        self.imported.add(came);
        self.exported.add(went);
        self.refresh_canopy(light);
    }

    fn anchors(&self) -> Vec<[f32; 3]> {
        self.plants.iter().map(|p| p.anchor).collect()
    }

    /// Whether the foot of a *Sargassum* is within `reach` of `at`, or that of another seaweed.
    pub(crate) fn is_near(&self, at: [f32; 3], reach: f32) -> bool {
        self.plants.iter().any(|p| dist(p.anchor, at) < reach) || self.seaweeds.is_near(at, reach)
    }

    /// Carbon, nitrogen and phosphorus the plants and their litter hold, or still owe the water.
    pub fn total(&self) -> Cnp {
        let mut t = self.seaweeds.total();
        for p in &self.plants {
            t.add(p.content());
        }
        let due = |sp: usize| self.due_mol.get(sp).copied().unwrap_or(0.0);
        t.c += self.litter.c + due(SP_DIC) + due(SP_DOC);
        t.n += self.litter.n + due(SP_TAN) + due(SP_NO3);
        t.p += self.litter.p + due(SP_PO4);
        t
    }

    pub fn telemetry(&self) -> MacroalgaTelemetry {
        if self.plants.is_empty() {
            return MacroalgaTelemetry::default();
        }
        let sum = |f: &dyn Fn(&Sargassum) -> f32| self.plants.iter().map(f).sum::<f32>();
        let dry = sum(&|p| p.dry_g()).max(1e-9);
        MacroalgaTelemetry {
            plants: self.plants.len(),
            dry_g: dry,
            length_cm: self.plants.iter().fold(0.0, |m, p| p.length_m().max(m)) * 100.0,
            branches: self.plants.iter().map(|p| p.branches.len()).sum(),
            n_pct: sum(&|p| p.n_mol as f32) * molar_mass::N / dry * 100.0,
            p_pct: sum(&|p| p.p_mol as f32) * molar_mass::P / dry * 100.0,
            growth_pct_day: sum(&|p| p.growth_per_day * p.dry_g()) / dry * 100.0,
        }
    }

    /// Dry mass (`g`) of the leaves a grazer at `at` can get hold of within `reach` (m).
    pub fn leaves_within(&self, at: [f32; 3], reach: f32) -> f32 {
        self.plants.iter().map(|p| p.leaves_within(at, reach)).sum()
    }

    /// The same for all that `grazer` eats, each kind counted as far as it is liked.
    pub(crate) fn food_within(&self, at: [f32; 3], reach: f32, grazer: Grazer) -> f32 {
        self.leaves_within(at, reach) + self.seaweeds.food_within(at, reach, grazer)
    }

    /// `grazer` at `at` bites off up to `max_g` (dry) of the leaves within `reach`. Returns what
    /// it swallowed.
    pub fn browse(
        &mut self,
        at: [f32; 3],
        reach: f32,
        max_g: f32,
        grazer: Grazer,
        baked: &BakedAquascape,
        light: &LightFieldCache,
    ) -> Cnp {
        let near = self.food_within(at, reach, grazer);
        if near <= 0.0 || max_g <= 0.0 {
            return Cnp::default();
        }
        let take = (max_g / near).min(1.0);
        let mut eaten = self.seaweeds.browse(at, reach, take, grazer);
        let mut reshaped = false;
        for p in &mut self.plants {
            let share = p.leaves_within(at, reach) * take;
            if share > 0.0 {
                eaten.add(p.bite(at, reach, take));
                reshaped |= p.refresh_shape(baked);
            }
        }
        // One eaten whole stays listed until `settle`, which still has its uptake to book
        if reshaped {
            self.refresh_canopy(light);
        }
        eaten
    }

    /// Ammonium, nitrate and phosphate the plants asked of water cell `bulk` this step (`mol`).
    pub(crate) fn asked_of(&self, bulk: usize) -> [f32; 3] {
        let (a, b) = (self.sargassum_asked(bulk), self.seaweeds.asked_of(bulk));
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }

    /// The same of the *Sargassum* alone, and carbon.
    fn sargassum_asked(&self, bulk: usize) -> [f32; 4] {
        (self.pending.iter().filter(|c| c.bulk == bulk)).fold([0.0; 4], |a, c| {
            [
                a[0] + c.nh4,
                a[1] + c.no3,
                a[2] + c.po4,
                a[3] + c.c.max(0.0),
            ]
        })
    }

    /// Add organic matter (feces, a dead animal) to what rots on the ground.
    pub fn add_litter(&mut self, m: Cnp, cell: u32) {
        self.litter.add(m);
        self.litter_cell = cell;
    }

    /// The benthic light field under the plant's canopy, or `None` when nothing is shaded.
    pub fn shaded_light(
        &self,
        light: &LightFieldCache,
        baked: &BakedAquascape,
    ) -> Option<LightFieldCache> {
        if self.canopy_light.is_empty() {
            return None;
        }
        let cell = &baked.patches.bulk_cell_idx;
        Some(light.dimmed(|i| self.canopy_light[cell[i] as usize]))
    }

    /// Leaf area per bulk cell, turned into the light that reaches the middle of each cell. Light
    /// comes down from a wide panel and off the glass and sand, so it is averaged over rays from
    /// straight up to 45 degrees: a plant standing alone is also lit from the side.
    fn refresh_canopy(&mut self, light: &LightFieldCache) {
        if self.plants.is_empty() && self.seaweeds.tufts.is_empty() {
            self.canopy_light.clear();
            return;
        }
        let d = light.bulk_dims;
        // Leaf area per volume (1/m)
        let mut density = vec![0.0_f32; d.len()];
        for b in self.plants.iter().flat_map(|p| &p.branches) {
            let a = b.mass_g * LEAF_AREA_M2_PER_G / d.dx.powi(3);
            for (q, w) in b.path.iter().zip(b.leaf_weights()) {
                // Leaves and side branches reach ~3 cm out from the stem
                for k in 0..9 {
                    let (ox, oz) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
                    let (x, y, z) =
                        d.world_to_clamped_cell([q[0] + ox * d.dx, q[1], q[2] + oz * d.dx]);
                    density[d.idx(x, y, z)] += a * w / 9.0;
                }
            }
        }
        self.seaweeds.fronds(d.dx, |q, area| {
            let (x, y, z) = d.world_to_clamped_cell(q);
            density[d.idx(x, y, z)] += area / d.dx.powi(3);
        });
        const TILT: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let rays: [[f32; 3]; 9] = std::array::from_fn(|i| {
            let az = i as f32 * std::f32::consts::FRAC_PI_4;
            if i == 8 {
                [0.0, 1.0, 0.0]
            } else {
                [TILT * az.cos(), TILT, TILT * az.sin()]
            }
        });
        let lo = d.origin;
        let hi = [
            lo[0] + d.nx as f32 * d.dx,
            lo[1] + d.ny as f32 * d.dx,
            lo[2] + d.nz as f32 * d.dx,
        ];
        let ds = 0.5 * d.dx;
        self.canopy_light = vec![1.0; d.len()];
        for z in 0..d.nz as usize {
            for y in 0..d.ny as usize {
                for x in 0..d.nx as usize {
                    let c = d.cell_center(x, y, z);
                    let mut sum = 0.0;
                    for r in &rays {
                        let mut depth = 0.0;
                        let mut t = 0.5 * ds;
                        loop {
                            let q = [c[0] + r[0] * t, c[1] + r[1] * t, c[2] + r[2] * t];
                            if (0..3).any(|k| q[k] < lo[k] || q[k] >= hi[k]) {
                                break;
                            }
                            let (i, j, k) = d.world_to_clamped_cell(q);
                            depth += density[d.idx(i, j, k)] * ds;
                            t += ds;
                        }
                        sum += (-CANOPY_K * depth).exp();
                    }
                    self.canopy_light[d.idx(x, y, z)] = sum / rays.len() as f32;
                }
            }
        }
    }

    /// Ask the water for this step's carbon and nutrients and return what is due from the last
    /// step. [`Self::settle`] must follow once the water has been transported.
    /// `coral_shade` is the share of light that corals leave to each surface patch.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        flow: &FlowFieldCache,
        light: &LightFieldCache,
        light_cfg: &LightFixtureConfig,
        chem: &BulkChemState,
        bulk_temp_c: &[f32],
        coral_shade: &dyn Fn(usize) -> f32,
        hour_of_day: f32,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        self.pending.clear();
        self.pending_gross_c = vec![0.0; self.plants.len()];
        let n_bulk = chem.bulk_dims.len();
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / SECONDS_PER_HOUR);
        let leaves: f32 = self.plants.iter().map(|p| p.structural_g()).sum();
        let mut pending = std::mem::take(&mut self.pending);
        for (k, plant) in self.plants.iter().enumerate() {
            let s = leaves.max(1e-9);
            let tissue = plant.tissue_g().max(1e-9);
            let (qn, qp) = (plant.n_mol as f32 / tissue, plant.p_mol as f32 / tissue);
            // Nitrogen-poor tissue photosynthesizes more slowly
            let f_n = PMAX_POOR + PMAX_BY_N * quota_limit(qn, QN);
            let d = chem.bulk_dims;
            let mut cells: Vec<CellShare> = Vec::new();
            for b in &plant.branches {
                for (q, w) in b.path.iter().zip(b.leaf_weights()) {
                    let frac = b.mass_g / s * w;
                    let i = fluid_cell(flow, chem, *q).unwrap_or_else(|| {
                        let (x, y, z) = d.world_to_clamped_cell(*q);
                        d.idx(x, y, z)
                    });
                    match cells.iter_mut().find(|c| c.bulk == i) {
                        Some(c) => c.frac += frac,
                        None => cells.push(CellShare {
                            plant: k,
                            bulk: i,
                            frac,
                            c: 0.0,
                            nh4: 0.0,
                            no3: 0.0,
                            po4: 0.0,
                        }),
                    }
                }
            }
            for cell in &mut cells {
                let i = cell.bulk;
                let g = s * cell.frac;
                let conc = |sp: usize| chem.conc[sp * n_bulk + i].max(0.0);
                let temp = bulk_temp_c[i];
                let f_t = best_at(temp, BEST_C, WARMTH_WIDTH_C);
                let par =
                    light.bulk_peak_par[i] * light_mult * self.canopy_light.get(i).unwrap_or(&1.0);
                let dic = conc(SP_DIC);
                let gross = PMAX * f_t * f_n * (par / IK).tanh() * DIC_NORM * dic
                    / (dic + HALF_DIC)
                    * g
                    * dt_s;
                let shade = self.canopy_light.get(i).unwrap_or(&1.0);
                let resp = RESP
                    * (SHADE_RESP + (1.0 - SHADE_RESP) * shade)
                    * q10_from(RESP_Q10, temp, RESP_AT_C)
                    * g
                    * dt_s;
                self.pending_gross_c[k] += gross;
                cell.c = gross - resp;

                let p = d.cell_center(
                    i % d.nx as usize,
                    (i / d.nx as usize) % d.ny as usize,
                    i / (d.nx * d.ny) as usize,
                );
                let speed = water_speed(flow, p);
                let (k_n, k_p) = (
                    LEAF_AREA_M2_PER_G * leaf_transfer(speed, DIFFUSIVITY_N, LEAF_LEN_M),
                    LEAF_AREA_M2_PER_G * leaf_transfer(speed, DIFFUSIVITY_P, LEAF_LEN_M),
                );
                let (vn, vp) = (VMAX_N * f_t * room(qn, QN), VMAX_P * f_t * room(qp, QP));
                let nh4 = uptake(vn, KS_N, conc(SP_TAN), k_n);
                // Ammonium and nitrate share the plant's capacity
                let no3 = uptake(vn - nh4, KS_N, conc(SP_NO3), k_n);
                cell.nh4 = nh4 * g * dt_s;
                cell.no3 = no3 * g * dt_s;
                cell.po4 = uptake(vp, KS_P, conc(SP_PO4), k_p) * g * dt_s;

                let mut add = |sp: usize, v: f32| out_bulk_flux_mol[sp * n_bulk + i] += v;
                add(SP_DIC, -cell.c);
                // Building nitrate into tissue frees two more O2 than ammonium does
                add(SP_O2, cell.c + 2.0 * cell.no3);
                add(SP_TAN, -cell.nh4);
                add(SP_NO3, -cell.no3);
                add(SP_PO4, -cell.po4);
            }
            pending.append(&mut cells);
        }
        self.pending = pending;
        if !self.seaweeds.is_idle() {
            self.seaweeds.step(
                &Waters {
                    flow,
                    light,
                    canopy: &self.canopy_light,
                    chem,
                    temp_c: bulk_temp_c,
                    coral_shade,
                },
                light_mult,
                hour_of_day,
                dt_s,
                out_bulk_flux_mol,
            );
        }

        // Rotting leaves
        if self.litter.c + self.litter.n + self.litter.p > 0.0 {
            let f = 1.0 - (-LITTER_DECAY as f64 * dt_s as f64 / SECONDS_PER_DAY as f64).exp();
            let l = self.litter;
            self.litter = Cnp {
                c: l.c * (1.0 - f),
                n: l.n * (1.0 - f),
                p: l.p * (1.0 - f),
            };
            let i = self.litter_cell as usize;
            let mut add = |sp: usize, v: f64| out_bulk_flux_mol[sp * n_bulk + i] += v as f32;
            let co2 = l.c * f * (1.0 - LITTER_DOC as f64);
            add(SP_DOC, l.c * f * LITTER_DOC as f64);
            add(SP_DIC, co2);
            add(SP_O2, -co2);
            add(SP_TAN, l.n * f);
            add(SP_PO4, l.p * f);
            // Released ammonium and phosphate carry their charge into the alkalinity
            add(SP_TA, l.n * f - l.p * f);
        }

        // What the plant owes the water from the last step
        if !self.due_mol.is_empty() {
            for sp in PLANT_SPECIES {
                let due = std::mem::take(&mut self.due_mol[sp]);
                if due == 0.0 {
                    continue;
                }
                if self.pending.is_empty() {
                    out_bulk_flux_mol[sp * n_bulk + self.litter_cell as usize] += due as f32;
                }
                for c in &self.pending {
                    out_bulk_flux_mol[sp * n_bulk + c.bulk] += due as f32 * c.frac;
                }
            }
        }
    }

    /// Grow on what the water really gave. `shortfall` holds the part of each cell's net loss the
    /// water could not supply (`sp * n_bulk + cell`, mol); the plants, by far the largest sink in
    /// their own cells, bear it. `ground` is how far each surface patch is open to settling
    /// embryos (0..1). Returns the missed amount per species (`mol`).
    #[allow(clippy::too_many_arguments)]
    pub fn settle(
        &mut self,
        shortfall: &mut [f32],
        n_bulk: usize,
        pumps: &[PumpConfig],
        ground: &[f32],
        baked: &BakedAquascape,
        light: &LightFieldCache,
        dt_s: f32,
    ) -> Vec<(usize, f64)> {
        let mut all_missed = Vec::new();
        if !self.seaweeds.is_idle() {
            all_missed
                .extend(self.settle_seaweeds(shortfall, n_bulk, pumps, ground, baked, light, dt_s));
        }
        if self.plants.is_empty() {
            return all_missed;
        }
        let days = dt_s / SECONDS_PER_DAY;
        self.due_mol.resize(reef_kernels::chem::N_SPECIES, 0.0);

        const SPECIES: [usize; 4] = [SP_DIC, SP_TAN, SP_NO3, SP_PO4];
        let wants = |c: &CellShare| [c.c, c.nh4, c.no3, c.po4];
        // Plants in the same cell share its shortfall
        let mut asked: HashMap<usize, [f64; 4]> = HashMap::new();
        for c in &self.pending {
            let a = asked.entry(c.bulk).or_default();
            for (a, w) in a.iter_mut().zip(wants(c)) {
                *a += w.max(0.0) as f64;
            }
        }
        let mut got = vec![[0.0_f64; 4]; self.plants.len()]; // C, NH4, NO3, PO4
        let mut missed = [0.0_f64; 4];
        for c in &self.pending {
            let asked = &asked[&c.bulk];
            for (k, want) in wants(c).into_iter().enumerate() {
                let want = want as f64;
                let miss = if want > 0.0 {
                    let short = shortfall.get(SPECIES[k] * n_bulk + c.bulk).copied();
                    (short.unwrap_or(0.0) as f64).min(asked[k]) * want / asked[k]
                } else {
                    0.0
                };
                got[c.plant][k] += want - miss;
                missed[k] += miss;
            }
        }
        self.pending.clear();
        // Oxygen was given for the full request
        self.due_mol[SP_O2] -= missed[0] + 2.0 * missed[2];

        let mut reshaped = false;
        let mut plants = std::mem::take(&mut self.plants);
        for (k, plant) in plants.iter_mut().enumerate() {
            for b in &mut plant.branches {
                b.bare_m *= (-NEW_LOW_LEAVES * days).exp();
            }
            let gross = self.pending_gross_c.get(k).copied().unwrap_or(0.0);
            let lost = plant.grow(got[k], gross, days, &mut self.due_mol);
            self.litter.add(lost.litter);
            plant.distribute(lost.grown_g, lost.lost_g, light, &self.canopy_light);
            reshaped |= plant.refresh_shape(baked);
        }
        self.pending_gross_c.clear();
        // Too little left to live: the remains rot
        plants.retain(|p| {
            let alive = p.tissue_g() >= LEAST_PLANT_G;
            if !alive {
                self.litter.add(p.content());
                self.died += 1;
                reshaped = true;
            }
            alive
        });
        self.plants = plants;
        reshaped |= self.reproduce(ground, baked, light, days);
        if reshaped {
            self.refresh_canopy(light);
        }
        all_missed.extend((0..4).map(|k| (SPECIES[k], missed[k])));
        all_missed
    }

    #[allow(clippy::too_many_arguments)]
    fn settle_seaweeds(
        &mut self,
        shortfall: &mut [f32],
        n_bulk: usize,
        pumps: &[PumpConfig],
        open: &[f32],
        baked: &BakedAquascape,
        light: &LightFieldCache,
        dt_s: f32,
    ) -> [(usize, f64); 4] {
        let anchors = self.anchors();
        let mut seaweeds = std::mem::take(&mut self.seaweeds);
        let was = seaweeds.revision;
        if let (true, Some(t)) = (self.plants.is_empty(), seaweeds.tufts.first()) {
            self.litter_cell = baked.patches.bulk_cell_idx[t.patch];
        }
        let ground = Ground {
            baked,
            light,
            canopy: &self.canopy_light,
            pumps,
            open,
            sargassum: &anchors,
        };
        let asked = |cell: usize| self.sargassum_asked(cell);
        let mut rots = Cnp::default();
        let missed = seaweeds.settle(shortfall, asked, n_bulk, &ground, dt_s, &mut rots);
        self.litter.add(rots);
        self.seaweeds = seaweeds;
        if self.seaweeds.revision != was {
            self.refresh_canopy(light);
        }
        missed
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }

    /// Embryos settle around fertile plants. Returns true if a new plant came up.
    fn reproduce(
        &mut self,
        ground: &[f32],
        baked: &BakedAquascape,
        light: &LightFieldCache,
        days: f32,
    ) -> bool {
        let p = &baked.patches;
        let mut any = false;
        for k in 0..self.plants.len() {
            let parent = &self.plants[k];
            if parent.structural_g() < FERTILE_G || parent.nutrient_status() < FERTILE_FED {
                continue;
            }
            let at = parent.anchor;
            if self.random() > SETTLE_PER_DAY * days || self.plants.len() >= MAX_PLANTS {
                continue;
            }
            // Where it lands: any surface, more likely near the parent
            let weight: Vec<f32> = (0..p.len())
                .map(|i| {
                    let r = dist([p.pos_x[i], p.pos_y[i], p.pos_z[i]], at);
                    p.area_m2[i] * (-r / DISPERSAL_M).exp() * p.norm_y[i].max(0.0)
                })
                .collect();
            let mut pick = self.random() * weight.iter().sum::<f32>();
            let Some(site) = weight.iter().position(|w| {
                pick -= w;
                pick <= 0.0
            }) else {
                continue;
            };
            let grip =
                ground.get(site).copied().unwrap_or(0.0) * self.site_quality(site, baked, light);
            if self.random() > grip {
                continue;
            }
            let seed = hash_u32(self.rng ^ 0x3c6e_f372);
            let mut child = young_plant(baked, site, seed, RECRUIT_G);
            // Built from the parent's own substance
            let share = self.plants[k].give(RECRUIT_G);
            child.reserve_c_mol = share.c - (child.tissue_g() * C_PER_G) as f64;
            child.n_mol = share.n;
            child.p_mol = share.p;
            self.plants.push(child);
            self.settled += 1;
            any = true;
        }
        any
    }

    /// Chance (0..1) that an embryo on patch `i` grows up: rock only, lit, with room above it,
    /// and not in a bed that is already full.
    fn site_quality(&self, i: usize, baked: &BakedAquascape, light: &LightFieldCache) -> f32 {
        let p = &baked.patches;
        let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
        let tank = &baked.field.tank;
        if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock
            || p.norm_y[i] < EMBRYO_LEVEL
            || tank.water_surface_y - q[1] < EMBRYO_HEADROOM_M
            || q[1] < baked.field.sand_height(q[0], q[2]) + SAND_M
        {
            return 0.0;
        }
        if self.seaweeds.is_near(q, BESIDE_TUFT_M) {
            return 0.0;
        }
        let open = (1..4).all(|k| {
            let h = LOOK_STEP_M * k as f32;
            let c = [
                q[0] + 0.5 * h * p.norm_x[i],
                q[1] + h,
                q[2] + 0.5 * h * p.norm_z[i],
            ];
            baked.field.eval_rock_sdf(c) > EMBRYO_FREE_M
        });
        if !open {
            return 0.0;
        }
        let near = self
            .plants
            .iter()
            .filter(|o| dist(o.anchor, q) < CROWD_M)
            .count() as f32;
        let bed = near / (std::f32::consts::PI * CROWD_M * CROWD_M) / FULL_BED;
        let shade = self
            .canopy_light
            .get(p.bulk_cell_idx[i] as usize)
            .unwrap_or(&1.0);
        (light.peak_patch_par[i] * shade / IK).tanh() * (1.0 - bed).max(0.0)
    }
}

fn young_plant(baked: &BakedAquascape, site: usize, seed: u32, mass: f32) -> Sargassum {
    let p = &baked.patches;
    let mut plant = Sargassum {
        seed,
        anchor: [p.pos_x[site], p.pos_y[site], p.pos_z[site]],
        normal: [p.norm_x[site], p.norm_y[site], p.norm_z[site]],
        branches: Vec::new(),
        holdfast_g: mass * HOLDFAST_RATIO,
        reserve_c_mol: (mass * C_PER_G * YOUNG_RESERVE) as f64,
        n_mol: (mass * 0.5 * (QN[1] + QN[2])) as f64,
        p_mol: (mass * 0.5 * (QP[1] + QP[2])) as f64,
        growth_per_day: 0.0,
    };
    plant.sprout(mass * (1.0 - HOLDFAST_RATIO));
    plant.refresh_shape(baked);
    plant
}

/// Outcome of a step of growth: new tissue, tissue lost from the branches, and what of it rots.
struct Growth {
    grown_g: f32,
    lost_g: f32,
    litter: Cnp,
}

impl Sargassum {
    /// Replace the branches by young ones of `mass` (g) in all.
    fn sprout(&mut self, mass: f32) {
        self.branches.clear();
        let n = target_branches(mass).max(2);
        for i in 0..n {
            let share = 1.0 - shoots::UNEVEN * i as f32 / n as f32;
            let b = new_branch(self, i, mass * share);
            self.branches.push(b);
        }
        let k = mass / self.structural_g().max(1e-9);
        for b in &mut self.branches {
            b.mass_g *= k;
        }
    }

    /// Take `g` of branch tissue with its share of all the plant holds.
    fn give(&mut self, g: f32) -> Cnp {
        let leaves = self.structural_g().max(1e-9);
        let g = g.min(leaves);
        let f = (g / self.tissue_g().max(1e-9)) as f64;
        let out = Cnp {
            c: (g * C_PER_G) as f64 + self.reserve_c_mol.max(0.0) * f,
            n: self.n_mol * f,
            p: self.p_mol * f,
        };
        self.reserve_c_mol -= self.reserve_c_mol.max(0.0) * f;
        self.n_mol *= 1.0 - f;
        self.p_mol *= 1.0 - f;
        for b in &mut self.branches {
            b.mass_g *= 1.0 - g / leaves;
        }
        out
    }

    fn leaves_within(&self, at: [f32; 3], reach: f32) -> f32 {
        if dist(self.anchor, at) > reach + MAX_BRANCH_M {
            return 0.0;
        }
        self.branches
            .iter()
            .map(|b| b.mass_g * b.share_within(at, reach))
            .sum()
    }

    /// Lose the fraction `take` of the leaves within `reach`. A plant whose holdfast is still soft
    /// goes with them once it is nearly bare.
    fn bite(&mut self, at: [f32; 3], reach: f32, take: f32) -> Cnp {
        let before = self.structural_g();
        let left: Vec<f32> = self
            .branches
            .iter()
            .map(|b| b.mass_g * (1.0 - take * b.share_within(at, reach)))
            .collect();
        let after: f32 = left.iter().sum();
        if self.holdfast_g < TOUGH_HOLDFAST_G && after < TORN_OFF * before.max(RECRUIT_G) {
            let all = self.content();
            self.branches.clear();
            self.holdfast_g = 0.0;
            (self.reserve_c_mol, self.n_mol, self.p_mol) = (0.0, 0.0, 0.0);
            return all;
        }
        let shares: Vec<f32> = self
            .branches
            .iter()
            .map(|b| take * b.share_within(at, reach))
            .collect();
        let out = self.give(before - after);
        for ((b, m), share) in self.branches.iter_mut().zip(&left).zip(shares) {
            b.mass_g = *m;
            b.strip(share);
        }
        out
    }

    /// Book this step's uptake (`mol` of C, NH4, NO3, PO4), then grow, shed and leak.
    fn grow(&mut self, got: [f64; 4], gross_c: f32, days: f32, due_mol: &mut [f64]) -> Growth {
        let [dc, nh4, no3, po4] = got;
        // Taking up nitrate raises alkalinity by one, ammonium lowers it by one, phosphate raises
        // it by one (paid with the next step, once the uptake is known)
        due_mol[SP_TA] += no3 - nh4 + po4;
        self.n_mol += nh4 + no3;
        self.p_mol += po4;

        // Carbon: photosynthate goes to the store, some leaks out
        let leak = (DOC_LEAK * gross_c) as f64;
        self.reserve_c_mol += dc - leak;
        due_mol[SP_DOC] += leak;

        // Growth from the store, as fast as nitrogen and phosphorus allow
        let leaves0 = self.structural_g();
        let s0 = self.tissue_g().max(1e-9);
        let c_struct = (s0 * C_PER_G) as f64;
        let fill = (self.reserve_c_mol / c_struct.max(1e-12)).max(0.0) as f32;
        let f_nut = self.nutrient_status();
        let f_c = fill / (fill + RESERVE_HALF);
        let grow_g = (leaves0 * MU_MAX * f_nut * f_c * days)
            .min(0.5 * self.reserve_c_mol.max(0.0) as f32 / C_PER_G);
        self.reserve_c_mol -= (grow_g * C_PER_G) as f64;
        let mut litter = Cnp::default();
        let mut lost_g = 0.0_f32;

        // Starved plants burn their own tissue; surplus photosynthate leaks out
        if self.reserve_c_mol < 0.0 && leaves0 > 0.0 {
            let burn = ((-self.reserve_c_mol) as f32 / C_PER_G).min(0.5 * leaves0);
            let f = (burn / s0) as f64;
            self.reserve_c_mol += (burn * C_PER_G) as f64;
            due_mol[SP_TAN] += self.n_mol * f;
            due_mol[SP_PO4] += self.p_mol * f;
            due_mol[SP_TA] += self.n_mol * f - self.p_mol * f;
            self.n_mol *= 1.0 - f;
            self.p_mol *= 1.0 - f;
            lost_g += burn;
        }
        let surplus = self.reserve_c_mol - RESERVE_MAX as f64 * c_struct;
        if surplus > 0.0 {
            // Drains with a quarter-day time constant, whatever the step length
            let out = surplus * (1.0 - (-(4.0 * days) as f64).exp());
            self.reserve_c_mol -= out;
            due_mol[SP_DOC] += out;
        }

        // Old leaves fall, fertile plants spend tissue on receptacles, bare holdfasts die off
        let shed_rate = SHED + (SHED_STARVED - SHED) * (1.0 - f_c * f_nut).powi(3);
        let mut shed_g = leaves0 * (1.0 - (-shed_rate * days).exp());
        if leaves0 >= FERTILE_G {
            shed_g += FERTILE_SHARE * grow_g;
        }
        let bare = leaves0 < STRIPPED * self.holdfast_g;
        let rotted_g = if bare {
            self.holdfast_g * (1.0 - (-HOLDFAST_LOSS * days).exp())
        } else {
            0.0
        };
        let f = ((shed_g + rotted_g) / s0) as f64;
        litter.c += ((shed_g + rotted_g) * C_PER_G) as f64;
        litter.n += self.n_mol * f;
        litter.p += self.p_mol * f;
        self.n_mol *= 1.0 - f;
        self.p_mol *= 1.0 - f;
        lost_g += shed_g;
        self.holdfast_g -= rotted_g;

        // The holdfast gets its share of new tissue, or turns into sprouts when stripped
        let mut grown_g = grow_g;
        if bare {
            let sprouts = self.holdfast_g * (1.0 - (-RESPROUT * days).exp());
            self.holdfast_g -= sprouts;
            grown_g += sprouts;
        } else if self.holdfast_g < HOLDFAST_RATIO * leaves0 {
            self.holdfast_g += HOLDFAST_SHARE * grow_g;
            grown_g -= HOLDFAST_SHARE * grow_g;
        }
        let blend = 1.0 - (-days).exp();
        let rate = (grow_g - lost_g - rotted_g) / s0 / days.max(1e-9);
        self.growth_per_day += (rate - self.growth_per_day) * blend;
        Growth {
            grown_g,
            lost_g,
            litter,
        }
    }
}

impl Sargassum {
    /// Share growth between branch tips by their light, start new branches, thin all alike.
    fn distribute(&mut self, grow_g: f32, lost_g: f32, light: &LightFieldCache, canopy: &[f32]) {
        // Grazed down to stubs: fewer, stronger shoots take over
        let s = self.structural_g();
        let shoots = target_branches(s).max(2);
        if self.branches.len() > 2 * shoots || (s < 1e-6 && grow_g > 0.0) {
            self.sprout(s.max(1e-6));
        }
        let s = self.structural_g().max(1e-9);
        let keep = (1.0 - lost_g / s).max(0.0);
        let d = light.bulk_dims;
        let w: Vec<f32> = self
            .branches
            .iter()
            .map(|b| {
                let (x, y, z) = d.world_to_clamped_cell(*b.path.last().expect("path"));
                let i = d.idx(x, y, z);
                let par = light.bulk_peak_par[i] * canopy.get(i).unwrap_or(&1.0);
                b.vigour * (shoots::IN_DARK + (par / IK).tanh()) * b.mass_g.powf(shoots::BY_MASS)
            })
            .collect();
        let w_sum: f32 = w.iter().sum::<f32>().max(1e-12);
        for (b, w) in self.branches.iter_mut().zip(&w) {
            b.mass_g = b.mass_g * keep + grow_g * w / w_sum;
        }
        // A new branch takes a little tissue from the others
        let s = self.structural_g();
        if self.branches.len() < target_branches(s) {
            let start = (shoots::NEW * s).min(shoots::NEW_MOST_G);
            for b in &mut self.branches {
                b.mass_g *= 1.0 - start / s;
            }
            let b = new_branch(self, self.branches.len(), start);
            self.branches.push(b);
        }
    }

    /// Update lengths and centrelines. Returns true if the shape changed enough to be redrawn.
    fn refresh_shape(&mut self, baked: &BakedAquascape) -> bool {
        let (anchor, normal) = (self.anchor, self.normal);
        let mut changed = false;
        for b in &mut self.branches {
            let len = Branch::structural_length(b.mass_g);
            b.length_m = if len < shoots::SHRINKS * b.length_m {
                len / shoots::SHRINKS
            } else {
                b.length_m.max(len)
            };
            let steps = (b.length_m / PATH_STEP_M).ceil().max(2.0) as usize;
            if b.path.len() != steps + 1 {
                b.path = branch_path(b, anchor, normal, steps, baked);
                changed = true;
            }
        }
        changed
    }
}

/// Bushier with size: 2 branches in a seedling, about 10 in a large plant.
fn target_branches(mass_g: f32) -> usize {
    ((shoots::FEWEST + shoots::PER_ROOT_G * mass_g.max(0.0).sqrt()) as usize).min(MAX_BRANCHES)
}

fn new_branch(plant: &Sargassum, i: usize, mass_g: f32) -> Branch {
    let seed = hash_u32(plant.seed.wrapping_add(i as u32 * 7919));
    Branch {
        seed,
        azimuth: plant.seed as f32 / u32::MAX as f32 * std::f32::consts::TAU
            + i as f32 * shoots::GOLDEN_ANGLE
            + shoots::TURN_RANGE * (unit(seed, 1) - 0.5),
        lean: shoots::LEAN[0] + shoots::LEAN[1] * unit(seed, 2),
        vigour: shoots::VIGOUR[0] + shoots::VIGOUR[1] * unit(seed, 3),
        mass_g,
        length_m: 0.0,
        bare_m: 0.0,
        path: vec![plant.anchor],
    }
}

/// The bulk cell holding `p`, if it is open water.
pub(crate) fn fluid_cell(
    flow: &FlowFieldCache,
    chem: &BulkChemState,
    p: [f32; 3],
) -> Option<usize> {
    let d = chem.bulk_dims;
    let (x, y, z) = d.world_to_clamped_cell(p);
    // Next to the rock the cell may be solid: use the first open one above
    (y..d.ny as usize)
        .map(|y| d.idx(x, y, z))
        .find(|&i| flow.bulk_fluid_frac[i] > OPEN_CELL_FRAC)
}

/// Mean plus turbulent water speed at `p` (m/s).
pub(crate) fn water_speed(flow: &FlowFieldCache, p: [f32; 3]) -> f32 {
    let (x, y, z) = flow.lbm_dims.world_to_clamped_cell(p);
    let i = flow.lbm_dims.idx(x, y, z);
    (flow.vel_mag[i].powi(2) + 2.0 * flow.tke_m2s2[i]).sqrt()
}

/// Where a Sargassum would do well: on top of lit rock, with open water above it up to the
/// surface, away from the glass and the pumps.
fn choose_site(
    baked: &BakedAquascape,
    light: &LightFieldCache,
    flow: &FlowFieldCache,
    pumps: &[PumpConfig],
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
        if wall < site::GLASS_M
            || headroom < site::SURFACE_M
            || q[1] < baked.field.sand_height(q[0], q[2]) + SAND_M
        {
            continue;
        }
        let pump = pumps.iter().fold(f32::MAX, |m, pc| {
            let c = pc.position;
            m.min(((c[0] - q[0]).powi(2) + (c[2] - q[2]).powi(2)).sqrt())
        });
        if pump < site::PUMP_M {
            continue;
        }
        let open = (2..(headroom / LOOK_STEP_M) as usize).all(|k| {
            baked
                .field
                .eval_rock_sdf([q[0], q[1] + LOOK_STEP_M * k as f32, q[2]])
                > site::FREE_M
        });
        if !open {
            continue;
        }
        let d = light.bulk_dims;
        let mut lit = 0.0_f32;
        let mut speed = 0.0_f32;
        const HEIGHTS: usize = 4;
        for k in 1..=HEIGHTS {
            let y = q[1] + headroom * (k as f32 - 0.5) / HEIGHTS as f32;
            let (x, y1, z) = d.world_to_clamped_cell([q[0], y, q[2]]);
            lit += 1.0 / HEIGHTS as f32 * (light.bulk_peak_par[d.idx(x, y1, z)] / IK).tanh();
            speed = speed.max(water_speed(flow, [q[0], y, q[2]]));
        }
        let score = lit + site::HEIGHT * (headroom / site::HEIGHT_M).min(1.0)
            - site::TOO_FAST * (speed - site::FAST_M_S).max(0.0)
            + site::UPRIGHT * p.norm_y[i]
            + site::FRONT * q[2] / tank.depth_z;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

/// Centreline of a branch in still water: it leaves the holdfast leaning outwards, is pulled
/// upright by its floats, turns under the surface and trails along it, clear of rock and glass.
fn branch_path(
    b: &Branch,
    anchor: [f32; 3],
    normal: [f32; 3],
    steps: usize,
    baked: &BakedAquascape,
) -> Vec<[f32; 3]> {
    let ds = b.length_m / steps as f32;
    let tank = &baked.field.tank;
    let top = tank.water_surface_y - SURFACE_GAP_M;
    let margin = course::GLASS_M;
    let mut az = b.azimuth;
    let mut q = anchor;
    let mut path = vec![q];
    let phase = unit(b.seed, 4) * std::f32::consts::TAU;
    for i in 0..steps {
        let s = i as f32 * ds;
        let upright = b.lean
            * (course::LEAN_LEFT + course::LEAN_FADES * (-s / course::LEAN_FADES_M).exp())
            + course::WAVE * (s / course::WAVE_M + phase).sin();
        let bend = 1.0 - ((top - q[1]) / course::BENDS_M).clamp(0.0, 1.0);
        let tilt = upright + (std::f32::consts::FRAC_PI_2 - upright) * bend * bend;
        let mut dir = [tilt.sin() * az.cos(), tilt.cos(), tilt.sin() * az.sin()];
        // Leave the rock along its normal
        let stick = (-s / course::LEAVES_ROCK_M).exp();
        for k in 0..3 {
            dir[k] += stick * normal[k];
        }
        // Keep off the rock
        let probe = [q[0], q[1], q[2]];
        let gap = baked.field.eval_rock_sdf(probe);
        if s > course::FREE_AFTER_M && gap < course::SHY_M {
            let n = baked.field.eval_rock_normal(probe);
            for k in 0..3 {
                dir[k] += course::OFF_ROCK * (1.0 - gap / course::SHY_M) * n[k];
            }
        }
        let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2])
            .sqrt()
            .max(1e-6);
        let mut next = [0.0; 3];
        for k in 0..3 {
            next[k] = q[k] + dir[k] / l * ds;
        }
        next[1] = next[1].min(top);
        // At the glass it turns along the pane
        if next[0] < margin || next[0] > tank.length_x - margin {
            az = if az.sin() >= 0.0 { 1.0 } else { -1.0 } * std::f32::consts::FRAC_PI_2;
            if q[2] > 0.5 * tank.depth_z {
                az = -std::f32::consts::FRAC_PI_2;
            }
            next[0] = next[0].clamp(margin, tank.length_x - margin);
        }
        if next[2] < margin || next[2] > tank.depth_z - margin {
            az = if q[0] > 0.5 * tank.length_x {
                std::f32::consts::PI
            } else {
                0.0
            };
            next[2] = next[2].clamp(margin, tank.depth_z - margin);
        }
        q = next;
        path.push(q);
    }
    path
}

/// The macroalga as format 8 saved it: one plant, without a holdfast of its own.
#[derive(Deserialize)]
pub(crate) struct MacroalgaStateV8 {
    plant: Option<SargassumV8>,
    litter: Cnp,
    litter_cell: u32,
    exported: Cnp,
    imported: Cnp,
    due_mol: Vec<f64>,
    canopy_light: Vec<f32>,
}

#[derive(Deserialize)]
struct BranchV8 {
    seed: u32,
    azimuth: f32,
    lean: f32,
    vigour: f32,
    mass_g: f32,
    length_m: f32,
    path: Vec<[f32; 3]>,
}

#[derive(Deserialize)]
struct SargassumV8 {
    seed: u32,
    anchor: [f32; 3],
    normal: [f32; 3],
    branches: Vec<BranchV8>,
    reserve_c_mol: f64,
    n_mol: f64,
    p_mol: f64,
    growth_per_day: f32,
}

impl From<MacroalgaStateV8> for MacroalgaState {
    fn from(old: MacroalgaStateV8) -> Self {
        let plant = old.plant.map(|p| {
            // The holdfast is part of the mass it had
            let mass: f32 = p.branches.iter().map(|b| b.mass_g).sum();
            let branches = p
                .branches
                .into_iter()
                .map(|b| Branch {
                    seed: b.seed,
                    azimuth: b.azimuth,
                    lean: b.lean,
                    vigour: b.vigour,
                    mass_g: b.mass_g * (1.0 - HOLDFAST_RATIO),
                    length_m: b.length_m,
                    bare_m: 0.0,
                    path: b.path,
                })
                .collect();
            Sargassum {
                seed: p.seed,
                anchor: p.anchor,
                normal: p.normal,
                branches,
                holdfast_g: mass * HOLDFAST_RATIO,
                reserve_c_mol: p.reserve_c_mol,
                n_mol: p.n_mol,
                p_mol: p.p_mol,
                growth_per_day: p.growth_per_day,
            }
        });
        Self {
            rng: plant.as_ref().map_or(1, |p| hash_u32(p.seed)),
            plants: plant.into_iter().collect(),
            litter: old.litter,
            litter_cell: old.litter_cell,
            exported: old.exported,
            imported: old.imported,
            due_mol: old.due_mol,
            canopy_light: old.canopy_light,
            ..Self::default()
        }
    }
}
