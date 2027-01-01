//! One step of the chemistry: the pores of the rock, what comes into and goes out of the water, its exchange with the
//! air, and the transport through water and sand, which are solved together.

use super::*;

/// What a step sees of the tank and does not change.
#[derive(Clone, Copy)]
struct Scene<'a> {
    flow: &'a FlowFieldCache,
    darcy: &'a DarcyFlowCache,
    bed: &'a JaubertBedConfig,
    baked: &'a BakedAquascape,
    bulk_temp_c: &'a [f32],
    salinity_ppt: f32,
    dt_s: f32,
}

/// What comes into each cell of water and what is taken out of it, for each species.
struct Exchanges {
    /// Gains (`mol/m^3/s`).
    source_rates: Vec<f32>,
    /// Losses, as a first-order sink (`m^3/s`), and what was asked for (`mol`).
    sink_coeff: Vec<f32>,
    asked_mol: Vec<f32>,
}

const AIR_O2: usize = 0;
const AIR_CO2: usize = 1;
const AIR_H2S: usize = 2;

fn air_index(sp: usize) -> Option<usize> {
    match sp {
        SP_O2 => Some(AIR_O2),
        SP_DIC => Some(AIR_CO2),
        SP_H2S => Some(AIR_H2S),
        _ => None,
    }
}

/// Exchange of the cells at the surface with the air, for the gases by [`air_index`]: a first-order loss (`m^3/s`)
/// and a supply (`mol/s`), both part of the implicit solve.
struct Air {
    lost: [Vec<f64>; 3],
    supplied: [Vec<f64>; 3],
}

/// The system of one species: `m x = rhs`.
struct Transport {
    m: CoupledMatrix,
    rhs: Vec<f64>,
    x: Vec<f64>,
}

