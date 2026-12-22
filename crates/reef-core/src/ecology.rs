//! Phase 3: Feeding, Shear-Driven Detritus Dynamics, 3-Guild Lower Algae Succession,
//! Microfauna/Meiofauna Bioturbation, and Discrete Grazing Snails on the 2D Surface Patch Graph.

use reef_kernels::chem::{SP_DIC, SP_DOC, SP_H2S, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::{
    bioturbation_diffusivity_m2_s, detritus_resuspension_per_day, detritus_settling_factor,
    eval_patch_algae_rates, DetritusParams, ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF, N_ALGAE_TYPES,
};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::{idx_2d, idx_sand, PatchMaterial};
use reef_procgen::{BakedAquascape, JaubertBedConfig};

use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::config::{
    CleanupCrewConfig, FeedingConfig, GlassAlgaePolicy, LightFixtureConfig, PanePolicy,
};
use crate::flow::FlowFieldCache;
use crate::light::LightFieldCache;
use crate::percolation::SandBedChemState;

/// Fraction of settled sand-top detritus per day carried into the pores by interfacial pore-water
/// flow (particle filtration of permeable sand), at 2 mm grain size.
const BURIAL_FILTRATION_PER_DAY: f32 = 0.05;
/// Extra fraction per day worked into the sand by infauna and burrowing snails at full density.
const BURIAL_BIOTURBATION_PER_DAY: f32 = 0.20;
/// E-folding depth (m) of where buried organic matter ends up in the bed.
const BURIAL_DEPTH_M: f32 = 0.01;

/// Fraction of the detritus lying on rock that falls off per day and ends up in the sand below,
/// shaken loose by the flow and by grazers. An assumption: no measurement was found.
const ROCK_SHED_PER_DAY: f32 = 0.05;

/// Put `grams` of detritus into one sand column, spread over the sand layers with an exponential
/// depth profile. It then decays there slowly (`SandBedChemState::react`).
pub(crate) fn bury_detritus_in_sand(
    sand: &mut SandBedChemState,
    bed: &JaubertBedConfig,
    ix: usize,
    iz: usize,
    grams: f32,
) {
    let nx = sand.dims.nx as usize;
    let nz = sand.dims.nz as usize;
    let n_layers = sand.dims.total_layers();
    if grams <= 0.0 || n_layers < 2 || ix >= nx || iz >= nz {
        return;
    }
    let dy = (bed.sand_mean_depth_m / sand.dims.n_sand_layers as f32).max(0.003);
    let top_k = n_layers - 1;
    let weight = |k: usize| (-(((top_k - k) as f32 + 0.5) * dy) / BURIAL_DEPTH_M).exp();
    let w_sum: f32 = (1..n_layers).map(weight).sum();
    for k in 1..n_layers {
        sand.buried_detritus_g[idx_sand(ix, k, iz, nx, nz)] += grams * weight(k) / w_sum;
    }
}

/// Discrete clean-up crew snail species navigating the 2D `SurfacePatchGraph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SnailSpecies {
    /// Banded *Trochus* top-shell: rock & natural back-glass herbivore (grazes diatoms & green turf).
    Trochus,
    /// *Cerithium* / *Nassarius*-like sand snail: sand-bed detritivore & diatom grazer driving local bioturbation.
    Cerith,
}

/// Discrete macro-invertebrate grazer navigating CSR surface patch edges in 3D world space.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SnailAgent {
    pub id: u32,
    pub species: SnailSpecies,
    pub patch_idx: usize,
    pub target_patch_idx: usize,
    pub last_patch_idx: usize,
    /// Smooth interpolation `[0..1]` along the edge from `patch_idx` to `target_patch_idx`.
    pub edge_progress: f32,
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub heading: [f32; 3],
    pub shell_scale: f32,
    /// Metabolic energy reserve (`0..1`).
    pub energy: f32,
    /// Physiological vigor (`0..1`).
    pub health: f32,
    pub alive: bool,
    rng_state: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct EcologyTelemetry {
    pub daily_feed_grams: f32,
    pub suspended_detritus_mg: f32,
    pub mean_detritus_g_m2: f32,
    pub silicate_umol_l: f32,
    pub diatom_cover_pct: f32,
    pub turf_cover_pct: f32,
    pub cyano_cover_pct: f32,
    pub mean_pods_density: f32,
    pub mean_infauna_density: f32,
    pub mean_bioturbation_e9: f32,
    pub trochus_alive: usize,
    pub cerith_alive: usize,
    pub mean_snail_health: f32,
}

/// Complete Phase 3 ecological state coupled to Phase 1 flow/light and Phase 2 chemistry/CCA.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EcologyState {
    pub n_patches: usize,
    pub nx: usize,
    pub nz: usize,
    /// Suspended particulate organic matter in open water (`g` dry mass).
    pub suspended_detritus_g: f32,
    /// Dissolved reactive silicate (`umol/L`) governing diatom blooms.
    pub silicate_umol_l: f32,
    /// Settled benthic organic detritus per surface patch (`g/m^2`).
    pub detritus_g_m2: Vec<f32>,
    /// Flat SoA lower algae fractional cover (`algae_type * n_patches + patch_idx`, `0..1`).
    pub algae_cover: Vec<f32>,
    /// Cached sum of lower algae cover (`Diatom + Turf + Cyano`, `0..1`).
    pub algae_total: Vec<f32>,
    /// Optical shading index on underlying CCA (`0.20 * Diatom + 0.85 * Turf + 0.85 * Cyano`).
    /// Thin translucent diatom films barely shade CCA, whereas thick turf & cyano mats smother it.
    pub cca_shade_index: Vec<f32>,
    /// Epiphytic microfauna (copepods/amphipods) normalized density per patch (`0..1`).
    pub pods_density: Vec<f32>,
    /// Sand-bed meiofauna (polychaetes/nematodes/micro-crustaceans) per `(ix, iz)` column (`0..1`).
    pub infauna_density: Vec<f32>,
    /// Transient burrowing bioturbation impulse per `(ix, iz)` column from sand-patrolling snails.
    pub snail_stir: Vec<f32>,
    /// Discrete grazing snails crawling on the `SurfacePatchGraph`.
    pub snails: Vec<SnailAgent>,
    /// Precomputed open-surface walkability masks (prevents snails getting trapped under rocks).
    trochus_walkable: Vec<bool>,
    cerith_walkable: Vec<bool>,
    /// Geodesic max-decay olfactory scent fields along CSR edges pulling snails directly to algae/detritus.
    trochus_scent: Vec<f32>,
    cerith_scent: Vec<f32>,
    pub detritus_params: DetritusParams,
    pub cumulative_feed_g: f64,
    pub cumulative_grazed_m2: f64,
    next_snail_id: u32,
}

impl EcologyState {
    pub fn new(
        baked: &BakedAquascape,
        light: &LightFieldCache,
        glass_policy: GlassAlgaePolicy,
        feeding: FeedingConfig,
        crew: CleanupCrewConfig,
        seed: u64,
    ) -> Self {
        let n = baked.patches.len();
        let nx = baked.bulk_dims.nx as usize;
        let nz = baked.bulk_dims.nz as usize;

        let mut detritus_g_m2 = vec![0.0_f32; n];
        let mut algae_cover = vec![0.0_f32; N_ALGAE_TYPES * n];
        let mut algae_total = vec![0.0_f32; n];
        let mut pods_density = vec![0.0_f32; n];
        let (trochus_walkable, cerith_walkable) = walkable_masks(baked);

        for i in 0..n {
            let mat = PatchMaterial::from_u8(baked.patches.material[i]);

            let h = hash_u32((i as u32).wrapping_mul(1_664_525) ^ (seed as u32).wrapping_add(73));
            let r = (h & 0xffff) as f32 / 65535.0;
            match mat {
                PatchMaterial::LiveRock => {
                    // Live rock brings starter dormant algal spores, trace biofilm, and cryptic pods
                    detritus_g_m2[i] = 0.08 + 0.12 * r;
                    pods_density[i] = 0.14 + 0.12 * r;
                    if r < 0.08 {
                        algae_cover[ALGAE_DIATOM * n + i] = 0.015;
                        algae_total[i] += 0.015;
                    }
                    if r > 0.94 {
                        algae_cover[ALGAE_TURF * n + i] = 0.010;
                        algae_total[i] += 0.010;
                    }
                }
                PatchMaterial::SandTop => {
                    detritus_g_m2[i] = 0.05 + 0.08 * r;
                    pods_density[i] = 0.06 + 0.05 * r;
                    if r < 0.06 {
                        algae_cover[ALGAE_DIATOM * n + i] = 0.015;
                        algae_total[i] += 0.015;
                    }
                }
                _ => {}
            }
        }

        // Seed modest starter live-sand meiofauna in open sand columns
        let mut infauna_density = vec![0.0_f32; nx * nz];
        for col in 0..(nx * nz) {
            if baked.sand_open_fraction[col] > 0.10 {
                infauna_density[col] = 0.18;
            }
        }

        let mut state = Self {
            n_patches: n,
            nx,
            nz,
            suspended_detritus_g: 0.015,
            silicate_umol_l: feeding.initial_silicate_umol_l.max(0.0),
            detritus_g_m2,
            algae_cover,
            algae_total,
            cca_shade_index: vec![0.0_f32; n],
            pods_density,
            infauna_density,
            snail_stir: vec![0.0_f32; nx * nz],
            snails: Vec::new(),
            trochus_walkable,
            cerith_walkable,
            trochus_scent: vec![0.0_f32; n],
            cerith_scent: vec![0.0_f32; n],
            detritus_params: DetritusParams::default(),
            cumulative_feed_g: 0.0,
            cumulative_grazed_m2: 0.0,
            next_snail_id: 1,
        };
        state.refresh_food_scent(baked, light, glass_policy);
        state.set_snail_counts(crew.trochus_count, crew.cerith_count, baked, seed);
        state
    }

