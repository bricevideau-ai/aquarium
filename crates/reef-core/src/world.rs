//! Top-level `ReefWorld` orchestrating Phase 0 bake, Phase 1 flow/light/thermal,
//! Phase 2 Jaubert 3D Darcy percolation, 11-species biogeochemistry, 3-morphotype CCA, and
//! Phase 3 feeding/detritus, 3-guild lower algae, microfauna bioturbation & grazing snails.

use std::collections::BTreeMap;

use reef_kernels::chem::{GUILD_NOB, N_GUILDS, N_SPECIES, SP_DOC};
use reef_kernels::units::{HOURS_PER_DAY, SECONDS_PER_DAY, SECONDS_PER_HOUR};
use reef_kernels::PatchMaterial;
use reef_procgen::{bake_aquascape, AquascapeField, BakedAquascape};

use crate::cca::{CcaState, CcaTelemetry};
use crate::chemistry::{BulkChemState, BulkChemTelemetry};
use crate::config::PanePolicy;
use crate::config::TankConfig;
use crate::coral::{CoralState, CoralTelemetry, ReefSite, StonySpecies};
use crate::coral_tubes::crowns;
use crate::cucumber::{CucumberState, CucumberTelemetry, SandFlat};
use crate::ecology::{
    cloud_water, leave_waste, split_waste, EcologyState, EcologyTelemetry, SnailSpecies,
};
use crate::fish::{FishSpecies, FishState, FishTelemetry, Waters};
use crate::flow::{solve_flow, solve_quasi_steady_flow, FlowFieldCache, FlowSolveOptions};
use crate::light::{solve_spectral_light, LightFieldCache, LightSolveOptions, N_BANDS};
use crate::macroalga::{MacroalgaState, MacroalgaTelemetry};
use crate::mat_coral::{MatCoralState, MatCoralTelemetry, MatSpecies};
use crate::obstruction::{water_cells, FlowJob, FlowUpkeep, WaterShape, TAKES_OVER_AFTER_S};
use crate::percolation::{
    solve_darcy_flow, solve_jaubert_darcy_flow, DarcyFlowCache, SandBedChemState,
};
use crate::pumps::PumpConfig;
use crate::sand_star::{SandStarState, SandStarTelemetry};
use crate::sandbed::{SandSurface, SandSurfaceStats};
use crate::seaweed::{Grazer, SeaweedSpecies, SeaweedTelemetry, N_SEAWEEDS};
use crate::settled::{Ground, Reef, Settled, SettledSpecies, SettledState, SettledTelemetry};
use crate::showcase::Showcase;
use crate::shrimp::{Haunt, ShrimpSpecies, ShrimpState, ShrimpTelemetry};
use crate::thermal::{ThermalState, ThermalTelemetry};
use crate::urchin::{Ball, Pasture, UrchinSpecies, UrchinState, UrchinTelemetry};
use crate::vec3::dist;
use reef_procgen::proc_mesh::smoothstep;

/// Most dry food that can be asked for (g/day).
const MOST_FEED_G_DAY: f32 = 2.5;
/// Animals that make the polyps of a mat coral draw in when they touch it: radius (m) of a snail of scale
/// 1, and of a shrimp and a fish relative to their length (assumed).
const SNAIL_RADIUS_M: f32 = 0.006;
const SHRIMP_REACH: f32 = 0.3;
const FISH_REACH: f32 = 0.2;
/// The same for a sand star on the sand, relative to the length of its arms.
const STAR_REACH: f32 = 0.6;
/// Share of the seaweed's embryos that a full cover of coralline crust sheds (assumed).
const CRUST_REPELS: f32 = 0.6;
/// How far an emerald crab reaches for seaweed (m), and the share of its appetite that it stills with it
/// where it finds any (both assumed).
const CRAB_REACH_M: f32 = 0.04;
const PLUCKED_SHARE: f32 = 0.5;
/// A sand snail of about 2.5 cm (scale 1) ploughs a furrow about as wide as its shell aperture (m). A way
/// shorter than the first leaves none; longer than the second, it was set down elsewhere.
const FURROW_WIDTH_M: f32 = 0.008;
const FURROW_DEPTH_M: f32 = 0.0025;
const SHORTEST_TRAIL_M: f32 = 0.002;
const LONGEST_TRAIL_M: f32 = 0.12;

/// Middle and radius (m).

#[derive(Clone, Debug)]
pub struct WorldTelemetry {
    pub thermal: ThermalTelemetry,
    pub chem: BulkChemTelemetry,
    pub cca: CcaTelemetry,
    pub ecology: EcologyTelemetry,
    pub sand: SandSurfaceStats,
    pub macroalga: MacroalgaTelemetry,
    /// In the order of [`SeaweedSpecies::ALL`].
    pub seaweeds: [SeaweedTelemetry; N_SEAWEEDS],
    /// In the order of [`UrchinSpecies::ALL`].
    pub urchins: [UrchinTelemetry; UrchinSpecies::ALL.len()],
    pub cucumbers: CucumberTelemetry,
    pub sand_stars: SandStarTelemetry,
    pub bacteria: BacteriaTelemetry,
    /// Whether what came dead with the rock has had time to rot.
    pub rotted: bool,
    /// In the order of [`ShrimpSpecies::ALL`].
    pub shrimps: [ShrimpTelemetry; ShrimpSpecies::ALL.len()],
    /// In the order of [`SettledSpecies::ALL`].
    pub settled: [SettledTelemetry; SettledSpecies::ALL.len()],
    /// In the order of [`FishSpecies::ALL`].
    pub fishes: [FishTelemetry; FishSpecies::ALL.len()],
    /// In the order of `StonySpecies::ALL`.
    pub corals: [CoralTelemetry; StonySpecies::ALL.len()],
    /// In the order of `MatSpecies::ALL`. The heads of *Zoanthus* are single polyps; those of the
    /// mushrooms are discs, and `polyps` their area (cm^2).
    pub mat_corals: [MatCoralTelemetry; MatSpecies::ALL.len()],
}

/// Mean share of a mature population that the bacteria have reached, in the order of the guilds in
/// `reef_kernels::chem`: decomposers, ammonium oxidizers, nitrite oxidizers, and those that live
/// without oxygen.
#[derive(Clone, Copy, Debug)]
pub struct BacteriaTelemetry {
    pub rock: [f32; N_GUILDS],
    pub sand: [f32; N_GUILDS],
}

impl WorldTelemetry {
    /// Ammonia (mg/L of N) and nitrite (mg/L) that a hobby test would show.
    pub const TEST_SHOWS: [f32; 2] = [0.3, 0.5];
    /// Share of the nitrite oxidizers of mature rock that a tank needs to be called cycled (assumed).
    const NITRITE_EATERS: f32 = 0.05;

    /// Days in which what died on fresh rock is still rotting, so that a good test means nothing yet
    /// (assumed; four fifths of it are gone by then).
    const ROTTING_DAYS: f64 = 7.0;

    /// Whether the start-up is over: bacteria are there, and ammonia and nitrite have come and gone.
    /// Until then it is too early for animals.
    pub fn cycled(&self) -> bool {
        self.rotted
            && self.chem.tan_mg_l < Self::TEST_SHOWS[0]
            && self.chem.no2_mg_l < Self::TEST_SHOWS[1]
            && self.bacteria.rock[GUILD_NOB] > Self::NITRITE_EATERS
    }
}

