//! Sand-sifting stars (*Archaster typicus*): sea stars that live in the sand of lagoons and clean it.
//!
//! They keep the hours of the tide, not of the sun: buried just under the surface at high water, out at low water, when
//! they glide over the sand by day or night. One puts its stomach out over the sand and digests what is there: waste,
//! films of algae, leftovers, and some of the worms and other small animals. It climbs neither rock nor glass here.
//!
//! The model follows how many worms there are ([`EcologyState::infauna_density`]), not their matter. What a star eats
//! of them comes out of the waste that they live in and feed on, as for the copepods that fishes pick.
//!
//! Carbon, nitrogen and phosphorus are followed exactly ([`SandStarState::total`]).
//!
//! Sources in `docs/sources/sea-stars.md`. Constants marked "assumed" have no measurement behind them.

use reef_kernels::chem::{SP_CA, SP_DIC, SP_MG, SP_TA};
use reef_kernels::rates::q10_from;
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::units::{molar_mass, DAYS_PER_YEAR, HOURS_PER_DAY, SECONDS_PER_DAY};
use reef_kernels::{idx_2d, idx_sand};
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::cucumber::SandFlat;
use crate::ecology::{leave_waste, EcologyState, LONGEST_FRAME_S, VIEWER_STEP_S};
use crate::matter::{nh3_wasting, Body, Cnp, Makeup, Surroundings, NH3_LC50_INVERTEBRATE};
use crate::random::roll;
use crate::sand_ground::{clamp_to_tank, dist, mop_up, wrap, Ground, Room};
use crate::sandbed::SandSurface;

/// Size is the length of an arm from the middle of the mouth. The one put in (m; as sold, assumed).
pub const BOUGHT_ARM_M: f32 = 0.035;
/// Growth (mm a month) = `GROWTH.0 + GROWTH.1 * exp(-GROWTH.2 * R)`, R in mm, in the Philippines at 28 to 34 C.
const GROWTH: (f32, f32, f32) = (0.178, 5.734, 0.048);
/// Fresh mass (g) = `MASS.0 * R^MASS.1`, R in mm.
const MASS: (f32, f32) = (0.0007, 2.499);
/// Soft tissue: carbon per fresh mass of the whole animal (`mol/g`), half of the 11.2% of it that burns in sea stars;
/// molar C:N and C:P (assumed, as in the urchins).
const SOFT_C: f32 = 0.056 / molar_mass::C;
const MAKEUP: Makeup = Makeup {
    c_to_n: 5.0,
    c_to_p: 120.0,
};
/// Share of the fresh mass that is calcite (sea stars are 33% dry matter), its magnesium (assumed, as in the urchins),
/// and its molar mass (g/mol).
const SKELETON: f32 = 0.20;
const SKELETON_MG: f32 = 0.12;
const CALCITE_G_MOL: f32 = 100.0;

/// Heat given off (W) = `exp(HEAT.0) * m^HEAT.1` at 16.5 C, `m` g of fresh soft tissue (the sea star *Marthasterias
/// glacialis*); the share of the animal that is soft (assumed), and heat per mole of oxygen (J), about as much as
/// carbon burnt.
const HEAT: (f32, f32) = (-7.36, 0.52);
const RESP_AT_C: f32 = 16.5;
const RESP_Q10: f32 = 2.0;
const SOFT_SHARE: f32 = 0.5;
const J_PER_MOL_O2: f32 = 450_000.0;
/// What is left of that in one that starves (assumed).
const RESP_STARVED: f32 = 0.4;
/// Most it eats per day (g dry), relative to its fresh mass: that of the sand star *Astropecten irregularis* (2% of its
/// weight a day when grown, 18% when small, of prey that is a fifth dry, twice as much at 25 C as at 14 C), and
/// twice that again, since waste feeds less than clams do (assumed).
const INTAKE: f32 = 0.034;
const INTAKE_EXP: f32 = 0.6;
/// *Astropecten* digests soft prey "well within 24 hours".
const GUT_DAYS: f32 = 0.6;
/// Share that it can digest of flesh, and of waste and films: the latter as the sea cucumber.
const DIGEST_FLESH: f64 = 0.80;
const DIGEST_WASTE: f64 = 0.30;
/// Below this share of its normal soft tissue it dies, and it stores up to `FULL` times that. It wants less food once
/// within `APPETITE_RANGE` of full (assumed).
const STARVED: f32 = 0.35;
const FULL: f32 = 1.10;
const APPETITE_RANGE: f32 = 0.25;
/// It lengthens from this share of its normal soft tissue on, at full speed with this much more (assumed).
const GROWS_FROM: f32 = 0.85;
const GROWS_RANGE: f32 = 0.15;

