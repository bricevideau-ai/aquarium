//! One step of the ecology: waste on the rock and sand, the film of algae and pods there, the snails that graze it
//! and the small animals in the sand.

use reef_procgen::surface_nets::SurfacePatchGraph;

use super::*;

/// What a step sees of the tank and does not change.
#[derive(Clone, Copy)]
struct Scene<'a> {
    baked: &'a BakedAquascape,
    bed: &'a JaubertBedConfig,
    flow: &'a FlowFieldCache,
    light: &'a LightFieldCache,
    glass_policy: GlassAlgaePolicy,
    chem: &'a BulkChemState,
    cca: &'a CcaState,
    bulk_temp_c: &'a [f32],
    /// Mean light of the step, relative to midday.
    light_mult: f32,
    dt_s: f32,
    dt_days: f32,
}

impl Scene<'_> {
    /// Sand column (x, z) under a patch.
    fn column(&self, patch: usize) -> (usize, usize) {
        let patches = &self.baked.patches;
        let dims = &self.baked.bulk_dims;
        let (x, z) = (patches.pos_x[patch], patches.pos_z[patch]);
        cell_2d(x, z, dims.dx, dims.nx as usize, dims.nz as usize)
    }

    fn spot(&self, i: usize) -> Spot {
        let Scene {
            baked,
            flow,
            chem,
            bulk_temp_c,
            ..
        } = *self;
        let patches = &baked.patches;
        let n_bulk = chem.bulk_dims.len();
        let bidx = patches.bulk_cell_idx[i] as usize;
        let tan = chem.conc[SP_TAN * n_bulk + bidx];
        Spot {
            i,
            mat: PatchMaterial::from_u8(patches.material[i]),
            bidx,
            area: patches.area_m2[i].max(1e-6),
            temp: bulk_temp_c[bidx],
            o2: chem.conc[SP_O2 * n_bulk + bidx],
            tan,
            din: tan + chem.conc[SP_NO3 * n_bulk + bidx],
            po4: chem.conc[SP_PO4 * n_bulk + bidx],
            h2s: chem.conc[SP_H2S * n_bulk + bidx],
            shear: flow.patch_wall_shear_pa[i],
        }
    }
}

/// A patch and the water over it (`mol/m^3`, C, Pa).
#[derive(Clone, Copy)]
struct Spot {
    i: usize,
    mat: PatchMaterial,
    /// Its cell of water.
    bidx: usize,
    area: f32,
    temp: f32,
    o2: f32,
    tan: f32,
    /// Ammonium and nitrate.
    din: f32,
    po4: f32,
    h2s: f32,
    shear: f32,
}

/// Food and oxygen on the sand of each column, summed over so many patches.
struct SandTops {
    food: Vec<f32>,
    o2: Vec<f32>,
    patches: Vec<u32>,
}

/// How a snail grazes in this step.
struct Grazing {
    /// Most that it eats (g), and the share of it that it keeps.
    appetite_g: f32,
    absorbed: f32,
    /// Ground that it clears (m^2), at so many stops.
    clears_m2: f32,
    visit_count: usize,
    nori_at: Option<usize>,
}

