//! Fishes. The first is the firefish, *Nemateleotris magnifica*, a dartfish of up to 9 cm from
//! Indo-Pacific reefs that is often kept in small tanks.
//!
//! By day it hovers over its hole and eats what drifts by; at night it lies in the hole. Food
//! passes through the gut; the fish absorbs what it needs, breathes out carbon, excretes the
//! nitrogen and phosphorus it does not build in, and drops the rest over the ground below. It grows
//! all its life, ever more slowly, and one that finds too little gets thin and dies.
//!
//! Skin parasites and slime build up on it, which bothers it but does no harm here; a cleaner shrimp
//! picks them off and gets a little food from it.
//!
//! Carbon, nitrogen and phosphorus are followed exactly ([`FishState::total`]).
//!
//! Sources: size, mass from length, diet and life in pairs, FishBase; metabolism of reef fishes at
//! rest and its dependence on mass and temperature, Barneche et al. 2014 (Ecol. Lett. 17, 1067).
//! Constants marked "assumed" have no measurement of this species behind them.

use reef_kernels::chem::{SP_DIC, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::fish;
use reef_procgen::fish_rig::{place, seen_from, Drive};
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::ecology::{leave_waste, EcologyState};
use crate::fish_swim::{Chart, Motion, Sea, Station, Swimmer, Territory};
use crate::flow::FlowFieldCache;
use crate::macroalga::{Cnp, MacroalgaState};
use crate::shrimp::ShrimpState;
use crate::shrimp_swim::Water;

type V3 = [f32; 3];

/// Fresh mass (g) = `MASS_A * L^MASS_B`, L in cm from the snout to the end of the tail.
const MASS_A: f32 = 0.00389;
const MASS_B: f32 = 3.12;
/// Tissue: carbon per fresh mass (`mol/g`), molar C:N and, with the bones, C:P (assumed, usual for
/// small fishes).
const SOFT_C: f32 = 0.0095;
const C_TO_N: f64 = 4.4;
const C_TO_P: f64 = 42.0;

/// Respiration at rest: exp(-5.71) g C per day at 1 g and 20 C, its exponent and activation energy
/// (eV); how much more an active fish uses, and the part left when it starves (assumed).
const REST_G_C: f32 = 0.003_31;
const RESP_EXP: f32 = 0.76;
const RESP_EV: f32 = 0.589;
const ACTIVE: f32 = 1.35;
const RESP_STARVED: f32 = 0.5;
/// Most it eats per day (g dry at 1 g fresh, with the same exponent) and how long food stays in the
/// gut (days, assumed).
const RATION: f32 = 0.045;
const GUT_DAYS: f32 = 0.2;
/// Share of its food that it digests (assumed; usual for flesh and prepared food).
const DIGEST: f64 = 0.80;
/// Share of the food drifting in the tank that a hungry 6 cm fish snaps up per day of full light
/// (assumed: it sees and takes a crumb within an hour or so).
const CATCH_PER_DAY: f32 = 24.0;

/// Tissue relative to a normal fish of its length: the most it stores, and where it dies (assumed).
const FULL: f32 = 1.2;
const STARVED: f32 = 0.5;
/// Growth in length: share of the way to its full size per year when well fed (assumed).
const GROWTH_PER_YEAR: f32 = 1.2;

/// Parasites and slime come back within about this time (days); how often a cleaner picks them off,
/// what it leaves, and the share of the tissue that it takes as slime (assumed).
const ITCH_DAYS: f32 = 4.0;
const CLEANINGS_PER_DAY: f32 = 4.0;
const ITCH_LEFT: f32 = 0.3;
const SLIME: f64 = 0.0004;
/// Its droppings fall to the ground within this distance (m).
const DROP_M: f32 = 0.14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FishSpecies {
    /// Firefish, *Nemateleotris magnifica*.
    Firefish,
}

/// Everything that tells one species from another.
#[derive(Clone, Copy, Debug)]
pub struct FishTraits {
    pub name: &'static str,
    /// Length (m) from the snout to the end of the tail: when bought, and at most.
    pub stock_m: f32,
    pub max_m: f32,
    /// How many this tank can hold. Firefish live in pairs and fight others of their kind.
    pub most: usize,
}

impl FishSpecies {
    pub const ALL: [Self; 1] = [Self::Firefish];

    pub const fn traits(self) -> &'static FishTraits {
        match self {
            Self::Firefish => &FishTraits {
                name: "Firefish",
                stock_m: 0.060,
                max_m: 0.090,
                most: 2,
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fish {
    pub id: u32,
    pub species: FishSpecies,
    pub length_m: f32,
    /// Tissue, digestible food in the gut and the rest of it (`mol`).
    pub soft: Cnp,
    pub gut: Cnp,
    pub waste: Cnp,
    /// How much parasites and old slime bother it, 0..1.
    pub itch: f32,
    pub home: Territory,
    /// The middle of its body, and where its snout points.
    pub pos: V3,
    pub nose: V3,
    /// What it is about in the viewer.
    #[serde(skip)]
    pub motion: Motion,
    /// Times the simulation itself has moved it (rather than the viewer).
    moves: u32,
    rng: u32,
}

impl Fish {
    pub fn fresh_g(&self) -> f32 {
        fresh_mass_g(self.length_m) * self.condition()
    }

    /// Tissue relative to a normal fish of this length.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / soft_c_mol(self.length_m)
    }

    fn matter(&self) -> Cnp {
        let mut t = self.soft;
        t.add(self.gut);
        t.add(self.waste);
        t
    }

    /// Dry food (g) that still fits in.
    fn room_g(&self, mol_c_per_g: f32) -> f32 {
        let held = (self.gut.c + self.waste.c) as f32 / mol_c_per_g;
        let wants = ((FULL - self.condition()) / 0.1).clamp(0.1, 1.0);
        let ration = RATION * fresh_mass_g(self.length_m).powf(RESP_EXP);
        (ration * GUT_DAYS * wants - held).max(0.0)
    }

    fn random(&mut self) -> f32 {
        self.rng = hash_u32(self.rng.wrapping_add(0x9e37_79b9));
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// How the viewer's rig is to hold it.
    pub fn drive(&self) -> Drive {
        Drive {
            pos: self.pos,
            nose: self.nose,
            lean: self.motion.lean,
            length_m: self.length_m,
            fins: self.motion.fins,
            flicks: self.motion.flicks,
            gape: self.motion.gape,
            dead: false,
        }
    }

    /// A place on its flank to hold on to, `s` body lengths from the snout: the point, the way out
    /// from the skin, and the way towards the snout.
    pub(crate) fn holdfast(&self, s: f32, side: f32) -> (V3, V3, V3) {
        let d = self.drive();
        let (p, n) = fish::flank(s, side);
        let at = place(&d, p);
        let out = place(&d, std::array::from_fn(|k| p[k] + n[k]));
        let normal = std::array::from_fn(|k| (out[k] - at[k]) / d.length_m);
        (at, normal, self.nose)
    }

    /// Which of its sides (1 = its `x`) `p` is on.
    pub(crate) fn side_towards(&self, p: V3) -> f32 {
        seen_from(&self.drive(), p)[0].signum()
    }

    /// The shrimp by which it holds still to be cleaned.
    pub fn asks(&self) -> Option<u32> {
        self.motion.asks()
    }
}

fn fresh_mass_g(length_m: f32) -> f32 {
    MASS_A * (length_m * 100.0).powf(MASS_B)
}

fn soft_c_mol(length_m: f32) -> f32 {
    fresh_mass_g(length_m) * SOFT_C
}

fn soft_tissue(c: f64) -> Cnp {
    Cnp {
        c,
        n: c / C_TO_N,
        p: c / C_TO_P,
    }
}

/// Numbers of one species.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FishTelemetry {
    pub alive: usize,
    /// Longest one, and its fresh mass.
    pub length_mm: f32,
    pub fresh_g: f32,
    /// Lowest condition of any of them (1 = normal).
    pub condition: f32,
    /// Food taken (g dry) and visits to cleaners so far.
    pub eaten_g: f64,
    pub cleanings: u32,
    pub starved: u32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Tally {
    eaten_g: f64,
    cleanings: u32,
    starved: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FishState {
    pub fishes: Vec<Fish>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and
    /// given back to the tank, its cleaners and scavengers.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    tally: [Tally; 1],
    next_id: u32,
    /// Derived from the geometry and the corals; empty until needed.
    #[serde(skip)]
    chart: Chart,
}

/// The parts of the tank a fish lives on and gives back to.
pub struct Waters<'a> {
    pub baked: &'a BakedAquascape,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
    pub shrimps: &'a mut ShrimpState,
}

impl FishState {
    pub fn count(&self, species: FishSpecies) -> usize {
        self.fishes.iter().filter(|f| f.species == species).count()
    }

    /// Put fishes of a species in, or take the largest out, until there are `count` (or as many
    /// as the tank can hold). Needs [`Self::prepare`].
    pub fn set_count(
        &mut self,
        species: FishSpecies,
        count: usize,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        seed: u64,
    ) {
        while self.count(species) > count {
            let largest = (0..self.fishes.len())
                .filter(|&i| self.fishes[i].species == species)
                .max_by(|&a, &b| self.fishes[a].length_m.total_cmp(&self.fishes[b].length_m));
            let f = self.fishes.remove(largest.expect("counted"));
            self.exported.add(f.matter());
        }
        while self.count(species) < count.min(species.traits().most) {
            self.next_id += 1;
            let rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x4f1b_bcdd));
            let spread = (rng >> 8) as f32 / (1u32 << 24) as f32;
            let length_m = species.traits().stock_m * (0.95 + 0.10 * spread);
            let kin = self.fishes.iter().find(|f| f.species == species);
            let kin = kin.map(|f| f.home.hole);
            let room = species.traits().max_m;
            let Some(home) = Territory::find(baked, flow, &self.chart, room, kin, rng) else {
                break;
            };
            let soft = soft_tissue(soft_c_mol(length_m) as f64);
            self.imported.add(soft);
            self.fishes.push(Fish {
                id: self.next_id,
                species,
                length_m,
                soft,
                gut: Cnp::default(),
                waste: Cnp::default(),
                itch: 0.5,
                pos: home.places[0],
                nose: [0.0, 0.0, 1.0],
                home,
                motion: Motion::default(),
                moves: 0,
                rng,
            });
        }
    }

    /// Carbon, nitrogen and phosphorus in all fishes (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for f in &self.fishes {
            t.add(f.matter());
        }
        t
    }

    pub fn telemetry(&self, species: FishSpecies) -> FishTelemetry {
        let of_kind = || self.fishes.iter().filter(|f| f.species == species);
        let largest = of_kind().max_by(|a, b| a.length_m.total_cmp(&b.length_m));
        let t = self.tally[species as usize];
        FishTelemetry {
            alive: of_kind().count(),
            length_mm: largest.map_or(0.0, |f| f.length_m * 1000.0),
            fresh_g: largest.map_or(0.0, |f| f.fresh_g()),
            condition: of_kind()
                .map(|f| f.condition())
                .reduce(f32::min)
                .unwrap_or(0.0),
            eaten_g: t.eaten_g,
            cleanings: t.cleanings,
            starved: t.starved,
        }
    }

    /// Forget where there is open water, after corals have grown or gone.
    pub(crate) fn corals_changed(&mut self) {
        self.chart = Chart::default();
    }

    /// Map the open water, unless that is known. `balls` are the corals. A fish whose hole has
    /// been overgrown looks for another.
    pub(crate) fn prepare(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        balls: impl FnOnce() -> Vec<(V3, f32)>,
    ) {
        if self.chart.is_drawn() {
            return;
        }
        self.chart = Chart::draw(baked, balls());
        for i in 0..self.fishes.len() {
            if self.fishes[i].home.is_open(baked, &self.chart) {
                continue;
            }
            let f = &self.fishes[i];
            let others = self.fishes.iter().filter(|o| o.id != f.id);
            let kin = others.map(|o| o.home.hole).next();
            let room = f.species.traits().max_m;
            let found = Territory::find(baked, flow, &self.chart, room, kin, f.rng);
            // With no other hole left it stays with the old one
            if let Some(home) = found {
                self.fishes[i].home = home;
                self.fishes[i].motion = Motion::default();
            }
        }
    }

    /// Feed, digest, grow, and visit the cleaners. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(&mut self, tank: &mut Waters, light_mult: f32, dt_s: f32, flux: &mut [f32]) {
        let days = dt_s / 86_400.0;
        let mut fishes = std::mem::take(&mut self.fishes);
        for f in &mut fishes {
            if dt_s >= 120.0 {
                // Too fast for the viewer: at its place by day, in its hole at night
                f.moves = f.moves.wrapping_add(1);
                f.motion = Motion::default();
                let day = light_mult > 0.05;
                f.pos = if day { f.home.places[0] } else { f.home.hole };
                f.nose = f.home.out;
            }
            self.feed(f, tank, light_mult, days);
            self.metabolize(f, tank, days, flux);
            self.be_cleaned(f, tank, light_mult, days);
        }
        fishes.retain(|f| {
            let alive = f.condition() > STARVED;
            if !alive {
                self.tally[f.species as usize].starved += 1;
                let below = ground_below(tank.baked, f.pos, 0.5);
                tank.shrimps
                    .lay_out_fish(f.matter(), f.length_m, below, f.nose, tank.baked);
                self.returned.add(f.matter());
            }
            alive
        });
        self.fishes = fishes;
    }

    fn feed(&mut self, f: &mut Fish, tank: &mut Waters, light_mult: f32, days: f32) {
        // It hunts by eye
        let sight = (light_mult / 0.3).clamp(0.0, 1.0);
        let size = (f.length_m / 0.06).powi(2);
        let mol = tank.ecology.detritus_params;
        let drifting = &mut tank.ecology.suspended_detritus_g;
        let caught = 1.0 - (-CATCH_PER_DAY * sight * size * days).exp();
        let g = (*drifting * caught).min(f.room_g(mol.mol_c_per_g));
        *drifting -= g;
        let m = Cnp {
            c: (g * mol.mol_c_per_g) as f64,
            n: (g * mol.mol_n_per_g) as f64,
            p: (g * mol.mol_p_per_g) as f64,
        };
        self.eaten.add(m);
        self.tally[f.species as usize].eaten_g += g as f64;
        f.gut.add(m.scaled(DIGEST));
        f.waste.add(m.scaled(1.0 - DIGEST));
    }

    /// Digest, breathe, grow, excrete and defecate.
    fn metabolize(&mut self, f: &mut Fish, tank: &mut Waters, days: f32, flux: &mut [f32]) {
        let nb = tank.chem.bulk_dims.len();
        let (x, y, z) = tank.chem.bulk_dims.world_to_clamped_cell(f.pos);
        let cell = open_cell(tank.chem, [x, y, z], tank.baked, f.home.mouth);
        let passed = 1.0 - (-(days / GUT_DAYS) as f64).exp();
        let digested = f.gut.scaled(passed);
        let mut feces = f.waste.scaled(passed);
        f.gut.add(digested.scaled(-1.0));
        f.waste.add(feces.scaled(-1.0));

        let fed = ((f.condition() - STARVED) / (1.0 - STARVED)).clamp(0.0, 1.0);
        let resp = (resting_mol_c_day(fresh_mass_g(f.length_m), tank.temp_c[cell])
            * ACTIVE
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * days) as f64;
        let normal = soft_c_mol(f.length_m) as f64;
        let wanted = (FULL as f64 * normal - f.soft.c).max(0.0) + resp;
        let used = digested.scaled((wanted / digested.c.max(1e-30)).min(1.0));
        let mut surplus = digested;
        surplus.add(used.scaled(-1.0));
        feces.add(surplus);

        // Tissue keeps its composition; what does not fit is burnt or excreted
        let build = if used.c > resp {
            (used.c - resp).min(used.n * C_TO_N).min(used.p * C_TO_P)
        } else {
            (used.c - resp).max(-0.5 * f.soft.c)
        };
        let grown = soft_tissue(build);
        f.soft.add(grown);
        let mut out = used;
        out.add(grown.scaled(-1.0));
        let mut give = |sp: usize, v: f64| flux[sp * nb + cell] += v as f32;
        give(SP_DIC, out.c);
        give(SP_O2, -out.c);
        give(SP_TAN, out.n);
        give(SP_PO4, out.p);
        give(SP_TA, out.n - out.p);

        // A well-filled fish gets longer
        let filled = ((f.condition() - 1.0) / 0.05).clamp(0.0, 1.0);
        let left = (f.species.traits().max_m - f.length_m).max(0.0);
        f.length_m += left * (1.0 - (-GROWTH_PER_YEAR / 365.0 * days * filled).exp());

        let spot = f.home.places[0];
        let near = 0.3 + 0.7 * f.random();
        let turn = std::f32::consts::TAU * f.random();
        let at = [
            spot[0] + DROP_M * near * turn.cos(),
            spot[1],
            spot[2] + DROP_M * near * turn.sin(),
        ];
        let below = ground_below(tank.baked, at, 0.05);
        leave_waste(tank.ecology, tank.macroalga, tank.baked, below, feces);
        self.returned.add(out);
        self.returned.add(feces);
    }

    fn be_cleaned(&mut self, f: &mut Fish, tank: &mut Waters, light_mult: f32, days: f32) {
        f.itch += (1.0 - f.itch) * (1.0 - (-days / ITCH_DAYS).exp());
        let rate = CLEANINGS_PER_DAY * light_mult.clamp(0.0, 1.0) * f.itch;
        if f.random() > 1.0 - (-rate * days).exp() {
            return;
        }
        let slime = f.soft.scaled(SLIME * f.itch as f64);
        if tank.shrimps.clean(slime, f.random()) {
            f.soft.add(slime.scaled(-1.0));
            self.returned.add(slime);
            f.itch *= ITCH_LEFT;
            self.tally[f.species as usize].cleanings += 1;
        }
    }

    /// Frame-rate swimming for the viewer, on its own copy of the tank.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance_visual(
        &mut self,
        baked: &BakedAquascape,
        flow: &FlowFieldCache,
        light: f32,
        food_g: f32,
        threats: &[(V3, f32)],
        cleaners: &[Station],
        water: &Water,
        dt_real_s: f32,
    ) {
        let dt = dt_real_s.clamp(0.0, 0.08);
        if !self.chart.is_drawn() || dt == 0.0 {
            return;
        }
        for i in 0..self.fishes.len() {
            let others = self.fishes.iter().filter(|o| o.id != self.fishes[i].id);
            let taken: Vec<u32> = others.filter_map(|o| o.motion.host()).collect();
            let sea = Sea {
                baked,
                flow,
                chart: &self.chart,
                light,
                food_g,
                threats,
                cleaners,
                taken: &taken,
                water,
            };
            let f = &mut self.fishes[i];
            let mut me = Swimmer {
                id: f.id,
                length_m: f.length_m,
                itch: f.itch,
                home: &f.home,
                pos: &mut f.pos,
                nose: &mut f.nose,
            };
            // Small steps, for the darts
            let n = (dt / 0.017).ceil().max(1.0) as usize;
            for _ in 0..n {
                f.motion.advance(&mut me, &sea, dt / n as f32);
            }
        }
    }

    /// Give fish `k` a fright: it darts into its hole.
    pub fn startle(&mut self, k: usize) {
        if let Some(f) = self.fishes.get_mut(k) {
            f.motion.startle();
        }
    }

    /// Send fish `k` to a cleaner shrimp now, if there is one.
    pub fn seek_cleaner(&mut self, k: usize) {
        if let Some(f) = self.fishes.get_mut(k) {
            f.motion.seek_cleaner();
        }
    }

    /// Take over where the viewer has moved each fish, unless the simulation has moved it since.
    pub fn adopt_motion(&mut self, from: &[Fish]) {
        for f in &mut self.fishes {
            let same = |o: &&Fish| o.id == f.id && o.moves == f.moves && o.home.hole == f.home.hole;
            if let Some(o) = from.iter().find(same) {
                f.pos = o.pos;
                f.nose = o.nose;
                f.motion = o.motion.clone();
            }
        }
    }
}

