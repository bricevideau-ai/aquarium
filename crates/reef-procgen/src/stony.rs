//! Render mesh of the stony corals from the skeletons the simulation grew (`reef_core::coral`), and
//! their polyps.
//!
//! The branches are capsules melted into each other where they fork, or a plate is a sheet of
//! triangles with a rounded rim, over a crust that hugs the rock, meshed with Surface Nets.
//! - *Stylophora*: polyps about 1.4 mm apart (calices are 0.85 to 1.19 mm wide in shallow water,
//!   Kramer et al. 2022), each a round mouth disc with twelve tentacles under a small hood that
//!   points up the branch.
//! - *Seriatopora*: the same kind of polyp in neat rows along needle-tipped branches.
//! - *Acropora*: polyps in small tubes ([`Tube`]) that lean towards the end of the branch, and one
//!   larger tube on the very tip of each branch.
//! - *Montipora*: smaller polyps sunk into the upper face of the plates, without a hood.
//!
//! Vertex channels of the colony: `uv` = (closeness to a growing tip 0..1, light reaching in
//! between the branches 0..1), `uv2` = (crust 0..1, random per place 0..1).
//! Of a polyp: `uv` = (part, place along it 0..1), `uv2` = (angle / turn, random per tentacle);
//! parts: 0 = calice rim and hood, 1 = mouth disc, 2 = tentacle.

use rayon::prelude::*;
use reef_kernels::sdf_math::{fbm_3d, hash3, hash_f32};
use std::collections::HashMap;
use std::f32::consts::TAU;

use crate::aquascape::SplitMix64;
use crate::proc_mesh::{
    add, cross, dot, length, lerp, normalize, not_along, scale3, smoothstep, sub, ProcMesh,
};

/// The tube that a polyp of *Acropora* sits in, in radii of its mouth.
#[derive(Clone, Copy, Debug)]
pub struct Tube {
    /// How far it stands out of the skin.
    long: f32,
    /// How far the lip that faces away from the branch juts out, and how much the rim flares.
    lip: f32,
    flare: f32,
    /// Angle between the tube and the way straight out of the skin (rad).
    lean: f32,
    /// Outer radius of the tube at the tip of a branch (m), and how far that one stands out of it.
    pub leader: f32,
    leader_long: f32,
}

/// What sets the surface of a species apart.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Grid spacing (m); coarser for a colony that would need more than [`MOST_CELLS`].
    cell: f32,
    /// How softly branches melt into each other, and how lumpy the skin is (m).
    melt: f32,
    pub lumps: f32,
    /// Polyps are at least this far apart (m), in rows along the branches or anyhow.
    pub polyp_gap: f32,
    rows: bool,
    /// Radius of a calice (m).
    pub calice: f32,
    /// Height of the hood over a polyp and length of its tentacles, relative to *Stylophora*.
    hood: f32,
    tentacles: f32,
    /// Tubes around the polyps, if it has any.
    pub tube: Option<Tube>,
    /// Length of the pale zone behind a growing tip (m).
    tip_zone: f32,
    /// Where there are plates, the stems after the first are only their spokes, and not drawn.
    spokes: bool,
    /// A dome: its polyps sit on rays from the start of the first stem, and keep their places as it grows.
    dome: bool,
}

/// Living surface up to which a colony is drawn in full (m^2).
const FULL_DETAIL_M2: f32 = 0.025;
/// How much coarser the grid, and how much further apart the polyps of a large colony may be drawn.
const COARSEST: f32 = 1.8;
const SPARSEST: f32 = 1.5;

impl Look {
    /// The same on branches `by` times as thick: its polyps, too, are larger and further apart.
    pub fn coarser(self, by: f32) -> Self {
        Self {
            cell: self.cell * by,
            melt: self.melt * by,
            lumps: self.lumps * by,
            polyp_gap: self.polyp_gap * by,
            calice: self.calice * by,
            tip_zone: self.tip_zone * by,
            tube: self.tube.map(|t| Tube {
                leader: t.leader * by,
                ..t
            }),
            ..self
        }
    }

    /// The same with fewer triangles and polyps, for a colony of living surface `area_m2`: one as large as a
    /// football would have hundreds of thousands. Those up to the size of a fist are drawn in full.
    pub fn for_area(self, area_m2: f32) -> Self {
        let by = (area_m2 / FULL_DETAIL_M2).sqrt().clamp(1.0, COARSEST);
        Self {
            cell: self.cell * by,
            polyp_gap: self.polyp_gap * by.min(SPARSEST),
            calice: self.calice * by.min(SPARSEST).sqrt(),
            ..self
        }
    }

    /// A soft body without polyps of its own ([`crate::leather`]).
    pub(crate) const fn flesh(cell: f32, melt: f32, lumps: f32) -> Self {
        Self {
            cell,
            melt,
            lumps,
            spokes: false,
            ..STYLOPHORA
        }
    }
}

pub const STYLOPHORA: Look = Look {
    cell: 0.0008,
    melt: 0.0007,
    lumps: 0.0007,
    polyp_gap: 0.00135,
    rows: false,
    calice: 0.00051,
    hood: 1.0,
    tentacles: 1.0,
    tube: None,
    tip_zone: 0.011,
    spokes: true,
    dome: false,
};

pub const SERIATOPORA: Look = Look {
    cell: 0.0004,
    melt: 0.00018,
    lumps: 0.0002,
    polyp_gap: 0.00125,
    rows: true,
    calice: 0.00042,
    hood: 1.2,
    tentacles: 1.0,
    tube: None,
    tip_zone: 0.008,
    spokes: true,
    dome: false,
};

pub const MONTIPORA: Look = Look {
    cell: 0.0007,
    melt: 0.0005,
    lumps: 0.0007,
    // Calices 0.5 to 0.7 mm wide, at least one of them apart
    polyp_gap: 0.00165,
    rows: false,
    calice: 0.00034,
    hood: 0.25,
    tentacles: 0.85,
    tube: None,
    tip_zone: 0.004,
    spokes: true,
    dome: false,
};

/// Slender branches set with tubes about 1.5 mm wide.
pub const STAGHORN: Look = Look {
    cell: 0.0006,
    melt: 0.0004,
    lumps: 0.0003,
    polyp_gap: 0.0027,
    rows: false,
    calice: 0.00085,
    hood: 0.0,
    tentacles: 0.75,
    tube: Some(Tube {
        long: 2.0,
        lip: 0.45,
        flare: 1.05,
        lean: 0.75,
        leader: 0.0013,
        leader_long: 1.2,
    }),
    tip_zone: 0.022,
    spokes: true,
    dome: false,
};

/// Tubes with a lip that flares like a petal.
pub const TENUIS: Look = Look {
    polyp_gap: 0.0024,
    calice: 0.00080,
    tube: Some(Tube {
        long: 2.4,
        lip: 0.7,
        flare: 1.25,
        lean: 0.80,
        leader: 0.0012,
        leader_long: 1.6,
    }),
    tip_zone: 0.010,
    ..STAGHORN
};

/// Small cups that form a rosette around each branchlet.
pub const TABLE: Look = Look {
    polyp_gap: 0.0019,
    calice: 0.00070,
    tube: Some(Tube {
        long: 1.3,
        lip: 0.9,
        flare: 1.25,
        lean: 0.70,
        leader: 0.0011,
        leader_long: 1.2,
    }),
    tip_zone: 0.010,
    ..STAGHORN
};

