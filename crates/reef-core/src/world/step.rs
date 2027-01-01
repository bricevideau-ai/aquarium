//! One step of the world: who does what, in which order.

use super::*;
use crate::threads::Heavy;

impl ReefWorld {
    /// Advance decoupled slow simulation (thermal, Jaubert percolation/chemistry, CCA, and Phase 3 ecology).
    pub fn step_seconds(&mut self, dt_s: f32) -> WorldTelemetry {
        // Which tank is in front makes no difference to what happens
        if self.is_refugium() {
            self.switch_tanks();
            self.step_seconds(dt_s);
            self.switch_tanks();
            return self.telemetry();
        }
        // 0. A flow around the corals and the sand as they are now
        if matches!(&self.upkeep.job, Some(j) if j.due_s <= self.sim_time_s) {
            self.take_solved_flow();
        }
        self.follow_sand();
        self.watch_shape();
        let hour = self.hour_of_day();
        let light_now = self
            .config
            .light
            .photoperiod
            .mean_intensity(hour, dt_s / SECONDS_PER_HOUR);

        // 1. Thermal & evaporation
        let thermal = self
            .thermal
            .step(&self.config, &self.flow, hour, dt_s, false);

        // 2. Coupled biogeochemical exchange accumulator for bulk 2 cm water cells
        let n_bulk = self.baked.bulk_dims.len();
        let mut bulk_flux_mol = vec![0.0_f32; N_SPECIES * n_bulk];

        // 2a. 2.5D Jaubert sand bed + plenum redox ladder, aragonite dissolution & benthic input
        //     (porewater transport is solved together with the water column in step 2d)
        self.sand_chem.react(
            &self.config.bed,
            &self.thermal.sand_temp_c,
            self.thermal.current_salinity_ppt,
            &self.bulk_chem.reaction_params,
            dt_s,
        );

        self.sand_chem
            .settle_bacteria(&self.config.bed, self.bulk_chem.mean_bacteria(true), dt_s);

        // 2b. The tank is fed, and what grows below the canopy gets what light is left
        self.feed_fishes(hour, light_now, dt_s, &mut bulk_flux_mol);
        self.crabs_pluck(dt_s);
        self.macroalga.step(
            &self.flow,
            &self.light,
            &self.config.light,
            &self.bulk_chem,
            &self.thermal.temp_c,
            &|i| {
                let left = |s: &[f32]| s.get(i).copied().unwrap_or(1.0);
                left(&self.corals.patch_light) * left(&self.mat_corals.patch_light)
            },
            hour,
            dt_s,
            &mut bulk_flux_mol,
        );
        let shaded = self.light_on_the_ground();
        self.cca.step(
            &self.baked,
            &self.flow,
            shaded.as_ref().unwrap_or(&self.light),
            &self.config.light,
            &self.bulk_chem,
            &self.thermal.temp_c,
            &self.ecology.cca_shade_index,
            self.config.grown_glass(),
            hour,
            dt_s,
            &mut bulk_flux_mol,
        );

        // 2c. The animals and corals
        let snails_before = self.sand_snail_positions();
        self.refresh_iron(dt_s);
        self.step_ecology(shaded.as_ref(), hour, dt_s, &mut bulk_flux_mol);
        self.step_corals(light_now, dt_s, &mut bulk_flux_mol);
        self.step_grazers(light_now, dt_s, &mut bulk_flux_mol);
        self.step_shrimps(light_now, dt_s, &mut bulk_flux_mol);
        self.move_sand(&snails_before, light_now, dt_s);

        // 2d. Coupled water-column + sand-bed transport of all 11 species, live-rock 1D pore
        //     shells, and air-water gas exchange
        self.slow_air();
        let heavy = Heavy::begin();
        self.bulk_chem.step(
            &self.flow,
            &self.darcy,
            &mut self.sand_chem,
            &self.config.bed,
            &self.baked,
            &self.thermal.temp_c,
            self.thermal.current_salinity_ppt,
            self.sim_time_s,
            &bulk_flux_mol,
            dt_s,
        );
        drop(heavy);
        self.share_shortfall(dt_s);

        // 2e. Filters and care
        let made: f64 = bulk_flux_mol[SP_DOC * n_bulk..(SP_DOC + 1) * n_bulk]
            .iter()
            .map(|&mol| mol.max(0.0) as f64)
            .sum();
        let warmth = [thermal.mean_water_temp_c, self.thermal.current_salinity_ppt];
        self.skim(made, warmth, dt_s);
        self.step_film(dt_s);

        self.hold_water(warmth, dt_s);
        let before = self.sim_time_s;
        self.sim_time_s += dt_s as f64;
        self.clean_glass(before);
        self.care_for_water(dt_s);
        self.step_refugium(dt_s);
        self.telemetry_from_thermal(thermal)
    }

