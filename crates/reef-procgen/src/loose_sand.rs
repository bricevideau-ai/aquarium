//! Loose sand around animals that dig: the grains under the drawn ones, the solid blocks that stand for a body, and what
//! its feet and spines do to the grains. The viewer lets a physics engine move them (`reef-godot`, `loose_sand.rs`).
//!
//! Lengths are in m, accelerations in multiples of the pull on a grain. Values are by eye unless a source is given.

use crate::proc_mesh::{add, dot, scale3, sub};

type V3 = [f32; 3];

/// A box that stands for a part of an animal: its middle, its own directions (across, up, along) and half its size.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub at: V3,
    pub axes: [V3; 3],
    pub half: V3,
}

impl Block {
    /// `p` as seen from the block: across, up and along.
    fn seen(&self, p: V3) -> V3 {
        let d = sub(p, self.at);
        self.axes.map(|a| dot(d, a))
    }

    /// From the nearest point of its long axis to `q`, across and along; both 0 beside the axis.
    fn off(&self, q: V3) -> [f32; 2] {
        [q[0], q[2] - q[2].clamp(-self.half[2], self.half[2])]
    }
}

/// How far `p` lies outside the nearest block as seen from above (m), below 0 over or under it.
pub fn beside(p: V3, blocks: &[Block]) -> f32 {
    blocks.iter().fold(f32::MAX, |least, b| {
        let [x, z] = b.off(b.seen(p));
        least.min(x.hypot(z) - b.half[0])
    })
}

/// Whether `p` is inside a block or closer to it than `skin`.
pub fn inside(p: V3, skin: f32, blocks: &[Block]) -> bool {
    let within = |b: &Block| {
        let q = b.seen(p);
        (0..3).all(|k| q[k].abs() < b.half[k] + skin)
    };
    blocks.iter().any(within)
}

/// What an animal does to the sand at the moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    Rests,
    /// It goes down: the feet carry the grains under it to the sides, the spines lift those beside it onto its back.
    /// *Archaster typicus* sinks where it lies, pushing sand aside with its tube feet.
    Digs,
    /// It is down, and the spines go on.
    Covers,
    /// It comes up, and sheds what lies on its back.
    Sheds,
}

/// Acceleration that the nearest part of the animal gives a grain at `p`.
pub fn carried(p: V3, blocks: &[Block], work: Work) -> V3 {
    /// Grains this far out are within reach of the feet, of the spines, and of a back that shakes them off (m).
    const FEET_M: f32 = 0.002;
    const SPINES_M: f32 = 0.012;
    const BACK_M: f32 = 0.001;
    /// How hard each carries outwards, and how hard upwards: the spines first lift a grain beside the body, then drop
    /// it on the back. The feet are strong, as they have to clear the way.
    const FEET: [f32; 2] = [6.0, 1.8];
    const LIFTS: [f32; 2] = [-0.3, 3.0];
    const DROPS: [f32; 2] = [-5.0, 1.5];
    const SHAKES: [f32; 2] = [1.5, 0.45];
    /// Once it is down, the spines work so much more gently.
    const GENTLY: f32 = 0.5;
    /// Grains so far over its back are dropped (m).
    const OVER_M: f32 = 0.001;
    /// Nearer to the middle line than this share of the width the spines have let go.
    const LETS_GO: f32 = 0.8;
    const NOTHING: V3 = [0.0; 3];
    if work == Work::Rests {
        return NOTHING;
    }
    let near = |b: &Block| {
        let q = b.seen(p);
        let [x, z] = b.off(q);
        (x.hypot(z) - b.half[0], q[1], [x, z])
    };
    let all = blocks.iter().map(|b| (b, near(b)));
    let Some((b, (gap, up, [x, z]))) = all.min_by(|a, b| a.1 .0.total_cmp(&b.1 .0)) else {
        return NOTHING;
    };
    let far = x.hypot(z).max(1e-6);
    let out = add(scale3(b.axes[0], x / far), scale3(b.axes[2], z / far));
    let hard = if work == Work::Covers { GENTLY } else { 1.0 };
    let push = |[outwards, up]: [f32; 2]| add(scale3(out, hard * outwards), [0.0, hard * up, 0.0]);
    let above = up > 0.0;
    let flicks = matches!(work, Work::Digs | Work::Covers) && above && gap < SPINES_M;
    if flicks && up > b.half[1] + OVER_M {
        if far > LETS_GO * b.half[0] {
            return push(DROPS);
        }
    } else if flicks && gap > -BACK_M {
        return push(LIFTS);
    } else if work == Work::Digs && !above && gap < FEET_M {
        return push(FEET);
    } else if work == Work::Sheds && above && gap < BACK_M {
        return push(SHAKES);
    }
    NOTHING
}

/// Grains that fill the sand under the drawn ones lie in a lattice of cells this wide and high.
pub const CELL_M: f32 = 0.0060;
pub const LAYER_M: f32 = 0.0041;
/// The middle of the first layer lies this deep: just under the grains on top.
pub const FIRST_M: f32 = 0.0031;

/// So many layers are drawn in the whole tank: one sees no deeper between the grains on top.
pub const SEEN_LAYERS: i32 = 2;

/// How many layers reach `deep`.
pub fn layers(deep: f32) -> i32 {
    ((deep - FIRST_M) / LAYER_M).ceil().max(0.0) as i32 + 1
}

