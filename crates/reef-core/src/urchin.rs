//! Collector urchins (*Tripneustes gratilla*): slow, round grazers of rock, glass and sand that
//! browse the Sargassum and scrape everything else, crustose corallines included, down to the
//! bare surface along their path.
//!
//! An urchin has soft tissue of fixed composition, a gut and a calcite skeleton. What it eats
//! passes through the gut; it absorbs what it needs to live and grow, breathes out carbon,
//! excretes the nitrogen and phosphorus it does not build in, and drops the rest as feces.
//! Carbon, nitrogen and phosphorus are followed exactly ([`UrchinState::total`]). Its skeleton is
//! taken from the water: calcium, magnesium and alkalinity.
//!
//! Sources: growth to ~56 mm in 147 days in culture (Dworjanyn & Byrne 2018) and 60 mm in 5-10
//! months elsewhere, 1.3 m walked per day (Nojima & Mukai 1985), both as reviewed by Toha et al.
//! 2017; Sargassum among its preferred foods (Seymour et al. 2013); size-dependent feeding (Westbrook
//! et al. 2015). Constants marked "assumed" have no measurement of this species behind them.

use reef_kernels::chem::{SP_CA, SP_DIC, SP_MG, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::cca::{CcaState, N_CCA_MORPHS};
use crate::chemistry::BulkChemState;
use crate::ecology::EcologyState;
use crate::light::LightFieldCache;
use crate::macroalga::{Cnp, MacroalgaState};

/// Largest test diameter (m) and growth of a small, well-fed urchin (m/day).
const MAX_DIAMETER_M: f32 = 0.10;
const GROWTH_M_PER_DAY: f32 = 0.45e-3;
/// Fresh mass (`g`) = `MASS_A * D^MASS_B`, D in mm (assumed; 25-89 g adults are reported).
const MASS_A: f32 = 0.00075;
const MASS_B: f32 = 2.8;
/// Soft-tissue carbon (`mol/g` fresh), and its molar C:N and C:P (assumed, usual for echinoids).
const SOFT_C: f32 = 0.030 / 12.011;
const C_TO_N: f64 = 5.0;
const C_TO_P: f64 = 120.0;
/// Test and spines: share of fresh mass that is calcite, and its magnesium.
const SKELETON: f32 = 0.30;
const SKELETON_MG: f32 = 0.12;
/// Respiration of a feeding urchin at 25 C (`mol C/day` at 1 g fresh, times mass^0.75; assumed),
/// and the part left when it starves.
const RESP: f32 = 0.07 * 24.0 / 32_000.0;
const RESP_STARVED: f32 = 0.4;
/// Most food taken per day (`g` dry at 1 g fresh, times mass^0.6; assumed: ~5% of a small
/// urchin's fresh mass). The gut holds half a day of it.
const INTAKE: f32 = 0.08;
const INTAKE_EXP: f32 = 0.6;
const GUT_DAYS: f32 = 0.5;
/// Most that can be absorbed of the carbon, nitrogen and phosphorus eaten (assumed).
const ABSORB: [f64; 3] = [0.65, 0.75, 0.60];
/// Below this share of its normal soft tissue an urchin dies.
const STARVED: f32 = 0.35;

/// Distance walked per day (m) by a 6 cm urchin; goes with the square root of size. It is most
/// active at night.
const WALK_M_PER_DAY: f32 = 1.3;
const NIGHT: f32 = 1.5;
const DAY: f32 = 0.5;
/// Glide speed while walking in real time (m/s), same size.
const GLIDE_M_S: f32 = 0.0006;
/// Leaves within reach that attract an urchin fully (g dry), looked for this close to a holdfast (m).
const GOOD_BITE_G: f32 = 0.05;
const PLANT_SMELL_M: f32 = 0.10;
/// Width of the scraped trail relative to the test (assumed: the teeth sweep under the mouth).
const TRAIL_WIDTH: f32 = 0.5;
/// Share scraped off in one pass: diatoms, turf, cyanobacteria, young coralline crust.
const SCRAPE: [f32; 4] = [0.95, 0.85, 0.30, 0.92];
/// A crust thicker than this (mm) comes off only in part.
const CRUST_MM: f32 = 0.4;
/// How far beyond its test the tube feet can hold on to a frond, in diameters (assumed). What a tall
/// plant carries higher up is out of reach.
const REACH: f32 = 0.5;

/// Dry mass (`g/m^2` at full cover) of diatoms, turf and cyanobacteria, as in `ecology`.
const FILM_G_M2: [f32; 3] = [1.8, 7.5, 4.2];
/// Living tissue in a coralline film (`mol/m^2` at full cover). N and P are what `cca` takes up to
/// build it; carbon at C:N 10 (assumed).
const CCA_TISSUE: Cnp = Cnp {
    c: 0.152,
    n: 0.0152,
    p: 0.00095,
};
/// Calcite in that film (`mol/m^2`): swallowed, ground up and dropped as sediment.
const CCA_CACO3: f32 = 0.38;
/// Dry organic mass per mole of carbon, to fill the gut (`g`).
const G_PER_MOL_C: f32 = 32.0;

/// What is left of a smell one patch further on.
const SCENT_FADE: f32 = 0.93;

/// Trail points older than this are forgotten (days).
const TRAIL_DAYS: f32 = 60.0;

/// A bare spot left behind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrailPoint {
    pub pos: [f32; 3],
    pub radius_m: f32,
    /// When it was scraped (tank days).
    pub day: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Urchin {
    pub id: u32,
    pub patch_idx: usize,
    pub target_patch_idx: usize,
    pub last_patch_idx: usize,
    /// Progress `0..1` from `patch_idx` to `target_patch_idx`.
    pub edge_progress: f32,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    /// Test diameter without spines (m).
    pub diameter_m: f32,
    /// Soft tissue, and food in the gut (`mol`).
    pub soft: Cnp,
    pub gut: Cnp,
    /// Calcite in test and spines (`mol`).
    pub skeleton_mol: f64,
    walk_left_m: f32,
    scraped_to: [f32; 3],
    rng: u32,
}

impl Urchin {
    pub fn fresh_g(&self) -> f32 {
        fresh_mass_g(self.diameter_m)
    }

    /// Soft tissue relative to a healthy urchin of this size.
    pub fn condition(&self) -> f32 {
        self.soft.c as f32 / soft_c_mol(self.diameter_m)
    }

    fn intake_g_day(&self) -> f32 {
        INTAKE * self.fresh_g().powf(INTAKE_EXP)
    }

    /// How full the gut is, `0..1`.
    fn fullness(&self) -> f32 {
        (self.gut.c as f32 * G_PER_MOL_C / (self.intake_g_day() * GUT_DAYS)).clamp(0.0, 1.0)
    }

    fn centre(&self) -> [f32; 3] {
        std::array::from_fn(|k| self.pos[k] + 0.4 * self.diameter_m * self.normal[k])
    }

    fn random(&mut self) -> f32 {
        self.rng = hash_u32(self.rng.wrapping_add(0x9e37_79b9));
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn size_factor(&self) -> f32 {
        (self.diameter_m / 0.06).sqrt()
    }
}

fn fresh_mass_g(diameter_m: f32) -> f32 {
    MASS_A * (diameter_m * 1000.0).powf(MASS_B)
}

fn soft_c_mol(diameter_m: f32) -> f32 {
    fresh_mass_g(diameter_m) * SOFT_C
}

fn soft_tissue(c: f64) -> Cnp {
    Cnp {
        c,
        n: c / C_TO_N,
        p: c / C_TO_P,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UrchinTelemetry {
    pub alive: usize,
    pub diameter_mm: f32,
    /// Lowest condition of any of them (1 = well fed).
    pub condition: f32,
    /// Sargassum eaten so far (`g` dry).
    pub browsed_g: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UrchinState {
    pub urchins: Vec<Urchin>,
    pub trail: Vec<TrailPoint>,
    /// Carbon, nitrogen and phosphorus (`mol`) brought in and taken out with animals, eaten, and
    /// given back to the tank.
    pub imported: Cnp,
    pub exported: Cnp,
    pub eaten: Cnp,
    pub returned: Cnp,
    pub browsed_g: f64,
    pub starved: u32,
    /// Coralline skeleton ground to sediment (`mol CaCO3`).
    pub ground_caco3_mol: f64,
    next_id: u32,
    #[serde(skip)]
    walkable: Vec<bool>,
    /// Passed on the way, but too deep in a corner for its mouth to get to.
    #[serde(skip)]
    corner: Vec<bool>,
    #[serde(skip)]
    walkable_for_m: f32,
    #[serde(skip)]
    scent: Vec<f32>,
    /// Balls it has to walk around (centre, radius), and which version of them.
    #[serde(skip)]
    obstacles: Vec<([f32; 3], f32)>,
    #[serde(skip)]
    obstacles_rev: u32,
}

/// The parts of the tank an urchin grazes on and gives back to.
pub struct Pasture<'a> {
    pub baked: &'a BakedAquascape,
    pub light: &'a LightFieldCache,
    pub chem: &'a BulkChemState,
    pub temp_c: &'a [f32],
    pub macroalga: &'a mut MacroalgaState,
    pub cca: &'a mut CcaState,
    pub ecology: &'a mut EcologyState,
}

impl UrchinState {
    /// Add young urchins of `diameter_m`, or take the largest out, until there are `count`.
    pub fn set_count(
        &mut self,
        count: usize,
        diameter_m: f32,
        baked: &BakedAquascape,
        macroalga: &MacroalgaState,
        seed: u64,
    ) {
        while self.urchins.len() > count {
            let i = (0..self.urchins.len())
                .max_by(|&a, &b| {
                    self.urchins[a]
                        .diameter_m
                        .total_cmp(&self.urchins[b].diameter_m)
                })
                .expect("not empty");
            let u = self.urchins.remove(i);
            self.exported.add(u.soft);
            self.exported.add(u.gut);
        }
        if self.urchins.len() >= count {
            return;
        }
        let diameter_m = diameter_m.clamp(0.01, 0.9 * MAX_DIAMETER_M);
        self.refresh_walkable(baked, diameter_m);
        let p = &baked.patches;
        let at = |i: usize| [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
        // On top of the rock, not right next to a plant
        let sites: Vec<usize> = (0..p.len())
            .filter(|&i| {
                self.walkable[i]
                    && PatchMaterial::from_u8(p.material[i]) == PatchMaterial::LiveRock
                    && p.norm_y[i] > 0.3
                    && macroalga
                        .plants
                        .iter()
                        .all(|m| dist(m.anchor, at(i)) > 0.10)
            })
            .collect();
        while self.urchins.len() < count && !sites.is_empty() {
            self.next_id += 1;
            let rng = hash_u32(seed as u32 ^ self.next_id.wrapping_mul(0x2c1b_3c6d));
            let i = sites[rng as usize % sites.len()];
            let normal = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let soft = soft_tissue(soft_c_mol(diameter_m) as f64);
            self.imported.add(soft);
            self.urchins.push(Urchin {
                id: self.next_id,
                patch_idx: i,
                target_patch_idx: i,
                last_patch_idx: i,
                edge_progress: 0.0,
                pos: at(i),
                normal,
                heading: tangent(normal, [1.0, 0.0, 0.3]),
                diameter_m,
                soft,
                gut: Cnp::default(),
                skeleton_mol: (fresh_mass_g(diameter_m) * SKELETON / 100.0) as f64,
                walk_left_m: 0.0,
                scraped_to: at(i),
                rng,
            });
        }
    }

    /// Carbon, nitrogen and phosphorus in all urchins (`mol`).
    pub fn total(&self) -> Cnp {
        let mut t = Cnp::default();
        for u in &self.urchins {
            t.add(u.soft);
            t.add(u.gut);
        }
        t
    }

    pub fn telemetry(&self) -> UrchinTelemetry {
        UrchinTelemetry {
            alive: self.urchins.len(),
            diameter_mm: self.urchins.iter().fold(0.0, |m, u| u.diameter_m.max(m)) * 1000.0,
            condition: self.urchins.iter().fold(9.0, |m, u| u.condition().min(m)),
            browsed_g: self.browsed_g as f32,
        }
    }

    /// Walk, graze, digest, grow. Adds to `flux` (`sp * n_bulk + cell`, mol).
    pub fn step(
        &mut self,
        tank: &mut Pasture,
        day: f32,
        light_mult: f32,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        if self.urchins.is_empty() {
            self.trail.clear();
            return;
        }
        let largest = self
            .urchins
            .iter()
            .fold(0.0_f32, |m, u| m.max(u.diameter_m));
        self.refresh_walkable(tank.baked, largest);
        self.refresh_scent(tank);
        self.trail.retain(|t| day - t.day < TRAIL_DAYS);

        let mut urchins = std::mem::take(&mut self.urchins);
        for k in 0..urchins.len() {
            let others: Vec<[f32; 3]> = (0..urchins.len())
                .filter(|&j| j != k)
                .map(|j| urchins[j].pos)
                .collect();
            let u = &mut urchins[k];
            self.forage(u, &others, tank, day, light_mult, dt_s);
            self.metabolize(u, tank, dt_s, flux);
        }
        // The dead rot where they lie
        urchins.retain(|u| {
            let alive = u.condition() > STARVED;
            if !alive {
                let cell = tank.baked.patches.bulk_cell_idx[u.patch_idx];
                for m in [u.soft, u.gut] {
                    tank.macroalga.add_litter(m, cell);
                    self.returned.add(m);
                }
                self.starved += 1;
            }
            alive
        });
        self.urchins = urchins;
    }

    /// Walk this step's distance, eating along the way.
    fn forage(
        &mut self,
        u: &mut Urchin,
        others: &[[f32; 3]],
        tank: &mut Pasture,
        day: f32,
        light_mult: f32,
        dt_s: f32,
    ) {
        let days = dt_s / 86_400.0;
        let activity = NIGHT + (DAY - NIGHT) * light_mult.clamp(0.0, 1.0);
        // A full urchin sits still for most of the time
        let restless = 1.0 - 0.8 * u.fullness();
        // A hungry urchin fills its gut in a few hours
        let mut bite_g = 4.0 * u.intake_g_day() * activity * days;

        // Short steps: the viewer walks it at frame rate, here it eats along that way
        let walk = dt_s >= 120.0;
        if walk {
            u.walk_left_m += WALK_M_PER_DAY * u.size_factor() * activity * restless * days;
        }
        loop {
            // Fronds first: it holds on and stays while there is something left to eat
            let reach = (0.5 + REACH) * u.diameter_m;
            let room = (1.0 - u.fullness()) * u.intake_g_day() * GUT_DAYS;
            let got =
                tank.macroalga
                    .browse(u.centre(), reach, bite_g.min(room), tank.baked, tank.light);
            if got.c > 0.0 {
                let g = got.c as f32 * G_PER_MOL_C;
                bite_g -= g;
                self.browsed_g += g as f64;
                self.eaten.add(got);
                u.gut.add(got);
                if bite_g > 1e-6 && room - g > 1e-6 {
                    // Hardly anything left here
                } else {
                    u.walk_left_m = u.walk_left_m.min(0.02);
                }
            }
            let moved = dist(u.pos, u.scraped_to);
            if moved > 1e-4 && u.fullness() < 0.98 {
                self.scrape(u, moved, tank, day);
            }
            u.scraped_to = u.pos;

            if !walk || u.walk_left_m <= 0.0 {
                break;
            }
            let (from, start) = (u.patch_idx, u.pos);
            let next = self.pick_next(u, others, tank.baked);
            if next == from {
                u.walk_left_m = 0.0;
                break;
            }
            step_to(u, next, tank.baked);
            u.walk_left_m -= dist(start, u.pos).max(0.001);
        }
    }

    /// Scrape the last `moved` metres of path: a band under the mouth, sampled by points that each
    /// clean their share of the patch they fall on.
    fn scrape(&mut self, u: &mut Urchin, moved: f32, tank: &mut Pasture, day: f32) {
        let p = &tank.baked.patches;
        let n = p.len();
        let half = 0.5 * TRAIL_WIDTH * u.diameter_m;
        let near = patches_within(p, u.patch_idx, half + 0.014);
        let side = cross(u.normal, u.heading);
        const SAMPLES: usize = 40;
        let mut hits: Vec<(usize, f32)> = Vec::new();
        let each = 2.0 * half * moved / SAMPLES as f32;
        for s in 0..SAMPLES {
            let across = ((s % 8) as f32 + 0.5) / 4.0 - 1.0;
            let along = ((s / 8) as f32 + 0.5) / 5.0;
            let q: [f32; 3] = std::array::from_fn(|k| {
                u.pos[k] + (u.scraped_to[k] - u.pos[k]) * along + side[k] * across * half
            });
            let Some(&i) = near.iter().min_by(|&&a, &&b| {
                let d = |i: usize| dist([p.pos_x[i], p.pos_y[i], p.pos_z[i]], q);
                d(a).total_cmp(&d(b))
            }) else {
                continue;
            };
            match hits.iter_mut().find(|h| h.0 == i) {
                Some(h) => h.1 += each,
                None => hits.push((i, each)),
            }
        }

        let mol = tank.ecology.detritus_params;
        let mut food = Cnp::default();
        for (i, swept) in hits {
            if PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop {
                continue;
            }
            let area = p.area_m2[i].max(1e-7);
            let part = (swept / area).min(1.0);
            for (a, (&eff, g_m2)) in [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO]
                .into_iter()
                .zip(SCRAPE.iter().zip(FILM_G_M2))
            {
                let c = &mut tank.ecology.algae_cover[a * n + i];
                let off = *c * part * eff;
                *c -= off;
                let g = (off * g_m2 * area) as f64;
                // Films are built with 70% of the detritus N and P content (see `ecology`)
                food.add(Cnp {
                    c: g * mol.mol_c_per_g as f64,
                    n: g * 0.7 * mol.mol_n_per_g as f64,
                    p: g * 0.7 * mol.mol_p_per_g as f64,
                });
            }
            tank.ecology.refresh_cover_sums(i);
            let crust = (CRUST_MM / tank.cca.thickness_mm[i].max(1e-3)).min(1.0);
            let mut off = 0.0;
            for m in 0..N_CCA_MORPHS {
                let c = &mut tank.cca.cover[m * n + i];
                let o = *c * part * SCRAPE[3] * crust;
                *c -= o;
                off += o;
            }
            tank.cca.total_cover[i] = (tank.cca.total_cover[i] - off).max(0.0);
            food.add(CCA_TISSUE.scaled((off * area) as f64));
            self.ground_caco3_mol += (off * area * CCA_CACO3) as f64;
        }
        self.eaten.add(food);
        u.gut.add(food);

        let mark = TrailPoint {
            pos: u.pos,
            radius_m: half,
            day,
        };
        if food.c > 0.0
            && self
                .trail
                .last()
                .is_none_or(|t| dist(t.pos, u.pos) > 0.35 * half)
        {
            self.trail.push(mark);
        }
    }

    /// Digest, breathe, grow, excrete and defecate.
    fn metabolize(&mut self, u: &mut Urchin, tank: &mut Pasture, dt_s: f32, flux: &mut [f32]) {
        let days = dt_s / 86_400.0;
        let nb = tank.chem.bulk_dims.len();
        let cell = tank.baked.patches.bulk_cell_idx[u.patch_idx] as usize;
        let q10 = 2.0_f32.powf((tank.temp_c[cell] - 25.0) / 10.0);
        let omega = tank.chem.omega_arag[cell];

        let digested = u.gut.scaled(1.0 - (-(days / GUT_DAYS) as f64).exp());
        u.gut.add(digested.scaled(-1.0));

        let fed = u
            .fullness()
            .max(((u.condition() - STARVED) / 0.5).clamp(0.0, 1.0));
        let resp = (RESP
            * u.fresh_g().powf(0.75)
            * q10
            * (RESP_STARVED + (1.0 - RESP_STARVED) * fed)
            * days) as f64;
        // A well-fed urchin lengthens; a thin one first puts flesh back on
        let ready =
            ((u.condition() - 0.85) / 0.15).clamp(0.0, 1.0) * ((omega - 1.0) / 1.0).clamp(0.0, 1.0);
        let longer = GROWTH_M_PER_DAY * (1.0 - u.diameter_m / MAX_DIAMETER_M).max(0.0) * days;
        let wanted = (1.05 * soft_c_mol(u.diameter_m + longer) as f64 - u.soft.c).max(0.0) + resp;

        let c = (ABSORB[0] * digested.c).min(wanted);
        let n = ABSORB[1] * digested.n;
        let ph = ABSORB[2] * digested.p;
        let feces = Cnp {
            c: digested.c - c,
            n: digested.n - n,
            p: digested.p - ph,
        };
        // Built-in tissue keeps its composition; what does not fit is burnt or excreted
        let build = if c > resp {
            (c - resp).min(n * C_TO_N).min(ph * C_TO_P)
        } else {
            (c - resp).max(-0.5 * u.soft.c)
        };
        let grown = soft_tissue(build);
        u.soft.add(grown);
        let out = Cnp {
            c: c - build,
            n: n - grown.n,
            p: ph - grown.p,
        };
        let mut add = |sp: usize, v: f64| flux[sp * nb + cell] += v as f32;
        add(SP_DIC, out.c);
        add(SP_O2, -out.c);
        add(SP_TAN, out.n);
        add(SP_PO4, out.p);
        add(SP_TA, out.n - out.p);

        // Test and spines
        let before = fresh_mass_g(u.diameter_m);
        u.diameter_m += longer * ready;
        let calcite = ((fresh_mass_g(u.diameter_m) - before) * SKELETON / 100.0) as f64;
        u.skeleton_mol += calcite;
        add(SP_CA, -calcite * (1.0 - SKELETON_MG as f64));
        add(SP_MG, -calcite * SKELETON_MG as f64);
        add(SP_DIC, -calcite);
        add(SP_TA, -2.0 * calcite);

        // Pellets of ordinary detritus as far as the composition allows; the tough rest rots
        // with the shed leaves
        let mol = tank.ecology.detritus_params;
        let per_g = Cnp {
            c: mol.mol_c_per_g as f64,
            n: mol.mol_n_per_g as f64,
            p: mol.mol_p_per_g as f64,
        };
        let pellets_g = (feces.c / per_g.c)
            .min(feces.n / per_g.n)
            .min(feces.p / per_g.p)
            .max(0.0);
        let area = tank.baked.patches.area_m2[u.patch_idx].max(1e-6);
        tank.ecology.detritus_g_m2[u.patch_idx] += pellets_g as f32 / area;
        let mut rest = feces;
        rest.add(per_g.scaled(-pellets_g));
        tank.macroalga.add_litter(rest, cell as u32);
        self.returned.add(out);
        self.returned.add(feces);
    }

    fn pick_next(&self, u: &mut Urchin, others: &[[f32; 3]], baked: &BakedAquascape) -> usize {
        let p = &baked.patches;
        let hunger = 1.0 - u.fullness();
        let stuck = !self.walkable[u.patch_idx];
        let here = self.scent[u.patch_idx].max(1e-6);
        let mut best = (f32::NEG_INFINITY, u.patch_idx);
        for &nb in p.neighbors(u.patch_idx) {
            let i = nb as usize;
            if !self.walkable[i] && !stuck {
                continue;
            }
            let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
            let d = dist(q, u.pos).max(1e-5);
            let ahead: f32 = (0..3).map(|k| (q[k] - u.pos[k]) / d * u.heading[k]).sum();
            let crowd: f32 = others
                .iter()
                .map(|o| (1.0 - dist(*o, q) / (1.5 * u.diameter_m)).max(0.0))
                .sum();
            // Even a faint smell shows the way: what counts is which side it is stronger on
            let nearer =
                ((self.scent[i].max(1e-6) / here).ln() / -SCENT_FADE.ln()).clamp(-1.0, 1.0);
            let mut score = hunger * (0.9 * self.scent[i] + 0.2 * nearer) + 0.16 * ahead - crowd
                + 0.20 * u.random();
            if i == u.last_patch_idx {
                score -= 0.3;
            }
            if self.walkable[i] {
                score += 0.5;
            }
            if score > best.0 {
                best = (score, i);
            }
        }
        best.1
    }

    /// Where the food is, fading over a hand's breadth: urchins smell only what is close.
    fn refresh_scent(&mut self, tank: &Pasture) {
        let p = &tank.baked.patches;
        let n = p.len();
        let e = &tank.ecology;
        self.scent = (0..n)
            .map(|i| {
                if !self.walkable[i] || self.corner[i] {
                    return 0.0;
                }
                let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                // Only leaves it can get hold of count
                let near_plant = tank
                    .macroalga
                    .plants
                    .iter()
                    .any(|m| dist(m.anchor, q) < PLANT_SMELL_M);
                let plant = if near_plant {
                    let up = 0.4 * self.walkable_for_m;
                    let centre = [
                        q[0] + up * p.norm_x[i],
                        q[1] + up * p.norm_y[i],
                        q[2] + up * p.norm_z[i],
                    ];
                    let g = tank
                        .macroalga
                        .leaves_within(centre, (0.5 + REACH) * self.walkable_for_m);
                    (g / GOOD_BITE_G).min(1.0)
                } else {
                    0.0
                };
                let films = 0.8 * e.algae_cover[ALGAE_TURF * n + i]
                    + 0.5 * e.algae_cover[ALGAE_DIATOM * n + i]
                    + 0.05 * e.algae_cover[ALGAE_CYANO * n + i];
                1.5 * plant + films + 0.35 * tank.cca.total_cover[i]
            })
            .collect();
        for _ in 0..40 {
            let old = self.scent.clone();
            for i in 0..n {
                if self.walkable[i] {
                    self.scent[i] = p
                        .neighbors(i)
                        .iter()
                        .map(|&nb| old[nb as usize] * SCENT_FADE)
                        .fold(old[i], f32::max);
                }
            }
        }
    }

    /// Tell the urchins what stands on the rock, corals for one; `rev` changes with it.
    pub(crate) fn set_obstacles(&mut self, rev: u32, balls: impl FnOnce() -> Vec<([f32; 3], f32)>) {
        if rev != self.obstacles_rev {
            self.obstacles_rev = rev;
            self.obstacles = balls();
            self.walkable.clear();
        }
    }

    /// Where an urchin of this size fits (derived from the geometry, redone as it grows).
    fn refresh_walkable(&mut self, baked: &BakedAquascape, diameter_m: f32) {
        let n = baked.patches.len();
        // In 2 mm classes, so that a reloaded tank finds the same
        let diameter_m = (diameter_m * 500.0).ceil() / 500.0;
        if self.walkable.len() == n && diameter_m == self.walkable_for_m {
            return;
        }
        self.walkable_for_m = diameter_m;
        let p = &baked.patches;
        let tank = &baked.field.tank;
        let clear = 0.35 * diameter_m;
        (self.walkable, self.corner) = (0..n)
            .map(|i| {
                let on = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                let norm = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
                let q = fit(on, norm, diameter_m, baked);
                let centre: [f32; 3] = std::array::from_fn(|k| q[k] + 0.5 * diameter_m * norm[k]);
                let walkable = on[1] < tank.water_surface_y - 0.5 * diameter_m
                    && on[1] > baked.field.sand_height(on[0], on[2]) - 0.004
                    && baked.field.eval_rock_sdf(centre) > clear
                    && self
                        .obstacles
                        .iter()
                        .all(|(o, r)| dist(*o, centre) > r + 0.5 * diameter_m);
                (walkable, dist(q, on) > 0.4 * TRAIL_WIDTH * diameter_m)
            })
            .unzip();
    }

    /// Frame-rate walk for the viewer, on its own copy of the tank.
    pub fn advance_visual(&mut self, baked: &BakedAquascape, dt_real_s: f32) {
        let dt = dt_real_s.clamp(0.0, 0.08);
        if self.walkable.len() != baked.patches.len() || self.scent.len() != self.walkable.len() {
            return;
        }
        let mut urchins = std::mem::take(&mut self.urchins);
        for k in 0..urchins.len() {
            let others: Vec<[f32; 3]> = (0..urchins.len())
                .filter(|&j| j != k)
                .map(|j| urchins[j].pos)
                .collect();
            let u = &mut urchins[k];
            if u.target_patch_idx == u.patch_idx {
                u.target_patch_idx = self.pick_next(u, &others, baked);
                u.edge_progress = 0.0;
            }
            let (a, b) = (u.patch_idx, u.target_patch_idx);
            if a == b {
                continue;
            }
            let p = &baked.patches;
            let facing = |i: usize| [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
            let (pa, pb) = (crossing(u, a, baked), crossing(u, b, baked));
            let len = dist(pa, pb).max(0.002);
            let speed = GLIDE_M_S * u.size_factor() * (1.0 - 0.8 * u.fullness());
            u.edge_progress = (u.edge_progress + speed * dt / len).min(1.0);
            let t = u.edge_progress;
            let (na, nb) = (facing(a), facing(b));
            u.pos = std::array::from_fn(|k| pa[k] + (pb[k] - pa[k]) * t);
            // It rides over bumps rather than following each of them
            let ease = (speed * dt / (0.35 * u.diameter_m)).min(1.0);
            let want: [f32; 3] = std::array::from_fn(|k| na[k] + (nb[k] - na[k]) * t);
            u.normal = normalize(std::array::from_fn(|k| {
                u.normal[k] + (want[k] - u.normal[k]) * ease
            }));
            let dir: [f32; 3] = std::array::from_fn(|k| pb[k] - pa[k]);
            u.heading = tangent(
                u.normal,
                std::array::from_fn(|k| u.heading[k] + dir[k] / len * ease),
            );
            if t >= 1.0 {
                u.last_patch_idx = a;
                u.patch_idx = b;
                u.edge_progress = 0.0;
            }
        }
        self.urchins = urchins;
    }

    /// Take over where the viewer has walked each urchin.
    pub fn adopt_motion(&mut self, from: &[Urchin]) {
        for u in &mut self.urchins {
            if let Some(f) = from.iter().find(|f| f.id == u.id) {
                u.patch_idx = f.patch_idx;
                u.target_patch_idx = f.target_patch_idx;
                u.last_patch_idx = f.last_patch_idx;
                u.edge_progress = f.edge_progress;
                u.pos = f.pos;
                u.normal = f.normal;
                u.heading = f.heading;
                u.rng = f.rng;
            }
        }
    }
}

/// Slide an urchin that sits at `q` away from what is in its way: in the corner between sand and
/// glass, or between two panes, it rests against both.
fn fit(q: [f32; 3], n: [f32; 3], diameter_m: f32, baked: &BakedAquascape) -> [f32; 3] {
    let tank = &baked.field.tank;
    let r = 0.5 * diameter_m;
    let c: [f32; 3] = std::array::from_fn(|k| q[k] + r * n[k]);
    let room = 0.9 * r;
    let x = c[0].clamp(room, tank.length_x - room);
    let z = c[2].clamp(room, tank.depth_z - room);
    let y = c[1]
        .max(baked.field.sand_height(x, z) + room)
        .min(tank.water_surface_y - r);
    let slid = [x, y, z];
    std::array::from_fn(|k| q[k] + slid[k] - c[k])
}

/// Where urchin `u` crosses patch `i`: on the coarse, regular patches of the glass anywhere around
/// the middle, so that its path wanders instead of following the grid.
fn crossing(u: &Urchin, i: usize, baked: &BakedAquascape) -> [f32; 3] {
    let p = &baked.patches;
    let mut q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
    let n = [p.norm_x[i], p.norm_y[i], p.norm_z[i]];
    if matches!(
        PatchMaterial::from_u8(p.material[i]),
        PatchMaterial::LiveRock | PatchMaterial::SandTop
    ) {
        return fit(q, n, u.diameter_m, baked);
    }
    let side = tangent(n, [1.0, 0.0, 1.0]);
    let up = cross(n, side);
    let h = hash_u32(i as u32 ^ u.id.wrapping_mul(0x9e37_79b9));
    let reach = 0.8 * p.area_m2[i].sqrt();
    let a = reach * ((h & 0xffff) as f32 / 65_535.0 - 0.5);
    let b = reach * ((h >> 16) as f32 / 65_535.0 - 0.5);
    for k in 0..3 {
        q[k] += a * side[k] + b * up[k];
    }
    fit(q, n, u.diameter_m, baked)
}

fn step_to(u: &mut Urchin, next: usize, baked: &BakedAquascape) {
    let p = &baked.patches;
    let to = crossing(u, next, baked);
    let dir: [f32; 3] = std::array::from_fn(|k| to[k] - u.pos[k]);
    u.last_patch_idx = u.patch_idx;
    u.patch_idx = next;
    u.target_patch_idx = next;
    u.edge_progress = 0.0;
    u.pos = to;
    let n = [p.norm_x[next], p.norm_y[next], p.norm_z[next]];
    u.normal = normalize(std::array::from_fn(|k| 0.5 * u.normal[k] + 0.5 * n[k]));
    let l = dist(dir, [0.0; 3]).max(1e-6);
    u.heading = tangent(
        u.normal,
        std::array::from_fn(|k| 0.6 * u.heading[k] + 0.4 * dir[k] / l),
    );
}

/// Patches reached over the surface from `start` whose centres are within `r`.
fn patches_within(
    p: &reef_procgen::surface_nets::SurfacePatchGraph,
    start: usize,
    r: f32,
) -> Vec<usize> {
    let at = |i: usize| [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
    let mut found = vec![start];
    let mut k = 0;
    while k < found.len() {
        for &nb in p.neighbors(found[k]) {
            let i = nb as usize;
            if dist(at(i), at(start)) < r && !found.contains(&i) {
                found.push(i);
            }
        }
        k += 1;
    }
    found
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = dist(a, [0.0; 3]).max(1e-6);
    a.map(|x| x / l)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` laid flat on the surface with normal `n`.
fn tangent(n: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let d = n[0] * v[0] + n[1] * v[1] + n[2] * v[2];
    let t: [f32; 3] = std::array::from_fn(|k| v[k] - d * n[k]);
    if dist(t, [0.0; 3]) > 1e-3 {
        normalize(t)
    } else if n[0].abs() < 0.8 {
        tangent(n, [1.0, 0.0, 0.0])
    } else {
        tangent(n, [0.0, 0.0, 1.0])
    }
}
