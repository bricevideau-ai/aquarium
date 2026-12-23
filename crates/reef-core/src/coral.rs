//! *Stylophora pistillata*, a branching stony coral of shallow Indo-Pacific reefs.
//!
//! A colony is a tree of branches ([`Branch`]) covered by a thin film of living tissue. Every step
//! the tissue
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
//! Sources, all on this species unless noted:
//! - calcification 23.7 umol/cm^2/day at 195 umol photons/m^2/s, 12 h of light (Holcomb et al.
//!   2014); 2.6 times faster by day than by night (Moya et al. 2006);
//! - response to aragonite saturation (Gattuso et al. 1998) and to bicarbonate (Marubini et al.
//!   2008);
//! - respiration 0.44 umol O2/cm^2/h (Houlbreque et al. 2004), gross photosynthesis 14 ug
//!   C/cm^2/h (Ezzat et al. 2015);
//! - plankton 1.2 ng N and dissolved nitrogen 1.55 ng N per polyp and hour (Houlbreque et al.
//!   2004, MEPS 282);
//! - tips lengthen ~27 mm a year, forking at the tip, colonies round, branches of a colony avoid
//!   each other (Shaish & Rinkevich 2009; Shaish et al. 2007; Rinkevich & Loya 1983);
//! - tissue protein ~1 mg/cm^2 (Tambutte et al. 2015); skeleton 8 to 16% porous (Malik et al. 2022).
//!
//! Constants marked "assumed" have no measurement behind them.

use reef_kernels::chem::{
    solve_carbonate_system, SP_CA, SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN,
};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::PatchMaterial;
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

use crate::chemistry::BulkChemState;
use crate::config::PumpConfig;
use crate::ecology::EcologyState;
use crate::flow::FlowFieldCache;
use crate::light::{LightFieldCache, N_BANDS};
use crate::macroalga::{fluid_cell, water_speed, Cnp, MacroalgaState};

/// `umol/cm^2/h` in `mol/m^2/s`.
const UMOL_CM2_H: f32 = 1.0e-2 / 3600.0;

/// Calcification in the dark and in saturating light at the light of the source.
const CALC_DARK: f32 = 0.549 * UMOL_CM2_H;
const CALC_LIGHT: f32 = 1.427 * UMOL_CM2_H;
/// Light (`umol/m^2/s`) those rates were measured in.
const PAR_REF: f32 = 195.0;
/// Bicarbonate half-saturation (`mol/m^3`): doubling 2 mM speeds calcification up by ~28%.
const K_HCO3: f32 = 1.55;
const HCO3_REF: f32 = 1.9;

/// Gross photosynthesis in saturating light, and respiration at 25 C.
const PMAX: f32 = 1.40 * UMOL_CM2_H;
const RESP: f32 = 0.45 * UMOL_CM2_H;
/// The saturation light follows the light a branch lives in, between these (assumed limits).
const IK_RATIO: f32 = 0.8;
const IK_RANGE: [f32; 2] = [50.0, 300.0];

/// Tissue per living surface (`mol/m^2`): carbon from ~1 mg of protein and the usual share of
/// lipid and algae per cm^2 (1.2 mg C), C:N 8.5 and C:P 200 (assumed).
const TISSUE: Cnp = Cnp {
    c: 1.0,
    n: 1.0 / 8.5,
    p: 1.0 / 200.0,
};
/// Relative to that, tissue too thin to grow, thick enough to grow freely, and full.
const THIN: f32 = 0.50;
const GROWS: f32 = 0.90;
const FULL: f64 = 1.25;
/// Below this share of its normal carbon the tissue dies and leaves the bare skeleton.
const STARVED: f32 = 0.25;

/// Water strained of particles (m^3 per m^2 of coral and s): 10 mL/cm^2/h, which gives the
/// measured nitrogen intake at 7 ug/L of particulate nitrogen (assumed for reef water).
const CLEARANCE: f32 = 0.10 / 3600.0;
/// Share of the food that is absorbed (assumed); the rest is dropped as waste.
const ABSORBED: f64 = 0.70;
/// Fastest uptake and half-saturation (`mol/m^3`) of ammonium, nitrate and phosphate. Assumed,
/// set to give ~7 nmol N/cm^2/h at ~1 uM.
const UPTAKE: [(f32, f32); 3] = [
    (0.025 * UMOL_CM2_H, 4.0e-3),
    (0.010 * UMOL_CM2_H, 3.0e-3),
    (0.0015 * UMOL_CM2_H, 0.8e-3),
];