    #[inline]
    pub fn algae_slice(&self, kind: usize) -> &[f32] {
        &self.algae_cover[kind * self.n_patches..(kind + 1) * self.n_patches]
    }

    /// Add an interactive feeding pinch (`grams` dry food) directly into the suspended organic pool.
    pub fn add_feed_pinch(&mut self, grams: f32) {
        let g = grams.clamp(0.0, 5.0);
        self.suspended_detritus_g += g;
        self.cumulative_feed_g += g as f64;
        // Trace marine food silicate contribution (~0.4 umol/L per gram in 76L)
        self.silicate_umol_l = (self.silicate_umol_l + g * 0.45).min(40.0);
    }

    /// Live-adjust Trochus and Cerith clean-up crew counts without resetting tank simulation state.
    pub fn set_snail_counts(
        &mut self,
        target_trochus: usize,
        target_cerith: usize,
        baked: &BakedAquascape,
        seed: u64,
    ) {
        let trochus_walk = &self.trochus_walkable;
        let cerith_walk = &self.cerith_walkable;
        let adjust_species = |snails: &mut Vec<SnailAgent>,
                              next_id: &mut u32,
                              species: SnailSpecies,
                              target: usize| {
            let current = snails
                .iter()
                .filter(|s| s.species == species && s.alive)
                .count();
            if current > target {
                let mut to_remove = current - target;
                for i in (0..snails.len()).rev() {
                    if to_remove == 0 {
                        break;
                    }
                    if snails[i].species == species {
                        snails.remove(i);
                        to_remove -= 1;
                    }
                }
            } else if current < target {
                let candidates: Vec<usize> = (0..baked.patches.len())
                    .filter(|&i| {
                        let mat = PatchMaterial::from_u8(baked.patches.material[i]);
                        let ny = baked.patches.norm_y[i];
                        match species {
                            SnailSpecies::Trochus => {
                                mat == PatchMaterial::LiveRock && trochus_walk[i] && ny > 0.05
                            }
                            SnailSpecies::Cerith => mat == PatchMaterial::SandTop && cerith_walk[i],
                        }
                    })
                    .collect();

                if !candidates.is_empty() {
                    let add_n = target - current;
                    for k in 0..add_n {
                        let id = *next_id;
                        *next_id += 1;
                        let h = hash_u32(
                            id.wrapping_mul(2_654_435_761)
                                ^ (seed as u32)
                                ^ ((k as u32).wrapping_mul(97)),
                        );
                        let p_idx = candidates[(h as usize) % candidates.len()];
                        let pos = [
                            baked.patches.pos_x[p_idx],
                            baked.patches.pos_y[p_idx],
                            baked.patches.pos_z[p_idx],
                        ];
                        let normal = [
                            baked.patches.norm_x[p_idx],
                            baked.patches.norm_y[p_idx],
                            baked.patches.norm_z[p_idx],
                        ];
                        let scale = 0.86 + ((h >> 8) & 0xff) as f32 / 255.0 * 0.30;
                        let heading = tangent_from_normal(normal, h);
                        snails.push(SnailAgent {
                            id,
                            species,
                            patch_idx: p_idx,
                            target_patch_idx: p_idx,
                            last_patch_idx: p_idx,
                            edge_progress: 0.0,
                            pos,
                            normal,
                            heading,
                            shell_scale: scale,
                            energy: 0.80,
                            health: 0.96,
                            alive: true,
                            rng_state: h ^ 0x9e37_79b9,
                        });
                    }
                }
            }
        };

        adjust_species(
            &mut self.snails,
            &mut self.next_snail_id,
            SnailSpecies::Trochus,
            target_trochus,
        );
        adjust_species(
            &mut self.snails,
            &mut self.next_snail_id,
            SnailSpecies::Cerith,
            target_cerith,
        );
    }

    /// Bring the cached sums of patch `i` in line with its algae covers.
    pub(crate) fn refresh_cover_sums(&mut self, i: usize) {
        let n = self.n_patches;
        let [d, t, c] =
            [ALGAE_DIATOM, ALGAE_TURF, ALGAE_CYANO].map(|a| self.algae_cover[a * n + i]);
        self.algae_total[i] = (d + t + c).min(1.0);
        self.cca_shade_index[i] = (0.20 * d + 0.85 * (t + c)).clamp(0.0, 1.0);
    }

    #[inline]
    fn is_patch_allowed_algae(mat: PatchMaterial, policy: GlassAlgaePolicy) -> bool {
        match mat {
            PatchMaterial::LiveRock | PatchMaterial::SandTop => true,
            PatchMaterial::GlassFront => policy.front == PanePolicy::Natural,
            PatchMaterial::GlassBack => policy.back == PanePolicy::Natural,
            PatchMaterial::GlassLeft => policy.left == PanePolicy::Natural,
            PatchMaterial::GlassRight => policy.right == PanePolicy::Natural,
        }
    }

    #[inline]
    /// Recompute the geometry-derived crawl masks (after loading a checkpoint).
    pub fn refresh_walkable(&mut self, baked: &BakedAquascape) {
        let (t, c) = walkable_masks(baked);
        self.trochus_walkable = t;
        self.cerith_walkable = c;
    }

    /// Keep snails off patches where something stands in the way (after [`Self::refresh_walkable`]).
    pub(crate) fn block_patches(&mut self, blocked: &[bool]) {
        for (i, _) in blocked.iter().enumerate().filter(|(_, b)| **b) {
            self.trochus_walkable[i] = false;
            self.cerith_walkable[i] = false;
        }
    }

    /// Patches a snail species may crawl on (open, exposed surfaces).
    pub fn walkable_mask(&self, species: SnailSpecies) -> &[bool] {
        match species {
            SnailSpecies::Trochus => &self.trochus_walkable,
            SnailSpecies::Cerith => &self.cerith_walkable,
        }
    }

    fn is_trochus_material_allowed(mat: PatchMaterial, policy: GlassAlgaePolicy) -> bool {
        match mat {
            PatchMaterial::LiveRock | PatchMaterial::SandTop => true,
            PatchMaterial::GlassBack => policy.back == PanePolicy::Natural,
            PatchMaterial::GlassFront => policy.front == PanePolicy::Natural,
            PatchMaterial::GlassLeft => policy.left == PanePolicy::Natural,
            PatchMaterial::GlassRight => policy.right == PanePolicy::Natural,
        }
    }