/// Dry mass of all animals in the sand at their greatest density (`infauna_density` of 1, g/m2): that of the
/// macrofauna in the south-west lagoon of New Caledonia, free of ash.
pub const INFAUNA_G_M2: f32 = 13.0;
/// Share that one pass takes of what is under its stomach: waste, diatoms, cyanobacteria; and of the worms, most of
/// which sit deeper or slip away (assumed).
const PICKS_UP: [f32; 3] = [0.5, 0.5, 0.2];
const CATCHES: f32 = 0.10;
/// Width of the stomach that it puts out, against the length of an arm (assumed).
const STOMACH: f32 = 0.45;

/// Way made per hour (m) while feeding by one with arms of `TYPICAL_ARM_M`; goes with the square root of size
/// (assumed: running, one makes 30 m an hour).
const CREEPS_M_PER_H: f32 = 0.9;
const TYPICAL_ARM_M: f32 = 0.04;
/// Time from one low water to the next (days), and the share of it that a star is out: many more were seen while the
/// sea stood below 0.6 m, whatever the hour. That it keeps the beat in a tank is assumed, as is the share; a hungry
/// one stays out longer.
const TIDE_DAYS: f32 = 12.42 / HOURS_PER_DAY;
const OUT_FOR: f32 = 0.40;
const OUT_FOR_HUNGRY: f32 = 0.65;
/// How much slower a full one goes, and below which condition it is hungry (assumed).
const RESTS_WHEN_FULL: f32 = 0.7;
const HUNGRY_BELOW: f32 = 0.9;
/// Time to dig itself in or come out (s; assumed).
const DIGS_S: f32 = 150.0;
/// Width of the sand that it mixes, against the length of an arm, and how deep (m; assumed).
const SWATH: f32 = 1.2;
const RAKES_M: f32 = 0.001;
/// It feeds after each stretch of so much of an arm. What one stretch adds to the stirring of the sand below
/// (`EcologyState::snail_stir`), and the most (assumed).
const STRETCH: f32 = 0.25;
const STIRS: f32 = 0.10;
const MOST_STIR: f32 = 1.0;

/// Room it needs against the length of an arm: rock beside it only has to clear the disk, as the arms bend.
const ROOM: Room = Room {
    side_m: 0.55,
    glass_m: 0.95,
    height_m: 0.35,
};
/// How far it keeps from others, middle to middle, in arms.
const APART: f32 = 1.6;
/// How it picks its way: marks for open sand ahead, food, going straight on and chance; the food (g/m2) that counts
/// half as much as a feast; and how far it looks, in arms (assumed).
mod pick {
    pub const OPEN: f32 = 1.2;
    pub const FOOD: f32 = 1.0;
    pub const AHEAD: f32 = 0.5;
    pub const CHANCE: f32 = 0.5;
    pub const HEMMED_IN: f32 = 10.0;
    pub const TASTY_G_M2: f32 = 3.0;
    pub const LOOKS: f32 = 4.0;
}
/// It looks about after so much of an arm, and turns by a radian within so much (assumed).
const DECIDES: f32 = 1.0;
const BENDS: f32 = 0.5;
/// Days in a month, for growth.
const DAYS_PER_MONTH: f32 = DAYS_PER_YEAR / 12.0;
/// Smallest and largest star to buy (m), and how often a place for it is looked for.
const ARMS_M: [f32; 2] = [0.015, 0.07];
const PLACES_TRIED: usize = 4000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SandStar {
    pub id: u32,
    /// Middle of its mouth: world `(x, z)`.
    pub pos: [f32; 2],
    /// The way it goes in the `(x, z)` plane, whichever arm is in front.
    pub heading: f32,
    target_heading: f32,
    since_choice_m: f32,
    since_fed_m: f32,
    fed_at: [f32; 2],
    /// How deep it is: 0 = on the sand, 1 = quite buried.
    pub buried: f32,
    /// Distance gone so far (m).
    pub walked_m: f64,
    /// Length of an arm from the middle of the mouth (m).
    pub arm_m: f32,
    /// Soft tissue, and food in the gut that it can digest and that it cannot (`mol`).
    pub soft: Cnp,
    gut: Cnp,
    waste: Cnp,
    /// Calcite in its skeleton (`mol`).
    pub skeleton_mol: f64,
    rng: u32,
}

