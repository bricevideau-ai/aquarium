//! Tanks laid out by hand after real ones: size, rocks, pumps, lamps, water, and corals that are put in
//! full-grown, each at its own place.
//!
//! The first is the reef of Andrea Minnella, shown on DaniReef in April 2023; what was taken from there
//! and what is guessed is in `docs/sources/showcase-tanks.md`.

use reef_kernels::PatchMaterial;
use reef_procgen::{AquascapeConfig, JaubertBedConfig, RockArchetype, RockPiece, TankDimensions};

use crate::config::{
    CleanupCrewConfig, FeedingConfig, GlassAlgaePolicy, HeldWater, LightFixtureConfig, PanePolicy,
    PumpConfig, PumpSchedule, TankConfig, ThermalEvapConfig,
};
use crate::coral::{Size, StonySpecies};
use crate::ecology::SnailSpecies;
use crate::fish::FishSpecies;
use crate::mat_coral::MatSpecies;
use crate::per_species::counts;
use crate::shrimp::ShrimpSpecies;
use crate::stock::Kind;
use crate::vec3::{dot, V3};
use crate::world::ReefWorld;

/// A coral at its place.
#[derive(Clone, Copy, Debug)]
pub struct Planting {
    pub kind: Kind,
    /// Colour form.
    pub form: u8,
    /// Where its foot is (cm): from the left, above the floor, from the back.
    pub at_cm: V3,
    pub size: Grown,
}

#[derive(Clone, Copy, Debug)]
pub enum Grown {
    /// A colony, grown until its skeleton is this high or this wide (cm), with branches so many times as
    /// thick as usual.
    Colony(f32, f32, f32),
    /// Heads of a mat, each this large (polyps or cm^2, see `Traits::divides_at`, which limits it).
    Heads(usize, f32),
}

/// A tank after a real one.
pub struct Showcase {
    pub name: &'static str,
    /// What the command line calls it.
    pub arg: &'static str,
    pub config: fn() -> TankConfig,
    pub corals: &'static [Planting],
}

pub const SHOWCASES: [Showcase; 1] = [Showcase {
    name: "Euphyllia garden",
    arg: "euphyllia-garden",
    config: euphyllia_garden,
    corals: GARDEN_CORALS,
}];

impl Showcase {
    pub fn named(arg: &str) -> Option<&'static Showcase> {
        SHOWCASES.iter().find(|s| s.arg == arg)
    }
}

const fn colony(species: StonySpecies, form: u8, at_cm: V3, high: f32, wide: f32) -> Planting {
    Planting {
        kind: Kind::Stony(species),
        form,
        at_cm,
        size: Grown::Colony(high, wide, 1.0),
    }
}

/// The same with branches `by` times as thick.
const fn stout(coral: Planting, by: f32) -> Planting {
    match coral.size {
        Grown::Colony(high, wide, _) => Planting {
            size: Grown::Colony(high, wide, by),
            ..coral
        },
        Grown::Heads(..) => coral,
    }
}

const fn mat(species: MatSpecies, form: u8, at_cm: V3, heads: usize, large: f32) -> Planting {
    Planting {
        kind: Kind::Mat(species),
        form,
        at_cm,
        size: Grown::Heads(heads, large),
    }
}

use MatSpecies::{Discosoma, Rhodactis, Zoanthus};
use StonySpecies::{
    Caulastrea, Favites, Frogspawn, Goniopora, Hammer, Humilis, Lobophyllia, Montipora,
    Seriatopora, Staghorn, Stylophora, Tenuis, Torch, WallHammer,
};