    /// Recompute geodesic max-decay olfactory scent fields (`trochus_scent`, `cerith_scent`)
    /// along CSR surface patch edges (~35 cm sensing radius across rock, sand & natural glass!)
    /// so snails actively climb toward green turf, diatoms, and detritus on rocks AND glass.
    pub fn refresh_food_scent(
        &mut self,
        baked: &BakedAquascape,
        light: &LightFieldCache,
        policy: GlassAlgaePolicy,
    ) {
        let n = self.n_patches;
        let patches = &baked.patches;

        // 1. Seed direct food concentrations on walkable exposed surfaces
        for i in 0..n {
            let mat = PatchMaterial::from_u8(patches.material[i]);
            let t_ok = self.trochus_walkable[i] && Self::is_trochus_material_allowed(mat, policy);
            let c_ok = self.cerith_walkable[i] && mat == PatchMaterial::SandTop;

            if t_ok {
                let d = self.algae_cover[ALGAE_DIATOM * n + i];
                let t = self.algae_cover[ALGAE_TURF * n + i];
                let c = self.algae_cover[ALGAE_CYANO * n + i];
                // Trochus love grazing biofilms off rocks & glass; they cross sand mainly as a bridge
                let substrate_w = if mat == PatchMaterial::SandTop {
                    0.22
                } else {
                    1.0
                };
                let lit_bias = if mat == PatchMaterial::LiveRock {
                    (light.peak_patch_par[i] / 180.0).clamp(0.0, 1.0)
                        * patches.norm_y[i].clamp(0.0, 1.0)
                        * 0.04
                } else if mat != PatchMaterial::SandTop {
                    (light.peak_patch_par[i] / 180.0).clamp(0.0, 1.0) * 0.025
                } else {
                    0.0
                };
                self.trochus_scent[i] = (t * 3.2 + d * 1.9 + c * 0.35) * substrate_w + lit_bias;
            } else {
                self.trochus_scent[i] = 0.0;
            }

            if c_ok {
                let d = self.algae_cover[ALGAE_DIATOM * n + i];
                let c = self.algae_cover[ALGAE_CYANO * n + i];
                let det = (self.detritus_g_m2[i] * 0.55).min(1.8);
                self.cerith_scent[i] = d * 2.4 + c * 1.25 + det;
            } else {
                self.cerith_scent[i] = 0.0;
            }
        }

        // 2. 48 geodesic max-decay CSR passes (~32-38 cm range so Trochus smell algae on back glass
        //    from the live rock, cross the sand bed, and climb right up the glass!)
        let mut next_t = self.trochus_scent.clone();
        let mut next_c = self.cerith_scent.clone();
        const DECAY_T: f32 = 0.93;
        const DECAY_C: f32 = 0.91;

        for _ in 0..48 {
            for i in 0..n {
                let mat_i = PatchMaterial::from_u8(patches.material[i]);
                if self.trochus_walkable[i] && Self::is_trochus_material_allowed(mat_i, policy) {
                    let mut best = self.trochus_scent[i];
                    for &nb in patches.neighbors(i) {
                        let nb_i = nb as usize;
                        if self.trochus_walkable[nb_i] {
                            let v = self.trochus_scent[nb_i] * DECAY_T;
                            if v > best {
                                best = v;
                            }
                        }
                    }
                    next_t[i] = best;
                }
                if self.cerith_walkable[i] {
                    let mut best = self.cerith_scent[i];
                    for &nb in patches.neighbors(i) {
                        let nb_i = nb as usize;
                        if self.cerith_walkable[nb_i] {
                            let v = self.cerith_scent[nb_i] * DECAY_C;
                            if v > best {
                                best = v;
                            }
                        }
                    }
                    next_c[i] = best;
                }
            }
            std::mem::swap(&mut self.trochus_scent, &mut next_t);
            std::mem::swap(&mut self.cerith_scent, &mut next_c);
        }
    }

    #[inline]
    fn is_patch_walkable_checked(
        &self,
        species: SnailSpecies,
        idx: usize,
        baked: &BakedAquascape,
        policy: GlassAlgaePolicy,
    ) -> bool {
        let mat = PatchMaterial::from_u8(baked.patches.material[idx]);
        match species {
            SnailSpecies::Trochus => {
                self.trochus_walkable[idx] && Self::is_trochus_material_allowed(mat, policy)
            }
            SnailSpecies::Cerith => self.cerith_walkable[idx] && mat == PatchMaterial::SandTop,
        }
    }

    /// Copy where each snail is and where it is heading (position, edge, heading, path RNG) from
    /// `from`, matched by snail id. Used when the simulation runs on another thread so the
    /// frame-rate crawl done on the viewer's copy carries over into the simulated copy.
    pub fn adopt_snail_motion(&mut self, from: &[SnailAgent]) {
        for snail in &mut self.snails {
            if let Some(src) = from
                .iter()
                .find(|s| s.id == snail.id && s.species == snail.species)
            {
                if !(snail.alive && src.alive) {
                    continue;
                }
                snail.patch_idx = src.patch_idx;
                snail.target_patch_idx = src.target_patch_idx;
                snail.last_patch_idx = src.last_patch_idx;
                snail.edge_progress = src.edge_progress;
                snail.pos = src.pos;
                snail.normal = src.normal;
                snail.heading = src.heading;
                snail.rng_state = src.rng_state;
            }
        }
    }

