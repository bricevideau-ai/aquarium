//! Procedural Indo-Pacific live-rock SDF composition and Jaubert sand topography.

use std::sync::Arc;

use reef_kernels::sdf_math::{
    fbm_2d, fbm_3d, quat_inv_rotate, sd_arch, sd_capsule, sd_ellipsoid, sd_round_box, smin,
    worley_3d,
};

use crate::config::{
    AquascapeConfig, AquascapePreset, JaubertBedConfig, RockArchetype, RockAttachment, RockPiece,
    TankDimensions,
};
use crate::support;

/// Upper bound of random rock rotation angles. Kept at 3.14 rather than `PI` so that
/// existing preset seeds keep producing the same aquascapes.
#[allow(clippy::approx_constant)]
const ROTATION_RANGE_RAD: f32 = 3.14;

/// Fast deterministic SplitMix64 PRNG (identical across Windows & Linux).
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// The numbers of the published generator (Steele, Lea & Flood 2014); the step is 2^64 over the golden ratio.
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    const MIX: [u64; 2] = [0xbf58_476d_1ce4_e5b9, 0x94d0_49bb_1331_11eb];

    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(Self::STEP),
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(Self::STEP);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(Self::MIX[0]);
        z = (z ^ (z >> 27)).wrapping_mul(Self::MIX[1]);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / (1u32 << 24) as f32)
    }

    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

fn quat_from_yaw_pitch_roll(yaw: f32, pitch: f32, roll: f32) -> [f32; 4] {
    let (sy, cy) = (yaw * 0.5).sin_cos();
    let (sp, cp) = (pitch * 0.5).sin_cos();
    let (sr, cr) = (roll * 0.5).sin_cos();
    let x = sr * cp * cy - cr * sp * sy;
    let y = cr * sp * cy + sr * cp * sy;
    let z = cr * cp * sy - sr * sp * cy;
    let w = cr * cp * cy + sr * sp * sy;
    let inv = 1.0 / (x * x + y * y + z * z + w * w).sqrt();
    [x * inv, y * inv, z * inv, w * inv]
}

/// Rock is closed this far below the sand (m), so that its foot is covered.
pub(crate) const FOOT_M: f32 = 0.002;
/// Allowance for the bumps of a rock, around the sphere that holds its base shape (m).
pub(crate) const BUMPS_M: f32 = 0.03;
/// Rockwork that covers too much sand is trimmed at most this often: rubble goes first, then all rocks shrink by
/// this factor in width.
const TRIMS: usize = 12;
const TRIMMED: f32 = 0.92;
/// Where sand counts as covered: rock this far above it (m).
pub(crate) const OVER_SAND_M: f32 = 0.004;

/// The surface of the sand.
mod sand {
    /// Waves: how many to a metre, at how many scales, and the seed they add to that of the tank.
    pub const WAVES_PER_M: f32 = 3.5;
    pub const OCTAVES: u32 = 3;
    pub const SEED: u32 = 777;
    /// It rises towards the back wall, as in most reef tanks: from front to back by this much of the height of
    /// the waves.
    pub const SLOPE: f32 = 0.6;
    /// It is never thinner than this (m), or than this share of the bed if that is less, nor higher than this over
    /// its mean height (m).
    pub const LEAST_M: f32 = 0.075;
    pub const LEAST_SHARE: f32 = 0.9;
    pub const HIGHEST_M: f32 = 0.02;
}

/// The base shapes of rocks, relative to their half-sizes `[x, y, z]` unless they are in m.
mod shape {
    /// Shelf: edges as round as it is thick, but no rounder than this share of its width. Least half-sizes of the
    /// flat part (m).
    pub const SHELF_ROUND: f32 = 0.35;
    pub const SHELF_LEAST_M: [f32; 3] = [0.005, 0.003, 0.005];
    /// Arch: radius of the bow, of the rock it is made of and at least (m), and how far the bow is lowered,
    /// relative to its radius.
    pub const ARCH_BOW: f32 = 0.72;
    pub const ARCH_THICK: f32 = 0.45;
    pub const ARCH_THICK_M: f32 = 0.014;
    pub const ARCH_LOW: f32 = 0.25;
    /// Branch: a stem and a side branch from it. Ends, radius relative to the depth, and least radius (m).
    pub const STEM: [[f32; 3]; 2] = [[-0.6, -0.6, 0.0], [0.55, 0.75, 0.2]];
    pub const STEM_THICK: f32 = 0.32;
    pub const STEM_THICK_M: f32 = 0.012;
    pub const SIDE: [[f32; 3]; 2] = [[0.0, -0.1, 0.0], [-0.45, 0.65, -0.3]];
    pub const SIDE_THICK: f32 = 0.26;
    pub const SIDE_THICK_M: f32 = 0.010;
    /// Over which distance the two melt into each other (m).
    pub const MELT_M: f32 = 0.012;
}