/// The grain of a cell: its place across the tank and its depth, half its size, and a turn about the vertical.
#[derive(Clone, Copy, Debug)]
pub struct Filler {
    pub x: f32,
    pub z: f32,
    pub depth: f32,
    pub half: V3,
    pub yaw: f32,
    /// Random numbers for its colour (0..1).
    pub looks: [f32; 2],
}

/// Grain of the cell `at` (across, layer, along). The same cell has the same grain every time.
pub fn filler(at: [i32; 3]) -> Filler {
    /// Smallest one against the largest that fits, and how far it is off the middle (share of the free room).
    const LEAST: f32 = 0.80;
    let r = |k: i32| unit(at, k);
    let size = |k: i32| LEAST + (1.0 - LEAST) * r(k);
    let half = [
        0.5 * CELL_M * size(0),
        0.5 * LAYER_M * size(1),
        0.5 * CELL_M * size(2),
    ];
    // Each row is moved along itself, and rows cross those of the next layer: no straight gap to look into.
    let (row, along) = if at[1] % 2 == 0 {
        (at[2], 0)
    } else {
        (at[0], 2)
    };
    let mut shift = [0.0; 3];
    shift[along] = unit([row, at[1], 0], 6);
    Filler {
        x: (at[0] as f32 + 0.5 + shift[0]) * CELL_M,
        z: (at[2] as f32 + 0.5 + shift[2]) * CELL_M,
        depth: FIRST_M + at[1] as f32 * LAYER_M,
        half,
        yaw: r(3) * std::f32::consts::TAU,
        looks: [r(4), r(5)],
    }
}

/// Half the size of a grain of half the height `high`, by two random numbers: longer than wide, and flat.
pub fn shape(high: f32, r: [f32; 2]) -> V3 {
    [high * (1.6 + 0.6 * r[0]), high, high * (1.2 + 0.5 * r[1])]
}

/// Random number 0..1 of a cell.
fn unit(at: [i32; 3], k: i32) -> f32 {
    let mut h = 0x9e37_79b9_u32;
    for v in [at[0], at[1], at[2], k] {
        h = (h ^ v as u32).wrapping_mul(0x0100_0193);
        h ^= h >> 15;
        h = h.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 13;
    }
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Corners of the solid shape of a grain with half the size `half`: the drawn grains are worn boulders that stay within
/// their ellipsoid.
pub fn hull(half: V3) -> Vec<V3> {
    const CORNERS: usize = 18;
    /// Mean radius of a drawn grain against its ellipsoid (`grain_radius` in `coral_pebble.gdshader`).
    const FILLS: f32 = 0.88;
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    let corner = |k: usize| {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / CORNERS as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * k as f32;
        let p = [r * a.cos(), y, r * a.sin()];
        std::array::from_fn(|i| p[i] * half[i] * FILLS)
    };
    (0..CORNERS).map(corner).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARM: Block = Block {
        at: [0.0; 3],
        axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        half: [0.004, 0.002, 0.015],
    };

    #[test]
    fn a_digging_animal_empties_the_sand_below_and_covers_its_back() {
        let push = |p| carried(p, &[ARM], Work::Digs);
        assert!(push([0.003, -0.003, 0.0])[0] > 0.0);
        assert!(push([-0.003, -0.003, 0.0])[0] < 0.0);
        assert!(push([0.008, 0.004, 0.0])[0] < 0.0);
        assert!(push([0.008, 0.002, 0.0])[1] > 1.0);
        assert!(push([0.0, 0.004, 0.021])[2] < 0.0);
        let below = [0.003, -0.003, 0.0];
        assert_eq!(carried(below, &[ARM], Work::Covers), [0.0; 3]);
        assert_eq!(push([0.03, 0.003, 0.0]), [0.0; 3]);
        assert!(carried([0.003, 0.003, 0.0], &[ARM], Work::Sheds)[0] > 0.0);
        assert_eq!(carried([0.003, 0.003, 0.0], &[ARM], Work::Rests), [0.0; 3]);
    }

    #[test]
    fn distances_to_a_block() {
        assert!((beside([0.010, 0.5, 0.0], &[ARM]) - 0.006).abs() < 1e-6);
        assert!(beside([0.0; 3], &[ARM]) < 0.0);
        assert!(inside([0.0, 0.0, 0.014], 0.0, &[ARM]));
        assert!(!inside([0.0, 0.004, 0.0], 0.001, &[ARM]));
    }

    #[test]
    fn fillers_do_not_overlap() {
        let all: Vec<_> = (0..4)
            .flat_map(|k| (-4..4).flat_map(move |i| (-4..4).map(move |j| filler([i, k, j]))))
            .collect();
        for (n, a) in all.iter().enumerate() {
            for b in &all[n + 1..] {
                let level = (a.x - b.x).hypot(a.z - b.z);
                let apart = (a.depth - b.depth).abs();
                let clear = level >= 0.999 * CELL_M || apart >= 0.999 * LAYER_M;
                assert!(clear, "{a:?} {b:?}");
            }
        }
        assert_eq!(layers(0.0), 1);
        assert!(FIRST_M + (layers(0.012) - 1) as f32 * LAYER_M >= 0.012);
    }
}