    /// Smooth real-time visual crawl along `SurfacePatchGraph` edges (called every frame at 60 FPS
    /// so snails glide visibly across the bulbous coral rocks, back glass, and coral pebbles).
    pub fn advance_snails_visual(
        &mut self,
        baked: &BakedAquascape,
        policy: GlassAlgaePolicy,
        dt_real_s: f32,
    ) {
        let dt = dt_real_s.clamp(0.0, 0.08);
        if dt <= 0.0 {
            return;
        }
        let patches = &baked.patches;
        let snail_positions: Vec<([f32; 3], u32)> = self
            .snails
            .iter()
            .filter(|s| s.alive)
            .map(|s| (s.pos, s.id))
            .collect();

        for snail in &mut self.snails {
            if !snail.alive {
                continue;
            }
            let (walk_mask, scent) = match snail.species {
                SnailSpecies::Trochus => (&self.trochus_walkable, &self.trochus_scent),
                SnailSpecies::Cerith => (&self.cerith_walkable, &self.cerith_scent),
            };
            let pa_cur = [
                patches.pos_x[snail.patch_idx],
                patches.pos_y[snail.patch_idx],
                patches.pos_z[snail.patch_idx],
            ];
            let pb_cur = [
                patches.pos_x[snail.target_patch_idx],
                patches.pos_y[snail.target_patch_idx],
                patches.pos_z[snail.target_patch_idx],
            ];
            let edge_len_m = ((pb_cur[0] - pa_cur[0]).powi(2)
                + (pb_cur[1] - pa_cur[1]).powi(2)
                + (pb_cur[2] - pa_cur[2]).powi(2))
            .sqrt()
            .max(0.004);
            // Consistent physical crawl speed (~3.5 mm/s) across 5mm rock, 1cm sand & 2cm glass patches
            let speed_m_s = (0.0028 + 0.0018 * snail.health)
                * match snail.species {
                    SnailSpecies::Trochus => 1.0,
                    SnailSpecies::Cerith => 1.15,
                };
            let speed_patches_s = speed_m_s / edge_len_m;

            if snail.target_patch_idx == snail.patch_idx {
                snail.target_patch_idx = pick_next_snail_patch(
                    snail.id,
                    snail.species,
                    snail.patch_idx,
                    snail.last_patch_idx,
                    snail.heading,
                    &mut snail.rng_state,
                    baked,
                    policy,
                    walk_mask,
                    scent,
                    &snail_positions,
                );
                snail.edge_progress = 0.0;
            }

            snail.edge_progress += speed_patches_s * dt;
            if snail.edge_progress >= 1.0 {
                snail.edge_progress -= 1.0;
                snail.last_patch_idx = snail.patch_idx;
                snail.patch_idx = snail.target_patch_idx;
                snail.target_patch_idx = pick_next_snail_patch(
                    snail.id,
                    snail.species,
                    snail.patch_idx,
                    snail.last_patch_idx,
                    snail.heading,
                    &mut snail.rng_state,
                    baked,
                    policy,
                    walk_mask,
                    scent,
                    &snail_positions,
                );
            }

            let a = snail.patch_idx;
            let b = snail.target_patch_idx;
            let t = snail.edge_progress.clamp(0.0, 1.0);

            let pa = [patches.pos_x[a], patches.pos_y[a], patches.pos_z[a]];
            let pb = [patches.pos_x[b], patches.pos_y[b], patches.pos_z[b]];
            let na = [patches.norm_x[a], patches.norm_y[a], patches.norm_z[a]];
            let nb = [patches.norm_x[b], patches.norm_y[b], patches.norm_z[b]];

            snail.pos = [
                pa[0] + (pb[0] - pa[0]) * t,
                pa[1] + (pb[1] - pa[1]) * t,
                pa[2] + (pb[2] - pa[2]) * t,
            ];
            let nn = [
                na[0] + (nb[0] - na[0]) * t,
                na[1] + (nb[1] - na[1]) * t,
                na[2] + (nb[2] - na[2]) * t,
            ];
            let nlen = (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2])
                .sqrt()
                .max(1e-5);
            snail.normal = [nn[0] / nlen, nn[1] / nlen, nn[2] / nlen];

            let dir = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let proj =
                dir[0] * snail.normal[0] + dir[1] * snail.normal[1] + dir[2] * snail.normal[2];
            let tx = dir[0] - proj * snail.normal[0];
            let ty = dir[1] - proj * snail.normal[1];
            let tz = dir[2] - proj * snail.normal[2];
            let tlen = (tx * tx + ty * ty + tz * tz).sqrt();
            if tlen > 1e-4 {
                let target_h = [tx / tlen, ty / tlen, tz / tlen];
                // Smooth heading turn so shell never snaps abruptly
                let blend = (dt * 6.0).min(1.0);
                let hx = snail.heading[0] + (target_h[0] - snail.heading[0]) * blend;
                let hy = snail.heading[1] + (target_h[1] - snail.heading[1]) * blend;
                let hz = snail.heading[2] + (target_h[2] - snail.heading[2]) * blend;
                let hlen = (hx * hx + hy * hy + hz * hz).sqrt().max(1e-5);
                snail.heading = [hx / hlen, hy / hlen, hz / hlen];
            }
        }
    }

    /// Advance Phase 3 detritus transport & mineralization, lower algae succession,
    /// microfauna/meiofauna bioturbation, and discrete snail grazing/excretion by `dt_s`.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        flow: &FlowFieldCache,
        light: &LightFieldCache,
        light_cfg: &LightFixtureConfig,
        feeding: FeedingConfig,
        glass_policy: GlassAlgaePolicy,
        chem: &BulkChemState,
        sand_chem: &mut SandBedChemState,
        cca: &CcaState,
        bulk_temp_c: &[f32],
        hour_of_day: f32,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        let n = self.n_patches;
        let n_bulk = chem.bulk_dims.len();
        let dt_days = (dt_s / 86_400.0).max(0.0);
        if dt_days <= 0.0 {
            return;
        }
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / 3600.0);
        let dp = self.detritus_params;
        let patches = &baked.patches;

        // ------------------------------------------------------------------
        // 1. Feeding input -> Suspended Particulate Organic Matter (SPOM)
        // ------------------------------------------------------------------
        let feed_g = feeding.daily_feed_grams.max(0.0) * dt_days;
        if feed_g > 0.0 {
            self.suspended_detritus_g += feed_g;
            self.cumulative_feed_g += feed_g as f64;
            // Trace food silicate replenishment
            self.silicate_umol_l = (self.silicate_umol_l + feed_g * 0.45).min(40.0);
        }

        // Compute shear-weighted settling capacities across upward-facing patches
        let mut settle_w = vec![0.0_f32; n];
        let mut sum_settle_w = 0.0_f64;
        for i in 0..n {
            let mat = PatchMaterial::from_u8(patches.material[i]);
            if !matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                continue;
            }
            let sf = detritus_settling_factor(
                patches.norm_y[i],
                flow.patch_wall_shear_pa[i],
                dp.tau_deposit_pa,
            );
            let w = sf * patches.area_m2[i];
            settle_w[i] = w;
            sum_settle_w += w as f64;
        }

        // Exponential settling from suspended pool onto low-shear patches
        // (faster settling when more quiet area exists; high-flow tanks keep more in suspension)
        let settle_rate_per_day = (sum_settle_w as f32 * 22.0).clamp(0.4, 9.0);
        let settle_frac = 1.0 - (-settle_rate_per_day * dt_days).exp();
        let settled_total_g = self.suspended_detritus_g * settle_frac;
        self.suspended_detritus_g = (self.suspended_detritus_g - settled_total_g).max(0.0);

        if settled_total_g > 0.0 && sum_settle_w > 1e-8 {
            let inv_w = 1.0 / sum_settle_w as f32;
            for i in 0..n {
                let w = settle_w[i];
                if w > 0.0 {
                    let area = patches.area_m2[i].max(1e-6);
                    let mass_i = settled_total_g * (w * inv_w);
                    self.detritus_g_m2[i] = (self.detritus_g_m2[i] + mass_i / area).min(25.0);
                }
            }
        }

        // Water-column mineralization of suspended particulates (keeps high-flow tanks mass-conserving)
        let susp_min_frac = 1.0 - (-dp.k_mineral_per_day * 1.4 * dt_days).exp();
        let susp_min_g = self.suspended_detritus_g * susp_min_frac;
        if susp_min_g > 1e-9 {
            self.suspended_detritus_g -= susp_min_g;
            let mut fluid_cells = 0usize;
            for &ff in &flow.bulk_fluid_frac {
                if ff > 0.25 {
                    fluid_cells += 1;
                }
            }
            if fluid_cells > 0 {
                let per_cell = susp_min_g / fluid_cells as f32;
                let d_doc = per_cell * dp.mol_c_per_g * dp.doc_yield_frac;
                let d_dic = per_cell * dp.mol_c_per_g * (1.0 - dp.doc_yield_frac);
                let d_tan = per_cell * dp.mol_n_per_g;
                let d_po4 = per_cell * dp.mol_p_per_g;
                for (bidx, &ff) in flow.bulk_fluid_frac.iter().enumerate() {
                    if ff > 0.25 {
                        out_bulk_flux_mol[SP_DOC * n_bulk + bidx] += d_doc;
                        out_bulk_flux_mol[SP_DIC * n_bulk + bidx] += d_dic;
                        out_bulk_flux_mol[SP_O2 * n_bulk + bidx] -= d_dic;
                        out_bulk_flux_mol[SP_TAN * n_bulk + bidx] += d_tan;
                        out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] += d_po4;
                        out_bulk_flux_mol[SP_TA * n_bulk + bidx] += d_tan - d_po4;
                    }
                }
            }
        }

        // ------------------------------------------------------------------
        // 2. Patch-level Detritus Resuspension/Mineralization, Lower Algae & Pods
        // ------------------------------------------------------------------
        let prev_algae = self.algae_cover.clone();
        let mut next_algae = self.algae_cover.clone();
        let mut total_diatom_si_uptake_mol = 0.0_f64;

        // Track per-column sand-top organic food for meiofauna
        let mut col_sand_food = vec![0.0_f32; self.nx * self.nz];
        let mut col_sand_cnt = vec![0u32; self.nx * self.nz];
        let dx_b = baked.bulk_dims.dx;

        for i in 0..n {
            let mat = PatchMaterial::from_u8(patches.material[i]);
            let bidx = patches.bulk_cell_idx[i] as usize;
            let area = patches.area_m2[i].max(1e-6);
            let temp = bulk_temp_c[bidx];
            let o2 = chem.conc[SP_O2 * n_bulk + bidx];
            let din = chem.conc[SP_TAN * n_bulk + bidx] + chem.conc[SP_NO3 * n_bulk + bidx];
            let po4 = chem.conc[SP_PO4 * n_bulk + bidx];
            let h2s = chem.conc[SP_H2S * n_bulk + bidx];
            let shear = flow.patch_wall_shear_pa[i];
            let dbl = flow.patch_dbl_thickness_m[i];

            // 2a. Detritus resuspension & microbial/microfauna mineralization
            if self.detritus_g_m2[i] > 1e-6 {
                let resusp_r = detritus_resuspension_per_day(shear, dp.tau_resuspend_pa);
                if resusp_r > 0.0 {
                    let f_res = 1.0 - (-resusp_r * dt_days).exp();
                    let moved_g = self.detritus_g_m2[i] * f_res * area;
                    self.detritus_g_m2[i] *= 1.0 - f_res;
                    self.suspended_detritus_g += moved_g;
                }
                // Burial into the bed: permeable coarse sand filters settled particles into its
                // pores (Huettel et al. 1996; Huettel & Rusch 2000) and infauna and sand snails
                // work them down (bioturbation). That organic matter is then broken down inside the
                // sand, where its carbon feeds the suboxic denitrifiers instead of the water column.
                // What falls off the rock feeds the sand beneath it in the same way.
                let ix = ((patches.pos_x[i] / dx_b).floor() as isize).clamp(0, self.nx as isize - 1)
                    as usize;
                let iz = ((patches.pos_z[i] / dx_b).floor() as isize).clamp(0, self.nz as isize - 1)
                    as usize;
                let bury_r = if mat == PatchMaterial::SandTop {
                    let col = idx_2d(ix, iz, self.nx);
                    let f_grain = (bed.grain_diameter_mm / 2.0).clamp(0.2, 2.0);
                    BURIAL_FILTRATION_PER_DAY * f_grain
                        + BURIAL_BIOTURBATION_PER_DAY
                            * (self.infauna_density[col] + self.snail_stir[col].min(1.0))
                } else if mat == PatchMaterial::LiveRock {
                    ROCK_SHED_PER_DAY
                } else {
                    0.0
                };
                if bury_r > 0.0 {
                    let f_bury = 1.0 - (-bury_r * dt_days).exp();
                    let bury_g = self.detritus_g_m2[i] * f_bury * area;
                    self.detritus_g_m2[i] *= 1.0 - f_bury;
                    bury_detritus_in_sand(sand_chem, bed, ix, iz, bury_g);
                }
                let q10_t = 1.07_f32.powf((temp - 25.5).clamp(-10.0, 10.0));
                let pod_boost = 1.0 + 0.85 * self.pods_density[i];
                let min_r = dp.k_mineral_per_day * q10_t * pod_boost;
                let f_min = 1.0 - (-min_r * dt_days).exp();
                let min_g = self.detritus_g_m2[i] * f_min * area;
                self.detritus_g_m2[i] *= 1.0 - f_min;

                let d_doc = min_g * dp.mol_c_per_g * dp.doc_yield_frac;
                let d_dic = min_g * dp.mol_c_per_g * (1.0 - dp.doc_yield_frac);
                let d_tan = min_g * dp.mol_n_per_g;
                // Aragonite CaCO3 crystal surfaces naturally adsorb/co-precipitate part of benthic
                // remineralized PO4 (Millero et al. 2001), saturating under heavy overfeeding
                let arag_p_bind = if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                {
                    0.60 / (1.0 + (po4 / 0.003).powi(2))
                } else {
                    0.0
                };
                let d_po4 = min_g * dp.mol_p_per_g * (1.0 - arag_p_bind);
                out_bulk_flux_mol[SP_DOC * n_bulk + bidx] += d_doc;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] += d_dic;
                out_bulk_flux_mol[SP_O2 * n_bulk + bidx] -= d_dic;
                out_bulk_flux_mol[SP_TAN * n_bulk + bidx] += d_tan;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] += d_po4;
                // Ammonium comes out as NH3 and takes up a proton: +1 alkalinity per nitrogen,
                // -1 per phosphorus (Wolf-Gladrow et al. 2007). Nitrification then costs 2.
                out_bulk_flux_mol[SP_TA * n_bulk + bidx] += d_tan - d_po4;
            }

            // Reversible CaCO3-aragonite phosphate surface sorption (keeps lightly fed Jaubert
            // reefs oligotrophic at ~0.03-0.08 mg/L PO4; saturates cleanly under heavy overfeeding!)
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) && po4 > 0.00035 {
                let excess_p = (po4 - 0.00035).min(0.0020);
                let p_adsorb = area * excess_p * 0.018 * dt_days;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] -= p_adsorb;
            }

            // 2b. Lower Algae Succession (Diatoms, Green Turf, Red Cyano)
            if !Self::is_patch_allowed_algae(mat, glass_policy) {
                for a in 0..N_ALGAE_TYPES {
                    next_algae[a * n + i] = 0.0;
                }
                self.algae_total[i] = 0.0;
                self.pods_density[i] = 0.0;
                continue;
            }

            let peak_par = light.peak_patch_par[i];
            let red_band = light.peak_patch_band[4 * n + i];
            let blue_band = light.peak_patch_band[1 * n + i];
            let red_blue_ratio = red_band / (blue_band + 1.0);
            let is_sand = mat == PatchMaterial::SandTop;
            let is_glass = !matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop);

            let rates = eval_patch_algae_rates(
                peak_par,
                red_blue_ratio,
                light_mult,
                din,
                po4,
                self.silicate_umol_l,
                self.detritus_g_m2[i],
                shear,
                dbl,
                temp,
                is_sand,
                is_glass,
            );

            let cca_c = cca.total_cover[i];
            let prev_alg_sum = prev_algae[ALGAE_DIATOM * n + i]
                + prev_algae[ALGAE_TURF * n + i]
                + prev_algae[ALGAE_CYANO * n + i];
            // Healthy dense CCA resists colonization somewhat, while bare rock/sand is wide open;
            // vigorous turf & cyano can partially overgrow CCA under eutrophication!
            let open_space_diat = (1.0 - prev_alg_sum - 0.70 * cca_c).clamp(0.0, 1.0);
            let open_space_overgrow = (1.0 - prev_alg_sum - 0.30 * cca_c).clamp(0.0, 1.0);

            let mut patch_o2_mol = 0.0_f32;
            let mut patch_biomass_growth_g = 0.0_f32;

            for a in 0..N_ALGAE_TYPES {
                let c_a = prev_algae[a * n + i];
                let g = rates.growth_per_day[a];
                let l = rates.loss_per_day[a];
                let space = if a == ALGAE_DIATOM {
                    open_space_diat
                } else {
                    open_space_overgrow
                };

                // Local logistic expansion
                let mut dc = c_a * g * space * dt_days;

                // CSR neighbor vegetative/mat spread
                if space > 0.02 && g > 0.015 {
                    let mut nbr_sum = 0.0_f32;
                    let mut nbr_cnt = 0u32;
                    for &nb in patches.neighbors(i) {
                        let nb_i = nb as usize;
                        if PatchMaterial::from_u8(patches.material[nb_i]) == mat {
                            nbr_sum += prev_algae[a * n + nb_i];
                            nbr_cnt += 1;
                        }
                    }
                    if nbr_cnt > 0 && nbr_sum > 0.02 {
                        let spread_k = match a {
                            ALGAE_DIATOM => 0.45,
                            ALGAE_TURF => 0.55,
                            _ => 0.70, // cyano mats creep rapidly across stagnant patches
                        };
                        dc += spread_k * (nbr_sum / nbr_cnt as f32) * g * space * dt_days;
                    }
                }

                // Waterborne spore/filament colonization when local niche is strongly favorable
                if c_a < 0.03 && space > 0.30 && g > 0.035 {
                    let h = hash_u32((i as u32).wrapping_mul(747_796_405) ^ ((a as u32) * 313));
                    let seed_bias = (h & 0xffff) as f32 / 65535.0;
                    if seed_bias < 0.30 {
                        dc += 0.035 * g * space * dt_days;
                    }
                }

                // Natural senescence + microfauna grazing on diatoms
                let pod_graze = if a == ALGAE_DIATOM {
                    0.18 * self.pods_density[i]
                } else if a == ALGAE_TURF {
                    0.025 * self.pods_density[i]
                } else {
                    0.01 * self.pods_density[i]
                };
                let loss_dc = c_a * (l + pod_graze) * dt_days;
                let net_dc = dc - loss_dc;
                let new_c = (c_a + net_dc).clamp(0.0, 1.0);
                next_algae[a * n + i] = new_c;

                // Biomass density per 100% cover (`g dry mass / m^2`)
                let dry_g_per_m2 = match a {
                    ALGAE_DIATOM => 1.8,
                    ALGAE_TURF => 7.5,
                    _ => 4.2,
                };
                if dc > 0.0 {
                    let dg = dc * area * dry_g_per_m2;
                    patch_biomass_growth_g += dg;
                    if a == ALGAE_DIATOM {
                        // Diatom opal frustule stoichiometry (~1:1 Si:N molar -> ~0.0055 mol Si / g)
                        total_diatom_si_uptake_mol += (dg * 0.0055) as f64;
                    }
                }
                if loss_dc > 0.0 && matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop)
                {
                    // Senesced algae returns ~65% to local benthic detritus
                    self.detritus_g_m2[i] =
                        (self.detritus_g_m2[i] + loss_dc * dry_g_per_m2 * 0.65).min(25.0);
                }
                if c_a > 0.005 {
                    patch_o2_mol += c_a * area * rates.net_o2_mol_m2_day[a] * dt_days;
                }
            }

            // Clamp combined lower algae cover to 1.0
            let sum_a = next_algae[ALGAE_DIATOM * n + i]
                + next_algae[ALGAE_TURF * n + i]
                + next_algae[ALGAE_CYANO * n + i];
            if sum_a > 1.0 {
                let inv = 1.0 / sum_a;
                for a in 0..N_ALGAE_TYPES {
                    next_algae[a * n + i] *= inv;
                }
            }
            self.algae_total[i] = sum_a.min(1.0);
            self.cca_shade_index[i] = (0.20 * next_algae[ALGAE_DIATOM * n + i]
                + 0.85 * next_algae[ALGAE_TURF * n + i]
                + 0.85 * next_algae[ALGAE_CYANO * n + i])
                .clamp(0.0, 1.0);

            // Couple lower algae photosynthesis & Redfield nutrient assimilation into bulk chemistry
            if patch_o2_mol.abs() > 1e-12 {
                out_bulk_flux_mol[SP_O2 * n_bulk + bidx] += patch_o2_mol;
                out_bulk_flux_mol[SP_DIC * n_bulk + bidx] -= patch_o2_mol;
            }
            if patch_biomass_growth_g > 1e-9 {
                let n_req = patch_biomass_growth_g * dp.mol_n_per_g * 0.70;
                let p_req = patch_biomass_growth_g * dp.mol_p_per_g * 0.70;
                out_bulk_flux_mol[SP_NO3 * n_bulk + bidx] -= n_req;
                out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] -= p_req;
                out_bulk_flux_mol[SP_TA * n_bulk + bidx] += n_req + p_req;
            }

            // 2c. Epiphytic Microfauna (Copepods & Amphipods)
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                let food = (self.detritus_g_m2[i] * 0.5 + next_algae[ALGAE_DIATOM * n + i] * 1.4)
                    .clamp(0.0, 2.0);
                let shelter = if mat == PatchMaterial::LiveRock {
                    1.0
                } else {
                    0.55
                } / (1.0 + (shear / 0.015).powi(2));
                let env_ok = (o2 / (0.06 + o2)) / (1.0 + (h2s / 0.005).powi(2));
                let target_pods = (0.10 + 0.85 * (food / (0.45 + food))) * shelter * env_ok;
                let p_cur = self.pods_density[i];
                let p_rate = 0.22 * dt_days;
                self.pods_density[i] =
                    (p_cur + (target_pods - p_cur) * p_rate.min(0.6)).clamp(0.01, 1.0);

                if mat == PatchMaterial::SandTop {
                    let ix = ((patches.pos_x[i] / dx_b).floor() as isize)
                        .clamp(0, self.nx as isize - 1) as usize;
                    let iz = ((patches.pos_z[i] / dx_b).floor() as isize)
                        .clamp(0, self.nz as isize - 1) as usize;
                    let col = idx_2d(ix, iz, self.nx);
                    col_sand_food[col] +=
                        self.detritus_g_m2[i] + next_algae[ALGAE_DIATOM * n + i] * 1.5;
                    col_sand_cnt[col] += 1;
                }
            }
        }
        self.algae_cover = next_algae;

        // Update dissolved reactive silicate (76 L net reef volume)
        let si_drop_umol_l = (total_diatom_si_uptake_mol as f32 / 0.076) * 1e3; // mol / m^3 -> mmol/m^3 = umol/L
                                                                                // Gentle slow baseline dissolution/recycling (~0.08 umol/L/day) so trace diatoms can still exist
        self.silicate_umol_l =
            (self.silicate_umol_l - si_drop_umol_l + 0.08 * dt_days).clamp(0.15, 40.0);

        // ------------------------------------------------------------------
        // 3. Discrete Grazing Snails (Geodesic Chemotaxis, Multi-Hop Grazing & Sand Stirring)
        // ------------------------------------------------------------------
        // Refresh geodesic olfactory scent fields so snails lock directly onto growing algae & detritus!
        self.refresh_food_scent(baked, light, glass_policy);

        // Decay previous sand-snail bioturbation stir impulse (~12h relaxation)
        let stir_decay = (-dt_days * 2.0).exp();
        for s in &mut self.snail_stir {
            *s *= stir_decay;
        }

        // Compute tank-average environmental stress for snail vigor
        let mut hops_per_step = ((dt_s / 600.0).round() as usize).clamp(1, 20);
        if dt_s < 120.0 {
            hops_per_step = 0; // Real-time 60 FPS crawl handled visually; still graze current patch!
        }

        let mut snail_positions: Vec<([f32; 3], u32)> = self
            .snails
            .iter()
            .filter(|s| s.alive)
            .map(|s| (s.pos, s.id))
            .collect();

        for s_idx in 0..self.snails.len() {
            if !self.snails[s_idx].alive {
                continue;
            }
            let species = self.snails[s_idx].species;
            let snail_id = self.snails[s_idx].id;
            let bidx0 = patches.bulk_cell_idx[self.snails[s_idx].patch_idx] as usize;
            let temp = bulk_temp_c[bidx0];
            let o2_mg_l = chem.conc[SP_O2 * n_bulk + bidx0] * 32.0;
            let tan_mg_l = chem.conc[SP_TAN * n_bulk + bidx0] * 14.007;
            let h2s_mg_l = chem.conc[SP_H2S * n_bulk + bidx0] * 34.08;

            // Walk along CSR graph during macro-steps
            let visit_count = hops_per_step.max(1);
            let sub_dt_days = dt_days / visit_count as f32;

            let mut total_eaten_g = 0.0_f32;
            for step_k in 0..visit_count {
                if hops_per_step > 0 && step_k > 0 {
                    let cur_p = self.snails[s_idx].patch_idx;
                    let last_p = self.snails[s_idx].last_patch_idx;
                    let cur_h = self.snails[s_idx].heading;
                    let mut rng = self.snails[s_idx].rng_state;
                    let next_p = {
                        let (walk_mask, scent) = match species {
                            SnailSpecies::Trochus => (&self.trochus_walkable, &self.trochus_scent),
                            SnailSpecies::Cerith => (&self.cerith_walkable, &self.cerith_scent),
                        };
                        pick_next_snail_patch(
                            snail_id,
                            species,
                            cur_p,
                            last_p,
                            cur_h,
                            &mut rng,
                            baked,
                            glass_policy,
                            walk_mask,
                            scent,
                            &snail_positions,
                        )
                    };
                    self.snails[s_idx].rng_state = rng;
                    let step_dir = [
                        patches.pos_x[next_p] - patches.pos_x[cur_p],
                        patches.pos_y[next_p] - patches.pos_y[cur_p],
                        patches.pos_z[next_p] - patches.pos_z[cur_p],
                    ];
                    let slen = (step_dir[0] * step_dir[0]
                        + step_dir[1] * step_dir[1]
                        + step_dir[2] * step_dir[2])
                        .sqrt();
                    if slen > 1e-4 {
                        self.snails[s_idx].heading =
                            [step_dir[0] / slen, step_dir[1] / slen, step_dir[2] / slen];
                    }
                    self.snails[s_idx].last_patch_idx = cur_p;
                    self.snails[s_idx].patch_idx = next_p;
                    self.snails[s_idx].target_patch_idx = next_p;
                    self.snails[s_idx].edge_progress = 0.0;
                }

                let p = self.snails[s_idx].patch_idx;
                let area = patches.area_m2[p].max(1e-6);
                let bidx = patches.bulk_cell_idx[p] as usize;

                // Graze current patch + immediate walkable neighborhood (represents grazing swath width!)
                let mut graze_targets = [p; 7];
                let mut n_targets = 1usize;
                for &nb in patches.neighbors(p) {
                    if n_targets >= graze_targets.len() {
                        break;
                    }
                    let nb_i = nb as usize;
                    if self.is_patch_walkable_checked(species, nb_i, baked, glass_policy) {
                        graze_targets[n_targets] = nb_i;
                        n_targets += 1;
                    }
                }

                // Realistic reef snail grazing capacity: ~0.018 m^2/day per adult Trochus/Cerith
                let vigor =
                    (0.35 + 0.65 * self.snails[s_idx].health) * self.snails[s_idx].shell_scale;
                let max_clear_m2 = 0.020 * vigor * sub_dt_days;
                let clear_per_patch = max_clear_m2 / n_targets as f32;

                let mut eaten_here_g = 0.0_f32;
                for &tp in &graze_targets[..n_targets] {
                    let tp_area = patches.area_m2[tp].max(1e-6);
                    let frac_cap = (clear_per_patch / tp_area).clamp(0.0, 0.92);

                    match species {
                        SnailSpecies::Trochus => {
                            // Loves diatoms & green turf film; grazes cyano lightly
                            let d_c = self.algae_cover[ALGAE_DIATOM * n + tp];
                            let t_c = self.algae_cover[ALGAE_TURF * n + tp];
                            let c_c = self.algae_cover[ALGAE_CYANO * n + tp];
                            let rm_d = (d_c * frac_cap * 1.40).min(d_c);
                            let rm_t = (t_c * frac_cap * 1.25).min(t_c);
                            let rm_c = (c_c * frac_cap * 0.25).min(c_c);
                            self.algae_cover[ALGAE_DIATOM * n + tp] = d_c - rm_d;
                            self.algae_cover[ALGAE_TURF * n + tp] = t_c - rm_t;
                            self.algae_cover[ALGAE_CYANO * n + tp] = c_c - rm_c;
                            self.algae_total[tp] = (self.algae_cover[ALGAE_DIATOM * n + tp]
                                + self.algae_cover[ALGAE_TURF * n + tp]
                                + self.algae_cover[ALGAE_CYANO * n + tp])
                                .min(1.0);
                            self.cca_shade_index[tp] = (0.20
                                * self.algae_cover[ALGAE_DIATOM * n + tp]
                                + 0.85 * self.algae_cover[ALGAE_TURF * n + tp]
                                + 0.85 * self.algae_cover[ALGAE_CYANO * n + tp])
                                .clamp(0.0, 1.0);
                            // Dim local scent immediately as snail mows the patch so it advances along the algae margin!
                            self.trochus_scent[tp] *= 0.35;
                            eaten_here_g += (rm_d * 1.8 + rm_t * 7.5 + rm_c * 4.2) * tp_area;
                            self.cumulative_grazed_m2 += ((rm_d + rm_t + rm_c) * tp_area) as f64;
                        }
                        SnailSpecies::Cerith => {
                            // Sand-bed detritivore & diatom/cyano film grazer!
                            let d_c = self.algae_cover[ALGAE_DIATOM * n + tp];
                            let c_c = self.algae_cover[ALGAE_CYANO * n + tp];
                            let rm_d = (d_c * frac_cap * 1.45).min(d_c);
                            let rm_c = (c_c * frac_cap * 0.75).min(c_c);
                            self.algae_cover[ALGAE_DIATOM * n + tp] = d_c - rm_d;
                            self.algae_cover[ALGAE_CYANO * n + tp] = c_c - rm_c;
                            self.algae_total[tp] = (self.algae_cover[ALGAE_DIATOM * n + tp]
                                + self.algae_cover[ALGAE_TURF * n + tp]
                                + self.algae_cover[ALGAE_CYANO * n + tp])
                                .min(1.0);
                            self.cca_shade_index[tp] = (0.20
                                * self.algae_cover[ALGAE_DIATOM * n + tp]
                                + 0.85 * self.algae_cover[ALGAE_TURF * n + tp]
                                + 0.85 * self.algae_cover[ALGAE_CYANO * n + tp])
                                .clamp(0.0, 1.0);
                            let det = self.detritus_g_m2[tp];
                            let rm_det = (det * frac_cap * 0.90).min(det);
                            self.detritus_g_m2[tp] = det - rm_det;
                            self.cerith_scent[tp] *= 0.35;
                            eaten_here_g += (rm_d * 1.8 + rm_c * 4.2 + rm_det) * tp_area;
                            self.cumulative_grazed_m2 += ((rm_d + rm_c) * tp_area) as f64;
                        }
                    }
                }

                // Stoichiometric snail respiration, excretion & fecal pellet return (mass-conserving!)
                if eaten_here_g > 1e-9 {
                    total_eaten_g += eaten_here_g;
                    // ~50% respired/excreted to dissolved DIC/TAN/PO4, ~30% fine fecal detritus, ~20% tissue/shell
                    let excrete_g = eaten_here_g * 0.50;
                    let fecal_g = eaten_here_g * 0.30;
                    out_bulk_flux_mol[SP_DIC * n_bulk + bidx] += excrete_g * dp.mol_c_per_g;
                    out_bulk_flux_mol[SP_O2 * n_bulk + bidx] -= excrete_g * dp.mol_c_per_g;
                    out_bulk_flux_mol[SP_TAN * n_bulk + bidx] += excrete_g * dp.mol_n_per_g;
                    out_bulk_flux_mol[SP_PO4 * n_bulk + bidx] += excrete_g * dp.mol_p_per_g;
                    out_bulk_flux_mol[SP_TA * n_bulk + bidx] +=
                        excrete_g * (dp.mol_n_per_g - dp.mol_p_per_g);
                    self.detritus_g_m2[p] = (self.detritus_g_m2[p] + fecal_g / area).min(25.0);
                }

                // Cerith snails actively stir the upper sand column as they plow through coral rubble!
                if species == SnailSpecies::Cerith {
                    let ix = ((patches.pos_x[p] / dx_b).floor() as isize)
                        .clamp(0, self.nx as isize - 1) as usize;
                    let iz = ((patches.pos_z[p] / dx_b).floor() as isize)
                        .clamp(0, self.nz as isize - 1) as usize;
                    let col = idx_2d(ix, iz, self.nx);
                    self.snail_stir[col] = (self.snail_stir[col] + 0.45 * vigor).min(1.6);
                }
            }

            // Sync world pose & shared position list after macro-step hops
            let snail = &mut self.snails[s_idx];
            if hops_per_step > 0 {
                let p = snail.patch_idx;
                snail.pos = [patches.pos_x[p], patches.pos_y[p], patches.pos_z[p]];
                snail.normal = [patches.norm_x[p], patches.norm_y[p], patches.norm_z[p]];
                if let Some(entry) = snail_positions.iter_mut().find(|(_, id)| *id == snail_id) {
                    entry.0 = snail.pos;
                }
            }

            // Update snail energy & physiological health
            let intake_norm = (total_eaten_g / (0.004 * dt_days.max(1e-4))).clamp(0.0, 2.0);
            snail.energy = (snail.energy + (intake_norm * 0.18 - 0.04) * dt_days).clamp(0.15, 1.0);
            let mut stress = 0.0_f32;
            if temp < 21.0 || temp > 29.5 {
                stress += 0.25;
            }
            if o2_mg_l < 3.5 {
                stress += (3.5 - o2_mg_l) * 0.18;
            }
            if tan_mg_l > 0.8 {
                stress += (tan_mg_l - 0.8) * 0.25;
            }
            if h2s_mg_l > 0.15 {
                stress += (h2s_mg_l - 0.15) * 0.8;
            }
            if stress > 0.02 {
                snail.health = (snail.health - stress * dt_days).clamp(0.05, 1.0);
            } else {
                snail.health = (snail.health + 0.12 * snail.energy * dt_days).clamp(0.10, 1.0);
            }
        }

        // ------------------------------------------------------------------
        // 4. Sand-Bed Meiofauna Dynamics & Jaubert Bioturbation Coupling
        // ------------------------------------------------------------------
        let n_layers = sand_chem.dims.total_layers();
        let n_sand = sand_chem.dims.len();
        let dy_sand = (bed.sand_mean_depth_m / sand_chem.dims.n_sand_layers as f32).max(0.003);
        let top_k = n_layers - 1;
        let sub_k = n_layers.saturating_sub(3);

        for iz in 0..self.nz {
            for ix in 0..self.nx {
                let col = idx_2d(ix, iz, self.nx);
                let open = baked.sand_open_fraction[col];
                if open <= 0.05 {
                    self.infauna_density[col] *= (-0.2 * dt_days).exp();
                } else {
                    let s_top = idx_sand(ix, sub_k, iz, self.nx, self.nz);
                    let o2_mg_l = sand_chem.conc[SP_O2 * n_sand + s_top] * 32.0;
                    let h2s_mg_l = sand_chem.conc[SP_H2S * n_sand + s_top] * 34.08;
                    let food = if col_sand_cnt[col] > 0 {
                        col_sand_food[col] / col_sand_cnt[col] as f32
                    } else {
                        0.15
                    };
                    // Meiofauna thrive in well-oxygenated coarse sand with organic food; die back if H2S rises!
                    let f_o2 = (o2_mg_l / (1.4 + o2_mg_l)).clamp(0.0, 1.0);
                    let f_tox = 1.0 / (1.0 + (h2s_mg_l / 0.25).powi(2));
                    let f_grain = (bed.grain_diameter_mm / 2.2).clamp(0.20, 1.25);
                    let f_food = (0.25 + food) / (0.65 + food);
                    let target_inf = (open * f_o2 * f_tox * f_grain * f_food).clamp(0.02, 1.0);
                    let cur = self.infauna_density[col];
                    self.infauna_density[col] =
                        (cur + (target_inf - cur) * (0.14 * dt_days).min(0.5)).clamp(0.01, 1.0);
                }

                // Write coupled bioturbation diffusivity into Phase 2 Jaubert SandBedChemState!
                let inf = self.infauna_density[col];
                let stir = self.snail_stir[col];
                for k in 0..n_layers {
                    let depth_below_top = if k == 0 {
                        bed.sand_mean_depth_m + 0.5 * bed.plenum_height_m
                    } else {
                        ((top_k - k) as f32 + 0.5) * dy_sand
                    };
                    let sidx = idx_sand(ix, k, iz, self.nx, self.nz);
                    sand_chem.bioturbation_diff[sidx] =
                        bioturbation_diffusivity_m2_s(inf, depth_below_top, stir);
                }
            }
        }
    }

    pub fn telemetry(
        &self,
        baked: &BakedAquascape,
        sand_chem: &SandBedChemState,
    ) -> EcologyTelemetry {
        let n = self.n_patches;
        let mut bio_area = 0.0_f64;
        let mut det_sum = 0.0_f64;
        let mut diat_sum = 0.0_f64;
        let mut turf_sum = 0.0_f64;
        let mut cyano_sum = 0.0_f64;
        let mut pod_sum = 0.0_f64;

        for i in 0..n {
            let mat = PatchMaterial::from_u8(baked.patches.material[i]);
            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                let a = baked.patches.area_m2[i] as f64;
                bio_area += a;
                det_sum += self.detritus_g_m2[i] as f64 * a;
                diat_sum += self.algae_cover[ALGAE_DIATOM * n + i] as f64 * a;
                turf_sum += self.algae_cover[ALGAE_TURF * n + i] as f64 * a;
                cyano_sum += self.algae_cover[ALGAE_CYANO * n + i] as f64 * a;
                pod_sum += self.pods_density[i] as f64 * a;
            }
        }
        let ba = bio_area.max(1e-6);

        let mut inf_sum = 0.0_f64;
        let mut open_cols = 0usize;
        for (col, &open) in baked.sand_open_fraction.iter().enumerate() {
            if open > 0.10 {
                inf_sum += self.infauna_density[col] as f64;
                open_cols += 1;
            }
        }

        // Mean upper-sand bioturbation diffusivity (top 3 layers, in 10^-9 m^2/s)
        let n_layers = sand_chem.dims.total_layers();
        let mut bio_d_sum = 0.0_f64;
        let mut bio_d_cnt = 0usize;
        for k in n_layers.saturating_sub(3)..n_layers {
            for iz in 0..self.nz {
                for ix in 0..self.nx {
                    let sidx = idx_sand(ix, k, iz, self.nx, self.nz);
                    bio_d_sum += sand_chem.bioturbation_diff[sidx] as f64;
                    bio_d_cnt += 1;
                }
            }
        }

        let mut trochus_alive = 0usize;
        let mut cerith_alive = 0usize;
        let mut health_sum = 0.0_f32;
        for s in &self.snails {
            if s.alive {
                match s.species {
                    SnailSpecies::Trochus => trochus_alive += 1,
                    SnailSpecies::Cerith => cerith_alive += 1,
                }
                health_sum += s.health;
            }
        }
        let total_snails = trochus_alive + cerith_alive;

        EcologyTelemetry {
            daily_feed_grams: 0.0, // Filled in by ReefWorld::telemetry_from_thermal
            suspended_detritus_mg: self.suspended_detritus_g * 1000.0,
            mean_detritus_g_m2: (det_sum / ba) as f32,
            silicate_umol_l: self.silicate_umol_l,
            diatom_cover_pct: (diat_sum / ba * 100.0) as f32,
            turf_cover_pct: (turf_sum / ba * 100.0) as f32,
            cyano_cover_pct: (cyano_sum / ba * 100.0) as f32,
            mean_pods_density: (pod_sum / ba) as f32,
            mean_infauna_density: if open_cols > 0 {
                (inf_sum / open_cols as f64) as f32
            } else {
                0.0
            },
            mean_bioturbation_e9: if bio_d_cnt > 0 {
                (bio_d_sum / bio_d_cnt as f64 * 1e9) as f32
            } else {
                0.0
            },
            trochus_alive,
            cerith_alive,
            mean_snail_health: if total_snails > 0 {
                health_sum / total_snails as f32
            } else {
                1.0
            },
        }
    }
}