/// The relief of the simulated rock, made of noise. `PER_M` is how many cells or waves there are to a metre, and
/// heights and depths are in m. Seeds are added to that of the rock.
mod relief {
    /// Mixes the id of a rock into its seed: 2^32 over the golden ratio.
    pub const ID_MIX: u32 = 2_654_435_761;
    /// Further from the base shape than this there is no relief to work out (m).
    pub const REACH_M: f32 = 0.035;
    /// The shape is bent, so that the heads of old corals are not all alike: along each axis by noise from
    /// another place and seed.
    pub const BEND_PER_M: f32 = 13.0;
    pub const BEND_OCTAVES: u32 = 2;
    pub const BEND_M: f32 = 0.014;
    pub const BEND_Y: ([f32; 3], u32) = ([4.3, -2.1, 7.7], 11);
    pub const BEND_Z: ([f32; 3], u32) = ([-6.1, 5.9, -3.4], 23);
    /// The bend also moves the surface itself in and out, by this share.
    pub const BEND_OUT: f32 = 0.55;
    /// Large round heads of fossil corals that stand out: how high, and how wide in cells.
    pub const HEADS_PER_M: f32 = 21.0;
    pub const HEADS_WIDE: f32 = 0.85;
    pub const HEADS_M: f32 = 0.022;
    pub const HEADS_SEED: u32 = 37;
    /// Smaller lobes on them, about 2 cm across.
    pub const BUDS_PER_M: f32 = 46.0;
    pub const BUDS_WIDE: f32 = 0.78;
    pub const BUDS_M: f32 = 0.015;
    pub const BUDS_SEED: u32 = 73;
    /// Ledges of old plating corals: waves (rad/m) up the rock, how the bend shifts them (rad/m), and their height.
    pub const LEDGES: f32 = 48.0;
    pub const LEDGES_BENT: f32 = 95.0;
    pub const LEDGES_M: f32 = 0.0042;
    /// Caves: cells to a metre along each axis, how wide they are (in cells), and how deep for each cell.
    pub const CAVES_PER_M: [f32; 3] = [16.5, 19.0, 16.5];
    pub const CAVES_WIDE: f32 = 0.39;
    pub const CAVES_M: f32 = 0.044;
    pub const CAVES_SEED: u32 = 109;
}

/// Rocks of one cluster melt into each other over this distance (m). There are at most so many clusters; those
/// with higher numbers are taken to be of the last.
const MELT_M: f32 = 0.014;
pub(crate) const CLUSTERS: usize = 8;
/// Far away from any rock (m).
const FAR_M: f32 = 1e6;
/// Rocks further off than the nearest one by this much (m) cannot melt into it.
const SKIP_M: f32 = 0.02;
/// Step to either side for the slope of the distance (m).
const SLOPE_M: f32 = 0.002;

/// A round dome of height 1, by the distance from its middle and how wide it is.
fn dome(distance: f32, wide: f32) -> f32 {
    let r = (distance / wide).min(1.0);
    (1.0 - r * r).powi(2)
}

/// Evaluable continuous SDF for the live-rock aquascape and contoured aragonite sand bed.
#[derive(Clone, Debug)]
pub struct AquascapeField {
    pub tank: TankDimensions,
    pub bed: JaubertBedConfig,
    pub seed: u64,
    pub pieces: Vec<RockPiece>,
    /// Thin-neck cutoffs, clamped to their supported ranges.
    pub attachment: RockAttachment,
    /// Precomputed world-space AABBs `[min_x, min_y, min_z, max_x, max_y, max_z]` per piece.
    piece_aabbs: Vec<[f32; 6]>,
    /// Which rock is connected to the sand bed; rock that is not (floating fragments cut off by
    /// cave carving, or pieces stacked out of contact) is removed from the field.
    support: Option<Arc<SupportGrid>>,
    /// Distances looked up rather than worked out, in tanks with more than [`MANY_PIECES`].
    grid: Option<Arc<RockGrid>>,
}

/// More rocks than this and their distances are kept on a grid.
const MANY_PIECES: usize = 24;

/// Signed distance to the rock on the points of a grid that fills the water.
#[derive(Debug)]
struct RockGrid {
    n: [usize; 3],
    d: Vec<f32>,
}

impl RockGrid {
    /// Finer than the smallest lobes, which are about 2 cm across (m).
    const H: f32 = 0.004;

    fn build(field: &AquascapeField) -> Self {
        use rayon::prelude::*;
        let t = &field.tank;
        let n =
            [t.length_x, t.water_surface_y, t.depth_z].map(|l| (l / Self::H).ceil() as usize + 1);
        let d = (0..n[0] * n[1] * n[2])
            .into_par_iter()
            .map(|i| {
                let at = [i % n[0], i / n[0] % n[1], i / n[0] / n[1]];
                field.eval_rock_sdf(at.map(|k| k as f32 * Self::H))
            })
            .collect();
        Self { n, d }
    }

    fn at(&self, p: [f32; 3]) -> f32 {
        let mut base = [0usize; 3];
        let mut part = [0.0f32; 3];
        let mut out = 0.0;
        for a in 0..3 {
            let most = (self.n[a] - 1) as f32;
            let f = p[a] / Self::H;
            let inside = f.clamp(0.0, most);
            out += ((f - inside) * Self::H).powi(2);
            base[a] = (inside as usize).min(self.n[a] - 2);
            part[a] = inside - base[a] as f32;
        }
        let row = |j: usize, k: usize| {
            let i = ((base[2] + k) * self.n[1] + base[1] + j) * self.n[0] + base[0];
            self.d[i] + part[0] * (self.d[i + 1] - self.d[i])
        };
        let low = row(0, 0) + part[1] * (row(1, 0) - row(0, 0));
        let high = row(0, 1) + part[1] * (row(1, 1) - row(0, 1));
        low + part[2] * (high - low) + out.sqrt()
    }
}

/// Which rock rests on the sand bed. Connectivity runs through the rock's core (points at
/// least half of [`RockAttachment::neck_cutoff_mm`] inside it, above the sand) on a 6-connected grid, so a lobe that hangs off the
/// rest by a neck thinner than about that cutoff, merely grazes other rock, or stands on a thin
/// stalk in the sand counts as detached: it would read as a rock floating in the water.
#[derive(Clone, Debug)]
struct SupportGrid {
    origin: [f32; 3],
    h: f32,
    n: [usize; 3],
    /// `support` labels: not rock, supported core, detached core, skin.
    label: Vec<u8>,
    /// Rock nodes that are removed: those nearer (through the rock) to detached core than to
    /// supported core.
    remove: Vec<bool>,
}

