//! Invertebrates that stay where they have settled: the bubble-tip anemone (*Entacmaea quadricolor*),
//! the boring giant clam (*Tridacna crocea*) and the feather duster worm (*Sabellastarte spectabilis*).
//!
//! All three catch what drifts by. The anemone and the clam also live on the sugars of the algae in
//! their flesh, and take ammonium, nitrate and phosphate from the water for them. What an animal has
//! caught or made goes into a store first; it breathes from that, and builds the rest into tissue of
//! fixed composition as far as carbon, nitrogen and phosphorus reach. What does not fit leaves:
//! carbon as mucus, nitrogen and phosphorus as ammonium and phosphate.
//!
//! - The **anemone** has no skeleton, so a hungry one shrinks. A large one splits in two. It is not
//!   fixed for good: where light or current do not suit it, it creeps on.
//! - The **clam** lays down shell as it lengthens, with lime from the water. It needs strong light.
//! - The **worm** has nothing but its crown to feed with. A starving one throws the crown off, which
//!   saves most of its breath, and grows a new one within weeks.
//!
//! Carbon, nitrogen and phosphorus are followed exactly ([`SettledState::total`]). Sources and all that
//! is assumed: `docs/sources/anemone-clam-worm.md`.

use std::collections::BTreeSet;

use reef_kernels::chem::{N_SPECIES, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::rates::{best_at, monod, q10_from};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::config::PumpConfig;
use crate::coral_tissue::{symbionts, BEST_C, RESP_AT_C, RESP_Q10};
use crate::current::{speed_at, CurrentTaste};
use crate::ecology::{leave_waste, EcologyState};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{fluid_cell, MacroalgaState};
use crate::matter::{
    nh3_wasting, uptake_dues, BulkFlux, Cnp, Makeup, Shortfall, NH3_LC50_INVERTEBRATE,
};
use crate::per_species;
use crate::random::{roll, unit_24};
use crate::rockwork::Moves;
use crate::vec3::{add_scaled, dist, normalize, tangent, V3};

/// `umol/h` in `mol/s`.
const UMOL_H: f32 = 1.0e-6 / SECONDS_PER_HOUR;
/// Litres in an hour in `m^3/s`.
const L_H: f32 = 1.0e-3 / SECONDS_PER_HOUR;

/// Nutrients that are taken from the water, in this order, and the concentrations (`mol/m^3`) that half
/// satisfy the uptake: as for corals.
const NUTRIENTS: [usize; 3] = [SP_TAN, SP_NO3, SP_PO4];
const HALF_UPTAKE: [f32; 3] = [4.0e-3, 3.0e-3, 0.8e-3];

/// Most that waits in the store to be built in, relative to the healthy tissue (assumed).
const STORE: f64 = 0.05;
/// Tissue relative to a healthy animal of the same size: where it stops putting on flesh, from where on it
/// gets larger, and how far below that it gives up size (assumed).
const FULL: f32 = 1.10;
const GROWS_FROM: f32 = 0.95;
const SHRINKS_BELOW: f32 = 0.85;
/// Pace at which spare food becomes flesh in an animal that does not get larger (share of the tissue
/// per day; assumed).
const FATTENS_PER_DAY: f64 = 0.02;
/// Shell grows from this aragonite saturation on, and at full speed one above it (assumed).
const LEAST_SHELL_OMEGA: f32 = 1.0;
/// Photosynthesis falls to exp(-1) this far from the best temperature (C), as in corals.
const WARMTH_WIDTH_C: f32 = 6.0;
/// Symbionts lost per day and degree beyond the range that the animal bears, and the time in which they come
/// back (days), as in corals.
const BLEACH_PER_C: f32 = 0.08;
const RECOVERY_DAYS: f32 = 20.0;

/// The crown of a worm: condition at which it is thrown off, what share of the tissue goes with it
/// (assumed) and the time in which it grows back (days; a marketable crown takes up to 16 weeks from half a worm,
/// a lost one is said to take a few weeks).
const DROPS_CROWN_AT: f32 = 0.60;
const CROWN_TISSUE: f64 = 0.10;
const CROWN_DAYS: f32 = 30.0;
/// Nubs that are left of it, and how much must have grown back before it can be thrown off again.
const CROWN_STUB: f32 = 0.05;
const CROWN_GROWN: f32 = 0.9;
/// Share of its breathing that the crown does (*Eudistylia*: 80% less without it).
const CROWN_BREATH: f32 = 0.8;

/// How often places are looked at again (s), how far an anemone gets in that time (m), how bad its place
/// must be for it to move and how much better the next one (0..1; assumed).
const LOOKS_EVERY_S: f32 = SECONDS_PER_DAY;
const CREEPS_M: f32 = 0.10;
const UNEASY: f32 = 0.6;
const BETTER_BY: f32 = 0.03;

/// Room they need (m): to the pumps, over the sand, below the surface, and between one body and the next. How
/// close to rock the middle of an open animal may be, relative to its radius.
const PUMP_M: f32 = 0.10;
const SAND_M: f32 = 0.012;
const SURFACE_M: f32 = 0.03;
const APART_M: f32 = 0.015;
const OPEN: f32 = 0.5;
/// Light left below a body, and below the tentacles of an anemone around it (assumed).
const UNDER_BODY: f32 = 0.1;
const UNDER_CROWN: f32 = 0.5;
/// How much a place at the front counts, and chance, against comfort (0..1), for one that is put in.
const FRONT: f32 = 0.25;
const CHANCE: f32 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettledSpecies {
    /// Bubble-tip anemone, *Entacmaea quadricolor*.
    BubbleTip,
    /// Boring giant clam, *Tridacna crocea*.
    Crocea,
    /// Feather duster worm, *Sabellastarte spectabilis*.
    FeatherDuster,
}

/// The algae in the flesh of an anemone or a clam, for an animal of a given size: `(at size 1, exponent)`
/// where the size is its mass in the unit of [`SettledTraits::mass`].
#[derive(Clone, Copy, Debug)]
pub struct Algae {
    /// Most oxygen they make (`umol/h`), and the light at which they come near it (`umol/m^2/s`).
    pub pmax: [f32; 2],
    pub ik: f32,
    /// Most ammonium, nitrate and phosphate taken up (`umol/h` per unit of mass).
    pub uptake: [f32; 3],
    /// Warmest and coldest water without bleaching (C).
    pub bears_c: [f32; 2],
}

/// Everything that tells one species from another. "Size" is what a keeper would measure: the width of the
/// open crown of an anemone or a worm, the length of a clam's shell (m).
#[derive(Clone, Copy, Debug)]
pub struct SettledTraits {
    pub name: &'static str,
    /// Name of its columns in `telemetry.csv`.
    pub key: &'static str,
    /// Size when bought and at most, and below which one dies.
    pub stock_m: f32,
    pub max_m: f32,
    pub least_m: f32,
    /// Mass (g) = `mass[0] * (size / mass[1])^mass[2]`: dry flesh of clams and worms, fresh mass of an
    /// anemone.
    pub mass: [f32; 3],
    /// Carbon in a gram of that (mol), and what the flesh is made of.
    pub mol_c_per_g: f32,
    pub(crate) makeup: Makeup,
    /// Breathing at 25 C (`umol O2/h`): at one gram, and its exponent.
    pub resp: [f32; 2],
    /// Water cleared of drifting particles (L/h): at one gram, and its exponent. Share of the catch absorbed.
    pub clears: [f32; 2],
    pub absorbed: f64,
    pub algae: Option<Algae>,
    /// Fastest growth in size of a small one (m/day). It slows down in a straight line towards `max_m`.
    pub growth_m_per_day: f32,
    /// Mass of the shell (g) = `shell[0] * (mm)^shell[1]`.
    pub shell: Option<[f32; 2]>,
    /// Sizes between which it splits in two.
    pub splits_m: Option<[f32; 2]>,
    /// It gives up size when it starves, or dies at this condition.
    pub shrinks: bool,
    pub starved: f32,
    /// Light at midday (`umol/m^2/s`) and current it likes.
    pub par: [f32; 2],
    pub current: CurrentTaste,
    /// Steepest ground it settles on (y of the normal).
    pub level: f32,
    /// Height of the middle of the open animal over the ground, and radius of the body that others have to walk
    /// around, both relative to its size.
    pub height: f32,
    pub body: f32,
}

const BUBBLE_TIP: SettledTraits = SettledTraits {
    name: "Bubble-tip anemone",
    key: "anemone",
    stock_m: 0.080,
    max_m: 0.30,
    least_m: 0.015,
    // 32 to 171 g at 98 to 215 mm across (Scott et al. 2014)
    mass: [32.0, 0.098, 2.13],
    // 22 to 27 mg of protein in a gram (Roopin & Chadwick 2009), about 60% of its organic matter
    mol_c_per_g: 1.67e-3,
    makeup: Makeup {
        c_to_n: 5.8,
        c_to_p: 140.0,
    },
    // 114 umol/h at 10 to 18 cm (Szczebak et al. 2013), so some 68 g
    resp: [3.9, 0.80],
    clears: [0.022, 1.0],
    absorbed: 0.70,
    algae: Some(Algae {
        pmax: [12.5, 0.80],
        ik: 180.0,
        uptake: [0.12, 0.05, 0.006],
        bears_c: [21.0, 29.5],
    }),
    growth_m_per_day: 0.45e-3,
    shell: None,
    splits_m: Some([0.15, 0.22]),
    shrinks: true,
    starved: 0.0,
    par: [90.0, 350.0],
    // Its breathing rises from 86 to 109 umol/h between 0.5 and 2 cm/s, and no further up to 8
    current: CurrentTaste {
        still: 0.44,
        best: [0.02, 0.15],
        harsh: 0.35,
    },
    level: -0.1,
    height: 0.30,
    body: 0.36,
};

const CROCEA: SettledTraits = SettledTraits {
    name: "Giant clam",
    key: "giant_clam",
    stock_m: 0.045,
    max_m: 0.15,
    least_m: 0.0,
    // All of the next from Klumpp & Griffiths 1994: dry flesh 3.23e-7 L^3.4 (g, mm)
    mass: [2.04, 0.10, 3.4],
    mol_c_per_g: 0.033,
    makeup: Makeup {
        c_to_n: 5.0,
        c_to_p: 150.0,
    },
    resp: [0.455 * 60.0, 0.597],
    clears: [0.585, 0.905],
    absorbed: 0.554,
    algae: Some(Algae {
        pmax: [2.944 * 60.0, 0.677],
        ik: 644.0,
        uptake: [1.5, 0.6, 0.06],
        bears_c: [21.0, 30.5],
    }),
    // 1.4 mm a month over the first 17 months
    growth_m_per_day: 0.0014 / 30.0 / 0.9,
    shell: Some([2.05e-5, 3.51]),
    splits_m: None,
    shrinks: false,
    starved: 0.45,
    par: [250.0, 2000.0],
    current: CurrentTaste {
        still: 0.6,
        best: [0.02, 0.20],
        harsh: 0.50,
    },
    level: 0.65,
    height: 0.15,
    body: 0.42,
};

const FEATHER_DUSTER: SettledTraits = SettledTraits {
    name: "Feather duster",
    key: "feather_duster",
    stock_m: 0.050,
    max_m: 0.10,
    least_m: 0.0,
    // A body 80 mm long and 11 mm thick, a sixth of it dry, under a crown of 8 cm
    mass: [1.2, 0.08, 3.0],
    mol_c_per_g: 0.035,
    makeup: Makeup {
        c_to_n: 4.5,
        c_to_p: 120.0,
    },
    resp: [8.0, 0.80],
    // Sabella spallanzanii, Clapin 1996
    clears: [3.78, 1.0],
    absorbed: 0.60,
    algae: None,
    // A crown of 4.3 cm in 16 weeks
    growth_m_per_day: 0.043 / 112.0,
    shell: None,
    splits_m: None,
    shrinks: false,
    starved: 0.35,
    par: [0.0, 120.0],
    current: CurrentTaste {
        still: 0.7,
        best: [0.02, 0.12],
        harsh: 0.30,
    },
    level: 0.1,
    height: 0.65,
    body: 0.12,
};

impl SettledSpecies {
    pub const ALL: [Self; 3] = [Self::BubbleTip, Self::Crocea, Self::FeatherDuster];

    pub fn traits(self) -> &'static SettledTraits {
        match self {
            Self::BubbleTip => &BUBBLE_TIP,
            Self::Crocea => &CROCEA,
            Self::FeatherDuster => &FEATHER_DUSTER,
        }
    }
}

