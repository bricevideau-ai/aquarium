//! Round and flat organs of jointed animals, drawn ring by ring and hung on bones. Channels as in
//! [`crate::shrimp`].

use crate::proc_mesh::{
    add, cross, grid_indices, lerp, lerp3, normalize, scale3, smoothstep, sub, ProcMesh,
};
use crate::rigid::MOST_BONES;
use std::f32::consts::TAU;

type V3 = [f32; 3];

/// Colour of a vertex that hangs on bone `a`, and on bone `b` with weight `w`.
pub(crate) fn bones(a: usize, b: usize, w: f32) -> [f32; 4] {
    [a as f32 / MOST_BONES, b as f32 / MOST_BONES, w, 1.0]
}

/// Bones that hold a limb at `s` (0..1) of its length, whose `links` follow each other from bone `first` on.
pub(crate) fn chain(first: usize, links: usize, s: f32) -> [f32; 4] {
    let at = (s * links as f32).min(links as f32 - 1e-3);
    let k = at as usize;
    let t = at - k as f32;
    // Half with the neighbour at the ends of the link
    let (other, w) = if t < 0.5 {
        (k.checked_sub(1), 0.5 - t)
    } else {
        (Some(k + 1).filter(|k| *k < links), t - 0.5)
    };
    match other {
        Some(o) => bones(first + k, first + o, w),
        None => bones(first + k, first + k, 0.0),
    }
}

/// One ring of a round organ: centre, radii across and along `up`, second bone's weight.
pub(crate) struct Ring {
    pub at: V3,
    pub r: [f32; 2],
    pub along: f32,
    pub bones: [f32; 4],
}

/// Organ through `rings`, wide across `flat` where its radii differ.
pub(crate) fn organ(m: &mut ProcMesh, rings: &[Ring], sides: usize, part: u32, u: f32, flat: V3) {
    let start = m.vertex_count() as u32;
    let n = rings.len();
    for (i, r) in rings.iter().enumerate() {
        let dir = normalize(sub(
            rings[(i + 1).min(n - 1)].at,
            rings[i.saturating_sub(1)].at,
        ));
        let b = normalize(cross(dir, flat));
        let a = cross(b, dir);
        for k in 0..sides {
            let ang = TAU * k as f32 / sides as f32;
            let (s, c) = ang.sin_cos();
            let p = add(r.at, add(scale3(a, c * r.r[0]), scale3(b, s * r.r[1])));
            let nrm = add(
                scale3(a, c * r.r[1].max(1e-5)),
                scale3(b, s * r.r[0].max(1e-5)),
            );
            m.push_vertex(p, normalize(nrm), [u, c], [part as f32, r.along], r.bones);
        }
    }
    grid_indices(m, start, n, sides, true);
}

/// Limb through `joints`, its segments moved by bones from `first` on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn limb(
    m: &mut ProcMesh,
    joints: &[V3],
    radii: &[f32],
    first: usize,
    part: u32,
    id: f32,
) {
    /// Share of a segment that is joint, and how much thicker that is.
    const JOINT: f32 = 0.12;
    const KNOB: f32 = 0.22;
    let segs = joints.len() - 1;
    let mut rings = Vec::new();
    for k in 0..segs {
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            // Joints are a little thicker than the shafts; the skin at the start of a segment goes half with the
            // one before
            let knob = 1.0 + KNOB * ((1.0 - t / JOINT).max(0.0) + ((t - 0.9) / 0.1).max(0.0));
            let r = lerp(radii[k], radii[k + 1], t) * knob;
            let bend = if k > 0 {
                0.5 * (1.0 - t / JOINT).max(0.0)
            } else {
                0.0
            };
            rings.push(Ring {
                at: lerp3(joints[k], joints[k + 1], t),
                r: [r, r],
                along: (k as f32 + t) / segs as f32,
                bones: bones(first + k, first + k.saturating_sub(1), bend),
            });
        }
    }
    organ(m, &rings, 7, part, id, [0.0, 0.3, 1.0]);
}

/// Oval blade from `at` towards `to`.
pub(crate) fn blade(m: &mut ProcMesh, at: V3, to: V3, wide: f32, flat: V3, bone: usize, part: u32) {
    /// Half its thickness at the base.
    const THICK: f32 = 0.0022;
    let rings: Vec<Ring> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            // Narrow at the base, broad and round at the end
            let w = wide * (0.35 + 0.65 * smoothstep(0.0, 0.45, t)) * (1.0 - t.powi(6)).sqrt();
            Ring {
                at: lerp3(at, to, t),
                r: [w.max(1e-4), THICK * (1.0 - 0.6 * t)],
                along: t,
                bones: bones(bone, bone, 0.0),
            }
        })
        .collect();
    let side = if at[0] + to[0] < 0.0 { -1.0 } else { 1.0 };
    organ(m, &rings, 14, part, side, flat);
}