#[derive(Clone, Debug)]
pub struct ReefWorld {
    pub config: TankConfig,
    pub baked: BakedAquascape,
    pub flow: FlowFieldCache,
    pub darcy: DarcyFlowCache,
    /// Keeps the flow in step with the corals and the sand.
    pub upkeep: FlowUpkeep,
    pub light: LightFieldCache,
    pub thermal: ThermalState,
    pub sand_chem: SandBedChemState,
    pub bulk_chem: BulkChemState,
    pub cca: CcaState,
    pub ecology: EcologyState,
    /// The *Sargassum* and its shed leaves.
    pub macroalga: MacroalgaState,
    pub urchins: UrchinState,
    /// Black sea cucumbers and the pellets they leave on the sand.
    pub cucumbers: CucumberState,
    /// Sea stars that live in the sand.
    pub sand_stars: SandStarState,
    /// Anemones, giant clams and feather duster worms.
    pub settled: SettledState,
    /// Shrimps, their shed shells and what they have killed.
    pub shrimps: ShrimpState,
    /// Fishes; the dead lie among the remains in `shrimps`.
    pub fishes: FishState,
    /// Colonies of stony corals.
    pub corals: CoralState,
    /// Corals that grow as mats: pulsing *Xenia*, *Briareum*, *Zoanthus* and mushrooms.
    pub mat_corals: MatCoralState,
    /// Live granular sand surface (bed load, creep, avalanches, digging, wall layers).
    pub sand: SandSurface,
    pub sim_time_s: f64,
    pub start_hour_of_day: f32,
    /// What went into the water to hold it at [`TankConfig::held_water`] and with dosing and water changes since the tank was built or
    /// loaded, less what was taken out (`mol`). Not saved.
    pub dosed_mol: [f64; N_SPECIES],
    /// What the skimmer has taken out.
    pub skimmate: crate::skimmer::Skimmate,
    /// The tank that shares its water with this one.
    pub refugium: Option<Box<crate::refugium::Refugium>>,
}

impl ReefWorld {
    pub fn build(
        mut config: TankConfig,
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) -> Self {
        if config.refugium.is_some() {
            config.lay_pipes();
        }
        let refugium = config.refugium.take();
        let field =
            AquascapeField::from_config(config.dimensions, config.bed.clone(), &config.aquascape);
        config.aquascape.pieces = field.pieces.clone();

        let baked = bake_aquascape(field);
        let mut flow = solve_quasi_steady_flow(&baked, &config.pumps, flow_opts);
        flow.apply_wave_box(&baked, wave_for(&config, &baked).as_ref());
        let darcy = solve_jaubert_darcy_flow(&baked, &config.bed, &flow);
        flow.couple_bed_exchange(&darcy.top_bulk_idx, &darcy.q_top);
        let light = solve_spectral_light(&baked, &flow, &config.light, light_opts);
        let thermal = ThermalState::new(&baked, &config, &flow);
        let mut sand = SandSurface::new(&baked, &flow);
        let mut sand_chem = SandBedChemState::new(
            &darcy,
            config.thermal.initial_salinity_ppt,
            config.thermal.target_temp_c,
        );
        sand_chem.lay_rocks(&baked, &config.bed);
        if config.start.live_sand {
            sand_chem.stock_live_sand(&config.bed);
        } else {
            sand_chem.sterilize();
        }
        let bulk_chem = BulkChemState::new(&baked, &config);
        let cca = CcaState::new(&baked, &light, config.aquascape.seed);
        let ecology = EcologyState::new(
            &baked,
            &light,
            config.grown_glass(),
            config.feeding,
            config.cleanup_crew,
            config.start,
            config.aquascape.seed,
        );
        let macroalga = MacroalgaState::new(
            &config.macroalga,
            &baked,
            &light,
            &flow,
            &config.pumps,
            config.aquascape.seed,
        );
        let mut urchins = UrchinState::default();
        for species in UrchinSpecies::ALL {
            urchins.set_count(
                species,
                *config.cleanup_crew.urchins_mut(species),
                config.cleanup_crew.young_urchin_m(species),
                &baked,
                &macroalga,
                config.aquascape.seed,
            );
        }
        let mut cucumbers = CucumberState::default();
        cucumbers.set_count(
            config.cleanup_crew.cucumber_count,
            config.cleanup_crew.cucumber_length_m,
            &baked,
            &mut sand,
            config.aquascape.seed,
        );
        let mut sand_stars = SandStarState::default();
        sand_stars.set_count(
            config.cleanup_crew.sand_star_count,
            crate::sand_star::BOUGHT_ARM_M,
            &baked,
            &sand,
            config.aquascape.seed,
        );

        let mut world = Self {
            config,
            baked,
            flow,
            darcy,
            upkeep: FlowUpkeep {
                opts: flow_opts,
                ..Default::default()
            },
            light,
            thermal,
            sand_chem,
            bulk_chem,
            cca,
            ecology,
            macroalga,
            urchins,
            cucumbers,
            sand_stars,
            settled: SettledState::default(),
            shrimps: ShrimpState::default(),
            fishes: FishState::default(),
            corals: CoralState::default(),
            mat_corals: MatCoralState::default(),
            sand,
            sim_time_s: 0.0,
            start_hour_of_day: 8.0,
            dosed_mol: [0.0; N_SPECIES],
            skimmate: Default::default(),
            refugium: None,
        };
        if let Some(held) = &world.config.held_water {
            let thermal = &world.config.thermal;
            let warmth = [thermal.target_temp_c, thermal.initial_salinity_ppt];
            world.bulk_chem.hold(held, &world.flow, warmth, 0.0);
        }
        for species in StonySpecies::ALL {
            let n = *world.config.corals.colonies(species);
            world.set_stony_coral(species, n);
        }
        for species in MatSpecies::ALL {
            let n = *world.config.mat_corals.fragments(species);
            world.set_mat_coral(species, n);
        }
        let showcase = world.config.showcase.as_deref();
        if let Some(showcase) = showcase.and_then(Showcase::named) {
            let seed = world.config.aquascape.seed;
            world.cca.overgrow(&world.baked, &world.light, seed);
            world.plant_showcase(showcase.corals);
        }
        for species in SettledSpecies::ALL {
            let n = world.config.cleanup_crew.settled[species as usize];
            if n > 0 {
                world.set_settled(species, n);
            }
        }
        for species in SeaweedSpecies::ALL {
            let n = world.config.macroalga.seaweeds[species as usize];
            if n > 0 {
                world.set_seaweed(species, n);
            }
        }
        for species in ShrimpSpecies::ALL {
            let n = world.config.cleanup_crew.shrimps[species as usize];
            world.set_shrimps(species, n);
        }
        for species in FishSpecies::ALL {
            let n = world.config.cleanup_crew.fishes[species as usize];
            world.set_fishes(species, n);
        }
        if let Some(r) = refugium {
            world.set_refugium(Some(*r), flow_opts, light_opts);
        }
        world
    }

    pub fn hour_of_day(&self) -> f32 {
        (self.start_hour_of_day + (self.sim_time_s / SECONDS_PER_HOUR as f64) as f32)
            .rem_euclid(HOURS_PER_DAY)
    }

    pub fn sim_days(&self) -> f64 {
        self.sim_time_s / SECONDS_PER_DAY as f64
    }

