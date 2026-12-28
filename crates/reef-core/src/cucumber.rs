//! Lollyfish (*Holothuria atra*): black sea cucumbers that crawl over the sand, mop its surface
//! into their gut and leave it behind as pellets.
//!
//! A cucumber takes up sand together with what lies on and in it: settled detritus, diatom and
//! cyanobacterial films, buried organic matter. The sand really leaves the bed
//! ([`SandSurface::ingest`]), travels through the gut, lies about as pellets for a while and
//! crumbles back onto the bed. Of the food it absorbs what it needs to breathe and grow; the rest
//! goes out with the pellets. The acid gut dissolves a little of the aragonite. A hungry cucumber
//! does not starve at once, it shrinks: its size follows its flesh.
//!
//! Sand, carbon, nitrogen and phosphorus are followed exactly ([`CucumberState::total`],
//! [`CucumberState::sand_m3`]).
//!
//! It does not dig: this species feeds on the top few millimetres and does not burrow. The water
//! its mouth and pellets carry in and out of the bed is ~10 mL/day, and the mixing of the top
//! 5 mm by its feeding amounts to 1e-12 m^2/s, both far below what the bed exchanges anyway, so
//! neither is added to the porewater mixing. It acts on the bed through what it eats and buries.
//!
//! Sources: size and growth, Ebert 1978 (Pac. Sci. 32, 183); tissue composition, ammonium and
//! pellets (8.5 per hour), Webb, D'Elia & DuPaul (Enewetak); sand processed 52 g/day and 0.05-0.07%
//! of it dissolved, gut 36 mL, "Inorganic carbon turnover caused by digestion of carbonate sands"
//! (One Tree Reef; OSTI 1107485), against 80 g/day at Enewetak and 38-68 g/day at Lizard Island
//! (Uthicke 1999); absorption 30% of carbon and 40% of nitrogen, Moriarty 1982; respiration as in
//! *H. scabra*, Kodama et al. 2015; feeds day and night without burrowing and takes even gravel,
//! review of wild holothurian nutrition (PMC9293300). Constants marked "assumed" have no
//! measurement of this species behind them.

use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM};
use reef_kernels::granular::RHO_GRAIN;
use reef_kernels::rates::q10_from;
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, SECONDS_PER_DAY};
use reef_kernels::{idx_2d, idx_sand, PatchMaterial};
use reef_procgen::{BakedAquascape, JaubertBedConfig};
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::ecology::{bury_detritus_in_sand, EcologyState, FILM_G_M2, FILM_NP};
use crate::macroalga::MacroalgaState;
use crate::matter::{nh3_wasting, Cnp, Makeup, Surroundings, NH3_LC50_INVERTEBRATE};
use crate::percolation::SandBedChemState;
use crate::random::{roll, unit_24};
use crate::sandbed::SandSurface;

/// Fresh mass (g) = `MASS_A * L^3`, L in cm; growth constant (1/year) and largest length (cm).
const MASS_A: f32 = 0.0406;
const GROWTH_PER_YEAR: f32 = 0.11;
const MAX_LENGTH_CM: f32 = 32.4;
/// Tissue: carbon per fresh mass (`mol/g`), molar C:N and C:P.
const SOFT_C: f32 = 0.1355 * 0.27 / molar_mass::C;
const MAKEUP: Makeup = Makeup {
    c_to_n: 4.53,
    c_to_p: 446.0,
};
/// Body radius relative to its length.
pub const BODY_RADIUS: f32 = 0.125;

/// Sand taken in (`g/day` at 1 g fresh, times mass^0.65): 60 g/day at 100 g.
const INTAKE_G: f32 = 3.0;
const INTAKE_EXP: f32 = 0.65;
/// Time the sand spends in the gut (days): between the ~0.7 that a 36 mL gut and 52 g/day
/// suggest and less for the smaller animals here (assumed).
const GUT_DAYS: f32 = 0.4;
/// Most that is absorbed of the carbon, nitrogen and phosphorus eaten.
const ABSORB: [f64; 3] = [0.30, 0.40, 0.36];
/// Share of the sand passing the gut that dissolves there.
const DISSOLVED: f64 = 0.0006;
/// Pellets dropped per day.
const PELLETS_PER_DAY: f32 = 8.5 * 24.0;
/// How long a pellet holds together (days, assumed).
pub const PELLET_DAYS: f32 = 2.0;
/// Oxygen used at 27 C (`mol/day` at 1 g fresh, times mass^0.42), and the part left in a
/// cucumber that finds nothing (assumed).
const RESP: f32 = 0.09 * 24.0 / 32_000.0;
const RESP_EXP: f32 = 0.42;
const RESP_AT_C: f32 = 27.0;
const RESP_Q10: f32 = 2.0;
const RESP_STARVED: f32 = 0.5;
/// It dies when shrunk to this share of the most it has weighed (assumed).
const STARVED: f32 = 0.2;
/// How much faster one that has shrunk fills out again (assumed).
const REGAINS: f32 = 5.0;