/// Read off the front view, back to front. Where the coral of the real tank is not simulated, the
/// nearest one that is stands in for it.
const GARDEN_CORALS: &[Planting] = &[
    // Upper half: branching small-polyped corals
    stout(colony(Humilis, 1, [21.0, 28.0, 12.0], 14.0, 13.0), 1.25),
    stout(colony(Staghorn, 1, [33.0, 29.0, 10.0], 13.0, 16.0), 1.1),
    stout(colony(Humilis, 0, [78.0, 29.0, 12.0], 13.0, 14.0), 1.25),
    stout(colony(Humilis, 0, [72.0, 29.0, 13.0], 11.0, 10.0), 1.25),
    stout(colony(Tenuis, 0, [92.0, 28.0, 11.0], 13.0, 20.0), 1.2),
    stout(colony(Staghorn, 1, [44.0, 28.0, 11.0], 15.0, 14.0), 1.1),
    stout(colony(Tenuis, 0, [101.0, 28.0, 12.0], 9.0, 13.0), 1.1),
    stout(colony(Tenuis, 4, [48.5, 22.5, 28.0], 18.0, 25.0), 1.4),
    stout(colony(Tenuis, 4, [61.0, 21.5, 27.0], 14.0, 19.0), 1.4),
    stout(colony(Seriatopora, 4, [75.0, 21.5, 30.0], 13.0, 15.0), 1.6),
    stout(colony(Tenuis, 5, [14.0, 23.0, 31.0], 17.0, 22.0), 1.3),
    stout(colony(Seriatopora, 4, [83.0, 21.0, 30.0], 18.0, 22.0), 1.6),
    stout(colony(Seriatopora, 4, [89.5, 20.0, 27.0], 13.0, 14.0), 1.6),
    stout(colony(Tenuis, 0, [32.0, 27.0, 29.0], 9.0, 14.0), 1.2),
    colony(Montipora, 4, [25.5, 27.5, 26.0], 10.0, 7.0),
    stout(colony(Tenuis, 0, [100.7, 25.0, 25.0], 9.0, 13.0), 1.2),
    colony(Staghorn, 4, [109.0, 24.0, 25.0], 6.0, 8.0),
    colony(Humilis, 0, [60.0, 17.0, 27.0], 9.0, 7.0),
    stout(colony(Stylophora, 0, [68.0, 18.0, 32.0], 9.0, 11.0), 1.5),
    colony(Favites, 0, [9.0, 14.0, 32.0], 5.0, 9.0),
    // Lower half: large polyps, one against the other
    colony(WallHammer, 0, [14.1, 3.0, 42.0], 6.5, 9.5),
    colony(Goniopora, 1, [75.5, 3.0, 41.0], 7.0, 7.0),
    colony(Caulastrea, 0, [58.5, 6.0, 31.0], 9.0, 8.0),
    colony(Hammer, 1, [25.0, 14.5, 28.5], 5.8, 11.7),
    colony(Frogspawn, 4, [36.7, 11.0, 29.0], 5.8, 10.4),
    colony(Torch, 6, [47.7, 13.0, 27.0], 5.2, 7.8),
    colony(Frogspawn, 5, [17.8, 9.0, 32.0], 5.8, 10.4),
    colony(Frogspawn, 5, [28.0, 9.5, 31.0], 5.2, 10.4),
    colony(Frogspawn, 5, [46.8, 7.0, 33.0], 5.8, 9.1),
    colony(Frogspawn, 4, [90.1, 8.0, 31.0], 5.2, 7.8),
    colony(Torch, 7, [99.9, 16.0, 27.0], 5.2, 14.3),
    colony(Torch, 1, [97.0, 11.5, 33.0], 5.2, 10.4),
    colony(Frogspawn, 5, [106.9, 12.0, 32.0], 4.6, 7.8),
    colony(Hammer, 3, [23.8, 6.0, 38.0], 5.2, 7.8),
    colony(Frogspawn, 6, [35.0, 3.0, 40.0], 7.5, 11.7),
    colony(Frogspawn, 1, [43.0, 4.0, 37.0], 5.8, 6.5),
    colony(Hammer, 4, [46.1, 3.0, 43.0], 4.6, 6.5),
    colony(Hammer, 6, [55.2, 3.0, 41.0], 6.9, 13.0),
    colony(Goniopora, 0, [84.0, 3.0, 41.0], 7.0, 8.0),
    colony(Torch, 1, [5.6, 3.0, 39.0], 10.3, 10.4),
    // Not of their kin: last, so that this dome fills what the others leave
    colony(Caulastrea, 2, [66.0, 3.0, 35.0], 13.0, 18.0),
    colony(Lobophyllia, 1, [21.0, 3.0, 47.0], 2.5, 4.0),
    colony(Lobophyllia, 0, [30.5, 3.0, 47.0], 2.5, 4.0),
    // Mats between them
    mat(Zoanthus, 1, [95.2, 6.0, 40.0], 70, 1.0),
    mat(Zoanthus, 6, [106.9, 6.0, 40.0], 60, 1.0),
    mat(Zoanthus, 4, [38.5, 3.0, 45.5], 14, 1.0),
    mat(Zoanthus, 0, [69.0, 3.0, 45.0], 10, 1.0),
    mat(Rhodactis, 8, [114.0, 3.0, 43.0], 1, 36.0),
    mat(Discosoma, 0, [6.0, 3.0, 45.0], 2, 16.0),
];

