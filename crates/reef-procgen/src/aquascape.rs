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
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9e37_79b9_7f4a_7c15),
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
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
                        let d = field.eval_rock_sdf_raw([x, y, z]).max(ys - 0.002 - y);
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
            && guard < 12
        {
            // Prefer dropping rubble or shrinking base pieces gently
            if let Some(idx) = pieces
                .iter()
                .rposition(|p| p.archetype == RockArchetype::Rubble)
            {
                pieces.remove(idx);
            } else {
                for p in &mut pieces {
                    p.scale[0] *= 0.92;
                    p.scale[2] *= 0.92;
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
                        + 0.03;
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
        let n = fbm_2d(x * 3.5, z * 3.5, 3, (self.seed as u32).wrapping_add(777));
        // Gentle slope slightly higher toward back wall (Z=0) for natural reef perspective
        let back_slope = (0.5 - (z / self.tank.depth_z).clamp(0.0, 1.0)) * undul * 0.6;
        let y = mean_y + n * undul + back_slope;
        let min_y = self.bed.plenum_height_m + 0.075_f32.min(0.9 * self.bed.sand_mean_depth_m);
        let max_y = self.bed.plenum_height_m + self.bed.sand_mean_depth_m + 0.02;
        y.clamp(min_y, max_y)
    }

    /// Evaluate the signed distance to a single `RockPiece` (negative inside solid rock).
    #[inline]
    pub fn eval_piece_sdf(piece: &RockPiece, p: [f32; 3]) -> f32 {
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
                let r = s[1].min(s[0] * 0.35).min(s[2] * 0.35);
                sd_round_box(
                    lp,
                    [
                        (s[0] - r).max(0.005),
                        (s[1] - r).max(0.003),
                        (s[2] - r).max(0.005),
                    ],
                    r,
                )
            }
            RockArchetype::Arch => {
                let major = s[0] * 0.72;
                let minor = s[1].min(s[2]) * 0.45;
                sd_arch(
                    [lp[0], lp[1] + major * 0.25, lp[2]],
                    major,
                    minor.max(0.014),
                )
            }
            RockArchetype::Branch => {
                let d1 = sd_capsule(
                    lp,
                    [-s[0] * 0.6, -s[1] * 0.6, 0.0],
                    [s[0] * 0.55, s[1] * 0.75, s[2] * 0.2],
                    (s[2] * 0.32).max(0.012),
                );
                let d2 = sd_capsule(
                    lp,
                    [0.0, -s[1] * 0.1, 0.0],
                    [-s[0] * 0.45, s[1] * 0.65, -s[2] * 0.3],
                    (s[2] * 0.26).max(0.010),
                );
                smin(d1, d2, 0.012)
            }
        };

        // Skip expensive 3D noise far outside the piece
        if base > 0.035 {
            return base;
        }

        let seed32 = (piece.seed as u32) ^ (piece.id.wrapping_mul(2_654_435_761));

        // Domain-warp slightly so fossil coral colonies grow asymmetrically on top of each other
        let warp_x = fbm_3d(lp[0] * 13.0, lp[1] * 13.0, lp[2] * 13.0, 2, seed32) * 0.014;
        let warp_y = fbm_3d(
            lp[0] * 13.0 + 4.3,
            lp[1] * 13.0 - 2.1,
            lp[2] * 13.0 + 7.7,
            2,
            seed32.wrapping_add(11),
        ) * 0.014;
        let warp_z = fbm_3d(
            lp[0] * 13.0 - 6.1,
            lp[1] * 13.0 + 5.9,
            lp[2] * 13.0 - 3.4,
            2,
            seed32.wrapping_add(23),
        ) * 0.014;
        let wp = [lp[0] + warp_x, lp[1] + warp_y, lp[2] + warp_z];

        // 1. Macro bulbous fossil coral heads growing OUTWARD as smooth rounded domes (1 - r^2)^2
        let w_macro = worley_3d(
            wp[0] * 21.0,
            wp[1] * 21.0,
            wp[2] * 21.0,
            seed32.wrapping_add(37),
        );
        let r_m = (w_macro / 0.85).min(1.0);
        let macro_bulbs = -((1.0 - r_m * r_m).powi(2)) * 0.022;

        // 2. Botryoidal cauliflower coral buds (~1.8-2.4 cm smooth rounded lobes, NO pointy cones!)
        let w_buds = worley_3d(
            wp[0] * 46.0,
            wp[1] * 46.0,
            wp[2] * 46.0,
            seed32.wrapping_add(73),
        );
        let r_b = (w_buds / 0.78).min(1.0);
        let coral_buds = -((1.0 - r_b * r_b).powi(2)) * 0.015;

        // 3. Subtle tiered plating coral ledges (fossil Montipora / Porites growth strata)
        let strata = ((wp[1] * 48.0 + warp_x * 95.0).sin()) * 0.0042 * piece.strata_bias;

        // 4. Deep cavernous eroded coral-skeleton holes & overhangs (carved INWARD)
        let w_cave = worley_3d(
            wp[0] * 16.5,
            wp[1] * 19.0,
            wp[2] * 16.5,
            seed32.wrapping_add(109),
        );
        let caves = (0.39 - w_cave).max(0.0) * 0.044 * piece.cavity_strength;

        base + warp_x * 0.55 + macro_bulbs + coral_buds + strata + caves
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
        let mut best_global = 1e6_f32;
        // Group smooth-min by cluster_id (small count: typically 1..4 clusters)
        let mut cluster_d = [1e6_f32; 8];
        let mut cluster_used = [false; 8];

        for (i, piece) in self.pieces.iter().enumerate() {
            let bb = self.piece_aabbs[i];
            // Fast AABB lower bound
            let dx = (bb[0] - p[0]).max(0.0).max(p[0] - bb[3]);
            let dy = (bb[1] - p[1]).max(0.0).max(p[1] - bb[4]);
            let dz = (bb[2] - p[2]).max(0.0).max(p[2] - bb[5]);
            let bb_dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if bb_dist > best_global + 0.02 {
                continue;
            }

            let d = Self::eval_piece_sdf(piece, p);
            let cid = (piece.cluster_id as usize).min(7);
            if !cluster_used[cid] {
                cluster_d[cid] = d;
                cluster_used[cid] = true;
            } else {
                cluster_d[cid] = smin(cluster_d[cid], d, 0.014);
            }
            if cluster_d[cid] < best_global {
                best_global = cluster_d[cid];
            }
        }

        for cid in 0..8 {
            if cluster_used[cid] && cluster_d[cid] < best_global {
                best_global = cluster_d[cid];
            }
        }
        best_global
    }

    /// Outward unit surface normal of the rock SDF at `p`.
    pub fn eval_rock_normal(&self, p: [f32; 3]) -> [f32; 3] {
        let eps = 0.002_f32;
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
        let nx = 30;
        let nz = 20;
        let mut covered = 0usize;
        for iz in 0..nz {
            let z = (iz as f32 + 0.5) / nz as f32 * self.tank.depth_z;
            for ix in 0..nx {
                let x = (ix as f32 + 0.5) / nx as f32 * self.tank.length_x;
                let ys = self.sand_height(x, z);
                if self.eval_rock_sdf([x, ys + 0.004, z]) <= 0.0 {
                    covered += 1;
                }
            }
        }
        covered as f32 / (nx * nz) as f32
    }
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
    let max_top = tank.water_surface_y - 0.045; // >= 4.5 cm clearance below water surface
    let mut next_id = 1u32;

    let mut push_piece = |archetype: RockArchetype,
                          pos: [f32; 3],
                          scale: [f32; 3],
                          yaw: f32,
                          pitch: f32,
                          roll: f32,
                          cluster_id: u16,
                          cavity: f32,
                          strata: f32,
                          rng: &mut SplitMix64| {
        // Clamp horizontally so >= 4.5 cm clearance from front/side glass
        let margin_x = (scale[0] + 0.045).min(tank.length_x * 0.45);
        let margin_z_front = (scale[2] + 0.055).min(tank.depth_z * 0.45);
        let margin_z_back = (scale[2] + 0.040).min(tank.depth_z * 0.45);
        let x = pos[0].clamp(margin_x, tank.length_x - margin_x);
        let z = pos[2].clamp(margin_z_back, tank.depth_z - margin_z_front);
        let y = pos[1].min(max_top - scale[1] * 0.6);
        pieces.push(RockPiece {
            id: next_id,
            // Mask to 63 bits so `RockPiece.seed` always round-trips cleanly in TOML (signed i64)
            seed: rng.next_u64() & 0x7fff_ffff_ffff_ffff,
            archetype,
            position: [x, y, z],
            rotation: quat_from_yaw_pitch_roll(yaw, pitch, roll),
            scale,
            cavity_strength: cavity,
            strata_bias: strata,
            cluster_id,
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
                RockArchetype::Boulder,
                [cx - 0.072, sand_y + 0.030, cz + 0.025],
                [
                    rng.range(0.056, 0.068),
                    rng.range(0.036, 0.044),
                    rng.range(0.050, 0.060),
                ],
                rng.range(-0.5, 0.5),
                rng.range(-0.15, 0.15),
                rng.range(-0.15, 0.15),
                0,
                0.90,
                0.45,
                &mut rng,
            );

            // 2. Lower-right core fossil base supporting the right peak
            push_piece(
                RockArchetype::Boulder,
                [cx + 0.055, sand_y + 0.034, cz - 0.015],
                [
                    rng.range(0.068, 0.082),
                    rng.range(0.042, 0.052),
                    rng.range(0.056, 0.068),
                ],
                rng.range(-0.5, 0.5),
                rng.range(-0.12, 0.12),
                rng.range(-0.12, 0.12),
                1,
                0.85,
                0.55,
                &mut rng,
            );

            // 3. Large overhanging upper-left bulbous fossil coral head (creates dark cave beneath!)
            push_piece(
                RockArchetype::Boulder,
                [cx - 0.042, sand_y + 0.086, cz + 0.005],
                [
                    rng.range(0.074, 0.088),
                    rng.range(0.044, 0.054),
                    rng.range(0.056, 0.068),
                ],
                rng.range(-0.4, 0.4),
                rng.range(-0.14, 0.10),
                rng.range(-0.18, 0.12),
                2,
                0.95,
                0.60,
                &mut rng,
            );

            // 4. Tall stacked right-side fossil coral crag / dome rising higher than the left shoulder
            push_piece(
                RockArchetype::Boulder,
                [cx + 0.052, sand_y + 0.098, cz - 0.022],
                [
                    rng.range(0.056, 0.068),
                    rng.range(0.062, 0.074),
                    rng.range(0.048, 0.058),
                ],
                rng.range(-0.6, 0.6),
                rng.range(-0.18, 0.18),
                rng.range(-0.16, 0.16),
                1,
                0.85,
                0.50,
                &mut rng,
            );

            // 5. Secondary bulbous Porites-like lobe fused on upper-left crown
            push_piece(
                RockArchetype::Boulder,
                [cx - 0.078, sand_y + 0.098, cz + 0.022],
                [
                    rng.range(0.036, 0.046),
                    rng.range(0.030, 0.038),
                    rng.range(0.034, 0.044),
                ],
                rng.range(0.0, ROTATION_RANGE_RAD),
                rng.range(-0.2, 0.2),
                rng.range(-0.2, 0.2),
                2,
                0.70,
                0.35,
                &mut rng,
            );

            // 6. Protruding mid-right fossil coral shelf/knuckle jutting toward foreground
            push_piece(
                RockArchetype::Shelf,
                [cx + 0.068, sand_y + 0.062, cz + 0.036],
                [
                    rng.range(0.050, 0.062),
                    rng.range(0.022, 0.028),
                    rng.range(0.040, 0.050),
                ],
                rng.range(-0.45, 0.45),
                rng.range(-0.12, 0.16),
                rng.range(-0.14, 0.14),
                3,
                0.80,
                0.75,
                &mut rng,
            );

            // 7. Clustered base coral-rubble nuggets nestled right against the front-center & right foot
            push_piece(
                RockArchetype::Rubble,
                [cx + 0.008, sand_y + 0.018, cz + 0.068],
                [0.034, 0.024, 0.028],
                rng.range(0.0, ROTATION_RANGE_RAD),
                0.1,
                -0.1,
                4,
                0.75,
                0.30,
                &mut rng,
            );
            push_piece(
                RockArchetype::Rubble,
                [cx + 0.118, sand_y + 0.018, cz + 0.026],
                [0.032, 0.022, 0.028],
                rng.range(0.0, ROTATION_RANGE_RAD),
                -0.1,
                0.15,
                5,
                0.70,
                0.30,
                &mut rng,
            );
        }

        AquascapePreset::TwinIslandCanyon => {
            // Left taller island (Golden ratio ~1/3 X)
            let lx = tank.length_x * 0.29;
            let lz = tank.depth_z * 0.46;
            push_piece(
                RockArchetype::Boulder,
                [lx, sand_y + 0.048, lz],
                [0.075, 0.058, 0.062],
                rng.range(-0.4, 0.4),
                0.08,
                -0.08,
                0,
                0.80,
                0.65,
                &mut rng,
            );
            push_piece(
                RockArchetype::Shelf,
                [lx + 0.035, sand_y + 0.098, lz + 0.015],
                [0.072, 0.020, 0.052],
                rng.range(-0.3, 0.3),
                0.10,
                -0.12,
                0,
                0.65,
                0.90,
                &mut rng,
            );
            push_piece(
                RockArchetype::Branch,
                [lx - 0.015, sand_y + 0.125, lz - 0.010],
                [0.048, 0.052, 0.038],
                rng.range(0.0, ROTATION_RANGE_RAD),
                0.0,
                0.1,
                0,
                0.70,
                0.40,
                &mut rng,
            );

            // Right lower island with arch spanning toward center canyon
            let rx = tank.length_x * 0.72;
            let rz = tank.depth_z * 0.50;
            push_piece(
                RockArchetype::Boulder,
                [rx, sand_y + 0.040, rz],
                [0.068, 0.048, 0.058],
                rng.range(-0.4, 0.4),
                -0.06,
                0.08,
                1,
                0.80,
                0.60,
                &mut rng,
            );
            push_piece(
                RockArchetype::Arch,
                [rx - 0.065, sand_y + 0.042, rz - 0.015],
                [0.066, 0.048, 0.038],
                rng.range(-0.3, 0.3),
                0.0,
                0.06,
                1,
                0.75,
                0.55,
                &mut rng,
            );
        }

        AquascapePreset::ReefSlopeLedge => {
            // Sloping wall-to-sand reef terrace biased toward back-left with deep overhang
            let bx = tank.length_x * 0.35;
            let bz = tank.depth_z * 0.36;
            push_piece(
                RockArchetype::Boulder,
                [bx, sand_y + 0.055, bz],
                [0.095, 0.068, 0.065],
                rng.range(-0.25, 0.25),
                0.10,
                0.0,
                0,
                0.80,
                0.75,
                &mut rng,
            );
            push_piece(
                RockArchetype::Boulder,
                [bx + 0.135, sand_y + 0.042, bz + 0.015],
                [0.072, 0.050, 0.054],
                rng.range(-0.3, 0.3),
                0.05,
                -0.08,
                0,
                0.75,
                0.70,
                &mut rng,
            );
            push_piece(
                RockArchetype::Shelf,
                [bx + 0.065, sand_y + 0.115, bz + 0.048],
                [0.105, 0.020, 0.062],
                rng.range(-0.2, 0.2),
                0.14,
                0.0,
                0,
                0.60,
                0.95,
                &mut rng,
            );
            push_piece(
                RockArchetype::Shelf,
                [bx - 0.035, sand_y + 0.148, bz + 0.015],
                [0.075, 0.019, 0.050],
                rng.range(-0.25, 0.25),
                0.08,
                -0.1,
                0,
                0.65,
                0.90,
                &mut rng,
            );
            push_piece(
                RockArchetype::Rubble,
                [bx + 0.195, sand_y + 0.018, bz + 0.095],
                [0.036, 0.022, 0.028],
                rng.range(0.0, ROTATION_RANGE_RAD),
                0.0,
                0.0,
                1,
                0.70,
                0.50,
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