/// Distance crawled per day (m) by an 8 cm animal; goes with the square root of length (assumed:
/// other tropical species walk 2-8 m/day).
const CRAWL_M_PER_DAY: f32 = 2.5;
const TYPICAL_LENGTH_M: f32 = 0.08;
/// Width swept by the ring of tentacles, relative to the body length (assumed).
const MOUTH_WIDTH: f32 = 0.22;
/// Share picked up in one pass: detritus, diatoms, cyanobacteria (assumed).
const PICK_UP: [f32; 3] = [0.8, 0.7, 0.3];
/// Detritus (`g/m^2`) that attracts it half as much as a feast would (assumed).
const TASTY_G_M2: f32 = 0.5;
/// How much it cares for cyanobacteria, relative to other food (assumed).
const CYANO_TASTE: f32 = 0.3;

/// How it picks its way: marks for open sand ahead, for food on it, for going straight on and for chance
/// (assumed). One that is hemmed in goes by chance alone.
mod pick {
    pub const OPEN: f32 = 1.2;
    pub const FOOD: f32 = 1.5;
    pub const AHEAD: f32 = 0.5;
    pub const CHANCE: f32 = 0.35;
    pub const HEMMED_IN: f32 = 10.0;
}
/// All in body radii: how far it keeps from others and from its own tail, where that starts behind the head,
/// and the bends it makes when its way is barred and when it is not (assumed).
const APART: f32 = 1.8;
const NECK: f32 = 4.0;
const TIGHT_BEND: f32 = 0.4;
const WIDE_BEND: f32 = 1.6;

/// Spacing of the points kept of its path (m).
const PATH_STEP_M: f32 = 0.0025;

/// Shortest and longest cucumber to buy (m), and how often a place for it is looked for.
const LENGTHS_M: [f32; 2] = [0.04, 0.20];
const PLACES_TRIED: usize = 4000;
/// Pellets lie this far from the glass (m) and leave heaps this wide when they fall apart; what a cucumber
/// that is taken out had in its gut leaves a larger one.
const PELLET_FROM_GLASS_M: f32 = 0.003;
const PELLET_HEAP_M: f32 = 0.004;
const GUT_HEAP_M: f32 = 0.02;
/// Body radius (m) to look at the sand with when no cucumber has done so yet.
const ANY_RADIUS_M: f32 = 0.01;

/// A fecal pellet: sand bound by mucus, lying on the bed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pellet {
    /// World `(x, z)`.
    pub pos: [f32; 2],
    /// Sand in it, as bed volume with pores, and the fines part of that (`m^3`).
    pub volume_m3: f32,
    pub fines_m3: f32,
    /// When it was dropped (tank days).
    pub day: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cucumber {
    pub id: u32,
    /// Where the body lies, head first: world `(x, z)` every few millimetres. The body follows
    /// the path of its head.
    pub path: Vec<[f32; 2]>,
    /// Direction of the head in the `(x, z)` plane.
    pub heading: f32,
    target_heading: f32,
    since_choice_m: f32,
    since_fed_m: f32,
    /// Distance crawled so far (m).
    pub walked_m: f64,
    /// Flesh, food in the gut, and what waits to be dropped with the next pellet (`mol`).
    pub soft: Cnp,
    pub gut: Cnp,
    rectum: Cnp,
    /// Sand in the gut and waiting for the next pellet: bed volume and its fines (`m^3`).
    gut_sand: [f64; 2],
    rectum_sand: [f64; 2],
    /// Most it has weighed (g fresh).
    pub peak_g: f32,
    rng: u32,
}

impl Cucumber {
    pub fn fresh_g(&self) -> f32 {
        self.soft.c as f32 / SOFT_C
    }

    pub fn length_m(&self) -> f32 {
        length_cm(self.fresh_g()) * 0.01
    }

    /// Weight relative to the most it has weighed.
    pub fn condition(&self) -> f32 {
        self.fresh_g() / self.peak_g
    }

    pub fn head(&self) -> [f32; 2] {
        self.path[0]
    }

    /// Point `s` metres behind the head along the body.
    pub fn along(&self, s: f32) -> [f32; 2] {
        let mut left = s;
        for w in self.path.windows(2) {
            let d = dist(w[0], w[1]);
            if d >= left && d > 0.0 {
                let t = left / d;
                return std::array::from_fn(|k| w[0][k] + (w[1][k] - w[0][k]) * t);
            }
            left -= d;
        }
        *self.path.last().expect("a body")
    }

    /// Sand taken in per day (`m^3` of bed).
    fn intake_m3_day(&self, porosity: f32) -> f32 {
        INTAKE_G * self.fresh_g().powf(INTAKE_EXP) * 1e-3 / (RHO_GRAIN * (1.0 - porosity))
    }

    fn crawl_m_day(&self) -> f32 {
        CRAWL_M_PER_DAY * (self.length_m() / TYPICAL_LENGTH_M).sqrt()
    }