impl SandStar {
    pub fn fresh_g(&self) -> f32 {
        fresh_mass_g(self.arm_m)
    }

    /// Soft tissue relative to a healthy one of this size.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / soft_c_mol(self.arm_m)
    }

    fn intake_g_day(&self) -> f32 {
        INTAKE * self.fresh_g().powf(INTAKE_EXP)
    }

    /// Dry food (g) that still fits in.
    fn room_g(&self, mol_c_per_g: f32) -> f32 {
        let held = (self.gut.c + self.waste.c) as f32 / mol_c_per_g;
        let wants = ((FULL - self.condition()) / APPETITE_RANGE).clamp(0.0, 1.0);
        (self.intake_g_day() * GUT_DAYS * wants - held).max(0.0)
    }

    fn swallow(&mut self, food: Cnp, digest: f64) {
        self.gut.add(food.scaled(digest));
        self.waste.add(food.scaled(1.0 - digest));
    }

    /// How deep it wants to be on this day (with its fraction), and how fast it goes on (m/s).
    fn mood(&self, day: f32) -> (f32, f32) {
        let fed = ((self.condition() - HUNGRY_BELOW) / (FULL - HUNGRY_BELOW)).clamp(0.0, 1.0);
        let out_for = if self.condition() < HUNGRY_BELOW {
            OUT_FOR_HUNGRY
        } else {
            OUT_FOR
        };
        // Low water in the middle of its time out
        let from_low = ((day / TIDE_DAYS + 0.5).rem_euclid(1.0) - 0.5).abs();
        if from_low > 0.5 * out_for {
            return (1.0, 0.0);
        }
        let m_s =
            CREEPS_M_PER_H * HOURS_PER_DAY / SECONDS_PER_DAY * (self.arm_m / TYPICAL_ARM_M).sqrt();
        (0.0, m_s * (1.0 - RESTS_WHEN_FULL * fed))
    }

    fn body(&self) -> Cnp {
        let mut all = self.soft;
        all.add(self.gut);
        all.add(self.waste);
        all
    }
}

fn fresh_mass_g(arm_m: f32) -> f32 {
    MASS.0 * (arm_m * 1000.0).powf(MASS.1)
}

fn soft_c_mol(arm_m: f32) -> f32 {
    fresh_mass_g(arm_m) * SOFT_C
}

