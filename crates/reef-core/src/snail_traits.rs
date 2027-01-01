//! The snails, crabs and brittle stars that crawl over rock, sand and glass, one sheet each: how large they get,
//! what they eat and how they breed. [`crate::snail_life`] and [`crate::ecology`] run them.

use reef_kernels::units::DAYS_PER_YEAR;

/// Discrete clean-up crew snail species navigating the 2D `SurfacePatchGraph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SnailSpecies {
    /// Banded *Trochus* top-shell: rock & natural back-glass herbivore (grazes diatoms & green turf).
    Trochus,
    /// *Cerithium* sand snail: sand-bed detritivore & diatom grazer driving local bioturbation.
    Cerith,
    /// *Stomatella*: a flat, slug-like trochid with an ear-shaped shell, on rock and glass at night,
    /// under the rocks by day.
    Stomatella,
    /// *Columbella*, a dove snail: small, on rock and glass, breeds fast from clear egg capsules.
    Columbella,
    /// *Nassarius*: a scavenger that lies buried in the sand, siphon out, until it smells food.
    Nassarius,
    /// Small hermit crab, on rock and sand but never on glass: grazer and scavenger.
    HermitCrab,
    /// *Collonista*: a tiny round top-shell that comes with live rock, out at night like *Stomatella*.
    Collonista,
    /// *Lithopoma tectum* (sold as *Astraea*): a knobbly cone that grazes rock and glass.
    Astraea,
    /// *Turbo fluctuosus*: a large turban snail that eats much, hair algae above all.
    Turbo,
    /// *Mithraculus sculptus*, the emerald crab: under the rock by day, plucks algae and scavenges at night.
    EmeraldCrab,
    /// *Ophiocoma echinata*, a brittle star: under the rock by day, gathers waste and leftovers at night.
    BrittleStar,
    /// *Ophiolepis superba*, the banded serpent star: a brittle star with smooth arms that lives the same way.
    SerpentStar,
    /// *Lithopoma phoebium* (sold as spiny star *Astraea*): with long spines around the edge; lives like *Astraea*.
    StarSnail,
}

/// How a species multiplies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Breeding {
    /// Not in a tank.
    None,
    /// The female lays egg masses after mating, on the glass or rock next to her.
    EggMasses,
    /// All ripe animals shed eggs and sperm into the water in the nights around the full moon.
    Spawning,
    /// The same on any night.
    SpawningAnyNight,
}

/// Everything that tells one snail species from another. Sizes belong to a snail of scale 1;
/// tissue, shell and eggs go with the cube of the scale, grazed area with its square.
#[derive(Clone, Copy, Debug)]
pub struct SnailTraits {
    pub name: &'static str,
    /// Name of its columns in `telemetry.csv`, and of its number in the settings of the tank (`<key>_count`).
    pub key: &'static str,
    /// Shell length (m) at scale 1, and the largest scale it grows to.
    pub length_m: f32,
    pub max_scale: f32,
    /// Dry soft tissue and shell (g).
    pub tissue_g: f32,
    pub shell_g: f32,
    /// Share of its tissue burnt per day when well fed at 25.5 C, and the most it can eat.
    pub upkeep_per_day: f32,
    pub ration_per_day: f32,
    /// Share of the food absorbed; the rest leaves as faeces.
    pub absorbed: f32,
    /// Ground grazed per day (m^2), and how well it takes up diatoms, turf, cyanobacteria,
    /// detritus, the film on hard surfaces and hair algae while passing.
    pub graze_m2_per_day: f32,
    pub bite: [f32; 6],
    /// Crawling speed relative to a Trochus, and surface patches passed in ten minutes of grazing: at least so
    /// many, more if the ground it clears takes more.
    pub speed: f32,
    pub strides: usize,
    /// Fastest growth of the shell (m/day).
    pub growth_m_per_day: f32,
    pub breeding: Breeding,
    /// Scale at which it can breed, and the share of its tissue one clutch takes.
    pub mature_scale: f32,
    pub clutch: f32,
    /// Days between two clutches, until the eggs hatch, and from laying until the young are big
    /// enough to follow.
    pub rest_days: f32,
    pub hatching_days: f32,
    pub nursery_days: f32,
    /// Young that live that long per clutch where there is plenty to eat, and their scale then.
    pub young: f32,
    pub young_scale: f32,
    /// How long a full-grown one lives on average (days); none where unknown, and it does not die of age.
    pub lives_days: Option<f32>,
    /// Water (L/h) that one of scale 1 combs for crumbs while it is out.
    pub combs_l_per_h: f32,
    pub molts: Option<Molting>,
}

