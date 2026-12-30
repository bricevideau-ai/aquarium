//! What stands in the way of the water besides the rock: corals, and sand that has moved.
//!
//! A branch is thinner than a cell of the flow grid (1 cm), so branches are not cut out of the water.
//! Each cell instead slows the water by the drag of the branches in it, which depends on the
//! frontal area they turn to the flow. Water still seeps through a coral, more slowly the denser it
//! is, and the rest goes around. Sand is part of the grid itself; a column of it follows the live
//! surface once that has moved by half a cell ([`FOLLOW_M`]).
//!
//! The flow is solved again when all this has changed enough to matter ([`WaterShape::differs`]), on
//! a thread of its own, starting from the flow there is ([`FlowJob`]).
//!
//! Drag of the branches: cylinders in random arrays, `C_D = 2 ((6475 d + 32) / Re + 17 d + 3.2 phi +
//! 0.5)` with `d` in m, `Re` and the drag by the speed between them (Sonnenwald et al. 2019, fitted
//! for 3 to 25 mm, Re 12 to 3838 and up to 40% solid). Plates: loss of a screen of the same
//! solidity, `(1 - s)^-2 - 1` (form assumed).
//!
//! Leather corals count too: stalk, lobes and fingers as cylinders, their cap as a plate under a lawn of
//! polyps. Fingers and polyps give way to the water, which lowers their drag; polyps are therefore
//! counted by half (assumed), whether they are out or not, and the flesh as if it were stiff.
//!
//! Left out: eddies shed by the branches, thin soft corals and plants, and the water that the
//! corals displace.

use std::sync::{Arc, OnceLock};

use reef_kernels::units::SECONDS_PER_DAY;
use reef_kernels::{idx_2d, CellKind, GridDims3D};
use reef_procgen::leather::{self, Leather};
use reef_procgen::BakedAquascape;
use serde::{Deserialize, Serialize};

use crate::config::{PumpConfig, TankConfig};
use crate::coral::{Colony, Form};
use crate::coral_sheet;
use crate::flow::{solve_flow_at, FlowFieldCache, FlowSolveOptions, Pace, SEAWATER_NU};
use crate::mat_coral::Head;
use crate::percolation::{solve_darcy_flow, DarcyFlowCache};
use crate::sandbed::SandSurface;
use crate::vec3::{cross, dist, dot, sub};

/// The fits do not hold for cells more solid than these.
const MOST_SOLID: f32 = 0.8;
const MOST_SCREENED: f32 = 0.9;
/// A column of the flow grid takes the height of the live sand when that is this far off (m).
const FOLLOW_M: f32 = 0.005;
/// The flow is solved again when at least this much of the view through the cells has changed
/// (cm^2), and this share of all that is in the way.
const LEAST_CM2: f32 = 15.0;
const LEAST_SHARE: f32 = 0.10;
/// A new flow takes over this long after the change that asked for it (s, in the tank's time), so
/// that a run does not depend on how fast the computer is.
pub(crate) const TAKES_OVER_AFTER_S: f64 = SECONDS_PER_DAY as f64;

/// Drag in one cell: the water loses `b_k (|u| + creep) u_k` of its speed per second along axis `k`,
/// `u` being the flow per area of the whole cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drag {
    /// Per metre, along x, y and z.
    pub b: [f32; 3],
    /// Below this speed the drag is mostly viscous (m/s).
    pub creep: f32,
}

/// What the flow has to go around and through, besides the baked rock and sand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WaterShape {
    /// Cells of the 1 cm grid with corals in them, by index.
    pub canopy: Vec<(u32, Drag)>,
    /// How much higher the sand is than the baked bed (m), per column of the 1 cm grid; empty: as
    /// baked.
    pub sand: Vec<f32>,
    pub sand_nx: u32,
}