fn room_for(arm_m: f32) -> Room {
    Room::new(
        ROOM.side_m * arm_m,
        ROOM.glass_m * arm_m,
        ROOM.height_m * arm_m,
    )
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SandStarTelemetry {
    pub alive: usize,
    /// Arm of the largest.
    pub arm_mm: f32,
    /// Lowest condition of any of them (1 = well fed).
    pub condition: f32,
    /// Worms and the like eaten so far (g dry).
    pub worms_g: f32,
    pub starved: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SandStarState {
    pub stars: Vec<SandStar>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and given back to the
    /// tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    pub worms_g: f64,
    pub starved: u32,
    next_id: u32,
    #[serde(skip)]
    ground: Ground,
}

/// What a star can see of the tank while it picks its way.
struct Scene<'a> {
    ground: &'a Ground,
    sand: &'a SandSurface,
    ecology: &'a EcologyState,
    /// Columns of the sand along x and z, and their width (m).
    columns: (usize, usize, f32),
    others: &'a [[f32; 2]],
}

impl Scene<'_> {
    fn column(&self, q: [f32; 2]) -> usize {
        column_at(self.columns, q)
    }

    fn free(&self, s: &SandStar, q: [f32; 2]) -> bool {
        self.ground.fits(self.sand, q)
            && self.others.iter().all(|&o| {
                let d = dist(o, q);
                d > APART * s.arm_m || d > dist(o, s.pos)
            })
    }

    /// Move `s` on by `ds` metres, or turn it on the spot where it cannot go on.
    fn creep(&self, s: &mut SandStar, ds: f32, baked: &BakedAquascape) {
        const DIRECTIONS: usize = 16;
        const LOOK: usize = 6;
        let step = |h: f32, d: f32| [s.pos[0] + d * h.cos(), s.pos[1] + d * h.sin()];
        let stride = pick::LOOKS * s.arm_m / LOOK as f32;
        let blocked = !self.free(s, step(s.heading, ds)) || !self.free(s, step(s.heading, stride));
        let mut turn_to = None;
        if s.since_choice_m > DECIDES * s.arm_m || blocked {
            let mut rng = s.rng;
            let mut best = (f32::NEG_INFINITY, s.heading);
            for d in 0..DIRECTIONS {
                let turn = (d as f32 / DIRECTIONS as f32 - 0.5) * std::f32::consts::TAU;
                let h = s.heading + turn;
                let noise = roll(&mut rng);
                let (mut open, mut food) = (0, 0.0);
                for l in 1..=LOOK {
                    let q = step(h, stride * l as f32);
                    if !self.free(s, step(h, ds)) || !self.free(s, q) {
                        break;
                    }
                    open = l;
                    food += INFAUNA_G_M2 * self.ecology.infauna_density[self.column(q)];
                }
                let food = food / LOOK as f32;
                let score = if open > 0 {
                    pick::OPEN * open as f32 / LOOK as f32
                        + pick::FOOD * food / (food + pick::TASTY_G_M2)
                        + pick::AHEAD * turn.cos()
                        + pick::CHANCE * noise
                } else {
                    noise - pick::HEMMED_IN
                };
                if score > best.0 {
                    best = (score, h);
                }
            }
            turn_to = Some((best.1, rng));
        }
        if let Some((h, rng)) = turn_to {
            (s.target_heading, s.rng) = (h, rng);
            s.since_choice_m = 0.0;
        }
        let bend = ds / (BENDS * s.arm_m);
        s.heading = wrap(s.heading + wrap(s.target_heading - s.heading).clamp(-bend, bend));
        s.since_choice_m += ds;
        let to = [
            s.pos[0] + ds * s.heading.cos(),
            s.pos[1] + ds * s.heading.sin(),
        ];
        // One that no longer fits where it is (it grew, sand slid) may still creep out
        if self.ground.fits(self.sand, to) || !self.ground.fits(self.sand, s.pos) {
            s.pos = clamp_to_tank(to, ROOM.side_m * s.arm_m, baked);
            s.since_fed_m += ds;
            s.walked_m += ds as f64;
        }
    }
}

fn column_at((nx, nz, dx): (usize, usize, f32), q: [f32; 2]) -> usize {
    let ix = ((q[0] / dx) as usize).min(nx - 1);
    let iz = ((q[1] / dx) as usize).min(nz - 1);
    idx_2d(ix, iz, nx)
}

