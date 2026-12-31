//! Rigid motions of the bones that move the meshes of animals.

use crate::proc_mesh::{add, mat_mul, mat_vec, scale3, sub};

type V3 = [f32; 3];
pub(crate) type M3 = [[f32; 3]; 3];

/// Bones are numbered in a colour of the mesh, whose parts go up to this.
pub(crate) const MOST_BONES: f32 = 255.0;

/// Time at which the clock of an animal starts (s, up to 11 minutes), so that no two move in step.
pub(crate) fn own_time(seed: u32) -> f32 {
    /// Knuth's multiplier (2^32 over the golden ratio, a prime): neighbouring seeds land far apart.
    const SPREAD: u32 = 2_654_435_761;
    const S_PER_STEP: f32 = 0.01;
    (seed.wrapping_mul(SPREAD) >> 16) as f32 * S_PER_STEP
}

/// Rigid motion of one bone: `x -> turn * (length * x) + shift`.
#[derive(Clone, Copy)]
pub(crate) struct Bone {
    pub turn: M3,
    pub shift: V3,
}

impl Bone {
    pub fn at(&self, x: V3, len: f32) -> V3 {
        add(mat_vec(self.turn, scale3(x, len)), self.shift)
    }

    /// This bone turned by `r` about its rest point `joint`.
    pub fn bent(&self, r: M3, joint: V3, len: f32) -> Bone {
        let held = sub(joint, mat_vec(r, joint));
        Bone {
            turn: mat_mul(self.turn, r),
            shift: self.at(held, len),
        }
    }

    pub fn unpacked(b: &[f32; 8]) -> Bone {
        let [x, y, z, w, ..] = *b;
        let row = |a: V3| a.map(|v| 2.0 * v);
        let [mut r0, mut r1, mut r2] = [
            row([-y * y - z * z, x * y - z * w, x * z + y * w]),
            row([x * y + z * w, -x * x - z * z, y * z - x * w]),
            row([x * z - y * w, y * z + x * w, -x * x - y * y]),
        ];
        (r0[0], r1[1], r2[2]) = (r0[0] + 1.0, r1[1] + 1.0, r2[2] + 1.0);
        Bone {
            turn: [r0, r1, r2],
            shift: [b[4], b[5], b[6]],
        }
    }

    /// Quaternion (x, y, z, w) and shift.
    pub fn packed(&self) -> [f32; 8] {
        let q = quat(self.turn);
        let s = self.shift;
        [q[0], q[1], q[2], q[3], s[0], s[1], s[2], 0.0]
    }
}

fn quat(m: M3) -> [f32; 4] {
    let t = [m[0][0], m[1][1], m[2][2]];
    let w = 1.0 + t[0] + t[1] + t[2];
    let q = if w > 1.0 {
        [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1], w]
    } else if t[0] >= t[1] && t[0] >= t[2] {
        let x = 1.0 + t[0] - t[1] - t[2];
        [x, m[0][1] + m[1][0], m[0][2] + m[2][0], m[2][1] - m[1][2]]
    } else if t[1] >= t[2] {
        let y = 1.0 + t[1] - t[0] - t[2];
        [m[0][1] + m[1][0], y, m[1][2] + m[2][1], m[0][2] - m[2][0]]
    } else {
        let z = 1.0 + t[2] - t[0] - t[1];
        [m[0][2] + m[2][0], m[1][2] + m[2][1], z, m[1][0] - m[0][1]]
    };
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    q.map(|v| v / l)
}

pub(crate) fn transpose(m: M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}
