//! A small hermit crab in the shell of a snail, after *Calcinus elegans*: near-black legs
//! with bright blue bands, two olive claws, blue eye stalks and orange antennae. Its soft abdomen and the two
//! pairs of tiny legs that hold the shell are hidden inside. Frame as in [`crate::snail`]: ground at
//! `y = 0`, head towards `+Z`, metres.

use std::f32::consts::PI;

use crate::proc_mesh::*;
use crate::shell::{nassarius, ShellSpecies};
use crate::snail::{carry_shell, push_ellipsoid, push_tube, Posture, SnailModel};
use crate::snail_body::Seat;

type V3 = [f32; 3];

// The crab is drawn in millimetres from the middle of the shield, at its real size: (outwards, height above the
// ground, ahead) of each joint of a limb and of the middle of each round part, and their half widths. All of it is
// by eye, after photographs of *Calcinus elegans*. Radii of limbs are in metres.

/// Parts of the body, in `uv2.x` for `hermit_crab.gdshader`; `uv2.y` is the place along a limb
/// (0 = root, 1 = tip).
pub mod part {
    pub const BODY: f32 = 0.0;
    /// Walking legs: front right, front left, rear right, rear left.
    pub const LEG: f32 = 1.0;
    /// Claws: right, left.
    pub const CLAW: f32 = 5.0;
    pub const EYE_STALK: f32 = 7.0;
    pub const EYE: f32 = 8.0;
    pub const ANTENNA: f32 = 9.0;
}

const PLUM: V3 = [0.022, 0.008, 0.014];
const BLUE: V3 = [0.035, 0.30, 0.72];
const PALE_BLUE: V3 = [0.03, 0.14, 0.55];
const ORANGE: V3 = [0.62, 0.11, 0.015];
const OLIVE: V3 = [0.085, 0.080, 0.030];
const DARK: V3 = [0.05, 0.04, 0.03];
const WHITE: V3 = [0.75, 0.74, 0.68];
const BLACK: V3 = [0.005, 0.005, 0.006];

/// A jointed limb through `joints`, `radii` thick at each and a little swollen between them. The
/// band around each joint has the colour `joint`.
fn push_limb(mesh: &mut ProcMesh, joints: &[V3], radii: &[f32], col: V3, joint: V3, part: f32) {
    /// How much thicker a piece is in its middle, and the length of the band at a joint (share of a piece).
    const SWELL: f32 = 0.22;
    const BAND: f32 = 0.17;
    const PER_PIECE: usize = 12;
    const SEGS: usize = 10;
    let pieces = joints.len() - 1;
    let n = pieces * PER_PIECE + 1;
    let (mut path, mut thick, mut cols) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let k = (i / PER_PIECE).min(pieces - 1);
        let f = i as f32 / PER_PIECE as f32 - k as f32;
        path.push(lerp3(joints[k], joints[k + 1], f));
        let end = i == n - 1;
        let swell = 1.0 + SWELL * (PI * f).sin();
        thick.push(if end { 0.1 } else { swell } * lerp(radii[k], radii[k + 1], f));
        // Bands at the joints between two pieces, not at the root and the tip
        let near_start = if k > 0 { 1.0 - f / BAND } else { 0.0 };
        let near_end = if k + 1 < pieces {
            1.0 - (1.0 - f) / BAND
        } else {
            0.0
        };
        cols.push(lerp3(
            col,
            joint,
            smoothstep(0.0, 0.4, near_start.max(near_end)),
        ));
    }
    let base = mesh.vertex_count();
    push_tube(mesh, &path, &thick, col, part, SEGS);
    for (row, c) in cols.iter().enumerate() {
        for k in 0..SEGS {
            mesh.colors[base + row * SEGS + k] = [c[0], c[1], c[2], 1.0];
        }
    }
}

