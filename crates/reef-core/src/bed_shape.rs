//! How the sand lies now, as far as the chemistry and the water in the bed are concerned.
//!
//! The bed is worked out in columns of 2 cm with the same number of layers each. Once a day these follow
//! the live surface ([`SandSurface`]): a column from which sand was dug gets thinner layers, one that it was
//! heaped on thicker ones. What the sand holds goes with it: waste, bacteria and phosphate move from where
//! it was taken to the nearest place that gained some. Pore water does not travel: what was in the sand
//! that moved mixes with the tank, and the sand fills with tank water where it settles.
//!
//! A column also lets through more or less water as fines gather in it or leave, by the surface of its
//! grains (Kozeny-Carman with the specific surface of the mixture, Carrier 2003), and under rock that an
//! animal has dug free water reaches the sand.
//!
//! Left out: how deep each layer was *before* the sand was first poured (all columns start out as thick as
//! the mean), fines in the pores as less room for water, and the heat in the sand that moves.

use reef_kernels::chem::{N_GUILDS, N_SPECIES};
use reef_kernels::idx_2d;
use reef_procgen::{BakedAquascape, JaubertBedConfig};
use serde::{Deserialize, Serialize};

use crate::percolation::{SandBedChemState, SAND_LAYERS};
use crate::sandbed::{SandSurface, FINES_D_M, INITIAL_FINES};

const LAYERS: usize = SAND_LAYERS as usize;
/// The bed follows the live sand when a column of it is this far off (m), or lets through so many times
/// more or less water. A step this small does not show in layers of 5 mm.
const FOLLOW_M: f32 = 0.002;
const FOLLOW_EASE: f32 = 1.25;
/// Thinnest bed that is worked out (m).
const LEAST_BED_M: f32 = 0.005;

/// The bed as it lies now. Empty vectors: as it was laid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BedShape {
    /// How much thicker each column is than when it was laid (m).
    pub(crate) thicker: Vec<f32>,
    /// How easily water gets through each cell, relative to sand as it was laid.
    pub(crate) ease: Vec<f32>,
    /// Share of each column open to the water when it was laid, if that has changed since.
    pub(crate) laid_open: Vec<f32>,
    /// Day of the last look at the sand.
    pub(crate) day: u32,
}

/// How easily water gets through sand with this share of fines, relative to sand as it is laid.
fn ease_of(fines: f32, d_coarse_m: f32) -> f32 {
    let surface = |f: f32| f / FINES_D_M + (1.0 - f) / d_coarse_m;
    (surface(INITIAL_FINES) / surface(fines)).powi(2)
}

impl BedShape {
    /// Height of a layer of sand in column `col` (m).
    #[inline]
    pub(crate) fn layer_m(&self, bed: &JaubertBedConfig, col: usize) -> f32 {
        match self.thicker.get(col) {
            Some(more) => (bed.sand_mean_depth_m + more).max(LEAST_BED_M) / SAND_LAYERS as f32,
            None => bed.layer_m(SAND_LAYERS),
        }
    }

    #[inline]
    pub(crate) fn ease(&self, cell: usize) -> f32 {
        self.ease.get(cell).copied().unwrap_or(1.0)
    }

    /// Share of each column that was open to the water when the bed was laid.
    pub(crate) fn laid_open<'a>(&'a self, baked: &'a BakedAquascape) -> &'a [f32] {
        if self.laid_open.is_empty() {
            &baked.sand_open_fraction
        } else {
            &self.laid_open
        }
    }