impl SupportGrid {
    /// Node spacing of the connectivity check (m).
    const H: f32 = 0.002;
    /// Nodes along the sides of the blocks for which the rocks close by are looked up together.
    const BLOCK: usize = 8;
    /// Rocks further than this from a block make no difference to where rock is in it (m): several times the
    /// distance over which rocks melt into each other, and more than any relief is high.
    const CLEAR_M: f32 = 0.06;

    #[inline]
    fn idx(&self, i: usize, j: usize, k: usize) -> usize {
        support::node_index(self.n, i, j, k)
    }

    fn build(field: &AquascapeField) -> Option<Self> {
        use rayon::prelude::*;
        if field.pieces.is_empty() {
            return None;
        }
        let h = Self::H;
        // Depth inside the rock that counts as core (m). At least half the node spacing, so
        // core balls of neighbouring nodes touch. The default is well above that: a 1-3 cm lobe
        // on a 6 mm stalk still reads as floating.
        let core = field.attachment.neck_cutoff_mm * 0.5e-3;
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for bb in &field.piece_aabbs {
            for a in 0..3 {
                lo[a] = lo[a].min(bb[a]);
                hi[a] = hi[a].max(bb[a + 3]);
            }
        }
        let tank_hi = [
            field.tank.length_x,
            field.tank.water_surface_y,
            field.tank.depth_z,
        ];
        for a in 0..3 {
            lo[a] = lo[a].max(0.0) - h;
            hi[a] = hi[a].min(tank_hi[a]) + h;
        }
        let n = [
            ((hi[0] - lo[0]) / h).ceil() as usize + 1,
            ((hi[1] - lo[1]) / h).ceil() as usize + 1,
            ((hi[2] - lo[2]) / h).ceil() as usize + 1,
        ];
        // The rocks close to each block
        let blocks = n.map(|n| n.div_ceil(Self::BLOCK));
        let block_at = |i: usize, j: usize, k: usize| (k * blocks[1] + j) * blocks[0] + i;
        let half = 0.5 * (Self::BLOCK - 1) as f32 * h;
        let close: Vec<Vec<usize>> = (0..blocks[0] * blocks[1] * blocks[2])
            .into_par_iter()
            .map(|b| {
                let at = [
                    b % blocks[0],
                    b / blocks[0] % blocks[1],
                    b / blocks[0] / blocks[1],
                ];
                let middle =
                    std::array::from_fn(|a| lo[a] + (at[a] * Self::BLOCK) as f32 * h + half);
                let around = half * 3.0_f32.sqrt();
                let clear =
                    |piece| AquascapeField::is_clear_of(piece, middle, around, Self::CLEAR_M);
                (0..field.pieces.len())
                    .filter(|&i| !clear(&field.pieces[i]))
                    .collect()
            })
            .collect();
        // Core labels, one (x, z) column per task: 1 = core at or below the sand surface
        // (rests on the bed), 2 = other core.
        let columns: Vec<Vec<u8>> = (0..n[0] * n[2])
            .into_par_iter()
            .map(|c| {
                let (i, k) = (c % n[0], c / n[0]);
                let x = lo[0] + i as f32 * h;
                let z = lo[2] + k as f32 * h;
                let ys = field.sand_height(x, z);
                (0..n[1])
                    .map(|j| {
                        let y = lo[1] + j as f32 * h;
                        // Rock below the sand surface does not count: a lobe has to rest on
                        // the bed with a thick contact, not on a thin stalk buried in it.
                        let sand = ys - FOOT_M - y;
                        if sand > 0.0 {
                            return support::NOT_ROCK;
                        }
                        let block = [i, j, k].map(|c| c / Self::BLOCK);
                        let close = &close[block_at(block[0], block[1], block[2])];
                        if close.is_empty() {
                            return support::NOT_ROCK;
                        }
                        let d = field.eval_rock_sdf_of(close.iter().copied(), [x, y, z]);
                        let d = d.max(sand);
                        if d > 0.0 {
                            support::NOT_ROCK
                        } else if d > -core {
                            support::SKIN
                        } else if y <= ys + core + h {
                            support::SUPPORTED
                        } else {
                            support::DETACHED
                        }
                    })
                    .collect()
            })
            .collect();
        let mut label = vec![support::NOT_ROCK; n[0] * n[1] * n[2]];
        for (c, col) in columns.iter().enumerate() {
            let (i, k) = (c % n[0], c / n[0]);
            for (j, &l) in col.iter().enumerate() {
                label[support::node_index(n, i, j, k)] = l;
            }
        }
        let remove = support::detached_removal_mask(n, &mut label)?;
        Some(Self {
            origin: lo,
            h,
            n,
            label,
            remove,
        })
    }

    /// Trilinear weight (0..1) of removed rock around `p`.
    #[inline]
    fn removed_weight(&self, p: [f32; 3]) -> f32 {
        let mut b = [0usize; 3];
        let mut t = [0.0f32; 3];
        for a in 0..3 {
            let f = (p[a] - self.origin[a]) / self.h;
            if f < 0.0 || f >= (self.n[a] - 1) as f32 {
                return 0.0;
            }
            b[a] = f as usize;
            t[a] = f - b[a] as f32;
        }
        let mut w = 0.0;
        for c in 0..8 {
            let o = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
            if self.remove[self.idx(b[0] + o[0], b[1] + o[1], b[2] + o[2])] {
                let mut f = 1.0;
                for a in 0..3 {
                    f *= if o[a] == 1 { t[a] } else { 1.0 - t[a] };
                }
                w += f;
            }
        }
        w
    }

    /// Volume of removed rock nodes (m^3), for diagnostics and tests.
    fn detached_volume(&self) -> f32 {
        self.label
            .iter()
            .zip(&self.remove)
            .filter(|(&l, &r)| l != support::NOT_ROCK && r)
            .count() as f32
            * self.h.powi(3)
    }
}

