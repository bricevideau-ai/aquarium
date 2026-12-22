//! One *Sargassum ilicifolium*: a leafy brown reef macroalga that stands up on gas floats, grows
//! from a holdfast on the rock towards the surface and sways in the current. Nothing in the tank
//! eats it.
//!
//! The plant is a set of primary branches ([`Branch`]) with a common store of carbon, nitrogen and
//! phosphorus. Every step it
//! - photosynthesizes along its branches in the light left over by the leaves above them,
//! - takes ammonium, nitrate and phosphate out of the water cells it reaches, limited by its
//!   uptake kinetics and by the boundary layer on its leaves,
//! - turns stored carbon into new tissue as fast as its nitrogen and phosphorus contents allow,
//! - sheds old leaves, which rot in the tank and give everything back.
//!
//! Carbon, nitrogen and phosphorus are conserved exactly: the plant is only credited with what the
//! water really gave up ([`MacroalgaState::settle`]).
//!
//! Main source: Schaffelke & Klumpp 1998 (MEPS 164:199-211), *S. baccularia* of the inshore Great
//! Barrier Reef: ammonium and phosphate kinetics, critical and subsistence tissue contents, growth
//! rates. Shape: Dixon & Huisman's *S. ilicifolium* (Florabase). Constants marked "assumed" have no
//! measurement behind them.