    /// Take other pumps, or the same with other settings, and re-solve only the quasi-steady LBM flow
    /// and 3D Jaubert Darcy percolation fields, preserving simulation time, temperature,
    /// porewater/bulk chemistry, and coralline algae state seamlessly.
    pub fn set_pumps(&mut self, pumps: Vec<PumpConfig>, flow_opts: FlowSolveOptions) {
        self.config.pumps = match &self.refugium {
            Some(r) => crate::refugium::with_pipe(&self.config, pumps, r.flow_lph),
            None => pumps,
        };
        self.upkeep.opts = flow_opts;
        self.upkeep.job = None;
        let shape = self.shape_now();
        let mut flow = solve_flow(&self.baked, &self.config.pumps, &shape, None, flow_opts);
        let darcy = solve_darcy_flow(&self.baked, &shape, &self.config.bed, &flow);
        flow.couple_bed_exchange(&darcy.top_bulk_idx, &darcy.q_top);
        self.take_flow(shape, flow, darcy);
    }

    fn shape_now(&self) -> WaterShape {
        let solved = &self.upkeep.shape;
        let dims = self.baked.lbm_dims;
        WaterShape::now(
            solved,
            &self.corals.colonies,
            &self.mat_corals.heads,
            &self.sand,
            dims,
        )
    }

    /// Look whether corals or sand have changed enough since the flow was solved, and if so start to
    /// solve it anew in the background. Looks once a day and whenever the corals were changed.
    pub(crate) fn watch_shape(&mut self) {
        let big = (self.mat_corals.heads.iter()).filter(|h| h.leather().is_some());
        let big = big.fold(0, |a: u32, h| a.wrapping_add(h.seed ^ h.patch as u32));
        let corals = self.corals.revision.wrapping_add(big);
        let seen = Some((corals, self.sim_days() as u32));
        if self.upkeep.job.is_some() || self.upkeep.seen == seen {
            return;
        }
        self.upkeep.seen = seen;
        let shape = self.shape_now();
        if !shape.differs(&self.upkeep.shape, self.baked.lbm_dims.dx) {
            return;
        }
        self.upkeep.job = Some(FlowJob::start(
            shape,
            self.sim_time_s + TAKES_OVER_AFTER_S,
            &self.baked,
            &self.config,
            &self.flow,
            self.upkeep.opts,
        ));
    }

    /// Let the flow that was solved in the background take over; waits for it if it is not done.
    pub(crate) fn take_solved_flow(&mut self) {
        if let Some(job) = self.upkeep.job.take() {
            let (flow, darcy) = job.wait().clone();
            self.take_flow((*job.shape).clone(), flow, darcy);
        }
    }

    fn take_flow(&mut self, shape: WaterShape, flow: FlowFieldCache, darcy: DarcyFlowCache) {
        let was = std::mem::replace(&mut self.flow, flow);
        self.darcy = darcy;
        self.upkeep.shape = shape;
        self.upkeep.revision += 1;
        if was.bulk_fluid_frac != self.flow.bulk_fluid_frac {
            self.baked.patches.bulk_cell_idx =
                water_cells(&self.baked, &self.upkeep.shape, &self.flow);
            self.thermal.fill_opened(&was.bulk_fluid_frac, &self.flow);
            self.bulk_chem
                .sand_moved(&self.baked, &was.bulk_fluid_frac, &self.flow);
        }
        self.flow
            .apply_wave_box(&self.baked, wave_for(&self.config, &self.baked).as_ref());
        self.sand.follow(&self.upkeep.shape, self.baked.lbm_dims.dx);
        self.sand.refresh_forcing(&self.baked, &self.flow);
    }

    /// Take only the flow from `other`, a later state of the same tank, and what changed with it: the
    /// animals stay where they are.
    pub(crate) fn take_flow_of(&mut self, other: Self) {
        self.baked.patches.bulk_cell_idx = other.baked.patches.bulk_cell_idx;
        self.flow = other.flow;
        self.darcy = other.darcy;
        self.upkeep = other.upkeep;
        self.thermal = other.thermal;
        self.bulk_chem = other.bulk_chem;
        self.sand = other.sand;
    }

    /// Add, change or remove the wave box. Only the oscillatory flow statistics (near-wall
    /// speeds, boundary layers, surface agitation) change: the mean flow is kept.
    pub fn set_wavebox(&mut self, wavebox: Option<crate::wavebox::WaveBoxConfig>) {
        self.config.wavebox = wavebox;
        let wave = wave_for(&self.config, &self.baked);
        self.flow.apply_wave_box(&self.baked, wave.as_ref());
        self.sand.refresh_forcing(&self.baked, &self.flow);
    }

    /// The wave box's standing wave, if one is fitted.
    pub fn wave(&self) -> Option<crate::wavebox::StandingWave> {
        wave_for(&self.config, &self.baked)
    }

    /// Live-update the daily dry feeding rate (`g/day`) without resetting simulation state.
    pub fn set_daily_feed_grams(&mut self, grams: f32) {
        self.config.feeding.daily_feed_grams = grams.clamp(0.0, MOST_FEED_G_DAY);
    }

    /// Drop an immediate pinch of reef food (`g`) into the suspended organic pool.
    pub fn feed_pinch(&mut self, grams: f32) {
        let water_l = crate::ecology::water_l(&self.baked, &self.flow);
        self.ecology.add_feed_pinch(grams, water_l);
        self.ecology.refresh_morsel_scent(&self.baked);
    }

    /// Put grown snails of a species in, or take some out, until there are `count`.
    pub fn set_snails(&mut self, species: SnailSpecies, count: usize) {
        *self.config.cleanup_crew.snails_mut(species) = count;
        self.ecology
            .set_snail_count(species, count, &self.baked, self.config.aquascape.seed);
    }

    /// Scrape crusts and algae off the back glass (see [`Self::clean_panes`]).
    pub fn scrape_back_glass(&mut self) -> f64 {
        self.clean_panes(|m| m == PatchMaterial::GlassBack)
    }

    /// Wipe the panes that are kept clean (see [`Self::clean_panes`]).
    pub fn wipe_glass(&mut self) -> f64 {
        let policy = self.config.glass_algae_policy;
        self.clean_panes(|m| policy.cleans(m))
    }

    /// Wipe the panes kept clean every so many days; at 0 they are wiped now and stay bare.
    pub fn set_wipe_glass_days(&mut self, days: f32) {
        if days <= 0.0 && self.config.wipe_glass_days > 0.0 {
            self.wipe_glass();
        }
        self.config.wipe_glass_days = days.max(0.0);
    }