/// A rock in centimetres: middle, half its size, and how it is turned about the upright axis (rad).
/// `cluster`: those of one cluster melt into each other.
type Rock = (RockArchetype, V3, V3, f32, u16);

const GARDEN_ROCKS: &[Rock] = {
    use RockArchetype::{Boulder, Shelf};
    &[
        // Left island: two feet, a wall behind, a shelf that hangs over the front
        (Boulder, [22.0, 6.0, 18.0], [13.0, 8.0, 9.5], 0.2, 0),
        (Boulder, [43.0, 5.0, 16.0], [12.0, 8.0, 8.5], -0.3, 1),
        (Boulder, [16.0, 17.0, 20.0], [6.5, 9.0, 6.5], 0.5, 0),
        (Boulder, [40.0, 16.0, 14.0], [9.0, 9.0, 6.0], 0.1, 1),
        (Shelf, [15.0, 23.0, 24.0], [8.0, 2.6, 8.0], 0.2, 0),
        (Shelf, [32.0, 24.0, 20.0], [13.0, 2.8, 9.0], -0.1, 1),
        (Shelf, [49.0, 23.0, 19.0], [9.0, 2.6, 7.5], 0.15, 1),
        (Boulder, [24.0, 24.0, 11.0], [9.0, 5.0, 5.0], 0.3, 2),
        (Boulder, [36.0, 26.0, 10.0], [6.0, 4.0, 4.5], 0.9, 2),
        // Right island
        (Boulder, [84.0, 6.0, 17.0], [14.0, 8.0, 9.5], 0.3, 3),
        (Boulder, [101.0, 5.0, 19.0], [10.0, 7.5, 8.5], -0.2, 4),
        (Boulder, [83.0, 16.0, 17.0], [9.0, 9.0, 7.5], 0.6, 3),
        (Boulder, [101.0, 14.0, 17.0], [7.0, 7.5, 6.0], 0.2, 4),
        (Shelf, [81.0, 22.0, 22.0], [11.0, 2.6, 8.0], 0.1, 3),
        (Shelf, [101.0, 21.5, 20.0], [10.0, 2.4, 7.0], -0.15, 4),
        (Boulder, [76.0, 25.0, 11.5], [7.0, 5.0, 5.0], 0.4, 5),
        (Boulder, [95.0, 24.0, 10.5], [8.0, 4.5, 5.0], -0.4, 5),
        // Ledges at half height
        (Boulder, [25.0, 8.0, 27.0], [9.0, 4.5, 5.5], 0.1, 0),
        (Boulder, [37.0, 5.5, 28.0], [7.0, 4.5, 5.5], -0.3, 1),
        (Boulder, [47.5, 7.0, 26.5], [5.0, 5.0, 5.0], 0.7, 1),
        (Boulder, [8.5, 10.5, 26.0], [4.5, 3.5, 4.5], 0.0, 0),
        (Boulder, [63.0, 8.0, 25.0], [7.0, 7.5, 6.5], 0.3, 3),
        (Boulder, [97.0, 6.5, 29.0], [8.0, 7.0, 5.0], 0.2, 4),
        (Boulder, [107.0, 6.0, 30.0], [4.5, 5.0, 4.5], 0.8, 4),
        (Boulder, [17.0, 4.0, 32.0], [5.0, 4.0, 4.0], 0.5, 0),
        // The stone that carries the button polyps
        (Boulder, [101.0, 2.5, 38.0], [9.5, 3.8, 3.8], 0.0, 6),
    ]
};