    /// The bed under the sand as it is now, and the share of each column open to the water.
    fn of(
        &self,
        sand: &SandSurface,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
    ) -> (Self, Vec<f32>) {
        let (nx, nz) = (baked.bulk_dims.nx as usize, baked.bulk_dims.nz as usize);
        let cols = nx * nz;
        let column = |c: usize| {
            let (i, k) = (c % sand.nx, c / sand.nx);
            idx_2d(i * nx / sand.nx, k * nz / sand.nz, nx)
        };
        let mut cells = vec![0.0_f32; cols];
        let mut thicker = vec![0.0_f32; cols];
        let mut dug = vec![0.0_f32; cols];
        for c in 0..sand.len() {
            let col = column(c);
            cells[col] += 1.0;
            thicker[col] += sand.h[c] - sand.h0[c];
            dug[col] += f32::from(sand.dug_free(c));
        }
        for col in 0..cols {
            thicker[col] /= cells[col].max(1.0);
            dug[col] /= cells[col].max(1.0);
        }
        let mut shape = Self {
            thicker,
            ease: Vec::new(),
            laid_open: Vec::new(),
            day: self.day,
        };
        let mut fines = vec![0.0_f32; cols * (LAYERS + 1)];
        for c in 0..sand.len() {
            let col = column(c);
            let dy = shape.layer_m(bed, col);
            for s in 0..LAYERS {
                let above = (LAYERS - 1 - s) as f32 * dy;
                let active = ((sand.active_m - above) / dy).clamp(0.0, 1.0);
                fines[(s + 1) * cols + col] +=
                    active * sand.fines_active[c] + (1.0 - active) * sand.fines_sub[c];
            }
        }
        shape.ease = (fines.iter().enumerate())
            .map(|(i, f)| match i / cols {
                0 => 1.0,
                _ => ease_of(f / cells[i % cols].max(1.0), sand.d_coarse_m),
            })
            .collect();
        let laid = self.laid_open(baked);
        let open = laid
            .iter()
            .zip(&dug)
            .map(|(l, d)| (l + d).min(1.0))
            .collect();
        if dug.iter().any(|&d| d > 0.0) {
            shape.laid_open = laid.to_vec();
        }
        (shape, open)
    }

    /// Whether it is far enough from `other` to matter.
    fn differs(&self, other: &Self) -> bool {
        let at = |v: &[f32], i: usize, or: f32| v.get(i).copied().unwrap_or(or);
        let moved = (self.thicker.iter().enumerate())
            .any(|(i, t)| (t - at(&other.thicker, i, 0.0)).abs() > FOLLOW_M);
        moved
            || (self.ease.iter().enumerate()).any(|(i, e)| {
                let ratio = e / at(&other.ease, i, 1.0);
                !(1.0 / FOLLOW_EASE..=FOLLOW_EASE).contains(&ratio)
            })
    }
}

/// What a layer of sand holds: amounts of waste (g), old organic carbon (mol) and phosphate on its grains
/// (mol), and its bacteria, as their share of a mature population times the height of the sand (m).
#[derive(Clone, Copy, Default)]
struct Load {
    stocks: [f32; 3],
    guilds: [f32; N_GUILDS],
    /// Height of the sand (m).
    height: f32,
}

impl Load {
    fn add(&mut self, other: &Self, share: f32) {
        for (a, b) in self.stocks.iter_mut().zip(other.stocks) {
            *a += share * b;
        }
        for (a, b) in self.guilds.iter_mut().zip(other.guilds) {
            *a += share * b;
        }
        self.height += share * other.height;
    }
}

/// One cell of a column, or a layer of sand that is new on it.
#[derive(Clone, Copy)]
struct Slice {
    conc: [f32; N_SPECIES],
    /// pH and saturation with aragonite.
    derived: [f32; 2],
    load: Load,
    rock: bool,
    /// From and to this height (m).
    from: f32,
    to: f32,
}

impl Slice {
    /// Share of it between `from` and `to`.
    fn part(&self, from: f32, to: f32) -> f32 {
        let inside = self.to.min(to) - self.from.max(from);
        (inside / (self.to - self.from).max(1e-9)).clamp(0.0, 1.0)
    }
}

/// Steps from a column to others on a grid of `nx` times `nz`, the nearest first.
fn rings(nx: usize, nz: usize) -> Vec<(isize, isize)> {
    let (nx, nz) = (nx as isize, nz as isize);
    let mut all: Vec<_> = (1 - nz..nz)
        .flat_map(|z| (1 - nx..nx).map(move |x| (x, z)))
        .collect();
    all.sort_by_key(|&(x, z)| (x * x + z * z, z, x));
    all
}