    /// Food goes in. Fishes snap it up before the corals, the skimmer or the sand get to it; they grow and visit the
    /// cleaner shrimps.
    fn feed_fishes(&mut self, hour: f32, light_now: f32, dt_s: f32, flux: &mut [f32]) {
        self.ecology.feed(
            &self.baked,
            &self.flow,
            &self.config.light,
            self.config.feeding,
            hour,
            self.sim_time_s / SECONDS_PER_DAY as f64,
            dt_s,
        );
        if !self.fishes.fishes.is_empty() {
            self.prepare_fishes();
            self.fishes.step(
                &mut Waters {
                    flow: &self.flow,
                    baked: &self.baked,
                    chem: &self.bulk_chem,
                    temp_c: &self.thermal.temp_c,
                    salinity_ppt: self.thermal.current_salinity_ppt,
                    light: &self.light,
                    ecology: &mut self.ecology,
                    macroalga: &mut self.macroalga,
                    shrimps: &mut self.shrimps,
                },
                light_now,
                dt_s,
                flux,
            );
        }
    }

    /// The light that reaches the ground below the macroalgae, corals and settled animals, if there are any.
    fn light_on_the_ground(&self) -> Option<LightFieldCache> {
        let open = &self.light;
        let mut left = self.macroalga.shaded_light(open, &self.baked);
        left = (self.corals.shaded_light(left.as_ref().unwrap_or(open))).or(left);
        left = (self.mat_corals.shaded_light(left.as_ref().unwrap_or(open))).or(left);
        (self.settled.shaded_light(left.as_ref().unwrap_or(open))).or(left)
    }

    /// Once a day, the iron that the sand gives off.
    fn refresh_iron(&mut self, dt_s: f32) {
        let day_now = (self.sim_time_s / SECONDS_PER_DAY as f64).floor();
        let day_next = ((self.sim_time_s + dt_s as f64) / SECONDS_PER_DAY as f64).floor();
        if self.ecology.iron_from_sand.is_empty() || day_next > day_now {
            let open = &self.baked.sand_open_fraction;
            let iron =
                crate::iron::iron_from_sand(&self.sand_chem, &self.darcy, &self.config.bed, open);
            let column = self.sand_chem.dims.dx_horiz.powi(2);
            let all: f32 = iron.iter().zip(open).map(|(fe, o)| fe * o * column).sum();
            let ground: f32 = self.baked.patches.area_m2.iter().sum();
            self.ecology.iron_in_water = crate::iron::ESCAPES * all / ground.max(1e-3);
            self.ecology.iron_from_sand = iron;
        }
    }

    /// Detritus settling/mineralization, lower algae succession, microfauna bioturbation (coupling into
    /// `sand_chem.bioturbation_diff`), and grazing snails, on ground with this light (without: that of the open tank).
    fn step_ecology(
        &mut self,
        light: Option<&LightFieldCache>,
        hour: f32,
        dt_s: f32,
        flux: &mut [f32],
    ) {
        // Bodies lie among the pieces of food that hermit crabs and *Nassarius* look for
        let bodies = self.shrimps.bodies(&self.ecology.detritus_params);
        let own = self.ecology.life.morsels.len();
        self.ecology
            .life
            .morsels
            .extend(bodies.iter().map(|(_, m)| *m));
        self.ecology.step(
            &self.baked,
            &self.config.bed,
            &self.flow,
            light.unwrap_or(&self.light),
            &self.config.light,
            self.config.feeding,
            self.config.grown_glass(),
            &self.bulk_chem,
            &mut self.sand_chem,
            &self.cca,
            &self.thermal.temp_c,
            hour,
            self.sim_time_s / SECONDS_PER_DAY as f64,
            dt_s,
            flux,
        );
        self.ecology.life.plucked_g.clear();
        let shed = std::mem::take(&mut self.ecology.life.shed);
        self.shrimps
            .add_crab_molts(shed, &self.ecology.detritus_params);
        let left = self.ecology.life.morsels.drain(own..own + bodies.len());
        let bitten: Vec<_> = (bodies.iter().zip(left))
            .map(|(&(k, was), is)| (k, was.grams - is.grams))
            .collect();
        self.shrimps
            .gnaw(&bitten, &self.ecology.detritus_params, &self.baked, flux);
    }