    /// Take crusts and algae off some panes. The algae cloud the water, where a skimmer can catch them;
    /// flakes of crust sink to the sand below, where their living part rots. Their lime is not
    /// followed any further. Returns that lime (`mol CaCO3`).
    fn clean_panes(&mut self, cleaned: impl Fn(PatchMaterial) -> bool) -> f64 {
        let p = &self.baked.patches;
        let all = |wanted: &dyn Fn(PatchMaterial) -> bool| -> Vec<usize> {
            (0..p.len())
                .filter(|&i| wanted(PatchMaterial::from_u8(p.material[i])))
                .collect()
        };
        let (glass, sand) = (all(&cleaned), all(&|m| m == PatchMaterial::SandTop));
        let mut lime = 0.0;
        for i in glass {
            let off2 =
                |j: usize| (p.pos_x[j] - p.pos_x[i]).powi(2) + (p.pos_z[j] - p.pos_z[i]).powi(2);
            let below = sand
                .iter()
                .copied()
                .min_by(|&a, &b| off2(a).total_cmp(&off2(b)))
                .unwrap_or(i);
            let (flakes, chalk) = self.cca.scrape(i, p.area_m2[i]);
            let algae = self.ecology.scrape(i, p.area_m2[i]);
            lime += chalk;
            let (ecology, macroalga) = (&mut self.ecology, &mut self.macroalga);
            leave_waste(ecology, macroalga, &self.baked, below, flakes);
            cloud_water(ecology, macroalga, &self.baked, below, algae);
        }
        lime
    }

    /// Give the lamp another spectrum: peak light per band (`µmol/s`, see
    /// [`LightFixtureConfig::peak_flux_umol_s`](crate::config::LightFixtureConfig)).
    pub fn set_lamp_spectrum(&mut self, flux_umol_s: [f32; N_BANDS]) {
        let old = self.config.light.peak_flux_umol_s;
        self.config.light.set_peak_flux(flux_umol_s);
        self.light
            .change_spectrum(&self.baked, &old, &self.config.light.peak_flux_umol_s);
    }

    /// Put this much nori (`g/day`) on the glass, for snails, urchins and tangs.
    pub fn set_daily_nori_grams(&mut self, grams: f32) {
        self.config.feeding.nori_g_per_day = grams.clamp(0.0, 1.0);
    }

    /// Put a young *Sargassum* on the rock, or take the plant out with all it has stored.
    pub fn set_sargassum(&mut self, present: bool) {
        self.config.macroalga.sargassum = present;
        if present {
            self.macroalga.plant_sargassum(
                &self.config.macroalga,
                &self.baked,
                &self.light,
                &self.flow,
                &self.config.pumps,
                self.config.aquascape.seed,
            );
        } else {
            self.macroalga.remove_sargassum(&self.light);
        }
    }

    /// Put pieces of a seaweed on the rock or sand, or take the largest out with all that has grown from
    /// them, until there are `count`, or as many as find a place.
    pub fn set_seaweed(&mut self, species: SeaweedSpecies, count: usize) {
        self.config.macroalga.seaweeds[species as usize] = count;
        let open = self.open_ground();
        self.macroalga.set_seaweed(
            species,
            count,
            &self.baked,
            &self.light,
            &self.config.pumps,
            &open,
            self.config.aquascape.seed,
        );
    }

    /// How far each patch is open to young seaweeds (0..1): they settle where neither algal mats nor a
    /// thick crust cover the rock, and not under corals and settled animals.
    fn open_ground(&self) -> Vec<f32> {
        (0..self.baked.patches.len())
            .map(|i| {
                let taken = |b: &[bool]| b.get(i).copied().unwrap_or(false);
                if taken(&self.corals.blocked)
                    || taken(&self.mat_corals.blocked)
                    || taken(&self.settled.blocked)
                {
                    return 0.0;
                }
                (1.0 - self.ecology.algae_total[i]).max(0.0)
                    * (1.0 - CRUST_REPELS * self.cca.total_cover[i])
            })
            .collect()
    }

    /// Emerald crabs that are out at night pluck soft seaweeds and pop bubbles.
    fn crabs_pluck(&mut self, dt_s: f32) {
        let days = dt_s / SECONDS_PER_DAY;
        for (id, patch, at, most_g) in self.ecology.crabs_out(days) {
            let seaweeds = &mut self.macroalga.seaweeds;
            let near = seaweeds.food_within(at, CRAB_REACH_M, Grazer::Crab);
            if near <= 0.0 {
                continue;
            }
            // Fresh fronds are poorer than its usual food, by which its meals are counted
            let bite_g = PLUCKED_SHARE * most_g;
            let bite = seaweeds.browse(at, CRAB_REACH_M, (bite_g / near).min(1.0), Grazer::Crab);
            let g = split_waste(&self.ecology, &mut self.macroalga, &self.baked, patch, bite);
            self.ecology.life.plucked_g.push((id, g));
        }
    }

    /// Put young urchins of a species in, or take the largest out, until there are `count`.
    pub fn set_urchins(&mut self, species: UrchinSpecies, count: usize) {
        *self.config.cleanup_crew.urchins_mut(species) = count;
        self.urchins.set_count(
            species,
            count,
            self.config.cleanup_crew.young_urchin_m(species),
            &self.baked,
            &self.macroalga,
            self.config.aquascape.seed,
        );
    }

    /// Put black sea cucumbers in, or take the largest out, until there are `count`.
    pub fn set_cucumbers(&mut self, count: usize) {
        self.config.cleanup_crew.cucumber_count = count;
        self.cucumbers.set_count(
            count,
            self.config.cleanup_crew.cucumber_length_m,
            &self.baked,
            &mut self.sand,
            self.config.aquascape.seed,
        );
    }

    /// Put sand-sifting stars in, or take the largest out, until there are `count`, or as many as find room.
    pub fn set_sand_stars(&mut self, count: usize) {
        self.config.cleanup_crew.sand_star_count = count;
        self.sand_stars.set_count(
            count,
            crate::sand_star::BOUGHT_ARM_M,
            &self.baked,
            &self.sand,
            self.config.aquascape.seed,
        );
    }

    /// Put anemones, clams or feather dusters on the rock, or take the largest out, until there are
    /// `count`, or as many as find a place.
    pub fn set_settled(&mut self, species: SettledSpecies, count: usize) {
        self.config.cleanup_crew.settled[species as usize] = count;
        let seed = self.config.aquascape.seed;
        self.on_ground(|settled, ground| settled.set_count(species, count, ground, seed));
    }

    /// Once a day, let settled animals split and creep on.
    pub fn settled_look_around(&mut self) {
        if self.settled.is_restless() {
            self.on_ground(SettledState::look_around);
        }
    }

    /// Let the settled animals look at the tank as it is now, and all others make room for them.
    fn on_ground(&mut self, look: impl FnOnce(&mut SettledState, &Ground)) {
        let mut settled = std::mem::take(&mut self.settled);
        let was = settled.revision;
        let mut corals = self.corals.obstacles();
        corals.extend(self.mat_corals.obstacles());
        let ground = Ground {
            baked: &self.baked,
            flow: &self.flow,
            light: &self.light,
            chem: &self.bulk_chem,
            macroalga: &self.macroalga,
            pumps: &self.config.pumps,
            shade: [&self.corals.patch_light, &self.mat_corals.patch_light],
            taken: [&self.corals.blocked, &self.mat_corals.blocked],
            corals,
        };
        look(&mut settled, &ground);
        let moved = settled.revision != was;
        self.settled = settled;
        if moved {
            self.make_room_for_corals();
        }
    }

    /// Put grown shrimps of a species in, or take the largest out, until there are `count`.
    pub fn set_shrimps(&mut self, species: ShrimpSpecies, count: usize) {
        self.config.cleanup_crew.shrimps[species as usize] = count;
        self.shrimps.prepare(
            &self.baked,
            &[
                &self.corals.blocked,
                &self.mat_corals.blocked,
                &self.settled.blocked,
            ],
        );
        self.shrimps.set_count(
            species,
            count,
            &self.baked,
            &self.light,
            self.config.aquascape.seed,
        );
    }