impl BulkChemState {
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
        let scene = Scene {
            flow,
            darcy,
            bed,
            baked,
            bulk_temp_c,
            salinity_ppt,
            dt_s,
        };
        let rock_flux_mol = self.step_rock(&scene);
        let mut exchanges = self.book_fluxes(&scene, external_flux_mol, &rock_flux_mol);
        self.add_turnover(&scene, sim_time_s, &mut exchanges.source_rates);
        let air = self.exchange_with_air(&scene);
        self.swap_through_burrows(&scene, sand);
        self.transport(&scene, sand, &exchanges, &air);
        self.refresh_carbonate(&scene);
    }

    /// Live-rock 4-shell radial diffusion & redox biofiltration (parallel across rock patches). Returns what the rock
    /// gives to each cell of water (`mol`).
    fn step_rock(&mut self, scene: &Scene) -> Vec<f32> {
        let Scene {
            flow,
            bulk_temp_c,
            salinity_ppt,
            dt_s,
            ..
        } = *scene;
        let n_bulk = self.bulk_dims.len();
        let n_rock = self.rock_patch_indices.len();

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

                let shell_pore_vol = area * dr * ROCK_POROSITY;

                // The outermost pores use up in minutes what diffuses in, so exchange and reactions take
                // turns at a step much shorter than the hour of the rest
                let steps = (dt_s / ROCK_STEP_S).ceil().max(1.0);
                let step_s = dt_s / steps;
                for _ in 0..steps as usize {
                    // Implicit 4-shell radial diffusion per species (coupled to bulk water through DBL)
                    let k_dbl = (DBL_DIFFUSIVITY / dbl).min(FASTEST_EXCHANGE_M_S);
                    for (sp, flux) in flux_to_water.iter_mut().enumerate() {
                        let c_w = self.conc[sp * n_bulk + b_idx].max(0.0);
                        // Exact conservative exchange with bulk water (unconditionally bounded for any step_s!)
                        *flux += soak_shells(rc, sp, c_w, k_dbl, dr, step_s) * shell_pore_vol;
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
        rock_bulk_flux
    }

    /// External fluxes (Jaubert sand bed + CCA + ecology) + live-rock pore fluxes.
    /// Gains are explicit sources. Losses become implicit first-order sinks
    /// (`k = loss / c_old`), so a cell can never be driven negative; the moles actually
    /// removed are then `k c_new dt`, and any difference from the requested loss is
    /// tallied in `exchange_defect_mol` instead of being silently created or destroyed.
    fn book_fluxes(
        &self,
        scene: &Scene,
        external_flux_mol: &[f32],
        rock_bulk_flux: &[f32],
    ) -> Exchanges {
        let Scene { flow, dt_s, .. } = *scene;
        let n_bulk = self.bulk_dims.len();
        let cell_vol = self.bulk_dims.dx * self.bulk_dims.dx * self.bulk_dims.dx;
        let mut source_rates = vec![0.0_f32; N_SPECIES * n_bulk];
        let mut sink_coeff = vec![0.0_f32; N_SPECIES * n_bulk];
        let mut asked_mol = vec![0.0_f32; N_SPECIES * n_bulk];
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
                    asked_mol[off + i] = -total_mol;
                }
            }
        }
        Exchanges {
            source_rates,
            sink_coeff,
            asked_mol,
        }
    }

    /// Startup live-rock curing & gentle ambient organic turnover distributed across open water, and what bacteria in
    /// the water burn.
    fn add_turnover(&self, scene: &Scene, sim_time_s: f64, source_rates: &mut [f32]) {
        let Scene {
            flow,
            bulk_temp_c,
            salinity_ppt,
            dt_s,
            ..
        } = *scene;
        let n_bulk = self.bulk_dims.len();
        let cell_vol = self.bulk_dims.dx * self.bulk_dims.dx * self.bulk_dims.dx;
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
    }

    /// Air-Water Gas Exchange (O2, CO2 & H2S) at top fluid layer driven by surface agitation.
    fn exchange_with_air(&self, scene: &Scene) -> Air {
        let Scene {
            flow,
            bulk_temp_c,
            salinity_ppt,
            ..
        } = *scene;
        let dims = self.bulk_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let (n_bulk, dx) = (dims.len(), dims.dx);
        let mut air_out = [(); 3].map(|_| vec![0.0_f64; n_bulk]);
        let mut air_in = [(); 3].map(|_| vec![0.0_f64; n_bulk]);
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
        Air {
            lost: air_out,
            supplied: air_in,
        }
    }

    /// Worms swap porewater for tank water through their burrows.
    fn swap_through_burrows(&mut self, scene: &Scene, sand: &mut SandBedChemState) {
        let Scene {
            flow,
            darcy,
            bed,
            dt_s,
            ..
        } = *scene;
        let n_bulk = self.bulk_dims.len();
        let cell_vol = self.bulk_dims.dx * self.bulk_dims.dx * self.bulk_dims.dx;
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
    }

    /// Coupled implicit transport of the water column AND the sand bed / plenum porewater.
    /// One M-matrix per species: bulk advection-diffusion on the bed-coupled circulation,
    /// Darcy advection + vertical dispersion in the sand, and the exchange through every
    /// open sand surface (water drawn down, porewater returned, diffusive pumping). Solving
    /// both domains together keeps the exchange exactly conservative and positive at any dt.
    fn transport(
        &mut self,
        scene: &Scene,
        sand: &mut SandBedChemState,
        exchanges: &Exchanges,
        air: &Air,
    ) {
        let Scene {
            flow,
            darcy,
            bed,
            baked,
            dt_s,
            ..
        } = *scene;
        let Exchanges {
            source_rates,
            sink_coeff,
            asked_mol,
        } = exchanges;
        let (n_bulk, n_sand) = (self.bulk_dims.len(), sand.dims.len());
        let n_tot = n_bulk + n_sand;
        let mixing = sand.porewater_mixing(baked, bed, darcy, &flow.bed_shear_pa);
        let (vol, m) = self.carried_by_the_water(scene, sand);

        let mut next_conc = self.conc.clone();
        let mut next_sand = sand.conc.clone();
        let mut transport: Vec<Transport> = (0..N_SPECIES)
            .into_par_iter()
            .map(|sp| {
                let off = sp * n_bulk;
                let mut m = m.clone();
                diffuse_in_sand(&mut m, &vol, &mixing, sand, scene, D_MOL[sp]);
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
                        m.diag[i] += air.lost[gas][i];
                        rhs[i] += air.supplied[gas][i];
                    }
                    x[i] = c_old;
                }
                Transport { m, rhs, x }
            })
            .collect();
        let blocks = self.solver_blocks(sand);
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
                        let requested = asked_mol[off + i] as f64;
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
        for (g, c) in air.lost[AIR_H2S].iter().zip(&self.conc[SP_H2S * n_bulk..]) {
            self.cumulative_h2s_to_air_mol += g * *c as f64 * dt_s as f64;
        }
    }

    /// Volume of each cell of water and of the sand (0 where it is closed), and what the currents and the turbulence
    /// carry between them, without the mixing in the sand.
    fn carried_by_the_water(
        &self,
        scene: &Scene,
        sand: &SandBedChemState,
    ) -> (Vec<f64>, CoupledMatrix) {
        let Scene {
            flow, darcy, bed, ..
        } = *scene;
        let dims = self.bulk_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let n_bulk = dims.len();
        let cell_vol = dims.dx * dims.dx * dims.dx;
        let diffusivity: Vec<f32> = flow
            .bulk_nu_turb
            .iter()
            .map(|&nt| STILL_WATER_DIFFUSIVITY + nt / TURBULENT_PRANDTL)
            .collect();
        let flux = flow.chem_face_fluxes();
        let sd = sand.dims;
        let snx = sd.nx as usize;
        let snz = sd.nz as usize;
        let n_layers = sd.total_layers();
        let n_tot = n_bulk + sd.len();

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
        (vol, m)
    }

    /// Recompute derived carbonate equilibrium (pH, Omega_arag, CO2*) across open water cells.
    fn refresh_carbonate(&mut self, scene: &Scene) {
        let Scene {
            flow,
            bulk_temp_c,
            salinity_ppt,
            ..
        } = *scene;
        let n_bulk = self.bulk_dims.len();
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
    }

    /// Blocks of the solver's coarse level: those of the water, and columns of sand.
    fn solver_blocks(&self, sand: &SandBedChemState) -> Vec<u32> {
        let (dims, sd) = (self.bulk_dims, sand.dims);
        let mut blocks = grid_blocks(&dims);
        let of_water = blocks.iter().max().map_or(0, |&b| b + 1);
        let columns = grid_blocks(&GridDims3D::new(sd.nx, 1, sd.nz, dims.dx, dims.origin));
        for _ in 0..sd.total_layers() {
            blocks.extend(columns.iter().map(|b| of_water + b));
        }
        blocks
    }
}