    /// Anemones, clams and feather dusters feed and grow, then the corals.
    fn step_corals(&mut self, light_now: f32, dt_s: f32, flux: &mut [f32]) {
        if !self.settled.is_idle() {
            self.settled.step(
                &mut Reef {
                    baked: &self.baked,
                    flow: &self.flow,
                    light: &self.light,
                    chem: &self.bulk_chem,
                    temp_c: &self.thermal.temp_c,
                    light_mult: light_now,
                    shade: [&self.corals.patch_light, &self.mat_corals.patch_light],
                    ecology: &mut self.ecology,
                    macroalga: &mut self.macroalga,
                },
                dt_s,
                flux,
            );
            self.settled_look_around();
        }
        let corals_were = (self.corals.revision, self.mat_corals.revision);
        let mut site = ReefSite {
            baked: &self.baked,
            flow: &self.flow,
            light: &self.light,
            chem: &self.bulk_chem,
            temp_c: &self.thermal.temp_c,
            salinity_ppt: self.thermal.current_salinity_ppt,
            light_mult: light_now,
            photoperiod: &self.config.light.photoperiod,
            ecology: &mut self.ecology,
            macroalga: &mut self.macroalga,
            sand: &self.sand,
        };
        self.corals.step(&mut site, dt_s, flux);
        self.mat_corals.step(
            &mut site,
            &self.corals,
            &self.config.pumps,
            self.config.glass_algae_policy.back == PanePolicy::Natural,
            dt_s,
            flux,
        );
        if (self.corals.revision, self.mat_corals.revision) != corals_were {
            self.make_room_for_corals();
        }
    }

    /// Urchins browse the macroalga and scrape algae and corallines off rock and glass; sea cucumbers and sand stars
    /// work the sand.
    fn step_grazers(&mut self, light_now: f32, dt_s: f32, flux: &mut [f32]) {
        self.tell_urchins();
        let day = self.sim_days() as f32;
        self.urchins.step(
            &mut Pasture {
                baked: &self.baked,
                light: &self.light,
                chem: &self.bulk_chem,
                temp_c: &self.thermal.temp_c,
                macroalga: &mut self.macroalga,
                cca: &mut self.cca,
                ecology: &mut self.ecology,
                mat_corals: &mut self.mat_corals,
            },
            day,
            light_now,
            dt_s,
            flux,
        );

        // Sea cucumbers mop up the sand and leave it as pellets
        let mut flat = SandFlat {
            baked: &self.baked,
            bed: &self.config.bed,
            chem: &self.bulk_chem,
            temp_c: &self.thermal.temp_c,
            sand: &mut self.sand,
            sand_chem: &mut self.sand_chem,
            ecology: &mut self.ecology,
            macroalga: &mut self.macroalga,
        };
        self.cucumbers.step(&mut flat, day, dt_s, flux);
        // Sand stars plough through it and eat what lives there
        self.sand_stars.step(&mut flat, day, dt_s, flux);
    }

    /// Shrimps forage, hunt, molt and breed.
    fn step_shrimps(&mut self, light_now: f32, dt_s: f32, flux: &mut [f32]) {
        // What has died of the corals and the settled animals rots
        let mats = std::mem::take(&mut self.mat_corals.fallen);
        let settled = std::mem::take(&mut self.settled.fallen);
        for (patch, tissue) in (self.corals.fallen.drain(..).chain(mats)).chain(settled) {
            self.shrimps.lay_out_coral(tissue, patch, &self.baked);
        }

        if !self.shrimps.shrimps.is_empty() || !self.shrimps.remains.is_empty() {
            self.shrimps.prepare(
                &self.baked,
                &[
                    &self.corals.blocked,
                    &self.mat_corals.blocked,
                    &self.settled.blocked,
                ],
            );
            self.shrimps.step(
                &mut Haunt {
                    baked: &self.baked,
                    chem: &self.bulk_chem,
                    temp_c: &self.thermal.temp_c,
                    ecology: &mut self.ecology,
                    macroalga: &mut self.macroalga,
                },
                light_now,
                dt_s,
                flux,
            );
        }
    }