impl SandBedChemState {
    /// The layers of column `col`, from the bottom up, without the plenum.
    fn slices(&self, bed: &JaubertBedConfig, col: usize) -> Vec<Slice> {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let dy = self.shape.layer_m(bed, col);
        (0..LAYERS)
            .map(|s| {
                let i = (s + 1) * cols + col;
                let held = self.po4_on_grains.get(i).copied().unwrap_or(0.0);
                let rock = self.rock[i];
                let load = Load {
                    stocks: [
                        self.buried_detritus_g[i],
                        self.aged_organic_c_mol[i],
                        held * self.pore_volume(bed, i),
                    ],
                    guilds: std::array::from_fn(|g| self.guilds[g * n + i] * dy),
                    height: dy,
                };
                Slice {
                    conc: std::array::from_fn(|sp| self.conc[sp * n + i]),
                    derived: [self.ph[i], self.omega_arag[i]],
                    load: if rock { Load::default() } else { load },
                    rock,
                    from: s as f32 * dy,
                    to: (s + 1) as f32 * dy,
                }
            })
            .collect()
    }

    /// What the pores of the sand hold (`mol`), without the plenum.
    fn in_pores(&self, bed: &JaubertBedConfig, sp: usize) -> f64 {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        (cols..n)
            .filter(|&i| !self.rock[i])
            .map(|i| self.conc[sp * n + i] as f64 * self.pore_volume(bed, i) as f64)
            .sum()
    }

    /// The bed takes another shape. New pores fill with `water` (`mol/m^3`). Returns what the tank gains by
    /// it (`mol`, negative: loses).
    fn reshape(
        &mut self,
        baked: &BakedAquascape,
        bed: &JaubertBedConfig,
        shape: BedShape,
        water: [f32; N_SPECIES],
    ) -> [f64; N_SPECIES] {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let (nx, nz) = (self.dims.nx as usize, self.dims.nz as usize);
        let before: [f64; N_SPECIES] = std::array::from_fn(|sp| self.in_pores(bed, sp));
        let columns: Vec<Vec<Slice>> = (0..cols).map(|col| self.slices(bed, col)).collect();
        let was: Vec<f32> = (0..cols).map(|col| self.shape.layer_m(bed, col)).collect();
        self.shape = shape;
        self.lay_rocks(baked, bed);
        let gain: Vec<f32> = (0..cols)
            .map(|col| (self.shape.layer_m(bed, col) - was[col]) * LAYERS as f32)
            .collect();

        // The top of the columns that lost sand
        let taken: Vec<Load> = (0..cols)
            .map(|col| {
                let mut load = Load::default();
                if gain[col] < 0.0 {
                    let top = was[col] * LAYERS as f32;
                    for s in &columns[col] {
                        load.add(&s.load, s.part(top + gain[col], top));
                    }
                }
                load
            })
            .collect();
        // goes to the nearest that gained some
        let mut left: Vec<f32> = gain.iter().map(|g| (-g).max(0.0)).collect();
        let mut wanted: Vec<f32> = gain.iter().map(|g| g.max(0.0)).collect();
        let mut got = vec![Load::default(); cols];
        const DONE_M: f32 = 1e-7;
        for (x, z) in rings(nx, nz) {
            if wanted.iter().all(|&w| w <= DONE_M) {
                break;
            }
            for col in (0..cols).filter(|&c| gain[c] > 0.0) {
                let (i, k) = ((col % nx) as isize + x, (col / nx) as isize + z);
                if !(0..nx as isize).contains(&i) || !(0..nz as isize).contains(&k) {
                    continue;
                }
                let from = idx_2d(i as usize, k as usize, nx);
                let moved = wanted[col].min(left[from]);
                if moved > 0.0 {
                    got[col].add(&taken[from], moved / -gain[from]);
                    wanted[col] -= moved;
                    left[from] -= moved;
                }
            }
        }

        for col in 0..cols {
            let rock_same = |s: usize| columns[col][s].rock == self.rock[(s + 1) * cols + col];
            if gain[col] == 0.0 && (0..LAYERS).all(rock_same) {
                continue;
            }
            let mut slices = columns[col].clone();
            let height = was[col] * LAYERS as f32;
            if gain[col] > 0.0 {
                let top = slices[LAYERS - 1];
                // Sand that came from nowhere in the bed, out of the gut of a sea cucumber, is as
                // populated as the rest
                let load = got[col];
                let (g, h) = (load.guilds, load.height);
                let whole = |v: f32| if h > 0.0 { v * gain[col] / h } else { 0.0 };
                slices.push(Slice {
                    conc: water,
                    derived: top.derived,
                    load: Load {
                        guilds: g.map(whole),
                        height: gain[col],
                        ..load
                    },
                    rock: false,
                    from: height,
                    to: height + gain[col],
                });
            }
            // What found no place stays where it was
            let stays = if gain[col] < 0.0 {
                left[col] / -gain[col]
            } else {
                0.0
            };
            self.relayer(bed, col, &slices, water);
            let top = self.home_of(LAYERS * cols + col);
            self.put_stocks(bed, top, taken[col].stocks.map(|s| s * stays));
        }
        std::array::from_fn(|sp| {
            let after = self.in_pores(bed, sp);
            debug_assert!(self.conc[sp * n..(sp + 1) * n].iter().all(|c| *c >= 0.0));
            before[sp] - after
        })
    }

