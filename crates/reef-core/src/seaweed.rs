//! Seaweeds other than the *Sargassum*: *Halimeda*, two *Caulerpa*, *Chaetomorpha*, *Gracilaria*, sea lettuce and
//! bubble algae ([`SeaweedSpecies`]).
//!
//! Each is a set of tufts ([`Tuft`]): a bunch of fronds on a stretch of runner, a bush, a ball of threads, a bubble. A
//! tuft lives as the *Sargassum* does ([`crate::macroalga`]): it makes sugar in the light that is left, takes nitrogen
//! and phosphate out of the water around it, grows as far as both allow, and sheds what rots. A grown one spreads to
//! a free spot nearby. No species has an edge over another beyond what its sheet
//! ([`crate::seaweed_traits`]) says; they shade each other and drink from the same water.
//!
//! The state is a part of [`crate::macroalga::MacroalgaState`], which shades the reef under all of them, lets animals
//! browse and rots what falls.

use reef_kernels::chem::{N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::rates::{best_at, q10_from};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::config::PumpConfig;
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::macroalga::{
    fluid_cell, leaf_transfer, quota_limit, room, uptake, water_speed, DIFFUSIVITY_N, DIFFUSIVITY_P,
};
use crate::matter::{uptake_dues, BulkFlux, Cnp, Shortfall};
use crate::per_species;
use crate::random::{roll, unit_24};
use crate::rockwork::Moves;
pub use crate::seaweed_traits::{Form, Grazer, SeaweedSpecies, SeaweedTraits, Spreads, N_SEAWEEDS};
use crate::vec3::{add_scaled, dist, normalize, V3};

/// Grams of lime in a mole.
const LIME_G_PER_MOL: f32 = 100.09;
/// `umol/g/h` in `mol/g/s`, and `umol/L` in `mol/m^3`.
const UMOL_H: f32 = 1e-6 / SECONDS_PER_HOUR;
const UMOL_L: f32 = 1e-3;

/// Warm-water seaweeds do best at this temperature, and `exp(-1)` as well this far from it (C). Assumed, as for
/// the *Sargassum*.
const BEST_C: f32 = 26.5;
const WARMTH_WIDTH_C: f32 = 8.0;
const RESP_AT_C: f32 = 25.0;
const RESP_Q10: f32 = 2.0;
/// Shade-grown tissue breathes less: this share is left in the dark (assumed).
const SHADE_RESP: f32 = 0.5;
/// Photosynthesis of tissue without nitrogen to spare, relative to replete tissue (assumed).
const PMAX_POOR: f32 = 0.4;
/// Inorganic carbon (`mol/m^3`) that half satisfies it, and the factor that makes `pmax` hold at 2 (assumed).
const HALF_DIC: f32 = 0.3;
const DIC_NORM: f32 = 1.15;
/// Share of photosynthesis that leaks out dissolved, whatever happens (assumed).
const DOC_LEAK: f32 = 0.10;
/// Sugar store relative to structural carbon: growth runs at half speed at the first, and photosynthesis slows
/// down to this share as it fills up to the second. All assumed.
const RESERVE_HALF: f32 = 0.03;
const RESERVE_MAX: f32 = 0.25;
const PMAX_FULL: f32 = 0.4;
/// Sugar store of a tuft that is put in.
const BOUGHT_RESERVE: f32 = 0.10;
/// A starved tuft loses this much on top of what it always sheds (`1/day`, assumed).
const SHEDS_STARVED: f32 = 0.03;
/// What is over in the store drains this fast (`1/day`).
const DRAINS_PER_DAY: f64 = 4.0;
/// A tuft lighter than this share of a young one is gone.
const LEAST: f32 = 0.35;

/// Lime grows no further in water that dissolves it. *Halimeda opuntia* grew by a third less at a saturation of 1 than
/// at 3 (see the sources), which fixes the half-way point.
const HALF_OMEGA: f32 = 1.0;
const FULL_OMEGA: f32 = 3.0;

/// Chance per day that a grown plant of a kind that spawns turns into gametes. Within a species a few percent of the
/// plants spawn on one morning of the season (Clifton 1997); over the year that is about once (assumed).
const SPAWNS_PER_DAY: f32 = 0.003;
/// The hour of the day at which they do.
const SPAWNS_AT_H: f32 = 7.0;
/// Share of the tufts of a plant that are left (assumed), and how fast the rest rots (`1/day`, assumed).
const SPARED: f32 = 0.10;
const GAMETES_ROT: f64 = 1.5;

/// Smallest height that is looked at for light and water (m), and how far off the middle a ball is looked at.
const POINT_EVERY_M: f32 = 0.02;
const BALL_POINTS: f32 = 0.6;
/// How far upright ones turn from the rock to the light.
const TO_LIGHT: f32 = 0.8;

/// Where a tuft can stand (m): off the glass, the pumps, the surface and the sand, off the *Sargassum*, and how far
/// from other rock the water above it is.
mod site {
    pub const GLASS: f32 = 0.018;
    pub const PUMP: f32 = 0.05;
    pub const HEADROOM: f32 = 0.05;
    pub const OVER_SAND: f32 = 0.008;
    pub const SARGASSUM: f32 = 0.025;
    pub const LOOK_UP: f32 = 0.014;
    pub const FREE: f32 = 0.004;
    /// Where a keeper puts the first one: light counts 1, being in front and chance this much.
    pub const FRONT: f32 = 0.5;
    pub const CHANCE: f32 = 0.3;
}

const NUTRIENTS: [usize; 3] = [SP_TAN, SP_NO3, SP_PO4];

/// The canopy and the picture are made anew when this share of all has changed.
const REDRAWN_AT: f32 = 0.03;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tuft {
    pub id: u32,
    pub species: SeaweedSpecies,
    /// The piece that was put in and from which it has grown.
    pub plant: u32,
    /// The tuft it has come from by a runner, 0 for none.
    pub parent: u32,
    pub patch: usize,
    pub pos: V3,
    /// Way it points.
    pub up: V3,
    /// Structural organic dry mass (g), lime (`mol`), stored sugar (`mol C`), nitrogen and phosphorus (`mol`).
    pub mass_g: f32,
    pub lime_mol: f64,
    pub sugar_mol: f64,
    pub n_mol: f64,
    pub p_mol: f64,
    /// Net growth over the last day or so (`1/day`).
    pub growth_per_day: f32,
}

impl Tuft {
    pub fn traits(&self) -> &'static SeaweedTraits {
        self.species.traits()
    }

    fn structural_c(&self) -> f64 {
        (self.mass_g * self.traits().carbon / molar_mass::C) as f64
    }

    /// Carbon, nitrogen and phosphorus of the living part.
    fn content(&self) -> Cnp {
        Cnp {
            c: self.structural_c() + self.sugar_mol,
            n: self.n_mol,
            p: self.p_mol,
        }
    }

    /// Shares of nitrogen and phosphorus in its mass.
    fn quotas(&self) -> [f32; 2] {
        let m = self.mass_g.max(1e-9);
        [
            self.n_mol as f32 * molar_mass::N / m,
            self.p_mol as f32 * molar_mass::P / m,
        ]
    }

    /// How well fed it is, `0..1`.
    pub fn nutrient_status(&self) -> f32 {
        let ([n, p], t) = (self.quotas(), self.traits());
        quota_limit(n, t.nitrogen).min(quota_limit(p, t.phosphorus))
    }

    /// The same, and how much sugar it has to grow on.
    fn fed(&self) -> f32 {
        let fill = (self.sugar_mol / self.structural_c().max(1e-15)).max(0.0) as f32;
        self.nutrient_status() * fill / (fill + RESERVE_HALF)
    }

    /// Height and width (m).
    pub fn size_m(&self) -> [f32; 2] {
        self.traits().size_m(self.mass_g)
    }

    /// Points that stand for equal parts of it.
    fn points(&self) -> Vec<V3> {
        let [tall, _] = self.size_m();
        match self.traits().form {
            Form::Bubble => vec![add_scaled(self.pos, self.up, 0.5 * tall)],
            Form::Upright => {
                let n = (tall / POINT_EVERY_M).ceil().max(1.0) as usize;
                (0..n)
                    .map(|k| add_scaled(self.pos, self.up, tall * (k as f32 + 0.5) / n as f32))
                    .collect()
            }
            Form::Ball => {
                let r = 0.5 * tall;
                let mid = add_scaled(self.pos, self.up, r);
                let mut all = vec![mid];
                for k in 0..3 {
                    for s in [-1.0, 1.0] {
                        let mut q = mid;
                        q[k] += s * BALL_POINTS * r;
                        all.push(q);
                    }
                }
                all
            }
        }
    }

    /// Share of it within `reach` of `at`.
    fn share_within(&self, at: V3, reach: f32) -> f32 {
        let [tall, wide] = self.size_m();
        if dist(self.pos, at) > reach + tall + wide {
            return 0.0;
        }
        let points = self.points();
        let near = points
            .iter()
            .filter(|q| dist(**q, at) < reach + 0.5 * wide)
            .count();
        near as f32 / points.len() as f32
    }

    /// Lose the fraction `f` of all it holds. Returns the living part of that, and the lime.
    fn give(&mut self, f: f64) -> (Cnp, f64) {
        let out = self.content().scaled(f);
        let lime = self.lime_mol * f;
        self.mass_g *= (1.0 - f) as f32;
        self.lime_mol -= lime;
        self.sugar_mol *= 1.0 - f;
        self.n_mol *= 1.0 - f;
        self.p_mol *= 1.0 - f;
        (out, lime)
    }

    fn stand_on(&mut self, i: usize, baked: &BakedAquascape) {
        let p = &baked.patches;
        let n = p.normal(i);
        self.patch = i;
        self.pos = p.pos(i);
        self.up = match self.traits().form {
            Form::Bubble => n,
            Form::Ball => [0.0, 1.0, 0.0],
            Form::Upright => normalize([n[0], n[1] + TO_LIGHT, n[2]]),
        };
    }
}