/// Carbon breathed out by a resting reef fish (`mol/day`).
fn resting_mol_c_day(fresh_g: f32, temp_c: f32) -> f32 {
    const BOLTZMANN_EV: f32 = 8.617e-5;
    let warmth = RESP_EV / BOLTZMANN_EV * (1.0 / 293.15 - 1.0 / (temp_c + 273.15));
    REST_G_C / 12.011 * fresh_g.powf(RESP_EXP) * warmth.exp()
}

/// The water cell a fish breathes into: its own, unless rock fills that; then the one before its
/// hole.
fn open_cell(chem: &BulkChemState, at: [usize; 3], baked: &BakedAquascape, mouth: V3) -> usize {
    let dims = &chem.bulk_dims;
    let middle = dims.cell_center(at[0], at[1], at[2]);
    if baked.field.eval_rock_sdf(middle) > 0.004 {
        return dims.idx(at[0], at[1], at[2]);
    }
    let (x, y, z) = dims.world_to_clamped_cell(mouth);
    dims.idx(x, y, z)
}

/// The patch of ground that something sinking from `p` lands on: the highest below it within
/// `wide` (m), or else the nearest.
fn ground_below(baked: &BakedAquascape, p: V3, wide: f32) -> usize {
    let q = &baked.patches;
    let score = |i: usize| {
        let aside = (q.pos_x[i] - p[0]).hypot(q.pos_z[i] - p[2]);
        let drop = p[1] - q.pos_y[i];
        let over = if drop < 0.0 { 1.0 } else { 0.0 };
        over + aside + 0.2 * drop.abs() + if aside > wide { 1.0 } else { 0.0 }
    };
    (0..q.len())
        .filter(|&i| {
            let m = PatchMaterial::from_u8(q.material[i]);
            matches!(m, PatchMaterial::LiveRock | PatchMaterial::SandTop) && q.norm_y[i] > 0.3
        })
        .map(|i| (score(i), i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(0, |b| b.1)
}