    /// Put fishes of a species in, or take the largest out, until there are `count` or as many as
    /// the tank can hold.
    pub fn set_fishes(&mut self, species: FishSpecies, count: usize) {
        let count = count.min(species.traits().most);
        self.config.cleanup_crew.fishes[species as usize] = count;
        if count > 0 {
            self.prepare_fishes();
        }
        self.fishes.set_count(
            species,
            count,
            &self.baked,
            &self.flow,
            self.config.aquascape.seed,
        );
    }

    pub(crate) fn prepare_shrimps(&mut self) {
        self.shrimps.prepare(
            &self.baked,
            &[
                &self.corals.blocked,
                &self.mat_corals.blocked,
                &self.settled.blocked,
            ],
        );
    }

    /// Tell the urchins what stands on the rock now.
    fn tell_urchins(&mut self) {
        let (corals, mats, settled) = (&self.corals, &self.mat_corals, &self.settled);
        let revision = (corals.revision.wrapping_add(mats.revision)).wrapping_add(settled.revision);
        self.urchins.set_obstacles(revision, || {
            let mut all = corals.obstacles();
            all.extend(mats.obstacles());
            all.extend(settled.obstacles());
            let mut stinging = corals.tentacles();
            stinging.extend(settled.anemones());
            [all, stinging]
        });
    }

    /// How far a polyp with tentacles spread over `crown` is out, `0..1`, for the urchins around: it draws in once
    /// their spines would lie in it, and is shut before their shell gets there (assumed).
    pub fn polyp_calm(&self, crown: Ball) -> f32 {
        /// The gap to the shell, against its width, at which it is shut and from which it is fully open.
        const SHUT_AT: f32 = 0.25;
        const OPEN_FROM: f32 = 1.5;
        let gaps = self.urchins.urchins.iter().map(|u| {
            let gap = dist(u.centre(), crown.0) - crown.1;
            smoothstep(SHUT_AT, OPEN_FROM, gap / u.diameter_m - 0.5)
        });
        gaps.fold(1.0, f32::min)
    }

    pub(crate) fn prepare_fishes(&mut self) {
        if self.fishes.is_prepared() {
            return;
        }
        let mut fishes = std::mem::take(&mut self.fishes);
        fishes.prepare(&self.baked, &self.flow, || {
            let mut all = self.corals.obstacles();
            all.extend(self.mat_corals.obstacles());
            all.extend(self.settled.obstacles());
            (all, self.clownfish_hosts())
        });
        fishes.follow_sand(&self.baked, &self.sand);
        self.fishes = fishes;
    }

    /// Crowns that a clownfish lives in, as balls: anemones, then what it takes for one: torch, hammer and frogspawn corals,
    /// then toadstools and Xenia, the larger ones first.
    fn clownfish_hosts(&self) -> Vec<Ball> {
        /// Smaller ones do not hide a fish (m).
        const LEAST_M: f32 = 0.015;
        let around = |all: Vec<Ball>| {
            let n = all.len().max(1) as f32;
            let mid: [f32; 3] =
                std::array::from_fn(|k| all.iter().map(|b| b.0[k]).sum::<f32>() / n);
            let r = all.iter().map(|b| dist(b.0, mid) + b.1).fold(0.0, f32::max);
            (mid, r)
        };
        let largest_first = |mut hosts: Vec<Ball>| {
            hosts.retain(|h| h.1 > LEAST_M);
            hosts.sort_by(|a, b| b.1.total_cmp(&a.1));
            hosts
        };
        let tubes = self.corals.colonies.iter().filter(|c| {
            use StonySpecies::{Frogspawn, Hammer, Torch};
            c.alive && matches!(c.species, Torch | Hammer | Frogspawn)
        });
        let tubes = tubes.map(|c| around(crowns(c).map(|(at, r, _)| (at, r)).collect()));
        let mut soft: BTreeMap<(usize, usize), Vec<Ball>> = BTreeMap::new();
        for h in &self.mat_corals.heads {
            if matches!(h.species, MatSpecies::Sarcophyton | MatSpecies::Xenia) {
                let (a, up) = (h.axis(), h.stalk_m() + h.rise_m());
                let top = std::array::from_fn(|k| h.anchor[k] + up * a[k]);
                let of = soft.entry((h.species as usize, h.fragment())).or_default();
                of.push((top, h.crown_m().max(0.01)));
            }
        }
        let mut hosts = largest_first(self.settled.anemones());
        hosts.extend(largest_first(tubes.collect()));
        hosts.extend(largest_first(soft.into_values().map(around).collect()));
        hosts
    }

    /// Put fragments of a stony coral on the rock, or take the last ones out, until there are
    /// `count` colonies of it.
    pub fn set_stony_coral(&mut self, species: StonySpecies, count: usize) {
        *self.config.corals.colonies(species) = count;
        self.corals.set_count(
            species,
            count,
            self.config.corals.fragment_m,
            &self.baked,
            &self.light,
            &self.flow,
            &self.config.pumps,
            &self.macroalga,
            self.config.aquascape.seed,
        );
        self.mat_corals
            .clear_around(&self.corals.obstacles(), &self.baked);
        self.make_room_for_corals();
        self.on_ground(SettledState::make_way);
    }

    /// Distance from `p` to the skin of the nearest animal that moves about (m).
    fn nearest_animal(&self, p: [f32; 3]) -> f32 {
        let snails = self.ecology.snails.iter().filter(|s| s.alive);
        let snails = snails.map(|s| (s.pos, SNAIL_RADIUS_M * s.shell_scale));
        let urchins = self.urchins.urchins.iter();
        let shrimps = self.shrimps.shrimps.iter();
        let fishes = self.fishes.fishes.iter();
        let stars = self.sand_stars.stars.iter().filter(|s| s.buried < 0.5);
        let stars = stars.map(|s| {
            let [x, z] = s.pos;
            ([x, self.sand.height_at(x, z), z], STAR_REACH * s.arm_m)
        });
        snails
            .chain(urchins.map(|u| (u.pos, u.diameter_m)))
            .chain(stars)
            .chain(shrimps.map(|s| (s.pos, SHRIMP_REACH * s.length_m)))
            .chain(fishes.map(|f| (f.pos, FISH_REACH * f.length_m)))
            .map(|(q, r)| dist(q, p) - r)
            .fold(f32::MAX, f32::min)
    }

    /// How far the crown of a settled animal wants to be out now, `0..1`, in `light` relative to midday.
    /// A worm shoots into its tube when something comes near, a clam pulls its mantle in and also
    /// closes a little at night; an anemone draws in only for an urchin.
    pub fn settled_reach(&self, a: &Settled, light: f32) -> f32 {
        /// Distance from the edge of the crown at which they start, and how much nearer something can come until
        /// they are shut (m); how far a clam and an anemone are out in the dark (assumed).
        const WARY_M: [f32; 3] = [0.0, 0.010, 0.012];
        const SHUTS_M: f32 = 0.010;
        const AT_NIGHT: [f32; 3] = [0.75, 0.45, 1.0];
        const FLINCHES: [f32; 3] = [0.0, 0.8, 1.0];
        let k = a.species as usize;
        let near = self.nearest_animal(a.middle()) - 0.5 * a.size_m;
        let calm = ((near - WARY_M[k] + SHUTS_M) / SHUTS_M).clamp(0.0, 1.0);
        /// By this light (against midday) they are out as by day.
        const DAY: f32 = 0.3;
        let day = (light / DAY).clamp(0.0, 1.0);
        let speed = crate::current::speed_at(&self.flow, a.pos, a.up);
        // An anemone minds spines only
        let pricked = match a.species {
            SettledSpecies::BubbleTip => self.polyp_calm((a.middle(), 0.5 * a.size_m)),
            _ => 1.0,
        };
        pricked
            * (1.0 - FLINCHES[k] * (1.0 - calm))
            * (AT_NIGHT[k] + (1.0 - AT_NIGHT[k]) * day)
            * a.traits().current.open(speed)
    }