/// Bulk density of the skeleton (`g/m^3`): aragonite, ~11% porous. And molar mass (`g/mol`).
const SKELETON_G_M3: f32 = 2.6e6;
const CACO3_G: f32 = 100.09;
/// Share of a branch's aragonite that goes to its tip, and the fastest a tip lengthens (m/s).
const TIP_SHARE: f32 = 0.70;
const TIP_MAX: f32 = 0.045 / 365.0 / 86_400.0;
/// Radius of a new branch tip (m).
const TIP_R: f32 = 0.0032;
/// Spacing of the points along a branch (m).
pub const NODE_STEP_M: f32 = 0.0025;
/// A tip stops when less than this lies free ahead of it (m), and keeps this from rock and sand.
const GAP_M: f32 = 0.0030;
/// Gap that colonies keep between each other (m).
const COLONY_GAP_M: f32 = 0.010;
/// Half the angle between the two halves of a forking tip (rad, assumed).
const FORK: f32 = 0.50;
/// How fast the crust that grips the rock spreads (m/s, assumed), its thickness, and how far.
const BASE_SPREAD: f32 = 0.010 / 365.0 / 86_400.0;
pub const BASE_THICK_M: f32 = 0.0020;
const BASE_MAX_M: f32 = 0.020;

/// Bleaching: symbionts are lost above and below these temperatures (`1/day` per C, assumed; the
/// thresholds are typical of Indo-Pacific reefs), and grow back over weeks.
const HOT_C: f32 = 30.0;
const COLD_C: f32 = 20.0;
const BLEACH_PER_C: f32 = 0.08;
const RECOVERY_DAYS: f32 = 20.0;

pub const MAX_COLONIES: usize = 4;
const MAX_NODES: usize = 6000;
/// Shade, reach and resting places are worked out again this often (s).
const REFRESH_S: f32 = 86_400.0;
/// Colonies are put in at least this far from each other and from a Sargassum (m).
const SPACING_M: f32 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoralConfig {
    /// Colonies of *Stylophora pistillata*.
    pub stylophora: usize,
    /// Height of the fragments that are put in (m).
    pub fragment_m: f32,
}