impl EcologyState {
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
        day: f64,
        dt_s: f32,
        out_bulk_flux_mol: &mut [f32],
    ) {
        let dt_days = (dt_s / SECONDS_PER_DAY).max(0.0);
        if dt_days <= 0.0 {
            return;
        }
        let light_mult = light_cfg
            .photoperiod
            .mean_intensity(hour_of_day, dt_s / SECONDS_PER_HOUR);
        let dp = self.detritus_params;
        let mut water = Water {
            flux: BulkFlux::new(out_bulk_flux_mol, chem.bulk_dims.len()),
            stoich: dp,
        };
        let scene = Scene {
            baked,
            bed,
            flow,
            light,
            glass_policy,
            chem,
            cca,
            bulk_temp_c,
            light_mult,
            dt_s,
            dt_days,
        };
        self.settle_waste(&scene);
        self.rot_drifting(&scene, &mut water);
        let tops = self.live_on_patches(&scene, sand_chem, &mut water);

        // Refresh geodesic olfactory scent fields so snails lock directly onto growing algae & detritus!
        self.daylight = light_mult > DAYLIGHT;
        self.hang_nori(feeding.nori_g_per_day, day);
        self.refresh_food_scent(baked, light, glass_policy);
        self.snails_graze(&scene, &mut water);
        self.bury_dead_snails(baked, day, dt_days);
        self.breed_snails(baked, light_mult, day, dt_days);

        self.live_in_sand(&scene, sand_chem, &tops);
    }

    /// What drifts settles where the water is calm.
    fn settle_waste(&mut self, scene: &Scene) {
        let Scene {
            baked,
            flow,
            dt_days,
            ..
        } = *scene;
        let (n, dp, patches) = (self.n_patches, self.detritus_params, &baked.patches);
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
        let [slowest, fastest] = SETTLING_PER_DAY;
        let settle_rate_per_day = (sum_settle_w as f32 * SETTLING_PER_M2).clamp(slowest, fastest);
        let settle_frac = 1.0 - (-settle_rate_per_day * dt_days).exp();
        let settled_total_g = self.take_drifting(settle_frac);

        if settled_total_g > 0.0 && sum_settle_w > 1e-8 {
            let inv_w = 1.0 / sum_settle_w as f32;
            for i in 0..n {
                let w = settle_w[i];
                if w > 0.0 {
                    let area = patches.area_m2[i].max(1e-6);
                    let mass_i = settled_total_g * (w * inv_w);
                    self.detritus_g_m2[i] =
                        (self.detritus_g_m2[i] + mass_i / area).min(MOST_WASTE_G_M2);
                }
            }
        }
    }

    /// Water-column mineralization of suspended particulates (keeps high-flow tanks mass-conserving).
    fn rot_drifting(&mut self, scene: &Scene, water: &mut Water) {
        let Scene { flow, dt_days, .. } = *scene;
        let dp = self.detritus_params;
        let susp_min_frac = 1.0 - (-dp.k_mineral_per_day * DRIFTING_ROTS * dt_days).exp();
        let susp_min_g = self.take_drifting(susp_min_frac);
        if susp_min_g > 1e-9 {
            let mut fluid_cells = 0usize;
            for &ff in &flow.bulk_fluid_frac {
                if ff > ROT_WATER_FRAC {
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
                    if ff > ROT_WATER_FRAC {
                        water.flux.rot(bidx, d_doc, d_dic, d_tan, d_po4);
                    }
                }
            }
        }
    }

    /// Waste, film algae and pods, patch by patch.
    fn live_on_patches(
        &mut self,
        scene: &Scene,
        sand_chem: &mut SandBedChemState,
        water: &mut Water,
    ) -> SandTops {
        let Scene {
            baked,
            bed,
            flow,
            light,
            glass_policy,
            chem,
            light_mult,
            dt_days,
            ..
        } = *scene;
        let n = self.n_patches;
        let n_bulk = chem.bulk_dims.len();
        let prev_algae = self.algae_cover.clone();
        let mut next_algae = self.algae_cover.clone();
        let mut total_diatom_si_uptake_mol = 0.0_f64;

        let cols = self.nx * self.nz;
        let mut tops = SandTops {
            food: vec![0.0; cols],
            o2: vec![0.0; cols],
            patches: vec![0; cols],
        };

        for i in 0..n {
            let spot = scene.spot(i);
            let Spot {
                mat,
                bidx,
                area,
                o2,
                tan,
                din,
                po4,
                ..
            } = spot;
            let rotted = self.rot_waste(&spot, scene, sand_chem, water);

            if !Self::is_patch_allowed_algae(mat, glass_policy) {
                for a in 0..N_ALGAE_TYPES {
                    next_algae[a * n + i] = 0.0;
                }
                self.algae_total[i] = 0.0;
                self.pods_density[i] = 0.0;
                self.life.film_g_m2[i] = 0.0;
                self.hair_g_m2[i] = 0.0;
                continue;
            }

            self.grow_hair(
                i,
                bidx,
                area,
                light.peak_patch_par[i] * light_mult,
                [tan, din - tan, po4],
                dt_days,
                water,
            );
            let under_hair = self.light_under_hair(i);
            total_diatom_si_uptake_mol += self.grow_film_algae(
                &spot,
                under_hair,
                rotted,
                &prev_algae,
                &mut next_algae,
                scene,
                water,
            );

            let peak_par = light.peak_patch_par[i] * under_hair;
            let is_sand = mat == PatchMaterial::SandTop;
            if is_sand {
                let (dead_g, sugar) = self.grow_sand_algae(
                    i,
                    bidx,
                    area,
                    peak_par * light_mult,
                    [tan, din - tan, po4],
                    dt_days,
                    water,
                );
                let (ix, iz) = scene.column(i);
                bury_detritus_in_sand(sand_chem, bed, ix, iz, dead_g);
                let top = sand_chem.dims.total_layers() - 1;
                let pore = sand_chem.layer_pore_volume(bed, top).max(1e-12);
                let cell = idx_sand(ix, top, iz, self.nx, self.nz);
                sand_chem.conc[SP_DOC * sand_chem.dims.len() + cell] += sugar / pore;
            } else {
                self.grow_film(
                    i,
                    bidx,
                    area,
                    peak_par * light_mult,
                    [tan, din - tan, po4, chem.conc[SP_DOC * n_bulk + bidx]],
                    dt_days,
                    water,
                );
            }

            if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                self.breed_pods(&spot, next_algae[ALGAE_DIATOM * n + i], dt_days);
            }
            if is_sand {
                let (ix, iz) = scene.column(i);
                let col = idx_2d(ix, iz, self.nx);
                tops.food[col] += self.detritus_g_m2[i]
                    + self.life.film_g_m2[i]
                    + next_algae[ALGAE_DIATOM * n + i] * infauna::DIATOMS;
                tops.o2[col] += o2;
                tops.patches[col] += 1;
            }
        }
        self.algae_cover = next_algae;

        // Update dissolved reactive silicate
        let si_drop_umol_l = total_diatom_si_uptake_mol as f32 * 1e6 / water_l(baked, flow);
        // A little dissolves from the sand, so that a few diatoms can always live
        self.silicate_umol_l = (self.silicate_umol_l - si_drop_umol_l + SILICATE_PER_DAY * dt_days)
            .clamp(LEAST_SILICATE, MOST_SILICATE);
        tops
    }

    /// Waste on a patch is stirred up, buried in the sand and broken down. Returns the nitrogen and phosphate
    /// that it gives off (`mol`).
    fn rot_waste(
        &mut self,
        spot: &Spot,
        scene: &Scene,
        sand_chem: &mut SandBedChemState,
        water: &mut Water,
    ) -> [f32; 2] {
        let Spot {
            i,
            mat,
            bidx,
            area,
            temp,
            po4,
            shear,
            ..
        } = *spot;
        let Scene { bed, dt_days, .. } = *scene;
        let dp = self.detritus_params;
        let mut rotted = [0.0_f32; 2];
        if self.detritus_g_m2[i] > 1e-6 {
            let resusp_r = detritus_resuspension_per_day(shear, dp.tau_resuspend_pa);
            if resusp_r > 0.0 {
                let f_res = 1.0 - (-resusp_r * dt_days).exp();
                let moved_g = self.detritus_g_m2[i] * f_res * area;
                self.detritus_g_m2[i] *= 1.0 - f_res;
                self.drifting_waste_g += moved_g;
            }
            // Burial into the bed: permeable coarse sand filters settled particles into its
            // pores (Huettel et al. 1996; Huettel & Rusch 2000) and infauna and sand snails
            // work them down (bioturbation). That organic matter is then broken down inside the
            // sand, where its carbon feeds the suboxic denitrifiers instead of the water column.
            // What falls off the rock feeds the sand beneath it in the same way.
            let (ix, iz) = scene.column(i);
            let bury_r = if mat == PatchMaterial::SandTop {
                let col = idx_2d(ix, iz, self.nx);
                let [least, most] = FILTRATION_LIMITS;
                let f_grain = (bed.grain_diameter_mm / FILTRATION_GRAIN_MM).clamp(least, most);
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
            let q10_t = warmth_rate(temp);
            let pod_boost = 1.0 + PODS_HELP_ROT * self.pods_density[i];
            let min_r = dp.k_mineral_per_day * q10_t * pod_boost;
            let f_min = 1.0 - (-min_r * dt_days).exp();
            let min_g = self.detritus_g_m2[i] * f_min * area;
            self.detritus_g_m2[i] *= 1.0 - f_min;

            let d_doc = min_g * dp.mol_c_per_g * dp.doc_yield_frac;
            let d_dic = min_g * dp.mol_c_per_g * (1.0 - dp.doc_yield_frac);
            let d_tan = min_g * dp.mol_n_per_g;
            // Aragonite CaCO3 crystal surfaces naturally adsorb/co-precipitate part of benthic
            // remineralized PO4 (Millero et al. 2001), saturating under heavy overfeeding
            let arag_p_bind = if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                PO4_BOUND / (1.0 + (po4 / PO4_BOUND_HALF).powi(2))
            } else {
                0.0
            };
            let d_po4 = min_g * dp.mol_p_per_g * (1.0 - arag_p_bind);
            rotted = [d_tan, d_po4];
            water.flux.rot(bidx, d_doc, d_dic, d_tan, d_po4);
        }

        // Reversible CaCO3-aragonite phosphate surface sorption (keeps lightly fed Jaubert
        // reefs oligotrophic at ~0.03-0.08 mg/L PO4; saturates cleanly under heavy overfeeding!)
        if matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) && po4 > PO4_TAKEN_ABOVE
        {
            let excess_p = (po4 - PO4_TAKEN_ABOVE).min(PO4_TAKEN_MOST);
            let p_adsorb = area * excess_p * PO4_TAKEN_M_PER_DAY * dt_days;
            water.flux.take(SP_PO4, bidx, p_adsorb);
        }
        rotted
    }

    /// Lower Algae Succession (Diatoms, Green Turf, Red Cyano) on a patch, from the covers `prev_algae` to
    /// `next_algae`. Returns the silicon that the diatoms take up (`mol`).
    #[allow(clippy::too_many_arguments)]
    fn grow_film_algae(
        &mut self,
        spot: &Spot,
        under_hair: f32,
        rotted: [f32; 2],
        prev_algae: &[f32],
        next_algae: &mut [f32],
        scene: &Scene,
        water: &mut Water,
    ) -> f64 {
        let Spot {
            i,
            mat,
            bidx,
            area,
            temp,
            o2,
            tan,
            din,
            po4,
            shear,
            ..
        } = *spot;
        let Scene {
            baked,
            flow,
            light,
            cca,
            light_mult,
            dt_days,
            ..
        } = *scene;
        let (n, dp, patches) = (self.n_patches, self.detritus_params, &baked.patches);
        let dbl = flow.patch_dbl_thickness_m[i];
        let mut total_diatom_si_uptake_mol = 0.0_f64;
        let peak_par = light.peak_patch_par[i] * under_hair;
        let red_band = light.peak_patch_band[4 * n + i];
        let blue_band = light.peak_patch_band[1 * n + i];
        let red_blue_ratio = red_band / (blue_band + 1.0);
        let is_sand = mat == PatchMaterial::SandTop;
        let is_glass = !matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop);

        let held = FILM_G_M2.map(|g| {
            let g = g * FILM_NP as f32;
            [g * dp.mol_n_per_g, g * dp.mol_p_per_g]
        });
        let food = AlgaeFood {
            tan,
            no3: din - tan,
            po4,
            o2,
            rotting: rotted.map(|mol| mol / (area * dt_days)),
            iron: self.iron_in_water
                + if is_sand {
                    let (ix, iz) = scene.column(i);
                    let col = idx_2d(ix, iz, self.nx);
                    self.iron_from_sand.get(col).copied().unwrap_or(0.0)
                } else {
                    0.0
                },
            held,
            cover: std::array::from_fn(|a| prev_algae[a * n + i]),
        };
        let rates = eval_patch_algae_rates(
            peak_par,
            red_blue_ratio,
            light_mult,
            &food,
            self.silicate_umol_l,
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
        // Turf and mats grow over living crust, which slows them (`CRUST_SLOWS`) and keeps their
        // spores off. It does not close the ground to them as well: that would count it twice
        let open_space_diat =
            (1.0 - prev_alg_sum - spreading::CRUST_STOPS_DIATOMS * cca_c).clamp(0.0, 1.0);
        let open_space_overgrow = (1.0 - prev_alg_sum).clamp(0.0, 1.0);

        let mut patch_o2_mol = 0.0_f32;
        let mut patch_biomass_growth_g = 0.0_f32;
        let mut fixing_g = 0.0_f32;

        for a in 0..N_ALGAE_TYPES {
            let c_a = prev_algae[a * n + i];
            let g = if a == ALGAE_DIATOM {
                rates.growth_per_day[a]
            } else {
                rates.growth_per_day[a] * (1.0 - spreading::CRUST_SLOWS * cca_c)
            };
            let l = rates.loss_per_day[a];
            let space = if a == ALGAE_DIATOM {
                open_space_diat
            } else {
                open_space_overgrow
            };

            // Local logistic expansion
            // The growth measured on mats includes their creeping, so what they put into it is taken off
            let stays = if a == ALGAE_CYANO {
                1.0 - spreading::FROM_NEIGHBOURS[a]
            } else {
                1.0
            };
            let mut dc = c_a * g * space * stays * dt_days;

            // CSR neighbor vegetative/mat spread
            if space > spreading::LEAST_ROOM && g > spreading::LEAST_GROWTH {
                let (nbr_sum, nbr_cnt) = cover_around(&prev_algae[a * n..], spot, patches);
                if nbr_cnt > 0 && nbr_sum > spreading::LEAST_NEIGHBOURS {
                    dc += spreading::FROM_NEIGHBOURS[a]
                        * (nbr_sum / nbr_cnt as f32)
                        * g
                        * space
                        * dt_days;
                }
            }

            // Waterborne spore/filament colonization when local niche is strongly favorable
            if c_a < spreading::SPORES_BELOW
                && space > spreading::SPORES_ROOM
                && g > spreading::SPORES_GROWTH
            {
                let h = hash_u32((i as u32).wrapping_mul(SPORE_SALT) ^ ((a as u32) * ALGA_SALT));
                if unit_16(h) < spreading::SPORES_PATCHES {
                    // Hardly any spores settle near living coralline (Vermeij et al. 2011)
                    let settle = if a == ALGAE_DIATOM { 1.0 } else { 1.0 - cca_c };
                    dc += spreading::SPORES * g * space * settle.max(0.0) * dt_days;
                }
            }

            // Natural senescence + microfauna grazing on diatoms
            let pod_graze = spreading::EATEN_BY_PODS[a] * self.pods_density[i];
            let worms = if a == ALGAE_CYANO && is_sand {
                let (ix, iz) = scene.column(i);
                let col = idx_2d(ix, iz, self.nx);
                // At night a mat has no oxygen left down to the ground (Brocke et al. 2015), which keeps
                // them away (Fenchel 1998): they come from the bare sand around it
                spreading::MATS_BROKEN_BY_WORMS * self.infauna_density[col] * (1.0 - c_a)
            } else {
                0.0
            };
            let loss_dc = c_a * (l + pod_graze + worms) * dt_days;
            let net_dc = dc - loss_dc;
            let new_c = (c_a + net_dc).clamp(0.0, 1.0);
            next_algae[a * n + i] = new_c;

            // Biomass density per 100% cover (`g dry mass / m^2`)
            let dry_g_per_m2 = FILM_G_M2[a];
            if dc > 0.0 {
                let dg = dc * area * dry_g_per_m2;
                patch_biomass_growth_g += dg;
                if a == ALGAE_CYANO {
                    fixing_g = dg * rates.fixed_n;
                }
                if a == ALGAE_DIATOM {
                    total_diatom_si_uptake_mol += (dg * SI_PER_G) as f64;
                }
            }
            if loss_dc > 0.0 && matches!(mat, PatchMaterial::LiveRock | PatchMaterial::SandTop) {
                // Dead algae become waste
                self.detritus_g_m2[i] = (self.detritus_g_m2[i]
                    + loss_dc * dry_g_per_m2 * DEAD_ALGAE_LEFT)
                    .min(MOST_WASTE_G_M2);
            }
            if c_a > LEAST_COVER {
                patch_o2_mol += c_a * area * rates.net_o2_mol_m2_day[a] * dt_days;
                if a == ALGAE_CYANO {
                    // Out of the carbon they have taken up
                    water
                        .flux
                        .give(SP_DOC, bidx, c_a * area * rates.leaked_c * dt_days);
                }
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
        self.cca_shade_index[i] = (DIATOM_SHADE * next_algae[ALGAE_DIATOM * n + i]
            + TURF_SHADE * next_algae[ALGAE_TURF * n + i]
            + TURF_SHADE * next_algae[ALGAE_CYANO * n + i]
            + TURF_SHADE * (1.0 - under_hair))
            .clamp(0.0, 1.0);

        // Couple lower algae photosynthesis & Redfield nutrient assimilation into bulk chemistry
        if patch_o2_mol.abs() > 1e-12 {
            water.flux.fix_carbon(bidx, patch_o2_mol);
        }
        if patch_biomass_growth_g > 1e-9 {
            self.feed_film(spot, patch_biomass_growth_g, fixing_g, water);
        }
        total_diatom_si_uptake_mol
    }

    /// Takes from the water what `growth_g` of film algae are made of. `fixing_g` of them take their nitrogen from
    /// the air.
    fn feed_film(&mut self, spot: &Spot, growth_g: f32, fixing_g: f32, water: &mut Water) {
        let Spot { bidx, tan, din, .. } = *spot;
        let dp = self.detritus_params;
        // Nitrogen from the air comes without a charge and leaves the water as it is
        let n_fixed = fixing_g * dp.mol_n_per_g * FILM_NP as f32;
        self.fixed_n_mol += n_fixed as f64;
        let n_req = growth_g * dp.mol_n_per_g * FILM_NP as f32 - n_fixed;
        let p_req = growth_g * dp.mol_p_per_g * FILM_NP as f32;
        let as_tan = n_req * ammonium_share(tan, din - tan);
        water.flux.take(SP_TAN, bidx, as_tan);
        water.flux.take(SP_NO3, bidx, n_req - as_tan);
        water.flux.take(SP_PO4, bidx, p_req);
        water.flux.give(SP_TA, bidx, n_req - 2.0 * as_tan + p_req);
    }

    /// Epiphytic Microfauna (Copepods & Amphipods) on a patch with this cover of diatoms.
    fn breed_pods(&mut self, spot: &Spot, diatoms: f32, dt_days: f32) {
        let Spot {
            i,
            mat,
            o2,
            h2s,
            shear,
            ..
        } = *spot;
        let food = (self.detritus_g_m2[i] * pods::WASTE + diatoms * pods::DIATOMS)
            .clamp(0.0, pods::MOST_FOOD);
        let shelter = if mat == PatchMaterial::LiveRock {
            1.0
        } else {
            pods::ON_SAND
        } / (1.0 + (shear / pods::HALF_SHEAR_PA).powi(2));
        let env_ok = monod(o2, pods::HALF_O2) / (1.0 + (h2s / pods::HALF_H2S).powi(2));
        let target_pods =
            (pods::UNFED + pods::FED * monod(food, pods::HALF_FOOD)) * shelter * env_ok;
        let p_cur = self.pods_density[i];
        let p_rate = pods::PER_DAY * dt_days;
        self.pods_density[i] = (p_cur + (target_pods - p_cur) * p_rate.min(pods::MOST_PER_STEP))
            .clamp(pods::LEAST, 1.0);
    }

    /// Discrete Grazing Snails (Geodesic Chemotaxis, Multi-Hop Grazing & Sand Stirring).
    fn snails_graze(&mut self, scene: &Scene, water: &mut Water) {
        let Scene {
            baked,
            flow,
            chem,
            bulk_temp_c,
            dt_s,
            dt_days,
            ..
        } = *scene;
        let patches = &baked.patches;
        let n_bulk = chem.bulk_dims.len();
        let nori_at = self.nori_patch(baked);

        // Decay previous sand-snail bioturbation stir impulse (~12h relaxation)
        let stir_decay = (-dt_days * STIR_FADES_PER_DAY).exp();
        for s in &mut self.snail_stir {
            *s *= stir_decay;
        }

        // Compute tank-average environmental stress for snail vigor
        let mut hops_per_step = ((dt_s / HOP_S).round() as usize).clamp(1, MOST_HOPS);
        if dt_s < VIEWER_STEP_S {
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
            let o2_mg_l = chem.conc[SP_O2 * n_bulk + bidx0] * molar_mass::O2;
            let h2s_mg_l = chem.conc[SP_H2S * n_bulk + bidx0] * molar_mass::H2S;

            let traits = species.traits();
            let health = self.snails[s_idx].health;

            // Walk along CSR graph during macro-steps
            let vigour = VIGOUR_WEAK + VIGOUR_HEALTHY * health;
            // A small snail clears its share of what a grown one does
            let scale = self.snails[s_idx].shell_scale;
            let clears_m2 = traits.graze_m2_per_day * vigour * scale * scale * dt_days;
            // It walks on to fresh ground as often as that takes
            let mut visit_count = (hops_per_step * traits.strides).max(1);
            if hops_per_step > 0 {
                let here = self.snails[s_idx].patch_idx;
                let swath_m2 = self.swath_m2(here, baked);
                visit_count =
                    visit_count.max((clears_m2 / (MOST_CLEARED * swath_m2)).ceil() as usize);
            }

            let appetite_g = self.snails[s_idx].appetite_g(dt_days);
            let absorbed = self.snails[s_idx].absorbed();
            let mut total_eaten_g = 0.0_f32;
            let soft = self.snails[s_idx].shell_is_soft();
            // What it has plucked off the seaweeds this hour
            let mut plucked = self.life.plucked_g.iter();
            if let Some(&(_, g)) = plucked.find(|(id, _)| *id == snail_id) {
                let p = self.snails[s_idx].patch_idx;
                total_eaten_g += g;
                self.detritus_g_m2[p] += g * (1.0 - absorbed) / patches.area_m2[p].max(1e-6);
            }
            if traits.combs_l_per_h > 0.0 && !(species.nocturnal() && self.daylight) {
                let size = self.snails[s_idx].shell_scale;
                let litres = traits.combs_l_per_h * size * size * HOURS_PER_DAY * dt_days;
                let drifting = self.suspended_detritus_g + self.drifting_waste_g;
                let share = (1.0 - (-litres / water_l(baked, flow)).exp())
                    .min(appetite_g / drifting.max(1e-9));
                let caught = self.take_drifting(share);
                total_eaten_g += caught;
                let at = self.snails[s_idx].patch_idx;
                self.detritus_g_m2[at] += caught * (1.0 - absorbed) / patches.area_m2[at].max(1e-6);
            }
            let grazing = Grazing {
                appetite_g,
                absorbed,
                clears_m2,
                visit_count,
                nori_at,
            };
            for step_k in 0..visit_count {
                let hiding = species.nocturnal() && self.daylight;
                let at = self.snails[s_idx].patch_idx;
                let settled = match species {
                    _ if species.nocturnal() => hiding && trail!(self, species).1[at] >= 1.0,
                    // Buried, or at its meal
                    SnailSpecies::Nassarius => {
                        let smell = self.nassarius_scent[at];
                        let up = self.snails[s_idx].stays_up(smell, self.daylight);
                        if hops_per_step > 0 {
                            self.snails[s_idx].emerged = up as u8 as f32;
                        }
                        let q = patches.pos(at);
                        let morsels = &self.life.morsels;
                        !up || meal_at(morsels, q, snail_id, &snail_positions, false, baked)
                            .is_some()
                    }
                    _ => false,
                };
                if hops_per_step > 0 && step_k > 0 && !settled && !soft {
                    self.crawl_on(s_idx, scene, &snail_positions);
                }

                if hiding || soft {
                    continue;
                }
                let p = self.snails[s_idx].patch_idx;
                self.eat_around(s_idx, &grazing, &mut total_eaten_g, scene, water);

                // Sand snails actively stir the upper sand column as they plow through coral rubble!
                let on_sand = PatchMaterial::from_u8(patches.material[p]) == PatchMaterial::SandTop;
                if (species.on_sand() || species.on_legs() && on_sand)
                    && !(species == SnailSpecies::Nassarius && settled)
                {
                    let (ix, iz) = scene.column(p);
                    let col = idx_2d(ix, iz, self.nx);
                    self.snail_stir[col] = (self.snail_stir[col]
                        + STIR * vigour * scale * scale * hops_per_step.max(1) as f32
                            / visit_count as f32)
                        .min(MOST_STIR);
                }
            }

            // Sync world pose & shared position list after macro-step hops
            let snail = &mut self.snails[s_idx];
            if hops_per_step > 0 {
                let p = snail.patch_idx;
                snail.pos = patches.pos(p);
                snail.normal = patches.normal(p);
                if let Some(entry) = snail_positions.iter_mut().find(|(_, id)| *id == snail_id) {
                    entry.0 = snail.pos;
                }
            }

            // Tissue, shell and eggs from what it ate, then its health
            self.metabolize(
                s_idx,
                total_eaten_g,
                &Day {
                    dt_days,
                    temp_c: temp,
                    ta: chem.conc[SP_TA * n_bulk + bidx0],
                    cell: bidx0,
                },
                water,
            );
            let nh3_harm = nh3_harm_per_day(chem.nh3_mg_l(bidx0, temp), NH3_LC50_INVERTEBRATE);
            feel_the_water(
                &mut self.snails[s_idx],
                temp,
                o2_mg_l,
                h2s_mg_l,
                nh3_harm,
                dt_days,
            );
        }
    }

    /// A snail goes on to the next patch.
    fn crawl_on(&mut self, s_idx: usize, scene: &Scene, snail_positions: &[([f32; 3], u32)]) {
        let Scene {
            baked,
            glass_policy,
            ..
        } = *scene;
        let patches = &baked.patches;
        let (species, snail_id) = (self.snails[s_idx].species, self.snails[s_idx].id);
        let cur_p = self.snails[s_idx].patch_idx;
        let last_p = self.snails[s_idx].last_patch_idx;
        let cur_h = self.snails[s_idx].heading;
        let mut rng = self.snails[s_idx].rng_state;
        let climbed = self.climbed(glass_policy);
        let next_p = {
            let (walk_mask, scent) = trail!(self, species);
            pick_next_snail_patch(
                snail_id,
                species,
                cur_p,
                last_p,
                cur_h,
                &mut rng,
                baked,
                climbed,
                walk_mask,
                scent,
                snail_positions,
            )
        };
        self.snails[s_idx].rng_state = rng;
        let step_dir = [
            patches.pos_x[next_p] - patches.pos_x[cur_p],
            patches.pos_y[next_p] - patches.pos_y[cur_p],
            patches.pos_z[next_p] - patches.pos_z[cur_p],
        ];
        let slen =
            (step_dir[0] * step_dir[0] + step_dir[1] * step_dir[1] + step_dir[2] * step_dir[2])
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

    /// A snail eats what it finds where it is: nori, then morsels, then what grows and lies around it. It adds what
    /// it has eaten to `total_eaten_g`.
    fn eat_around(
        &mut self,
        s_idx: usize,
        grazing: &Grazing,
        total_eaten_g: &mut f32,
        scene: &Scene,
        water: &mut Water,
    ) {
        let Scene {
            baked,
            glass_policy,
            ..
        } = *scene;
        let Grazing {
            appetite_g,
            absorbed,
            clears_m2,
            visit_count,
            nori_at,
        } = *grazing;
        let (n, dp, patches) = (self.n_patches, self.detritus_params, &baked.patches);
        let species = self.snails[s_idx].species;
        let traits = species.traits();
        let p = self.snails[s_idx].patch_idx;
        let area = patches.area_m2[p].max(1e-6);
        let mut wants_g = appetite_g - *total_eaten_g;

        // Nori first: it holds far more than any film
        let mut at_nori = false;
        if species.climbs_glass() && self.life.nori_g > 0.0 {
            if let Some(at) = nori_at {
                let d2 = (patches.pos_x[p] - patches.pos_x[at]).powi(2)
                    + (patches.pos_y[p] - patches.pos_y[at]).powi(2)
                    + (patches.pos_z[p] - patches.pos_z[at]).powi(2);
                at_nori = d2 < NORI_REACH_M.powi(2);
                if at_nori {
                    let bite = wants_g
                        .min(NORI_PACE * appetite_g / visit_count as f32)
                        .clamp(0.0, self.life.nori_g);
                    self.life.nori_g -= bite;
                    wants_g -= bite;
                    *total_eaten_g += bite;
                    self.detritus_g_m2[p] += bite * (1.0 - absorbed) / area;
                }
            }
        }

        if species.scavenges() && wants_g > 0.0 {
            let meal = self.eat_morsels(p, wants_g, baked);
            if meal > 0.0 {
                wants_g -= meal;
                *total_eaten_g += meal;
                self.detritus_g_m2[p] += meal * (1.0 - absorbed) / area;
            }
        }

        // Graze current patch + immediate walkable neighborhood (represents grazing swath width!)
        let mut graze_targets = [p; SWATH_PATCHES];
        let mut n_targets = 1usize;
        for &nb in patches.neighbors(p) {
            if n_targets >= graze_targets.len() {
                break;
            }
            let nb_i = nb as usize;
            // Hair algae stand out of the pits that are too narrow for it
            if self.is_patch_walkable_checked(species, nb_i, baked, glass_policy)
                || self.hair_g_m2[nb_i] > OUT_OF_PITS_G_M2
            {
                graze_targets[n_targets] = nb_i;
                n_targets += 1;
            }
        }

        let clear_per_patch = clears_m2 / visit_count as f32 / n_targets as f32;

        let hair_food = crate::hair_algae::detritus_per_g(&dp);
        // What it could take off each patch: share of the diatoms, turf, cyano, detritus, film
        // and hair algae
        let mut bites = [[0.0_f32; 6]; SWATH_PATCHES];
        let mut offered_g = 0.0_f32;
        for (bite, &tp) in bites.iter_mut().zip(&graze_targets[..n_targets]) {
            let tp_area = patches.area_m2[tp].max(1e-6);
            let frac_cap = (clear_per_patch / tp_area).clamp(0.0, MOST_CLEARED);
            let pit = tp != p && !self.is_patch_walkable_checked(species, tp, baked, glass_policy);
            for (a, b) in bite.iter_mut().enumerate() {
                if pit && a != 5 {
                    continue;
                }
                *b = (frac_cap * traits.bite[a]).min(1.0);
                let g_m2 = match a {
                    3 => self.detritus_g_m2[tp],
                    4 => self.film_in_reach(tp),
                    5 => self.hair_g_m2[tp] * hair_food,
                    _ => self.algae_cover[a * n + tp] * FILM_G_M2[a],
                };
                offered_g += *b * g_m2 * tp_area;
            }
        }
        let share = (wants_g / offered_g.max(1e-12)).clamp(0.0, 1.0);
        let mut eaten_here_g = 0.0_f32;
        for (bite, &tp) in bites.iter().zip(&graze_targets[..n_targets]) {
            let tp_area = patches.area_m2[tp].max(1e-6);
            for a in 0..N_ALGAE_TYPES {
                let cover = &mut self.algae_cover[a * n + tp];
                let gone = *cover * bite[a] * share;
                *cover -= gone;
                eaten_here_g += gone * FILM_G_M2[a] * tp_area;
                self.cumulative_grazed_m2 += (gone * tp_area) as f64;
            }
            let gone = self.detritus_g_m2[tp] * bite[3] * share;
            self.detritus_g_m2[tp] -= gone;
            eaten_here_g += gone * tp_area;
            let gone = self.film_in_reach(tp) * bite[4] * share;
            self.life.film_g_m2[tp] -= gone;
            eaten_here_g += gone * tp_area;
            // Filaments are cut near the base: more comes off than it eats
            let cut = self.hair_g_m2[tp] * bite[5];
            let gone = cut * share.max(crate::hair_algae::CUT_LOOSE);
            self.hair_g_m2[tp] -= gone;
            let cell = patches.bulk_cell_idx[tp] as usize;
            let solid = Self::break_up_hair(cell, gone * tp_area, water);
            let eaten = solid * (cut * share / gone.max(1e-12)).min(1.0);
            eaten_here_g += eaten;
            self.detritus_g_m2[tp] += (solid - eaten) / tp_area;
            self.refresh_cover_sums(tp);
            // Dim local scent immediately so the snail advances along the algae margin;
            // it stays with the nori
            let (_, scent) = trail!(self, species, mut);
            if !at_nori && species != SnailSpecies::Nassarius {
                scent[tp] *= smell::GRAZED;
            }
        }
        *total_eaten_g += eaten_here_g;
        self.detritus_g_m2[p] += eaten_here_g * (1.0 - absorbed) / area;
    }

    /// Sand-Bed Meiofauna Dynamics & Jaubert Bioturbation Coupling.
    fn live_in_sand(&mut self, scene: &Scene, sand_chem: &mut SandBedChemState, tops: &SandTops) {
        let Scene {
            baked,
            bed,
            dt_days,
            ..
        } = *scene;
        let dp = self.detritus_params;
        // Mucus on the sand turns into dissolved matter within a day. The small animals eat it as it
        // comes, so it counts as the store of waste that would yield as much food a day.
        let open_sand: f32 = baked
            .sand_open_fraction
            .iter()
            .filter(|&&o| o > OPEN_SAND_FRAC)
            .sum();
        let mucus_c = if open_sand > 0.0 {
            self.mucus_c_mol * (1.0 - (-MUCUS_DECAY_PER_DAY * dt_days).exp()) as f64
        } else {
            0.0
        };
        self.mucus_c_mol -= mucus_c;
        let mucus_c = mucus_c as f32 / open_sand.max(1e-6);
        let as_waste_g = 1.0 / (dp.mol_c_per_g * dt_days * WASTE_DECAY_PER_DAY);

        for iz in 0..self.nz {
            for ix in 0..self.nx {
                self.multiply_infauna((ix, iz), mucus_c, as_waste_g, scene, sand_chem, tops);
                let col = idx_2d(ix, iz, self.nx);
                sand_chem.carry_by_worms(bed, col, self.infauna_density[col], dt_days);
                self.pump_and_stir((ix, iz), scene, sand_chem);
            }
        }
    }

    /// The small animals in a column of sand multiply or die back. `mucus_c` (`mol/m^2` of open sand) rots there,
    /// and `as_waste_g` is how much waste feeds them as well as a `mol` of it.
    fn multiply_infauna(
        &mut self,
        (ix, iz): (usize, usize),
        mucus_c: f32,
        as_waste_g: f32,
        scene: &Scene,
        sand_chem: &mut SandBedChemState,
        tops: &SandTops,
    ) {
        let Scene {
            baked,
            bed,
            dt_days,
            ..
        } = *scene;
        let n_layers = sand_chem.dims.total_layers();
        let n_sand = sand_chem.dims.len();
        let sub_k = n_layers.saturating_sub(3);
        let col = idx_2d(ix, iz, self.nx);
        let open = baked.sand_open_fraction[col];
        if open <= OPEN_SAND_FRAC {
            self.infauna_density[col] *= (-infauna::BURIED_PER_DAY * dt_days).exp();
            return;
        }
        let s_top = idx_sand(ix, sub_k, iz, self.nx, self.nz);
        // Worms breathe the tank water that they pump down their burrows
        let o2_mg_l = if tops.patches[col] > 0 {
            tops.o2[col] / tops.patches[col] as f32 * molar_mass::O2
        } else {
            sand_chem.conc[SP_O2 * n_sand + s_top] * molar_mass::O2
        };
        let h2s_mg_l = sand_chem.conc[SP_H2S * n_sand + s_top] * molar_mass::H2S;
        let food = if tops.patches[col] > 0 {
            tops.food[col] / tops.patches[col] as f32
        } else {
            infauna::FOOD_UNSEEN
        };
        // Waste in the sand feeds them as well
        let area = sand_chem.dims.dx_horiz * sand_chem.dims.dx_horiz;
        let buried: f32 = (1..n_layers)
            .map(|k| sand_chem.buried_detritus_g[idx_sand(ix, k, iz, self.nx, self.nz)])
            .sum();
        let mucus_c = mucus_c * open;
        for (cell, share) in burial_shares(sand_chem, bed, col) {
            let water = sand_chem.layer_pore_volume(bed, 1);
            sand_chem.conc[SP_DOC * n_sand + cell] += mucus_c * share / water;
        }
        let food = food + (buried + mucus_c * as_waste_g) / area;
        // Meiofauna thrive in well-oxygenated coarse sand with organic food; die back if H2S rises!
        let f_o2 = monod(o2_mg_l, infauna::HALF_O2_MG_L).clamp(0.0, 1.0);
        let f_tox = 1.0 / (1.0 + (h2s_mg_l / infauna::HALF_H2S_MG_L).powi(2));
        let [least, most] = infauna::GRAIN_LIMITS;
        let f_grain = (bed.grain_diameter_mm / infauna::GRAIN_MM).clamp(least, most);
        let f_food = (infauna::FOOD_LOW + food) / (infauna::FOOD_HIGH + food);
        let target_inf = (open * f_o2 * f_tox * f_grain * f_food).clamp(infauna::LEAST, 1.0);
        // They multiply up to what the sand can feed, from the few that drift over
        // from the rock (rates assumed)
        let cur = self.infauna_density[col].max(INFAUNA_DRIFTING);
        let gained = if cur < target_inf {
            INFAUNA_GROWTH_PER_DAY * cur * (1.0 - cur / target_inf)
        } else {
            infauna::DECLINE_PER_DAY * (target_inf - cur)
        };
        self.infauna_density[col] = (cur + gained * dt_days).clamp(0.0, 1.0);
    }

    /// The small animals and the snails mix the sand of a column, and worms pump water into it.
    fn pump_and_stir(
        &self,
        (ix, iz): (usize, usize),
        scene: &Scene,
        sand_chem: &mut SandBedChemState,
    ) {
        let Scene { baked, bed, .. } = *scene;
        let n_layers = sand_chem.dims.total_layers();
        let n_sand = sand_chem.dims.len();
        let dy_sand = bed.layer_m(sand_chem.dims.n_sand_layers);
        let top_k = n_layers - 1;
        let col = idx_2d(ix, iz, self.nx);
        let open = baked.sand_open_fraction[col];

        // Worms pump tank water down their burrows, most of it near the surface
        let depth = |k: usize| ((top_k - k) as f32 + 0.5) * dy_sand;
        let reach = |k: usize| (-depth(k) / WORM_PUMPING_DEPTH_M).exp();
        let all: f32 = (1..n_layers).map(reach).sum();
        let area = sand_chem.dims.dx_horiz * sand_chem.dims.dx_horiz;
        let pumped = WORM_PUMPING_M_PER_DAY * self.infauna_density[col] * area / SECONDS_PER_DAY;
        sand_chem.burrow_flow.resize(n_sand, 0.0);
        for k in 1..n_layers {
            let i = idx_sand(ix, k, iz, self.nx, self.nz);
            sand_chem.burrow_flow[i] = if open > OPEN_SAND_FRAC && !sand_chem.rock[i] {
                pumped * reach(k) / all
            } else {
                0.0
            };
        }

        // Write coupled bioturbation diffusivity into Phase 2 Jaubert SandBedChemState!
        let inf = self.infauna_density[col];
        let stir = self.snail_stir[col];
        // Snails are too large for the screen in the sand
        let snails_reach = bed.screen_y().map_or(f32::MAX, |y| {
            bed.plenum_height_m + bed.sand_mean_depth_m - y
        });
        for k in 0..n_layers {
            let depth_below_top = if k == 0 {
                bed.sand_mean_depth_m + 0.5 * bed.plenum_height_m
            } else {
                ((top_k - k) as f32 + 0.5) * dy_sand
            };
            let sidx = idx_sand(ix, k, iz, self.nx, self.nz);
            sand_chem.bioturbation_diff[sidx] = bioturbation_diffusivity_m2_s(
                inf,
                depth_below_top,
                if depth_below_top < snails_reach {
                    stir
                } else {
                    0.0
                },
            );
        }
    }
}

/// Cover of an alga on the patches around one that are of the same kind as it: their sum, and how many they are.
fn cover_around(cover: &[f32], spot: &Spot, patches: &SurfacePatchGraph) -> (f32, u32) {
    let mut nbr_sum = 0.0_f32;
    let mut nbr_cnt = 0u32;
    for &nb in patches.neighbors(spot.i) {
        let nb_i = nb as usize;
        if PatchMaterial::from_u8(patches.material[nb_i]) == spot.mat {
            nbr_sum += cover[nb_i];
            nbr_cnt += 1;
        }
    }
    (nbr_sum, nbr_cnt)
}

/// Heat, cold, foul water and hunger wear a snail down; otherwise it recovers. `nh3_harm` is what ammonia does a day.
fn feel_the_water(
    snail: &mut SnailAgent,
    temp: f32,
    o2_mg_l: f32,
    h2s_mg_l: f32,
    nh3_harm: f32,
    dt_days: f32,
) {
    let mut stress = 0.0_f32;
    let [too_cold, too_warm] = harm::COMFORT_C;
    if temp < too_cold || temp > too_warm {
        stress += harm::HEAT;
    }
    if o2_mg_l < harm::O2_BELOW_MG_L {
        stress += (harm::O2_BELOW_MG_L - o2_mg_l) * harm::PER_O2;
    }
    stress += nh3_harm;
    if h2s_mg_l > harm::H2S_ABOVE_MG_L {
        stress += (h2s_mg_l - harm::H2S_ABOVE_MG_L) * harm::PER_H2S;
    }
    if stress > harm::BEARABLE {
        snail.health = (snail.health - stress * dt_days).clamp(0.0, 1.0);
    } else {
        snail.health =
            (snail.health + harm::RECOVERY_PER_DAY * snail.condition * dt_days).clamp(0.0, 1.0);
    }
    // Hunger weakens it, whatever the water is like
    let strength = (snail.condition - STARVED) / (WEAK - STARVED);
    snail.health = snail.health.min(strength.clamp(harm::HUNGRY, 1.0));
}