impl AquascapeField {
    pub fn from_config(tank: TankDimensions, bed: JaubertBedConfig, cfg: &AquascapeConfig) -> Self {
        let mut pieces = if cfg.pieces.is_empty() {
            generate_preset_pieces(tank, &bed, cfg.seed, cfg.preset)
        } else {
            cfg.pieces.clone()
        };

        let mut field = Self::build(tank, bed.clone(), cfg.seed, pieces.clone(), cfg.attachment);

        // Enforce Jaubert open-sand rule: trim peripheral/rubble pieces if coverage exceeds budget.
        let mut guard = 0;
        while field.estimate_sand_coverage() > cfg.max_sand_coverage
            && pieces.len() > 2
            && guard < TRIMS
        {
            // Prefer dropping rubble or shrinking base pieces gently
            if let Some(idx) = pieces
                .iter()
                .rposition(|p| p.archetype == RockArchetype::Rubble)
            {
                pieces.remove(idx);
            } else {
                for p in &mut pieces {
                    p.scale[0] *= TRIMMED;
                    p.scale[2] *= TRIMMED;
                }
            }
            field = Self::build(tank, bed.clone(), cfg.seed, pieces.clone(), cfg.attachment);
            guard += 1;
        }
        field
    }

    fn build(
        tank: TankDimensions,
        bed: JaubertBedConfig,
        seed: u64,
        pieces: Vec<RockPiece>,
        attachment: RockAttachment,
    ) -> Self {
        let piece_aabbs = pieces
            .iter()
            .map(|p| {
                let r_max =
                    (p.scale[0] * p.scale[0] + p.scale[1] * p.scale[1] + p.scale[2] * p.scale[2])
                        .sqrt()
                        + BUMPS_M;
                [
                    p.position[0] - r_max,
                    p.position[1] - r_max,
                    p.position[2] - r_max,
                    p.position[0] + r_max,
                    p.position[1] + r_max,
                    p.position[2] + r_max,
                ]
            })
            .collect();
        let mut field = Self {
            tank,
            bed,
            seed,
            pieces,
            attachment: attachment.clamped(),
            piece_aabbs,
            support: None,
            grid: None,
        };
        field.support = SupportGrid::build(&field).map(Arc::new);
        if field.pieces.len() > MANY_PIECES {
            field.grid = Some(Arc::new(RockGrid::build(&field)));
        }
        field
    }

    /// Volume of rock (m^3) that the SDF composition left unconnected to the sand bed and that
    /// is therefore removed. Zero when every fragment rests on the bed.
    pub fn detached_rock_volume(&self) -> f32 {
        self.support.as_ref().map_or(0.0, |s| s.detached_volume())
    }

    /// Mean sand surface height `y_sand(x, z)` in meters.
    #[inline]
    pub fn sand_height(&self, x: f32, z: f32) -> f32 {
        let mean_y = self.bed.plenum_height_m + self.bed.sand_mean_depth_m;
        let undul = self.bed.sand_undulation_m;
        let n = fbm_2d(
            x * sand::WAVES_PER_M,
            z * sand::WAVES_PER_M,
            sand::OCTAVES,
            (self.seed as u32).wrapping_add(sand::SEED),
        );
        let back_slope = (0.5 - (z / self.tank.depth_z).clamp(0.0, 1.0)) * undul * sand::SLOPE;
        let y = mean_y + n * undul + back_slope;
        let min_y = self.bed.plenum_height_m
            + sand::LEAST_M.min(sand::LEAST_SHARE * self.bed.sand_mean_depth_m);
        let max_y = self.bed.plenum_height_m + self.bed.sand_mean_depth_m + sand::HIGHEST_M;
        y.clamp(min_y, max_y)
    }

    /// `p` along the axes of a piece from its middle, and the distance to its base shape, without relief.
    #[inline]
    fn eval_base_sdf(piece: &RockPiece, p: [f32; 3]) -> ([f32; 3], f32) {
        let rel = [
            p[0] - piece.position[0],
            p[1] - piece.position[1],
            p[2] - piece.position[2],
        ];
        let lp = quat_inv_rotate(piece.rotation, rel);
        let s = piece.scale;

        let base = match piece.archetype {
            RockArchetype::Boulder | RockArchetype::Rubble => sd_ellipsoid(lp, s),
            RockArchetype::Shelf => {
                let r = s[1]
                    .min(s[0] * shape::SHELF_ROUND)
                    .min(s[2] * shape::SHELF_ROUND);
                let flat = std::array::from_fn(|a| (s[a] - r).max(shape::SHELF_LEAST_M[a]));
                sd_round_box(lp, flat, r)
            }
            RockArchetype::Arch => {
                let major = s[0] * shape::ARCH_BOW;
                let minor = s[1].min(s[2]) * shape::ARCH_THICK;
                sd_arch(
                    [lp[0], lp[1] + major * shape::ARCH_LOW, lp[2]],
                    major,
                    minor.max(shape::ARCH_THICK_M),
                )
            }
            RockArchetype::Branch => {
                let branch = |[from, to]: [[f32; 3]; 2], thick: f32, least_m: f32| {
                    let at = |end: [f32; 3]| std::array::from_fn(|a| s[a] * end[a]);
                    sd_capsule(lp, at(from), at(to), (s[2] * thick).max(least_m))
                };
                let stem = branch(shape::STEM, shape::STEM_THICK, shape::STEM_THICK_M);
                let side = branch(shape::SIDE, shape::SIDE_THICK, shape::SIDE_THICK_M);
                smin(stem, side, shape::MELT_M)
            }
        };
        (lp, base)
    }