    /// How far the polyps of a mat coral's head are out now ([`mat_coral::Head::reaching`]), in
    /// `light` relative to midday.
    pub fn polyps_reach(&self, head: &crate::mat_coral::Head, light: f32) -> f32 {
        let near = self.nearest_animal(head.anchor) - head.stalk_radius_m();
        let reach = head.reaching(self.sim_days(), light, near);
        let t = head.traits();
        if t.hides.is_none() {
            return reach;
        }
        // A strong current keeps them in
        reach * t.current.open(head.speed(&self.flow))
    }

    /// Put fragments of a mat coral on the rock, or take the last ones out with all that has
    /// grown from them, until there are `count`.
    pub fn set_mat_coral(&mut self, species: MatSpecies, count: usize) {
        *self.config.mat_corals.fragments(species) = count;
        self.mat_corals.set_count(
            species,
            count,
            &self.config.mat_corals,
            &self.baked,
            &self.light,
            &self.flow,
            &self.config.pumps,
            &self.macroalga,
            &self.corals,
            self.config.glass_algae_policy.back == PanePolicy::Natural,
            self.config.aquascape.seed,
        );
        self.make_room_for_corals();
        self.on_ground(SettledState::make_way);
    }

    pub(crate) fn plant_mat(&mut self, species: MatSpecies, i: usize, form: u8, pieces: usize) {
        self.mat_corals.plant(
            species,
            i,
            Some(form),
            pieces,
            &self.config.mat_corals,
            &self.baked,
            &self.light,
            &self.flow,
            &self.config.pumps,
            &self.macroalga,
            &self.corals,
            self.config.glass_algae_policy.back == PanePolicy::Natural,
            self.config.aquascape.seed,
        );
    }

    /// Animals walk around corals and settled animals as these stand now.
    pub(crate) fn make_room_for_corals(&mut self) {
        self.ecology.refresh_walkable(&self.baked);
        self.ecology.block_patches(&self.corals.blocked);
        self.ecology.block_patches(&self.mat_corals.blocked);
        self.ecology.block_patches(&self.settled.blocked);
        self.shrimps.corals_changed();
        self.fishes.corals_changed();
    }

    /// Advance smooth 60 FPS visual snail crawl along the `SurfacePatchGraph`.
    pub fn advance_snails_visual(&mut self, dt_real_s: f32) {
        self.ecology
            .advance_snails_visual(&self.baked, self.config.grown_glass(), dt_real_s);
        let light = &self.config.light.photoperiod;
        let light_mult = light.intensity_at_hour(self.hour_of_day());
        if !self.urchins.urchins.is_empty() {
            self.tell_urchins();
        }
        self.urchins
            .advance_visual(&self.baked, light_mult, dt_real_s);
        let day = self.sim_days() as f32;
        self.sand_stars
            .advance_visual(&self.baked, &self.sand, &self.ecology, day, dt_real_s);
        let diggers = !self.shrimps.diggers().is_empty();
        if diggers {
            self.prepare_fishes();
        }
        if !self.fishes.fishes.is_empty() {
            self.prepare_fishes();
            let urchins = self.urchins.urchins.iter();
            let threats: Vec<_> = urchins.map(|u| (u.pos, 0.5 * u.diameter_m)).collect();
            let works = self.fishes.at_work(&self.sand, diggers);
            self.fishes.helped = diggers;
            self.fishes.advance_visual(
                &self.baked,
                &self.flow,
                light_mult,
                self.ecology.suspended_detritus_g,
                &threats,
                &works,
                &self.shrimps.stations(),
                &self.shrimps.water(&self.baked),
                dt_real_s,
            );
        }
        if self.shrimps.shrimps.is_empty() {
            return;
        }
        // Unknown in a tank just loaded
        self.shrimps.prepare(
            &self.baked,
            &[
                &self.corals.blocked,
                &self.mat_corals.blocked,
                &self.settled.blocked,
            ],
        );
        self.shrimps.advance_visual(
            &self.baked,
            &self.ecology,
            light_mult,
            &self.urchins.urchins,
            &self.fishes.fishes,
            self.fishes
                .den(&self.baked, &self.sand, light_mult)
                .filter(|_| diggers)
                .as_ref(),
            dt_real_s,
        );
    }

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
        self.watch_shape();
        let hour = self.hour_of_day();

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