/// Thick-walled tubes on thick fingers, and a big one on the tip.
pub const HUMILIS: Look = Look {
    cell: 0.0007,
    lumps: 0.0005,
    polyp_gap: 0.0031,
    calice: 0.00110,
    tube: Some(Tube {
        long: 1.5,
        lip: 0.5,
        flare: 1.0,
        lean: 0.70,
        leader: 0.0024,
        leader_long: 0.7,
    }),
    tip_zone: 0.014,
    ..STAGHORN
};

/// Bare tubes; their polyps are those of [`crate::large_polyp`].
pub const TUBES: Look = Look {
    cell: 0.0009,
    melt: 0.0008,
    lumps: 0.0009,
    polyp_gap: 0.0,
    rows: false,
    calice: 0.0,
    hood: 0.0,
    tentacles: 0.0,
    tube: None,
    tip_zone: 0.018,
    spokes: false,
    dome: false,
};

/// Calices 3 to 5 mm wide side by side; their polyps are those of [`crate::flowerpot`].
pub const GONIOPORA: Look = Look {
    cell: 0.0014,
    melt: 0.0013,
    lumps: 0.0008,
    polyp_gap: 0.0040,
    rows: false,
    calice: 0.0,
    hood: 0.0,
    tentacles: 0.0,
    tube: None,
    tip_zone: 0.001,
    spokes: false,
    dome: true,
};

/// Smooth skin under the flesh of [`crate::brain`]. The seats lie some 10 mm apart on average.
pub const FAVITES: Look = Look {
    polyp_gap: 0.0082,
    ..GONIOPORA
};

/// Cells of the largest grid.
const MOST_CELLS: f32 = 1.6e7;

/// The body on the grid. Chosen for the picture, by eye.
mod body {
    /// Room round the colony (m).
    pub const PAD_M: f32 = 0.004;
    /// A branch is followed so far out of its skin: in times the softness of the forks, and in cells.
    pub const MELTS: f32 = 5.0;
    pub const CELLS: f32 = 3.0;
    /// Radius of the thinnest tip that the grid does not lose (cells).
    pub const THINNEST: f32 = 0.75;
    /// How far the edge of the crust runs in and out, relative to its radius, and lobes of it per metre.
    pub const RAGGED: f32 = 0.25;
    pub const EDGE_PER_M: f32 = 220.0;
    /// Lumps of the skin per metre.
    pub const LUMPS_PER_M: f32 = 170.0;
}

/// The hollow ends of tubes, in radii of the rim (by eye).
mod cup {
    /// Points so near to the middle of the rim belong to the cup.
    pub const REACH: f32 = 1.9;
    /// How far below the rim the tube ends where flesh covers it.
    pub const COVERED: f32 = 0.36;
    /// Radius of the hollow that holds the calice of a dead polyp ([`crate::calice`]), and how many times it is wider
    /// than deep.
    pub const BOWL: f32 = 0.84;
    pub const SHALLOW: f32 = 0.65;
}

/// The skin (by eye).
mod skin {
    /// The nearest branch is looked for within this distance (m), or radii of the thickest one.
    pub const NEAR_M: f32 = 0.012;
    pub const NEAR_R: f32 = 1.15;
    /// Skin nearer to the rock than the first is crust, further than the second is not (m).
    pub const CRUST_M: f32 = 0.0025;
    pub const OFF_CRUST_M: f32 = 0.0045;
    /// Distances at which is looked for something that takes the light, up to a centimetre, with the shade it
    /// gives (m, part of full light), and the light left in the deepest cleft.
    pub const OPEN_AT: [(f32, f32); 4] =
        [(0.002, 0.25), (0.004, 0.35), (0.007, 0.35), (0.011, 0.3)];
    pub const DARKEST: f32 = 0.12;
    /// Side of the patches that share a random number, about a polyp (m).
    pub const SPECKLE_M: f32 = 0.0016;
    /// Tubes get their full length and lean between these heights over the rock (m).
    pub const LOW_M: [f32; 2] = [0.003, 0.009];
}

/// Where polyps sit.
mod seat {
    /// None closer to the rock (m).
    pub const CLEAR_M: f32 = 0.0010;
    /// How near a tip the one at the end of a branch that has stopped growing counts.
    pub const OLD_TIP: f32 = 0.6;
    /// The upper face of a plate looks up at least so much (upward part of the normal).
    pub const UPPER_FACE: f32 = 0.15;
    /// The growing rim of a plate, closeness to it from which there are none.
    pub const RIM: f32 = 0.6;
}

/// Polyps in rows, as in *Seriatopora*.
mod rows {
    /// Way along a row, and between rows, in least ways between polyps.
    pub const PITCH: f32 = 1.12;
    pub const ASIDE: f32 = 1.25;
    /// Least and most rows round a branch.
    pub const RANGE: [usize; 2] = [4, 9];
    /// Largest step to the skin, and how far off the branch it may be (m).
    pub const STEP_M: f32 = 0.001;
    /// The skin looks out of the branch at least so much (cosine).
    pub const FACES: f32 = 0.5;
}

/// Polyps of a dome.
mod dome {
    /// Rays tried for each square of the least way between polyps.
    pub const TRIES: f32 = 6.0;
    /// None closer to the middle or to the rock (m).
    pub const LEAST_M: f32 = 0.002;
    pub const CLEAR_M: f32 = 0.0015;
    /// The skin looks along the ray at least so much (cosine).
    pub const FACES: f32 = 0.3;
}

/// One branch: centreline with radii, and whether its tip still grows.
pub struct Stem {
    pub nodes: Vec<([f32; 3], f32)>,
    pub growing: bool,
    /// How much of each node flesh covers (0..1); empty: all of them are alive.
    pub flesh: Vec<f32>,
}