    /// Whether the base shape of a piece is further than `clear` from all points within `around` of `p`. It may
    /// say no although it is, but never the other way round.
    fn is_clear_of(piece: &RockPiece, p: [f32; 3], around: f32, clear: f32) -> bool {
        let s = piece.scale;
        let least = match piece.archetype {
            // Its distance is an estimate, at least this much outside the ball that holds the shape
            RockArchetype::Boulder | RockArchetype::Rubble => {
                let d: [f32; 3] = std::array::from_fn(|a| p[a] - piece.position[a]);
                let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - around;
                let [thin, wide] = [s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2])];
                thin * (far / wide - 1.0)
            }
            // Its feet are thicker than its bow
            RockArchetype::Arch => {
                Self::eval_base_sdf(piece, p).1 - around - shape::ARCH_THICK * s[1].min(s[2])
            }
            _ => Self::eval_base_sdf(piece, p).1 - around,
        };
        least > clear
    }

    /// Evaluate the signed distance to a single `RockPiece` (negative inside solid rock).
    #[inline]
    pub fn eval_piece_sdf(piece: &RockPiece, p: [f32; 3]) -> f32 {
        let (lp, base) = Self::eval_base_sdf(piece, p);
        // Skip expensive 3D noise far outside the piece
        if base > relief::REACH_M {
            return base;
        }

        let seed32 = (piece.seed as u32) ^ (piece.id.wrapping_mul(relief::ID_MIX));
        let bend = |([x, y, z], seed): ([f32; 3], u32)| {
            fbm_3d(
                lp[0] * relief::BEND_PER_M + x,
                lp[1] * relief::BEND_PER_M + y,
                lp[2] * relief::BEND_PER_M + z,
                relief::BEND_OCTAVES,
                seed32.wrapping_add(seed),
            ) * relief::BEND_M
        };
        let warp_x = bend(([0.0; 3], 0));
        let warp_y = bend(relief::BEND_Y);
        let warp_z = bend(relief::BEND_Z);
        let wp = [lp[0] + warp_x, lp[1] + warp_y, lp[2] + warp_z];
        // Distance to the nearest of points strewn about, in cells
        let cells = |[x, y, z]: [f32; 3], seed: u32| {
            worley_3d(wp[0] * x, wp[1] * y, wp[2] * z, seed32.wrapping_add(seed))
        };

        let heads = cells([relief::HEADS_PER_M; 3], relief::HEADS_SEED);
        let heads = -dome(heads, relief::HEADS_WIDE) * relief::HEADS_M;
        let buds = cells([relief::BUDS_PER_M; 3], relief::BUDS_SEED);
        let buds = -dome(buds, relief::BUDS_WIDE) * relief::BUDS_M;
        let ledges = ((wp[1] * relief::LEDGES + warp_x * relief::LEDGES_BENT).sin())
            * relief::LEDGES_M
            * piece.strata_bias;
        let caves = cells(relief::CAVES_PER_M, relief::CAVES_SEED);
        let caves = (relief::CAVES_WIDE - caves).max(0.0) * relief::CAVES_M * piece.cavity_strength;

        base + warp_x * relief::BEND_OUT + heads + buds + ledges + caves
    }

    /// How far a fully removed node pushes the rock SDF out (m): more than any lobe is thick.
    const CUT_PUSH_M: f32 = 0.05;

    /// Evaluate combined signed distance to all live-rock pieces (negative = inside solid rock).
    /// Rock that does not rest on the sand bed, directly or through other rock, is left out.
    pub fn eval_rock_sdf(&self, p: [f32; 3]) -> f32 {
        if let Some(grid) = &self.grid {
            return grid.at(p);
        }
        let d = self.eval_rock_sdf_raw(p);
        match &self.support {
            // Push removed rock out smoothly (a cut face along the weight's level set rather
            // than node-sized steps)
            Some(g) if d < g.h => d + g.removed_weight(p) * Self::CUT_PUSH_M,
            _ => d,
        }
    }

    /// Signed distance of the composed pieces before floating fragments are removed.
    fn eval_rock_sdf_raw(&self, p: [f32; 3]) -> f32 {
        self.eval_rock_sdf_of(0..self.pieces.len(), p)
    }

    /// The same for some of the pieces, given by their numbers in order.
    fn eval_rock_sdf_of(&self, pieces: impl Iterator<Item = usize>, p: [f32; 3]) -> f32 {
        let mut best_global = FAR_M;
        // Group smooth-min by cluster_id (small count: typically 1..4 clusters)
        let mut cluster_d = [FAR_M; CLUSTERS];
        let mut cluster_used = [false; CLUSTERS];

        for i in pieces {
            let (piece, bb) = (&self.pieces[i], self.piece_aabbs[i]);
            // Fast AABB lower bound
            let dx = (bb[0] - p[0]).max(0.0).max(p[0] - bb[3]);
            let dy = (bb[1] - p[1]).max(0.0).max(p[1] - bb[4]);
            let dz = (bb[2] - p[2]).max(0.0).max(p[2] - bb[5]);
            let bb_dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if bb_dist > best_global + SKIP_M {
                continue;
            }

            let d = Self::eval_piece_sdf(piece, p);
            let cid = (piece.cluster_id as usize).min(CLUSTERS - 1);
            if !cluster_used[cid] {
                cluster_d[cid] = d;
                cluster_used[cid] = true;
            } else {
                cluster_d[cid] = smin(cluster_d[cid], d, MELT_M);
            }
            if cluster_d[cid] < best_global {
                best_global = cluster_d[cid];
            }
        }

        for cid in 0..CLUSTERS {
            if cluster_used[cid] && cluster_d[cid] < best_global {
                best_global = cluster_d[cid];
            }
        }
        best_global
    }

    /// Outward unit surface normal of the rock SDF at `p`.
    pub fn eval_rock_normal(&self, p: [f32; 3]) -> [f32; 3] {
        let eps = SLOPE_M;
        let gx = self.eval_rock_sdf([p[0] + eps, p[1], p[2]])
            - self.eval_rock_sdf([p[0] - eps, p[1], p[2]]);
        let gy = self.eval_rock_sdf([p[0], p[1] + eps, p[2]])
            - self.eval_rock_sdf([p[0], p[1] - eps, p[2]]);
        let gz = self.eval_rock_sdf([p[0], p[1], p[2] + eps])
            - self.eval_rock_sdf([p[0], p[1], p[2] - eps]);
        let len = (gx * gx + gy * gy + gz * gz).sqrt();
        if len > 1e-8 {
            [gx / len, gy / len, gz / len]
        } else {
            [0.0, 1.0, 0.0]
        }
    }

    /// Estimate fraction of sand surface covered by rockwork (used to enforce Jaubert open-sand rule).
    pub fn estimate_sand_coverage(&self) -> f32 {
        /// Points looked at along the tank and across.
        const POINTS: [usize; 2] = [30, 20];
        let [nx, nz] = POINTS;
        let mut covered = 0usize;
        for iz in 0..nz {
            let z = (iz as f32 + 0.5) / nz as f32 * self.tank.depth_z;
            for ix in 0..nx {
                let x = (ix as f32 + 0.5) / nx as f32 * self.tank.length_x;
                let ys = self.sand_height(x, z);
                if self.eval_rock_sdf([x, ys + OVER_SAND_M, z]) <= 0.0 {
                    covered += 1;
                }
            }
        }
        covered as f32 / (nx * nz) as f32
    }
}