    fn random(&mut self) -> f32 {
        roll(&mut self.rng)
    }

    /// Move the head to `to`; the rest of the body follows its path.
    fn drag_to(&mut self, to: [f32; 2]) {
        self.walked_m += dist(self.path[0], to) as f64;
        self.path[0] = to;
        if dist(to, self.path[1]) >= PATH_STEP_M {
            self.path.insert(0, to);
        }
        // Forget what lies behind the tail
        let length = self.length_m();
        let mut s = 0.0;
        for i in 1..self.path.len() {
            s += dist(self.path[i - 1], self.path[i]);
            if s > length {
                self.path.truncate(i + 1);
                break;
            }
        }
    }
}

fn length_cm(fresh_g: f32) -> f32 {
    (fresh_g / MASS_A).cbrt()
}

fn soft_c_mol(length_cm: f32) -> f64 {
    (MASS_A * length_cm.powi(3) * SOFT_C) as f64
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CucumberTelemetry {
    pub alive: usize,
    /// Largest one.
    pub length_cm: f32,
    pub fresh_g: f32,
    /// Lowest weight of any of them relative to the most it has weighed.
    pub condition: f32,
    /// Sand passed through their guts so far (kg dry), and the aragonite dissolved in it (g).
    pub sand_kg: f32,
    pub dissolved_g: f32,
    pub pellets: usize,
}

/// Where a body of a given width fits on the sand (derived from the geometry).
#[derive(Clone, Debug, Default)]
struct Ground {
    /// Sand patch nearest to each sand cell.
    patch: Vec<u32>,
    walkable: Vec<bool>,
    radius_m: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CucumberState {
    pub cucumbers: Vec<Cucumber>,
    pub pellets: Vec<Pellet>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and
    /// given back to the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    /// Sand passed through the gut (`m^3` of bed) and aragonite dissolved from it (`mol`).
    pub sand_eaten_m3: f64,
    pub dissolved_mol: f64,
    pub starved: u32,
    next_id: u32,
    #[serde(skip)]
    ground: Ground,
}

/// The parts of the tank a cucumber feeds on and gives back to.
pub struct SandFlat<'a> {
    pub baked: &'a BakedAquascape,
    pub bed: &'a JaubertBedConfig,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub sand: &'a mut SandSurface,
    pub sand_chem: &'a mut SandBedChemState,
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
}

impl CucumberState {
    /// Add cucumbers of `length_m`, or take the largest out, until there are `count` (fewer if
    /// there is no stretch of open sand long enough). One taken out leaves its gut's sand behind.
    pub fn set_count(
        &mut self,
        count: usize,
        length_m: f32,
        baked: &BakedAquascape,
        sand: &mut SandSurface,
        seed: u64,
    ) {
        while self.cucumbers.len() > count {
            let i = (0..self.cucumbers.len())
                .max_by(|&a, &b| {
                    let g = |i: usize| self.cucumbers[i].fresh_g();
                    g(a).total_cmp(&g(b))
                })
                .expect("not empty");
            let c = self.cucumbers.remove(i);
            for m in [c.soft, c.gut, c.rectum] {
                self.exported.add(m);
            }
            empty_gut(&c, sand);
        }
        let length_m = length_m.clamp(LENGTHS_M[0], LENGTHS_M[1]);
        while self.cucumbers.len() < count {
            self.ground.refresh(baked, sand, BODY_RADIUS * length_m);
            self.next_id += 1;
            let mut rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x2c1b_3c6d));
            let n = (length_m / PATH_STEP_M).ceil() as usize + 1;
            let Some((path, heading)) = self.find_bed(n, sand, &mut rng) else {
                break;
            };
            let soft = MAKEUP.tissue(soft_c_mol(length_m * 100.0));
            self.imported.add(soft);
            self.cucumbers.push(Cucumber {
                id: self.next_id,
                path,
                heading,
                target_heading: heading,
                since_choice_m: 0.0,
                since_fed_m: 0.0,
                walked_m: 0.0,
                soft,
                gut: Cnp::default(),
                rectum: Cnp::default(),
                gut_sand: [0.0; 2],
                rectum_sand: [0.0; 2],
                peak_g: soft.c as f32 / SOFT_C,
                rng,
            });
        }
    }

    /// Room for a body of `n` points on the open sand, clear of the others, and its heading.
    fn find_bed(
        &self,
        n: usize,
        sand: &SandSurface,
        rng: &mut u32,
    ) -> Option<(Vec<[f32; 2]>, f32)> {
        (0..PLACES_TRIED).find_map(|_| {
            *rng = hash_u32(rng.wrapping_add(0x9e37_79b9));
            let cell = *rng as usize % sand.len();
            let heading = unit_24(hash_u32(*rng)) * std::f32::consts::TAU;
            let head = sand.cell_xz(cell % sand.nx, cell / sand.nx);
            let path: Vec<[f32; 2]> = (0..n)
                .map(|i| {
                    let s = i as f32 * PATH_STEP_M;
                    [head[0] - s * heading.cos(), head[1] - s * heading.sin()]
                })
                .collect();
            let free = |q: [f32; 2]| {
                self.ground.fits(sand, q)
                    && self.cucumbers.iter().all(|c| {
                        c.path
                            .iter()
                            .all(|&o| dist(o, q) > 3.0 * self.ground.radius_m)
                    })
            };
            path.iter().all(|&q| free(q)).then_some((path, heading))
        })
    }

    /// The rocks were moved: one that lies where a rock is now is put on open sand, or taken out if there
    /// is none long enough.
    pub(crate) fn rearranged(&mut self, baked: &BakedAquascape, sand: &mut SandSurface) {
        self.ground = Ground::default();
        for mut c in std::mem::take(&mut self.cucumbers) {
            self.ground.refresh(baked, sand, BODY_RADIUS * c.length_m());
            if !c.path.iter().all(|&q| self.ground.fits(sand, q)) {
                let Some((path, heading)) = self.find_bed(c.path.len(), sand, &mut c.rng) else {
                    for m in [c.soft, c.gut, c.rectum] {
                        self.exported.add(m);
                    }
                    empty_gut(&c, sand);
                    continue;
                };
                c.path = path;
                (c.heading, c.target_heading) = (heading, heading);
            }
            self.cucumbers.push(c);
        }
    }

    /// Carbon, nitrogen and phosphorus in all cucumbers (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for c in &self.cucumbers {
            for m in [c.soft, c.gut, c.rectum] {
                t.add(m);
            }
        }
        t
    }

    /// Sand in guts and pellets: bed volume and the fines part of it (`m^3`).
    pub fn sand_m3(&self) -> [f64; 2] {
        let mut t = [0.0; 2];
        for c in &self.cucumbers {
            for k in 0..2 {
                t[k] += c.gut_sand[k] + c.rectum_sand[k];
            }
        }
        for p in &self.pellets {
            t[0] += p.volume_m3 as f64;
            t[1] += p.fines_m3 as f64;
        }
        t
    }

    pub fn telemetry(&self, porosity: f32) -> CucumberTelemetry {
        let largest = self
            .cucumbers
            .iter()
            .fold(0.0_f32, |m, c| m.max(c.fresh_g()));
        CucumberTelemetry {
            alive: self.cucumbers.len(),
            length_cm: length_cm(largest),
            fresh_g: largest,
            condition: self.cucumbers.iter().fold(1.0, |m, c| c.condition().min(m)),
            sand_kg: self.sand_eaten_m3 as f32 * RHO_GRAIN * (1.0 - porosity),
            dissolved_g: self.dissolved_mol as f32 * molar_mass::CACO3,
            pellets: self.pellets.len(),
        }
    }

    /// Crawl, feed, digest, grow or shrink. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(&mut self, tank: &mut SandFlat, day: f32, dt_s: f32, flux: &mut [f32]) {
        self.crumble(tank, |p| day - p.day > PELLET_DAYS);
        if self.cucumbers.is_empty() {
            return;
        }
        let mut animals = std::mem::take(&mut self.cucumbers);
        for k in 0..animals.len() {
            let others: Vec<[f32; 2]> = (0..animals.len())
                .filter(|&j| j != k)
                .flat_map(|j| animals[j].path.iter().copied().step_by(3))
                .collect();
            let c = &mut animals[k];
            self.ground
                .refresh(tank.baked, tank.sand, BODY_RADIUS * c.length_m());
            let way = c.crawl_m_day() * dt_s / SECONDS_PER_DAY;
            let n = (way / PATH_STEP_M).ceil().max(1.0) as usize;
            for i in 0..n {
                self.crawl(c, way / n as f32, &others, tank);
                if c.since_fed_m >= PATH_STEP_M || (i == n - 1 && c.since_fed_m > 0.0) {
                    self.feed(c, tank);
                }
                self.digest(c, tank, day, dt_s / n as f32, flux);
            }
        }
        // The dead rot where they lie
        animals.retain(|c| {
            let alive = c.condition() > STARVED;
            if !alive {
                let cell = self.water_cell(tank, c.head());
                for m in [c.soft, c.gut, c.rectum] {
                    tank.macroalga.add_litter(m, cell as u32);
                    self.returned.add(m);
                }
                empty_gut(c, tank.sand);
                self.starved += 1;
            }
            alive
        });
        self.cucumbers = animals;
    }

    fn patch_at(&self, sand: &SandSurface, q: [f32; 2]) -> usize {
        let (i, k) = sand.cell_at(q[0], q[1]);
        self.ground.patch[idx_2d(i, k, sand.nx)] as usize
    }

    fn water_cell(&self, tank: &SandFlat, q: [f32; 2]) -> usize {
        tank.baked.patches.bulk_cell_idx[self.patch_at(tank.sand, q)] as usize
    }

    /// Food on the sand (`g/m^2`) at `q`.
    fn food_at(&self, tank: &SandFlat, q: [f32; 2]) -> f32 {
        let i = self.patch_at(tank.sand, q);
        let e = &tank.ecology;
        let n = e.n_patches;
        e.detritus_g_m2[i]
            + FILM_G_M2[ALGAE_DIATOM] * e.algae_cover[ALGAE_DIATOM * n + i]
            + CYANO_TASTE * FILM_G_M2[ALGAE_CYANO] * e.algae_cover[ALGAE_CYANO * n + i]
    }

    /// Move the head by `ds` metres, or turn on the spot where it cannot go on.
    fn crawl(&mut self, c: &mut Cucumber, ds: f32, others: &[[f32; 2]], tank: &SandFlat) {
        const DIRECTIONS: usize = 24;
        let r = self.ground.radius_m;
        let choose = c.since_choice_m > 0.5 * r;
        let whim: [f32; DIRECTIONS] = std::array::from_fn(|_| c.random());
        let step = |h: f32, d: f32| {
            let q = c.path[0];
            [q[0] + d * h.cos(), q[1] + d * h.sin()]
        };
        // Its own tail and other cucumbers are in the way too, unless it already lies on them
        let taken = |q: [f32; 2]| {
            let near = |o: &[f32; 2]| dist(*o, q) < APART * r && dist(*o, q) < dist(*o, c.path[0]);
            let neck = (NECK * r / PATH_STEP_M) as usize;
            others.iter().any(near) || c.path.iter().skip(neck).any(near)
        };
        let ahead = step(c.heading, 0.5 * r);
        // The very next step counts too: the edge of the open sand has notches
        let blocked = !self.ground.fits(tank.sand, step(c.heading, ds))
            || !self.ground.fits(tank.sand, ahead)
            || taken(ahead);
        if blocked || choose {
            const LOOK: usize = 8;
            let mut best = (f32::NEG_INFINITY, c.heading);
            for (d, noise) in whim.iter().enumerate() {
                let turn = (d as f32 / DIRECTIONS as f32 - 0.5) * std::f32::consts::TAU;
                let h = c.heading + turn;
                let mut free = 0;
                let mut food = 0.0;
                for l in 1..=LOOK {
                    if !self.ground.fits(tank.sand, step(h, ds)) {
                        break;
                    }
                    let q = step(h, 0.5 * r * l as f32);
                    if !self.ground.fits(tank.sand, q) || taken(q) {
                        break;
                    }
                    free = l;
                    food += self.food_at(tank, q);
                }
                let food = food / LOOK as f32;
                let score = if free > 0 {
                    pick::OPEN * free as f32 / LOOK as f32
                        + pick::FOOD * food / (food + TASTY_G_M2)
                        + pick::AHEAD * turn.cos()
                        + pick::CHANCE * noise
                } else {
                    // Hemmed in: grope about until something opens
                    noise - pick::HEMMED_IN
                };
                if score > best.0 {
                    best = (score, h);
                }
            }
            c.target_heading = best.1;
            c.since_choice_m = 0.0;
        }
        // A soft body bends within about its own width
        let bend = ds
            / if blocked {
                TIGHT_BEND * r
            } else {
                WIDE_BEND * r
            };
        let off = wrap(c.target_heading - c.heading);
        c.heading = wrap(c.heading + off.clamp(-bend, bend));
        let to = [
            c.path[0][0] + ds * c.heading.cos(),
            c.path[0][1] + ds * c.heading.sin(),
        ];
        c.since_choice_m += ds;
        // One that no longer fits where it is (it grew, sand slid) may still crawl out
        if self.ground.fits(tank.sand, to) || !self.ground.fits(tank.sand, c.path[0]) {
            c.since_fed_m += ds;
            c.drag_to(clamp_to_tank(to, r, tank.baked));
        }
    }

    /// Mop up the last stretch of sand.
    fn feed(&mut self, c: &mut Cucumber, tank: &mut SandFlat) {
        let way = std::mem::take(&mut c.since_fed_m);
        let width = MOUTH_WIDTH * c.length_m();
        let porosity = tank.sand.porosity;
        let head = c.head();
        let near = 0.5 * width;
        // Pellets it comes across fall apart
        self.crumble(tank, |p| dist(p.pos, head) < near);

        // Sand
        let want = c.intake_m3_day(porosity) / c.crawl_m_day() * way;
        let [vol, fines] = tank.sand.ingest(head, near, want);
        c.gut_sand[0] += vol as f64;
        c.gut_sand[1] += fines as f64;
        self.sand_eaten_m3 += vol as f64;

        // What lies on it
        let p = &tank.baked.patches;
        let n = p.len();
        let mol = tank.ecology.detritus_params;
        let mut food = Cnp::default();
        const SAMPLES: usize = 7;
        let across = [-c.heading.sin(), c.heading.cos()];
        for s in 0..SAMPLES {
            let a = ((s as f32 + 0.5) / SAMPLES as f32 - 0.5) * width;
            let q = [head[0] + a * across[0], head[1] + a * across[1]];
            let i = self.patch_at(tank.sand, q);
            let area = p.area_m2[i].max(1e-7);
            let part = (way * width / SAMPLES as f32 / area).min(1.0);
            let e = &mut tank.ecology;
            let off = e.detritus_g_m2[i] * part * PICK_UP[0];
            e.detritus_g_m2[i] -= off;
            let detritus = (off * area) as f64;
            let mut film = 0.0;
            for (k, a) in [ALGAE_DIATOM, ALGAE_CYANO].into_iter().enumerate() {
                let cover = &mut e.algae_cover[a * n + i];
                let off = *cover * part * PICK_UP[k + 1];
                *cover -= off;
                film += (off * FILM_G_M2[a] * area) as f64;
            }
            e.refresh_cover_sums(i);
            // Films are built with 70% of the detritus N and P content (see `ecology`)
            food.add(Cnp {
                c: (detritus + film) * mol.mol_c_per_g as f64,
                n: (detritus + FILM_NP * film) * mol.mol_n_per_g as f64,
                p: (detritus + FILM_NP * film) * mol.mol_p_per_g as f64,
            });
        }

        // What is buried in it
        let sc = &mut tank.sand_chem;
        let (nx, nz) = (sc.dims.nx as usize, sc.dims.nz as usize);
        let dx = sc.dims.dx_horiz;
        let layer = tank.bed.sand_mean_depth_m / sc.dims.n_sand_layers as f32;
        let ix = ((head[0] / dx) as usize).min(nx - 1);
        let iz = ((head[1] / dx) as usize).min(nz - 1);
        let top = idx_sand(ix, sc.dims.total_layers() - 1, iz, nx, nz);
        let buried = &mut sc.buried_detritus_g[top];
        let g = *buried * (vol / (dx * dx * layer)).min(1.0);
        *buried -= g;
        food.add(Cnp {
            c: g as f64 * mol.mol_c_per_g as f64,
            n: g as f64 * mol.mol_n_per_g as f64,
            p: g as f64 * mol.mol_p_per_g as f64,
        });
        self.eaten.add(food);
        c.gut.add(food);
    }

    /// Digest, breathe, grow or shrink, and drop pellets.
    fn digest(
        &mut self,
        c: &mut Cucumber,
        tank: &mut SandFlat,
        day: f32,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        let days = dt_s / SECONDS_PER_DAY;
        let n_bulk = tank.chem.bulk_dims.len();
        let head = c.head();
        let cell = self.water_cell(tank, head);
        let q10 = q10_from(RESP_Q10, tank.temp_c[cell], RESP_AT_C);
        let out = 1.0 - (-(days / GUT_DAYS) as f64).exp();

        let mut passed = [0.0; 2];
        for k in 0..2 {
            passed[k] = c.gut_sand[k] * out;
            c.gut_sand[k] -= passed[k];
            c.rectum_sand[k] += passed[k];
        }
        let digested = c.gut.scaled(out);
        c.gut.add(digested.scaled(-1.0));

        // Hunger shows in what it can absorb against what it burns
        let full_resp = (RESP * c.fresh_g().powf(RESP_EXP) * q10 * days) as f64;
        let fed = (ABSORB[0] * digested.c / full_resp.max(1e-30)).min(1.0);
        let resp = full_resp * (RESP_STARVED as f64 + (1.0 - RESP_STARVED as f64) * fed);
        let nh3 = tank.chem.nh3_mg_l(cell, tank.temp_c[cell]);
        let resp = resp + c.soft.c * nh3_wasting(nh3, NH3_LC50_INVERTEBRATE, STARVED, days);
        let l = length_cm(c.fresh_g());
        let longer = GROWTH_PER_YEAR / DAYS_PER_YEAR * (MAX_LENGTH_CM - l).max(0.0) * days;
        // One that has shrunk may fill out again quickly
        let regain = if c.condition() < 1.0 { REGAINS } else { 1.0 };
        let growth = (soft_c_mol(l + regain * longer) - c.soft.c).max(0.0);

        let used = Cnp {
            c: (ABSORB[0] * digested.c).min(growth + resp),
            n: ABSORB[1] * digested.n,
            p: ABSORB[2] * digested.p,
        };
        let mut unused = digested;
        unused.add(used.scaled(-1.0));
        c.rectum.add(unused);
        let waste = MAKEUP.grow(&mut c.soft, used, resp, f64::INFINITY);
        c.peak_g = c.peak_g.max(c.fresh_g());
        self.returned.add(waste);
        // Gut acid dissolves aragonite from the sand passing through
        let grains_kg = passed[0] * (RHO_GRAIN * (1.0 - tank.sand.porosity)) as f64;
        let aragonite = DISSOLVED * grains_kg * 1000.0 / molar_mass::CACO3_F64;
        self.dissolved_mol += aragonite;
        let mut water = Surroundings { flux, n_bulk, cell };
        water.take_up(waste, aragonite);

        let pellet = (c.intake_m3_day(tank.sand.porosity) / PELLETS_PER_DAY) as f64;
        while c.rectum_sand[0] >= pellet && pellet > 0.0 {
            let share = pellet / c.rectum_sand[0];
            let fines = c.rectum_sand[1] * share;
            c.rectum_sand[0] -= pellet;
            c.rectum_sand[1] -= fines;
            let tail = c.along(c.length_m());
            let r = 0.5 * self.ground.radius_m;
            let off = [(c.random() - 0.5) * r, (c.random() - 0.5) * r];
            let pos = clamp_to_tank(
                [tail[0] + off[0], tail[1] + off[1]],
                PELLET_FROM_GLASS_M,
                tank.baked,
            );
            self.pellets.push(Pellet {
                pos,
                volume_m3: pellet as f32,
                fines_m3: fines as f32,
                day,
            });
            // Ordinary detritus as far as the composition allows; the rest rots with the litter
            let feces = c.rectum.scaled(share);
            c.rectum.add(feces.scaled(-1.0));
            let mol = tank.ecology.detritus_params;
            let per_g = Cnp::per_gram(&mol);
            let g = (feces.c / per_g.c)
                .min(feces.n / per_g.n)
                .min(feces.p / per_g.p)
                .max(0.0);
            let i = self.patch_at(tank.sand, pos);
            tank.ecology.detritus_g_m2[i] += g as f32 / tank.baked.patches.area_m2[i].max(1e-7);
            let mut rest = feces;
            rest.add(per_g.scaled(-g));
            tank.macroalga.add_litter(rest, cell as u32);
            self.returned.add(feces);
        }
    }

    /// Pellets that meet `when` fall apart: their sand goes back to the bed and covers what lies
    /// there.
    fn crumble(&mut self, tank: &mut SandFlat, when: impl Fn(&Pellet) -> bool) {
        if self.pellets.is_empty() {
            return;
        }
        if self.ground.patch.len() != tank.sand.len() {
            self.ground.refresh(tank.baked, tank.sand, ANY_RADIUS_M);
        }
        let mut kept = Vec::with_capacity(self.pellets.len());
        for p in std::mem::take(&mut self.pellets) {
            if !when(&p) {
                kept.push(p);
                continue;
            }
            tank.sand
                .cast(p.pos, PELLET_HEAP_M, p.volume_m3, p.fines_m3);
            let i = self.patch_at(tank.sand, p.pos);
            let area = tank.baked.patches.area_m2[i].max(1e-7);
            // One grain deep is enough to hide it
            let covered = (p.volume_m3 / (area * tank.sand.d_coarse_m)).min(1.0);
            let g = tank.ecology.detritus_g_m2[i] * covered;
            tank.ecology.detritus_g_m2[i] -= g;
            let dx = tank.sand_chem.dims.dx_horiz;
            let ix = ((p.pos[0] / dx) as usize).min(tank.sand_chem.dims.nx as usize - 1);
            let iz = ((p.pos[1] / dx) as usize).min(tank.sand_chem.dims.nz as usize - 1);
            bury_detritus_in_sand(tank.sand_chem, tank.bed, ix, iz, g * area);
        }
        self.pellets = kept;
    }
}

