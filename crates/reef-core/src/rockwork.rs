//! Rocks moved, turned, put in and taken out while the tank runs.
//!
//! The rock is baked anew, and with it the flow and the light. The water, the sand and what lives in
//! them stay. What grows or sits on a rock goes with it: every surface patch of the new rockwork takes
//! the life of the patch that was there before, seen from its own rock. Surface that was hidden, or that
//! comes with a new rock, starts like the rock of a new tank. What stood on a rock that is taken out
//! leaves with it, except the animals that can walk.
//!
//! Simplified: the rock displaces no water and next to no sand, so concentrations stay as they were
//! when a rock comes or goes, and growth that gets buried under another rock is gone from the books.

use std::collections::HashMap;

use reef_kernels::PatchMaterial;
use reef_procgen::{bake_aquascape, AquascapeField, BakedAquascape, RockPiece};

use crate::cca::CcaState;
use crate::chemistry::BulkChemState;
use crate::config::StartConfig;
use crate::ecology::EcologyState;
use crate::flow::{solve_quasi_steady_flow, FlowSolveOptions};
use crate::light::{solve_spectral_light, LightSolveOptions};
use crate::obstruction::FlowUpkeep;
use crate::percolation::solve_jaubert_darcy_flow;
use crate::sandbed::SandSurface;
use crate::stock::Kind;
use crate::vec3::{dist, V3};
use crate::world::{wave_for, ReefWorld};

/// A patch is taken for the same spot as another within this distance (m): the surface is meshed anew,
/// on a grid of 1 cm.
const SAME_SPOT_M: f32 = 0.015;
const CELL_M: f32 = 0.015;

/// Rotate `v` by the unit quaternion `q`, or back.
fn rotate(q: [f32; 4], v: V3, back: bool) -> V3 {
    let s = if back { -1.0 } else { 1.0 };
    let (x, y, z, w) = (s * q[0], s * q[1], s * q[2], q[3]);
    let t = [
        2.0 * (y * v[2] - z * v[1]),
        2.0 * (z * v[0] - x * v[2]),
        2.0 * (x * v[1] - y * v[0]),
    ];
    [
        v[0] + w * t[0] + y * t[2] - z * t[1],
        v[1] + w * t[1] + z * t[0] - x * t[2],
        v[2] + w * t[2] + x * t[1] - y * t[0],
    ]
}

/// How a rock went from one place to another; `size`: how much it grew along its own axes.
#[derive(Clone, Copy)]
struct Shift {
    from: ([f32; 4], V3),
    to: ([f32; 4], V3),
    size: V3,
    still: bool,
}

impl Shift {
    fn between(a: &RockPiece, b: &RockPiece) -> Self {
        Self {
            from: (a.rotation, a.position),
            to: (b.rotation, b.position),
            size: std::array::from_fn(|k| b.scale[k] / a.scale[k]),
            still: a == b,
        }
    }

    fn point(&self, p: V3) -> V3 {
        if self.still {
            return p;
        }
        let own = rotate(
            self.from.0,
            std::array::from_fn(|k| p[k] - self.from.1[k]),
            true,
        );
        let own = std::array::from_fn(|k| own[k] * self.size[k]);
        let v = rotate(self.to.0, own, false);
        std::array::from_fn(|k| v[k] + self.to.1[k])
    }

    fn point_back(&self, p: V3) -> V3 {
        if self.still {
            return p;
        }
        let own = rotate(
            self.to.0,
            std::array::from_fn(|k| p[k] - self.to.1[k]),
            true,
        );
        let own = std::array::from_fn(|k| own[k] / self.size[k]);
        let v = rotate(self.from.0, own, false);
        std::array::from_fn(|k| v[k] + self.from.1[k])
    }

    fn direction(&self, v: V3) -> V3 {
        if self.still {
            return v;
        }
        rotate(self.to.0, rotate(self.from.0, v, true), false)
    }
}

