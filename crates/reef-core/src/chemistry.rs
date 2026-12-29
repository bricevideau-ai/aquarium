//! Phase 2B: 11-species bulk water chemistry, air-sea gas exchange, and 4-shell live-rock pores.

use std::collections::HashMap;

use rayon::prelude::*;
use reef_kernels::chem::{
    co2_equilibrium_mol_m3, co2_per_dic, h2s_gas_fraction, h2s_open_water_oxidation, nh3_fraction,
    o2_saturation_mol_m3, solve_carbonate_system, step_pore_reactions_substepped,
    PhosphateOnGrains, PoreReactionParams, D_MOL, GUILD_AERO, GUILD_AOB, GUILD_DENIT, GUILD_NOB,
    INDO_PACIFIC_BASELINE, K_O2_AERO, N_GUILDS, N_SPECIES, O2_PER_H2S, SP_CA, SP_DIC, SP_DOC,
    SP_H2S, SP_MG, SP_NO2, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN, TA_PER_H2S_OXIDIZED,
};
use reef_kernels::rates::monod;
use reef_kernels::scalar::{for_each_face, MIN_FLUID_FRAC, OPEN_WATER_FRAC};
use reef_kernels::seawater::TURBULENT_PRANDTL;
use reef_kernels::sparse::{
    grid_blocks, solve_sparse_m_matrices, SparseSystem, MAX_OFFDIAG, SYSTEMS_AT_ONCE,
};
use reef_kernels::units::{molar_mass, DKH_PER_MEQ_L, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::{idx_2d, idx_3d, idx_sand, GridDims3D, PatchMaterial};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use crate::config::{HeldWater, TankConfig};
use crate::flow::FlowFieldCache;
use crate::percolation::{DarcyFlowCache, SandBedChemState};
use crate::rockwork::Moves;
use crate::thermal::fill_opened;

/// Krylov iteration limit and relative residual tolerance for the implicit bulk solute transport.
const IMPLICIT_MAX_SWEEPS: usize = 200;
const IMPLICIT_TOL: f64 = 1.0e-9;
/// Longest step of the exchange between the water and the pores of the rock (s).
const ROCK_STEP_S: f32 = 300.0;
/// How much faster nitrifiers work in rock than in sand, both fully grown. Fitted: with the share below,
/// 1 m2 of rock takes up 74 mg of N a day from water with 0.8 mg/L, as measured on pieces of live rock
/// (`docs/sources/cycling.md`).
const ROCK_NITRIFICATION: f32 = 5.5;
/// Share of a mature population of nitrifiers on good live rock: ammonium and nitrite oxidizers.
const ROCK_NITRIFIERS: [f32; 2] = [0.5, 0.4];
/// Effective porosity of the live-rock pore shells.
const ROCK_POROSITY: f32 = 0.14;
/// Speed of the other reactions in rock relative to sand (assumed): breathing, denitrification, sulfate
/// reduction and dissolution.
const ROCK_BREATHING: f32 = 0.40;
const ROCK_DENITRIFICATION: f32 = 0.45;
const ROCK_SULFATE_REDUCTION: f32 = 0.20;
const ROCK_DISSOLUTION: f32 = 0.25;
/// Share of a mature population of decomposers and of denitrifiers on good live rock (assumed).
const ROCK_DECOMPOSERS: f32 = 0.40;
const ROCK_DENITRIFIERS: f32 = 0.10;
/// Effective diffusivity in the pores of the rock (`m^2/s`).
const ROCK_DIFFUSIVITY: f32 = 4.5e-10;
/// Thinnest rock (m) that has pores to speak of, and the depths between which they are followed.
const LEAST_ROCK_M: f32 = 0.005;
const PORE_DEPTH_M: [f32; 2] = [0.008, 0.045];
/// Diffusivity (`m^2/s`) of a solute through the still layer of water on the rock, the thinnest such
/// layer (m) and the fastest exchange (m/s).
const DBL_DIFFUSIVITY: f32 = 1.6e-9;
const THINNEST_DBL_M: f32 = 1e-4;
const FASTEST_EXCHANGE_M_S: f32 = 0.002;
/// Diffusivity (`m^2/s`) of solutes in still open water, where turbulence does nearly all the mixing.
const STILL_WATER_DIFFUSIVITY: f32 = 2.0e-9;

/// Days in which the die-off of new live rock fades to `1/e`, and how much more organic carbon than
/// usual comes with it at first.
const CURING_DAYS: f32 = 7.0;
const CURING_DOC: f32 = 1.5;

/// Speed at which oxygen crosses the surface of the water (m/s): when still, what the current at the
/// surface adds per m/s, and the limits.
const PISTON_STILL_M_S: f32 = 1.8e-5;
const PISTON_PER_CURRENT: f32 = 1.6e-3;
const PISTON_LIMITS_M_S: [f32; 2] = [1.5e-5, 4.0e-4];
/// Speed of CO2 and H2S relative to oxygen: the square root of the ratio of their diffusivities.
const PISTON_CO2: f32 = 0.92;
const PISTON_H2S: f32 = 0.88;

/// Least sulfide and oxygen (`mol/m^3`) that react in open water, and the most of each that one step
/// takes.
const TRACE: f32 = 1e-6;
const MOST_H2S_OXIDIZED: f32 = 0.5;
const MOST_O2_USED: f32 = 0.25;

/// Bacteria in open water burn dissolved organic carbon above what they cannot eat (`mol/m^3`), at this
/// speed (1/day): a third of what algae leak is gone after two days. Sources in
/// `docs/sources/chemistry.md`.
const UNEATABLE_DOC: f32 = 0.060;
const DOC_EATEN_PER_DAY: f32 = 0.2;

pub const N_ROCK_SHELLS: usize = 4;

/// Configurable ambient / startup biogeochemical inputs for Phase 2.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct BiogeochemInputConfig {
    /// Atmospheric CO2 partial pressure in ppm/uatm (indoor room ~450 ppm).
    pub room_pco2_uatm: f32,
    /// Initial live-rock curing ammonia pulse rate (`mol N / day`, decays exponentially with 7-day tau).
    pub curing_tan_mol_per_day: f32,
    /// Steady gentle background DOC mineralization from cryptic microfauna/biofilm (`mol C / day`).
    pub ambient_doc_mol_per_day: f32,
    /// Steady gentle background TAN mineralization (`mol N / day`) to test sustained denitrification.
    pub ambient_tan_mol_per_day: f32,
    /// Steady gentle background PO4 release (`mol P / day`).
    pub ambient_po4_mol_per_day: f32,
}