pub struct ColonyShape {
    pub look: Look,
    pub seed: u32,
    pub stems: Vec<Stem>,
    /// Plates: points with half the thickness there.
    pub sheet: Vec<[([f32; 3], f32); 3]>,
    /// Ends of tubes that are hollowed out into a cup: middle of the rim, way out and radius.
    pub cups: Vec<([f32; 3], [f32; 3], f32)>,
    /// Whether flesh covers these ends: they stop below it, without a hollow.
    pub covered: bool,
    pub anchor: [f32; 3],
    /// Radius and thickness of the crust (m).
    pub base: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Polyp {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Way towards the tip of its branch, along the surface.
    pub up: [f32; 3],
    /// Closeness to a growing tip, light, random number (0..1).
    pub tip: f32,
    pub light: f32,
    pub random: f32,
    /// How much flesh is left here (0..1). Without it only the calice stays, as part of the skeleton.
    pub flesh: f32,
    /// The one on the tip of a branch of *Acropora*.
    pub leads: bool,
}

impl Stem {
    fn flesh_at(&self, i: usize) -> f32 {
        self.flesh.get(i).copied().unwrap_or(1.0)
    }
}

/// Lumpy noise with two sizes of lumps, `per_m` and twice as many of them a metre.
fn noise(p: [f32; 3], per_m: f32, seed: u32) -> f32 {
    fbm_3d(p[0] * per_m, p[1] * per_m, p[2] * per_m, 2, seed)
}

/// Whether there is still skin at `p`, 0 or 1 with a narrow edge between, where flesh covers a share
/// `flesh` of the skeleton: it goes in ragged patches.
fn skin_left(p: [f32; 3], flesh: f32, seed: u32) -> f32 {
    if flesh <= 0.0 || flesh >= 1.0 {
        return flesh.clamp(0.0, 1.0);
    }
    /// Patches per metre, how far they shift the edge, and how narrow it is.
    const PATCHES_PER_M: f32 = 260.0;
    const RAGGED: f32 = 0.4;
    const EDGE: [f32; 2] = [0.44, 0.56];
    let patches = noise(p, PATCHES_PER_M, seed ^ 0xde_ad);
    smoothstep(EDGE[0], EDGE[1], flesh + RAGGED * patches.clamp(-1.0, 1.0))
}

/// Distance from `p` to a tapering capsule, and the place along it.
fn capsule(p: [f32; 3], a: ([f32; 3], f32), b: ([f32; 3], f32)) -> (f32, f32) {
    let ab = sub(b.0, a.0);
    let t = (dot(sub(p, a.0), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    let q = add(a.0, scale3(ab, t));
    (length(sub(p, q)) - lerp(a.1, b.1, t), t)
}

/// Distance from `p` to a triangle as thick as twice the radii at its corners.
fn plate(p: [f32; 3], t: &[([f32; 3], f32); 3]) -> f32 {
    let [a, b, c] = [t[0].0, t[1].0, t[2].0];
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d00, d01, d11) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
    let (d20, d21) = (dot(ap, ab), dot(ap, ac));
    let det = d00 * d11 - d01 * d01;
    if det > 1e-16 {
        let v = (d11 * d20 - d01 * d21) / det;
        let w = (d00 * d21 - d01 * d20) / det;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            let q = add(a, add(scale3(ab, v), scale3(ac, w)));
            let r = t[0].1 * (1.0 - v - w) + t[1].1 * v + t[2].1 * w;
            return length(sub(p, q)) - r;
        }
    }
    capsule(p, t[0], t[1])
        .0
        .min(capsule(p, t[1], t[2]).0)
        .min(capsule(p, t[2], t[0]).0)
}

pub(crate) struct Grid {
    cell: f32,
    lo: [f32; 3],
    n: [usize; 3],
    d: Vec<f32>,
}

impl Grid {
    fn id(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.n[0] * (j + self.n[1] * k)
    }

    fn at(&self, i: usize, j: usize, k: usize) -> [f32; 3] {
        let cell = self.cell;
        [
            self.lo[0] + i as f32 * cell,
            self.lo[1] + j as f32 * cell,
            self.lo[2] + k as f32 * cell,
        ]
    }

    /// Trilinear distance; far away outside the grid.
    pub(crate) fn sample(&self, p: [f32; 3]) -> f32 {
        let q: [f32; 3] = std::array::from_fn(|a| (p[a] - self.lo[a]) / self.cell);
        if (0..3).any(|a| q[a] < 0.0 || q[a] >= (self.n[a] - 1) as f32) {
            return 1.0;
        }
        let i: [usize; 3] = std::array::from_fn(|a| q[a] as usize);
        let f: [f32; 3] = std::array::from_fn(|a| q[a] - i[a] as f32);
        let mut s = 0.0;
        for c in 0..8 {
            let o = [c & 1, (c >> 1) & 1, c >> 2];
            let w: f32 = (0..3)
                .map(|a| if o[a] == 1 { f[a] } else { 1.0 - f[a] })
                .product();
            s += w * self.d[self.id(i[0] + o[0], i[1] + o[1], i[2] + o[2])];
        }
        s
    }

    /// How much light gets to `p` on the skin, 1 = all: less where the rock or the colony stands in front of
    /// it. `looks` are distances along the normal `n` (m) with the shade that something so near gives.
    pub(crate) fn open_to(
        &self,
        rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
        p: [f32; 3],
        n: [f32; 3],
        looks: &[(f32, f32)],
    ) -> f32 {
        /// Even in a cleft, some light comes from the sides.
        const SHADE: f32 = 0.8;
        let mut open = 1.0_f32;
        for &(step, weight) in looks {
            let q = add(p, scale3(n, step));
            let free = self.sample(q).min(rock(q)).min(step) / step;
            open -= weight * (1.0 - free.max(0.0)) * SHADE;
        }
        open
    }