/// Seeds of 63 bits can be written as TOML, which knows signed numbers only.
pub(crate) const SEED_BITS: u64 = 0x7fff_ffff_ffff_ffff;

/// What rocks of a preset keep free (m): below the surface, and to the panes. Large ones in a small tank go no
/// further in than `MOST_ROOM` of its size, and a rock counts as reaching `RISES` of its height over its middle.
const TOP_CLEAR_M: f32 = 0.045;
const SIDE_CLEAR_M: f32 = 0.045;
const FRONT_CLEAR_M: f32 = 0.055;
const BACK_CLEAR_M: f32 = 0.040;
const MOST_ROOM: f32 = 0.45;
const RISES: f32 = 0.6;

/// A rock of a preset. The layouts below were laid out by eye; sizes and angles vary with the seed.
struct Stone {
    archetype: RockArchetype,
    /// Its middle (m), and half its size along its own axes (m).
    at: [f32; 3],
    size: [f32; 3],
    /// How it is turned (rad).
    yaw: f32,
    pitch: f32,
    roll: f32,
    /// See [`RockPiece`].
    cluster_id: u16,
    cavity: f32,
    strata: f32,
}

/// Generate a deterministic, physically grounded Indo-Pacific live-rock layout for a preset.
pub fn generate_preset_pieces(
    tank: TankDimensions,
    bed: &JaubertBedConfig,
    seed: u64,
    preset: AquascapePreset,
) -> Vec<RockPiece> {
    let mut rng = SplitMix64::new(seed);
    let mut pieces = Vec::new();
    let sand_y = bed.plenum_height_m + bed.sand_mean_depth_m;
    let max_top = tank.water_surface_y - TOP_CLEAR_M;
    let mut next_id = 1u32;

    let mut push_piece = |stone: Stone, rng: &mut SplitMix64| {
        let Stone { at, size, .. } = stone;
        let room = |half: f32, clear: f32, tank: f32| (half + clear).min(tank * MOST_ROOM);
        let margin_x = room(size[0], SIDE_CLEAR_M, tank.length_x);
        let margin_z_front = room(size[2], FRONT_CLEAR_M, tank.depth_z);
        let margin_z_back = room(size[2], BACK_CLEAR_M, tank.depth_z);
        let x = at[0].clamp(margin_x, tank.length_x - margin_x);
        let z = at[2].clamp(margin_z_back, tank.depth_z - margin_z_front);
        let y = at[1].min(max_top - size[1] * RISES);
        pieces.push(RockPiece {
            id: next_id,
            seed: rng.next_u64() & SEED_BITS,
            archetype: stone.archetype,
            position: [x, y, z],
            rotation: quat_from_yaw_pitch_roll(stone.yaw, stone.pitch, stone.roll),
            scale: size,
            cavity_strength: stone.cavity,
            strata_bias: stone.strata,
            cluster_id: stone.cluster_id,
        });
        next_id += 1;
    };

    match preset {
        AquascapePreset::CentralBommie => {
            // Natural stacked Indo-Pacific fossil-coral bommie inspired by real nano-Jaubert reefs:
            // distinct interlocking coral-fossil boulders stacked with crisp shadowed caves & overhangs
            // (different cluster_ids create real crisp rock-on-rock crevices instead of one melted blob!)
            let cx = tank.length_x * rng.range(0.47, 0.53);
            let cz = tank.depth_z * rng.range(0.44, 0.51);

            // 1. Lower-left base fossil coral head (embedded ~1 cm in coarse sand)
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [cx - 0.072, sand_y + 0.030, cz + 0.025],
                    size: [
                        rng.range(0.056, 0.068),
                        rng.range(0.036, 0.044),
                        rng.range(0.050, 0.060),
                    ],
                    yaw: rng.range(-0.5, 0.5),
                    pitch: rng.range(-0.15, 0.15),
                    roll: rng.range(-0.15, 0.15),
                    cluster_id: 0,
                    cavity: 0.90,
                    strata: 0.45,
                },
                &mut rng,
            );

            // 2. Lower-right core fossil base supporting the right peak
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [cx + 0.055, sand_y + 0.034, cz - 0.015],
                    size: [
                        rng.range(0.068, 0.082),
                        rng.range(0.042, 0.052),
                        rng.range(0.056, 0.068),
                    ],
                    yaw: rng.range(-0.5, 0.5),
                    pitch: rng.range(-0.12, 0.12),
                    roll: rng.range(-0.12, 0.12),
                    cluster_id: 1,
                    cavity: 0.85,
                    strata: 0.55,
                },
                &mut rng,
            );

            // 3. Large overhanging upper-left bulbous fossil coral head (creates dark cave beneath!)
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [cx - 0.042, sand_y + 0.086, cz + 0.005],
                    size: [
                        rng.range(0.074, 0.088),
                        rng.range(0.044, 0.054),
                        rng.range(0.056, 0.068),
                    ],
                    yaw: rng.range(-0.4, 0.4),
                    pitch: rng.range(-0.14, 0.10),
                    roll: rng.range(-0.18, 0.12),
                    cluster_id: 2,
                    cavity: 0.95,
                    strata: 0.60,
                },
                &mut rng,
            );

            // 4. Tall stacked right-side fossil coral crag / dome rising higher than the left shoulder
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [cx + 0.052, sand_y + 0.098, cz - 0.022],
                    size: [
                        rng.range(0.056, 0.068),
                        rng.range(0.062, 0.074),
                        rng.range(0.048, 0.058),
                    ],
                    yaw: rng.range(-0.6, 0.6),
                    pitch: rng.range(-0.18, 0.18),
                    roll: rng.range(-0.16, 0.16),
                    cluster_id: 1,
                    cavity: 0.85,
                    strata: 0.50,
                },
                &mut rng,
            );

            // 5. Secondary bulbous Porites-like lobe fused on upper-left crown
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [cx - 0.078, sand_y + 0.098, cz + 0.022],
                    size: [
                        rng.range(0.036, 0.046),
                        rng.range(0.030, 0.038),
                        rng.range(0.034, 0.044),
                    ],
                    yaw: rng.range(0.0, ROTATION_RANGE_RAD),
                    pitch: rng.range(-0.2, 0.2),
                    roll: rng.range(-0.2, 0.2),
                    cluster_id: 2,
                    cavity: 0.70,
                    strata: 0.35,
                },
                &mut rng,
            );

            // 6. Protruding mid-right fossil coral shelf/knuckle jutting toward foreground
            push_piece(
                Stone {
                    archetype: RockArchetype::Shelf,
                    at: [cx + 0.068, sand_y + 0.062, cz + 0.036],
                    size: [
                        rng.range(0.050, 0.062),
                        rng.range(0.022, 0.028),
                        rng.range(0.040, 0.050),
                    ],
                    yaw: rng.range(-0.45, 0.45),
                    pitch: rng.range(-0.12, 0.16),
                    roll: rng.range(-0.14, 0.14),
                    cluster_id: 3,
                    cavity: 0.80,
                    strata: 0.75,
                },
                &mut rng,
            );

            // 7. Clustered base coral-rubble nuggets nestled right against the front-center & right foot
            push_piece(
                Stone {
                    archetype: RockArchetype::Rubble,
                    at: [cx + 0.008, sand_y + 0.018, cz + 0.068],
                    size: [0.034, 0.024, 0.028],
                    yaw: rng.range(0.0, ROTATION_RANGE_RAD),
                    pitch: 0.1,
                    roll: -0.1,
                    cluster_id: 4,
                    cavity: 0.75,
                    strata: 0.30,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Rubble,
                    at: [cx + 0.118, sand_y + 0.018, cz + 0.026],
                    size: [0.032, 0.022, 0.028],
                    yaw: rng.range(0.0, ROTATION_RANGE_RAD),
                    pitch: -0.1,
                    roll: 0.15,
                    cluster_id: 5,
                    cavity: 0.70,
                    strata: 0.30,
                },
                &mut rng,
            );
        }

        AquascapePreset::TwinIslandCanyon => {
            // Left taller island (Golden ratio ~1/3 X)
            let lx = tank.length_x * 0.29;
            let lz = tank.depth_z * 0.46;
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [lx, sand_y + 0.048, lz],
                    size: [0.075, 0.058, 0.062],
                    yaw: rng.range(-0.4, 0.4),
                    pitch: 0.08,
                    roll: -0.08,
                    cluster_id: 0,
                    cavity: 0.80,
                    strata: 0.65,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Shelf,
                    at: [lx + 0.035, sand_y + 0.098, lz + 0.015],
                    size: [0.072, 0.020, 0.052],
                    yaw: rng.range(-0.3, 0.3),
                    pitch: 0.10,
                    roll: -0.12,
                    cluster_id: 0,
                    cavity: 0.65,
                    strata: 0.90,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Branch,
                    at: [lx - 0.015, sand_y + 0.125, lz - 0.010],
                    size: [0.048, 0.052, 0.038],
                    yaw: rng.range(0.0, ROTATION_RANGE_RAD),
                    pitch: 0.0,
                    roll: 0.1,
                    cluster_id: 0,
                    cavity: 0.70,
                    strata: 0.40,
                },
                &mut rng,
            );

            // Right lower island with arch spanning toward center canyon
            let rx = tank.length_x * 0.72;
            let rz = tank.depth_z * 0.50;
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [rx, sand_y + 0.040, rz],
                    size: [0.068, 0.048, 0.058],
                    yaw: rng.range(-0.4, 0.4),
                    pitch: -0.06,
                    roll: 0.08,
                    cluster_id: 1,
                    cavity: 0.80,
                    strata: 0.60,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Arch,
                    at: [rx - 0.065, sand_y + 0.042, rz - 0.015],
                    size: [0.066, 0.048, 0.038],
                    yaw: rng.range(-0.3, 0.3),
                    pitch: 0.0,
                    roll: 0.06,
                    cluster_id: 1,
                    cavity: 0.75,
                    strata: 0.55,
                },
                &mut rng,
            );
        }

        AquascapePreset::ReefSlopeLedge => {
            // Sloping wall-to-sand reef terrace biased toward back-left with deep overhang
            let bx = tank.length_x * 0.35;
            let bz = tank.depth_z * 0.36;
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [bx, sand_y + 0.055, bz],
                    size: [0.095, 0.068, 0.065],
                    yaw: rng.range(-0.25, 0.25),
                    pitch: 0.10,
                    roll: 0.0,
                    cluster_id: 0,
                    cavity: 0.80,
                    strata: 0.75,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Boulder,
                    at: [bx + 0.135, sand_y + 0.042, bz + 0.015],
                    size: [0.072, 0.050, 0.054],
                    yaw: rng.range(-0.3, 0.3),
                    pitch: 0.05,
                    roll: -0.08,
                    cluster_id: 0,
                    cavity: 0.75,
                    strata: 0.70,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Shelf,
                    at: [bx + 0.065, sand_y + 0.115, bz + 0.048],
                    size: [0.105, 0.020, 0.062],
                    yaw: rng.range(-0.2, 0.2),
                    pitch: 0.14,
                    roll: 0.0,
                    cluster_id: 0,
                    cavity: 0.60,
                    strata: 0.95,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Shelf,
                    at: [bx - 0.035, sand_y + 0.148, bz + 0.015],
                    size: [0.075, 0.019, 0.050],
                    yaw: rng.range(-0.25, 0.25),
                    pitch: 0.08,
                    roll: -0.1,
                    cluster_id: 0,
                    cavity: 0.65,
                    strata: 0.90,
                },
                &mut rng,
            );
            push_piece(
                Stone {
                    archetype: RockArchetype::Rubble,
                    at: [bx + 0.195, sand_y + 0.018, bz + 0.095],
                    size: [0.036, 0.022, 0.028],
                    yaw: rng.range(0.0, ROTATION_RANGE_RAD),
                    pitch: 0.0,
                    roll: 0.0,
                    cluster_id: 1,
                    cavity: 0.70,
                    strata: 0.50,
                },
                &mut rng,
            );
        }
    }

    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_rock_is_removed_from_the_field() {
        let presets = [
            AquascapePreset::CentralBommie,
            AquascapePreset::TwinIslandCanyon,
            AquascapePreset::ReefSlopeLedge,
        ];
        for preset in presets {
            for seed in [1u64, 7, 42] {
                let cfg = AquascapeConfig {
                    preset,
                    seed,
                    ..Default::default()
                };
                let field = AquascapeField::from_config(
                    TankDimensions::default(),
                    JaubertBedConfig::default(),
                    &cfg,
                );
                let Some(g) = &field.support else { continue };
                let mut checked = 0;
                for k in 0..g.n[2] {
                    for j in 0..g.n[1] {
                        for i in 0..g.n[0] {
                            let id = g.idx(i, j, k);
                            if g.label[id] != 2 || !g.remove[id] {
                                continue;
                            }
                            let p = [
                                g.origin[0] + i as f32 * g.h,
                                g.origin[1] + j as f32 * g.h,
                                g.origin[2] + k as f32 * g.h,
                            ];
                            assert!(field.eval_rock_sdf(p) > 0.0, "detached rock kept at {p:?}");
                            checked += 1;
                        }
                    }
                }
                println!(
                    "{preset:?} seed {seed}: removed {:.1} cm^3 of floating rock ({checked} voxels)",
                    field.detached_rock_volume() * 1e6
                );
            }
        }
    }

    /// Only looking at the rocks close by changes nothing.
    #[test]
    fn support_is_the_same_as_with_all_rocks() {
        for preset in [
            AquascapePreset::CentralBommie,
            AquascapePreset::TwinIslandCanyon,
            AquascapePreset::ReefSlopeLedge,
        ] {
            let field = AquascapeField::from_config(
                TankDimensions::default(),
                JaubertBedConfig::default(),
                &AquascapeConfig {
                    preset,
                    ..Default::default()
                },
            );
            let g = SupportGrid::build(&field);
            assert_eq!(g.is_some(), field.support.is_some());
            let Some(g) = g else { continue };
            let core = field.attachment.neck_cutoff_mm * 0.5e-3;
            for id in 0..g.label.len() {
                let at = [id % g.n[0], id / g.n[0] % g.n[1], id / g.n[0] / g.n[1]];
                assert_eq!(id, g.idx(at[0], at[1], at[2]));
                let p: [f32; 3] = std::array::from_fn(|a| g.origin[a] + at[a] as f32 * g.h);
                let sand = field.sand_height(p[0], p[2]) - FOOT_M - p[1];
                let d = field.eval_rock_sdf_raw(p).max(sand);
                let label = match g.label[id] {
                    support::NOT_ROCK => 0,
                    support::SKIN => 1,
                    _ => 2,
                };
                let is = if sand > 0.0 || d > 0.0 {
                    0
                } else if d > -core {
                    1
                } else {
                    2
                };
                assert_eq!(label, is, "{preset:?} at {p:?}: {d}");
            }
        }
    }

    #[test]
    fn neck_cutoff_controls_how_much_rock_is_cut() {
        let removed = |neck_cutoff_mm: f32| {
            let cfg = AquascapeConfig {
                attachment: RockAttachment {
                    neck_cutoff_mm,
                    ..Default::default()
                },
                ..Default::default()
            };
            AquascapeField::from_config(
                TankDimensions::default(),
                JaubertBedConfig::default(),
                &cfg,
            )
            .detached_rock_volume()
        };
        let (thin, default, thick) = (removed(2.0), removed(8.0), removed(14.0));
        println!("cut at 2/8/14 mm: {thin:e} {default:e} {thick:e} m^3");
        assert!(thin < default && default < thick);
        // Out-of-range values use the nearest supported one
        assert_eq!(removed(0.0), thin);
    }
}