    /// The cell of sand where what falls on cell `i` comes to lie: itself, or the nearest one of its column
    /// that no rock fills, or the top of the nearest open column.
    fn home_of(&self, i: usize) -> usize {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let (k, col) = (i / cols, i % cols);
        let near = (1..n / cols)
            .map(|j| (j.abs_diff(k), j * cols + col))
            .filter(|&(_, j)| !self.rock[j])
            .min();
        near.map_or(n - cols + self.landing[col], |(_, j)| j)
    }

    fn put_stocks(&mut self, bed: &JaubertBedConfig, i: usize, [fresh, aged, po4]: [f32; 3]) {
        self.buried_detritus_g[i] += fresh;
        self.aged_organic_c_mol[i] += aged;
        let pores = self.pore_volume(bed, i);
        if let Some(held) = self.po4_on_grains.get_mut(i) {
            *held += po4 / pores;
        }
    }

    /// Divide what column `col` is made of, `slices`, among its layers as they are now.
    fn relayer(
        &mut self,
        bed: &JaubertBedConfig,
        col: usize,
        slices: &[Slice],
        water: [f32; N_SPECIES],
    ) {
        let (cols, n) = (self.dims.columns(), self.dims.len());
        let dy = self.shape.layer_m(bed, col);
        let cells = (0..LAYERS).map(|s| (s + 1) * cols + col);
        for i in cells.clone() {
            self.buried_detritus_g[i] = 0.0;
            self.aged_organic_c_mol[i] = 0.0;
            if let Some(held) = self.po4_on_grains.get_mut(i) {
                *held = 0.0;
            }
        }
        for (s, i) in cells.enumerate() {
            let (from, to) = (s as f32 * dy, (s + 1) as f32 * dy);
            let (mut conc, mut derived) = ([0.0; N_SPECIES], [0.0; 2]);
            let mut load = Load::default();
            for slice in slices.iter().filter(|s| !s.rock) {
                let part = slice.part(from, to);
                if part > 0.0 {
                    let high = part * (slice.to - slice.from);
                    for (a, b) in conc.iter_mut().zip(slice.conc) {
                        *a += high * b;
                    }
                    for (a, b) in derived.iter_mut().zip(slice.derived) {
                        *a += high * b;
                    }
                    let mut whole = slice.load;
                    whole.height = slice.to - slice.from;
                    load.add(&whole, part);
                }
            }
            if load.height > 0.0 {
                let home = self.home_of(i);
                self.put_stocks(bed, home, load.stocks);
            }
            if self.rock[i] {
                continue;
            }
            for sp in 0..N_SPECIES {
                self.conc[sp * n + i] = if load.height > 0.0 {
                    conc[sp] / load.height
                } else {
                    water[sp]
                };
            }
            for g in 0..N_GUILDS {
                self.guilds[g * n + i] = if load.height > 0.0 {
                    load.guilds[g] / load.height
                } else {
                    0.0
                };
            }
            if load.height > 0.0 {
                self.ph[i] = derived[0] / load.height;
                self.omega_arag[i] = derived[1] / load.height;
            }
        }
    }
}