impl Default for BiogeochemInputConfig {
    fn default() -> Self {
        Self {
            room_pco2_uatm: 450.0,
            // Realistic cured live-rock startup + light background mineralization
            // (Phase 3 feeding, detritus & excretion supply the primary organic C/N/P budget)
            curing_tan_mol_per_day: 0.00050,
            ambient_doc_mol_per_day: 0.0010,
            ambient_tan_mol_per_day: 0.00006,
            ambient_po4_mol_per_day: 0.0000015,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BulkChemTelemetry {
    pub o2_mg_l: f32,
    pub ph: f32,
    pub omega_arag: f32,
    pub ta_dkh: f32,
    pub ca_mg_l: f32,
    pub mg_mg_l: f32,
    pub tan_mg_l: f32,
    pub no2_mg_l: f32,
    pub no3_mg_l: f32,
    pub po4_mg_l: f32,
    pub doc_mg_l: f32,
    pub h2s_mg_l: f32,
    /// In the plenum, or at the bottom of the sand in a tank without one.
    pub plenum_o2_mg_l: f32,
    pub plenum_ph: f32,
    pub plenum_no3_mg_l: f32,
    pub sand_max_h2s_mg_l: f32,
}

/// How deep (m) the pores of rock `depth_m` thick are followed.
fn pore_depth_m(depth_m: f32) -> f32 {
    let [least, most] = PORE_DEPTH_M;
    depth_m.clamp(least, most)
}

/// Sparse M-matrix under assembly for the coupled water-column + sand transport solve:
/// `diag` holds the outflow / conductance part of each row (the `V/dt` term is added per species).
#[derive(Clone)]
struct CoupledMatrix {
    diag: Vec<f64>,
    off_idx: Vec<[u32; MAX_OFFDIAG]>,
    off_val: Vec<[f64; MAX_OFFDIAG]>,
}

impl CoupledMatrix {
    fn new(n: usize) -> Self {
        Self {
            diag: vec![0.0; n],
            off_idx: vec![[u32::MAX; MAX_OFFDIAG]; n],
            off_val: vec![[0.0; MAX_OFFDIAG]; n],
        }
    }

    /// Row `i` gains `v * x[j]` (repeated neighbours share one slot).
    fn push(&mut self, i: usize, j: usize, v: f64) {
        for k in 0..MAX_OFFDIAG {
            if self.off_idx[i][k] == j as u32 {
                self.off_val[i][k] += v;
                return;
            }
            if self.off_idx[i][k] == u32::MAX {
                self.off_idx[i][k] = j as u32;
                self.off_val[i][k] = v;
                return;
            }
        }
        panic!("coupled transport row {i} exceeds {MAX_OFFDIAG} neighbours");
    }

    /// Upwind advection of volumetric flux `q_ij` (`m^3/s`, positive from `i` to `j`).
    fn flow(&mut self, i: usize, j: usize, q_ij: f64) {
        if q_ij >= 0.0 {
            self.diag[i] += q_ij;
            self.push(j, i, q_ij);
        } else {
            self.diag[j] -= q_ij;
            self.push(i, j, -q_ij);
        }
    }

    /// Symmetric diffusive conductance `g` (`m^3/s`) between `i` and `j`.
    fn conduct(&mut self, i: usize, j: usize, g: f64) {
        if g > 0.0 {
            self.diag[i] += g;
            self.diag[j] += g;
            self.push(i, j, g);
            self.push(j, i, g);
        }
    }
}

/// 11-species bulk water chemistry + 4-shell radial live-rock internal pore biofiltration.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BulkChemState {
    pub bulk_dims: GridDims3D,
    /// Flat SoA concentrations (`sp * n_bulk + bulk_idx`, `mol/m^3`).
    pub conc: Vec<f32>,
    /// Derived open-water pH (total scale).
    pub ph: Vec<f32>,
    /// Derived open-water aragonite saturation state.
    pub omega_arag: Vec<f32>,
    /// Share by which a film on the water slows the exchange with the air.
    #[serde(skip)]
    pub(crate) air_slowed: f32,
    /// What the transport solver left of the residual in the last step, relative to the right-hand side.
    #[serde(skip)]
    pub solver_left: f64,
    /// Derived dissolved `[CO2*]` (`mol/m^3`) for gas exchange.
    pub co2_aq: Vec<f32>,

    // Live-rock 4-shell radial pore model (active only on LiveRock patches with depth >= 5 mm)
    rock_patch_indices: Vec<usize>,
    rock_bulk_indices: Vec<usize>,
    rock_areas: Vec<f32>,
    rock_depths: Vec<f32>,
    /// Flat `[rock_i * N_ROCK_SHELLS * N_SPECIES + shell * N_SPECIES + sp]`
    rock_conc: Vec<f32>,
    /// Flat `[rock_i * N_ROCK_SHELLS * N_GUILDS + shell * N_GUILDS + g]`
    rock_guilds: Vec<f32>,
    /// Phosphate that the rock holds in each shell, per volume of pore water (`mol/m^3`), empty until
    /// the first step.
    #[serde(skip)]
    pub(crate) rock_po4: Vec<f32>,

    pub input_cfg: BiogeochemInputConfig,
    /// Cumulative moles per species that biology / sand exchange asked to remove from the water
    /// but that the positivity-preserving implicit sinks could not supply (diagnostic; ~0 when
    /// uptake is not limited by availability).
    pub exchange_defect_mol: [f64; N_SPECIES],
    /// The same for the last step only, per species and cell (`sp * n_bulk + bulk_idx`, negative
    /// where more was removed than asked). Not saved.
    #[serde(skip)]
    pub last_shortfall_mol: Vec<f32>,
    /// Hydrogen sulfide that has left through the water surface so far (`mol`).
    pub cumulative_h2s_to_air_mol: f64,
    pub reaction_params: PoreReactionParams,
}

/// How often an hour the skimmer of a tank with held water brings all of it in balance with the air.
/// 600 L/h of air (a Deltec SC1455) can carry the CO2 of 600 / (0.028 mol/L/atm x 24.5 L atm/mol) = 870
/// L/h of seawater, about as much as goes through the sump of a tank of 300 L.
const SKIMMED_PER_H: f32 = 3.0;

/// Temperature (C) and salinity that a rock is taken to have been in when what it holds is first worked
/// out.
const PHOSPHATE_START: (f32, f32) = (25.0, 35.0);

impl HeldWater {
    /// Species and concentration (`mol/m^3`) of what is held.
    fn mol_m3(&self) -> [(usize, f32); 5] {
        [
            (SP_TA, self.alk_dkh / DKH_PER_MEQ_L),
            (SP_CA, self.ca_mg_l / molar_mass::CA),
            (SP_MG, self.mg_mg_l / molar_mass::MG),
            (SP_NO3, self.no3_mg_l / molar_mass::NO3),
            (SP_PO4, self.po4_mg_l / molar_mass::PO4),
        ]
    }
}

impl BulkChemState {
    /// The rocks were moved: their pores keep what is in them, and water that fills the place of one is
    /// like the rest. `fresh`: the state of a new tank with this rock; `was_open`: water in each cell
    /// before (0..1).
    pub(crate) fn rearranged(
        &mut self,
        fresh: Self,
        moves: &Moves,
        was_open: &[f32],
        flow: &FlowFieldCache,
    ) {
        let n = self.bulk_dims.len();
        for sp in self.conc.chunks_mut(n) {
            fill_opened(sp, was_open, &flow.bulk_fluid_frac);
        }
        for values in [&mut self.ph, &mut self.omega_arag, &mut self.co2_aq] {
            fill_opened(values, was_open, &flow.bulk_fluid_frac);
        }
        let before: HashMap<usize, usize> = (self.rock_patch_indices.iter().copied())
            .enumerate()
            .map(|(k, i)| (i, k))
            .collect();
        let (mut conc, mut guilds) = (fresh.rock_conc, fresh.rock_guilds);
        let (c, g) = (N_ROCK_SHELLS * N_SPECIES, N_ROCK_SHELLS * N_GUILDS);
        let mut held = if self.rock_po4.is_empty() {
            Vec::new()
        } else {
            Self::rock_po4_settled(&conc)
        };
        for (k, &i) in fresh.rock_patch_indices.iter().enumerate() {
            let Some(&was) = moves.from[i].and_then(|i| before.get(&i)) else {
                continue;
            };
            conc[k * c..(k + 1) * c].copy_from_slice(&self.rock_conc[was * c..(was + 1) * c]);
            guilds[k * g..(k + 1) * g].copy_from_slice(&self.rock_guilds[was * g..(was + 1) * g]);
            if !held.is_empty() {
                let n = N_ROCK_SHELLS;
                held[k * n..(k + 1) * n].copy_from_slice(&self.rock_po4[was * n..(was + 1) * n]);
            }
        }
        self.rock_patch_indices = fresh.rock_patch_indices;
        self.rock_bulk_indices = fresh.rock_bulk_indices;
        self.rock_areas = fresh.rock_areas;
        self.rock_depths = fresh.rock_depths;
        self.rock_conc = conc;
        self.rock_guilds = guilds;
        self.rock_po4 = held;
    }

    /// Phosphate held by rock that has long been in the water of its pores, `rock_conc`.
    fn rock_po4_settled(rock_conc: &[f32]) -> Vec<f32> {
        let grains = PhosphateOnGrains::new(ROCK_POROSITY);
        (rock_conc.chunks_exact(N_SPECIES))
            .map(|c| {
                let water = solve_carbonate_system(
                    c[SP_DIC],
                    c[SP_TA],
                    c[SP_CA],
                    PHOSPHATE_START.0,
                    PHOSPHATE_START.1,
                );
                grains.settled(c[SP_PO4], water.ph)
            })
            .collect()
    }

    /// Sand has moved, so that other cells hold water now: all solutes stay in the tank. `was_open`:
    /// water in each cell before (0..1).
    pub(crate) fn sand_moved(
        &mut self,
        baked: &BakedAquascape,
        was_open: &[f32],
        flow: &FlowFieldCache,
    ) {
        let n = self.bulk_dims.len();
        let open = &flow.bulk_fluid_frac;
        for sp in self.conc.chunks_mut(n) {
            let held = |c: &[f32], open: &[f32]| -> f64 {
                c.iter().zip(open).map(|(c, f)| *c as f64 * *f as f64).sum()
            };
            let before = held(sp, was_open);
            fill_opened(sp, was_open, open);
            let after = held(sp, open);
            if after > 0.0 {
                let share = before / after;
                sp.iter_mut().for_each(|c| *c = (*c as f64 * share) as f32);
            }
        }
        for values in [&mut self.ph, &mut self.omega_arag, &mut self.co2_aq] {
            fill_opened(values, was_open, open);
        }
        for (cell, i) in self
            .rock_bulk_indices
            .iter_mut()
            .zip(&self.rock_patch_indices)
        {
            *cell = baked.patches.bulk_cell_idx[*i] as usize;
        }
    }

    pub fn new(baked: &BakedAquascape, cfg: &TankConfig) -> Self {
        let dims = baked.bulk_dims;
        let n_bulk = dims.len();
        let mut conc = vec![0.0_f32; N_SPECIES * n_bulk];
        for s in 0..N_SPECIES {
            let base = INDO_PACIFIC_BASELINE[s];
            for i in 0..n_bulk {
                conc[s * n_bulk + i] = base;
            }
        }
        let carb0 = solve_carbonate_system(
            INDO_PACIFIC_BASELINE[SP_DIC],
            INDO_PACIFIC_BASELINE[SP_TA],
            INDO_PACIFIC_BASELINE[SP_CA],
            cfg.thermal.target_temp_c,
            cfg.thermal.initial_salinity_ppt,
        );

        // Collect porous live-rock patches for 4-shell internal biofiltration
        let mut rock_patch_indices = Vec::new();
        let mut rock_bulk_indices = Vec::new();
        let mut rock_areas = Vec::new();
        let mut rock_depths = Vec::new();
        for i in 0..baked.patches.len() {
            if PatchMaterial::from_u8(baked.patches.material[i]) == PatchMaterial::LiveRock
                && baked.patches.rock_depth_m[i] >= LEAST_ROCK_M
            {
                rock_patch_indices.push(i);
                rock_bulk_indices.push(baked.patches.bulk_cell_idx[i] as usize);
                rock_areas.push(baked.patches.area_m2[i]);
                rock_depths.push(baked.patches.rock_depth_m[i]);
            }
        }
        let n_rock = rock_patch_indices.len();
        let mut rock_conc = vec![0.0_f32; n_rock * N_ROCK_SHELLS * N_SPECIES];
        let mut rock_guilds = vec![0.0_f32; n_rock * N_ROCK_SHELLS * N_GUILDS];
        for ri in 0..n_rock {
            for sh in 0..N_ROCK_SHELLS {
                let c_off = (ri * N_ROCK_SHELLS + sh) * N_SPECIES;
                rock_conc[c_off..c_off + N_SPECIES].copy_from_slice(&INDO_PACIFIC_BASELINE);
                let g_off = (ri * N_ROCK_SHELLS + sh) * N_GUILDS;
                // Live rock brings healthy starter nitrifier & heterotroph biofilm
                rock_guilds[g_off + GUILD_AERO] = ROCK_DECOMPOSERS;
                rock_guilds[g_off + GUILD_AOB] = ROCK_NITRIFIERS[0];
                rock_guilds[g_off + GUILD_NOB] = ROCK_NITRIFIERS[1];
                rock_guilds[g_off + GUILD_DENIT] = ROCK_DENITRIFIERS;
                for g in &mut rock_guilds[g_off..g_off + N_GUILDS] {
                    *g *= cfg.start.rock_bacteria;
                }
            }
        }

        Self {
            bulk_dims: dims,
            conc,
            ph: vec![carb0.ph; n_bulk],
            omega_arag: vec![carb0.omega_arag; n_bulk],
            air_slowed: 0.0,
            solver_left: 0.0,
            co2_aq: vec![carb0.co2_mol_m3; n_bulk],
            rock_patch_indices,
            rock_bulk_indices,
            rock_areas,
            rock_depths,
            rock_conc,
            rock_guilds,
            rock_po4: Vec::new(),
            input_cfg: BiogeochemInputConfig {
                // What rots on fresh rock is there to see, as detritus
                curing_tan_mol_per_day: if cfg.start.die_off_g > 0.0 {
                    0.0
                } else {
                    BiogeochemInputConfig::default().curing_tan_mol_per_day
                },
                ..Default::default()
            },
            exchange_defect_mol: [0.0; N_SPECIES],
            last_shortfall_mol: Vec::new(),
            cumulative_h2s_to_air_mol: 0.0,
            reaction_params: PoreReactionParams::default(),
        }
    }

    /// Mean share of a mature population that each guild has reached in the rock, in its outermost
    /// shell only if `skin`.
    pub fn mean_bacteria(&self, skin: bool) -> [f32; N_GUILDS] {
        let shells = if skin { 1 } else { N_ROCK_SHELLS };
        let mut sum = [0.0_f64; N_GUILDS];
        let mut weight = 0.0_f64;
        for (rock, &area) in
            (self.rock_guilds.chunks_exact(N_ROCK_SHELLS * N_GUILDS)).zip(&self.rock_areas)
        {
            for shell in rock.chunks_exact(N_GUILDS).take(shells) {
                weight += area as f64;
                for (s, &g) in sum.iter_mut().zip(shell) {
                    *s += (g * area) as f64;
                }
            }
        }
        sum.map(|s| (s / weight.max(1e-12)) as f32)
    }

    /// `NH3` (mg/L) in a water cell: the form of ammonia that poisons.
    pub fn nh3_mg_l(&self, cell: usize, temp_c: f32) -> f32 {
        let n = self.bulk_dims.len();
        self.conc[SP_TAN * n + cell].max(0.0)
            * nh3_fraction(self.ph[cell], temp_c)
            * molar_mass::NH3
    }

    /// Mean concentrations (mol/m^3) in the open water.
    pub(crate) fn mean_water(&self, flow: &FlowFieldCache) -> [f32; N_SPECIES] {
        let n = self.bulk_dims.len();
        let open = |i: &usize| flow.bulk_fluid_frac[*i] > MIN_FLUID_FRAC;
        let all: f32 = (0..n).filter(open).map(|i| flow.bulk_fluid_frac[i]).sum();
        std::array::from_fn(|sp| {
            let here = |i: usize| self.conc[sp * n + i] * flow.bulk_fluid_frac[i];
            (0..n).filter(open).map(here).sum::<f32>() / all.max(1e-9)
        })
    }

    /// Total moles of species `sp` held in open bulk water plus the live-rock pore shells.
    pub fn total_mol(&self, flow: &FlowFieldCache, sp: usize) -> f64 {
        let n = self.bulk_dims.len();
        let cell_vol = (self.bulk_dims.dx as f64).powi(3);
        let mut total = 0.0_f64;
        for i in 0..n {
            let ff = flow.bulk_fluid_frac[i];
            if ff > MIN_FLUID_FRAC {
                total += self.conc[sp * n + i] as f64 * ff as f64 * cell_vol;
            }
        }
        for ri in 0..self.rock_patch_indices.len() {
            let dr = pore_depth_m(self.rock_depths[ri]) / N_ROCK_SHELLS as f32;
            let v = (self.rock_areas[ri] * dr * ROCK_POROSITY) as f64;
            for sh in 0..N_ROCK_SHELLS {
                total += self.rock_conc[(ri * N_ROCK_SHELLS + sh) * N_SPECIES + sp] as f64 * v;
            }
        }
        total
    }

    #[inline]
    pub fn species_slice(&self, sp: usize) -> &[f32] {
        let n = self.bulk_dims.len();
        &self.conc[sp * n..(sp + 1) * n]
    }

    /// Advance 11-species bulk water transport, gas exchange, live-rock 1D pore shells,
    /// and apply external source/sink fluxes (from Jaubert sand bed & CCA biology).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        flow: &FlowFieldCache,
        darcy: &DarcyFlowCache,
        sand: &mut SandBedChemState,
        bed: &JaubertBedConfig,
        baked: &BakedAquascape,
        bulk_temp_c: &[f32],
        salinity_ppt: f32,
        sim_time_s: f64,
        external_flux_mol: &[f32], // [N_SPECIES * n_bulk], mol added over `dt_s`
        dt_s: f32,
    ) {
        let dims = self.bulk_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let n_bulk = dims.len();
        let dx = dims.dx;
        let cell_vol = dx * dx * dx;

        // 1. Live-rock 4-shell radial diffusion & redox biofiltration (parallel across rock patches)
        let n_rock = self.rock_patch_indices.len();
        let rock_porosity = ROCK_POROSITY;
        let rock_params = PoreReactionParams {
            v_aero_max: self.reaction_params.v_aero_max * ROCK_BREATHING,
            v_aob_max: self.reaction_params.v_aob_max * ROCK_NITRIFICATION,
            v_nob_max: self.reaction_params.v_nob_max * ROCK_NITRIFICATION,
            v_denit_max: self.reaction_params.v_denit_max * ROCK_DENITRIFICATION,
            v_srb_max: self.reaction_params.v_srb_max * ROCK_SULFATE_REDUCTION,
            k_arag_diss: self.reaction_params.k_arag_diss * ROCK_DISSOLUTION,
            ..self.reaction_params
        };

        if self.rock_po4.len() != n_rock * N_ROCK_SHELLS {
            self.rock_po4 = Self::rock_po4_settled(&self.rock_conc);
        }
        let grains = PhosphateOnGrains::new(ROCK_POROSITY);
        let mut rock_bulk_flux = vec![0.0_f32; N_SPECIES * n_bulk];
        // Update live-rock shells (fast, ~6k rock patches * 4 shells -> ~1.5 ms)
        let patch_fluxes: Vec<(usize, [f32; N_SPECIES])> = self
            .rock_conc
            .par_chunks_mut(N_ROCK_SHELLS * N_SPECIES)
            .zip(self.rock_guilds.par_chunks_mut(N_ROCK_SHELLS * N_GUILDS))
            .zip(self.rock_po4.par_chunks_mut(N_ROCK_SHELLS))
            .enumerate()
            .map(|(ri, ((rc, rg), held))| {
                let p_idx = self.rock_patch_indices[ri];
                let b_idx = self.rock_bulk_indices[ri];
                let area = self.rock_areas[ri];
                let depth = pore_depth_m(self.rock_depths[ri]);
                let dr = depth / N_ROCK_SHELLS as f32;
                let dbl = flow.patch_dbl_thickness_m[p_idx].max(THINNEST_DBL_M);
                let temp = bulk_temp_c[b_idx];

                let mut flux_to_water = [0.0_f32; N_SPECIES];

                let shell_pore_vol = area * dr * rock_porosity;

                // The outermost pores use up in minutes what diffuses in, so exchange and reactions take
                // turns at a step much shorter than the hour of the rest
                let steps = (dt_s / ROCK_STEP_S).ceil().max(1.0);
                let step_s = dt_s / steps;
                for _ in 0..steps as usize {
                    // Implicit 4-shell radial diffusion per species (coupled to bulk water through DBL)
                    for sp in 0..N_SPECIES {
                        let c_w = self.conc[sp * n_bulk + b_idx].max(0.0);
                        let k_dbl = (DBL_DIFFUSIVITY / dbl).min(FASTEST_EXCHANGE_M_S);
                        let k_int = ROCK_DIFFUSIVITY / (dr * dr);

                        let mut mass_before = 0.0_f32;
                        let mut a = [0.0_f32; N_ROCK_SHELLS];
                        let mut b = [1.0_f32; N_ROCK_SHELLS];
                        let mut c = [0.0_f32; N_ROCK_SHELLS];
                        let mut r = [0.0_f32; N_ROCK_SHELLS];
                        for sh in 0..N_ROCK_SHELLS {
                            let c_old = rc[sh * N_SPECIES + sp];
                            mass_before += c_old;
                            r[sh] = c_old;
                            if sh == 0 {
                                let c_ext = (k_dbl / (dr * rock_porosity)) * step_s;
                                b[0] += c_ext;
                                r[0] += c_ext * c_w;
                            } else {
                                let c_up = k_int * step_s;
                                a[sh] -= c_up;
                                b[sh] += c_up;
                            }
                            if sh + 1 < N_ROCK_SHELLS {
                                let c_dn = k_int * step_s;
                                c[sh] -= c_dn;
                                b[sh] += c_dn;
                            }
                        }
                        // 4-node Thomas solve
                        for sh in 1..N_ROCK_SHELLS {
                            let m = a[sh] / b[sh - 1].max(1e-12);
                            b[sh] -= m * c[sh - 1];
                            r[sh] -= m * r[sh - 1];
                        }
                        let mut next =
                            (r[N_ROCK_SHELLS - 1] / b[N_ROCK_SHELLS - 1].max(1e-12)).max(0.0);
                        rc[(N_ROCK_SHELLS - 1) * N_SPECIES + sp] = next;
                        let mut mass_after = next;
                        for sh in (0..N_ROCK_SHELLS - 1).rev() {
                            let v = ((r[sh] - c[sh] * next) / b[sh].max(1e-12)).max(0.0);
                            rc[sh * N_SPECIES + sp] = v;
                            mass_after += v;
                            next = v;
                        }
                        // Exact conservative exchange with bulk water (unconditionally bounded for any step_s!)
                        flux_to_water[sp] += (mass_before - mass_after) * shell_pore_vol;
                    }

                    // Local redox reactions in each of the 4 concentric shells
                    for sh in 0..N_ROCK_SHELLS {
                        let mut c_arr = [0.0_f32; N_SPECIES];
                        let mut g_arr = [0.0_f32; N_GUILDS];
                        c_arr.copy_from_slice(&rc[sh * N_SPECIES..(sh + 1) * N_SPECIES]);
                        g_arr.copy_from_slice(&rg[sh * N_GUILDS..(sh + 1) * N_GUILDS]);
                        let carb = step_pore_reactions_substepped(
                            &mut c_arr,
                            &mut g_arr,
                            temp,
                            salinity_ppt,
                            &rock_params,
                            step_s,
                        );
                        grains.exchange(&mut c_arr[SP_PO4], &mut held[sh], carb.ph, step_s);
                        rc[sh * N_SPECIES..(sh + 1) * N_SPECIES].copy_from_slice(&c_arr);
                        rg[sh * N_GUILDS..(sh + 1) * N_GUILDS].copy_from_slice(&g_arr);
                    }
                }

                (b_idx, flux_to_water)
            })
            .collect();

        for (b_idx, f_sp) in patch_fluxes {
            for sp in 0..N_SPECIES {
                rock_bulk_flux[sp * n_bulk + b_idx] += f_sp[sp];
            }
        }

        // 2. Build per-cell volumetric source/sink rates (`mol / m^3 / s`) for all 11 species
        let mut source_rates = vec![0.0_f32; N_SPECIES * n_bulk];

        // 2a. External fluxes (Jaubert sand bed + CCA + ecology) + live-rock pore fluxes.
        //     Gains are explicit sources. Losses become implicit first-order sinks
        //     (`k = loss / c_old`), so a cell can never be driven negative; the moles actually
        //     removed are then `k c_new dt`, and any difference from the requested loss is
        //     tallied in `exchange_defect_mol` instead of being silently created or destroyed.
        let mut sink_coeff = vec![0.0_f32; N_SPECIES * n_bulk]; // m^3/s
        for sp in 0..N_SPECIES {
            let off = sp * n_bulk;
            for i in 0..n_bulk {
                let ff = flow.bulk_fluid_frac[i];
                if ff <= MIN_FLUID_FRAC {
                    continue;
                }
                let vol = ff * cell_vol;
                let total_mol = external_flux_mol[off + i] + rock_bulk_flux[off + i];
                if total_mol >= 0.0 {
                    source_rates[off + i] += total_mol / (vol * dt_s);
                } else {
                    let c_old = self.conc[off + i].max(1e-12);
                    sink_coeff[off + i] = -total_mol / (c_old * dt_s);
                }
            }
        }

        // 2b. Startup live-rock curing & gentle ambient organic turnover distributed across open water
        let total_fluid_vol: f32 = flow
            .bulk_fluid_frac
            .iter()
            .filter(|&&ff| ff > MIN_FLUID_FRAC)
            .map(|&ff| ff * cell_vol)
            .sum::<f32>()
            .max(1e-4);
        let sim_days = (sim_time_s / SECONDS_PER_DAY as f64) as f32;
        let curing_decay = (-sim_days / CURING_DAYS).exp();
        let tan_rate_vol = (self.input_cfg.ambient_tan_mol_per_day
            + self.input_cfg.curing_tan_mol_per_day * curing_decay)
            / (SECONDS_PER_DAY * total_fluid_vol);
        let doc_rate_vol = (self.input_cfg.ambient_doc_mol_per_day
            * (1.0 + CURING_DOC * curing_decay))
            / (SECONDS_PER_DAY * total_fluid_vol);
        let po4_rate_vol =
            self.input_cfg.ambient_po4_mol_per_day / (SECONDS_PER_DAY * total_fluid_vol);

        for i in 0..n_bulk {
            if flow.bulk_fluid_frac[i] > MIN_FLUID_FRAC {
                source_rates[SP_TAN * n_bulk + i] += tan_rate_vol;
                source_rates[SP_DOC * n_bulk + i] += doc_rate_vol;
                source_rates[SP_PO4 * n_bulk + i] += po4_rate_vol;
                source_rates[SP_TA * n_bulk + i] += tan_rate_vol - po4_rate_vol;
                // Open-water abiotic/microbial sulfide oxidation if any H2S leaks out of sand
                let h2s = self.conc[SP_H2S * n_bulk + i];
                let o2 = self.conc[SP_O2 * n_bulk + i];
                if h2s > TRACE && o2 > TRACE {
                    let k_ox = h2s_open_water_oxidation(self.ph[i], bulk_temp_c[i], salinity_ppt);
                    let r_ox = (k_ox * h2s * o2)
                        .min(h2s * MOST_H2S_OXIDIZED / dt_s)
                        .min(o2 * MOST_O2_USED / dt_s);
                    source_rates[SP_H2S * n_bulk + i] -= r_ox;
                    source_rates[SP_O2 * n_bulk + i] -= O2_PER_H2S * r_ox;
                    source_rates[SP_TA * n_bulk + i] -= TA_PER_H2S_OXIDIZED * r_ox;
                }
                let food = (self.conc[SP_DOC * n_bulk + i] - UNEATABLE_DOC).max(0.0);
                let eaten = food * (1.0 - (-DOC_EATEN_PER_DAY * dt_s / SECONDS_PER_DAY).exp());
                let burnt = (eaten * monod(o2, K_O2_AERO)).min(o2.max(0.0) * MOST_O2_USED) / dt_s;
                source_rates[SP_DOC * n_bulk + i] -= burnt;
                source_rates[SP_O2 * n_bulk + i] -= burnt;
                source_rates[SP_DIC * n_bulk + i] += burnt;
            }
        }

        // 2c. Air-Water Gas Exchange (O2, CO2 & H2S) at top fluid layer driven by surface agitation
        //     All three are part of the implicit solve below: `air_out` is a first-order loss
        //     (`m^3/s`) and `air_in` a supply (`mol/s`) of the cells at the surface.
        let mut air_out = [(); 3].map(|_| vec![0.0_f64; n_bulk]);
        let mut air_in = [(); 3].map(|_| vec![0.0_f64; n_bulk]);
        const AIR_O2: usize = 0;
        const AIR_CO2: usize = 1;
        const AIR_H2S: usize = 2;
        let air_index = |sp: usize| match sp {
            SP_O2 => Some(AIR_O2),
            SP_DIC => Some(AIR_CO2),
            SP_H2S => Some(AIR_H2S),
            _ => None,
        };
        for iz in 0..nz {
            for ix in 0..nx {
                let idx = idx_3d(ix, ny - 1, iz, nx, ny);
                if flow.bulk_fluid_frac[idx] <= OPEN_WATER_FRAC {
                    continue;
                }
                let agit = flow.surface_agitation_ms[idx_2d(ix, iz, nx)];
                let [slowest, fastest] = PISTON_LIMITS_M_S;
                let clean = (PISTON_STILL_M_S + PISTON_PER_CURRENT * agit).clamp(slowest, fastest);
                let k_l_o2 = clean * (1.0 - self.air_slowed);
                let per_s = |ratio: f32| (k_l_o2 * ratio * dx * dx) as f64;
                let t_s = bulk_temp_c[idx];

                air_out[AIR_O2][idx] = per_s(1.0);
                air_in[AIR_O2][idx] = per_s(1.0) * o2_saturation_mol_m3(t_s, salinity_ppt) as f64;

                // CO2 moves DIC at constant alkalinity. Most of it reacts to bicarbonate, so the
                // CO2 left in the water changes by only a tenth of what the DIC does.
                let c = |sp: usize| self.conc[sp * n_bulk + idx];
                let per_dic = co2_per_dic(c(SP_DIC), c(SP_TA), c(SP_CA), t_s, salinity_ppt) as f64;
                let co2_eq =
                    co2_equilibrium_mol_m3(t_s, salinity_ppt, self.input_cfg.room_pco2_uatm);
                let k_co2 = per_s(PISTON_CO2);
                air_out[AIR_CO2][idx] = k_co2 * per_dic;
                air_in[AIR_CO2][idx] =
                    k_co2 * ((co2_eq - self.co2_aq[idx]) as f64 + per_dic * c(SP_DIC) as f64);

                // Only molecular H2S can leave, not HS-. Room air holds none, and it is soluble
                // enough only for the water side to limit the flux.
                air_out[AIR_H2S][idx] = per_s(PISTON_H2S)
                    * h2s_gas_fraction(self.ph[idx], bulk_temp_c[idx], salinity_ppt) as f64;
            }
        }

        // 3. Unconditionally stable implicit 3D advection-diffusion across all 11 species in parallel!
        let diffusivity: Vec<f32> = flow
            .bulk_nu_turb
            .iter()
            .map(|&nt| STILL_WATER_DIFFUSIVITY + nt / TURBULENT_PRANDTL)
            .collect();

        // Worms swap porewater for tank water through their burrows
        for (i, &q) in sand.burrow_flow.iter().enumerate() {
            let b = darcy.top_bulk_idx[i % sand.dims.columns()];
            let ff = flow.bulk_fluid_frac[b];
            if q <= 0.0 || ff <= MIN_FLUID_FRAC {
                continue;
            }
            let v_sand = sand.layer_pore_volume(bed, i / sand.dims.columns());
            let v_water = ff * cell_vol;
            let both = v_sand * v_water / (v_sand + v_water);
            let swapped = both * (1.0 - (-q * dt_s / both).exp());
            for sp in 0..N_SPECIES {
                let (w, p) = (sp * n_bulk + b, sp * sand.dims.len() + i);
                let mol = swapped * (self.conc[w] - sand.conc[p]);
                self.conc[w] -= mol / v_water;
                sand.conc[p] += mol / v_sand;
            }
        }

        // 3b. Coupled implicit transport of the water column AND the sand bed / plenum porewater.
        //     One M-matrix per species: bulk advection-diffusion on the bed-coupled circulation,
        //     Darcy advection + vertical dispersion in the sand, and the exchange through every
        //     open sand surface (water drawn down, porewater returned, diffusive pumping). Solving
        //     both domains together keeps the exchange exactly conservative and positive at any dt.
        let flux = flow.chem_face_fluxes();
        let sd = sand.dims;
        let snx = sd.nx as usize;
        let snz = sd.nz as usize;
        let n_layers = sd.total_layers();
        let n_sand = sd.len();
        let n_tot = n_bulk + n_sand;
        let mixing = sand.porewater_mixing(baked, bed, darcy, &flow.bed_shear_pa);

        let mut vol = vec![0.0_f64; n_tot]; // 0 = closed cell (identity row)
        let mut m = CoupledMatrix::new(n_tot);

        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    let i = idx_3d(ix, iy, iz, nx, ny);
                    let ff = flow.bulk_fluid_frac[i];
                    if ff <= MIN_FLUID_FRAC {
                        continue;
                    }
                    vol[i] = (ff * cell_vol) as f64;
                    for_each_face(
                        ix,
                        iy,
                        iz,
                        &dims,
                        &flow.bulk_fluid_frac,
                        &flux,
                        &diffusivity,
                        |nb, q, g| {
                            // Each face is visited from both sides, so add only this row's terms
                            m.diag[i] += q.max(0.0) + g;
                            m.push(i, nb, (-q).max(0.0) + g);
                        },
                    );
                }
            }
        }
        // Sand interior: upwind Darcy advection on face discharges + vertical dispersion
        for k in 0..n_layers {
            let v_pore = sand.layer_pore_volume(bed, k) as f64;
            for iz in 0..snz {
                for ix in 0..snx {
                    let s_loc = idx_sand(ix, k, iz, snx, snz);
                    let si = n_bulk + s_loc;
                    vol[si] = v_pore;
                    if ix + 1 < snx {
                        let sj = n_bulk + idx_sand(ix + 1, k, iz, snx, snz);
                        m.flow(si, sj, darcy.q_x[s_loc] as f64);
                    }
                    if iz + 1 < snz {
                        let sj = n_bulk + idx_sand(ix, k, iz + 1, snx, snz);
                        m.flow(si, sj, darcy.q_z[s_loc] as f64);
                    }
                    if k + 1 < n_layers {
                        let sj = n_bulk + idx_sand(ix, k + 1, iz, snx, snz);
                        m.flow(si, sj, darcy.q_up[s_loc] as f64);
                    } else {
                        // Exchange with the water cell above this sand column
                        let col = idx_2d(ix, iz, snx);
                        let bi = darcy.top_bulk_idx[col];
                        if vol[bi] == 0.0 {
                            continue;
                        }
                        m.flow(si, bi, darcy.q_top[col] as f64);
                    }
                }
            }
        }
        // Mixing and molecular diffusion through the porewater, for one solute
        let diffuse = |m: &mut CoupledMatrix, d_mol: f32| {
            for k in 0..n_layers {
                for iz in 0..snz {
                    for ix in 0..snx {
                        let i = idx_sand(ix, k, iz, snx, snz);
                        if ix + 1 < snx {
                            let j = idx_sand(ix + 1, k, iz, snx, snz);
                            m.conduct(n_bulk + i, n_bulk + j, mixing.side(k, i, j, d_mol));
                        }
                        if iz + 1 < snz {
                            let j = idx_sand(ix, k, iz + 1, snx, snz);
                            m.conduct(n_bulk + i, n_bulk + j, mixing.side(k, i, j, d_mol));
                        }
                        if k + 1 < n_layers {
                            let j = idx_sand(ix, k + 1, iz, snx, snz);
                            m.conduct(n_bulk + i, n_bulk + j, mixing.up(k, i, j, d_mol));
                            continue;
                        }
                        let col = idx_2d(ix, iz, snx);
                        let (bi, open) = (darcy.top_bulk_idx[col], baked.sand_open_fraction[col]);
                        if vol[bi] > 0.0 && open > 0.05 {
                            m.conduct(n_bulk + i, bi, mixing.top(k, i, open, d_mol));
                        }
                    }
                }
            }
        };

        let mut next_conc = self.conc.clone();
        let mut next_sand = sand.conc.clone();
        struct Transport {
            m: CoupledMatrix,
            rhs: Vec<f64>,
            x: Vec<f64>,
        }
        let mut transport: Vec<Transport> = (0..N_SPECIES)
            .into_par_iter()
            .map(|sp| {
                let off = sp * n_bulk;
                let mut m = m.clone();
                diffuse(&mut m, D_MOL[sp]);
                let mut rhs = vec![0.0_f64; n_tot];
                let mut x = vec![0.0_f64; n_tot];
                for i in 0..n_tot {
                    if vol[i] == 0.0 {
                        m.diag[i] = 1.0;
                        continue;
                    }
                    let (c_old, s_rate, sink) = if i < n_bulk {
                        (
                            self.conc[off + i] as f64,
                            source_rates[off + i] as f64,
                            sink_coeff[off + i] as f64,
                        )
                    } else {
                        (sand.conc[sp * n_sand + (i - n_bulk)] as f64, 0.0, 0.0)
                    };
                    m.diag[i] = vol[i] / dt_s as f64 + m.diag[i] + sink;
                    rhs[i] = vol[i] * (c_old / dt_s as f64 + s_rate);
                    if let (Some(gas), true) = (air_index(sp), i < n_bulk) {
                        m.diag[i] += air_out[gas][i];
                        rhs[i] += air_in[gas][i];
                    }
                    x[i] = c_old;
                }
                Transport { m, rhs, x }
            })
            .collect();
        // Blocks of the solver's coarse level: those of the water, and columns of sand
        let mut blocks = grid_blocks(&dims);
        let of_water = blocks.iter().max().map_or(0, |&b| b + 1);
        let columns = grid_blocks(&GridDims3D::new(sd.nx, 1, sd.nz, dx, dims.origin));
        for _ in 0..n_layers {
            blocks.extend(columns.iter().map(|b| of_water + b));
        }
        self.solver_left = transport
            .par_chunks_mut(SYSTEMS_AT_ONCE)
            .map(|group| {
                let mut systems: Vec<SparseSystem> = group
                    .iter_mut()
                    .map(|t| SparseSystem {
                        diag: &t.m.diag,
                        off_idx: &t.m.off_idx,
                        off_val: &t.m.off_val,
                        blocks: &blocks,
                        rhs: &t.rhs,
                        x: &mut t.x,
                    })
                    .collect();
                solve_sparse_m_matrices(&mut systems, IMPLICIT_MAX_SWEEPS, IMPLICIT_TOL)
            })
            .reduce(|| 0.0, f64::max);
        // No solution is negative, but what is left of the residual can make a zero slightly so
        for c in transport.iter_mut().flat_map(|t| &mut t.x) {
            *c = c.max(0.0);
        }
        // Requested minus actual removal by the first-order sinks
        let results: Vec<(Vec<f64>, f64, Vec<f32>)> = transport
            .into_iter()
            .enumerate()
            .map(|(sp, Transport { x, .. })| {
                let off = sp * n_bulk;
                let mut defect = 0.0_f64;
                let mut shortfall = vec![0.0_f32; n_bulk];
                for i in 0..n_bulk {
                    let sink = sink_coeff[off + i];
                    if sink > 0.0 {
                        let requested =
                            -(external_flux_mol[off + i] + rock_bulk_flux[off + i]) as f64;
                        let short = requested - sink as f64 * x[i] * dt_s as f64;
                        shortfall[i] = short as f32;
                        defect += short;
                    }
                }
                (x, defect, shortfall)
            })
            .collect();
        self.last_shortfall_mol.clear();
        for (sp, (x, defect, shortfall)) in results.into_iter().enumerate() {
            self.last_shortfall_mol.extend(shortfall);
            for i in 0..n_bulk {
                if vol[i] > 0.0 {
                    next_conc[sp * n_bulk + i] = x[i] as f32;
                }
            }
            for s_loc in 0..n_sand {
                next_sand[sp * n_sand + s_loc] = x[n_bulk + s_loc] as f32;
            }
            self.exchange_defect_mol[sp] += defect;
        }
        sand.conc = next_sand;
        self.conc = next_conc;
        for (g, c) in air_out[AIR_H2S].iter().zip(&self.conc[SP_H2S * n_bulk..]) {
            self.cumulative_h2s_to_air_mol += g * *c as f64 * dt_s as f64;
        }

        // 4. Recompute derived carbonate equilibrium (pH, Omega_arag, CO2*) across open water cells
        let ph_omega_co2: Vec<(f32, f32, f32)> = (0..n_bulk)
            .into_par_iter()
            .map(|i| {
                if flow.bulk_fluid_frac[i] <= MIN_FLUID_FRAC {
                    return (self.ph[i], self.omega_arag[i], self.co2_aq[i]);
                }
                let c = solve_carbonate_system(
                    self.conc[SP_DIC * n_bulk + i],
                    self.conc[SP_TA * n_bulk + i],
                    self.conc[SP_CA * n_bulk + i],
                    bulk_temp_c[i],
                    salinity_ppt,
                );
                (c.ph, c.omega_arag, c.co2_mol_m3)
            })
            .collect();

        for (i, (ph, om, co2)) in ph_omega_co2.into_iter().enumerate() {
            self.ph[i] = ph;
            self.omega_arag[i] = om;
            self.co2_aq[i] = co2;
        }
        let _ = n_rock;
    }

    /// Bring the open water to the values of `held`, the same everywhere, and dissolved organics,
    /// ammonia and nitrite to no more than in reef water. In `dt_s` the skimmer brings oxygen and CO2
    /// closer to those of the air. Returns what had to be put in for that (`mol`, negative: taken out).
    pub fn hold(
        &mut self,
        held: &HeldWater,
        flow: &FlowFieldCache,
        [temp_c, salinity_ppt]: [f32; 2],
        dt_s: f32,
    ) -> [f64; N_SPECIES] {
        let n = self.bulk_dims.len();
        let cell = self.bulk_dims.dx.powi(3) as f64;
        let water: f64 = flow.bulk_fluid_frac.iter().map(|&f| f as f64).sum();
        let mean = |conc: &[f32]| -> f64 {
            let mol = conc.iter().zip(&flow.bulk_fluid_frac);
            mol.map(|(&c, &f)| c as f64 * f as f64).sum::<f64>() / water.max(1e-9)
        };
        let mut put_in = [0.0; N_SPECIES];
        let mut add = |sp: usize, by: f64, all: &mut [f32]| {
            for c in &mut all[sp * n..(sp + 1) * n] {
                *c = (*c + by as f32).max(0.0);
            }
            put_in[sp] += by * water * cell;
        };
        for (sp, target) in held.mol_m3() {
            let by = target as f64 - mean(&self.conc[sp * n..(sp + 1) * n]);
            add(sp, by, &mut self.conc);
            if sp == SP_TA {
                // Dosed as bicarbonate
                add(SP_DIC, by, &mut self.conc);
            }
        }
        for sp in [SP_DOC, SP_TAN, SP_NO2] {
            let over = mean(&self.conc[sp * n..(sp + 1) * n]) - INDO_PACIFIC_BASELINE[sp] as f64;
            if over > 0.0 {
                add(sp, -over, &mut self.conc);
            }
        }

        let passes = SKIMMED_PER_H as f64 * dt_s as f64 / SECONDS_PER_HOUR as f64;
        for (sum, mol) in put_in
            .iter_mut()
            .zip(self.air(flow, [temp_c, salinity_ppt], passes))
        {
            *sum += mol;
        }
        put_in
    }

    /// Volume of the open water (`m^3`), and what it holds of `sp` (`mol`).
    pub(crate) fn open_water(&self, flow: &FlowFieldCache, sp: usize) -> (f64, f64) {
        let n = self.bulk_dims.len();
        let cell = self.bulk_dims.dx.powi(3) as f64;
        let conc = &self.conc[sp * n..(sp + 1) * n];
        let (mut water, mut mol) = (0.0, 0.0);
        for (&c, &f) in conc.iter().zip(&flow.bulk_fluid_frac) {
            water += f as f64;
            mol += c as f64 * f as f64;
        }
        (water * cell, mol * cell)
    }

    pub(crate) fn scale_open_water(&mut self, sp: usize, by: f64) {
        let n = self.bulk_dims.len();
        for c in &mut self.conc[sp * n..(sp + 1) * n] {
            *c *= by as f32;
        }
    }

    /// Add `by` (`mol/m^3`) of `sp` to the open water, everywhere alike.
    pub(crate) fn add(&mut self, sp: usize, by: f64) {
        let n = self.bulk_dims.len();
        for c in &mut self.conc[sp * n..(sp + 1) * n] {
            *c += by as f32;
        }
    }

    /// Put `water` in place of `share` of the open water, everywhere alike. Returns what that brought in
    /// less what it took out (`mol`).
    pub(crate) fn dilute(
        &mut self,
        flow: &FlowFieldCache,
        water: [f32; N_SPECIES],
        share: f32,
    ) -> [f64; N_SPECIES] {
        let n = self.bulk_dims.len();
        std::array::from_fn(|sp| {
            let before = self.open_water(flow, sp).1;
            for c in &mut self.conc[sp * n..(sp + 1) * n] {
                *c += share * (water[sp] - *c);
            }
            self.open_water(flow, sp).1 - before
        })
    }

    /// Bring oxygen and CO2 of the open water closer to those of the air, as when all of it passes a
    /// skimmer `passes` times. Returns what got into the water (`mol`).
    pub(crate) fn air(
        &mut self,
        flow: &FlowFieldCache,
        [temp_c, salinity_ppt]: [f32; 2],
        passes: f64,
    ) -> [f64; N_SPECIES] {
        let mut put_in = [0.0; N_SPECIES];
        let mean = |chem: &Self, sp: usize| {
            let (water, mol) = chem.open_water(flow, sp);
            mol / water.max(1e-9)
        };
        let o2 = o2_saturation_mol_m3(temp_c, salinity_ppt) as f64 - mean(self, SP_O2);
        // CO2 moves DIC, most of which reacts to bicarbonate, as at the surface of the tank
        let [dic, ta, ca] = [SP_DIC, SP_TA, SP_CA].map(|sp| mean(self, sp) as f32);
        let co2_eq = co2_equilibrium_mol_m3(temp_c, salinity_ppt, self.input_cfg.room_pco2_uatm);
        let co2 = solve_carbonate_system(dic, ta, ca, temp_c, salinity_ppt).co2_mol_m3;
        let per_dic = co2_per_dic(dic, ta, ca, temp_c, salinity_ppt) as f64;
        let dic = (co2_eq - co2) as f64 * passes / (1.0 + passes * per_dic);
        let (n, water) = (self.bulk_dims.len(), self.open_water(flow, SP_O2).0);
        for (sp, by) in [(SP_O2, o2 * passes / (1.0 + passes)), (SP_DIC, dic)] {
            for c in &mut self.conc[sp * n..(sp + 1) * n] {
                *c = (*c + by as f32).max(0.0);
            }
            put_in[sp] = by * water;
        }
        put_in
    }

    /// Compute volume-weighted mean open-water chemistry telemetry in familiar reef-keeping units.
    pub fn telemetry(
        &self,
        flow: &FlowFieldCache,
        sand_stats: (f32, f32, f32, f32, f32),
    ) -> BulkChemTelemetry {
        let n = self.bulk_dims.len();
        let mut sums = [0.0_f64; N_SPECIES];
        let mut ph_sum = 0.0_f64;
        let mut om_sum = 0.0_f64;
        let mut w_sum = 0.0_f64;

        for i in 0..n {
            let ff = flow.bulk_fluid_frac[i];
            if ff > OPEN_WATER_FRAC {
                let w = ff as f64;
                w_sum += w;
                ph_sum += self.ph[i] as f64 * w;
                om_sum += self.omega_arag[i] as f64 * w;
                for s in 0..N_SPECIES {
                    sums[s] += self.conc[s * n + i] as f64 * w;
                }
            }
        }
        let inv = 1.0 / w_sum.max(1e-6);
        let mean = |s: usize| (sums[s] * inv) as f32;

        BulkChemTelemetry {
            o2_mg_l: mean(SP_O2) * molar_mass::O2,
            ph: (ph_sum * inv) as f32,
            omega_arag: (om_sum * inv) as f32,
            ta_dkh: mean(SP_TA) * DKH_PER_MEQ_L,
            ca_mg_l: mean(SP_CA) * molar_mass::CA,
            mg_mg_l: mean(SP_MG) * molar_mass::MG,
            tan_mg_l: mean(SP_TAN) * molar_mass::N, // mg/L as N
            no2_mg_l: mean(SP_NO2) * molar_mass::NO2, // mg/L as NO2-
            no3_mg_l: mean(SP_NO3) * molar_mass::NO3, // mg/L as NO3-
            po4_mg_l: mean(SP_PO4) * molar_mass::PO4, // mg/L as PO4^3-
            doc_mg_l: mean(SP_DOC) * molar_mass::C,
            h2s_mg_l: mean(SP_H2S) * molar_mass::H2S,
            plenum_o2_mg_l: sand_stats.0 * molar_mass::O2,
            plenum_ph: sand_stats.1,
            plenum_no3_mg_l: sand_stats.2 * molar_mass::NO3,
            sand_max_h2s_mg_l: sand_stats.3 * molar_mass::H2S,
        }
    }
}
