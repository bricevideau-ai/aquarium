//! Relief of reef rock that is finer than the simulated surface: what boring animals, waves and broken coral leave.
//!
//! Reef rock is a heap of coral fragments baked together. Between knobs it is chipped and scalloped with crisp edges,
//! riddled with the round tunnels of date mussels, worms and sponges, and eaten into hollows. How much there is of each
//! changes from one part of a rock to the next. All sizes are in metres; the surface stays within a few millimetres of
//! the simulated one, so that what crawls on that still sits on the rock.

use reef_kernels::sdf_math::{fbm_3d, hash3, hash_f32, hash_u32};

/// Detail comes no further out than this, nor does it cut deeper than [`DEEPEST_M`] (m).
pub(crate) const PROUD_M: f32 = 0.003;
pub(crate) const DEEPEST_M: f32 = 0.0075;

/// Where a rock is craggy and where it is riddled: noise of this size (m), from none at the first value to all at the
/// second, and the share that is there everywhere.
mod region {
    pub const CELL_M: f32 = 0.032;
    pub const OCTAVES: u32 = 2;
    pub const CRAGGY: ([f32; 2], f32, u32) = ([-0.35, 0.30], 0.35, 0x11);
    pub const RIDDLED: ([f32; 2], f32, u32) = ([-0.20, 0.35], 0.12, 0x29);
}

/// Places are shifted by noise of this size, this far (m), so that no form is regular.
mod bend {
    pub const CELL_M: f32 = 0.009;
    pub const OCTAVES: u32 = 2;
    pub const FAR_M: f32 = 0.0032;
    pub const SALTS: [u32; 3] = [0x31, 0x32, 0x33];
}

/// Broken faces: in each cell the surface leans its own way, with a crack where two meet.
mod chips {
    /// Size of the cells, large and small, and what they weigh.
    pub const SIZES: [(f32, f32, u32); 2] = [(0.0125, 1.0, 0x51), (0.0052, 0.50, 0x52)];
    /// How steep a face leans, and how far it stands out or in at most (m).
    pub const LEAN: f32 = 0.50;
    pub const MOST_M: f32 = 0.0026;
    /// Depth of the cracks (m), and how wide they are in cells.
    pub const CRACK_M: f32 = 0.0011;
    pub const CRACK_WIDE: f32 = 0.13;
}

/// Scallops with sharp crests between them: depth of the deepest (m).
mod scallops {
    pub const CELL_M: f32 = 0.0072;
    pub const SALT: u32 = 0x61;
    pub const WIDE: f32 = 0.85;
    pub const DEEP_M: f32 = 0.0024;
}

/// Fine roughness.
mod rough {
    pub const CELL_M: f32 = 0.0026;
    pub const OCTAVES: u32 = 2;
    pub const SALT: u32 = 0x77;
    pub const HIGH_M: f32 = 0.0006;
}

/// Irregular hollows where noise is higher than `FROM`: how much deeper for each unit of noise (in cells).
mod hollows {
    pub const CELL_M: f32 = 0.0125;
    pub const OCTAVES: u32 = 3;
    pub const SALT: u32 = 0xca;
    pub const FROM: f32 = 0.30;
    pub const STEEP: f32 = 0.9;
    pub const DEEP_M: f32 = 0.0062;
}

/// Short tunnels: one in some of the cells of noise.
struct Tunnels {
    cell_m: f32,
    salt: u32,
    /// The share of the cells that have one where the rock is riddled.
    share: f32,
    /// Radius of the narrowest, and how much wider they can be (m).
    radius_m: f32,
    wider_m: f32,
    /// Half their length, in radii.
    long: f32,
}

const TUNNELS: [Tunnels; 2] = [
    // Date mussels, boring sponges and large worms
    Tunnels {
        cell_m: 0.0105,
        salt: 0xb0,
        share: 0.75,
        radius_m: 0.0012,
        wider_m: 0.0017,
        long: 1.1,
    },
    // Small worms
    Tunnels {
        cell_m: 0.0055,
        salt: 0x5c,
        share: 0.55,
        radius_m: 0.0007,
        wider_m: 0.0005,
        long: 1.6,
    },
];
/// Chips and scallops cut more than they add. This brings the middle of the surface back to where it was (m).
const EVENED_M: f32 = -0.0009;

/// The nearest of points strewn about, one in each cell.
struct Near {
    /// From it to the place, and how far that is, in cells.
    from: [f32; 3],
    first: f32,
    /// Distance to the second nearest.
    second: f32,
    hash: u32,
}