/// Branches and plates that fall into one cell.
#[derive(Clone, Copy, Default)]
struct Filling {
    /// Frontal area along each axis, of branches and of plates (m^2).
    branches: [f32; 3],
    plates: [f32; 3],
    /// Branch volume with what lies in several branches counted as often, and counted once (m^3).
    counted: f32,
    volume: f32,
    /// Side area times diameter for the mean diameter.
    face: f32,
    face_d: f32,
}

impl Filling {
    fn drag(&self, dx: f32) -> Drag {
        let solid = (self.volume / dx.powi(3)).min(MOST_SOLID);
        let mut drag = Drag::default();
        let mut slow = 0.0;
        if self.face > 0.0 {
            let d = self.face_d / self.face;
            let (viscous, inertial) = (6475.0 * d + 32.0, 17.0 * d + 3.2 * solid + 0.5);
            // The fit goes by the speed between the branches
            let open = 1.0 - solid;
            // Where branches melt into each other, they hide each other as well
            let apart = (self.volume / self.counted).min(1.0);
            slow = viscous * SEAWATER_NU / d / inertial * open;
            for k in 0..3 {
                drag.b[k] = apart * self.branches[k] / dx.powi(3) * inertial / (open * open);
            }
        }
        let branches: f32 = drag.b.iter().sum();
        for k in 0..3 {
            let s = (self.plates[k] / (dx * dx)).min(MOST_SCREENED);
            drag.b[k] += 0.5 * ((1.0 - s).powi(-2) - 1.0) / dx;
        }
        drag.creep = slow * branches / drag.b.iter().sum::<f32>().max(1e-9);
        drag
    }
}

/// Points along each edge of a cell to measure how full of branches it is.
const FINE: usize = 5;

/// Collect the points of a grid `FINE` times as fine as `dims` that lie in a branch from `p` to `q`.
fn fine_points(
    p: [f32; 3],
    q: [f32; 3],
    r: f32,
    dims: GridDims3D,
    into: &mut std::collections::BTreeSet<[i32; 3]>,
) {
    let h = dims.dx / FINE as f32;
    let index = |v: f32, k: usize| ((v - dims.origin[k]) / h - 0.5).ceil() as i32;
    let low: [i32; 3] = std::array::from_fn(|k| index(p[k].min(q[k]) - r, k));
    let high: [i32; 3] = std::array::from_fn(|k| index(p[k].max(q[k]) + r, k));
    let axis = sub(q, p);
    let l2 = dot(axis, axis);
    for z in low[2]..high[2] {
        for y in low[1]..high[1] {
            for x in low[0]..high[0] {
                let at = [x, y, z];
                let c = std::array::from_fn(|k| dims.origin[k] + (at[k] as f32 + 0.5) * h);
                let t = dot(sub(c, p), axis) / l2;
                let foot = std::array::from_fn(|k| p[k] + t * axis[k]);
                if (0.0..=1.0).contains(&t) && dist(c, foot) < r {
                    into.insert(at);
                }
            }
        }
    }
}

/// Polyps on the cap of a *Sarcophyton*: number per m^2, width and length (m), and the share that
/// counts, as they bend.
const LAWN: (f32, f32, f32, f32) = (1.8e5, 0.0008, 0.013, 0.5);