/// Implicit 4-shell radial diffusion of species `sp` through the pores `rc` of a piece of rock (coupled to bulk water
/// with `c_w` through DBL). Returns what they lose (`mol/m^3`, summed over the shells).
#[inline]
fn soak_shells(rc: &mut [f32], sp: usize, c_w: f32, k_dbl: f32, dr: f32, step_s: f32) -> f32 {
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
            let c_ext = (k_dbl / (dr * ROCK_POROSITY)) * step_s;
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
    let mut next = (r[N_ROCK_SHELLS - 1] / b[N_ROCK_SHELLS - 1].max(1e-12)).max(0.0);
    rc[(N_ROCK_SHELLS - 1) * N_SPECIES + sp] = next;
    let mut mass_after = next;
    for sh in (0..N_ROCK_SHELLS - 1).rev() {
        let v = ((r[sh] - c[sh] * next) / b[sh].max(1e-12)).max(0.0);
        rc[sh * N_SPECIES + sp] = v;
        mass_after += v;
        next = v;
    }
    mass_before - mass_after
}

/// Mixing and molecular diffusion through the porewater, for one solute with this diffusivity. `vol` is that of each
/// cell of water and sand.
fn diffuse_in_sand(
    m: &mut CoupledMatrix,
    vol: &[f64],
    mixing: &PorewaterMixing,
    sand: &SandBedChemState,
    scene: &Scene,
    d_mol: f32,
) {
    let Scene { darcy, baked, .. } = *scene;
    let n_bulk = vol.len() - sand.dims.len();
    let n_layers = sand.dims.total_layers();
    let (snx, snz) = (sand.dims.nx as usize, sand.dims.nz as usize);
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
}