    /// Live sand surface: sand snails plough furrows along their path, then bed load, bioturbation creep, avalanches
    /// and the wall layers advance.
    fn move_sand(&mut self, snails_before: &[(u32, f32, f32)], light_now: f32, dt_s: f32) {
        self.plough_snail_trails(snails_before);
        let diggers = self.shrimps.diggers();
        if !diggers.is_empty() {
            self.prepare_fishes();
        }
        self.fishes
            .dig(&self.baked, &mut self.sand, &diggers, light_now, dt_s);
        let den = self.fishes.burrows().next().filter(|_| !diggers.is_empty());
        let mouth = den.map(|b| b.at(b.lip_m, 0.0, 0.0, |x, z| self.sand.height_at(x, z)));
        if let Some(mouth) = mouth {
            self.prepare_shrimps();
            self.shrimps.live_at(mouth, &self.baked);
        }
        self.sand.step(
            dt_s,
            &self.ecology.infauna_density,
            &self.ecology.snail_stir,
            self.ecology.nx,
            self.ecology.nz,
            self.baked.col_dims.dx,
        );
    }

    /// Settled animals, corals, then the macroalga, book what the water could really give them.
    fn share_shortfall(&mut self, dt_s: f32) {
        let n_bulk = self.baked.bulk_dims.len();
        let mut shortfall = std::mem::take(&mut self.bulk_chem.last_shortfall_mol);
        let (mats, plants) = (&self.mat_corals, &self.macroalga);
        let others = |cell: usize| {
            let (x, p) = (mats.asked_of(cell), plants.asked_of(cell));
            std::array::from_fn(|s| x[s] + p[s])
        };
        let with_corals = |cell: usize| {
            let (x, c) = (others(cell), self.corals.asked_of(cell));
            std::array::from_fn(|s| x[s] + c[s])
        };
        for (sp, mol) in self.settled.settle(&mut shortfall, with_corals, n_bulk) {
            self.bulk_chem.exchange_defect_mol[sp] -= mol;
        }
        for (sp, mol) in self.corals.settle(&mut shortfall, others, n_bulk) {
            self.bulk_chem.exchange_defect_mol[sp] -= mol;
        }
        for (sp, mol) in self
            .mat_corals
            .settle(&mut shortfall, &self.macroalga, n_bulk)
        {
            self.bulk_chem.exchange_defect_mol[sp] -= mol;
        }
        // The macroalgae grow on what the water could really give them
        let ground = self.open_ground();
        let missed = self.macroalga.settle(
            &mut shortfall,
            n_bulk,
            &self.config.pumps,
            &ground,
            &self.baked,
            &self.light,
            dt_s,
        );
        for (sp, mol) in missed {
            self.bulk_chem.exchange_defect_mol[sp] -= mol;
        }
    }

    /// What the reef has used up is dosed, what has built up is taken out, if the water is held. `warmth`: its
    /// temperature and salinity.
    fn hold_water(&mut self, warmth: [f32; 2], dt_s: f32) {
        let Some(held) = &self.config.held_water else {
            return;
        };
        let put_in = self.bulk_chem.hold(held, &self.flow, warmth, dt_s);
        for (sum, mol) in self.dosed_mol.iter_mut().zip(put_in) {
            *sum += mol;
        }
    }

    /// The panes are wiped when that has come due since the time `before`.
    fn clean_glass(&mut self, before: f64) {
        let now = self.sim_time_s;
        let due = |days: f32| {
            let every = days as f64 * SECONDS_PER_DAY as f64;
            every > 0.0 && (before / every).floor() < (now / every).floor()
        };
        if due(self.config.scrape_back_glass_days) {
            self.scrape_back_glass();
        }
        if due(self.config.wipe_glass_days) {
            self.wipe_glass();
        }
    }
}