/// Geodesic olfactory chemotaxis + smooth forward momentum + personal-space CSR neighbor selection.
#[allow(clippy::too_many_arguments)]
fn pick_next_snail_patch(
    snail_id: u32,
    species: SnailSpecies,
    curr: usize,
    last: usize,
    heading: [f32; 3],
    rng: &mut u32,
    baked: &BakedAquascape,
    policy: GlassAlgaePolicy,
    walk_mask: &[bool],
    scent: &[f32],
    other_snails: &[([f32; 3], u32)],
) -> usize {
    let mut best_idx = curr;
    let mut best_score = f32::NEG_INFINITY;
    let mut fallback = curr;

    let patches = &baked.patches;
    let cx = patches.pos_x[curr];
    let cy = patches.pos_y[curr];
    let cz = patches.pos_z[curr];

    for &nb in patches.neighbors(curr) {
        let nb_i = nb as usize;
        let mat = PatchMaterial::from_u8(patches.material[nb_i]);
        let mat_ok = match species {
            SnailSpecies::Trochus => EcologyState::is_trochus_material_allowed(mat, policy),
            SnailSpecies::Cerith => mat == PatchMaterial::SandTop,
        };
        if !mat_ok {
            continue;
        }
        // Strongly enforce open-surface walkability (keep snails out from underneath rocks!)
        if !walk_mask[nb_i] {
            // Only allow stepping onto a non-walkable patch as emergency escape if curr itself isn't walkable
            if walk_mask[curr] {
                continue;
            }
        }
        fallback = nb_i;

        *rng = hash_u32(rng.wrapping_add(0x9e37_79b9) ^ (nb_i as u32));
        let jitter = (*rng & 0xffff) as f32 / 65535.0;

        // 1. Geodesic olfactory scent gradient (dominates foraging within ~18 cm!)
        let food_scent = scent[nb_i] * 3.5;

        // 2. Smooth forward momentum so snails glide gracefully instead of dithering
        let dx = patches.pos_x[nb_i] - cx;
        let dy = patches.pos_y[nb_i] - cy;
        let dz = patches.pos_z[nb_i] - cz;
        let dlen = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-5);
        let align = (dx * heading[0] + dy * heading[1] + dz * heading[2]) / dlen;
        let momentum = align * 0.055;

        // 3. Soft personal-space repulsion so multiple snails fan out across separate algae patches
        let mut crowd_pen = 0.0_f32;
        for &(op, oid) in other_snails {
            if oid == snail_id {
                continue;
            }
            let rx = patches.pos_x[nb_i] - op[0];
            let ry = patches.pos_y[nb_i] - op[1];
            let rz = patches.pos_z[nb_i] - op[2];
            let dist2 = rx * rx + ry * ry + rz * rz;
            if dist2 < 0.0009 {
                // within 3 cm of another snail
                crowd_pen -= (1.0 - (dist2 / 0.0009)) * 0.45;
            }
        }

        // 4. Habitat preference for Trochus: favor exposed rock faces & glass walls over bare sand
        let exposed_bias = if species == SnailSpecies::Trochus {
            match mat {
                PatchMaterial::LiveRock => patches.norm_y[nb_i].clamp(-0.5, 1.0) * 0.04,
                PatchMaterial::SandTop => -0.025,
                _ => 0.015, // natural glass panes are great grazing walls!
            }
        } else {
            0.0
        };

        let backtrack_pen = if nb_i == last { -0.18 } else { 0.0 };
        let score =
            food_scent + momentum + crowd_pen + exposed_bias + 0.045 * jitter + backtrack_pen;
        if score > best_score {
            best_score = score;
            best_idx = nb_i;
        }
    }

    if best_idx == curr {
        fallback
    } else {
        best_idx
    }
}