/// What a tuft asked of a water cell in the current step (`mol`).
#[derive(Clone, Copy, Debug)]
struct Request {
    tuft: usize,
    bulk: usize,
    /// Share of all seaweeds in this cell.
    share: f32,
    /// Ammonium, nitrate, phosphate, and carbon net of breath.
    want: [f32; 4],
}

/// What they live on: light, water, and the shade over them.
pub(crate) struct Waters<'a> {
    pub flow: &'a FlowFieldCache,
    pub light: &'a LightFieldCache,
    /// Light that all seaweeds leave to each water cell, and corals to each patch.
    pub canopy: &'a [f32],
    pub coral_shade: &'a dyn Fn(usize) -> f32,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
}

/// What spreading and planting look at.
pub(crate) struct Ground<'a> {
    pub baked: &'a BakedAquascape,
    pub light: &'a LightFieldCache,
    /// Light that all seaweeds leave to each bulk cell (empty = all).
    pub canopy: &'a [f32],
    pub pumps: &'a [PumpConfig],
    /// How far each patch is open to spores (0..1); 0 where corals or animals stand.
    pub open: &'a [f32],
    /// Feet of the *Sargassum*.
    pub sargassum: &'a [V3],
}

impl Ground<'_> {
    fn at(&self, i: usize) -> V3 {
        self.baked.patches.pos(i)
    }

    /// Light at midday on patch `i`, `0..1` of what the species can use.
    fn lit(&self, t: &SeaweedTraits, i: usize) -> f32 {
        let cell = self.baked.patches.bulk_cell_idx[i] as usize;
        (self.light.peak_patch_par[i] * self.canopy.get(cell).unwrap_or(&1.0) / t.ik).tanh()
    }

    /// Whether patch `i` can bear a tuft of `wide` m of it, other seaweeds apart.
    fn bears(&self, t: &SeaweedTraits, i: usize, wide: f32) -> bool {
        let (p, field) = (&self.baked.patches, &self.baked.field);
        let tank = &field.tank;
        let q = self.at(i);
        let ground = match PatchMaterial::from_u8(p.material[i]) {
            PatchMaterial::LiveRock => {
                q[1] > field.sand_height(q[0], q[2]) + site::OVER_SAND || t.on_sand
            }
            PatchMaterial::SandTop => t.on_sand,
            _ => false,
        };
        // A ball keeps the room to grow, or it would end up through the glass
        let ball = if t.form == Form::Ball {
            wide.max(t.full_m[1])
        } else {
            0.0
        };
        let side = site::GLASS.max(0.5 * ball);
        let above: V3 = std::array::from_fn(|k| {
            let n = p.normal(i);
            let up = if t.form == Form::Bubble || k != 1 {
                0.0
            } else {
                1.0
            };
            q[k] + site::LOOK_UP * (n[k] + 0.5 * up)
        });
        ground
            && p.norm_y[i] >= t.level
            && self.open.get(i).copied().unwrap_or(1.0) > 0.0
            && q[0].min(tank.length_x - q[0]) > side
            && q[2].min(tank.depth_z - q[2]) > side
            && tank.water_surface_y - q[1] > site::HEADROOM.max(ball)
            && field.eval_rock_sdf(above) > site::FREE
            && self.pumps.iter().all(|c| dist(c.position, q) > site::PUMP)
            && self.sargassum.iter().all(|a| dist(*a, q) > site::SARGASSUM)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeaweedTelemetry {
    /// Pieces put in of which something lives, and tufts.
    pub plants: usize,
    pub tufts: usize,
    /// Organic dry mass with its sugar, and the lime (g).
    pub dry_g: f32,
    pub lime_g: f32,
    pub height_cm: f32,
    /// Nitrogen and phosphorus (% of organic dry mass).
    pub n_pct: f32,
    pub p_pct: f32,
    /// Net growth (%/day).
    pub growth_pct_day: f32,
    /// Plants that have spawned and died of it.
    pub spawned: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeaweedState {
    pub tufts: Vec<Tuft>,
    /// Remains of plants that have spawned, which rot within days (`mol`).
    pub gametes: Cnp,
    /// Lime of dead segments, which end as sand (`mol`). Not followed further.
    pub lime_shed_mol: f64,
    /// Plants that have spawned, by species.
    #[serde(with = "crate::per_species")]
    pub spawned: [u32; N_SEAWEEDS],
    /// Moles per species still to be given to the water, and where if nothing grows any more.
    due_mol: Vec<f64>,
    due_cell: usize,
    next_id: u32,
    rng: u32,
    /// Changes when they should be drawn again, and what they weighed then (g).
    pub revision: u32,
    drawn_g: f32,
    #[serde(skip)]
    pending: Vec<Request>,
    #[serde(skip)]
    gross_c: Vec<f32>,
    #[serde(skip)]
    omega: Vec<f32>,
    #[serde(skip)]
    spawning_hour: bool,
}

/// [`SeaweedState`] in saves of versions 44 and 45, with an array instead of a list.
#[derive(Deserialize)]
pub(crate) struct SeaweedStateV45 {
    tufts: Vec<Tuft>,
    gametes: Cnp,
    lime_shed_mol: f64,
    spawned: [u32; 7],
    due_mol: Vec<f64>,
    due_cell: usize,
    next_id: u32,
    rng: u32,
    revision: u32,
    drawn_g: f32,
}

impl From<SeaweedStateV45> for SeaweedState {
    fn from(v: SeaweedStateV45) -> Self {
        Self {
            tufts: v.tufts,
            gametes: v.gametes,
            lime_shed_mol: v.lime_shed_mol,
            spawned: per_species::padded(&v.spawned),
            due_mol: v.due_mol,
            due_cell: v.due_cell,
            next_id: v.next_id,
            rng: v.rng,
            revision: v.revision,
            drawn_g: v.drawn_g,
            ..Self::default()
        }
    }
}

impl SeaweedState {
    /// Pieces of `species` that were put in and of which something lives.
    pub fn plants(&self, species: SeaweedSpecies) -> usize {
        self.plant_ids(species).len()
    }

    fn plant_ids(&self, species: SeaweedSpecies) -> Vec<u32> {
        let mine = self.tufts.iter().filter(|t| t.species == species);
        let mut ids: Vec<u32> = mine.map(|t| t.plant).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn telemetry(&self, species: SeaweedSpecies) -> SeaweedTelemetry {
        let mine = || self.tufts.iter().filter(|t| t.species == species);
        let sum = |f: &dyn Fn(&Tuft) -> f32| mine().map(f).sum::<f32>();
        /// Sugar weighs this much per mole of carbon (g).
        const SUGAR_G: f32 = 30.0;
        let dry = |t: &Tuft| t.mass_g + t.sugar_mol as f32 * SUGAR_G;
        let dry_g = sum(&dry);
        let per = 100.0 / dry_g.max(1e-9);
        SeaweedTelemetry {
            plants: self.plants(species),
            tufts: mine().count(),
            dry_g,
            lime_g: sum(&|t| t.lime_mol as f32 * LIME_G_PER_MOL),
            height_cm: 100.0 * mine().map(|t| t.size_m()[0]).fold(0.0, f32::max),
            n_pct: sum(&|t| t.n_mol as f32) * molar_mass::N * per,
            p_pct: sum(&|t| t.p_mol as f32) * molar_mass::P * per,
            growth_pct_day: sum(&|t| t.growth_per_day * dry(t)) * per,
            spawned: self.spawned[species as usize],
        }
    }

    /// Carbon (lime included), nitrogen and phosphorus in them, or still owed to the water.
    pub(crate) fn total(&self) -> Cnp {
        let mut t = self.gametes;
        for tuft in &self.tufts {
            t.add(tuft.content());
            t.c += tuft.lime_mol;
        }
        let due = |sp: usize| self.due_mol.get(sp).copied().unwrap_or(0.0);
        t.c += self.lime_shed_mol + due(SP_DIC) + due(SP_DOC);
        t.n += due(SP_TAN) + due(SP_NO3);
        t.p += due(SP_PO4);
        t
    }

    /// Put pieces in, or take the largest plants out with all that has grown from them, until there are `count`.
    /// In a full tank fewer find a place. Returns what came in and what left.
    pub(crate) fn set_count(
        &mut self,
        species: SeaweedSpecies,
        count: usize,
        ground: &Ground,
        seed: u64,
    ) -> [Cnp; 2] {
        let mut moved = [Cnp::default(); 2];
        let mut ids = self.plant_ids(species);
        let weight = |s: &Self, id: u32| -> f32 {
            let mine = s.tufts.iter().filter(|t| t.plant == id);
            mine.map(|t| t.mass_g).sum()
        };
        while ids.len() > count {
            let largest = (0..ids.len())
                .max_by(|&a, &b| weight(self, ids[a]).total_cmp(&weight(self, ids[b])))
                .expect("counted");
            let id = ids.swap_remove(largest);
            for t in self.tufts.iter().filter(|t| t.plant == id) {
                moved[1].add(t.content());
                moved[1].c += t.lime_mol;
            }
            self.tufts.retain(|t| t.plant != id);
        }
        let t = species.traits();
        if self.rng == 0 {
            self.rng = hash_u32(seed as u32 ^ 0x5ea0_3eed);
        }
        while ids.len() < count {
            let wide = t.size_m(t.bought_g)[1];
            let depth = ground.baked.field.tank.depth_z;
            let mut best: Option<(f32, usize)> = None;
            for i in 0..ground.baked.patches.len() {
                let chance = site::CHANCE * roll(&mut self.rng);
                if !ground.bears(t, i, wide) || !self.has_room(species, wide, ground.at(i)) {
                    continue;
                }
                let score =
                    ground.lit(t, i) + site::FRONT * ground.baked.patches.pos_z[i] / depth + chance;
                if best.is_none_or(|(b, _)| score > b) {
                    best = Some((score, i));
                }
            }
            let Some((_, i)) = best else {
                break;
            };
            let share = |q: [f32; 3], m: f32| (0.5 * (q[1] + q[2]) * t.bought_g / m) as f64;
            self.next_id += 1;
            let mut tuft = Tuft {
                id: self.next_id,
                species,
                plant: self.next_id,
                parent: 0,
                patch: i,
                pos: [0.0; 3],
                up: [0.0, 1.0, 0.0],
                mass_g: t.bought_g,
                lime_mol: (t.bought_g * t.lime / LIME_G_PER_MOL) as f64,
                sugar_mol: 0.0,
                n_mol: share(t.nitrogen, molar_mass::N),
                p_mol: share(t.phosphorus, molar_mass::P),
                growth_per_day: 0.0,
            };
            tuft.sugar_mol = BOUGHT_RESERVE as f64 * tuft.structural_c();
            tuft.stand_on(i, ground.baked);
            moved[0].add(tuft.content());
            moved[0].c += tuft.lime_mol;
            ids.push(tuft.id);
            self.tufts.push(tuft);
        }
        self.redraw();
        moved
    }

    /// Whether one of `species`, `wide` across, has room at `q` beside all others.
    fn has_room(&self, species: SeaweedSpecies, wide: f32, q: V3) -> bool {
        let space = |s: SeaweedSpecies, wide: f32| {
            let t = s.traits();
            match t.form {
                Form::Upright => t.spacing_m,
                Form::Ball | Form::Bubble => wide,
            }
        };
        let mine = space(species, wide);
        (self.tufts.iter()).all(|o| dist(o.pos, q) > 0.5 * (mine + space(o.species, o.size_m()[1])))
    }

    fn redraw(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.drawn_g = self.tufts.iter().map(|t| t.mass_g).sum();
    }

    pub(crate) fn is_idle(&self) -> bool {
        self.tufts.is_empty() && self.gametes == Cnp::default() && self.due_mol.is_empty()
    }

    /// The rocks were moved, and they with them.
    pub(crate) fn rearranged(&mut self, moves: &Moves) {
        for t in &mut self.tufts {
            t.stand_on(moves.footing(t.patch), moves.new);
        }
        self.redraw();
    }

    /// Tell of the area of fronds (m^2) that they hold at places in the water, `every` metres apart.
    pub(crate) fn fronds(&self, every: f32, mut at: impl FnMut(V3, f32)) {
        for t in &self.tufts {
            let [tall, wide] = t.size_m();
            let layers = (tall / every).ceil().max(1.0) as i32;
            let k = (0.5 * wide / every).round() as i32;
            let mut places = Vec::new();
            for y in 0..layers {
                let up = (y as f32 + 0.5) / layers as f32;
                let mid = add_scaled(t.pos, t.up, up * tall);
                // A ball is narrower above and below
                let r = match t.traits().form {
                    Form::Ball => (4.0 * up * (1.0 - up)).sqrt(),
                    Form::Upright | Form::Bubble => 1.0,
                } * 0.5
                    * wide;
                for (i, j) in (-k..=k).flat_map(|i| (-k..=k).map(move |j| (i, j))) {
                    let (x, z) = (i as f32 * every, j as f32 * every);
                    if x * x + z * z <= r * r || (i, j) == (0, 0) {
                        places.push([mid[0] + x, mid[1], mid[2] + z]);
                    }
                }
            }
            let each = t.mass_g * t.traits().area / places.len() as f32;
            for q in places {
                at(q, each);
            }
        }
    }

    /// Whether any stands within `reach` of `at`.
    pub(crate) fn is_near(&self, at: V3, reach: f32) -> bool {
        self.tufts.iter().any(|t| dist(t.pos, at) < reach)
    }

    /// What a grazer at `at` finds within `reach`, each kind counted as far as it is liked (g).
    pub(crate) fn food_within(&self, at: V3, reach: f32, grazer: Grazer) -> f32 {
        let food = |t: &Tuft| t.traits().likes(grazer) * t.mass_g * t.share_within(at, reach);
        self.tufts.iter().map(food).sum()
    }

    /// A grazer eats the share `take` of what it likes within `reach`. The lime falls on the sand.
    pub(crate) fn browse(&mut self, at: V3, reach: f32, take: f32, grazer: Grazer) -> Cnp {
        let mut eaten = Cnp::default();
        for t in &mut self.tufts {
            let f = take * t.traits().likes(grazer) * t.share_within(at, reach);
            if f > 0.0 {
                let (food, lime) = t.give(f as f64);
                eaten.add(food);
                self.lime_shed_mol += lime;
            }
        }
        eaten
    }

    /// Ammonium, nitrate, phosphate and carbon they asked of water cell `bulk` this step (`mol`).
    pub(crate) fn asked_of(&self, bulk: usize) -> [f32; 4] {
        (self.pending.iter().filter(|r| r.bulk == bulk)).fold([0.0; 4], |a, r| {
            std::array::from_fn(|k| a[k] + r.want[k].max(0.0))
        })
    }

    /// Ask the water for this step's carbon and nutrients, and give it what is due from the last one.
    /// [`Self::settle`] must follow.
    pub(crate) fn step(
        &mut self,
        waters: &Waters,
        light_mult: f32,
        hour_of_day: f32,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        let Waters {
            flow, light, chem, ..
        } = *waters;
        self.pending.clear();
        let nb = chem.bulk_dims.len();
        let mut out = BulkFlux::new(flux, nb);
        let ends = hour_of_day + dt_s / SECONDS_PER_HOUR;
        self.spawning_hour = hour_of_day <= SPAWNS_AT_H && SPAWNS_AT_H < ends;
        self.gross_c = vec![0.0; self.tufts.len()];
        self.omega = vec![FULL_OMEGA; self.tufts.len()];
        let all_g = self.tufts.iter().map(|t| t.mass_g).sum::<f32>().max(1e-9);

        for (k, tuft) in self.tufts.iter().enumerate() {
            let t = tuft.traits();
            let [qn, qp] = tuft.quotas();
            let f_n = PMAX_POOR + (1.0 - PMAX_POOR) * quota_limit(qn, t.nitrogen);
            let full = (tuft.sugar_mol / (RESERVE_MAX as f64 * tuft.structural_c().max(1e-15)))
                .clamp(0.0, 1.0) as f32;
            let under_corals = (waters.coral_shade)(tuft.patch);
            let points = tuft.points();
            let g = tuft.mass_g / points.len() as f32;
            for q in points {
                let d = chem.bulk_dims;
                let i = fluid_cell(flow, chem, q).unwrap_or_else(|| {
                    let (x, y, z) = d.world_to_clamped_cell(q);
                    d.idx(x, y, z)
                });
                let conc = |sp: usize| chem.conc[sp * nb + i].max(0.0);
                let temp = waters.temp_c[i];
                let f_t = best_at(temp, BEST_C, WARMTH_WIDTH_C);
                let shade = waters.canopy.get(i).unwrap_or(&1.0) * under_corals;
                let par = light.bulk_peak_par[i] * light_mult * shade;
                let dic = conc(SP_DIC);
                let gross = t.pmax
                    * UMOL_H
                    * f_t
                    * f_n
                    * (1.0 - (1.0 - PMAX_FULL) * full)
                    * (par / t.ik).tanh()
                    * DIC_NORM
                    * dic
                    / (dic + HALF_DIC)
                    * g
                    * dt_s;
                let resp = t.resp
                    * UMOL_H
                    * (SHADE_RESP + (1.0 - SHADE_RESP) * shade)
                    * q10_from(RESP_Q10, temp, RESP_AT_C)
                    * g
                    * dt_s;
                self.gross_c[k] += gross;
                self.omega[k] = chem.omega_arag[i];

                let speed = water_speed(flow, q);
                let [k_n, k_p] = [DIFFUSIVITY_N, DIFFUSIVITY_P]
                    .map(|d| leaf_transfer(speed, d, t.frond_m) * t.area);
                let most = |s: usize, room: f32| t.uptake[s][0] * UMOL_H * f_t * room;
                let half = |s: usize| t.uptake[s][1] * UMOL_L;
                let rn = room(qn, t.nitrogen);
                let nh4 = uptake(most(0, rn), half(0), conc(SP_TAN), k_n);
                // What ammonium leaves of the capacity goes to nitrate
                let left = 1.0 - nh4 / most(0, 1.0).max(1e-20);
                let no3 = uptake(most(1, rn) * left, half(1), conc(SP_NO3), k_n);
                let po4 = uptake(most(2, room(qp, t.phosphorus)), half(2), conc(SP_PO4), k_p);
                let mol = g * dt_s;
                let want = [nh4 * mol, no3 * mol, po4 * mol, gross - resp];

                out.take(SP_DIC, i, want[3]);
                // Building nitrate into tissue frees two more O2 than ammonium does
                out.give(SP_O2, i, want[3] + 2.0 * want[1]);
                for (s, sp) in NUTRIENTS.into_iter().enumerate() {
                    out.take(sp, i, want[s]);
                }
                self.pending.push(Request {
                    tuft: k,
                    bulk: i,
                    share: g / all_g,
                    want,
                });
                self.due_cell = i;
            }
        }

        if self.gametes.c > 0.0 {
            let f = 1.0 - (-GAMETES_ROT * dt_s as f64 / SECONDS_PER_DAY as f64).exp();
            let rot = self.gametes.scaled(f);
            self.gametes.add(rot.scaled(-1.0));
            let mut add = |sp: usize, mol: f64| out.give(sp, self.due_cell, mol as f32);
            add(SP_DIC, rot.c);
            add(SP_O2, -rot.c);
            add(SP_TAN, rot.n);
            add(SP_PO4, rot.p);
            add(SP_TA, rot.n - rot.p);
        }

        for (sp, due) in std::mem::take(&mut self.due_mol).into_iter().enumerate() {
            if due == 0.0 {
                continue;
            }
            if self.pending.is_empty() {
                out.give(sp, self.due_cell, due as f32);
            }
            for r in &self.pending {
                out.give(sp, r.bulk, due as f32 * r.share);
            }
        }
    }

    /// Grow on what the water really gave. They bear the part of `shortfall` that falls to them, `others` being
    /// what the *Sargassum* asked of a cell. What dies is added to `litter`. Returns the missed amounts (`mol`).
    pub(crate) fn settle(
        &mut self,
        shortfall: &mut [f32],
        others: impl Fn(usize) -> [f32; 4],
        nb: usize,
        ground: &Ground,
        dt_s: f32,
        litter: &mut Cnp,
    ) -> [(usize, f64); 4] {
        const ASKED: [usize; 4] = [SP_TAN, SP_NO3, SP_PO4, SP_DIC];
        self.due_mol.resize(N_SPECIES, 0.0);
        let mut asked: std::collections::HashMap<usize, [f32; 4]> = Default::default();
        for r in &self.pending {
            let a = asked.entry(r.bulk).or_insert_with(|| others(r.bulk));
            for (a, w) in a.iter_mut().zip(r.want) {
                *a += w.max(0.0);
            }
        }
        let mut got = vec![[0.0_f64; 4]; self.tufts.len()];
        let mut short = Shortfall::new(ASKED, nb, shortfall);
        for r in std::mem::take(&mut self.pending) {
            let given = short.bear(r.bulk, r.want.map(|w| w.max(0.0)), asked[&r.bulk]);
            for ((sum, g), w) in got[r.tuft].iter_mut().zip(given).zip(r.want) {
                *sum += g + w.min(0.0) as f64;
            }
        }
        let missed = short.missed();
        // Oxygen was given for the full request
        self.due_mol[SP_O2] -= missed[3].1 + 2.0 * missed[1].1;

        let days = dt_s / SECONDS_PER_DAY;
        for (k, tuft) in self.tufts.iter_mut().enumerate() {
            let gross = self.gross_c.get(k).copied().unwrap_or(0.0);
            let omega = self.omega.get(k).copied().unwrap_or(FULL_OMEGA);
            let (rots, lime) = grow(tuft, got[k], gross, omega, days, &mut self.due_mol);
            litter.add(rots);
            self.lime_shed_mol += lime;
        }
        self.gross_c.clear();
        self.spawn();
        let was = self.tufts.len();
        let shed = &mut self.lime_shed_mol;
        self.tufts.retain(|t| {
            let lives = t.mass_g > LEAST * t.traits().young_g;
            if !lives {
                litter.add(t.content());
                *shed += t.lime_mol;
            }
            lives
        });
        self.spread(ground, days);
        let now: f32 = self.tufts.iter().map(|t| t.mass_g).sum();
        if self.tufts.len() != was || (now - self.drawn_g).abs() > REDRAWN_AT * self.drawn_g {
            self.redraw();
        }
        missed
    }

    /// Once a day, before the light is up, a grown *Caulerpa* or *Halimeda* may turn into gametes.
    fn spawn(&mut self) {
        if !std::mem::take(&mut self.spawning_hour) {
            return;
        }
        for species in SeaweedSpecies::ALL {
            let t = species.traits();
            if !t.spawns {
                continue;
            }
            for id in self.plant_ids(species) {
                let mine = self.tufts.iter().filter(|t| t.plant == id);
                let grown = mine.map(|t| t.mass_g).sum::<f32>() > t.full_g;
                if roll(&mut self.rng) < SPAWNS_PER_DAY && grown {
                    self.spawn_plant(id);
                }
            }
        }
    }

    /// Let the plant with this number spawn now, and die of it but for a few tufts.
    pub fn spawn_plant(&mut self, plant: u32) {
        let (rng, gametes, shed) = (&mut self.rng, &mut self.gametes, &mut self.lime_shed_mol);
        let mut of = None;
        self.tufts.retain(|t| {
            if t.plant != plant {
                return true;
            }
            of = Some(t.species);
            if roll(rng) < SPARED {
                return true;
            }
            gametes.add(t.content());
            *shed += t.lime_mol;
            false
        });
        if let Some(species) = of {
            self.spawned[species as usize] += 1;
        }
    }

    /// Grown tufts send out a runner, lose a piece or shed spores.
    fn spread(&mut self, ground: &Ground, days: f32) {
        for k in 0..self.tufts.len() {
            let from = &self.tufts[k];
            let t = from.traits();
            let chance = t.spreads_per_day * from.fed() * days;
            if from.mass_g < t.spreads_from * t.full_g || roll(&mut self.rng) > chance {
                continue;
            }
            let (species, at, id, plant) = (from.species, from.pos, from.id, from.plant);
            let wide = t.size_m(t.young_g)[1];
            // Balls and bubbles are as far apart as they are large
            let base = match t.form {
                Form::Upright => 0.0,
                Form::Ball | Form::Bubble => 0.5 * (from.size_m()[1] + wide),
            };
            let near = |i: &usize| {
                let d = dist(ground.at(*i), at);
                d > t.reach_m[0].max(base) && d < t.reach_m[1] + base
            };
            let sites: Vec<(usize, f32)> = (0..ground.baked.patches.len())
                .filter(near)
                .filter(|&i| ground.bears(t, i, wide))
                .filter(|&i| self.has_room(species, wide, ground.at(i)))
                .map(|i| (i, ground.lit(t, i)))
                .collect();
            let mut pick = roll(&mut self.rng) * sites.iter().map(|s| s.1).sum::<f32>();
            let Some(&(site, lit)) = sites.iter().find(|s| {
                pick -= s.1;
                pick <= 0.0
            }) else {
                continue;
            };
            let grip = match t.spreads {
                Spreads::Runner => 1.0,
                Spreads::Pieces | Spreads::Spores => {
                    lit * ground.open.get(site).copied().unwrap_or(1.0)
                }
            };
            if roll(&mut self.rng) > grip {
                continue;
            }
            let from = &mut self.tufts[k];
            let mut young = from.clone();
            let share = (t.young_g / from.mass_g).min(0.5) as f64;
            from.give(share);
            young.give(1.0 - share);
            self.next_id += 1;
            young.id = self.next_id;
            young.plant = plant;
            young.parent = if t.spreads == Spreads::Runner { id } else { 0 };
            young.stand_on(site, ground.baked);
            self.tufts.push(young);
        }
    }
}

/// Book what a tuft took up (`mol` of ammonium, nitrate, phosphate and carbon), then let it grow, shed and leak.
/// Returns what rots of it, and the lime that falls with that.
fn grow(
    tuft: &mut Tuft,
    got: [f64; 4],
    gross_c: f32,
    omega: f32,
    days: f32,
    due_mol: &mut [f64],
) -> (Cnp, f64) {
    let t = tuft.traits();
    let c_per_g = t.carbon / molar_mass::C;
    let [nh4, no3, po4, dc] = got;
    // The oxygen of nitrate was given when it was asked for
    due_mol[SP_TA] += uptake_dues(nh4, no3, po4).0;
    tuft.n_mol += nh4 + no3;
    tuft.p_mol += po4;
    let leak = (DOC_LEAK * gross_c) as f64;
    tuft.sugar_mol += dc - leak;
    due_mol[SP_DOC] += leak;

    let before = tuft.mass_g;
    let structural = tuft.structural_c().max(1e-15);
    let fed = tuft.fed();
    let limed = if t.lime > 0.0 {
        let omega = omega.max(0.0);
        (omega / (omega + HALF_OMEGA) * (FULL_OMEGA + HALF_OMEGA) / FULL_OMEGA).min(1.2)
    } else {
        1.0
    };
    let elbow_room = 1.0 - (before / t.full_g).powi(2).min(1.0);
    let grown = (before * t.growth * fed * limed * elbow_room * days)
        .min(0.5 * tuft.sugar_mol.max(0.0) as f32 / c_per_g);
    tuft.mass_g += grown;
    tuft.sugar_mol -= (grown * c_per_g) as f64;
    let lime = (grown * t.lime / LIME_G_PER_MOL) as f64;
    tuft.lime_mol += lime;
    due_mol[SP_CA] -= lime;
    due_mol[SP_DIC] -= lime;
    due_mol[SP_TA] -= 2.0 * lime;

    // A starved one burns its own tissue
    let mut lime_lost = 0.0;
    if tuft.sugar_mol < 0.0 {
        let burnt = ((-tuft.sugar_mol) as f32 / c_per_g).min(0.5 * tuft.mass_g);
        let f = (burnt / tuft.mass_g.max(1e-9)) as f64;
        let (n, p) = (tuft.n_mol * f, tuft.p_mol * f);
        due_mol[SP_TAN] += n;
        due_mol[SP_PO4] += p;
        due_mol[SP_TA] += n - p;
        tuft.n_mol -= n;
        tuft.p_mol -= p;
        tuft.sugar_mol += (burnt * c_per_g) as f64;
        tuft.mass_g -= burnt;
        lime_lost = tuft.lime_mol * f;
        tuft.lime_mol -= lime_lost;
    }
    let over = tuft.sugar_mol - RESERVE_MAX as f64 * structural;
    if over > 0.0 {
        let out = over * (1.0 - (-DRAINS_PER_DAY * days as f64).exp());
        tuft.sugar_mol -= out;
        due_mol[SP_DOC] += out;
    }

    let rate = t.sheds + SHEDS_STARVED * (1.0 - fed).powi(3);
    // Only tissue falls; a debt of sugar stays with the living
    let debt = tuft.sugar_mol.min(0.0);
    tuft.sugar_mol -= debt;
    let (rots, lime) = tuft.give((1.0 - (-rate * days).exp()) as f64);
    tuft.sugar_mol += debt;

    let per_day = (tuft.mass_g / before.max(1e-9)).max(1e-6).ln() / days.max(1e-9);
    tuft.growth_per_day += (per_day - tuft.growth_per_day) * (1.0 - (-days).exp());
    (rots, lime + lime_lost)
}

/// A number in `0..1` that stays with a tuft.
pub fn chance(id: u32, k: u32) -> f32 {
    unit_24(hash_u32(id ^ k.wrapping_mul(0x9e37_79b9)))
}