    pub(crate) fn normal(&self, p: [f32; 3]) -> [f32; 3] {
        /// Step to either side, in cells.
        const STEP: f32 = 0.75;
        let e = STEP * self.cell;
        normalize(std::array::from_fn(|a| {
            let (mut u, mut v) = (p, p);
            u[a] += e;
            v[a] -= e;
            self.sample(u) - self.sample(v)
        }))
    }
}

/// The body as distances on a grid.
pub(crate) fn distance_grid(shape: &ColonyShape, rock: &(dyn Fn([f32; 3]) -> f32 + Sync)) -> Grid {
    let reach = shape.base[0] + body::PAD_M;
    let mut lo: [f32; 3] = std::array::from_fn(|a| shape.anchor[a] - reach);
    let mut hi: [f32; 3] = std::array::from_fn(|a| shape.anchor[a] + reach);
    let plates = shape.sheet.iter().flatten().filter(|_| !shape.look.spokes);
    for (q, r) in shape.stems.iter().flat_map(|s| &s.nodes).chain(plates) {
        for a in 0..3 {
            lo[a] = lo[a].min(q[a] - r - body::PAD_M);
            hi[a] = hi[a].max(q[a] + r + body::PAD_M);
        }
    }
    let look = &shape.look;
    let space: f32 = (0..3).map(|a| hi[a] - lo[a]).product();
    let cell = look.cell.max((space / MOST_CELLS).cbrt());
    let melt = look.melt;
    let n = std::array::from_fn(|a| ((hi[a] - lo[a]) / cell).ceil() as usize + 2);
    let mut grid = Grid {
        cell,
        lo,
        n,
        d: vec![],
    };

    // Segments by the slices they reach, so slices can be filled side by side
    let far = (body::MELTS * melt).max(body::CELLS * cell);
    // A tip thinner than the grid would be lost
    let thin = body::THINNEST * cell;
    let drawn = if shape.sheet.is_empty() || !look.spokes {
        &shape.stems[..]
    } else {
        &shape.stems[..1]
    };
    let boxes: Vec<([f32; 3], [f32; 3])> = drawn
        .iter()
        .map(|s| {
            let mut b = ([f32::MAX; 3], [f32::MIN; 3]);
            for (q, r) in &s.nodes {
                for a in 0..3 {
                    b.0[a] = b.0[a].min(q[a] - r - far);
                    b.1[a] = b.1[a].max(q[a] + r + far);
                }
            }
            b
        })
        .collect();
    let slices: Vec<Vec<f32>> = (0..n[2])
        .into_par_iter()
        .map(|k| {
            // Branches: the nearest piece of each, then all of them melted together
            let mut sum = vec![0.0_f32; n[0] * n[1]];
            let mut near = vec![f32::MAX; n[0] * n[1]];
            let z = lo[2] + k as f32 * cell;
            let range = |a: usize, lo_a: f32, hi_a: f32| {
                let i0 = ((lo_a - lo[a]) / cell).floor().max(0.0) as usize;
                let i1 = (((hi_a - lo[a]) / cell).ceil() as usize).min(n[a] - 1);
                i0..=i1
            };
            for (s, b) in drawn.iter().zip(&boxes) {
                if z < b.0[2] || z > b.1[2] {
                    continue;
                }
                let (xs, ys) = (range(0, b.0[0], b.1[0]), range(1, b.0[1], b.1[1]));
                for w in s.nodes.windows(2) {
                    let w = [w[0], w[1]].map(|(q, r)| (q, r.max(thin)));
                    let r = w[0].1.max(w[1].1) + far;
                    if z < w[0].0[2].min(w[1].0[2]) - r || z > w[0].0[2].max(w[1].0[2]) + r {
                        continue;
                    }
                    let lo_x = w[0].0[0].min(w[1].0[0]) - r;
                    let hi_x = w[0].0[0].max(w[1].0[0]) + r;
                    let lo_y = w[0].0[1].min(w[1].0[1]) - r;
                    let hi_y = w[0].0[1].max(w[1].0[1]) + r;
                    for j in range(1, lo_y, hi_y) {
                        for i in range(0, lo_x, hi_x) {
                            let p = [lo[0] + i as f32 * cell, lo[1] + j as f32 * cell, z];
                            let q = &mut near[i + n[0] * j];
                            *q = q.min(capsule(p, w[0], w[1]).0);
                        }
                    }
                }
                for j in ys {
                    for i in xs.clone() {
                        let q = &mut near[i + n[0] * j];
                        if *q < f32::MAX {
                            sum[i + n[0] * j] += (-*q / melt).exp();
                            *q = f32::MAX;
                        }
                    }
                }
            }
            // The plates, as one body
            for t in &shape.sheet {
                let t = t.map(|(q, r)| (q, r.max(thin)));
                let reach = t[0].1.max(t[1].1).max(t[2].1) + far;
                let side = |a: usize| {
                    let v = t.map(|c| c.0[a]);
                    (
                        v[0].min(v[1]).min(v[2]) - reach,
                        v[0].max(v[1]).max(v[2]) + reach,
                    )
                };
                let (z0, z1) = side(2);
                if z < z0 || z > z1 {
                    continue;
                }
                let ((x0, x1), (y0, y1)) = (side(0), side(1));
                for j in range(1, y0, y1) {
                    for i in range(0, x0, x1) {
                        let p = [lo[0] + i as f32 * cell, lo[1] + j as f32 * cell, z];
                        let q = &mut near[i + n[0] * j];
                        *q = q.min(plate(p, &t));
                    }
                }
            }
            if !shape.sheet.is_empty() {
                for (s, q) in sum.iter_mut().zip(&near) {
                    if *q < f32::MAX {
                        *s += (-*q / melt).exp();
                    }
                }
            }
            (0..n[0] * n[1])
                .map(|c| {
                    let p = [
                        lo[0] + (c % n[0]) as f32 * cell,
                        lo[1] + (c / n[0]) as f32 * cell,
                        z,
                    ];
                    // The crust: thinner and ragged towards its edge
                    let out = length(sub(p, shape.anchor));
                    let edge = shape.base[0]
                        * (1.0 + body::RAGGED * noise(p, body::EDGE_PER_M, shape.seed));
                    let mut e = sum[c];
                    if out < edge + far {
                        let thick = shape.base[1] * (1.0 - 0.5 * smoothstep(0.5 * edge, edge, out));
                        let crust = (rock(p) - thick).max(out - edge);
                        e += (-crust / melt).exp();
                    }
                    let mut d = if e > (-far / melt).exp() {
                        -melt * e.ln()
                    } else {
                        far
                    };
                    // Each point belongs to the tube whose axis is nearest, so that the ends of two
                    // tubes side by side meet without a step
                    let mut cup: Option<(f32, f32, f32)> = None;
                    for (rim, way, r) in &shape.cups {
                        let q = sub(p, *rim);
                        if dot(q, q) < (cup::REACH * r).powi(2) {
                            let h = dot(q, *way);
                            let aside = length(sub(q, scale3(*way, h)));
                            if cup.is_none_or(|c| aside < c.1) {
                                cup = Some((h, aside, *r));
                            }
                        }
                    }
                    if let Some((h, aside, r)) = cup {
                        if shape.covered {
                            d = d.max(h + cup::COVERED * r);
                        } else {
                            let bowl =
                                cup::BOWL * r - (aside.powi(2) + (cup::SHALLOW * h).powi(2)).sqrt();
                            d = d.max(h).max(bowl);
                        }
                    }
                    // Living skeleton is never quite round
                    let lumps = noise(p, body::LUMPS_PER_M, shape.seed ^ 0x31);
                    d - look.lumps * lumps
                })
                .collect()
        })
        .collect();
    grid.d = slices.concat();
    grid
}

/// One vertex per cell that the surface passes through (its number in each cell, and where it is).
pub(crate) fn crossings(grid: &Grid) -> (Vec<u32>, Vec<[f32; 3]>) {
    let n = grid.n;
    let mut vertex = vec![u32::MAX; grid.d.len()];
    let mut points: Vec<[f32; 3]> = Vec::new();
    for k in 0..n[2] - 1 {
        for j in 0..n[1] - 1 {
            for i in 0..n[0] - 1 {
                let corner: [f32; 8] = std::array::from_fn(|c| {
                    grid.d[grid.id(i + (c & 1), j + ((c >> 1) & 1), k + (c >> 2))]
                });
                let inside = corner.iter().filter(|d| **d < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut at, mut cuts) = ([0.0_f32; 3], 0.0);
                for c in 0..8_usize {
                    for a in 0..3 {
                        let o = c | (1 << a);
                        if o == c || (corner[c] < 0.0) == (corner[o] < 0.0) {
                            continue;
                        }
                        let t = corner[c] / (corner[c] - corner[o]);
                        let mut q = [(c & 1) as f32, ((c >> 1) & 1) as f32, (c >> 2) as f32];
                        q[a] += t;
                        at = add(at, q);
                        cuts += 1.0;
                    }
                }
                let o = grid.at(i, j, k);
                vertex[grid.id(i, j, k)] = points.len() as u32;
                points.push(add(o, scale3(at, grid.cell / cuts)));
            }
        }
    }
    (vertex, points)
}

/// Triangles between the vertices of [`crossings`], which `mesh` holds.
pub(crate) fn join(grid: &Grid, vertex: &[u32], mesh: &mut ProcMesh) {
    let n = grid.n;
    for k in 1..n[2] - 1 {
        for j in 1..n[1] - 1 {
            for i in 1..n[0] - 1 {
                let here = grid.d[grid.id(i, j, k)] < 0.0;
                for a in 0..3 {
                    let step = [(1, 0, 0), (0, 1, 0), (0, 0, 1)][a];
                    if here == (grid.d[grid.id(i + step.0, j + step.1, k + step.2)] < 0.0) {
                        continue;
                    }
                    let ring = match a {
                        0 => [(0, 1, 1), (0, 0, 1), (0, 0, 0), (0, 1, 0)],
                        1 => [(1, 0, 1), (0, 0, 1), (0, 0, 0), (1, 0, 0)],
                        _ => [(1, 1, 0), (0, 1, 0), (0, 0, 0), (1, 0, 0)],
                    };
                    let v = ring.map(|(x, y, z)| vertex[grid.id(i - x, j - y, k - z)]);
                    if v.contains(&u32::MAX) {
                        continue;
                    }
                    mesh.push_tri_oriented(v[0], v[1], v[2]);
                    mesh.push_tri_oriented(v[0], v[2], v[3]);
                }
            }
        }
    }
}

/// Surface of the colony, red where skin covers it, and where its polyps sit. `rock` is the distance to the rock (m).
pub fn colony_mesh(
    shape: &ColonyShape,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
) -> (ProcMesh, Vec<Polyp>) {
    let grid = distance_grid(shape, rock);
    let (vertex, points) = crossings(&grid);

    // Which way is up the branch, and how far the nearest growing tip is
    let mut near: HashMap<[i32; 3], Vec<(usize, usize)>> = HashMap::new();
    let widest = shape.stems.iter().flat_map(|s| &s.nodes).map(|n| n.1);
    let reach = widest.fold(skin::NEAR_M, |a, r| f32::max(a, skin::NEAR_R * r));
    let bin = |p: [f32; 3]| p.map(|v| (v / reach).floor() as i32);
    for (s, stem) in shape.stems.iter().enumerate() {
        for (i, (q, _)) in stem.nodes.iter().enumerate() {
            near.entry(bin(*q)).or_default().push((s, i));
        }
    }
    let lengths: Vec<Vec<f32>> = shape
        .stems
        .iter()
        .map(|s| {
            // From the tip back
            let mut l = vec![0.0; s.nodes.len()];
            for i in (0..s.nodes.len() - 1).rev() {
                l[i] = l[i + 1] + length(sub(s.nodes[i].0, s.nodes[i + 1].0));
            }
            l
        })
        .collect();
    // Flesh on the crust lives as long as that at the foot of the colony
    let foot = shape.stems.first().map_or(1.0, |s| s.flesh_at(0));
    let place = |p: [f32; 3]| -> (f32, [f32; 3], f32) {
        let b = bin(p);
        let mut best = (f32::MAX, 0.0, [0.0, 1.0, 0.0], foot);
        for c in 0..27 {
            let key = [b[0] + c % 3 - 1, b[1] + (c / 3) % 3 - 1, b[2] + c / 9 - 1];
            for &(s, i) in near.get(&key).into_iter().flatten() {
                let stem = &shape.stems[s];
                let i = i.min(stem.nodes.len() - 2);
                let (a, z) = (stem.nodes[i], stem.nodes[i + 1]);
                let (d, t) = capsule(p, a, z);
                if d < best.0 {
                    let back = lerp(lengths[s][i], lengths[s][i + 1], t);
                    let tip = if stem.growing {
                        (1.0 - back / shape.look.tip_zone).max(0.0)
                    } else {
                        0.0
                    };
                    let flesh = lerp(stem.flesh_at(i), stem.flesh_at(i + 1), t);
                    best = (d, tip, normalize(sub(z.0, a.0)), flesh);
                }
            }
        }
        let mut flesh = best.3;
        if flesh != foot {
            let crust = 1.0 - smoothstep(skin::CRUST_M, skin::OFF_CRUST_M, rock(p));
            flesh = lerp(flesh, foot, crust);
        }
        (best.1, best.2, skin_left(p, flesh, shape.seed))
    };
    let shade = |p: [f32; 3], n: [f32; 3]| -> f32 {
        grid.open_to(rock, p, n, &skin::OPEN_AT)
            .clamp(skin::DARKEST, 1.0)
    };
    let mut mesh = ProcMesh::default();
    type Channels = ([f32; 3], [f32; 2], [f32; 2], f32);
    let channels: Vec<Channels> = points
        .par_iter()
        .map(|p| {
            let n = grid.normal(*p);
            let (tip, _, skin) = place(*p);
            let crust = 1.0 - smoothstep(skin::CRUST_M, skin::OFF_CRUST_M, rock(*p));
            let c = p.map(|v| (v / skin::SPECKLE_M).floor() as i32);
            let random = hash_f32(hash3(c[0], c[1], c[2], shape.seed));
            (
                n,
                [tip * (1.0 - crust), shade(*p, n)],
                [crust, random],
                skin,
            )
        })
        .collect();
    for (p, (n, uv, uv2, skin)) in points.iter().zip(&channels) {
        mesh.push_vertex(*p, *n, *uv, *uv2, [*skin, 1.0, 1.0, 1.0]);
    }
    join(&grid, &vertex, &mut mesh);
    if shape.look.polyp_gap <= 0.0 {
        return (mesh, vec![]);
    }
    let mut seats = Seats::new(shape.look.polyp_gap);
    if shape.look.dome {
        settle_dome(shape, &grid, rock, &mut seats);
        return (mesh, seats.polyps);
    }
    if let Some(tube) = &shape.look.tube {
        settle_leaders(shape, tube, rock, &mut seats);
    }
    if shape.look.rows {
        settle_rows(shape, &grid, &place, rock, &mut seats);
    }
    settle_polyps(shape, &grid, &mesh, &place, rock, &mut seats);
    if let Some(tube) = &shape.look.tube {
        for p in seats.polyps.iter_mut().filter(|p| !p.leads) {
            // Low and upright on the crust
            let up = smoothstep(skin::LOW_M[0], skin::LOW_M[1], rock(p.pos));
            stand_in_tube(p, tube, up, shape.look.calice);
        }
    }
    (mesh, seats.polyps)
}

/// Polyps that have a place, none closer to another than a gap.
pub(crate) struct Seats {
    pub gap: f32,
    taken: HashMap<[i32; 3], Vec<[f32; 3]>>,
    pub polyps: Vec<Polyp>,
}

impl Seats {
    pub fn new(gap: f32) -> Self {
        Self {
            gap,
            taken: HashMap::new(),
            polyps: Vec::new(),
        }
    }