impl Ground {
    /// Is there room for the body around `q`?
    fn fits(&self, sand: &SandSurface, q: [f32; 2]) -> bool {
        let (w, d) = (sand.nx as f32 * sand.dx, sand.nz as f32 * sand.dx);
        if q[0] < 0.0 || q[1] < 0.0 || q[0] >= w || q[1] >= d {
            return false;
        }
        let (i, k) = sand.cell_at(q[0], q[1]);
        self.walkable[idx_2d(i, k, sand.nx)]
    }

    fn refresh(&mut self, baked: &BakedAquascape, sand: &SandSurface, radius_m: f32) {
        // In 1 mm classes, so that a reloaded tank finds the same
        let radius_m = (radius_m * 1000.0).ceil() / 1000.0;
        let n = sand.len();
        if self.walkable.len() == n && self.radius_m == radius_m {
            return;
        }
        self.radius_m = radius_m;
        let (nx, nz) = (sand.nx, sand.nz);
        // Rock standing on the sand, or hanging too low over it (against the initial bed)
        let barred: Vec<usize> = (0..n)
            .filter(|&c| !sand.open[c] || sand.ceiling[c] - sand.h0[c] < 2.0 * radius_m)
            .collect();
        let edge: Vec<[f32; 2]> = barred
            .iter()
            .filter(|&&c| {
                let (i, k) = (c % nx, c / nx);
                [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(a, b)| {
                        let (i, k) = (i as isize + a, k as isize + b);
                        i >= 0
                            && k >= 0
                            && i < nx as isize
                            && k < nz as isize
                            && barred
                                .binary_search(&idx_2d(i as usize, k as usize, nx))
                                .is_err()
                    })
            })
            .map(|&c| sand.cell_xz(c % nx, c / nx))
            .collect();
        let (w, d) = (nx as f32 * sand.dx, nz as f32 * sand.dx);
        let fits: Vec<bool> = (0..n)
            .map(|c| {
                if barred.binary_search(&c).is_ok() {
                    return false;
                }
                let q = sand.cell_xz(c % nx, c / nx);
                let glass = q[0].min(q[1]).min(w - q[0]).min(d - q[1]);
                glass > radius_m && edge.iter().all(|&e| dist(e, q) > radius_m)
            })
            .collect();
        // Only the largest connected stretch of sand, so that none is put into a dead pocket
        let mut label = vec![0u32; n];
        let (mut count, mut largest) = (0, (0, 0));
        for start in 0..n {
            if !fits[start] || label[start] != 0 {
                continue;
            }
            count += 1;
            label[start] = count;
            let mut stack = vec![start];
            let mut size = 0;
            while let Some(c) = stack.pop() {
                size += 1;
                let (i, k) = (c % nx, c / nx);
                let mut visit = |j: usize| {
                    if fits[j] && label[j] == 0 {
                        label[j] = count;
                        stack.push(j);
                    }
                };
                if i > 0 {
                    visit(c - 1);
                }
                if i + 1 < nx {
                    visit(c + 1);
                }
                if k > 0 {
                    visit(c - nx);
                }
                if k + 1 < nz {
                    visit(c + nx);
                }
            }
            if size > largest.0 {
                largest = (size, count);
            }
        }
        self.walkable = label.iter().map(|&l| l != 0 && l == largest.1).collect();

        if self.patch.len() != n {
            let p = &baked.patches;
            let on_sand: Vec<usize> = (0..p.len())
                .filter(|&i| PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop)
                .collect();
            self.patch = (0..n)
                .map(|c| {
                    let q = sand.cell_xz(c % nx, c / nx);
                    on_sand
                        .iter()
                        .copied()
                        .min_by(|&a, &b| {
                            let f = |i: usize| dist([p.pos_x[i], p.pos_z[i]], q);
                            f(a).total_cmp(&f(b))
                        })
                        .unwrap_or(0) as u32
                })
                .collect();
        }
    }
}