fn at(baked: &BakedAquascape, i: usize) -> V3 {
    let p = &baked.patches;
    [p.pos_x[i], p.pos_y[i], p.pos_z[i]]
}

/// Which rock each patch belongs to; the sand and the glass belong to none.
fn rock_of_patches(baked: &BakedAquascape) -> Vec<Option<usize>> {
    let pieces = &baked.field.pieces;
    (0..baked.patches.len())
        .map(|i| {
            if PatchMaterial::from_u8(baked.patches.material[i]) != PatchMaterial::LiveRock {
                return None;
            }
            let q = at(baked, i);
            let gap = |k: &usize| AquascapeField::eval_piece_sdf(&pieces[*k], q);
            (0..pieces.len()).min_by(|a, b| gap(a).total_cmp(&gap(b)))
        })
        .collect()
}

/// Finds patches by where they are.
struct Finder<'a> {
    baked: &'a BakedAquascape,
    rock: &'a [Option<usize>],
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl<'a> Finder<'a> {
    fn cell(p: V3) -> [i32; 3] {
        p.map(|x| (x / CELL_M).floor() as i32)
    }

    fn new(baked: &'a BakedAquascape, rock: &'a [Option<usize>]) -> Self {
        let mut cells: HashMap<_, Vec<u32>> = HashMap::new();
        for i in 0..baked.patches.len() {
            let c = Self::cell(at(baked, i));
            cells.entry(c).or_default().push(i as u32);
        }
        Self { baked, rock, cells }
    }

    /// Nearest patch to `p` of this material and rock, if it is the same spot.
    fn spot(&self, p: V3, material: u8, rock: Option<usize>) -> Option<usize> {
        let c = Self::cell(p);
        let mut best: Option<(f32, usize)> = None;
        for k in 0..27 {
            let near = [c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1];
            for &i in self.cells.get(&near).into_iter().flatten() {
                let i = i as usize;
                if self.baked.patches.material[i] != material || self.rock[i] != rock {
                    continue;
                }
                let d = dist(at(self.baked, i), p);
                if d < SAME_SPOT_M && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }
}

/// What became of the surface of the tank when the rocks were moved.
pub(crate) struct Moves<'a> {
    pub old: &'a BakedAquascape,
    pub new: &'a BakedAquascape,
    old_rock: &'a [Option<usize>],
    /// By old rock: which it is now and how it went there, or `None` if it was taken out.
    shifts: Vec<Option<(usize, Shift)>>,
    finder: Finder<'a>,
    /// By new patch: the old one whose life it has.
    pub from: Vec<Option<usize>>,
}

impl<'a> Moves<'a> {
    fn new(
        old: &'a BakedAquascape,
        new: &'a BakedAquascape,
        old_rock: &'a [Option<usize>],
        new_rock: &'a [Option<usize>],
    ) -> Self {
        let (was, is) = (&old.field.pieces, &new.field.pieces);
        let shifts: Vec<Option<(usize, Shift)>> = was
            .iter()
            .map(|a| {
                let k = is.iter().position(|b| b.id == a.id)?;
                Some((k, Shift::between(a, &is[k])))
            })
            .collect();
        let earlier = Finder::new(old, old_rock);
        let from = (0..new.patches.len())
            .map(|i| {
                let (p, material) = (at(new, i), new.patches.material[i]);
                let Some(k) = new_rock[i] else {
                    return earlier.spot(p, material, None);
                };
                let before = shifts
                    .iter()
                    .position(|s| s.as_ref().is_some_and(|s| s.0 == k))?;
                let back = shifts[before]?.1.point_back(p);
                earlier.spot(back, material, Some(before))
            })
            .collect();
        Self {
            old,
            new,
            old_rock,
            shifts,
            finder: Finder::new(new, new_rock),
            from,
        }
    }

    /// `None` if it was on a rock that was taken out.
    fn shift(&self, i: usize) -> Option<Option<(usize, Shift)>> {
        match self.old_rock[i] {
            None => Some(None),
            Some(k) => self.shifts[k].map(Some),
        }
    }

    /// Whether the ground at old patch `i` is where it was.
    pub fn still(&self, i: usize) -> bool {
        matches!(self.shift(i), Some(s) if s.is_none_or(|s| s.1.still))
    }

    /// Where `p`, held by old patch `i`, is now.
    pub fn point(&self, i: usize, p: V3) -> V3 {
        match self.shift(i) {
            Some(Some((_, s))) => s.point(p),
            _ => p,
        }
    }

    pub fn direction(&self, i: usize, v: V3) -> V3 {
        match self.shift(i) {
            Some(Some((_, s))) => s.direction(v),
            _ => v,
        }
    }

    /// The new patch at the spot that was old patch `i`, unless that is gone or buried.
    pub fn spot(&self, i: usize) -> Option<usize> {
        let shift = self.shift(i)?;
        let p = self.point(i, at(self.old, i));
        self.finder
            .spot(p, self.old.patches.material[i], shift.map(|s| s.0))
    }

    /// The same, or else the nearest ground there is for one that can walk.
    pub fn footing(&self, i: usize) -> usize {
        self.spot(i).unwrap_or_else(|| {
            let p = self.point(i, at(self.old, i));
            let material = self.old.patches.material[i];
            let away = |k: usize| {
                let other = self.new.patches.material[k] != material;
                dist(at(self.new, k), p) + if other { 1.0 } else { 0.0 }
            };
            (0..self.new.patches.len())
                .min_by(|&a, &b| away(a).total_cmp(&away(b)))
                .unwrap_or(0)
        })
    }

    /// The old patch that holds something fixed at `p`.
    pub fn holding(&self, p: V3) -> usize {
        (0..self.old.patches.len())
            .filter(|&i| self.old_rock[i].is_some())
            .min_by(|&a, &b| dist(at(self.old, a), p).total_cmp(&dist(at(self.old, b), p)))
            .unwrap_or(0)
    }

    /// Per-patch values of the new surface: those of the old one where it is still there, those of
    /// `fresh` elsewhere. Both may hold several values for each patch, one layer after the other.
    pub fn carry(&self, old: &[f32], fresh: &[f32]) -> Vec<f32> {
        let (n_old, n) = (self.old.patches.len(), self.new.patches.len());
        (0..fresh.len())
            .map(|k| match self.from[k % n] {
                Some(i) => old[k / n * n_old + i],
                None => fresh[k],
            })
            .collect()
    }
}

/// A coral that comes with a rock: on which one, the species and its colour form.
#[derive(Clone, Copy, Debug)]
pub struct Rider {
    pub rock: u32,
    pub kind: Kind,
    pub form: u8,
}

impl ReefWorld {
    /// Make `pieces` the rocks of this tank; those with an `id` that is in the tank already are moved to
    /// where they are now said to be. `riders` come along on new rocks. Without any rock nothing is done.
    pub fn rearrange_rocks(
        &mut self,
        pieces: Vec<RockPiece>,
        riders: &[Rider],
        flow_opts: FlowSolveOptions,
        light_opts: LightSolveOptions,
    ) {
        if pieces.is_empty() {
            return;
        }
        let rocks = &mut self.config.aquascape;
        rocks.pieces = pieces;
        // As they were laid: none is dropped or shrunk to keep the sand open
        rocks.max_sand_coverage = 1.0;
        let field = AquascapeField::from_config(
            self.config.dimensions,
            self.config.bed.clone(),
            &self.config.aquascape,
        );
        // The corals go with the rocks, so the flow is solved without them first, and once more for them
        // in the background
        self.upkeep = FlowUpkeep {
            opts: flow_opts,
            revision: self.upkeep.revision + 1,
            ..Default::default()
        };
        let old = std::mem::replace(&mut self.baked, bake_aquascape(field));
        let was_open = std::mem::take(&mut self.flow.bulk_fluid_frac);

        self.flow = solve_quasi_steady_flow(&self.baked, &self.config.pumps, flow_opts);
        self.flow
            .apply_wave_box(&self.baked, wave_for(&self.config, &self.baked).as_ref());
        self.darcy = solve_jaubert_darcy_flow(&self.baked, &self.config.bed, &self.flow);
        self.flow
            .couple_bed_exchange(&self.darcy.top_bulk_idx, &self.darcy.q_top);
        self.light = solve_spectral_light(&self.baked, &self.flow, &self.config.light, light_opts);

        let (old_rock, new_rock) = (rock_of_patches(&old), rock_of_patches(&self.baked));
        let moves = Moves::new(&old, &self.baked, &old_rock, &new_rock);
        let water = self.bulk_chem.mean_water(&self.flow);
        let opened = self
            .sand_chem
            .rearranged(&self.baked, &self.config.bed, water);
        self.sand.rearranged(
            SandSurface::new(&self.baked, &self.flow),
            &opened,
            self.baked.bulk_dims.nx as usize,
        );
        self.thermal.fill_opened(&was_open, &self.flow);
        self.bulk_chem.rearranged(
            BulkChemState::new(&self.baked, &self.config),
            &moves,
            &was_open,
            &self.flow,
        );
        let seed = self.config.aquascape.seed;
        self.cca
            .rearranged(CcaState::new(&self.baked, &self.light, seed), &moves);
        let fresh = EcologyState::new(
            &self.baked,
            &self.light,
            self.config.grown_glass(),
            self.config.feeding,
            self.config.cleanup_crew,
            StartConfig::default(),
            seed,
        );
        self.ecology.rearranged(fresh, &moves);
        self.macroalga.rearranged(&moves, &self.light);
        self.corals.rearranged(&moves);
        self.mat_corals.rearranged(&moves);
        self.settled.rearranged(&moves);
        self.urchins.rearranged(&moves);
        self.cucumbers.rearranged(&self.baked, &mut self.sand);
        self.sand_stars.rearranged(&self.baked, &self.sand);
        self.shrimps.rearranged(&moves);
        let hole_moved = |p: V3| !moves.still(moves.holding(p));
        let homeless: Vec<bool> = self
            .fishes
            .fishes
            .iter()
            .map(|f| hole_moved(f.home.hole))
            .collect();

        self.plant_riders(riders);
        self.corals_rearranged();
        self.ecology
            .refresh_food_scent(&self.baked, &self.light, self.config.grown_glass());
        self.ecology.refresh_morsel_scent(&self.baked);
        self.prepare_shrimps();
        self.shrimps.find_new_homes(&self.baked, &self.light);
        self.fishes.corals_changed();
        self.prepare_fishes();
        self.fishes
            .find_new_homes(&homeless, &self.baked, &self.flow);
    }

    /// Plant corals on the rocks they came with.
    pub fn plant_riders(&mut self, riders: &[Rider]) {
        if riders.is_empty() {
            return;
        }
        let rock = rock_of_patches(&self.baked);
        for r in riders {
            self.plant_on_rock(r, &rock);
        }
    }

    /// Put a coral on top of the rock it came with, or on the best spot near the top.
    fn plant_on_rock(&mut self, rider: &Rider, rock: &[Option<usize>]) {
        let pieces = &self.baked.field.pieces;
        let Some(k) = pieces.iter().position(|p| p.id == rider.rock) else {
            return;
        };
        let p = &self.baked.patches;
        let mut spots: Vec<usize> = (0..p.len()).filter(|&i| rock[i] == Some(k)).collect();
        /// Level ground counts as much as this much height (m).
        const LEVEL_M: f32 = 0.03;
        let worth = |i: usize| p.pos_y[i] + LEVEL_M * p.norm_y[i];
        spots.sort_by(|&a, &b| worth(b).total_cmp(&worth(a)));
        let fits = |&i: &usize| {
            self.spot_for(rider.kind, i, None)
                .is_some_and(|s| s.refusal.is_none())
        };
        if let Some(i) = spots.into_iter().find(fits) {
            self.plant_coral(rider.kind, i, rider.form);
        }
    }
}