impl SettledTraits {
    /// Mass (g) of one of `size_m`, see [`Self::mass`].
    pub fn mass_g(&self, size_m: f32) -> f32 {
        self.mass[0] * (size_m / self.mass[1]).powf(self.mass[2])
    }

    fn size_of(&self, mass_g: f32) -> f32 {
        self.mass[1] * (mass_g / self.mass[0]).powf(1.0 / self.mass[2])
    }

    fn normal_c(&self, size_m: f32) -> f64 {
        (self.mass_g(size_m) * self.mol_c_per_g) as f64
    }

    fn shell_mol(&self, size_m: f32) -> f64 {
        const MM: f32 = 1000.0;
        self.shell.map_or(0.0, |[a, b]| {
            (a * (MM * size_m).powf(b) / molar_mass::CACO3) as f64
        })
    }

    /// How well a place suits it, `0..1`, with `par` at midday and water that passes at `speed` (m/s).
    pub fn comfort(&self, par: f32, speed: f32) -> f32 {
        let light = (par / self.par[0].max(1.0)).min(1.0) * (self.par[1] / par.max(1.0)).min(1.0);
        light * self.current.growth(speed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settled {
    pub id: u32,
    pub species: SettledSpecies,
    /// Random number that its colours go by; both halves of an anemone that split have the same.
    pub look: u32,
    /// See [`SettledTraits`].
    pub size_m: f32,
    /// Flesh, and what waits to be built in (`mol`).
    pub soft: Cnp,
    pub store: Cnp,
    /// Lime in the shell (`mol CaCO3`).
    pub shell_mol: f64,
    /// 1 = as many algae as a healthy one has.
    pub symbionts: f32,
    /// How much of its crown a worm has, `0..1`.
    pub crown: f32,
    /// Size at which it will split (m).
    splits_at_m: f32,
    pub patch: usize,
    pub pos: V3,
    /// Way it points, and way it faces, square to that.
    pub up: V3,
    pub facing: V3,
    rng: u32,
}

impl Settled {
    pub fn traits(&self) -> &'static SettledTraits {
        self.species.traits()
    }

    /// Flesh relative to that of a healthy one of its size.
    pub fn condition(&self) -> f32 {
        (self.soft.c / self.traits().normal_c(self.size_m)) as f32
    }

    /// Middle of the open animal.
    pub fn middle(&self) -> V3 {
        add_scaled(self.pos, self.up, self.traits().height * self.size_m)
    }

    fn matter(&self) -> Cnp {
        let mut m = self.soft;
        m.add(self.store);
        m
    }

    fn body(&self) -> (V3, f32) {
        let t = self.traits();
        // Half the height of the middle: what it stands on counts, not what floats above
        let r = t.body * self.size_m;
        (add_scaled(self.pos, self.up, r), r)
    }

    fn stand_on(&mut self, i: usize, baked: &BakedAquascape) {
        /// How far a worm turns from the rock towards the light, and all of them to the front of the tank.
        const UPRIGHT: f32 = 1.0;
        const FORWARD: f32 = 0.35;
        let p = &baked.patches;
        let n = p.normal(i);
        self.patch = i;
        self.pos = p.pos(i);
        self.up = match self.species {
            SettledSpecies::FeatherDuster => normalize([n[0], n[1] + UPRIGHT, n[2] + FORWARD]),
            _ => normalize([n[0], n[1] + FORWARD, n[2]]),
        };
        let turn = std::f32::consts::TAU * unit_24(hash_u32(self.id ^ 0x51f1_5eed));
        self.facing = tangent(self.up, [turn.cos(), 0.0, turn.sin()]);
    }
}

/// The tank as one looks for a place in it.
pub(crate) struct Ground<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub light: &'a LightFieldCache,
    pub chem: &'a BulkChemState,
    pub macroalga: &'a MacroalgaState,
    pub pumps: &'a [PumpConfig],
    /// Share of the light that corals leave to each patch (empty = all), and what they stand on.
    pub shade: [&'a [f32]; 2],
    pub taken: [&'a [bool]; 2],
    /// All that corals fill.
    pub corals: Vec<(V3, f32)>,
}

impl Ground<'_> {
    fn comfort(&self, t: &SettledTraits, i: usize) -> f32 {
        let p = &self.baked.patches;
        let at = p.pos(i);
        let n = p.normal(i);
        let over = add_scaled(at, n, t.height * t.stock_m);
        let Some(cell) = fluid_cell(self.flow, self.chem, over) else {
            return 0.0;
        };
        let par = self.light.bulk_peak_par[cell]
            * self.macroalga.canopy_light.get(cell).unwrap_or(&1.0)
            * under(&self.shade, i);
        t.comfort(par, speed_at(self.flow, at, n))
    }

    /// Whether one of `size_m` can stand on patch `i` beside `others`.
    fn fits(&self, t: &SettledTraits, size_m: f32, i: usize, others: &[(V3, f32)]) -> bool {
        let p = &self.baked.patches;
        let field = &self.baked.field;
        let tank = &field.tank;
        let at = p.pos(i);
        let n = p.normal(i);
        let middle = add_scaled(at, n, t.height * size_m);
        let r = 0.5 * size_m;
        let body = add_scaled(at, n, t.body * size_m);
        PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock
            && n[1] > t.level
            && self
                .taken
                .iter()
                .all(|b| !b.get(i).copied().unwrap_or(false))
            && at[1] > field.sand_height(at[0], at[2]) + SAND_M
            && middle[1] < tank.water_surface_y - SURFACE_M
            && middle[0].min(tank.length_x - middle[0]) > r
            && middle[2].min(tank.depth_z - middle[2]) > r
            && field.eval_rock_sdf(middle) > OPEN * t.height.min(1.0) * r
            && self.pumps.iter().all(|q| dist(q.position, at) > PUMP_M + r)
            && (self.corals.iter().chain(others))
                .all(|(q, s)| dist(*q, body) > s + t.body * size_m + APART_M)
    }
}

fn under(shade: &[&[f32]; 2], i: usize) -> f32 {
    shade
        .iter()
        .map(|s| s.get(i).copied().unwrap_or(1.0))
        .product()
}

/// The parts of the tank that they live on and give back to.
pub struct Reef<'a> {
    pub baked: &'a BakedAquascape,
    pub flow: &'a FlowFieldCache,
    pub light: &'a LightFieldCache,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    /// Light now relative to midday, and the share of it that corals leave to each patch.
    pub light_mult: f32,
    pub shade: [&'a [f32]; 2],
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
}

/// Nutrients asked of a water cell.
#[derive(Clone, Copy, Debug)]
struct Request {
    animal: usize,
    bulk: usize,
    want: [f32; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SettledTelemetry {
    pub alive: usize,
    /// Largest one.
    pub size_cm: f32,
    /// Lowest condition and fewest algae of any of them (1 = healthy).
    pub condition: f32,
    pub symbionts: f32,
    pub splits: u32,
    pub died: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SettledState {
    pub animals: Vec<Settled>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, and gained from (+) or
    /// given to (-) the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub gained: Cnp,
    pub eaten_g: f64,
    /// Splits, crowns thrown off and deaths by species.
    #[serde(with = "crate::per_species")]
    pub splits: [u32; SettledSpecies::ALL.len()],
    pub crowns_lost: u32,
    #[serde(with = "crate::per_species")]
    pub died: [u32; SettledSpecies::ALL.len()],
    /// Alkalinity and oxygen owed to the water for the nutrients it gave (`mol`), and to which cell.
    due: [f64; 2],
    due_cell: usize,
    next_id: u32,
    since_look_s: f32,
    /// Patches that they stand on (empty = none).
    pub blocked: Vec<bool>,
    /// Share of the light that they leave to each patch (empty = all).
    pub patch_light: Vec<f32>,
    /// Changes with where they are and how large.
    pub revision: u32,
    /// Flesh of the dead, and the patch it lies on.
    #[serde(skip)]
    pub fallen: Vec<(usize, Cnp)>,
    #[serde(skip)]
    pending: Vec<Request>,
}

/// [`SettledState`] in saves of versions 35 to 45, with arrays instead of lists.
#[derive(Deserialize)]
pub(crate) struct SettledStateV45 {
    animals: Vec<Settled>,
    imported: Cnp,
    exported: Cnp,
    gained: Cnp,
    eaten_g: f64,
    splits: [u32; 3],
    crowns_lost: u32,
    died: [u32; 3],
    due: [f64; 2],
    due_cell: usize,
    next_id: u32,
    since_look_s: f32,
    blocked: Vec<bool>,
    patch_light: Vec<f32>,
    revision: u32,
}

impl From<SettledStateV45> for SettledState {
    fn from(v: SettledStateV45) -> Self {
        Self {
            animals: v.animals,
            imported: v.imported,
            exported: v.exported,
            gained: v.gained,
            eaten_g: v.eaten_g,
            splits: per_species::padded(&v.splits),
            crowns_lost: v.crowns_lost,
            died: per_species::padded(&v.died),
            due: v.due,
            due_cell: v.due_cell,
            next_id: v.next_id,
            since_look_s: v.since_look_s,
            blocked: v.blocked,
            patch_light: v.patch_light,
            revision: v.revision,
            ..Self::default()
        }
    }
}

impl SettledState {
    pub fn count(&self, species: SettledSpecies) -> usize {
        self.animals.iter().filter(|a| a.species == species).count()
    }

    /// Carbon, nitrogen and phosphorus in all of them (`mol`).
    pub fn total(&self) -> Cnp {
        self.animals.iter().fold(Cnp::default(), |mut t, a| {
            t.add(a.matter());
            t
        })
    }

    pub fn telemetry(&self, species: SettledSpecies) -> SettledTelemetry {
        let mut t = SettledTelemetry {
            splits: self.splits[species as usize],
            died: self.died[species as usize],
            ..Default::default()
        };
        let mine = || self.animals.iter().filter(|a| a.species == species);
        t.alive = mine().count();
        if t.alive > 0 {
            t.size_cm = 100.0 * mine().map(|a| a.size_m).fold(0.0, f32::max);
            t.condition = mine().map(|a| a.condition()).fold(f32::MAX, f32::min);
            t.symbionts = mine().map(|a| a.symbionts).fold(f32::MAX, f32::min);
        }
        t
    }

    /// Spheres that fill their bodies, for animals to walk and corals to grow around.
    pub fn obstacles(&self) -> Vec<(V3, f32)> {
        self.animals.iter().map(Settled::body).collect()
    }

    /// Crowns of anemones, in which clownfishes live; the largest first.
    pub fn anemones(&self) -> Vec<(V3, f32)> {
        let mut all: Vec<_> = (self.animals.iter())
            .filter(|a| a.species == SettledSpecies::BubbleTip)
            .map(|a| (a.middle(), 0.5 * a.size_m))
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all
    }

    /// Put some in where they like it best, or take the largest out, until there are `count`. In a full
    /// tank fewer find a place.
    pub(crate) fn set_count(
        &mut self,
        species: SettledSpecies,
        count: usize,
        ground: &Ground,
        seed: u64,
    ) {
        while self.count(species) > count {
            let largest = (0..self.animals.len())
                .filter(|&k| self.animals[k].species == species)
                .max_by(|&a, &b| (self.animals[a].size_m).total_cmp(&self.animals[b].size_m));
            let a = self.animals.remove(largest.expect("counted"));
            self.exported.add(a.matter());
        }
        let t = species.traits();
        while self.count(species) < count {
            let id = self.next_id + 1;
            let mut rng = hash_u32(seed as u32 ^ id.wrapping_mul(0x9e6c_63d0));
            /// Those in one shop differ in size by up to this much either way.
            const ON_SALE: f32 = 0.10;
            let size_m = t.stock_m * (1.0 + ON_SALE * (2.0 * roll(&mut rng) - 1.0));
            let others = self.obstacles();
            let front = |i: usize| ground.baked.patches.pos_z[i] / ground.baked.field.tank.depth_z;
            let mut best: Option<(f32, usize)> = None;
            for i in 0..ground.baked.patches.len() {
                let chance = CHANCE * roll(&mut rng);
                if !ground.fits(t, size_m, i, &others) {
                    continue;
                }
                let score = ground.comfort(t, i) + FRONT * front(i) + chance;
                if best.is_none_or(|(b, _)| score > b) {
                    best = Some((score, i));
                }
            }
            let Some((_, i)) = best else {
                break;
            };
            self.next_id = id;
            let soft = t.makeup.tissue(t.normal_c(size_m));
            self.imported.add(soft);
            let mut a = Settled {
                id,
                species,
                look: hash_u32(id ^ seed as u32),
                size_m,
                soft,
                store: Cnp::default(),
                shell_mol: t.shell_mol(size_m),
                symbionts: 1.0,
                crown: 1.0,
                splits_at_m: splits_at(t, &mut rng),
                patch: i,
                pos: [0.0; 3],
                up: [0.0, 1.0, 0.0],
                facing: [0.0, 0.0, 1.0],
                rng,
            };
            a.stand_on(i, ground.baked);
            self.animals.push(a);
        }
        self.refresh(ground.baked);
    }

    /// Work out the patches that they stand on.
    fn refresh(&mut self, baked: &BakedAquascape) {
        self.revision = self.revision.wrapping_add(1);
        let p = &baked.patches;
        if self.animals.is_empty() {
            self.blocked.clear();
            self.patch_light.clear();
            return;
        }
        let bodies = self.obstacles();
        let crowns = self.anemones();
        (self.blocked, self.patch_light) = (0..p.len())
            .map(|i| {
                let q = p.pos(i);
                let taken = bodies.iter().any(|(c, r)| dist(*c, q) < *r);
                let shaded = crowns.iter().any(|(c, r)| dist(*c, q) < *r);
                let light = match (taken, shaded) {
                    (true, _) => UNDER_BODY,
                    (_, true) => UNDER_CROWN,
                    _ => 1.0,
                };
                (taken, light)
            })
            .unzip();
    }

    /// The light below them, or `None` if there are none.
    pub(crate) fn shaded_light(&self, light: &LightFieldCache) -> Option<LightFieldCache> {
        (self.patch_light.len() == light.n_patches).then(|| light.dimmed(|i| self.patch_light[i]))
    }

    /// Whether there is nothing to do for them.
    pub(crate) fn is_idle(&self) -> bool {
        self.animals.is_empty() && self.blocked.is_empty() && self.due == [0.0; 2]
    }

    /// Corals were put in or taken out: the keeper finds those a new place that stand in their way.
    pub(crate) fn make_way(&mut self, ground: &Ground) {
        let mut moved = false;
        for k in 0..self.animals.len() {
            let a = &self.animals[k];
            let (body, r) = a.body();
            if ground.corals.iter().all(|(q, s)| dist(*q, body) > s + r) {
                continue;
            }
            let (t, size_m, others) = (a.traits(), a.size_m, self.bodies_but(k));
            let best = (0..ground.baked.patches.len())
                .filter(|&i| ground.fits(t, size_m, i, &others))
                .max_by(|&i, &j| ground.comfort(t, i).total_cmp(&ground.comfort(t, j)));
            if let Some(best) = best {
                self.animals[k].stand_on(best, ground.baked);
                moved = true;
            }
        }
        if moved {
            self.refresh(ground.baked);
        }
    }

    /// The rocks were moved, and they with them.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        for a in &mut self.animals {
            a.stand_on(moves.footing(a.patch), moves.new);
        }
        self.refresh(moves.new);
    }

    /// Feed, make sugar, breathe, grow. Nutrients are only asked for here; [`Self::settle`] must follow once the
    /// water has been transported.
    pub fn step(&mut self, reef: &mut Reef, dt_s: f32, flux: &mut [f32]) {
        self.pending.clear();
        let mut out = BulkFlux::new(flux, reef.chem.bulk_dims.len());
        let [ta, o2] = std::mem::take(&mut self.due);
        out.give(SP_TA, self.due_cell, ta as f32);
        out.give(SP_O2, self.due_cell, o2 as f32);
        self.since_look_s += dt_s;

        let mut animals = std::mem::take(&mut self.animals);
        for (k, a) in animals.iter_mut().enumerate() {
            let before = a.matter();
            self.live(k, a, reef, dt_s, &mut out);
            self.gained.add(a.matter());
            self.gained.add(before.scaled(-1.0));
        }
        let mut k = 0;
        while k < animals.len() {
            let a = &animals[k];
            let t = a.traits();
            if a.size_m >= t.least_m && a.condition() > t.starved {
                k += 1;
                continue;
            }
            let a = animals.remove(k);
            self.gained.add(a.matter().scaled(-1.0));
            self.fallen.push((a.patch, a.matter()));
            self.died[a.species as usize] += 1;
            self.pending.retain(|r| r.animal != k);
            for r in &mut self.pending {
                r.animal -= (r.animal > k) as usize;
            }
            // Give its place back at the next look
            self.since_look_s = LOOKS_EVERY_S;
        }
        self.animals = animals;
    }

    fn live(&mut self, k: usize, a: &mut Settled, reef: &mut Reef, dt_s: f32, out: &mut BulkFlux) {
        let t = a.traits();
        let nb = reef.chem.bulk_dims.len();
        let days = dt_s / SECONDS_PER_DAY;
        let home = reef.baked.patches.bulk_cell_idx[a.patch] as usize;
        let mass = t.mass_g(a.size_m) * a.condition().min(1.0);
        let by_mass = |[at_one, exp]: [f32; 2]| at_one * mass.powf(exp);

        // It reaches into several water cells: around its middle, each with a share of what it does
        let side = crate::vec3::cross(a.up, a.facing);
        let middle = a.middle();
        /// How far off the middle they are asked for, relative to the size.
        const ASIDE: f32 = 0.3;
        let spots = [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
        let cells = spots.map(|[u, v]| {
            let q: V3 = std::array::from_fn(|x| {
                middle[x] + ASIDE * a.size_m * (u * a.facing[x] + v * side[x])
            });
            fluid_cell(reef.flow, reef.chem, q).unwrap_or(home)
        });
        let share = 1.0 / cells.len() as f32;
        let mean = |of: &dyn Fn(usize) -> f32| cells.iter().map(|&c| of(c)).sum::<f32>() * share;
        let temp = mean(&|c| reef.temp_c[c]);
        let speed = speed_at(reef.flow, a.pos, a.up);
        let exchange = t.current.exchange(speed);

        // Drifting particles
        let water_m3 =
            reef.flow.bulk_fluid_frac.iter().sum::<f32>() * reef.chem.bulk_dims.dx.powi(3);
        let clears = by_mass(t.clears) * L_H * a.crown * t.current.open(speed);
        // A full store has no room for more
        let full = store_full(t, a);
        let caught = reef
            .ecology
            .take_drifting(1.0 - (-clears * (1.0 - full) * dt_s / water_m3).exp());
        self.eaten_g += caught as f64;
        let food = Cnp::of_food(caught, &reef.ecology.detritus_params);
        a.store.add(food.scaled(t.absorbed));
        let waste = food.scaled(1.0 - t.absorbed);
        leave_waste(reef.ecology, reef.macroalga, reef.baked, a.patch, waste);

        // Breath, and the sugars of the algae
        let breath = 1.0 - CROWN_BREATH * (1.0 - a.crown);
        let resp = by_mass(t.resp)
            * UMOL_H
            * breath
            * exchange
            * q10_from(RESP_Q10, temp, RESP_AT_C)
            * dt_s;
        let mut gross = [0.0; 5];
        if let Some(algae) = &t.algae {
            let shade = under(&reef.shade, a.patch);
            let f_t = best_at(temp, BEST_C, WARMTH_WIDTH_C);
            let pigment = crate::coral_tissue::pigment(a.symbionts);
            let most = by_mass(algae.pmax) * UMOL_H * pigment * f_t * exchange * dt_s;
            let room = |have: f64, per_c: f64| {
                (1.0 - have * per_c / (STORE * t.normal_c(a.size_m))).clamp(0.0, 1.0) as f32
            };
            let hungry = [
                room(a.store.n, t.makeup.c_to_n),
                room(a.store.n, t.makeup.c_to_n),
                room(a.store.p, t.makeup.c_to_p),
            ];
            for (g, &c) in gross.iter_mut().zip(&cells) {
                let canopy = reef.macroalga.canopy_light.get(c).unwrap_or(&1.0);
                let par = reef.light.bulk_peak_par[c] * canopy * shade * reef.light_mult;
                *g = share * most * (par / algae.ik).tanh() * t.current.lit(speed);
                let want: [f32; 3] = std::array::from_fn(|s| {
                    let conc = reef.chem.conc[NUTRIENTS[s] * nb + c].max(0.0);
                    share
                        * algae.uptake[s]
                        * mass
                        * UMOL_H
                        * hungry[s]
                        * f_t
                        * exchange
                        * monod(conc, HALF_UPTAKE[s])
                        * dt_s
                });
                for (s, sp) in NUTRIENTS.into_iter().enumerate() {
                    out.take(sp, c, want[s]);
                }
                self.pending.push(Request {
                    animal: k,
                    bulk: c,
                    want,
                });
            }
            let [warm, cold] = [algae.bears_c[1], algae.bears_c[0]];
            let stress = BLEACH_PER_C * ((temp - warm).max(0.0) + (cold - temp).max(0.0));
            a.symbionts = symbionts(a.symbionts, 1.0, RECOVERY_DAYS, stress, days);
        }
        for (&g, &c) in gross.iter().zip(&cells) {
            let net = g - share * resp;
            out.fix_carbon(c, net);
            a.store.c += net as f64;
        }
        // It lives off its flesh when the store is empty
        if a.store.c < 0.0 {
            let burnt = t.makeup.tissue((-a.store.c).min(0.5 * a.soft.c));
            a.soft.add(burnt.scaled(-1.0));
            a.store.add(burnt);
        }

        // Ammonia eats away at it
        let nh3 = reef.chem.nh3_mg_l(home, reef.temp_c[home]);
        /// Condition at which it kills an anemone, which hunger alone only makes smaller. Assumed.
        const POISONED: f32 = 0.35;
        let lost = nh3_wasting(nh3, NH3_LC50_INVERTEBRATE, t.starved.max(POISONED), days);
        let lost = a.soft.scaled(lost);
        a.soft.add(lost.scaled(-1.0));
        let mut water = out.at(home);
        water.take_up(lost, 0.0);

        // New flesh, as far as all of it is there and there is a use for it
        let omega = reef.chem.omega_arag[home];
        let lime = if t.shell.is_some() {
            (omega - LEAST_SHELL_OMEGA).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let longer = t.growth_m_per_day * (1.0 - a.size_m / t.max_m).max(0.0) * lime * days;
        let larger = a.size_m + longer;
        let pace = t.normal_c(larger) - t.normal_c(a.size_m)
            + FATTENS_PER_DAY * days as f64 * t.normal_c(a.size_m);
        let wanted = (FULL as f64 * t.normal_c(larger) - a.soft.c).clamp(0.0, pace);
        let built = wanted
            .min(a.store.c)
            .min(a.store.n * t.makeup.c_to_n)
            .min(a.store.p * t.makeup.c_to_p)
            .max(0.0);
        let built = t.makeup.tissue(built);
        a.soft.add(built);
        a.store.add(built.scaled(-1.0));
        if a.condition() > GROWS_FROM && longer > 0.0 {
            let was = t.shell_mol(a.size_m);
            // No further than the flesh reaches
            let filled = t.size_of((a.soft.c as f32 / GROWS_FROM) / t.mol_c_per_g);
            a.size_m = larger.min(filled).max(a.size_m);
            let shell = t.shell_mol(a.size_m) - was;
            a.shell_mol += shell;
            water.harden(shell);
        } else if t.shrinks && a.condition() < SHRINKS_BELOW {
            a.size_m = t.size_of((a.soft.c as f32 / SHRINKS_BELOW) / t.mol_c_per_g);
        }

        // What the store cannot hold leaves
        let normal = t.makeup.tissue(STORE * t.normal_c(a.size_m));
        let over = Cnp {
            c: (a.store.c - normal.c).max(0.0),
            n: (a.store.n - normal.n).max(0.0),
            p: (a.store.p - normal.p).max(0.0),
        };
        a.store.add(over.scaled(-1.0));
        // Sugar of the algae as mucus; the worm has none and burns what it cannot use
        if t.algae.is_some() {
            let dissolved = reef.ecology.shed_mucus(over.c);
            water.give(SP_DOC, dissolved);
            water.take_up(Cnp { c: 0.0, ..over }, 0.0);
        } else {
            water.take_up(over, 0.0);
        }

        // The crown of a worm
        if a.species == SettledSpecies::FeatherDuster {
            a.crown = (a.crown + days / CROWN_DAYS).min(1.0);
            if a.condition() < DROPS_CROWN_AT && a.crown > CROWN_GROWN {
                a.crown = CROWN_STUB;
                self.crowns_lost += 1;
                let gone = a.soft.scaled(CROWN_TISSUE);
                a.soft.add(gone.scaled(-1.0));
                leave_waste(reef.ecology, reef.macroalga, reef.baked, a.patch, gone);
            }
        }
        self.due_cell = home;
    }

    /// Ammonium, nitrate and phosphate (`mol`) that they still ask of cell `bulk`.
    pub(crate) fn asked_of(&self, bulk: usize) -> [f32; 3] {
        (self.pending.iter().filter(|r| r.bulk == bulk))
            .fold([0.0; 3], |a, r| std::array::from_fn(|s| a[s] + r.want[s]))
    }

    /// Book the nutrients the water really gave; see `CoralState::settle`, which must follow.
    pub(crate) fn settle(
        &mut self,
        shortfall: &mut [f32],
        others: impl Fn(usize) -> [f32; 3],
        n_bulk: usize,
    ) -> [(usize, f64); 3] {
        let asked: Vec<[f32; 3]> = (self.pending.iter())
            .map(|r| {
                let (mine, others) = (self.asked_of(r.bulk), others(r.bulk));
                std::array::from_fn(|s| mine[s] + others[s])
            })
            .collect();
        let mut shortfall = Shortfall::new(NUTRIENTS, n_bulk, shortfall);
        for (r, asked) in std::mem::take(&mut self.pending).iter().zip(asked) {
            let got = shortfall.bear(r.bulk, r.want, asked);
            let m = Cnp {
                c: 0.0,
                n: got[0] + got[1],
                p: got[2],
            };
            self.animals[r.animal].store.add(m);
            self.gained.add(m);
            let (ta, o2) = uptake_dues(got[0], got[1], got[2]);
            self.due[0] += ta;
            self.due[1] += o2;
        }
        shortfall.missed()
    }

    /// Book all that they asked for, in water that has enough of it.
    pub fn settle_all(&mut self, n_bulk: usize) {
        let mut none = vec![0.0; N_SPECIES * n_bulk];
        self.settle(&mut none, |_| [0.0; 3], n_bulk);
    }

    /// Whether it is time for [`Self::look_around`].
    pub(crate) fn is_restless(&self) -> bool {
        self.since_look_s >= LOOKS_EVERY_S - 1.0
            && !(self.animals.is_empty() && self.blocked.is_empty())
    }

    /// Once a day: anemones that have grown large enough split, and those that are not at ease creep on.
    pub(crate) fn look_around(&mut self, ground: &Ground) {
        self.since_look_s = 0.0;
        for k in 0..self.animals.len() {
            let t = self.animals[k].traits();
            if t.splits_m.is_none() {
                continue;
            }
            self.split(k, ground);
            self.creep(k, ground);
        }
        self.refresh(ground.baked);
    }

    fn bodies_but(&self, k: usize) -> Vec<(V3, f32)> {
        let others = self.animals.iter().enumerate().filter(|(j, _)| *j != k);
        others.map(|(_, a)| a.body()).collect()
    }

    fn creep(&mut self, k: usize, ground: &Ground) {
        let others = self.bodies_but(k);
        let (t, size_m) = (self.animals[k].traits(), self.animals[k].size_m);
        let start = self.animals[k].patch;
        // Corals may have grown into it
        let fits = ground.fits(t, size_m, start, &others);
        let at_ease = if fits { ground.comfort(t, start) } else { 0.0 };
        let mut at = (at_ease, start);
        if at.0 >= UNEASY {
            return;
        }
        // All the rock and glass that it can explore in that time
        let p = &ground.baked.patches;
        let away = |i: usize| dist(p.pos(i), self.animals[k].pos);
        let mut seen = BTreeSet::from([start]);
        let mut edge = vec![start];
        while let Some(i) = edge.pop() {
            for &j in p.neighbors(i) {
                let j = j as usize;
                if away(j) < CREEPS_M && seen.insert(j) {
                    edge.push(j);
                }
            }
        }
        for i in seen {
            let comfort = ground.comfort(t, i);
            let than = at.0 + if at.1 == start { BETTER_BY } else { 0.0 };
            if comfort > than && ground.fits(t, size_m, i, &others) {
                at = (comfort, i);
            }
        }
        if at.1 != start {
            self.animals[k].stand_on(at.1, ground.baked);
        }
    }

    fn split(&mut self, k: usize, ground: &Ground) {
        let a = &self.animals[k];
        let t = a.traits();
        if a.size_m < a.splits_at_m {
            return;
        }
        /// The halves pull apart to within so many diameters of a half.
        const APART: f32 = 2.5;
        let half = t.size_of(0.5 * t.mass_g(a.size_m));
        let mut others = self.bodies_but(k);
        others.push((add_scaled(a.pos, a.up, t.body * half), t.body * half));
        let p = &ground.baked.patches;
        let away = |i: usize| dist(p.pos(i), a.pos);
        let site = (0..p.len())
            .filter(|&i| away(i) < APART * half && ground.fits(t, half, i, &others))
            .min_by(|&x, &y| away(x).total_cmp(&away(y)));
        let Some(site) = site else {
            return;
        };
        let a = &mut self.animals[k];
        a.soft = a.soft.scaled(0.5);
        a.store = a.store.scaled(0.5);
        a.size_m = half;
        a.splits_at_m = splits_at(t, &mut a.rng);
        self.next_id += 1;
        let mut twin = a.clone();
        twin.id = self.next_id;
        twin.rng = hash_u32(a.rng ^ twin.id);
        twin.splits_at_m = splits_at(t, &mut twin.rng);
        twin.stand_on(site, ground.baked);
        self.splits[twin.species as usize] += 1;
        self.animals.push(twin);
    }
}

fn splits_at(t: &SettledTraits, rng: &mut u32) -> f32 {
    t.splits_m
        .map_or(f32::MAX, |[a, b]| a + (b - a) * roll(rng))
}

/// How full the store is of what it has least room for, `0..1`: one that is well fed and cannot grow stops
/// catching food.
fn store_full(t: &SettledTraits, a: &Settled) -> f32 {
    if a.condition() < GROWS_FROM {
        return 0.0;
    }
    let normal = STORE * t.normal_c(a.size_m);
    let least = (a.store.c)
        .min(a.store.n * t.makeup.c_to_n)
        .min(a.store.p * t.makeup.c_to_p);
    (least / normal).clamp(0.0, 1.0) as f32
}