    fn bin(&self, p: [f32; 3]) -> [i32; 3] {
        p.map(|v| (v / self.gap).floor() as i32)
    }

    pub fn free(&self, p: [f32; 3]) -> bool {
        let key = self.bin(p);
        (0..27).all(|c| {
            let k = [
                key[0] + c % 3 - 1,
                key[1] + (c / 3) % 3 - 1,
                key[2] + c / 9 - 1,
            ];
            let near = self.taken.get(&k).into_iter().flatten();
            near.into_iter().all(|q| length(sub(*q, p)) >= self.gap)
        })
    }

    pub fn take(&mut self, polyp: Polyp) {
        let key = self.bin(polyp.pos);
        self.taken.entry(key).or_default().push(polyp.pos);
        self.polyps.push(polyp);
    }
}

/// `v` without its part along the unit vector `n`, of length one.
fn along_surface(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    normalize(add(sub(v, scale3(n, dot(v, n))), [1e-6, 0.0, 0.0]))
}

/// The polyp that leads each branch, on its very tip.
fn settle_leaders(
    shape: &ColonyShape,
    tube: &Tube,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    seats: &mut Seats,
) {
    let mut rng = SplitMix64::new(shape.seed as u64 ^ 0x1e_ad);
    for stem in &shape.stems {
        let n = stem.nodes.len();
        let (end, r) = stem.nodes[n - 1];
        let way = normalize(sub(end, stem.nodes[n.saturating_sub(3)].0));
        let p = add(end, scale3(way, r + tube.leader_long * tube.leader));
        if rock(p) < seat::CLEAR_M || !seats.free(p) {
            continue;
        }
        seats.take(Polyp {
            pos: p,
            normal: way,
            up: along_surface(not_along(way), way),
            tip: if stem.growing { 1.0 } else { seat::OLD_TIP },
            light: 1.0,
            random: rng.next_f32(),
            flesh: skin_left(p, stem.flesh_at(n - 1), shape.seed),
            leads: true,
        });
    }
}

/// Lift a polyp off the skin to the mouth of its tube, which leans towards the end of the branch.
/// `up` is 0 on the crust and 1 on a branch.
fn stand_in_tube(p: &mut Polyp, tube: &Tube, up: f32, calice: f32) {
    // Young ones near the tip are still short
    /// Length on the crust against that on a branch, how much shorter it is at the very tip, and from what
    /// share of the usual length and over how much they differ at random (by eye).
    const ON_CRUST: f32 = 0.35;
    const YOUNG: f32 = 0.45;
    const LONG: [f32; 2] = [0.75, 0.5];
    /// How much they differ in their lean (rad).
    const LEANS: f32 = 0.3;
    let grown = 1.0 - YOUNG * p.tip;
    let long = tube.long * lerp(ON_CRUST, 1.0, up) * grown * (LONG[0] + LONG[1] * p.random);
    let (sin, cos) = (up * tube.lean + LEANS * (p.random - 0.5)).sin_cos();
    let way = add(scale3(p.normal, cos), scale3(p.up, sin));
    p.up = sub(scale3(p.up, cos), scale3(p.normal, sin));
    p.normal = way;
    p.pos = add(p.pos, scale3(way, long * calice));
}

/// Polyps in rows along the branches, those of neighbouring rows side by side.
fn settle_rows(
    shape: &ColonyShape,
    grid: &Grid,
    place: &dyn Fn([f32; 3]) -> (f32, [f32; 3], f32),
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    seats: &mut Seats,
) {
    let pitch = rows::PITCH * seats.gap;
    let mut rng = SplitMix64::new(shape.seed as u64 ^ 0x51_7e);
    for stem in &shape.stems {
        let axis = |i: usize| normalize(sub(stem.nodes[i + 1].0, stem.nodes[i].0));
        let widest = stem.nodes.iter().map(|n| n.1).fold(0.0, f32::max);
        let rows = ((TAU * widest / (rows::ASIDE * seats.gap)).round() as usize)
            .clamp(rows::RANGE[0], rows::RANGE[1]);
        // A frame that is carried along without twisting
        let first = axis(0);
        let mut side = along_surface(not_along(first), first);
        let mut next = 0.5 * pitch;
        for i in 0..stem.nodes.len() - 1 {
            let (a, b) = (stem.nodes[i], stem.nodes[i + 1]);
            let long = length(sub(b.0, a.0));
            let w = axis(i);
            side = along_surface(side, w);
            let up = cross(w, side);
            while next < long {
                let t = next / long;
                let mid = add(a.0, scale3(sub(b.0, a.0), t));
                for row in 0..rows {
                    let angle = TAU * row as f32 / rows as f32;
                    let out = add(scale3(side, angle.cos()), scale3(up, angle.sin()));
                    // Onto the skin
                    let mut r = lerp(a.1, b.1, t);
                    for _ in 0..4 {
                        r -= grid
                            .sample(add(mid, scale3(out, r)))
                            .clamp(-rows::STEP_M, rows::STEP_M);
                    }
                    let p = add(mid, scale3(out, r));
                    // Not where another branch covers it, or on a bare point
                    if r > widest + rows::STEP_M || !seats.free(p) || rock(p) < seat::CLEAR_M {
                        continue;
                    }
                    let n = grid.normal(p);
                    let (tip, _, skin) = place(p);
                    if dot(n, out) < rows::FACES {
                        continue;
                    }
                    seats.take(Polyp {
                        pos: p,
                        normal: n,
                        up: along_surface(w, n),
                        tip,
                        light: 1.0,
                        random: rng.next_f32(),
                        flesh: skin,
                        leads: false,
                    });
                }
                next += pitch;
            }
            next -= long;
        }
    }
}

/// Polyps on a dome, each on a ray of its own: as the dome grows they move apart, and new ones come up
/// in the gaps.
fn settle_dome(
    shape: &ColonyShape,
    grid: &Grid,
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    seats: &mut Seats,
) {
    let centre = shape.stems[0].nodes[0].0;
    let ends = shape.stems.iter().flat_map(|s| &s.nodes);
    let far = ends.map(|(q, r)| length(sub(*q, centre)) + r);
    let far = far.fold(0.0, f32::max) + body::PAD_M;
    let tries = (dome::TRIES * 2.0 * TAU * (far / seats.gap).powi(2)) as i32;
    for i in 0..tries {
        let own = |k: i32| hash_f32(hash3(i, k, 11, shape.seed));
        let y = 2.0 * own(0) - 1.0;
        let (s, c) = (TAU * own(1)).sin_cos();
        let flat = (1.0 - y * y).sqrt();
        let out = [flat * c, y, flat * s];
        let at = |r: f32| add(centre, scale3(out, r));
        // From outside in to the skin
        let mut r = far;
        while r > 0.0 && grid.sample(at(r)) > 0.0 {
            r -= 0.5 * grid.cell;
        }
        r += grid.sample(at(r));
        let p = at(r);
        if r < dome::LEAST_M || rock(p) < dome::CLEAR_M || !seats.free(p) {
            continue;
        }
        let n = grid.normal(p);
        if dot(n, out) < dome::FACES {
            continue;
        }
        // Lumps turn the skin more than the polyps on it
        let n = normalize(add(n, out));
        seats.take(Polyp {
            leads: false,
            pos: p,
            normal: n,
            up: along_surface([0.0, 1.0, 0.0], n),
            tip: 0.0,
            light: 1.0,
            random: own(2),
            flesh: 1.0,
        });
    }
}

/// Polyps thrown on the surface at random, kept where no other is too close: all over, on the
/// upper face of plates, or, where there are rows, only on the crust.
fn settle_polyps(
    shape: &ColonyShape,
    grid: &Grid,
    mesh: &ProcMesh,
    place: &dyn Fn([f32; 3]) -> (f32, [f32; 3], f32),
    rock: &(dyn Fn([f32; 3]) -> f32 + Sync),
    seats: &mut Seats,
) {
    let mut rng = SplitMix64::new(shape.seed as u64 ^ 0x90_1b);
    let mut tris: Vec<&[u32]> = mesh.indices.chunks(3).collect();
    for i in (1..tris.len()).rev() {
        tris.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
    for t in tris.iter().chain(tris.iter()).chain(tris.iter()) {
        let (mut u, mut v) = (rng.next_f32(), rng.next_f32());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        let p = add(a, add(scale3(sub(b, a), u), scale3(sub(c, a), v)));
        if !seats.free(p)
            || rock(p) < seat::CLEAR_M
            || shape.look.rows && rock(p) > skin::OFF_CRUST_M
        {
            continue;
        }
        let n = grid.normal(p);
        if !shape.sheet.is_empty() && n[1] < seat::UPPER_FACE && rock(p) > skin::OFF_CRUST_M {
            continue;
        }
        let (tip, along, skin) = place(p);
        // None on the growing rim of a plate
        if !shape.sheet.is_empty() && tip > seat::RIM {
            continue;
        }
        seats.take(Polyp {
            pos: p,
            normal: n,
            up: along_surface(along, n),
            tip,
            light: mesh.uvs[t[0] as usize][1],
            random: rng.next_f32(),
            flesh: skin,
            leads: false,
        });
    }
}

/// The tube drawn with a polyp goes on into the skin: its length against what stands out, and the radius of its
/// foot, that of the leading one apart, in radii of the mouth.
const TUBE_BELOW: f32 = 1.3;
const TUBE_FOOT: f32 = 1.18;
const LEADER_FOOT: f32 = 0.88;

/// Stony corals of these families have twelve tentacles, six long ones and six short ones in turn.
const TENTACLES: usize = 12;
/// Their length in radii of the calice, and how far they lean out at the root (rad; less in a tube).
const LONG_ONE: f32 = 1.45;
const SHORT_ONE: f32 = 1.15;
const LONG_LEANS: f32 = 0.55;
const SHORT_LEANS: f32 = 0.85;
const TUBE_LEANS: f32 = 0.45;

/// One polyp, its calice 1 unit in radius, looking along +Y with the hood towards -Z. `detail`:
/// 3 = tentacles round and tapering, 2 = needles, 1 = blades, for a view from afar, 0 = the same with fewer rings.
pub fn polyp_mesh(look: &Look, detail: usize) -> ProcMesh {
    let tube = look
        .tube
        .map(|t| [t.long * TUBE_BELOW, t.lip, t.flare, TUBE_FOOT]);
    polyp_in(look, tube, detail)
}

/// The polyp on the tip of a branch, for a species that has one: in an even, round tube.
pub fn leader_mesh(look: &Look, detail: usize) -> Option<ProcMesh> {
    let long = look.tube?.leader_long;
    Some(polyp_in(look, Some([long, 0.0, 1.0, LEADER_FOOT]), detail))
}

/// `tube`: length, lip, flare and radius at the foot of the tube below the mouth.
fn polyp_in(look: &Look, tube: Option<[f32; 4]>, detail: usize) -> ProcMesh {
    let mut m = ProcMesh::default();
    let sides = [4, 5, 8, 12][detail];
    // Rim and hood, then down to the disc
    let ring = |m: &mut ProcMesh, r: f32, y: f32, hood: f32, tilt: f32, part: f32, s: f32| {
        let base = m.vertex_count() as u32;
        for i in 0..sides {
            let a = TAU * i as f32 / sides as f32;
            let (x, z) = (a.cos(), a.sin());
            // The hood rises on one side,
            // that of the branch's tip; the lip of a tube on the other
            let h = if tube.is_some() {
                hood * (0.5 + 0.5 * z).powi(2)
            } else {
                look.hood * hood * (0.5 - 0.5 * z).powi(2)
            };
            let n = normalize([tilt * x, 1.0 - tilt.abs(), tilt * z]);
            m.push_vertex(
                [r * x, y + h, r * z],
                n,
                [part, s],
                [i as f32 / sides as f32, 0.0],
                [1.0; 4],
            );
        }
        base
    };
    // From the foot over the rim to the mouth disc, drawn by eye: radius and height (radii of the calice),
    // height of the hood, tilt of the skin, part and place along it
    let mut rows = if let Some([long, lip, flare, foot]) = tube {
        vec![
            // Its foot is sunk into the skin
            ring(&mut m, foot, -long - 0.9, 0.0, 0.9, 0.0, 0.0),
            ring(&mut m, 1.0, -0.4 * long, 0.3 * lip, 0.9, 0.0, 0.5),
            ring(&mut m, flare, 0.0, lip, 0.5, 0.0, 0.95),
            ring(&mut m, 0.76 * flare, -0.02, lip, -0.3, 0.0, 1.0),
            ring(&mut m, 0.70, -0.55, 0.3 * lip, -0.8, 1.0, 0.0),
            ring(&mut m, 0.30, -0.35, 0.0, 0.1, 1.0, 0.7),
        ]
    } else {
        vec![
            ring(&mut m, 1.45, -0.12, 0.0, 0.5, 0.0, 0.0),
            ring(&mut m, 1.12, 0.12, 0.42, 0.35, 0.0, 0.6),
            ring(&mut m, 0.92, 0.10, 0.38, -0.4, 0.0, 1.0),
            ring(&mut m, 0.80, -0.06, 0.0, -0.5, 1.0, 0.0),
            ring(&mut m, 0.30, 0.10, 0.0, 0.1, 1.0, 0.7),
        ]
    };
    if detail == 0 {
        // Without the inner ring of the disc, and the one that least changes the outline
        rows.pop();
        rows.remove(if tube.is_some() { 1 } else { 2 });
    }
    let inner = rows[rows.len() - 1];
    // The mouth and the roots of the tentacles lie down in a tube
    let down = if tube.is_some() { -0.45 } else { 0.0 };

    for w in rows.windows(2) {
        for i in 0..sides {
            let j = (i + 1) % sides;
            let q = |r: u32, i: usize| r + i as u32;
            m.push_tri_oriented(q(w[0], i), q(w[1], i), q(w[1], j));
            m.push_tri_oriented(q(w[0], i), q(w[1], j), q(w[0], j));
        }
    }
    let mouth = m.push_vertex(
        [0.0, 0.05 + down, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0],
        [0.0, 0.0],
        [1.0; 4],
    );
    for i in 0..sides {
        m.push_tri_oriented(inner + i as u32, inner + ((i + 1) % sides) as u32, mouth);
    }

    // The tentacles, blunt with a knob of stinging cells
    let reach = if tube.is_some() { 0.45 } else { 0.62 };
    let (around, along) = [(2, 1), (2, 1), (3, 2), (5, 5)][detail];
    for t in 0..TENTACLES as i32 {
        let a = TAU * (t as f32 + 0.5) / TENTACLES as f32;
        let r = hash_f32(hash3(t, 3, 7, 11));
        let long = look.tentacles * if t % 2 == 0 { LONG_ONE } else { SHORT_ONE } * (0.9 + 0.2 * r);
        let lean = if t % 2 == 0 { LONG_LEANS } else { SHORT_LEANS };
        let lean = if tube.is_some() {
            TUBE_LEANS * lean
        } else {
            lean
        };
        let out = [a.cos(), 0.0, a.sin()];
        let side = [-a.sin(), 0.0, a.cos()];
        let base = m.vertex_count() as u32;
        for s in 0..=along {
            let v = s as f32 / along as f32;
            // Up and outwards, curving over
            let bend = lean + 0.55 * v;
            let dir = normalize(add(scale3(out, bend.sin()), [0.0, bend.cos(), 0.0]));
            let root = add(scale3(out, reach), [0.0, down, 0.0]);
            let c = add(root, scale3(dir, long * v));
            // Radius: it tapers, and swells to the knob
            let w = 0.17 * (1.0 - 0.45 * v) + 0.045 * smoothstep(0.80, 0.92, v);
            let w = if s == along { 0.35 * w } else { w };
            let up = cross(side, dir);
            for k in 0..around {
                let b = TAU * k as f32 / around as f32;
                let n = normalize(add(scale3(side, b.cos()), scale3(up, b.sin())));
                m.push_vertex(add(c, scale3(n, w)), n, [2.0, v], [a / TAU, r], [1.0; 4]);
            }
        }
        // A blade has one face, the rest are closed round
        let faces = if around == 2 { 1 } else { around };
        for s in 0..along {
            for k in 0..faces {
                let k1 = (k + 1) % around;
                let q = |s: usize, k: usize| base + (s * around + k) as u32;
                m.push_tri_oriented(q(s, k), q(s + 1, k), q(s + 1, k1));
                m.push_tri_oriented(q(s, k), q(s + 1, k1), q(s, k1));
            }
        }
        let c = m.vertex_count() as u32 - around as u32;
        for k in 1..around as u32 - 1 {
            m.push_tri_oriented(c, c + k, c + k + 1);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fork() -> ColonyShape {
        let stem = |a: [f32; 3], b: [f32; 3], growing| Stem {
            nodes: (0..=6)
                .map(|i| {
                    let t = i as f32 / 6.0;
                    (add(a, scale3(sub(b, a), t)), 0.0035)
                })
                .collect(),
            growing,
            flesh: vec![],
        };
        ColonyShape {
            look: STYLOPHORA,
            sheet: vec![],
            cups: vec![],
            covered: false,
            seed: 5,
            stems: vec![
                stem([0.1, 0.099, 0.1], [0.1, 0.115, 0.1], false),
                stem([0.1, 0.115, 0.1], [0.108, 0.128, 0.1], true),
                stem([0.1, 0.115, 0.1], [0.092, 0.128, 0.1], true),
            ],
            anchor: [0.1, 0.1, 0.1],
            base: [0.009, 0.002],
        }
    }

    #[test]
    fn a_colony_is_one_closed_skin_set_with_polyps() {
        let (m, polyps) = colony_mesh(&fork(), &|p| p[1] - 0.1);
        m.validate().unwrap();
        // Every edge joins two triangles
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in m.indices.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        assert!(edges.values().all(|n| n % 2 == 0));
        let (lo, hi) = m.bounds();
        assert!(hi[1] > 0.130 && hi[1] < 0.133, "{hi:?}");
        assert!(lo[1] < 0.1, "{lo:?}");
        // ~11 cm^2 with ~40 polyps on each
        assert!((250..700).contains(&polyps.len()), "{}", polyps.len());
        for (i, a) in polyps.iter().enumerate() {
            assert!(dot(a.normal, a.up).abs() < 1e-2);
            for b in &polyps[..i] {
                assert!(length(sub(a.pos, b.pos)) > STYLOPHORA.polyp_gap - 1e-6);
            }
        }
        assert!(m.uvs.iter().any(|u| u[0] > 0.9));
    }

    #[test]
    fn acropora_has_a_leader_on_every_tip_and_tubes_that_lean_towards_it() {
        let mut shape = fork();
        shape.look = STAGHORN;
        for (_, r) in shape.stems.iter_mut().flat_map(|s| &mut s.nodes) {
            *r = 0.0025;
        }
        let (m, polyps) = colony_mesh(&shape, &|p| p[1] - 0.1);
        m.validate().unwrap();
        for stem in &shape.stems[1..] {
            let (end, _) = *stem.nodes.last().unwrap();
            let way = normalize(sub(end, stem.nodes[0].0));
            let leader = polyps
                .iter()
                .find(|p| p.leads && length(sub(p.pos, end)) < 0.006)
                .expect("a leader");
            assert!(dot(leader.normal, way) > 0.95);
            // Halfway up the branch, clear of the fork
            let side: Vec<_> = polyps
                .iter()
                .filter(|p| !p.leads && length(sub(p.pos, stem.nodes[4].0)) < 0.006)
                .collect();
            assert!(side.len() > 5, "{}", side.len());
            for p in side {
                let along = dot(p.normal, way);
                assert!((0.2..0.95).contains(&along), "{along}");
            }
        }
        for detail in 0..4 {
            polyp_mesh(&STAGHORN, detail).validate().unwrap();
            leader_mesh(&STAGHORN, detail).unwrap().validate().unwrap();
        }
        assert!(leader_mesh(&STYLOPHORA, 0).is_none());
    }

    #[test]
    fn needle_branches_carry_polyps_in_rows() {
        let mut shape = fork();
        shape.look = SERIATOPORA;
        for (_, r) in shape.stems.iter_mut().flat_map(|s| &mut s.nodes) {
            *r = 0.0020;
        }
        let (m, polyps) = colony_mesh(&shape, &|p| p[1] - 0.1);
        m.validate().unwrap();
        // On the free middle of a branch most have another right behind them in their row
        let on: Vec<&Polyp> = polyps.iter().filter(|p| p.pos[1] > 0.119).collect();
        assert!(on.len() > 60, "{}", on.len());
        let follows = |a: &&&Polyp| {
            on.iter().any(|b| {
                let d = sub(b.pos, a.pos);
                (0.0011..0.0018).contains(&length(d)) && dot(normalize(d), a.up) > 0.97
            })
        };
        let rows = on.iter().filter(follows).count();
        assert!(rows * 10 > on.len() * 7, "{rows} of {}", on.len());
    }

    #[test]
    fn a_plate_has_two_faces_and_polyps_on_the_upper_one() {
        let mut shape = fork();
        shape.look = MONTIPORA;
        shape.stems.iter_mut().for_each(|s| s.growing = false);
        let at = |x: f32, z: f32| ([0.1 + x, 0.112, 0.1 + z], 0.0010);
        shape.sheet = vec![
            [at(0.0, -0.02), at(0.0, 0.02), at(0.03, 0.02)],
            [at(0.0, -0.02), at(0.03, 0.02), at(0.03, -0.02)],
        ];
        // Its spokes, which tell how large the colony is
        for z in [-0.02, 0.02] {
            shape.stems.push(Stem {
                nodes: vec![at(0.0, z), at(0.03, z)],
                growing: false,
                flesh: vec![],
            });
        }
        let (m, polyps) = colony_mesh(&shape, &|p| p[1] - 0.1);
        m.validate().unwrap();
        let on: Vec<&Polyp> = polyps.iter().filter(|p| p.pos[0] > 0.112).collect();
        assert!(on.len() > 100, "{}", on.len());
        assert!(on.iter().all(|p| p.pos[1] > 0.1115));
        let (lo, hi) = m.bounds();
        assert!(hi[0] > 0.1300 && lo[1] < 0.1, "{lo:?} {hi:?}");
    }

    #[test]
    fn only_calices_stay_where_the_flesh_is_gone() {
        let mut shape = fork();
        let whole = colony_mesh(&shape, &|p| p[1]).1.len();
        // The first stem has lost its lower half
        shape.stems[0].flesh = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let (dead, alive) = (shape.stems[0].nodes[2].0, shape.stems[0].nodes[6].0);
        let (mesh, polyps) = colony_mesh(&shape, &|p| p[1]);
        assert_eq!(polyps.len(), whole);
        let living = polyps.iter().filter(|p| p.flesh > 0.5).count();
        assert!(living < whole && living > whole / 3);
        let near = |p: &[f32; 3], q: [f32; 3]| length(sub(*p, q)) < 0.005;
        assert!(polyps.iter().any(|p| near(&p.pos, dead)));
        let bare = |p: &&Polyp| near(&p.pos, dead);
        assert!(polyps.iter().filter(bare).all(|p| p.flesh < 0.5));
        let skin = |q: [f32; 3]| {
            let on = mesh.positions.iter().zip(&mesh.colors);
            let on: Vec<f32> = on.filter(|(p, _)| near(p, q)).map(|(_, c)| c[0]).collect();
            assert!(!on.is_empty());
            on.iter().sum::<f32>() / on.len() as f32
        };
        assert!(skin(dead) < 0.05 && skin(alive) > 0.95);
    }

    #[test]
    fn polyps_are_valid_and_the_far_one_is_light() {
        for (detail, most) in [(0, 55), (1, 110), (2, 300), (3, 800)] {
            let m = polyp_mesh(&STYLOPHORA, detail);
            m.validate().unwrap();
            assert!(m.indices.len() / 3 < most, "{}", m.indices.len() / 3);
        }
    }
}