fn empty_gut(c: &Cucumber, sand: &mut SandSurface) {
    let tail = c.along(c.length_m());
    let [v, f]: [f64; 2] = std::array::from_fn(|k| c.gut_sand[k] + c.rectum_sand[k]);
    sand.cast(tail, GUT_HEAP_M, v as f32, f as f32);
}

fn clamp_to_tank(q: [f32; 2], room: f32, baked: &BakedAquascape) -> [f32; 2] {
    let t = &baked.field.tank;
    [
        q[0].clamp(room, t.length_x - room),
        q[1].clamp(room, t.depth_z - room),
    ]
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Angle in `-pi..pi`.
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlowSolveOptions, LightSolveOptions, ReefWorld, TankConfig};

    #[test]
    fn it_gets_away_from_every_spot_whichever_way_it_faces() {
        let mut w = ReefWorld::build(
            TankConfig::default(),
            FlowSolveOptions {
                coarse_steps: 20,
                warmup_steps: 5,
                average_steps: 5,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 1,
                bounce_samples: 1,
                volume_samples: 1,
                ..Default::default()
            },
        );
        w.set_cucumbers(1);
        let mut state = std::mem::take(&mut w.cucumbers);
        let mut c = state.cucumbers.remove(0);
        state
            .ground
            .refresh(&w.baked, &w.sand, BODY_RADIUS * c.length_m());
        let tank = SandFlat {
            baked: &w.baked,
            bed: &w.config.bed,
            chem: &w.bulk_chem,
            temp_c: &w.thermal.temp_c,
            sand: &mut w.sand,
            sand_chem: &mut w.sand_chem,
            ecology: &mut w.ecology,
            macroalga: &mut w.macroalga,
        };
        let nx = tank.sand.nx;
        let spots: Vec<[f32; 2]> = (0..tank.sand.len())
            .filter(|&i| state.ground.walkable[i])
            .map(|i| tank.sand.cell_xz(i % nx, i / nx))
            .collect();
        assert!(spots.len() > 10_000);
        for &q in &spots {
            for d in 0..6 {
                c.heading = wrap(d as f32 / 6.0 * std::f32::consts::TAU + 0.1);
                c.target_heading = c.heading;
                c.path = vec![q, q];
                c.walked_m = 0.0;
                for _ in 0..40 {
                    state.crawl(&mut c, PATH_STEP_M, &[], &tank);
                }
                assert!(
                    c.walked_m > 0.025,
                    "stuck at {q:?} facing {d}: {} m",
                    c.walked_m
                );
            }
        }
    }
}