fn nearest(p: [f32; 3], cell_m: f32, seed: u32) -> Near {
    let p = p.map(|v| v / cell_m);
    let corner = p.map(|v| v.floor() as i32);
    let mut best = Near {
        from: [0.0; 3],
        first: f32::MAX,
        second: f32::MAX,
        hash: 0,
    };
    for k in 0..27 {
        let [cx, cy, cz] = [
            corner[0] + k % 3 - 1,
            corner[1] + k / 3 % 3 - 1,
            corner[2] + k / 9 - 1,
        ];
        let h0 = hash3(cx, cy, cz, seed);
        let h1 = hash_u32(h0 ^ 0x9e37_79b9);
        let h2 = hash_u32(h1 ^ 0x85eb_ca6b);
        let from = [
            p[0] - cx as f32 - hash_f32(h0),
            p[1] - cy as f32 - hash_f32(h1),
            p[2] - cz as f32 - hash_f32(h2),
        ];
        let d = dot(from, from);
        if d < best.first {
            best.second = best.first;
            best.first = d;
            best.from = from;
            best.hash = hash_u32(h2 ^ 0x27d4_eb2f);
        } else if d < best.second {
            best.second = d;
        }
    }
    best.first = best.first.sqrt();
    best.second = best.second.sqrt();
    best
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A direction from the bits of `h`.
fn direction(h: u32) -> [f32; 3] {
    let up = 2.0 * hash_f32(hash_u32(h ^ 0x68bc_21eb)) - 1.0;
    let (s, c) = (std::f32::consts::TAU * hash_f32(hash_u32(h ^ 0x02e5_be93))).sin_cos();
    let flat = (1.0 - up * up).sqrt();
    [flat * c, up, flat * s]
}

fn ramp([from, to]: [f32; 2], v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Signed distance to the rock with its relief, `d` being that of the simulated rock. `k` is how much relief there is
/// (1 = all of it).
pub(crate) fn with_relief(p: [f32; 3], d: f32, seed: u32, k: f32) -> f32 {
    if k <= 0.0 {
        return d;
    }
    let noise = |p: [f32; 3], cell_m: f32, octaves: u32, salt: u32| {
        fbm_3d(
            p[0] / cell_m,
            p[1] / cell_m,
            p[2] / cell_m,
            octaves,
            seed ^ salt,
        )
    };
    let here = |(ramp_over, least, salt): ([f32; 2], f32, u32)| {
        let n = noise(p, region::CELL_M, region::OCTAVES, salt);
        least + (1.0 - least) * ramp(ramp_over, n)
    };
    let craggy = here(region::CRAGGY);
    let riddled = here(region::RIDDLED);
    let q: [f32; 3] = std::array::from_fn(|a| {
        p[a] + bend::FAR_M * noise(p, bend::CELL_M, bend::OCTAVES, bend::SALTS[a])
    });

    let mut moved = EVENED_M;
    for (cell_m, weight, salt) in chips::SIZES {
        let n = nearest(q, cell_m, seed ^ salt);
        let lean = dot(n.from, direction(n.hash)) * cell_m * chips::LEAN;
        let most = chips::MOST_M * weight;
        let whole = ramp([0.0, chips::CRACK_WIDE], n.second - n.first);
        let face = lean.clamp(-most, most) * whole;
        moved += craggy * (face + chips::CRACK_M * weight * (1.0 - whole));
    }
    let n = nearest(q, scallops::CELL_M, seed ^ scallops::SALT);
    let r = (n.first / scallops::WIDE).min(1.0);
    moved +=
        scallops::DEEP_M * (1.0 - r * r) * (0.3 + 0.7 * hash_f32(n.hash)) * (0.35 + 0.65 * riddled);
    moved += rough::HIGH_M * noise(p, rough::CELL_M, rough::OCTAVES, rough::SALT);
    let skin = d + k * moved.max(-PROUD_M);

    // What is cut out of that, no deeper than a layer under the surface: no bubbles inside the rock
    let n = noise(q, hollows::CELL_M, hollows::OCTAVES, hollows::SALT) - hollows::FROM
        + 0.10 * (riddled - 0.5);
    let mut out = skin.max((n * hollows::CELL_M * hollows::STEEP).min(d + k * hollows::DEEP_M));
    for t in &TUNNELS {
        let n = nearest(p, t.cell_m, seed ^ t.salt);
        if hash_f32(n.hash) < t.share * riddled {
            let radius = (t.radius_m + t.wider_m * hash_f32(hash_u32(n.hash))) * k.sqrt();
            let along = direction(n.hash);
            let from = n.from.map(|v| v * t.cell_m);
            let half = t.long * radius;
            let s = dot(from, along).clamp(-half, half);
            let off: [f32; 3] = std::array::from_fn(|a| from[a] - s * along[a]);
            out = out.max((radius - dot(off, off).sqrt()).min(d + k * DEEPEST_M));
        }
    }
    out
}