impl SandStarState {
    /// Add stars with arms of `arm_m`, or take the largest out, until there are `count` (fewer if there is no room on
    /// the open sand).
    pub fn set_count(
        &mut self,
        count: usize,
        arm_m: f32,
        baked: &BakedAquascape,
        sand: &SandSurface,
        seed: u64,
    ) {
        while self.stars.len() > count {
            let i = (0..self.stars.len())
                .max_by(|&a, &b| self.stars[a].arm_m.total_cmp(&self.stars[b].arm_m))
                .expect("not empty");
            let s = self.stars.remove(i);
            self.exported.add(s.body());
        }
        let arm_m = arm_m.clamp(ARMS_M[0], ARMS_M[1]);
        while self.stars.len() < count {
            self.next_id += 1;
            let mut rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x2c1b_3c6d));
            let Some(pos) = self.find_place(arm_m, baked, sand, &mut rng) else {
                break;
            };
            let soft = MAKEUP.tissue(soft_c_mol(arm_m) as f64);
            self.imported.add(soft);
            let heading = roll(&mut rng) * std::f32::consts::TAU;
            self.stars.push(SandStar {
                id: self.next_id,
                pos,
                heading,
                target_heading: heading,
                since_choice_m: 0.0,
                since_fed_m: 0.0,
                fed_at: pos,
                buried: 0.0,
                walked_m: 0.0,
                arm_m,
                soft,
                gut: Cnp::default(),
                waste: Cnp::default(),
                skeleton_mol: (fresh_mass_g(arm_m) * SKELETON / CALCITE_G_MOL) as f64,
                rng,
            });
        }
    }

    fn find_place(
        &mut self,
        arm_m: f32,
        baked: &BakedAquascape,
        sand: &SandSurface,
        rng: &mut u32,
    ) -> Option<[f32; 2]> {
        self.ground.refresh(baked, sand, room_for(arm_m));
        (0..PLACES_TRIED).find_map(|_| {
            let c = ((roll(rng) * sand.len() as f32) as usize).min(sand.len() - 1);
            let q = sand.cell_xz(c % sand.nx, c / sand.nx);
            let clear = |s: &SandStar| dist(s.pos, q) > APART * arm_m.max(s.arm_m);
            (self.ground.fits(sand, q) && self.stars.iter().all(clear)).then_some(q)
        })
    }

    /// The rocks were moved: one that lies where a rock is now is put on open sand, or taken out if there is no room.
    pub(crate) fn rearranged(&mut self, baked: &BakedAquascape, sand: &SandSurface) {
        self.ground = Ground::default();
        for mut s in std::mem::take(&mut self.stars) {
            self.ground.refresh(baked, sand, room_for(s.arm_m));
            if !self.ground.fits(sand, s.pos) {
                let Some(pos) = self.find_place(s.arm_m, baked, sand, &mut s.rng) else {
                    self.exported.add(s.body());
                    continue;
                };
                (s.pos, s.fed_at) = (pos, pos);
            }
            self.stars.push(s);
        }
    }

    /// Carbon, nitrogen and phosphorus in all stars (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        self.stars.iter().for_each(|s| t.add(s.body()));
        t
    }

    pub fn telemetry(&self) -> SandStarTelemetry {
        SandStarTelemetry {
            alive: self.stars.len(),
            arm_mm: self.stars.iter().fold(0.0, |m, s| s.arm_m.max(m)) * 1000.0,
            condition: self.stars.iter().fold(FULL, |m, s| s.condition().min(m)),
            worms_g: self.worms_g as f32,
            starved: self.starved,
        }
    }

    /// Dig in or come out, creep, feed, digest, grow or waste away. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(&mut self, tank: &mut SandFlat, day: f32, dt_s: f32, flux: &mut [f32]) {
        let mut stars = std::mem::take(&mut self.stars);
        for k in 0..stars.len() {
            let others = positions(&stars, k);
            let s = &mut stars[k];
            let mut ground = std::mem::take(&mut self.ground);
            ground.refresh(tank.baked, tank.sand, room_for(s.arm_m));
            let (deep, m_s) = s.mood(day);
            let stretch = STRETCH * s.arm_m;
            // Short steps: the viewer moves it at frame rate, here it eats along that way
            if dt_s >= VIEWER_STEP_S {
                s.buried = deep;
                let way = m_s * dt_s;
                let n = (way / stretch).ceil() as usize;
                for _ in 0..n {
                    Scene {
                        ground: &ground,
                        sand: tank.sand,
                        ecology: tank.ecology,
                        columns: columns(tank),
                        others: &others,
                    }
                    .creep(s, way / n as f32, tank.baked);
                    self.feed(s, &ground, tank);
                }
            } else if s.since_fed_m >= stretch {
                self.feed(s, &ground, tank);
            }
            let patch = ground.patch_at(tank.sand, s.pos);
            self.ground = ground;
            self.live(s, patch, tank, dt_s / SECONDS_PER_DAY, flux);
        }
        // The dead rot where they lie
        stars.retain(|s| {
            let alive = s.condition() > STARVED;
            if !alive {
                let patch = self.ground.patch_at(tank.sand, s.pos);
                leave_waste(tank.ecology, tank.macroalga, tank.baked, patch, s.body());
                self.returned.add(s.body());
                self.starved += 1;
            }
            alive
        });
        self.stars = stars;
    }

    /// Stir the last stretch, and eat what was in it.
    fn feed(&mut self, s: &mut SandStar, ground: &Ground, tank: &mut SandFlat) {
        /// What lies on the sand is taken at points this far apart (m), about the size of a surface patch.
        const POINTS_M: f32 = 0.004;
        let way = std::mem::take(&mut s.since_fed_m);
        s.fed_at = s.pos;
        if way <= 0.0 {
            return;
        }
        tank.sand.rake(s.pos, 0.5 * SWATH * s.arm_m, RAKES_M);
        let cols = columns(tank);
        let col = column_at(cols, s.pos);
        let e = &mut *tank.ecology;
        e.snail_stir[col] = (e.snail_stir[col] + STIRS).min(MOST_STIR.max(e.snail_stir[col]));
        let mol = e.detritus_params;
        let width = STOMACH * s.arm_m;
        let mut room = s.room_g(mol.mol_c_per_g);

        // Leftovers
        let patch = ground.patch_at(tank.sand, s.pos);
        let g = e.eat_morsels(patch, room, tank.baked);
        room -= g;
        self.take(s, Cnp::of_food(g, &mol), DIGEST_FLESH);

        // What lies on the sand
        let points = |m: f32| (m / POINTS_M).ceil().max(1.0) as usize;
        let (along, across) = (points(way), points(width));
        let (sn, cs) = s.heading.sin_cos();
        for i in 0..along * across {
            if room <= 0.0 {
                return;
            }
            let back = ((i / across) as f32 + 0.5) / along as f32 * way;
            let aside = (((i % across) as f32 + 0.5) / across as f32 - 0.5) * width;
            let q = [
                s.pos[0] - back * cs - aside * sn,
                s.pos[1] - back * sn + aside * cs,
            ];
            let patch = ground.patch_at(tank.sand, q);
            let area = tank.baked.patches.area_m2[patch].max(1e-7);
            let part = (way * width / (along * across) as f32 / area).min(1.0);
            let food = mop_up(e, tank.baked, patch, part, PICKS_UP);
            room -= food.c as f32 / mol.mol_c_per_g;
            self.take(s, food, DIGEST_WASTE);
        }

        // Worms and waste in the sand under it
        let sc = &mut *tank.sand_chem;
        let area = cols.2 * cols.2;
        let part = (way * width / area).min(1.0);
        let (ix, iz) = (col % cols.0, col / cols.0);
        let layers = sc.dims.total_layers();
        let cells = (1..layers).map(|l| idx_sand(ix, l, iz, cols.0, cols.1));
        let top = idx_sand(ix, layers - 1, iz, cols.0, cols.1);
        let layer_m = tank.bed.sand_mean_depth_m / sc.dims.n_sand_layers as f32;
        let deep = (RAKES_M / layer_m).min(1.0);
        let g = (sc.buried_detritus_g[top] * part * deep * PICKS_UP[0]).min(room.max(0.0));
        sc.buried_detritus_g[top] -= g;
        room -= g;
        self.take(s, Cnp::of_food(g, &mol), DIGEST_WASTE);

        let held: f32 = cells.clone().map(|i| sc.buried_detritus_g[i]).sum();
        let caught = (part * CATCHES * INFAUNA_G_M2 * e.infauna_density[col] * area)
            .min(room.max(0.0))
            .min(held);
        if caught > 0.0 {
            for i in cells {
                sc.buried_detritus_g[i] *= 1.0 - caught / held;
            }
            let left = e.infauna_density[col] - caught / (INFAUNA_G_M2 * area);
            e.infauna_density[col] = left.max(0.0);
            self.worms_g += caught as f64;
            self.take(s, Cnp::of_food(caught, &mol), DIGEST_FLESH);
        }
    }

    fn take(&mut self, s: &mut SandStar, food: Cnp, digest: f64) {
        self.eaten.add(food);
        s.swallow(food, digest);
    }

    /// Digest, breathe, excrete, grow.
    fn live(
        &mut self,
        s: &mut SandStar,
        patch: usize,
        tank: &mut SandFlat,
        days: f32,
        flux: &mut [f32],
    ) {
        let cell = tank.baked.patches.bulk_cell_idx[patch] as usize;
        let q10 = q10_from(RESP_Q10, tank.temp_c[cell], RESP_AT_C);
        let fed = ((s.condition() - STARVED) / (1.0 - STARVED)).clamp(0.0, 1.0);
        let watt = HEAT.0.exp() * (SOFT_SHARE * s.fresh_g()).powf(HEAT.1);
        let resp = (watt * SECONDS_PER_DAY / J_PER_MOL_O2
            * q10
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * days) as f64;
        let nh3 = tank.chem.nh3_mg_l(cell, tank.temp_c[cell]);
        let resp = resp + s.soft.c * nh3_wasting(nh3, NH3_LC50_INVERTEBRATE, STARVED, days);
        let passed = 1.0 - (-(days / GUT_DAYS) as f64).exp();
        let body = Body {
            soft: &mut s.soft,
            gut: &mut s.gut,
            waste: &mut s.waste,
            makeup: MAKEUP,
        };
        let (out, feces) = body.digest(passed, resp, (FULL * soft_c_mol(s.arm_m)) as f64);
        let mut water = Surroundings {
            flux,
            n_bulk: tank.chem.bulk_dims.len(),
            cell,
        };
        water.take_up(out, 0.0);

        // A well-fed one lengthens; a thin one first puts flesh back on
        let ready = ((s.condition() - GROWS_FROM) / GROWS_RANGE).clamp(0.0, 1.0)
            * (tank.chem.omega_arag[cell] - 1.0).clamp(0.0, 1.0);
        let before = s.fresh_g();
        let mm_month = GROWTH.0 + GROWTH.1 * (-GROWTH.2 * s.arm_m * 1000.0).exp();
        s.arm_m += mm_month * 1e-3 / DAYS_PER_MONTH * ready * days;
        let calcite = ((s.fresh_g() - before) * SKELETON / CALCITE_G_MOL) as f64;
        s.skeleton_mol += calcite;
        water.give(SP_CA, -calcite * (1.0 - SKELETON_MG as f64));
        water.give(SP_MG, -calcite * SKELETON_MG as f64);
        water.give(SP_DIC, -calcite);
        water.give(SP_TA, -2.0 * calcite);

        leave_waste(tank.ecology, tank.macroalga, tank.baked, patch, feces);
        self.returned.add(out);
        self.returned.add(feces);
    }

    /// Move the stars on from one picture of the viewer to the next.
    pub fn advance_visual(
        &mut self,
        baked: &BakedAquascape,
        sand: &SandSurface,
        ecology: &EcologyState,
        day: f32,
        dt_real_s: f32,
    ) {
        let dt = dt_real_s.clamp(0.0, LONGEST_FRAME_S);
        for k in 0..self.stars.len() {
            let others = positions(&self.stars, k);
            let mut s = self.stars[k].clone();
            self.ground.refresh(baked, sand, room_for(s.arm_m));
            let (deep, m_s) = s.mood(day);
            let most = dt / DIGS_S;
            s.buried += (deep - s.buried).clamp(-most, most);
            Scene {
                ground: &self.ground,
                sand,
                ecology,
                columns: (ecology.nx, ecology.nz, baked.col_dims.dx),
                others: &others,
            }
            .creep(&mut s, m_s * dt, baked);
            self.stars[k] = s;
        }
    }

    /// Take over where the viewer has moved each star.
    pub fn adopt_motion(&mut self, from: &[SandStar]) {
        for s in &mut self.stars {
            if let Some(f) = from.iter().find(|f| f.id == s.id) {
                s.pos = f.pos;
                s.heading = f.heading;
                s.target_heading = f.target_heading;
                s.since_choice_m = f.since_choice_m;
                s.since_fed_m = dist(s.fed_at, f.pos);
                s.buried = f.buried;
                s.rng = f.rng;
            }
        }
    }
}

fn columns(tank: &SandFlat) -> (usize, usize, f32) {
    let d = &tank.sand_chem.dims;
    (d.nx as usize, d.nz as usize, d.dx_horiz)
}

fn positions(stars: &[SandStar], but: usize) -> Vec<[f32; 2]> {
    let all = stars.iter().enumerate();
    all.filter(|(j, _)| *j != but).map(|(_, s)| s.pos).collect()
}