/// Drag of these corals in each cell of `dims` they reach into. Of the `heads`, only leather corals
/// count.
fn canopy_of(colonies: &[Colony], heads: &[Head], dims: GridDims3D) -> Vec<(u32, Drag)> {
    let mut cells = std::collections::BTreeMap::<u32, Filling>::new();
    let mut fill = |p: [f32; 3], add: &dyn Fn(&mut Filling)| {
        if let Some((x, y, z)) = dims.world_to_cell(p) {
            add(cells.entry(dims.idx(x, y, z) as u32).or_default());
        }
    };
    let mut inside = std::collections::BTreeSet::new();
    for c in colonies {
        // The first branch of a plating coral is its column, the others are the spokes of the sheet
        let stems = match c.traits().form {
            Form::Branching | Form::Tubes | Form::Massive => &c.branches[..],
            Form::Plating => &c.branches[..1],
        };
        for w in stems.iter().flat_map(|b| b.nodes.windows(2)) {
            let (p, q) = (w[0].pos, w[1].pos);
            let (l, d) = (dist(p, q), w[0].radius + w[1].radius);
            if l <= 0.0 {
                continue;
            }
            fine_points(p, q, 0.5 * d, dims, &mut inside);
            let along = sub(q, p).map(|v| v / l);
            fill(std::array::from_fn(|k| 0.5 * (p[k] + q[k])), &|f| {
                for (sum, t) in f.branches.iter_mut().zip(along) {
                    *sum += d * l * (1.0 - t * t).max(0.0).sqrt();
                }
                f.counted += std::f32::consts::FRAC_PI_4 * d * d * l;
                f.face += d * l;
                f.face_d += d * d * l;
            });
        }
        if c.traits().form == Form::Plating {
            for (p, face, normal) in coral_sheet::crumbs(c) {
                fill(p, &|f| {
                    for (sum, n) in f.plates.iter_mut().zip(normal) {
                        *sum += face * n.abs();
                    }
                });
            }
        }
    }
    let crumb = (dims.dx / FINE as f32).powi(3);
    let fine = |p: [i32; 3]| {
        let at = p.map(|v| (v as f32 + 0.5) * dims.dx / FINE as f32);
        std::array::from_fn(|k| dims.origin[k] + at[k])
    };
    for shape in heads.iter().filter_map(Head::leather) {
        let body = leather::body(&shape);
        for w in body.stems.iter().flat_map(|s| s.windows(2)) {
            let ((p, a), (q, b)) = (w[0], w[1]);
            let (l, d) = (dist(p, q), a + b);
            if l <= 0.0 {
                continue;
            }
            // Wider than a cell, some of them: spread over all cells they fill
            let along = sub(q, p).map(|v| v / l);
            let mut own = std::collections::BTreeSet::new();
            fine_points(p, q, 0.5 * d, dims, &mut own);
            let face = 4.0 * crumb / (std::f32::consts::PI * d);
            for c in &own {
                fill(fine(*c), &|f| {
                    for (sum, t) in f.branches.iter_mut().zip(along) {
                        *sum += face * (1.0 - t * t).max(0.0).sqrt();
                    }
                    f.counted += crumb;
                    f.face += face;
                    f.face_d += face * d;
                });
            }
            inside.extend(own);
        }
        let (many, wide, long, stiff) = LAWN;
        for t in &body.sheet {
            let (ab, ac) = (sub(t[1].0, t[0].0), sub(t[2].0, t[0].0));
            let n = cross(ab, ac).map(|v| 0.5 * v);
            let area = dot(n, n).sqrt();
            if area <= 0.0 {
                continue;
            }
            let n = n.map(|v| v / area);
            let up = if dot(n, shape.axis) < 0.0 { -1.0 } else { 1.0 };
            let mid = |off: f32| -> [f32; 3] {
                std::array::from_fn(|k| (t[0].0[k] + t[1].0[k] + t[2].0[k]) / 3.0 + up * off * n[k])
            };
            fill(mid(0.0), &|f| {
                for (sum, n) in f.plates.iter_mut().zip(n) {
                    *sum += area * n.abs();
                }
            });
            if shape.kind == Leather::Cap {
                let face = many * area * wide * long * stiff;
                fill(mid(0.5 * long + t[0].1), &|f| {
                    for (sum, n) in f.branches.iter_mut().zip(n) {
                        *sum += face * (1.0 - n * n).max(0.0).sqrt();
                    }
                    let volume = many * area * std::f32::consts::FRAC_PI_4 * wide * wide * long;
                    f.counted += volume;
                    f.volume += volume;
                    f.face += face;
                    f.face_d += face * wide;
                });
            }
        }
    }
    for p in inside {
        fill(fine(p), &|f| {
            f.volume += crumb;
        });
    }
    let drag = |(i, f): (u32, Filling)| (i, f.drag(dims.dx));
    cells.into_iter().map(drag).collect()
}