impl crate::world::ReefWorld {
    /// Once a day, let the layers of the bed, what they hold and the water in them follow the live sand.
    /// Waits while a new flow is being solved, which goes by the bed as it was.
    pub(crate) fn follow_sand(&mut self) {
        let today = self.sim_days() as u32;
        if self.upkeep.job.is_some() || self.sand_chem.shape.day == today {
            return;
        }
        self.sand_chem.shape.day = today;
        let was = &self.sand_chem.shape;
        let (shape, open) = was.of(&self.sand, &self.baked, &self.config.bed);
        if !shape.differs(was) {
            return;
        }
        self.baked.sand_open_fraction = open;
        let water = self.bulk_chem.mean_water(&self.flow);
        let gained = self
            .sand_chem
            .reshape(&self.baked, &self.config.bed, shape, water);
        self.bulk_chem.take_in(&self.flow, gained);
        self.refresh_percolation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{checkpoint_from_bytes, checkpoint_to_bytes};
    use crate::world::ReefWorld;
    use crate::{FlowSolveOptions, LightSolveOptions, TankConfig};
    use reef_kernels::chem::{SP_H2S, SP_MG, SP_O2, SP_TA};

    fn tank() -> ReefWorld {
        let mut config = TankConfig::default();
        config.macroalga.sargassum = false;
        ReefWorld::build(
            config,
            FlowSolveOptions::steps(300, 80, 30),
            LightSolveOptions::samples(4, 4, 2),
        )
    }

    /// Dig a pit in the open front of the tank and heap the sand up beside it. Returns both columns.
    fn dig(w: &mut ReefWorld) -> [usize; 2] {
        let d = w.sand_chem.dims;
        let z = 0.9 * w.config.dimensions.depth_z;
        let open = |x: f32| {
            let (ix, iz) = d.column_at(x, z);
            w.baked.sand_open_fraction[idx_2d(ix, iz, d.nx as usize)] >= 1.0
        };
        let x = (4..20)
            .map(|i| i as f32 * 0.02 + 0.01)
            .find(|&x| (-1..7).all(|k| open(x + 0.02 * k as f32)))
            .expect("open sand at the front");
        w.sand.excavate([x + 0.02, z], 0.035, 0.04, [0.08, 0.0]);
        [x + 0.02, x + 0.10].map(|x| {
            let (ix, iz) = d.column_at(x, z);
            idx_2d(ix, iz, d.nx as usize)
        })
    }

    fn follow_now(w: &mut ReefWorld) {
        w.sand_chem.shape.day = u32::MAX;
        w.follow_sand();
    }

    #[test]
    fn layers_follow_dug_sand_and_nothing_is_lost() {
        let mut w = tank();
        w.step_days(0.5);
        let (cols, n) = (w.sand_chem.dims.columns(), w.sand_chem.dims.len());
        let [pit, heap] = dig(&mut w);
        // Foul sand where the pit will be
        for k in 1..=LAYERS {
            w.sand_chem.conc[SP_H2S * n + k * cols + pit] = 0.5;
            w.sand_chem.buried_detritus_g[k * cols + pit] += 0.01;
        }
        let stocks = |w: &ReefWorld| -> [f64; 3] {
            let s = &w.sand_chem;
            let sum = |v: &[f32]| v.iter().map(|&x| x as f64).sum::<f64>();
            let held = (cols..n)
                .filter(|&i| !s.rock[i])
                .map(|i| s.po4_on_grains[i] as f64 * s.pore_volume(&w.config.bed, i) as f64);
            [
                sum(&s.buried_detritus_g),
                sum(&s.aged_organic_c_mol),
                held.sum(),
            ]
        };
        let (stocks0, mol0) = (
            stocks(&w),
            [SP_MG, SP_TA, SP_O2, SP_H2S].map(|sp| w.total_species_mol(sp)),
        );
        let waste_in = |w: &ReefWorld, col: usize| -> f32 {
            (1..=LAYERS)
                .map(|k| w.sand_chem.buried_detritus_g[k * cols + col])
                .sum()
        };
        let waste0 = [pit, heap].map(|c| waste_in(&w, c));

        follow_now(&mut w);
        let high = |col: usize| w.sand_chem.shape.layer_m(&w.config.bed, col) * LAYERS as f32;
        let laid = w.config.bed.sand_mean_depth_m;
        assert!(high(pit) < laid - 0.02 && high(heap) > laid + 0.005);
        for (after, before) in stocks(&w).into_iter().zip(stocks0) {
            assert!(
                (after - before).abs() < 1e-5 * before,
                "{before} -> {after}"
            );
        }
        for (sp, before) in [SP_MG, SP_TA, SP_O2, SP_H2S].into_iter().zip(mol0) {
            let after = w.total_species_mol(sp);
            assert!(
                (after - before).abs() < 1e-5 * before,
                "{sp}: {before} -> {after}"
            );
        }
        assert!(waste_in(&w, pit) < waste0[0] && waste_in(&w, heap) > waste0[1]);
        assert!(w
            .bulk_chem
            .conc
            .iter()
            .chain(&w.sand_chem.conc)
            .all(|c| c.is_finite() && *c >= 0.0));

        // It goes on as if it had not been saved
        let mut again = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
        w.step_days(1.0);
        again.step_days(1.0);
        assert!(w.sand_chem.conc == again.sand_chem.conc && w.darcy.q_top == again.darcy.q_top);
    }

    #[test]
    fn more_water_goes_through_a_pit_than_through_a_heap_or_fines() {
        let mut w = tank();
        let [pit, heap] = dig(&mut w);
        let crossing = |w: &ReefWorld, col: usize| w.darcy.q_up[col].abs();
        let before = [pit, heap].map(|c| crossing(&w, c));
        follow_now(&mut w);
        let after = [pit, heap].map(|c| crossing(&w, c));
        assert!(after[0] > 1.2 * before[0], "{before:?} {after:?}");
        assert!(w.darcy.divergence_rel < 1e-3);

        let through = |w: &ReefWorld| w.darcy.q_top.iter().map(|q| q.max(0.0)).sum::<f32>();
        let coarse = through(&w);
        w.sand.fines_active.fill(0.3);
        follow_now(&mut w);
        assert!(through(&w) < 0.8 * coarse, "{coarse} -> {}", through(&w));
        assert!((ease_of(INITIAL_FINES, 0.0035) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn water_reaches_sand_that_was_dug_free_below_a_rock() {
        let mut w = tank();
        let nx = w.baked.bulk_dims.nx as usize;
        let (col, _) = (w.baked.sand_open_fraction.iter().enumerate())
            .find(|(_, &open)| open <= 0.0)
            .expect("a rock on the sand");
        let (ix, iz) = (col % nx, col / nx);
        for c in 0..w.sand.len() {
            let [x, z] = w.sand.cell_xz(c % w.sand.nx, c / w.sand.nx);
            if w.sand_chem.dims.column_at(x, z) == (ix, iz) {
                let roof = w.sand.h[c];
                w.sand.open_under(c, roof);
                w.sand.h[c] -= 0.02;
            }
        }
        follow_now(&mut w);
        assert_eq!(w.baked.sand_open_fraction[col], 1.0);
        let same = checkpoint_from_bytes(&checkpoint_to_bytes(&w).unwrap()).unwrap();
        assert!(same.baked.sand_open_fraction == w.baked.sand_open_fraction);
        assert!(same.sand_chem.rock == w.sand_chem.rock);
    }
}