use reef_kernels::chem::{SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::sargassum::leaf_density;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::chemistry::BulkChemState;
use crate::config::{LightFixtureConfig, PumpConfig};
use crate::flow::FlowFieldCache;
use crate::light::{LightFieldCache, N_BANDS};

/// Structural carbon (`mol/g` dry): 28% of dry mass.
const C_PER_G: f32 = 0.28 / 12.011;
/// Tissue nitrogen (`mol/g` dry structure): no growth below, growth no longer limited above, and
/// full. 0.6, 0.86 and 2.5% of dry mass.
const QN: [f32; 3] = [0.0060 / 14.007, 0.0086 / 14.007, 0.025 / 14.007];
/// Tissue phosphorus, the same three points: 0.06, 0.09 and 0.22% of dry mass.
const QP: [f32; 3] = [0.0006 / 30.974, 0.0009 / 30.974, 0.0022 / 30.974];

/// Fastest nitrogen uptake (`mol/g/s`) and half-saturation (`mol/m^3`), measured on ammonium.
/// Nitrate is given the same values, as in the source's own nutrient budget.
const VMAX_N: f32 = 13.02e-6 / 3600.0;
const KS_N: f32 = 4.81e-3;
const VMAX_P: f32 = 0.43e-6 / 3600.0;
const KS_P: f32 = 0.26e-3;

/// Light-saturated gross photosynthesis at the best temperature (`mol C/g/s`), ~8.6 mg O2/g dry/h.
const PMAX: f32 = 270.0e-6 / 3600.0;
/// Light where photosynthesis starts to saturate (`umol/m^2/s`); it is full at about 300.
const IK: f32 = 110.0;
/// Respiration at 25 C (`mol C/g/s`), ~1 mg O2/g dry/h.
const RESP: f32 = 30.0e-6 / 3600.0;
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

/// Dry mass of a branch of length `L` cm: `0.035 L (1 + L/20)`, i.e. the source's 0.23 g fresh/cm
/// (15% dry) for short shoots, bushier as side branches fill in.
const BRANCH_G_PER_CM: f32 = 0.035;
const BUSHY_LEN_CM: f32 = 20.0;
pub const MAX_BRANCHES: usize = 12;
/// A branch no longer lengthens beyond this (m); it only gets bushier.
const MAX_BRANCH_M: f32 = 0.60;
/// Spacing of the points of a branch path (m).
pub const PATH_STEP_M: f32 = 0.01;
/// How far under the surface a branch turns and trails along it (m).
const SURFACE_GAP_M: f32 = 0.008;

const PLANT_SPECIES: [usize; 7] = [SP_O2, SP_DIC, SP_TA, SP_TAN, SP_NO3, SP_PO4, SP_DOC];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MacroalgaConfig {
    /// Keep one *Sargassum ilicifolium* in the tank.
    pub sargassum: bool,
    /// Dry mass of the young plant that is put in (`g`).
    pub start_dry_g: f32,
}

impl Default for MacroalgaConfig {
    fn default() -> Self {
        Self {
            sargassum: true,
            start_dry_g: 0.25,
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

    /// Share of the branch's leaves at each point of its path (sums to 1): lower down, where they
    /// are old and shaded, many have fallen.
    fn leaf_weights(&self) -> Vec<f32> {
        let n = self.path.len();
        let raw: Vec<f32> = (0..n)
            .map(|i| leaf_density(self.length_m * (1.0 - i as f32 / (n - 1).max(1) as f32)))
            .collect();
        let sum: f32 = raw.iter().sum();
        raw.iter().map(|w| w / sum).collect()
    }
}

/// Carbon, nitrogen and phosphorus (`mol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cnp {
    pub c: f64,
    pub n: f64,
    pub p: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sargassum {
    pub seed: u32,
    /// Holdfast position and the rock's outward normal there.
    pub anchor: [f32; 3],
    pub normal: [f32; 3],
    pub branches: Vec<Branch>,
    /// Stored carbohydrate (`mol C`).
    pub reserve_c_mol: f64,
    /// Nitrogen and phosphorus in the whole plant (`mol`).
    pub n_mol: f64,
    pub p_mol: f64,
    /// Net growth over the last day or so (`1/day`).
    pub growth_per_day: f32,
}

impl Sargassum {
    /// Structural dry mass (`g`), without the carbohydrate store.
    pub fn structural_g(&self) -> f32 {
        self.branches.iter().map(|b| b.mass_g).sum()
    }

    /// Dry mass (`g`) with the carbohydrate store.
    pub fn dry_g(&self) -> f32 {
        self.structural_g() + self.reserve_c_mol as f32 * 30.0
    }

    /// Longest branch (m).
    pub fn length_m(&self) -> f32 {
        self.branches.iter().fold(0.0, |m, b| m.max(b.length_m))
    }

    /// Nutrient status `0..1` (1 = growth not limited): drives colour as well as growth.
    pub fn nutrient_status(&self) -> f32 {
        let s = self.structural_g().max(1e-9);
        quota_limit(self.n_mol as f32 / s, QN).min(quota_limit(self.p_mol as f32 / s, QP))
    }

    fn content(&self) -> Cnp {
        Cnp {
            c: (self.structural_g() * C_PER_G) as f64 + self.reserve_c_mol,
            n: self.n_mol,
            p: self.p_mol,
        }
    }
}

/// What the plant asked of the water in the current step, per water cell it occupies.
#[derive(Clone, Copy, Debug)]
struct CellShare {
    bulk: usize,
    /// Share of the plant's mass in this cell.
    frac: f32,
    /// Requested uptake: carbon (net of respiration), ammonium, nitrate, phosphate (`mol`).
    c: f32,
    nh4: f32,
    no3: f32,
    po4: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MacroalgaState {
    pub plant: Option<Sargassum>,
    /// Shed leaves rotting in the tank (`mol`), and where they lie (bulk cell).
    pub litter: Cnp,
    litter_cell: u32,
    /// Carbon, nitrogen and phosphorus taken out of the tank with removed plants, and brought in
    /// with planted ones (`mol`).
    pub exported: Cnp,
    pub imported: Cnp,
    /// Moles per species still to be given to the water (settled after the last transport step).
    due_mol: Vec<f64>,
    /// Light passing the canopy, per bulk cell (1 = unshaded). Empty = no shade.
    pub canopy_light: Vec<f32>,
    #[serde(skip)]
    pending: Vec<CellShare>,
    #[serde(skip)]
    pending_gross_c: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MacroalgaTelemetry {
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
fn quota_limit(q: f32, [sub, crit, _]: [f32; 3]) -> f32 {
    ((q - sub) / (crit - sub)).clamp(0.0, 1.0)
}

/// Uptake slows as the tissue fills up.
fn room(q: f32, [sub, _, max]: [f32; 3]) -> f32 {
    ((max - q) / (max - sub)).clamp(0.0, 1.0)
}

/// Uptake (`mol/g/s`) from bulk concentration `c` through a leaf boundary layer of transfer
/// velocity `k` (m/s): the flux through the layer equals Michaelis-Menten uptake at the surface.
fn uptake(vmax: f32, ks: f32, c: f32, k: f32) -> f32 {
    let g = (2.0 * LEAF_AREA_M2_PER_G * k) as f64; // both faces, m^3/g/s
    let (v, ks, c) = (vmax as f64, ks as f64, c.max(0.0) as f64);
    if v <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    // J^2 - (g(c + ks) + v) J + g c v = 0, smaller root
    let b = g * (c + ks) + v;
    let disc = (b * b - 4.0 * g * c * v).max(0.0).sqrt();
    (2.0 * g * c * v / (b + disc)) as f32
}

/// Boundary-layer transfer velocity (m/s) over a leaf (laminar flat plate).
fn leaf_transfer(speed_ms: f32, diffusivity: f32) -> f32 {
    const NU: f32 = 0.95e-6;
    let re = speed_ms.max(0.002) * LEAF_LEN_M / NU;
    0.664 * re.sqrt() * (NU / diffusivity).cbrt() * diffusivity / LEAF_LEN_M
}

fn unit(seed: u32, k: u32) -> f32 {
    (hash_u32(seed ^ k.wrapping_mul(0x9e37_79b9)) & 0xffff) as f32 / 65535.0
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
        if self.plant.is_some() {
            return;
        }
        let Some(site) = choose_site(baked, light, flow, pumps) else {
            return;
        };
        let p = &baked.patches;
        let seed = hash_u32(seed as u32 ^ 0x5a26_a550);
        let mass = cfg.start_dry_g.clamp(0.02, 20.0);
        let mut plant = Sargassum {
            seed,
            anchor: [p.pos_x[site], p.pos_y[site], p.pos_z[site]],
            normal: [p.norm_x[site], p.norm_y[site], p.norm_z[site]],
            branches: Vec::new(),
            reserve_c_mol: (mass * C_PER_G * 0.10) as f64,
            n_mol: (mass * 0.5 * (QN[1] + QN[2])) as f64,
            p_mol: (mass * 0.5 * (QP[1] + QP[2])) as f64,
            growth_per_day: 0.0,
        };
        let n = target_branches(mass).max(2);
        for i in 0..n {
            let share = 1.0 - 0.25 * i as f32 / n as f32;
            plant.branches.push(new_branch(&plant, i, mass * share));
        }
        let total = plant.structural_g();
        for b in &mut plant.branches {
            b.mass_g *= mass / total;
        }
        plant.refresh_shape(baked);
        let c = plant.content();
        self.imported.c += c.c;
        self.imported.n += c.n;
        self.imported.p += c.p;
        self.litter_cell = p.bulk_cell_idx[site];
        self.plant = Some(plant);
        self.refresh_canopy(light);
    }

    /// Take the plant out of the tank, with everything it holds.
    pub fn remove_sargassum(&mut self) {
        if let Some(plant) = self.plant.take() {
            let c = plant.content();
            self.exported.c += c.c;
            self.exported.n += c.n;
            self.exported.p += c.p;
        }
        self.canopy_light.clear();
        self.pending.clear();
    }

    /// Carbon, nitrogen and phosphorus the plant and its litter hold, or still owe the water.
    pub fn total(&self) -> Cnp {
        let mut t = self.plant.as_ref().map(|p| p.content()).unwrap_or_default();
        let due = |sp: usize| self.due_mol.get(sp).copied().unwrap_or(0.0);
        t.c += self.litter.c + due(SP_DIC) + due(SP_DOC);
        t.n += self.litter.n + due(SP_TAN) + due(SP_NO3);
        t.p += self.litter.p + due(SP_PO4);
        t
    }

    pub fn telemetry(&self) -> MacroalgaTelemetry {
        let Some(p) = &self.plant else {
            return MacroalgaTelemetry::default();
        };
        let dry = p.dry_g().max(1e-9);
        MacroalgaTelemetry {
            dry_g: dry,
            length_cm: p.length_m() * 100.0,
            branches: p.branches.len(),
            n_pct: p.n_mol as f32 * 14.007 / dry * 100.0,
            p_pct: p.p_mol as f32 * 30.974 / dry * 100.0,
            growth_pct_day: p.growth_per_day * 100.0,
        }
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
        let mut out = light.clone();
        let n = out.n_patches;
        for i in 0..n {
            let t = self.canopy_light[baked.patches.bulk_cell_idx[i] as usize];
            if t < 1.0 {
                out.peak_patch_par[i] *= t;
                for b in 0..N_BANDS {
                    out.peak_patch_band[b * n + i] *= t;
                }
            }
        }
        Some(out)
    }

    /// Leaf area per bulk cell, turned into the light that reaches the middle of each cell. Light
    /// comes down from a wide panel and off the glass and sand, so it is averaged over rays from
    /// straight up to 45 degrees: a plant standing alone is also lit from the side.
    fn refresh_canopy(&mut self, light: &LightFieldCache) {
        let Some(plant) = &self.plant else {
            self.canopy_light.clear();
            return;
        };
        let d = light.bulk_dims;
        // Leaf area per volume (1/m)
        let mut density = vec![0.0_f32; d.len()];
        for b in &plant.branches {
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
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        flow: &FlowFieldCache,
        light: &LightFieldCache,
        light_cfg: &LightFixtureConfig,
        chem: &BulkChemState,
        bulk_temp_c: &[f32],
        hour_of_day: f32,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        self.pending.clear();
        self.pending_gross_c = 0.0;
        let n_bulk = chem.bulk_dims.len();
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / 3600.0);
        if let Some(plant) = &self.plant {
            let s = plant.structural_g().max(1e-9);
            let (qn, qp) = (plant.n_mol as f32 / s, plant.p_mol as f32 / s);
            // Nitrogen-poor tissue photosynthesizes more slowly
            let f_n = 0.4 + 0.6 * quota_limit(qn, QN);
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
                let f_t = temperature_factor(temp);
                let par =
                    light.bulk_peak_par[i] * light_mult * self.canopy_light.get(i).unwrap_or(&1.0);
                let dic = conc(SP_DIC);
                let gross =
                    PMAX * f_t * f_n * (par / IK).tanh() * 1.15 * dic / (dic + 0.3) * g * dt_s;
                let shade = self.canopy_light.get(i).unwrap_or(&1.0);
                let resp = RESP
                    * (SHADE_RESP + (1.0 - SHADE_RESP) * shade)
                    * 2.0_f32.powf((temp - 25.0) / 10.0)
                    * g
                    * dt_s;
                self.pending_gross_c += gross;
                cell.c = gross - resp;

                let p = d.cell_center(
                    i % d.nx as usize,
                    (i / d.nx as usize) % d.ny as usize,
                    i / (d.nx * d.ny) as usize,
                );
                let speed = water_speed(flow, p);
                let (k_n, k_p) = (leaf_transfer(speed, 1.8e-9), leaf_transfer(speed, 0.8e-9));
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
            self.pending = cells;
        }

        // Rotting leaves
        if self.litter.c + self.litter.n + self.litter.p > 0.0 {
            let f = 1.0 - (-LITTER_DECAY as f64 * dt_s as f64 / 86_400.0).exp();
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
    /// water could not supply (`sp * n_bulk + cell`, mol); the plant, by far the largest sink in
    /// its own cells, bears it. Returns that amount per species (`mol`).
    pub fn settle(
        &mut self,
        shortfall: &[f32],
        n_bulk: usize,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        dt_s: f32,
    ) -> Vec<(usize, f64)> {
        let days = dt_s / 86_400.0;
        let Some(plant) = self.plant.as_mut() else {
            return Vec::new();
        };
        self.due_mol.resize(reef_kernels::chem::N_SPECIES, 0.0);

        let mut got = [0.0_f64; 4]; // C, NH4, NO3, PO4
        let mut missed = [0.0_f64; 4];
        const SPECIES: [usize; 4] = [SP_DIC, SP_TAN, SP_NO3, SP_PO4];
        for c in &self.pending {
            for (k, want) in [c.c, c.nh4, c.no3, c.po4].into_iter().enumerate() {
                let miss = if want > 0.0 {
                    shortfall
                        .get(SPECIES[k] * n_bulk + c.bulk)
                        .copied()
                        .unwrap_or(0.0)
                        .min(want)
                } else {
                    0.0
                };
                got[k] += (want - miss) as f64;
                missed[k] += miss as f64;
            }
        }
        self.pending.clear();
        let [dc, nh4, no3, po4] = got;
        // Taking up nitrate raises alkalinity by one, ammonium lowers it by one, phosphate raises
        // it by one (paid with the next step, once the uptake is known)
        self.due_mol[SP_TA] += no3 - nh4 + po4;
        plant.n_mol += nh4 + no3;
        plant.p_mol += po4;
        // Oxygen was given for the full request
        self.due_mol[SP_O2] -= missed[0] + 2.0 * missed[2];

        // Carbon: photosynthate goes to the store, some leaks out
        let leak = (DOC_LEAK * self.pending_gross_c) as f64;
        plant.reserve_c_mol += dc - leak;
        self.due_mol[SP_DOC] += leak;

        // Growth from the store, as fast as nitrogen and phosphorus allow
        let s0 = plant.structural_g();
        let c_struct = (s0 * C_PER_G) as f64;
        let fill = (plant.reserve_c_mol / c_struct.max(1e-12)).max(0.0) as f32;
        let f_nut = plant.nutrient_status();
        let f_c = fill / (fill + RESERVE_HALF);
        let grow_g = (s0 * MU_MAX * f_nut * f_c * days)
            .min(0.5 * plant.reserve_c_mol.max(0.0) as f32 / C_PER_G);
        plant.reserve_c_mol -= (grow_g * C_PER_G) as f64;

        // Starved plants burn their own tissue; surplus photosynthate leaks out
        let mut lost_g = 0.0_f32;
        if plant.reserve_c_mol < 0.0 {
            let burn = ((-plant.reserve_c_mol) as f32 / C_PER_G).min(0.5 * s0);
            let f = (burn / s0) as f64;
            let covered = (burn * C_PER_G) as f64;
            plant.reserve_c_mol += covered;
            self.due_mol[SP_TAN] += plant.n_mol * f;
            self.due_mol[SP_PO4] += plant.p_mol * f;
            self.due_mol[SP_TA] += plant.n_mol * f - plant.p_mol * f;
            plant.n_mol *= 1.0 - f;
            plant.p_mol *= 1.0 - f;
            lost_g += burn;
        }
        let surplus = plant.reserve_c_mol - RESERVE_MAX as f64 * c_struct;
        if surplus > 0.0 {
            // Drains with a quarter-day time constant, whatever the step length
            let out = surplus * (1.0 - (-(4.0 * days) as f64).exp());
            plant.reserve_c_mol -= out;
            self.due_mol[SP_DOC] += out;
        }

        // Old leaves fall
        let shed_rate = SHED + (SHED_STARVED - SHED) * (1.0 - f_c * f_nut).powi(3);
        let shed_g = s0 * (1.0 - (-shed_rate * days).exp());
        let f = (shed_g / s0.max(1e-9)) as f64;
        self.litter.c += (shed_g * C_PER_G) as f64;
        self.litter.n += plant.n_mol * f;
        self.litter.p += plant.p_mol * f;
        plant.n_mol *= 1.0 - f;
        plant.p_mol *= 1.0 - f;
        lost_g += shed_g;

        plant.distribute(grow_g, lost_g, light, &self.canopy_light);
        let blend = 1.0 - (-days).exp();
        let rate = (grow_g - lost_g) / s0.max(1e-9) / days.max(1e-9);
        plant.growth_per_day += (rate - plant.growth_per_day) * blend;
        let dead = plant.structural_g() < 0.01;
        if plant.refresh_shape(baked) {
            self.refresh_canopy(light);
        }
        if dead {
            // Too little left to live: the remains rot
            let plant = self.plant.take().expect("checked above");
            let c = plant.content();
            self.litter.c += c.c;
            self.litter.n += c.n;
            self.litter.p += c.p;
            self.canopy_light.clear();
        }
        (0..4).map(|k| (SPECIES[k], missed[k])).collect()
    }
}

impl Sargassum {
    /// Share growth between branch tips by their light, start new branches, thin all alike.
    fn distribute(&mut self, grow_g: f32, lost_g: f32, light: &LightFieldCache, canopy: &[f32]) {
        let s = self.structural_g().max(1e-9);
        let keep = 1.0 - lost_g / s;
        let d = light.bulk_dims;
        let w: Vec<f32> = self
            .branches
            .iter()
            .map(|b| {
                let (x, y, z) = d.world_to_clamped_cell(*b.path.last().expect("path"));
                let i = d.idx(x, y, z);
                let par = light.bulk_peak_par[i] * canopy.get(i).unwrap_or(&1.0);
                // Young branches catch up with their elders
                b.vigour * (0.2 + (par / IK).tanh()) * b.mass_g.powf(0.8)
            })
            .collect();
        let w_sum: f32 = w.iter().sum::<f32>().max(1e-12);
        for (b, w) in self.branches.iter_mut().zip(&w) {
            b.mass_g = b.mass_g * keep + grow_g * w / w_sum;
        }
        // A new branch takes a little tissue from the others
        let s = self.structural_g();
        if self.branches.len() < target_branches(s) {
            let start = (0.06 * s).min(0.04);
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
            // Stems do not shrink when leaves fall, unless much is lost
            b.length_m = if len < 0.8 * b.length_m {
                len / 0.8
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
    ((2.0 + 2.2 * mass_g.max(0.0).sqrt()) as usize).min(MAX_BRANCHES)
}

fn new_branch(plant: &Sargassum, i: usize, mass_g: f32) -> Branch {
    let seed = hash_u32(plant.seed.wrapping_add(i as u32 * 7919));
    Branch {
        seed,
        // Golden angle around the stem
        azimuth: plant.seed as f32 / u32::MAX as f32 * std::f32::consts::TAU
            + i as f32 * 2.399_963
            + 0.5 * (unit(seed, 1) - 0.5),
        lean: 0.25 + 0.55 * unit(seed, 2),
        vigour: 0.75 + 0.5 * unit(seed, 3),
        mass_g,
        length_m: 0.0,
        path: vec![plant.anchor],
    }
}

/// Temperature response of growth and photosynthesis, best near 27.5 C.
fn temperature_factor(t: f32) -> f32 {
    (-((t - 27.5) / 7.0).powi(2)).exp()
}

/// The bulk cell holding `p`, if it is open water.
fn fluid_cell(flow: &FlowFieldCache, chem: &BulkChemState, p: [f32; 3]) -> Option<usize> {
    let d = chem.bulk_dims;
    let (x, y, z) = d.world_to_clamped_cell(p);
    // Next to the rock the cell may be solid: use the first open one above
    (y..d.ny as usize)
        .map(|y| d.idx(x, y, z))
        .find(|&i| flow.bulk_fluid_frac[i] > 0.05)
}

/// Mean plus turbulent water speed at `p` (m/s).
fn water_speed(flow: &FlowFieldCache, p: [f32; 3]) -> f32 {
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
        if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock || p.norm_y[i] < 0.6 {
            continue;
        }
        let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
        let wall = q[0]
            .min(tank.length_x - q[0])
            .min(q[2])
            .min(tank.depth_z - q[2]);
        let headroom = tank.water_surface_y - q[1];
        if wall < 0.08 || headroom < 0.08 || q[1] < baked.field.sand_height(q[0], q[2]) + 0.01 {
            continue;
        }
        let pump = pumps.iter().fold(f32::MAX, |m, pc| {
            let c = pc.position;
            m.min(((c[0] - q[0]).powi(2) + (c[2] - q[2]).powi(2)).sqrt())
        });
        if pump < 0.10 {
            continue;
        }
        let open = (2..(headroom / 0.015) as usize).all(|k| {
            baked
                .field
                .eval_rock_sdf([q[0], q[1] + 0.015 * k as f32, q[2]])
                > 0.018
        });
        if !open {
            continue;
        }
        let d = light.bulk_dims;
        let mut lit = 0.0_f32;
        let mut speed = 0.0_f32;
        for k in 1..=4 {
            let y = q[1] + headroom * (k as f32 - 0.5) / 4.0;
            let (x, y1, z) = d.world_to_clamped_cell([q[0], y, q[2]]);
            lit += 0.25 * (light.bulk_peak_par[d.idx(x, y1, z)] / IK).tanh();
            speed = speed.max(water_speed(flow, [q[0], y, q[2]]));
        }
        let score = lit + 0.8 * (headroom / 0.22).min(1.0) - 2.0 * (speed - 0.15).max(0.0)
            + 0.2 * p.norm_y[i]
            // In front of the rest of the reef rather than hidden behind it
            + 0.3 * q[2] / tank.depth_z;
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
    let margin = 0.02;
    let mut az = b.azimuth;
    let mut q = anchor;
    let mut path = vec![q];
    let phase = unit(b.seed, 4) * std::f32::consts::TAU;
    for i in 0..steps {
        let s = i as f32 * ds;
        let upright = b.lean * (0.25 + 0.75 * (-s / 0.10).exp()) + 0.10 * (s / 0.045 + phase).sin();
        // Within 4 cm of the surface it bends over
        let bend = 1.0 - ((top - q[1]) / 0.04).clamp(0.0, 1.0);
        let tilt = upright + (std::f32::consts::FRAC_PI_2 - upright) * bend * bend;
        let mut dir = [tilt.sin() * az.cos(), tilt.cos(), tilt.sin() * az.sin()];
        // Leave the rock along its normal
        let stick = (-s / 0.012).exp();
        for k in 0..3 {
            dir[k] += stick * normal[k];
        }
        // Keep off the rock
        let probe = [q[0], q[1], q[2]];
        let gap = baked.field.eval_rock_sdf(probe);
        if s > 0.015 && gap < 0.012 {
            let n = baked.field.eval_rock_normal(probe);
            for k in 0..3 {
                dir[k] += 1.5 * (1.0 - gap / 0.012) * n[k];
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