/// How a crab sheds its shell. It grows into the new one with the tissue it has saved up, and stays hidden
/// while that is soft.
#[derive(Clone, Copy, Debug)]
pub struct Molting {
    /// Days from one molt to the next at scale 1, longer in proportion for larger ones.
    pub every_days: f32,
    /// Share of its tissue that goes with the old shell.
    pub shed: f32,
}

const TROCHUS: SnailTraits = SnailTraits {
    name: "Trochus",
    key: "trochus",
    length_m: 0.019,
    max_scale: 1.5,
    tissue_g: 0.12,
    shell_g: 1.5,
    upkeep_per_day: 0.02,
    ration_per_day: 0.24,
    absorbed: 0.5,
    graze_m2_per_day: 0.035,
    bite: [1.40, 1.25, 0.25, 0.35, 1.0, 1.25],
    speed: 1.0,
    strides: 1,
    // 2.3 to 2.6 mm a month in young Trochus niloticus on a reef flat
    growth_m_per_day: 0.0025 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: Some(3.0 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const CERITH: SnailTraits = SnailTraits {
    name: "Cerith",
    key: "cerith",
    length_m: 0.024,
    max_scale: 1.25,
    tissue_g: 0.05,
    shell_g: 1.0,
    upkeep_per_day: 0.02,
    ration_per_day: 0.24,
    absorbed: 0.5,
    graze_m2_per_day: 0.020,
    bite: [1.45, 0.0, 0.75, 0.90, 0.0, 0.75],
    speed: 1.15,
    strides: 1,
    growth_m_per_day: 0.0020 / 30.0,
    // Cerithium moniliferum: 1500 to 2000 eggs of about 0.2 mm in a clump, crawling young after
    // 16 days, a hidden life at a fraction of a millimetre for months
    breeding: Breeding::EggMasses,
    mature_scale: 0.5,
    clutch: 0.04,
    rest_days: 30.0,
    hatching_days: 16.0,
    nursery_days: 75.0,
    young: 1.5,
    young_scale: 0.17,
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const STOMATELLA: SnailTraits = SnailTraits {
    name: "Stomatella",
    key: "stomatella",
    // Shells of S. varia are 6 to 17 mm long; the animal reaches 25 mm
    length_m: 0.014,
    max_scale: 1.25,
    tissue_g: 0.10,
    // A thin ear of a shell, smaller than the animal
    shell_g: 0.15,
    upkeep_per_day: 0.02,
    // It has only the night to eat in
    ration_per_day: 0.19,
    absorbed: 0.5,
    graze_m2_per_day: 0.080,
    bite: [1.40, 0.90, 0.60, 0.50, 1.0, 0.90],
    // Quick for a snail: it has to get to its food and back in one night
    speed: 1.5,
    strides: 3,
    growth_m_per_day: 0.0021 / 30.0,
    breeding: Breeding::Spawning,
    mature_scale: 0.5,
    clutch: 0.08,
    rest_days: 20.0,
    hatching_days: 0.0,
    nursery_days: 30.0,
    young: 3.0,
    young_scale: 0.20,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: None,
};

const COLUMBELLA: SnailTraits = SnailTraits {
    name: "Dove snail",
    key: "columbella",
    length_m: 0.013,
    max_scale: 1.15,
    tissue_g: 0.02,
    shell_g: 0.35,
    upkeep_per_day: 0.02,
    ration_per_day: 0.10,
    absorbed: 0.5,
    graze_m2_per_day: 0.012,
    bite: [1.40, 0.60, 0.40, 0.40, 1.0, 0.60],
    speed: 0.9,
    strides: 1,
    growth_m_per_day: 0.0020 / 30.0,
    // Columbella mercatoria: domes 2 to 3 mm wide, of which 4 to 8 young crawl out after 33 days;
    // those of Euplica in aquaria hold 3 to 9 eggs. How often it lays and how many of the young
    // live on are assumed
    breeding: Breeding::EggMasses,
    mature_scale: 0.6,
    clutch: 0.05,
    rest_days: 10.0,
    hatching_days: 33.0,
    nursery_days: 45.0,
    young: 4.0,
    young_scale: 0.18,
    // One to two years, without a source for the family. Any day may be the last
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

const NASSARIUS: SnailTraits = SnailTraits {
    name: "Nassarius",
    key: "nassarius",
    length_m: 0.021,
    max_scale: 1.15,
    tissue_g: 0.08,
    shell_g: 1.0,
    // It lies still most of its life, and gorges on what it finds
    upkeep_per_day: 0.012,
    ration_per_day: 3.0,
    absorbed: 0.7,
    graze_m2_per_day: 0.008,
    bite: [0.10, 0.0, 0.0, 0.60, 0.0, 0.0],
    speed: 1.6,
    strides: 10,
    growth_m_per_day: 0.0015 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    combs_l_per_h: 0.0,
    molts: None,
};

/// A hermit crab clears over four times as much turf as a dove snail (Altman-Kurosaki et al. 2018).
/// Its upkeep is that of a crustacean of 0.5 g fresh, as in [`crate::shrimp`]. Size, ration, armour and the time
/// between molts are assumed. A larger one finds an empty shell that fits.
const HERMIT_CRAB: SnailTraits = SnailTraits {
    name: "Hermit crab",
    key: "hermit_crab",
    // Of the shell it lives in
    length_m: 0.018,
    max_scale: 1.5,
    tissue_g: 0.10,
    // Lime in its armour; the hind part of the body is soft
    shell_g: 0.05,
    upkeep_per_day: 0.05,
    ration_per_day: 0.30,
    absorbed: 0.5,
    graze_m2_per_day: 0.050,
    bite: [0.50, 1.25, 0.25, 0.90, 0.40, 1.25],
    speed: 3.0,
    strides: 3,
    // Only when it molts
    growth_m_per_day: 0.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: Some(Molting {
        every_days: 45.0,
        shed: 0.06,
    }),
};

/// *Collonista*: up to 6 mm, many below 3 mm, eats films and diatoms at night, multiplies in tanks and
/// comes out of eggs and larvae that settle within days. Tissue goes with the cube of the length of a
/// Trochus; upkeep, ration and ground grazed are those of a Trochus for its mass (powers -1/4 and
/// 3/4). Growth and breeding are assumed.
const COLLONISTA: SnailTraits = SnailTraits {
    name: "Collonista",
    key: "collonista",
    length_m: 0.0045,
    max_scale: 1.33,
    tissue_g: 0.0016,
    shell_g: 0.020,
    upkeep_per_day: 0.059,
    ration_per_day: 0.70,
    absorbed: 0.5,
    graze_m2_per_day: 0.0014,
    bite: [1.40, 0.60, 0.40, 0.40, 1.0, 0.30],
    speed: 0.4,
    strides: 1,
    growth_m_per_day: 0.0010 / 30.0,
    breeding: Breeding::SpawningAnyNight,
    mature_scale: 0.6,
    clutch: 0.10,
    rest_days: 20.0,
    hatching_days: 0.0,
    nursery_days: 30.0,
    young: 2.0,
    young_scale: 0.25,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: None,
};

/// *Mithraculus sculptus*. Sizes are lengths of the carapace, up to 4 cm. Fresh mass 0.45 g times the cube of
/// the length in cm (assumed for a broad, flat crab), a seventh of it dry flesh and another seventh lime
/// (assumed); upkeep that of a crustacean of that mass, as in [`crate::shrimp`]. It grazes for its mass as much as
/// the hermit crab, turf and hair algae first (it eats most seaweeds, Stachowicz & Hay 1996), and takes
/// pellets and flesh over algae when it can choose. Time between molts and speed are assumed.
const EMERALD_CRAB: SnailTraits = SnailTraits {
    name: "Emerald crab",
    key: "emerald_crab",
    length_m: 0.022,
    max_scale: 1.8,
    tissue_g: 0.67,
    shell_g: 0.67,
    upkeep_per_day: 0.05,
    // Twice that of a day's work, since it has only the night
    ration_per_day: 0.50,
    absorbed: 0.5,
    graze_m2_per_day: 0.42,
    bite: [0.40, 1.25, 0.25, 0.50, 0.30, 1.35],
    speed: 4.0,
    strides: 4,
    growth_m_per_day: 0.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.0,
    molts: Some(Molting {
        every_days: 60.0,
        shed: 0.06,
    }),
};

/// *Ophiocoma echinata*. Sizes are widths of the disk, up to 32 mm. Tissue and breathing go by those of other
/// brittle stars for the width of the disk (19 ug C times mm^2.796; 0.6 nmol O2/h times mm^2.60 near 0 C, twice
/// as fast 10 C warmer), see `docs/sources/crab-star.md`. Skeleton 80% of the dry mass (assumed). Its food
/// is waste, algae, crumbs and leftovers; ground swept, water combed and growth are assumed.
const BRITTLE_STAR: SnailTraits = SnailTraits {
    name: "Brittle star",
    key: "brittle_star",
    length_m: 0.018,
    max_scale: 1.78,
    tissue_g: 0.154,
    shell_g: 0.62,
    upkeep_per_day: 0.032,
    // It has only the night to eat in
    ration_per_day: 0.34,
    absorbed: 0.5,
    graze_m2_per_day: 0.120,
    bite: [0.30, 0.30, 0.10, 1.00, 0.20, 0.10],
    speed: 5.0,
    strides: 5,
    growth_m_per_day: 0.0004 / 30.0,
    breeding: Breeding::None,
    mature_scale: 1.0,
    clutch: 0.0,
    rest_days: 0.0,
    hatching_days: 0.0,
    nursery_days: 0.0,
    young: 0.0,
    young_scale: 0.0,
    lives_days: None,
    combs_l_per_h: 0.3,
    molts: None,
};

/// *Ophiolepis superba*, up to 27 mm across the disk and 30 cm from tip to tip. It lives on waste and carrion. Not
/// known to comb the water, so it does not; for the rest that of the brittle star, whose tissue goes with the disk.
const SERPENT_STAR: SnailTraits = SnailTraits {
    name: "Serpent star",
    key: "serpent_star",
    max_scale: 1.5,
    // More of a scavenger (assumed)
    bite: [0.20, 0.10, 0.10, 1.00, 0.20, 0.05],
    combs_l_per_h: 0.0,
    ..BRITTLE_STAR
};

/// *Lithopoma tectum*, up to 63 mm high in the wild, sold at 2 to 3 cm. Tissue goes with the cube of the length of
/// a Trochus; upkeep, ration and ground grazed are those of a Trochus for its mass (powers -1/4 and 3/4).
/// Growth is assumed.
const ASTRAEA: SnailTraits = SnailTraits {
    name: "Astraea",
    key: "astraea",
    length_m: 0.024,
    max_scale: 2.6,
    tissue_g: 0.24,
    shell_g: 3.4,
    upkeep_per_day: 0.017,
    ration_per_day: 0.20,
    graze_m2_per_day: 0.059,
    bite: [1.40, 1.25, 0.30, 0.35, 1.0, 1.0],
    speed: 0.8,
    // Enough of the 4 mm patches for the ground it grazes
    strides: 4,
    growth_m_per_day: 0.0015 / 30.0,
    // 2 to 3 years, from an aquarium site without a source
    lives_days: Some(2.5 * DAYS_PER_YEAR),
    ..TROCHUS
};

/// *Turbo fluctuosus*, 25 to 86 mm, sold at 3 to 4 cm: scaled from a Trochus like *Astraea*. Growth is assumed.
const TURBO: SnailTraits = SnailTraits {
    name: "Turbo",
    key: "turbo",
    length_m: 0.034,
    max_scale: 2.5,
    tissue_g: 0.69,
    shell_g: 9.0,
    upkeep_per_day: 0.013,
    ration_per_day: 0.155,
    graze_m2_per_day: 0.13,
    bite: [1.25, 1.40, 0.40, 0.35, 0.90, 1.60],
    speed: 1.3,
    strides: 8,
    growth_m_per_day: 0.0025 / 30.0,
    // 1 to 2 years, from an aquarium site without a source
    lives_days: Some(1.5 * DAYS_PER_YEAR),
    ..TROCHUS
};

/// *Lithopoma phoebium*, up to 76 mm in the wild, sold at 13 to 25 mm. The spines are a quarter of its width; without
/// them it is as wide as a *Trochus*, so flesh, shell, upkeep and ground grazed are those of *Trochus* (estimated).
/// The rest is as in *Astraea*.
const STAR_SNAIL: SnailTraits = SnailTraits {
    name: "Spiny star snail",
    key: "star_snail",
    length_m: 0.025,
    max_scale: 3.0,
    // The shops say that it likes hair algae best (amount assumed)
    bite: [1.40, 1.25, 0.30, 0.35, 1.0, 1.25],
    speed: 0.8,
    growth_m_per_day: ASTRAEA.growth_m_per_day,
    lives_days: ASTRAEA.lives_days,
    ..TROCHUS
};

/// Number of snail species, crabs and the brittle star included.
pub const N_SNAILS: usize = SnailSpecies::ALL.len();

impl SnailSpecies {
    pub const ALL: [Self; 13] = [
        Self::Trochus,
        Self::Cerith,
        Self::Stomatella,
        Self::Columbella,
        Self::Nassarius,
        Self::HermitCrab,
        Self::Collonista,
        Self::Astraea,
        Self::Turbo,
        Self::EmeraldCrab,
        Self::BrittleStar,
        Self::SerpentStar,
        Self::StarSnail,
    ];

    /// Those that carry a shell, in the order of `reef_procgen::snail::SNAILS` and of the viewer's lists.
    pub const SHELLED: [Self; 10] = [
        Self::Trochus,
        Self::Cerith,
        Self::Stomatella,
        Self::Columbella,
        Self::Nassarius,
        Self::HermitCrab,
        Self::Collonista,
        Self::Astraea,
        Self::Turbo,
        Self::StarSnail,
    ];

    /// It looks for pieces of food and dead snails.
    pub fn scavenges(self) -> bool {
        matches!(self, Self::Nassarius) || self.on_legs()
    }

    /// It hides in the shade of the rock by day and grazes at night.
    pub fn nocturnal(self) -> bool {
        matches!(
            self,
            Self::Stomatella
                | Self::Collonista
                | Self::EmeraldCrab
                | Self::BrittleStar
                | Self::SerpentStar
        )
    }

    /// It walks on legs or arms: over all of the rock, undersides included, and the sand, but not up glass.
    pub fn on_legs(self) -> bool {
        matches!(
            self,
            Self::HermitCrab | Self::EmeraldCrab | Self::BrittleStar | Self::SerpentStar
        )
    }

    /// It crawls up the panes.
    pub fn climbs_glass(self) -> bool {
        !self.on_legs() && !self.on_sand()
    }

    /// It lives on the sand and never climbs; the others live on rock and glass.
    pub fn on_sand(self) -> bool {
        matches!(self, Self::Cerith | Self::Nassarius)
    }

    pub fn traits(self) -> &'static SnailTraits {
        match self {
            Self::Trochus => &TROCHUS,
            Self::Cerith => &CERITH,
            Self::Stomatella => &STOMATELLA,
            Self::Columbella => &COLUMBELLA,
            Self::Nassarius => &NASSARIUS,
            Self::HermitCrab => &HERMIT_CRAB,
            Self::Collonista => &COLLONISTA,
            Self::EmeraldCrab => &EMERALD_CRAB,
            Self::BrittleStar => &BRITTLE_STAR,
            Self::SerpentStar => &SERPENT_STAR,
            Self::Astraea => &ASTRAEA,
            Self::Turbo => &TURBO,
            Self::StarSnail => &STAR_SNAIL,
        }
    }
}