        // 2a'. The tank is fed. Fishes snap up the food before the corals, the skimmer or the sand get
        //     to it; they grow and visit the cleaner shrimps
        self.ecology.feed(
            &self.baked,
            &self.flow,
            &self.config.light,
            self.config.feeding,
            hour,
            self.sim_time_s / SECONDS_PER_DAY as f64,
            dt_s,
        );
        let light_now = self
            .config
            .light
            .photoperiod
            .mean_intensity(hour, dt_s / SECONDS_PER_HOUR);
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
                &mut bulk_flux_mol,
            );
        }

        self.crabs_pluck(dt_s);

        // 2a''. The macroalga asks for its carbon and nutrients, and shades what grows below it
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
        let shaded = self.macroalga.shaded_light(&self.light, &self.baked);
        let under_corals = self
            .corals
            .shaded_light(shaded.as_ref().unwrap_or(&self.light));
        let under_mats = self.mat_corals.shaded_light(
            under_corals
                .as_ref()
                .or(shaded.as_ref())
                .unwrap_or(&self.light),
        );
        let under_settled = self.settled.shaded_light(
            (under_mats.as_ref().or(under_corals.as_ref()))
                .or(shaded.as_ref())
                .unwrap_or(&self.light),
        );
        let benthic_light = under_settled
            .as_ref()
            .or(under_mats.as_ref())
            .or(under_corals.as_ref())
            .or(shaded.as_ref())
            .unwrap_or(&self.light);

        // 2b. 3-Morphotype Indo-Pacific CCA growth, spread, bleaching & calcification/photosynthesis
        self.cca.step(
            &self.baked,
            &self.flow,
            benthic_light,
            &self.config.light,
            &self.bulk_chem,
            &self.thermal.temp_c,
            &self.ecology.cca_shade_index,
            self.config.grown_glass(),
            hour,
            dt_s,
            &mut bulk_flux_mol,
        );

        let snails_before = self.sand_snail_positions();

        // 2c. Phase 3: Detritus settling/mineralization, lower algae succession, microfauna
        //     bioturbation (coupling into `sand_chem.bioturbation_diff`), and grazing snails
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
            benthic_light,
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
            &mut bulk_flux_mol,
        );
        self.ecology.life.plucked_g.clear();
        let shed = std::mem::take(&mut self.ecology.life.shed);
        self.shrimps
            .add_crab_molts(shed, &self.ecology.detritus_params);
        let left = self.ecology.life.morsels.drain(own..own + bodies.len());
        let bitten: Vec<_> = (bodies.iter().zip(left))
            .map(|(&(k, was), is)| (k, was.grams - is.grams))
            .collect();
        self.shrimps.gnaw(
            &bitten,
            &self.ecology.detritus_params,
            &self.baked,
            &mut bulk_flux_mol,
        );

        // 2c'. Anemones, clams and feather dusters feed and grow, then the corals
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
                &mut bulk_flux_mol,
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
        };
        self.corals.step(&mut site, dt_s, &mut bulk_flux_mol);
        self.mat_corals.step(
            &mut site,
            &self.corals,
            &self.config.pumps,
            self.config.glass_algae_policy.back == PanePolicy::Natural,
            dt_s,
            &mut bulk_flux_mol,
        );
        if (self.corals.revision, self.mat_corals.revision) != corals_were {
            self.make_room_for_corals();
        }
        self.tell_urchins();

        // 2c''. Urchins browse the macroalga and scrape algae and corallines off rock and glass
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
            &mut bulk_flux_mol,
        );

        // 2c'''. Sea cucumbers mop up the sand and leave it as pellets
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
        self.cucumbers
            .step(&mut flat, day, dt_s, &mut bulk_flux_mol);
        // Sand stars plough through it and eat what lives there
        self.sand_stars
            .step(&mut flat, day, dt_s, &mut bulk_flux_mol);

        // What has died of the corals and the settled animals rots
        let mats = std::mem::take(&mut self.mat_corals.fallen);
        let settled = std::mem::take(&mut self.settled.fallen);
        for (patch, tissue) in (self.corals.fallen.drain(..).chain(mats)).chain(settled) {
            self.shrimps.lay_out_coral(tissue, patch, &self.baked);
        }

        // 2c'''''. Shrimps forage, hunt, molt and breed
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
                &mut bulk_flux_mol,
            );
        }

        // 2c'. Live sand surface: sand snails plough furrows along their path, then bed load,
        //      bioturbation creep, avalanches and the wall layers advance
        self.plough_snail_trails(&snails_before);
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

        // 2d. Coupled water-column + sand-bed transport of all 11 species, live-rock 1D pore
        //     shells, and air-water gas exchange
        self.slow_air();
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

        // 2e. Settled animals, corals, then the macroalga, book what the water could really give them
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

        // 2f. The skimmer
        let made: f64 = bulk_flux_mol[SP_DOC * n_bulk..(SP_DOC + 1) * n_bulk]
            .iter()
            .map(|&mol| mol.max(0.0) as f64)
            .sum();
        let warmth = [thermal.mean_water_temp_c, self.thermal.current_salinity_ppt];
        self.skim(made, warmth, dt_s);
        self.step_film(dt_s);

        // 2g. What the reef has used up is dosed, what has built up is taken out
        if let Some(held) = &self.config.held_water {
            let put_in = {
                let warmth = [thermal.mean_water_temp_c, self.thermal.current_salinity_ppt];
                self.bulk_chem.hold(held, &self.flow, warmth, dt_s)
            };
            for (sum, mol) in self.dosed_mol.iter_mut().zip(put_in) {
                *sum += mol;
            }
        }

        let before = self.sim_time_s;
        self.sim_time_s += dt_s as f64;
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
        self.care_for_water(dt_s);
        self.step_refugium(dt_s);
        self.telemetry_from_thermal(thermal)
    }

    /// `(id, x, z)` of the living snails that crawl on open sand.
    fn sand_snail_positions(&self) -> Vec<(u32, f32, f32)> {
        let patches = &self.baked.patches;
        self.ecology
            .snails
            .iter()
            .filter(|s| {
                s.alive
                    && s.species.on_sand()
                    && patches.material[s.patch_idx] == reef_kernels::PatchMaterial::SandTop as u8
            })
            .map(|s| (s.id, s.pos[0], s.pos[2]))
            .collect()
    }

    /// Each sand snail that moved across the sand this step ploughs a furrow along its path.
    fn plough_snail_trails(&mut self, before: &[(u32, f32, f32)]) {
        let after = self.sand_snail_positions();
        for &(id, x1, z1) in &after {
            let Some(&(_, x0, z0)) = before.iter().find(|b| b.0 == id) else {
                continue;
            };
            let d = ((x1 - x0).powi(2) + (z1 - z0).powi(2)).sqrt();
            if !(SHORTEST_TRAIL_M..LONGEST_TRAIL_M).contains(&d) {
                continue;
            }
            let scale = self
                .ecology
                .snails
                .iter()
                .find(|s| s.id == id)
                .map_or(1.0, |s| s.shell_scale);
            self.sand
                .plough([x0, z0], [x1, z1], FURROW_WIDTH_M * scale, FURROW_DEPTH_M);
        }
    }

    /// Macro timestep used by [`ReefWorld::step_days`] and the CLI.
    pub const MACRO_STEP_S: f32 = 3600.0;

    /// Fast-forward by `days` simulated days using 1-hour biogeochemical macro-steps (24 steps/day).
    pub fn step_days(&mut self, days: f32) -> WorldTelemetry {
        // 1 h macro steps: operator splitting between reactions, ecology and transport keeps
        // the nitrogen cycle within ~20% of a 20-minute reference (3 h steps were ~60% off)
        let step_s = Self::MACRO_STEP_S;
        let total_s = (days * SECONDS_PER_DAY).max(step_s);
        let n_steps = (total_s / step_s).round().max(1.0) as usize;
        let dt = total_s / n_steps as f32;
        let mut last = self.step_seconds(dt);
        for _ in 1..n_steps {
            last = self.step_seconds(dt);
        }
        last
    }

    /// Total moles of chemical species `sp` across bulk water, live-rock pores, sand and plenum.
    pub fn total_species_mol(&self, sp: usize) -> f64 {
        self.bulk_chem.total_mol(&self.flow, sp) + self.sand_chem.total_mol(&self.config.bed, sp)
    }

    pub fn telemetry(&self) -> WorldTelemetry {
        let hour = self.hour_of_day();
        let lm = self.config.light.photoperiod.intensity_at_hour(hour);
        let thermal = self.thermal.telemetry(&self.flow, hour, lm);
        self.telemetry_from_thermal(thermal)
    }

    fn telemetry_from_thermal(&self, thermal: ThermalTelemetry) -> WorldTelemetry {
        let sand_stats = self.sand_chem.summary_stats();
        let chem = self.bulk_chem.telemetry(&self.flow, sand_stats);
        let cca = self.cca.telemetry(&self.baked);
        let mut ecology = self.ecology.telemetry(&self.baked, &self.sand_chem);
        ecology.daily_feed_grams = self.config.feeding.daily_feed_grams;
        WorldTelemetry {
            thermal,
            chem,
            cca,
            ecology,
            sand: self.sand.stats(),
            bacteria: BacteriaTelemetry {
                rock: self.bulk_chem.mean_bacteria(false),
                sand: self.sand_chem.mean_bacteria(),
            },
            rotted: self.config.start.live_sand || self.sim_days() >= WorldTelemetry::ROTTING_DAYS,
            macroalga: self.macroalga.telemetry(),
            seaweeds: SeaweedSpecies::ALL.map(|s| self.macroalga.seaweeds.telemetry(s)),
            urchins: UrchinSpecies::ALL.map(|s| self.urchins.telemetry(s)),
            cucumbers: self.cucumbers.telemetry(self.sand.porosity),
            sand_stars: self.sand_stars.telemetry(),
            settled: SettledSpecies::ALL.map(|s| self.settled.telemetry(s)),
            shrimps: ShrimpSpecies::ALL.map(|s| self.shrimps.telemetry(s)),
            fishes: FishSpecies::ALL.map(|s| self.fishes.telemetry(s)),
            corals: StonySpecies::ALL.map(|s| self.corals.telemetry(s)),
            mat_corals: MatSpecies::ALL.map(|s| self.mat_corals.telemetry(s, &self.baked)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_procgen::{AquascapeConfig, AquascapePreset};

    #[test]
    fn phase1_lbm_quiescence_and_flow_scaling() {
        let mut cfg_zero = TankConfig::default();
        cfg_zero.pumps.clear();
        let w_zero = ReefWorld::build(
            cfg_zero,
            FlowSolveOptions {
                coarse_steps: 0,
                warmup_steps: 100,
                average_steps: 30,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 4,
                bounce_samples: 4,
                volume_samples: 4,
                ..Default::default()
            },
        );
        assert!(
            w_zero.flow.max_speed_ms < 1e-5,
            "Zero-pump tank should stay quiescent, got max_speed={}",
            w_zero.flow.max_speed_ms
        );
        assert!(w_zero.flow.mass_drift_rel < 1e-3);

        let mut cfg_gentle = TankConfig::default();
        cfg_gentle.pumps = vec![PumpConfig {
            flow_rate_lph: 300.0,
            ..PumpConfig::default_jaubert_nano()
        }];
        let mut cfg_strong = TankConfig::default();
        cfg_strong.pumps = vec![PumpConfig {
            flow_rate_lph: 1800.0,
            aim_dir: [0.80, -0.45, 0.39],
            ..PumpConfig::default_jaubert_nano()
        }];

        let fast_flow = FlowSolveOptions {
            coarse_steps: 600,
            warmup_steps: 150,
            average_steps: 50,
            ..Default::default()
        };
        let fast_light = LightSolveOptions {
            direct_samples: 4,
            bounce_samples: 4,
            volume_samples: 4,
            ..Default::default()
        };

        let w_gentle = ReefWorld::build(cfg_gentle, fast_flow, fast_light);
        let w_strong = ReefWorld::build(cfg_strong, fast_flow, fast_light);

        assert!(w_gentle.flow.mass_drift_rel < 0.01);
        assert!(w_strong.flow.mass_drift_rel < 0.02);
        assert!(
            w_strong.flow.bed_pressure_std_pa > w_gentle.flow.bed_pressure_std_pa * 2.0,
            "Aggressive flow must generate stronger bottom pressure gradients: strong={} gentle={}",
            w_strong.flow.bed_pressure_std_pa,
            w_gentle.flow.bed_pressure_std_pa
        );
    }

    #[test]
    fn phase1_spectral_attenuation_and_sand_bounce() {
        let atten = crate::light::open_water_band_attenuation(1.0);
        assert!(atten[1] > 0.97 && atten[4] < 0.72);

        let mut cfg = TankConfig::default();
        cfg.aquascape = AquascapeConfig {
            seed: 42,
            preset: AquascapePreset::CentralBommie,
            max_sand_coverage: 0.35,
            ..Default::default()
        };
        let field = AquascapeField::from_config(cfg.dimensions, cfg.bed.clone(), &cfg.aquascape);
        let baked = bake_aquascape(field);
        let flow = solve_quasi_steady_flow(
            &baked,
            &cfg.pumps,
            FlowSolveOptions {
                coarse_steps: 100,
                warmup_steps: 40,
                average_steps: 20,
                ..Default::default()
            },
        );

        let light_white = solve_spectral_light(
            &baked,
            &flow,
            &cfg.light,
            LightSolveOptions {
                direct_samples: 12,
                bounce_samples: 24,
                volume_samples: 4,
                sand_albedo: 0.70,
                ..Default::default()
            },
        );
        let light_black = solve_spectral_light(
            &baked,
            &flow,
            &cfg.light,
            LightSolveOptions {
                direct_samples: 12,
                bounce_samples: 24,
                volume_samples: 4,
                sand_albedo: 0.0,
                ..Default::default()
            },
        );

        let mut overhang_white = 0.0_f64;
        let mut overhang_black = 0.0_f64;
        let mut count = 0usize;
        for i in 0..baked.patches.len() {
            if baked.patches.material[i] == reef_kernels::PatchMaterial::LiveRock as u8
                && baked.patches.norm_y[i] < -0.25
            {
                overhang_white += light_white.peak_patch_par[i] as f64;
                overhang_black += light_black.peak_patch_par[i] as f64;
                count += 1;
            }
        }
        assert!(count > 10);
        assert!(overhang_white > overhang_black * 1.3);
    }

    #[test]
    fn phase1_thermal_conservation_and_thermostat() {
        let cfg = TankConfig::default();
        let mut w = ReefWorld::build(
            cfg,
            FlowSolveOptions {
                coarse_steps: 250,
                warmup_steps: 80,
                average_steps: 30,
                ..Default::default()
            },
            LightSolveOptions {
                direct_samples: 4,
                bounce_samples: 4,
                volume_samples: 4,
                ..Default::default()
            },
        );

        let mid = w.thermal.bulk_dims.idx(15, 7, 10);
        w.thermal.temp_c[mid] += 4.0;
        let e0 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        w.thermal.step(&w.config, &w.flow, 12.0, 120.0, true);
        let e1 = w.thermal.total_bulk_thermal_energy_j(&w.flow);
        let rel_err = (e1 - e0).abs() / e0.abs();
        assert!(rel_err < 1e-4);

        let mut last = w.step_seconds(600.0);
        for _ in 0..24 {
            last = w.step_seconds(600.0);
        }
        assert!(
            (last.thermal.mean_water_temp_c - 25.5).abs() < 0.8,
            "mean_water_temp_c={} (heater_on={})",
            last.thermal.mean_water_temp_c,
            last.thermal.heater_on
        );
        assert!(
            last.thermal.evap_rate_ml_per_day > 50.0 && last.thermal.evap_rate_ml_per_day < 1500.0
        );
        assert!((last.thermal.salinity_ppt - 35.0).abs() < 1e-5);
    }

    // The long-horizon Jaubert breakdown and Phase 3 ecology scenarios (healthy vs high flow,
    // grazing, low-flow cyano) live in `reef-cli verify`, which CI runs as parallel jobs.
}

/// The standing wave a tank's wave box makes over its sand bed (mean bed height from the baked
/// sand surface).
pub(crate) fn wave_for(
    config: &TankConfig,
    baked: &BakedAquascape,
) -> Option<crate::wavebox::StandingWave> {
    let cfg = config.wavebox.as_ref()?;
    let n = baked.sand_height_2d.len().max(1) as f32;
    let mean_bed_y = baked.sand_height_2d.iter().sum::<f32>() / n;
    Some(crate::wavebox::StandingWave::new(
        cfg,
        &config.dimensions,
        mean_bed_y,
    ))
}