impl WaterShape {
    /// How the tank is now. Sand that has hardly moved stays as `solved` has it.
    pub fn now(
        solved: &WaterShape,
        colonies: &[Colony],
        heads: &[Head],
        sand: &SandSurface,
        dims: GridDims3D,
    ) -> Self {
        let (nx, nz) = (dims.nx as usize, dims.nz as usize);
        let mut heights = vec![0.0_f32; nx * nz];
        let mut cells = vec![0.0_f32; nx * nz];
        for k in 0..sand.nz {
            for i in 0..sand.nx {
                let [x, z] = sand.cell_xz(i, k);
                let (ix, _, iz) = dims.world_to_clamped_cell([x, 0.0, z]);
                let c = idx_2d(i, k, sand.nx);
                heights[idx_2d(ix, iz, nx)] += sand.h[c] - sand.h0[c];
                cells[idx_2d(ix, iz, nx)] += 1.0;
            }
        }
        for (c, h) in heights.iter_mut().enumerate() {
            let live = *h / f32::max(cells[c], 1.0);
            let was = solved.sand.get(c).copied().unwrap_or(0.0);
            *h = if (live - was).abs() > FOLLOW_M {
                live
            } else {
                was
            };
        }
        if heights.iter().all(|h| *h == 0.0) {
            heights.clear();
        }
        Self {
            canopy: canopy_of(colonies, heads, dims),
            sand_nx: if heights.is_empty() { 0 } else { dims.nx },
            sand: heights,
        }
    }

    /// How much higher the sand is than baked at `(x, z)` (m), on columns `dx` wide.
    pub fn sand_shift(&self, x: f32, z: f32, dx: f32) -> f32 {
        if self.sand.is_empty() {
            return 0.0;
        }
        let nx = self.sand_nx as usize;
        let nz = self.sand.len() / nx;
        let at = |v: f32, n: usize| {
            let v = (v / dx - 0.5).clamp(0.0, (n - 1) as f32);
            let low = (v as usize).min(n - 2);
            (low, v - low as f32)
        };
        let ((i, tx), (k, tz)) = (at(x, nx), at(z, nz));
        let row = |k: usize| {
            self.sand[idx_2d(i, k, nx)] * (1.0 - tx) + self.sand[idx_2d(i + 1, k, nx)] * tx
        };
        row(k) * (1.0 - tz) + row(k + 1) * tz
    }

    /// How much of the view through a cell its drag takes, 0 to 1.
    fn dimness(d: &Drag, dx: f32) -> f32 {
        let loss = d.b.iter().sum::<f32>() / 3.0 * dx;
        loss / (1.0 + loss)
    }

    /// All that is in the way of the water, and how much of it differs from `other` (cm^2).
    pub fn compare(&self, other: &WaterShape, dx: f32) -> (f32, f32) {
        let mut cells = std::collections::BTreeMap::<u32, [f32; 2]>::new();
        for (side, shape) in [self, other].into_iter().enumerate() {
            for (i, d) in &shape.canopy {
                cells.entry(*i).or_default()[side] = Self::dimness(d, dx);
            }
        }
        let mut all: f32 = cells.values().map(|v| v[0].max(v[1])).sum();
        let mut changed: f32 = cells.values().map(|v| (v[0] - v[1]).abs()).sum();
        for c in 0..self.sand.len().max(other.sand.len()) {
            let of = |s: &WaterShape| s.sand.get(c).copied().unwrap_or(0.0) / dx;
            all += of(self).abs().max(of(other).abs());
            changed += (of(self) - of(other)).abs();
        }
        let cm2 = dx * dx * 1e4;
        (all * cm2, changed * cm2)
    }

    /// Whether the flow should be solved again for this shape after it was solved for `solved`.
    pub fn differs(&self, solved: &WaterShape, dx: f32) -> bool {
        let (all, changed) = self.compare(solved, dx);
        changed > LEAST_CM2.max(LEAST_SHARE * all)
    }