impl Default for CoralConfig {
    fn default() -> Self {
        Self {
            stylophora: 0,
            fragment_m: 0.035,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Node {
    pub pos: [f32; 3],
    pub radius: f32,
    /// Share of the light that the branches above let through.
    pub open: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Branch {
    /// Centreline; starts inside the parent branch.
    pub nodes: Vec<Node>,
    pub dir: [f32; 3],
    /// Still lengthening: has not forked and has room ahead.
    pub growing: bool,
    /// Length at which it forks (m).
    fork_at: f32,
    order: u32,
}

impl Branch {
    pub fn tip(&self) -> &Node {
        self.nodes.last().expect("a branch has nodes")
    }

    pub fn length_m(&self) -> f32 {
        self.nodes
            .windows(2)
            .map(|w| dist(w[0].pos, w[1].pos))
            .sum()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Colony {
    pub seed: u32,
    /// Colour form, `0..4` (see `reef-godot`'s `coralvis`).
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
    rng: u32,
}

impl Colony {
    /// Living surface (m^2).
    pub fn area_m2(&self) -> f32 {
        let branches: f32 = self.branches.iter().map(branch_area).sum();
        branches + PI * self.base_m * self.base_m
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.branches.iter().flat_map(|b| &b.nodes)
    }

    fn node_count(&self) -> usize {
        self.branches.iter().map(|b| b.nodes.len()).sum()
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
        let t = &self.tissue;
        (t.c / TISSUE.c)
            .min(t.n / TISSUE.n)
            .min(t.p / TISSUE.p)
            .max(0.0) as f32
            / a as f32
    }

    fn random(&mut self) -> f32 {
        self.rng = hash_u32(self.rng.wrapping_add(0x9e37_79b9));
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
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
    pub ecology: &'a mut EcologyState,
    pub macroalga: &'a mut MacroalgaState,
}

/// Calcification relative to reef water: the measured response to aragonite saturation times that
/// to bicarbonate.
pub fn carbonate_response(omega: f32, hco3: f32) -> f32 {
    let by_omega = |o: f32| 1214.0 * (1.0 - (-o / 0.72).exp()) - 732.0;
    let by_hco3 = |h: f32| h / (h + K_HCO3);
    (by_omega(omega) / by_omega(4.0)).max(0.0) * by_hco3(hco3.max(0.0)) / by_hco3(HCO3_REF)
}

/// Saturation light and photosynthetic capacity of a branch used to a midday light of `peak`.
fn acclimate(peak: f32) -> (f32, f32) {
    let ik = (IK_RATIO * peak).clamp(IK_RANGE[0], IK_RANGE[1]);
    // Shade-grown branches invest in pigment rather than in capacity
    (ik, PMAX * (ik / (IK_RATIO * PAR_REF)).powf(0.3))
}

/// Respiration relative to a well-lit, well-covered branch: shaded tissue lives slower, and thin
/// tissue has less to keep up (assumed).
fn upkeep(ik: f32, cover: f32) -> f32 {
    (ik / (IK_RATIO * PAR_REF)).clamp(0.4, 1.0).sqrt() * (0.2 + 0.8 * cover.clamp(0.0, 1.0))
}

impl CoralState {
    /// Put in young colonies, or take the last ones out, until there are `count`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_count(
        &mut self,
        count: usize,
        fragment_m: f32,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        flow: &FlowFieldCache,
        pumps: &[PumpConfig],
        macroalga: &MacroalgaState,
        seed: u64,
    ) {
        let before = self.colonies.len();
        while self.colonies.len() > count {
            let c = self.colonies.pop().expect("not empty");
            self.exported.add(c.tissue);
        }
        while self.colonies.len() < count.min(MAX_COLONIES) {
            let Some(site) = self.choose_site(baked, light, flow, pumps, macroalga) else {
                break;
            };
            let k = self.colonies.len();
            let c = self.fragment(site, k, fragment_m, baked, seed);
            self.imported.add(c.tissue);
            self.colonies.push(c);
        }
        if self.colonies.len() != before {
            self.refresh(baked);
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

    pub fn telemetry(&self) -> CoralTelemetry {
        let living = || self.colonies.iter().filter(|c| c.alive);
        let area: f32 = living().map(Colony::area_m2).sum();
        let low = |f: fn(&Colony) -> f32| living().map(f).reduce(f32::min).unwrap_or(0.0);
        let most = |k: usize| {
            self.colonies
                .iter()
                .map(|c| c.size_m()[k])
                .fold(0.0, f32::max)
                * 100.0
        };
        CoralTelemetry {
            alive: living().count(),
            height_cm: most(0),
            width_cm: most(1),
            branches: self.colonies.iter().map(|c| c.branches.len()).sum(),
            area_cm2: area * 1e4,
            skeleton_g: self.colonies.iter().map(Colony::skeleton_g).sum(),
            calcification: living().map(|c| c.calcification * c.area_m2()).sum::<f32>()
                / area.max(1e-9)
                * CACO3_G
                * 1e3
                * 86_400.0
                * 1e-4,
            condition: low(Colony::condition),
            symbionts: low(|c| c.symbionts),
            eaten_g: self.eaten_g as f32,
        }
    }

    /// The light field below the colonies, or `None` when there are none.
    pub fn shaded_light(&self, light: &LightFieldCache) -> Option<LightFieldCache> {
        if self.patch_light.len() != light.n_patches {
            return None;
        }
        let mut out = light.clone();
        let n = out.n_patches;
        for (i, &t) in self.patch_light.iter().enumerate() {
            if t < 1.0 {
                out.peak_patch_par[i] *= t;
                for b in 0..N_BANDS {
                    out.peak_patch_band[b * n + i] *= t;
                }
            }
        }
        Some(out)
    }

    /// Spheres that fill the colonies, for animals to walk around.
    pub fn obstacles(&self) -> Vec<([f32; 3], f32)> {
        self.colonies
            .iter()
            .flat_map(|c| c.nodes().map(|n| (n.pos, n.radius)))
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
        let days = dt_s / 86_400.0;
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
            let area = c.area_m2();
            let home = tank.baked.patches.bulk_cell_idx[c.patch] as usize;
            let mut gain = Cnp::default();

            // Drifting particles
            let part = 1.0 - (-CLEARANCE * area * dt_s / water_m3).exp();
            let caught = tank.ecology.suspended_detritus_g * part;
            tank.ecology.suspended_detritus_g -= caught;
            self.eaten_g += caught as f64;
            let mol = tank.ecology.detritus_params;
            let food = Cnp {
                c: mol.mol_c_per_g as f64,
                n: mol.mol_n_per_g as f64,
                p: mol.mol_p_per_g as f64,
            }
            .scaled(caught as f64 * ABSORBED);
            gain.add(food);
            tank.ecology.detritus_g_m2[c.patch] +=
                caught * (1.0 - ABSORBED as f32) / tank.baked.patches.area_m2[c.patch].max(1e-6);

            // Tissue that covers the skeleton well enough lets it grow
            let cover = (c.tissue.c / (TISSUE.c * area as f64)) as f32;
            let healthy = ((c.condition() - THIN) / (GROWS - THIN)).clamp(0.0, 1.0);
            let pigment = (1.0 - (-2.5 * c.symbionts).exp()) / (1.0 - (-2.5_f32).exp());
            let full = |have: f64, per_m2: f64| {
                (2.0 * (FULL - have / (per_m2 * area as f64)) / FULL).clamp(0.0, 1.0) as f32
            };
            let room = [full(c.tissue.n, TISSUE.n), full(c.tissue.p, TISSUE.p)];

            // Water chemistry around the colony, once per cell it reaches into
            struct Cell {
                bulk: usize,
                carb: f32,
                want: [f32; 3],
            }
            let mut cells: Vec<Cell> = Vec::new();
            let mut deposit: Vec<f32> = Vec::with_capacity(c.branches.len());
            let mut warm = 0.0;
            for (bi, b) in c.branches.iter().enumerate() {
                let mut laid = 0.0_f32;
                for (ni, (n, mut a)) in b.nodes.iter().zip(node_areas(b)).enumerate() {
                    if bi == 0 && ni == 0 {
                        a += PI * c.base_m * c.base_m;
                    }
                    let i = fluid_cell(tank.flow, tank.chem, n.pos).unwrap_or(home);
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
                    let (ik, pmax) = acclimate(peak);
                    let lit = (peak * tank.light_mult / ik).tanh();
                    let f_t = (-((temp - 27.0) / 6.0).powi(2)).exp();
                    // Thin boundary layers from ~5 cm/s on, a third slower in still water (assumed)
                    let speed = water_speed(tank.flow, n.pos);
                    let f_u = 0.67 + 0.33 * (speed / 0.05).sqrt().min(1.0);

                    let gross = pmax * lit * pigment * f_t * f_u * a * dt_s;
                    let resp =
                        RESP * upkeep(ik, cover) * 2.0_f32.powf((temp - 25.0) / 10.0) * a * dt_s;
                    let net = gross - resp;
                    gain.c += net as f64;

                    let g = (CALC_DARK
                        + (CALC_LIGHT - CALC_DARK) * lit / (1.0 / IK_RATIO).tanh() * pigment)
                        * cells[at].carb
                        * healthy
                        * f_t
                        * f_u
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
                            v * conc(sp) / (conc(sp) + ks) * r * f_t * f_u * a * dt_s;
                    }
                }
                deposit.push(laid);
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
            let laid: f32 = deposit.iter().sum();
            c.calcified_mol += laid as f64;
            self.calcified_mol += laid as f64;
            let blend = 1.0 - (-days).exp();
            c.calcification += (laid / area / dt_s - c.calcification) * blend;

            // Surplus carbon leaves as mucus, surplus nutrients as ammonium and phosphate
            c.tissue.add(gain);
            let drain = 1.0 - (-(4.0 * days) as f64).exp();
            let spare =
                |have: f64, per_m2: f64| (have - FULL * per_m2 * area as f64).max(0.0) * drain;
            let out = Cnp {
                c: spare(c.tissue.c, TISSUE.c),
                n: spare(c.tissue.n, TISSUE.n),
                p: spare(c.tissue.p, TISSUE.p),
            };
            c.tissue.add(out.scaled(-1.0));
            gain.add(out.scaled(-1.0));
            self.gained.add(gain);
            let mut add = |sp: usize, v: f64| flux[sp * nb + home] += v as f32;
            add(SP_DOC, out.c);
            add(SP_TAN, out.n);
            add(SP_PO4, out.p);
            add(SP_TA, out.n - out.p);

            // Symbionts: lost to heat and cold, kept up by nitrogen
            let stress = BLEACH_PER_C * ((warm - HOT_C).max(0.0) + (COLD_C - warm).max(0.0));
            let fed = (c.tissue.n / (TISSUE.n * area as f64)).clamp(0.3, 1.1) as f32;
            c.symbionts += (fed - c.symbionts) * (1.0 - (-days / RECOVERY_DAYS).exp())
                - c.symbionts * stress * days;
            c.symbionts = c.symbionts.clamp(0.02, 1.2);

            // Dead tissue rots, the skeleton stays
            if (c.tissue.c as f32) < STARVED * TISSUE.c as f32 * area {
                tank.macroalga.add_litter(c.tissue, home as u32);
                self.gained.add(c.tissue.scaled(-1.0));
                c.tissue = Cnp::default();
                c.alive = false;
                c.calcification = 0.0;
                self.died += 1;
                self.pending.retain(|r| r.colony != k);
                continue;
            }
            grow(&mut colonies, k, &deposit, dt_s, tank.baked);
        }
        self.colonies = colonies;
        self.since_refresh_s += dt_s;
        if self.since_refresh_s >= REFRESH_S - 1.0 {
            self.refresh(tank.baked);
        }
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
        const SPECIES: [usize; 3] = [SP_TAN, SP_NO3, SP_PO4];
        let mut missed = [0.0_f64; 3];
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
        let short = shortfall.to_vec();
        for (r, asked) in pending.iter().zip(asked) {
            let mut got = [0.0_f64; 3];
            for s in 0..3 {
                let i = SPECIES[s] * n_bulk + r.bulk;
                let miss = if asked[s] > 0.0 {
                    let short = short.get(i).copied().unwrap_or(0.0);
                    short.min(asked[s]) * r.want[s] / asked[s]
                } else {
                    0.0
                };
                if miss != 0.0 {
                    shortfall[i] -= miss;
                }
                missed[s] += miss as f64;
                got[s] = r.want[s] as f64 - miss as f64;
            }
            let c = Cnp {
                c: 0.0,
                n: got[0] + got[1],
                p: got[2],
            };
            self.colonies[r.colony].tissue.add(c);
            self.gained.add(c);
            // Nitrate raises alkalinity by one and frees two oxygen, ammonium lowers it by one,
            // phosphate raises it by one
            self.due_ta += got[1] - got[0] + got[2];
            self.due_o2 += 2.0 * got[1];
        }
        std::array::from_fn(|s| (SPECIES[s], missed[s]))
    }

    /// Work out the shade the colonies cast, on themselves and below, and what they stand on.
    fn refresh(&mut self, baked: &BakedAquascape) {
        self.since_refresh_s = 0.0;
        self.revision = self.revision.wrapping_add(1);
        let p = &baked.patches;
        if self.colonies.is_empty() {
            self.patch_light.clear();
            self.blocked.clear();
            return;
        }
        // Branch segments as small opaque bodies
        let bodies: Vec<([f32; 3], f32, f32)> = self
            .colonies
            .iter()
            .flat_map(|c| &c.branches)
            .flat_map(|b| b.nodes.windows(2))
            .map(|w| {
                let mid = std::array::from_fn(|k| 0.5 * (w[0].pos[k] + w[1].pos[k]));
                let r = 0.5 * (w[0].radius + w[1].radius);
                (mid, r, 2.0 * r * dist(w[0].pos, w[1].pos))
            })
            .collect();
        let open_at = |q: [f32; 3], own: f32| {
            let mut depth = 0.0;
            for (at, r, face) in &bodies {
                let d: [f32; 3] = std::array::from_fn(|k| at[k] - q[k]);
                let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if d[1] <= 0.0 || d2 < (own + 0.5 * r).powi(2) {
                    continue;
                }
                // Share of a sky that is brightest overhead
                depth += face * d[1] / (d2 * d2.sqrt()) / PI;
            }
            (-depth).exp()
        };
        for n in self
            .colonies
            .iter_mut()
            .flat_map(|c| &mut c.branches)
            .flat_map(|b| &mut b.nodes)
        {
            n.open = open_at(n.pos, 1.5 * n.radius);
        }
        let reach: Vec<([f32; 3], f32)> = self
            .colonies
            .iter()
            .map(|c| {
                let s = c.size_m();
                (c.anchor, s[0].max(s[1]) + 0.02)
            })
            .collect();
        (self.patch_light, self.blocked) = (0..p.len())
            .map(|i| {
                let q = [p.pos_x[i], p.pos_y[i], p.pos_z[i]];
                if !reach.iter().any(|(a, r)| dist(*a, q) < 1.5 * r) {
                    return (1.0, false);
                }
                let above: [f32; 3] = [
                    q[0] + 0.008 * p.norm_x[i],
                    q[1] + 0.008 * p.norm_y[i],
                    q[2] + 0.008 * p.norm_z[i],
                ];
                let hit = self.colonies.iter().any(|c| {
                    dist(q, c.anchor) < c.base_m
                        || c.nodes().any(|n| dist(n.pos, above) < n.radius + 0.006)
                });
                (open_at(q, 0.0), hit)
            })
            .unzip();
    }

    /// Where a coral would do well: on top of lit rock with moving water, room around and above
    /// it, away from the glass, the pumps, other corals and the Sargassum.
    fn choose_site(
        &self,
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
            if PatchMaterial::from_u8(p.material[i]) != PatchMaterial::LiveRock || p.norm_y[i] < 0.7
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
            if wall < 0.07
                || headroom < 0.09
                || q[1] < baked.field.sand_height(q[0], q[2]) + 0.015
                || pumps.iter().any(|c| aside(c.position) < 0.10)
                || macroalga.plants.iter().any(|m| aside(m.anchor) < SPACING_M)
                || self.colonies.iter().any(|c| dist(c.anchor, q) < SPACING_M)
            {
                continue;
            }
            // Room for the fragment and the first years of growth
            let clear = (0..8).all(|k| {
                let a = k as f32 * TAU / 8.0;
                baked.field.eval_rock_sdf([
                    q[0] + 0.03 * a.cos(),
                    q[1] + 0.035,
                    q[2] + 0.03 * a.sin(),
                ]) > 0.008
            }) && baked.field.eval_rock_sdf([q[0], q[1] + 0.06, q[2]]) > 0.02;
            if !clear {
                continue;
            }
            let above = [q[0], q[1] + 0.03, q[2]];
            let (x, y, z) = light.bulk_dims.world_to_clamped_cell(above);
            let i_bulk = light.bulk_dims.idx(x, y, z);
            let par =
                light.bulk_peak_par[i_bulk] * macroalga.canopy_light.get(i_bulk).unwrap_or(&1.0);
            let speed = water_speed(flow, above);
            let score = (par / 150.0).tanh()
                + 0.4 * (speed / 0.05).min(1.0)
                + 0.2 * p.norm_y[i]
                + 0.4 * q[2] / tank.depth_z;
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// A healthy fragment that has gripped the rock at patch `site`, grown by the same rules.
    fn fragment(
        &self,
        site: usize,
        k: usize,
        height_m: f32,
        baked: &BakedAquascape,
        seed: u64,
    ) -> Colony {
        let p = &baked.patches;
        let seed = hash_u32(seed as u32 ^ (k as u32 + 1).wrapping_mul(0x2f6b_91d5));
        let anchor = [p.pos_x[site], p.pos_y[site], p.pos_z[site]];
        let normal = [p.norm_x[site], p.norm_y[site], p.norm_z[site]];
        let node = |up: f32| Node {
            pos: std::array::from_fn(|a| anchor[a] + up * normal[a]),
            radius: 1.25 * TIP_R,
            open: 1.0,
        };
        let young = Colony {
            seed,
            form: (k % 4) as u8,
            anchor,
            normal,
            patch: site,
            branches: vec![Branch {
                nodes: vec![node(-0.001), node(NODE_STEP_M)],
                dir: normalize([normal[0], normal[1] + 1.0, normal[2]]),
                growing: true,
                fork_at: 0.012,
                order: 1,
            }],
            base_m: 0.008,
            tissue: Cnp::default(),
            calcified_mol: 0.0,
            imported_mol: 0.0,
            symbionts: 1.0,
            alive: true,
            calcification: 0.0,
            rng: hash_u32(seed ^ 0x6d2b_79f5),
        };
        let height_m = height_m.clamp(0.015, 0.08);
        let mut all: Vec<Colony> = self.colonies.clone();
        all.push(young);
        let last = all.len() - 1;
        for _ in 0..2000 {
            let b = &all[last].branches;
            if all[last].size_m()[0] >= height_m || !b.iter().any(|b| b.growing) {
                break;
            }
            // A fifth of a millimetre at a time on every tip, thickening the rest in proportion
            let deposit: Vec<f32> = b
                .iter()
                .map(|b| if b.growing { 0.0002 } else { 0.0 })
                .map(|dl| dl * PI * TIP_R * TIP_R * SKELETON_G_M3 / CACO3_G / TIP_SHARE)
                .collect();
            grow(&mut all, last, &deposit, 0.0002 / TIP_MAX, baked);
        }
        let mut c = all.pop().expect("just added");
        c.tissue = TISSUE.scaled(c.area_m2() as f64);
        let volume: f32 = c
            .branches
            .iter()
            .flat_map(|b| b.nodes.windows(2))
            .map(|w| {
                let (a, b) = (w[0].radius, w[1].radius);
                PI * (a * a + a * b + b * b) / 3.0 * dist(w[0].pos, w[1].pos)
            })
            .sum::<f32>()
            + PI * c.base_m * c.base_m * BASE_THICK_M;
        c.imported_mol = (volume * SKELETON_G_M3 / CACO3_G) as f64;
        c
    }
}

/// Turn the aragonite laid down on the branches of colony `k` (`deposit`, mol) into length and
/// girth. Tissue shares its means across the colony, and the tips get most of them.
fn grow(colonies: &mut [Colony], k: usize, deposit: &[f32], dt_s: f32, baked: &BakedAquascape) {
    let c = &mut colonies[k];
    let volume = deposit.iter().sum::<f32>() * CACO3_G / SKELETON_G_M3;
    if volume <= 0.0 {
        return;
    }
    let mut thicken = (1.0 - TIP_SHARE) * volume;

    // The crust on the rock
    let wider = (BASE_SPREAD * dt_s).min((BASE_MAX_M - c.base_m).max(0.0));
    let crust = PI * ((c.base_m + wider).powi(2) - c.base_m.powi(2)) * BASE_THICK_M;
    if crust < thicken {
        c.base_m += wider;
        thicken -= crust;
    }

    // Tips in the light lengthen fastest
    let share: Vec<f32> = c
        .branches
        .iter()
        .map(|b| if b.growing { b.tip().open } else { 0.0 })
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
        let longer = (TIP_SHARE * volume * share[i] / sum / face).min(TIP_MAX * dt_s);
        used += longer * face;
        let dir = b.dir;
        let tip = b.nodes.last_mut().expect("nodes");
        for (q, d) in tip.pos.iter_mut().zip(dir) {
            *q += longer * d;
        }
        moved.push(i);
    }
    thicken += TIP_SHARE * volume - used;

    let side: f32 = c
        .branches
        .iter()
        .flat_map(|b| b.nodes.windows(2))
        .map(|w| PI * (w[0].radius + w[1].radius) * dist(w[0].pos, w[1].pos))
        .sum();
    let dr = thicken / side.max(1e-8);
    for b in &mut c.branches {
        // The growing point keeps its girth
        let n = b.nodes.len();
        let keep = if b.growing { 1 } else { 0 };
        for q in &mut b.nodes[..n - keep] {
            q.radius += dr;
        }
    }

    for i in moved {
        let b = &colonies[k].branches[i];
        let n = b.nodes.len();
        if dist(b.nodes[n - 2].pos, b.nodes[n - 1].pos) >= NODE_STEP_M {
            advance_tip(colonies, k, i, baked);
        }
    }
}

/// Free way (m) from `at` towards `dir` for a tip of radius `r`: to the nearest branch in front of
/// it, the rock, the sand, the glass and the surface.
fn free_way(
    colonies: &[Colony],
    k: usize,
    at: [f32; 3],
    dir: [f32; 3],
    r: f32,
    baked: &BakedAquascape,
) -> f32 {
    let mut gap = f32::MAX;
    for (j, c) in colonies.iter().enumerate() {
        let extra = if j == k { 0.0 } else { COLONY_GAP_M - GAP_M };
        for n in c.nodes() {
            let d = [n.pos[0] - at[0], n.pos[1] - at[1], n.pos[2] - at[2]];
            let l = dot(d, d).sqrt();
            if l < 0.03 && dot(d, dir) > 0.35 * l && l > 1e-4 {
                gap = gap.min(l - r - n.radius - extra);
            }
        }
    }
    let t = &baked.field.tank;
    // A few millimetres ahead
    let q: [f32; 3] = std::array::from_fn(|a| at[a] + 0.003 * dir[a]);
    gap.min(baked.field.eval_rock_sdf(q) - r)
        .min(q[1] - baked.field.sand_height(q[0], q[2]) - r - 0.006)
        .min(t.water_surface_y - q[1] - r - 0.012)
        .min(q[0].min(t.length_x - q[0]) - r - 0.006)
        .min(q[2].min(t.depth_z - q[2]) - r - 0.006)
}

/// The tip of branch `i` has moved on by one node: turn it, let it fork, or stop it.
fn advance_tip(colonies: &mut [Colony], k: usize, i: usize, baked: &BakedAquascape) {
    let full = colonies[k].node_count() >= MAX_NODES;
    let noise: [f32; 3] = std::array::from_fn(|_| colonies[k].random() - 0.5);
    let chance = colonies[k].random();
    let length = colonies[k].branches[i].length_m();
    let c = &colonies[k];
    let b = &c.branches[i];
    let tip = *b.tip();
    let r = tip.radius;

    // Away from the middle of the colony, from its other branches and from the rock, and a
    // little towards the light
    let height = c.size_m()[0];
    let middle: [f32; 3] =
        std::array::from_fn(|a| c.anchor[a] + if a == 1 { 0.25 * height } else { 0.0 });
    let out = normalize(sub(tip.pos, middle));
    let mut push = [0.0_f32; 3];
    let own = b.nodes.len().saturating_sub(5);
    for (j, o) in c.branches.iter().enumerate() {
        for (m, n) in o.nodes.iter().enumerate() {
            if j == i && m >= own {
                continue;
            }
            let d = sub(tip.pos, n.pos);
            let l = dot(d, d).sqrt().max(1e-4);
            if l < 0.015 {
                for a in 0..3 {
                    push[a] += d[a] / l * (1.0 - l / 0.015).powi(2);
                }
            }
        }
    }
    let pl = dot(push, push).sqrt().max(1.0);
    let rock = baked.field.eval_rock_sdf(tip.pos);
    let off = if rock < 0.015 {
        0.5 * (1.0 - rock.max(0.0) / 0.015)
    } else {
        0.0
    };
    let nr = baked.field.eval_rock_normal(tip.pos);
    let dir = normalize(std::array::from_fn(|a| {
        let up = if a == 1 { 0.06 } else { 0.0 };
        b.dir[a] + 0.14 * out[a] + up + 0.25 * push[a] / pl + off * nr[a] + 0.16 * noise[a]
    }));

    if full || free_way(colonies, k, tip.pos, dir, r, baked) < GAP_M {
        colonies[k].branches[i].growing = false;
        return;
    }
    let order = b.order;

    // Of all ways to fork, the one with most room for both halves
    let split = |axis: [f32; 3], half: f32, turn: f32| -> [[f32; 3]; 2] {
        let u = normalize(cross(
            axis,
            if axis[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            },
        ));
        let v = cross(axis, u);
        [1.0, -1.0].map(|s| {
            normalize(std::array::from_fn(|a| {
                axis[a] * half.cos() + s * half.sin() * (turn.cos() * u[a] + turn.sin() * v[a])
            }))
        })
    };
    if length >= b.fork_at {
        let start = noise[0] * PI;
        let (room, ways) = (0..6)
            .map(|t| {
                let ways = split(dir, FORK, start + t as f32 * PI / 6.0);
                let room = ways
                    .map(|w| free_way(colonies, k, tip.pos, w, r, baked))
                    .into_iter()
                    .fold(f32::MAX, f32::min);
                (room, ways)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("six ways");
        let c = &mut colonies[k];
        if room > 2.0 * GAP_M {
            c.branches[i].growing = false;
            for w in ways {
                let fork_at = 0.007 + 0.005 * c.random();
                c.branches.push(young_branch(tip, w, fork_at, order + 1));
            }
            return;
        }
        c.branches[i].fork_at += 0.004;
    }
    // Now and then a side branch comes out a little way down
    let n = colonies[k].branches[i].nodes.len();
    if chance < 0.07 && n > 5 {
        let from = colonies[k].branches[i].nodes[n - 4];
        let way = (0..8)
            .flat_map(|t| split(dir, 1.25, t as f32 * PI / 8.0))
            .map(|w| {
                (
                    free_way(colonies, k, from.pos, w, TIP_R, baked) + 0.004 * dot(w, out),
                    w,
                )
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("ways");
        if way.0 > 0.008 {
            let c = &mut colonies[k];
            let fork_at = 0.007 + 0.005 * c.random();
            let root = Node {
                radius: TIP_R,
                ..from
            };
            c.branches
                .push(young_branch(root, way.1, fork_at, order + 1));
        }
    }
    let b = &mut colonies[k].branches[i];
    b.dir = dir;
    b.nodes.push(Node {
        pos: std::array::from_fn(|a| tip.pos[a] + 1e-5 * dir[a]),
        ..tip
    });
}

fn young_branch(from: Node, dir: [f32; 3], fork_at: f32, order: u32) -> Branch {
    let tip = Node {
        pos: std::array::from_fn(|a| from.pos[a] + 1e-5 * dir[a]),
        radius: TIP_R,
        open: from.open,
    };
    Branch {
        nodes: vec![from, tip],
        dir,
        growing: true,
        fork_at,
        order,
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}