#[inline]
fn tangent_from_normal(n: [f32; 3], seed: u32) -> [f32; 3] {
    let ang = (seed & 0xffff) as f32 / 65535.0 * std::f32::consts::TAU;
    let ref_v = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    // u = normalize(cross(ref_v, n))
    let ux = ref_v[1] * n[2] - ref_v[2] * n[1];
    let uy = ref_v[2] * n[0] - ref_v[0] * n[2];
    let uz = ref_v[0] * n[1] - ref_v[1] * n[0];
    let ulen = (ux * ux + uy * uy + uz * uz).sqrt().max(1e-5);
    let u = [ux / ulen, uy / ulen, uz / ulen];
    // v = cross(n, u)
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    let ca = ang.cos();
    let sa = ang.sin();
    [
        u[0] * ca + v[0] * sa,
        u[1] * ca + v[1] * sa,
        u[2] * ca + v[2] * sa,
    ]
}

/// Patches each snail species can crawl on: `(trochus, cerith)`. Derived from the geometry only,
/// so it is recomputed when a checkpoint is loaded.
fn walkable_masks(baked: &BakedAquascape) -> (Vec<bool>, Vec<bool>) {
    let n = baked.patches.len();
    let mut trochus_walkable = vec![false; n];
    let mut cerith_walkable = vec![false; n];
    for i in 0..n {
        let mat = PatchMaterial::from_u8(baked.patches.material[i]);
        let px = baked.patches.pos_x[i];
        let py = baked.patches.pos_y[i];
        let pz = baked.patches.pos_z[i];
        let ny = baked.patches.norm_y[i];
        let ys = baked.field.sand_height(px, pz);
        let water_top = baked.field.tank.water_surface_y;
        // Trochus can graze exposed live rock, cross open coral sand, and scale natural glass panes!
        match mat {
            PatchMaterial::LiveRock => {
                // Trochus graze any rock face they can fit against, overhangs and shaded
                // caves included (they feed mostly at night): require room for the shell
                // (~1.5 cm) off the surface, clear of other rock and of the sand.
                let nrm = [
                    baked.patches.norm_x[i],
                    baked.patches.norm_y[i],
                    baked.patches.norm_z[i],
                ];
                let q = [
                    px + nrm[0] * 0.010,
                    py + nrm[1] * 0.010,
                    pz + nrm[2] * 0.010,
                ];
                let room = baked.field.eval_rock_sdf(q) > 0.003
                    && q[1] > baked.field.sand_height(q[0], q[2]) + 0.003;
                trochus_walkable[i] = room && py > ys + 0.005 && ny > -0.95;
            }
            PatchMaterial::SandTop => {
                let rock_clear = baked.field.eval_rock_sdf([px, py + 0.012, pz]) > 0.004;
                trochus_walkable[i] = rock_clear
                    && px > 0.003
                    && px < baked.field.tank.length_x - 0.003
                    && pz > 0.003
                    && pz < baked.field.tank.depth_z - 0.003;
                let cerith_clear = baked.field.eval_rock_sdf([px, py + 0.014, pz]) > 0.010;
                // Sand snails crawl right up to the glass (patch centres sit 1 cm from it)
                let inside_walls = px > 0.005
                    && px < baked.field.tank.length_x - 0.005
                    && pz > 0.005
                    && pz < baked.field.tank.depth_z - 0.005;
                cerith_walkable[i] = cerith_clear && inside_walls;
            }
            PatchMaterial::GlassBack
            | PatchMaterial::GlassFront
            | PatchMaterial::GlassLeft
            | PatchMaterial::GlassRight => {
                trochus_walkable[i] = py > ys + 0.003 && py < water_top - 0.004;
            }
        }
    }
    (trochus_walkable, cerith_walkable)
}