    /// Drag per cell of a grid that is `finer` times as fine as the 1 cm grid `base`, or half as
    /// fine (`finer` 0), in lattice units: `b dx` along each axis, then the creeping speed.
    /// Empty without corals.
    pub(crate) fn lattice_drag(
        &self,
        base: GridDims3D,
        finer: usize,
        dims: GridDims3D,
        u_scale: f32,
    ) -> Vec<[f32; 4]> {
        if self.canopy.is_empty() {
            return Vec::new();
        }
        let mut out = vec![[0.0_f32; 4]; dims.len()];
        let (nx, ny) = (base.nx as usize, base.ny as usize);
        for (i, d) in &self.canopy {
            let i = *i as usize;
            let (x, y, z) = (i % nx, i / nx % ny, i / (nx * ny));
            let cell = [d.b[0], d.b[1], d.b[2]].map(|b| b * dims.dx);
            if finer == 0 {
                // The mean of the eight; the creeping speed by weight
                let o = &mut out[dims.idx(x / 2, y / 2, z / 2)];
                for k in 0..3 {
                    o[k] += cell[k] / 8.0;
                }
                o[3] += cell.iter().sum::<f32>() / 8.0 * d.creep / u_scale;
                continue;
            }
            for a in 0..finer.pow(3) {
                let (dx, dy, dz) = (a % finer, a / finer % finer, a / (finer * finer));
                let j = dims.idx(x * finer + dx, y * finer + dy, z * finer + dz);
                out[j] = [cell[0], cell[1], cell[2], d.creep / u_scale];
            }
        }
        if finer == 0 {
            for o in &mut out {
                o[3] /= (o[0] + o[1] + o[2]).max(1e-9);
            }
        }
        out
    }
}

/// Threads for flows solved in the background. They only use half of them, to leave the rest of the computer to
/// the simulation and the viewer, until somebody waits for the flow (see [`Pace`]).
fn background() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let all = std::thread::available_parallelism().map_or(2, |n| n.get());
        rayon::ThreadPoolBuilder::new()
            .num_threads(all)
            .thread_name(|i| format!("reef-flow-{i}"))
            .build()
            .expect("threads for the flow")
    })
}

#[derive(Debug)]
struct Task {
    baked: BakedAquascape,
    config: TankConfig,
    start: FlowFieldCache,
    opts: FlowSolveOptions,
    pace: Pace,
    solved: OnceLock<(FlowFieldCache, DarcyFlowCache)>,
}

impl Task {
    fn solve(&self, shape: &WaterShape) -> &(FlowFieldCache, DarcyFlowCache) {
        self.solved.get_or_init(|| {
            let pumps: &[PumpConfig] = &self.config.pumps;
            background().install(|| {
                let start = Some(&self.start);
                let mut flow =
                    solve_flow_at(&self.baked, pumps, shape, start, self.opts, &self.pace);
                let darcy = solve_darcy_flow(&self.baked, shape, &self.config.bed, &flow);
                flow.couple_bed_exchange(&darcy.top_bulk_idx, &darcy.q_top);
                (flow, darcy)
            })
        })
    }
}

/// A flow that is being solved for a new shape. Copies share the result.
#[derive(Clone, Debug)]
pub(crate) struct FlowJob {
    pub shape: Arc<WaterShape>,
    /// When it takes over, in the tank's time (s).
    pub due_s: f64,
    task: Arc<Task>,
}

impl FlowJob {
    pub fn start(
        shape: WaterShape,
        due_s: f64,
        baked: &BakedAquascape,
        config: &TankConfig,
        flow: &FlowFieldCache,
        opts: FlowSolveOptions,
    ) -> Self {
        let job = Self {
            shape: Arc::new(shape),
            due_s,
            task: Arc::new(Task {
                baked: baked.clone(),
                config: config.clone(),
                start: flow.clone(),
                opts,
                pace: Pace::in_background(),
                solved: OnceLock::new(),
            }),
        };
        let own = job.clone();
        // Without a thread, whoever needs the result first works it out
        let _ = std::thread::Builder::new()
            .name("reef-flow".into())
            .spawn(move || {
                own.task.solve(&own.shape);
            });
        job
    }