/// The crab in front of the mouth of its shell.
fn build_crab(seat: &Seat) -> ProcMesh {
    const M_PER_MM: f32 = 1e-3;
    /// The shield sits this far outside the mouth of the shell.
    const OUTSIDE_MM: f32 = 1.2;
    /// The last joint of a walking leg is blue from this place on.
    const BLUE_FROM: f32 = 0.88;
    let mut mesh = ProcMesh::default();
    let mm = |p: V3| scale3(p, M_PER_MM);
    // Everything hangs from the middle of the shield, just outside the mouth
    let z0 = seat.mouth[2] * 1e3 + OUTSIDE_MM;
    let at = |p: V3| mm([p[0], p[1], p[2] + z0]);
    let level = rot_x(0.25);
    let turned = |a: f32| mat_mul(rot_y(a), rot_x(0.9));

    // Shield, and the body that reaches back into the shell
    push_ellipsoid(
        &mut mesh,
        at([0.0, 4.4, 0.2]),
        mm([1.9, 1.35, 2.6]),
        level,
        OLIVE,
        part::BODY,
        0.0,
    );
    push_ellipsoid(
        &mut mesh,
        at([0.0, 4.2, -2.6]),
        mm([2.2, 1.9, 3.0]),
        level,
        DARK,
        part::BODY,
        0.0,
    );
    // Mouthparts
    for side in [-1.0_f32, 1.0] {
        let jaw = [
            at([side * 0.5, 3.5, 2.0]),
            at([side * 0.7, 2.6, 2.9]),
            at([side * 0.3, 2.1, 2.5]),
        ];
        push_limb(
            &mut mesh,
            &jaw,
            &[4e-4, 3.5e-4, 2e-4],
            ORANGE,
            ORANGE,
            part::BODY,
        );
    }

    for (k, side) in [1.0_f32, -1.0].into_iter().enumerate() {
        // Walking legs: the front pair reaches forward, the rear pair out to the side
        let front = [
            [1.3, 3.8, 1.0],
            [3.7, 5.6, 3.6],
            [4.9, 4.7, 4.9],
            [6.0, 2.1, 6.2],
            [6.3, 0.05, 7.4],
        ];
        let rear = [
            [1.5, 3.7, -0.3],
            [5.1, 5.6, 0.8],
            [6.7, 4.6, 1.4],
            [8.3, 2.0, 2.0],
            [9.0, 0.05, 2.7],
        ];
        for (pair, joints) in [front, rear].iter().enumerate() {
            let joints = joints.map(|p| at([side * p[0], p[1], p[2]]));
            let id = part::LEG + (2 * pair + k) as f32;
            let radii = [6.0e-4, 5.4e-4, 4.9e-4, 3.8e-4, 1.4e-4];
            let base = mesh.vertex_count();
            push_limb(&mut mesh, &joints, &radii, PLUM, BLUE, id);
            // The last joint ends in blue
            for (c, along) in mesh.colors[base..].iter_mut().zip(&mesh.uv2s[base..]) {
                if along[1] > BLUE_FROM {
                    *c = [BLUE[0], BLUE[1], BLUE[2], 1.0];
                }
            }
        }

        // Claws, held in front of the mouth
        let id = part::CLAW + k as f32;
        let arm = [[0.9, 3.5, 1.8], [2.2, 4.5, 3.9], [2.0, 3.5, 5.3]]
            .map(|p| at([side * p[0], p[1], p[2]]));
        push_limb(&mut mesh, &arm, &[7e-4, 8.5e-4, 7.5e-4], OLIVE, ORANGE, id);
        let palm = at([side * 1.7, 2.6, 6.3]);
        push_ellipsoid(
            &mut mesh,
            palm,
            mm([0.95, 0.85, 1.55]),
            turned(-0.2 * side),
            OLIVE,
            id,
            0.75,
        );
        for (x, y) in [(1.2, 0.25), (1.9, 0.0)] {
            let finger = [
                at([side * 1.65, 2.2, 6.7]),
                at([side * x, 1.5 + y, 7.7]),
                at([side * (0.5 * x + 0.7), 0.8 + y, 8.2]),
            ];
            let base = mesh.vertex_count();
            push_limb(
                &mut mesh,
                &finger,
                &[5.5e-4, 4.5e-4, 1.5e-4],
                OLIVE,
                OLIVE,
                id,
            );
            for (c, along) in mesh.colors[base..].iter_mut().zip(&mut mesh.uv2s[base..]) {
                // White tips, and the end of the limb for the shader
                let w = smoothstep(0.55, 0.85, along[1]);
                let tip = lerp3(OLIVE, WHITE, w);
                *c = [tip[0], tip[1], tip[2], 1.0];
                along[1] = 0.8 + 0.2 * along[1];
            }
        }

        // Eyes on long stalks
        let stalk = [[0.55, 5.1, 2.2], [0.75, 6.0, 3.1], [1.0, 7.1, 4.1]]
            .map(|p| at([side * p[0], p[1], p[2]]));
        push_limb(
            &mut mesh,
            &stalk,
            &[3.3e-4, 3.0e-4, 3.4e-4],
            PALE_BLUE,
            PALE_BLUE,
            part::EYE_STALK,
        );
        push_ellipsoid(
            &mut mesh,
            stalk[2],
            [4.3e-4, 4.3e-4, 4.6e-4],
            rot_x(0.0),
            BLACK,
            part::EYE,
            1.0,
        );

        // Long antennae, and the short feathered pair between the eyes that flicks
        // Out and ahead, rising and then sinking
        let sweep: Vec<V3> = (0..14)
            .map(|i| {
                let f = i as f32 / 13.0;
                at([
                    side * (1.1 + 9.5 * f),
                    4.7 + 4.6 * f - 4.0 * f * f,
                    2.4 + 7.5 * f - 4.5 * f * f,
                ])
            })
            .collect();
        let thin: Vec<f32> = (0..14)
            .map(|i| 2.6e-4 * (1.0 - 0.8 * i as f32 / 13.0))
            .collect();
        push_tube(&mut mesh, &sweep, &thin, ORANGE, part::ANTENNA, 6);
        let short = [[0.25, 5.0, 2.6], [0.35, 6.3, 3.9], [0.55, 6.7, 5.0]]
            .map(|p| at([side * p[0], p[1], p[2]]));
        push_tube(
            &mut mesh,
            &short,
            &[1.5e-4, 1.3e-4, 0.8e-4],
            ORANGE,
            part::ANTENNA,
            6,
        );
    }
    mesh
}

/// A hermit crab at scale 1, in a worn whelk shell 18 mm long.
pub fn hermit_crab() -> SnailModel {
    let mut species: ShellSpecies = nassarius();
    species.form.size_m = 0.018;
    let posture = Posture {
        lean: 1.12,
        lean_right: 0.0,
        mouth_facing: [-0.10, -0.6, 1.0],
        clearance: 0.0010,
        forward: 0.0010,
        hat: false,
    };
    let (shell, seat) = carry_shell(&species, posture);
    SnailModel {
        shell,
        body: build_crab(&seat),
        species,
        foot_length: 0.020,
        mouth: [0.0; 2],
        head_ahead: 0.0,
    }
}