fn euphyllia_garden() -> TankConfig {
    let dimensions = TankDimensions {
        length_x: 1.20,
        height_y: 0.50,
        depth_z: 0.50,
        water_surface_y: 0.46,
    };
    // A few centimetres of sand straight on the floor. The model wants some space below it
    let bed = JaubertBedConfig {
        plenum_height_m: 0.003,
        sand_mean_depth_m: 0.020,
        sand_undulation_m: 0.006,
        grain_diameter_mm: 1.5,
        ..Default::default()
    };
    let mut rocks = GARDEN_ROCKS.to_vec();
    // Corals of the foot of the reef stand on a stone of their own
    rocks.extend(GARDEN_CORALS.iter().filter(|c| c.at_cm[1] < 5.0).map(|c| {
        let [x, _, z] = c.at_cm;
        let small = matches!(c.kind, Kind::Mat(_));
        let half = if small {
            [2.0, 1.1, 1.8]
        } else {
            [2.8, 2.0, 2.5]
        };
        // Stones at the front stay clear of the glass
        let z = z.min(50.0 - 1.5 - half[2]);
        (RockArchetype::Boulder, [x, 1.6, z], half, 0.3 * x, 7)
    }));
    let pieces = rocks.iter().enumerate().map(|(k, rock)| {
        let &(archetype, at, half, turn, cluster_id) = rock;
        let (s, c) = (0.5 * turn).sin_cos();
        RockPiece {
            id: k as u32 + 1,
            seed: 0x5eed + 977 * k as u64,
            archetype,
            position: at.map(|v| 0.01 * v),
            rotation: [0.0, s, 0.0, c],
            scale: half.map(|v| 0.01 * v),
            cavity_strength: 0.8,
            strata_bias: 0.4,
            cluster_id,
        }
    });
    let aquascape = AquascapeConfig {
        max_sand_coverage: 1.0,
        pieces: pieces.collect(),
        ..Default::default()
    };
    // Two pumps of 10 000 L/h at 90 %, taking turns: when one runs the other rests
    let pump = |name: &str, x: f32, way: f32| PumpConfig {
        name: name.to_string(),
        position: [x, 0.37, 0.09],
        aim_dir: [way, -0.02, 0.30],
        flow_rate_lph: 4500.0,
        nozzle_radius_m: 0.030,
        cone_half_angle_deg: 30.0,
        power_w: 18.0,
        schedule: PumpSchedule::Steady,
        pipe: false,
    };
    let clean = PanePolicy::Cleaned;
    let mut config = TankConfig {
        dimensions,
        bed,
        aquascape,
        pumps: vec![pump("left", 0.06, 1.0), pump("right", 1.14, -1.0)],
        light: LightFixtureConfig {
            center_xz: [0.60, 0.25],
            mount_y_m: 0.72,
            // Three lamps side by side, taken as one
            panel_size_xz: [0.90, 0.14],
            beam_half_angle_deg: 45.0,
            // Blue, as in the pictures; strength set to give what was measured in the tank
            peak_flux_umol_s: [26.0, 98.0, 39.0, 15.5, 9.0],
            radiant_heat_w_at_peak: 60.0,
            ..Default::default()
        },
        thermal: ThermalEvapConfig {
            // Out of sight behind the rocks; the real one is in the sump
            heater_pos: [0.60, 0.10, 0.03],
            heater_power_w: 200.0,
            target_temp_c: 25.0,
            ..Default::default()
        },
        glass_algae_policy: GlassAlgaePolicy {
            front: clean,
            back: clean,
            left: clean,
            right: clean,
        },
        feeding: FeedingConfig {
            daily_feed_grams: 0.6,
            nori_g_per_day: 0.0,
            ..Default::default()
        },
        cleanup_crew: CleanupCrewConfig {
            snails: counts(&[(SnailSpecies::Trochus as usize, 8)]),
            shrimps: counts(&[(ShrimpSpecies::Amboinensis as usize, 1)]),
            fishes: counts(&[
                (FishSpecies::YellowTang as usize, 1),
                (FishSpecies::PurpleTang as usize, 1),
                (FishSpecies::Clownfish as usize, 3),
                (FishSpecies::Anthias as usize, 3),
                (FishSpecies::Cardinalfish as usize, 2),
                (FishSpecies::Wrasse as usize, 1),
            ]),
            ..Default::default()
        },
        macroalga: crate::macroalga::MacroalgaConfig {
            sargassum: false,
            ..Default::default()
        },
        held_water: Some(HeldWater {
            alk_dkh: 7.5,
            ca_mg_l: 410.0,
            mg_mg_l: 1325.0,
            no3_mg_l: 0.75,
            po4_mg_l: 0.04,
        }),
        showcase: Some("euphyllia-garden".to_string()),
        ..Default::default()
    };
    config.set_pump_turn_s(Some(5.0));
    config
}