    pub fn is_done(&self) -> bool {
        self.task.solved.get().is_some()
    }

    /// The result, once it is there.
    pub fn wait(&self) -> &(FlowFieldCache, DarcyFlowCache) {
        self.task.pace.hurry();
        self.task.solve(&self.shape)
    }
}

/// Which shape the flow of a tank was solved for, and what is under way.
#[derive(Clone, Debug, Default)]
pub struct FlowUpkeep {
    pub(crate) shape: WaterShape,
    pub(crate) opts: FlowSolveOptions,
    pub(crate) job: Option<FlowJob>,
    /// Corals and day at the last look.
    pub(crate) seen: Option<(u32, u32)>,
    /// Counts the flows that took over.
    pub revision: u32,
}

impl FlowUpkeep {
    /// The shape the flow was solved for.
    pub fn shape(&self) -> &WaterShape {
        &self.shape
    }

    /// Whether a new flow is under way.
    pub fn is_solving(&self) -> bool {
        self.job.is_some()
    }

    /// Whether a new flow could take over now.
    pub fn is_ready(&self) -> bool {
        self.job.as_ref().is_some_and(FlowJob::is_done)
    }
}

/// What a save keeps of it. A flow under way is solved again after loading, from the same start.
#[derive(Serialize, Deserialize)]
pub(crate) struct SavedUpkeep {
    shape: WaterShape,
    opts: FlowSolveOptions,
    job: Option<(WaterShape, f64)>,
    seen: Option<(u32, u32)>,
    revision: u32,
}

impl SavedUpkeep {
    pub fn of(u: &FlowUpkeep) -> Self {
        Self {
            shape: u.shape.clone(),
            opts: u.opts,
            job: u.job.as_ref().map(|j| ((*j.shape).clone(), j.due_s)),
            seen: u.seen,
            revision: u.revision,
        }
    }

    pub fn restore(
        self,
        baked: &BakedAquascape,
        config: &TankConfig,
        flow: &FlowFieldCache,
    ) -> FlowUpkeep {
        let start = |(shape, due)| FlowJob::start(shape, due, baked, config, flow, self.opts);
        FlowUpkeep {
            job: self.job.map(start),
            shape: self.shape,
            opts: self.opts,
            seen: self.seen,
            revision: self.revision,
        }
    }
}

/// The water in front of a patch is looked up this far off it (m).
const IN_FRONT_M: f32 = 0.01;

/// The water cell of every patch: the one in front of it, or where sand has moved the first above that
/// it has not filled.
pub(crate) fn water_cells(
    baked: &BakedAquascape,
    shape: &WaterShape,
    flow: &FlowFieldCache,
) -> Vec<u32> {
    let (p, d) = (&baked.patches, baked.bulk_dims);
    (0..p.len())
        .map(|i| {
            let (x, y, z) = d.world_to_clamped_cell([
                p.pos_x[i] + IN_FRONT_M * p.norm_x[i],
                p.pos_y[i] + IN_FRONT_M * p.norm_y[i],
                p.pos_z[i] + IN_FRONT_M * p.norm_z[i],
            ]);
            if shape.sand.is_empty() {
                return d.idx(x, y, z) as u32;
            }
            let sandy = |y: usize| {
                let (f, l) = (flow.lbm_dims, [2 * x, 2 * y, 2 * z]);
                (0..8).all(|a| {
                    let c = f.idx(l[0] + a % 2, l[1] + a / 2 % 2, l[2] + a / 4);
                    flow.cell_kind[c] == CellKind::PorousSand as u8
                })
            };
            let up = (y..d.ny as usize).find(|y| !sandy(*y)).unwrap_or(y);
            d.idx(x, up, z) as u32
        })
        .collect()
}