/// How much a slope counts as distance, when a place for a coral is looked for (m).
const SLOPE_M: f32 = 0.02;

impl ReefWorld {
    /// Put in the corals of a tank laid out by hand, each on the rock nearest to its place.
    pub fn plant_showcase(&mut self, corals: &[Planting]) {
        let seed = self.config.aquascape.seed;
        for coral in corals {
            let at = coral.at_cm.map(|v| 0.01 * v);
            let Some(i) = self.rock_near(at) else {
                continue;
            };
            match (coral.kind, coral.size) {
                (Kind::Stony(species), Grown::Colony(high, wide, stout)) => {
                    let size = Size::grown(0.01 * high, 0.01 * wide, stout);
                    let form = Some(coral.form);
                    self.corals.plant(species, i, form, size, &self.baked, seed);
                }
                (Kind::Mat(species), Grown::Heads(heads, large)) => {
                    let usual = std::mem::replace(&mut self.config.mat_corals.polyps, large);
                    self.plant_mat(species, i, coral.form, heads);
                    self.config.mat_corals.polyps = usual;
                }
                _ => {}
            }
        }
        self.corals.refresh(&self.baked);
        self.corals.lay_bare(
            &self.baked,
            &self.light,
            &self.flow,
            &self.bulk_chem,
            &self.config.light.photoperiod,
        );
        self.corals_rearranged();
    }

    /// The patch of rock nearest to `at`, one that faces up rather than a steep one.
    fn rock_near(&self, at: V3) -> Option<usize> {
        let p = &self.baked.patches;
        let away = |i: usize| {
            let d = [p.pos_x[i] - at[0], p.pos_y[i] - at[1], p.pos_z[i] - at[2]];
            // Above or below counts less: the corals beside it hide that
            let d2 = d[0] * d[0] + 0.5 * d[1] * d[1] + d[2] * d[2];
            d2.sqrt() + SLOPE_M * (1.0 - p.norm_y[i])
        };
        (0..p.len())
            .filter(|&i| p.material[i] == PatchMaterial::LiveRock as u8 && p.norm_y[i] > 0.1)
            .filter(|&i| p.pos_y[i] > self.baked.field.sand_height(p.pos_x[i], p.pos_z[i]) + 0.008)
            .filter(|&i| {
                // Out of the pits
                let n = [p.norm_x[i], p.norm_y[i] + 1.0, p.norm_z[i]];
                let q = p.pos(i);
                let l = dot(n, n).sqrt();
                let above: V3 = std::array::from_fn(|k| q[k] + 0.012 * n[k] / l);
                self.baked.field.eval_rock_sdf(above) > 0.009
            })
            .min_by(|&a, &b| away(a).total_cmp(&away(b)))
    }
}
