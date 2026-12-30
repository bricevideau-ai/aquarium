//! Whole crawling snails: soft body (foot, head, tentacles, eyes, operculum and, for trochids,
//! the epipodial tentacles along the foot) plus the grown shell carried in a species-typical
//! posture. The tables give each body in metres and each colour in linear RGB, by eye; what is published on
//! these species is in `docs/sources/snails.md`. Snail frame: sole on `y = 0`, `+Y` up, `+Z` forward, metres.

use crate::hermit::hermit_crab;
use crate::proc_mesh::*;
use crate::shell::{
    astraea, cerith, collonista, columbella, ear_shell, grow_shell, nassarius, stomatella, trochus,
    turbo, ShellSpecies,
};
use crate::snail_body::{Anatomy, Seat};
use std::f32::consts::{PI, TAU};

/// Body region codes carried in `uv2.x` for the body shader.
pub mod region {
    pub const SKIN: f32 = 0.0;
    pub const SOLE: f32 = 0.2;
    pub const TENTACLE: f32 = 0.4;
    pub const SIPHON: f32 = 0.5;
    pub const EYE: f32 = 0.6;
    pub const OPERCULUM: f32 = 0.8;
}

/// Colour of eyes (linear RGB).
pub(crate) const EYE_BLACK: [f32; 3] = [0.005, 0.005, 0.006];

/// Body proportions and colours (linear RGB) for a species.
#[derive(Clone, Debug)]
pub struct BodyParams {
    pub foot_length: f32,
    pub foot_width: f32,
    pub foot_height: f32,
    pub skin_dorsal: [f32; 3],
    pub skin_side: [f32; 3],
    pub sole: [f32; 3],
    pub tentacle_length: f32,
    pub tentacle_radius: f32,
    /// Epipodial tentacles per side (trochids), 0 for none.
    pub epipodial: usize,
    /// Their length relative to other trochids.
    pub epipodial_reach: f32,
    /// Fraction of foot height the shell rim sinks into the body.
    pub shell_embed: f32,
    /// Forward offset of the aperture centre relative to the foot centre (m).
    pub shell_z: f32,
    /// Radius of the face around the mouth.
    pub mouth_disc: f32,
}

impl BodyParams {
    /// See [`SnailModel::mouth`]: just ahead of the foot.
    fn mouth(&self) -> [f32; 2] {
        /// Middle of the face ahead of the foot, in radii of the face.
        const AHEAD: f32 = 1.25;
        [
            0.5 * self.foot_length + AHEAD * self.mouth_disc,
            self.mouth_disc,
        ]
    }

    fn head_ahead(&self) -> f32 {
        /// Share of the length of the foot.
        const AHEAD: f32 = 0.39;
        AHEAD * self.foot_length
    }
}

/// How a coiled shell is carried.
#[derive(Clone, Copy, Debug)]
pub struct Posture {
    /// Lean of the apex from upright towards the tail (radians).
    pub lean: f32,
    /// Direction the mouth of the shell is turned to, as far as its axis allows.
    pub mouth_facing: [f32; 3],
    /// Height of its lowest point above the ground, and the middle of its mouth from the middle of
    /// the foot (m).
    pub clearance: f32,
    pub forward: f32,
}

/// *Trochus*: a dark, thick foot hidden under the shell but for its edge, a fringe with a few
/// tentacles, a broad head with a short snout, long tentacles and eyes on stalks.
fn trochus_animal() -> (Anatomy, Posture) {
    let body = Anatomy {
        foot: [0.0235, 0.0145, 0.0042],
        foot_widest: 0.34,
        tail: 1.15,
        foot_horns: 0.0,
        tail_cirri: 0.0,
        head: [0.0, 0.0049, 0.0118],
        head_radius: 0.0021,
        snout: [0.0042, 0.0020, 0.0020],
        mouth_disc: 0.0026,
        tentacle_length: 0.0105,
        tentacle_radius: 0.00044,
        eye_stalk: 0.0016,
        stalked_eyes: true,
        epipodial: 4,
        siphon: [0.0, 0.0],
        operculum_radius: 0.0042,
        skin: [0.030, 0.027, 0.024],
        skin_side: [0.13, 0.125, 0.085],
        sole: [0.66, 0.56, 0.43],
        operculum: [0.20, 0.11, 0.04],
    };
    let posture = Posture {
        lean: 0.24,
        mouth_facing: [0.3, -1.0, 0.5],
        clearance: 0.0024,
        forward: 0.0015,
    };
    (body, posture)
}

/// *Cerithium*: a short foot, a wide and very long snout that sweeps the sand, thin tentacles with
/// the eyes low on them, blotched green-brown skin.
fn cerith_animal() -> (Anatomy, Posture) {
    let body = Anatomy {
        foot: [0.0115, 0.0078, 0.0024],
        foot_widest: 0.25,
        tail: 1.0,
        foot_horns: 0.0004,
        tail_cirri: 0.0,
        head: [0.0, 0.0030, 0.0062],
        head_radius: 0.00135,
        snout: [0.0046, 0.00115, 0.00105],
        mouth_disc: 0.0012,
        tentacle_length: 0.0062,
        tentacle_radius: 0.00026,
        eye_stalk: 0.0011,
        stalked_eyes: false,
        epipodial: 0,
        siphon: [0.0022, 0.00065],
        operculum_radius: 0.0019,
        skin: [0.075, 0.075, 0.045],
        skin_side: [0.20, 0.18, 0.12],
        sole: [0.42, 0.38, 0.30],
        operculum: [0.16, 0.09, 0.035],
    };
    let posture = Posture {
        lean: 1.36,
        mouth_facing: [0.15, -1.0, 0.2],
        clearance: 0.0012,
        forward: 0.0008,
    };
    (body, posture)
}

/// Dove snail: a narrow rose-red foot, a long siphon, thin tentacles; head and siphon olive yellow
/// with dark specks.
fn columbella_animal() -> (Anatomy, Posture) {
    let body = Anatomy {
        foot: [0.0135, 0.0046, 0.0019],
        foot_widest: 0.20,
        tail: 1.3,
        foot_horns: 0.0004,
        tail_cirri: 0.0,
        head: [0.0, 0.0024, 0.0068],
        head_radius: 0.00085,
        snout: [0.0011, 0.00070, 0.00055],
        mouth_disc: 0.0,
        tentacle_length: 0.0042,
        tentacle_radius: 0.00020,
        eye_stalk: 0.0011,
        stalked_eyes: false,
        epipodial: 0,
        siphon: [0.0055, 0.00038],
        operculum_radius: 0.0010,
        skin: [0.40, 0.34, 0.12],
        skin_side: [0.50, 0.24, 0.16],
        sole: [0.46, 0.09, 0.09],
        operculum: [0.22, 0.13, 0.05],
    };
    let posture = Posture {
        lean: 1.46,
        mouth_facing: [0.10, -1.0, 0.1],
        clearance: 0.0010,
        forward: 0.0004,
    };
    (body, posture)
}

/// *Collonista*: a pale short foot under a shell as wide as it is long, thin tentacles, and a chalky
/// white lid.
fn collonista_animal() -> (Anatomy, Posture) {
    let body = Anatomy {
        foot: [0.0042, 0.0025, 0.0007],
        foot_widest: 0.32,
        tail: 1.1,
        foot_horns: 0.0,
        tail_cirri: 0.0,
        head: [0.0, 0.0010, 0.0023],
        head_radius: 0.00042,
        snout: [0.0008, 0.00040, 0.00040],
        mouth_disc: 0.0005,
        tentacle_length: 0.0020,
        tentacle_radius: 0.00009,
        eye_stalk: 0.0003,
        stalked_eyes: true,
        epipodial: 3,
        siphon: [0.0, 0.0],
        operculum_radius: 0.0008,
        skin: [0.36, 0.33, 0.24],
        skin_side: [0.46, 0.42, 0.32],
        sole: [0.60, 0.55, 0.45],
        operculum: [0.80, 0.78, 0.72],
    };
    let posture = Posture {
        lean: 0.75,
        mouth_facing: [0.3, -1.0, 0.4],
        clearance: 0.0003,
        forward: 0.0004,
    };
    (body, posture)
}

/// *Lithopoma*: built like *Trochus*, with a shorter, paler foot and a thick lid of lime.
fn astraea_animal() -> (Anatomy, Posture) {
    /// Against *Trochus*.
    const SMALLER: f32 = 0.88;
    let body = Anatomy {
        epipodial: 3,
        operculum_radius: 0.0040,
        skin: [0.075, 0.062, 0.040],
        skin_side: [0.24, 0.21, 0.14],
        sole: [0.62, 0.52, 0.36],
        operculum: [0.72, 0.68, 0.58],
        ..trochus_animal().0.grown(SMALLER)
    };
    let posture = Posture {
        lean: 0.22,
        mouth_facing: [0.3, -1.0, 0.5],
        clearance: 0.0016,
        forward: 0.0025,
    };
    (body, posture)
}

/// *Turbo*: the largest of these, a broad dark foot striped along its sides, long tentacles and a thick round lid
/// of lime.
fn turbo_animal() -> (Anatomy, Posture) {
    /// Against *Trochus*.
    const LARGER: f32 = 1.35;
    let body = Anatomy {
        foot_widest: 0.38,
        operculum_radius: 0.0062,
        skin: [0.022, 0.024, 0.016],
        skin_side: [0.085, 0.085, 0.045],
        sole: [0.58, 0.47, 0.30],
        operculum: [0.40, 0.40, 0.31],
        ..trochus_animal().0.grown(LARGER)
    };
    let posture = Posture {
        lean: 0.75,
        mouth_facing: [0.3, -1.0, 0.4],
        clearance: 0.0024,
        forward: 0.0040,
    };
    (body, posture)
}

/// *Nassarius*: a broad, thin foot with horned front corners and two tails, a long siphon held
/// high, pale skin finely speckled with grey.
fn nassarius_animal() -> (Anatomy, Posture) {
    let body = Anatomy {
        foot: [0.0250, 0.0125, 0.0026],
        foot_widest: 0.16,
        tail: 1.25,
        foot_horns: 0.0016,
        tail_cirri: 0.0028,
        head: [0.0, 0.0034, 0.0098],
        head_radius: 0.0014,
        snout: [0.0016, 0.0011, 0.0009],
        mouth_disc: 0.0,
        tentacle_length: 0.0075,
        tentacle_radius: 0.00034,
        eye_stalk: 0.0022,
        stalked_eyes: false,
        epipodial: 0,
        siphon: [0.0120, 0.00075],
        operculum_radius: 0.0020,
        skin: [0.40, 0.33, 0.22],
        skin_side: [0.58, 0.49, 0.35],
        sole: [0.62, 0.57, 0.47],
        operculum: [0.26, 0.15, 0.06],
    };
    let posture = Posture {
        lean: 1.42,
        mouth_facing: [0.10, -1.0, 0.1],
        clearance: 0.0014,
        forward: 0.0010,
    };
    (body, posture)
}

/// *Stomatella*: a foot far too large for the shell, drawn out into a tail that it can shed, long
/// tentacles, and no operculum.
pub fn stomatella_body() -> BodyParams {
    BodyParams {
        foot_length: 0.0252,
        foot_width: 0.0112,
        foot_height: 0.0035,
        // Mottled olive brown, paler along the edge of the foot
        skin_dorsal: [0.075, 0.055, 0.030],
        skin_side: [0.17, 0.125, 0.075],
        sole: [0.55, 0.47, 0.36],
        tentacle_length: 0.00805,
        tentacle_radius: 0.00035,
        epipodial: 7,
        epipodial_reach: 0.5,
        shell_embed: 0.42,
        shell_z: 0.0014,
        mouth_disc: 0.0013,
    }
}

/// Sweep a circle of varying radius along a polyline; ends close to points.
pub(crate) fn push_tube(
    mesh: &mut ProcMesh,
    path: &[[f32; 3]],
    radii: &[f32],
    col: [f32; 3],
    reg: f32,
    segs: usize,
) {
    let n = path.len();
    let base = mesh.vertex_count() as u32;
    let mut prev_u = [1.0, 0.0, 0.0];
    for i in 0..n {
        let t = if i == 0 {
            sub(path[1], path[0])
        } else if i == n - 1 {
            sub(path[n - 1], path[n - 2])
        } else {
            sub(path[i + 1], path[i - 1])
        };
        let t = normalize(t);
        // Parallel-transport-ish frame
        let mut u = sub(prev_u, scale3(t, dot(prev_u, t)));
        if length(u) < 1e-3 {
            u = cross(t, not_along(t));
        }
        let u = normalize(u);
        prev_u = u;
        let v = cross(t, u);
        for k in 0..segs {
            let a = k as f32 / segs as f32 * TAU;
            let nrm = add(scale3(u, a.cos()), scale3(v, a.sin()));
            let p = add(path[i], scale3(nrm, radii[i]));
            mesh.push_vertex(
                p,
                nrm,
                [k as f32 / segs as f32, i as f32 / (n - 1) as f32],
                [reg, i as f32 / (n - 1) as f32],
                [col[0], col[1], col[2], 1.0],
            );
        }
    }
    grid_indices(mesh, base, n, segs, true);
}

/// `along` is its place on the tentacle that carries it (0 = root).
pub(crate) fn push_ellipsoid(
    mesh: &mut ProcMesh,
    c: [f32; 3],
    r: [f32; 3],
    rot: [[f32; 3]; 3],
    col: [f32; 3],
    reg: f32,
    along: f32,
) {
    let rings = 8;
    let segs = 12;
    let base = mesh.vertex_count() as u32;
    for i in 0..=rings {
        let v = i as f32 / rings as f32 * PI;
        for k in 0..segs {
            let u = k as f32 / segs as f32 * TAU;
            let d = [v.sin() * u.cos(), v.cos(), v.sin() * u.sin()];
            let p = add(c, mat_vec(rot, [d[0] * r[0], d[1] * r[1], d[2] * r[2]]));
            let nrm = normalize(mat_vec(rot, [d[0] / r[0], d[1] / r[1], d[2] / r[2]]));
            mesh.push_vertex(
                p,
                nrm,
                [u / TAU, v / PI],
                [reg, along],
                [col[0], col[1], col[2], 1.0],
            );
        }
    }
    grid_indices(mesh, base, rings + 1, segs, true);
}

/// Half the width of the foot at `t` (0 = tail, 1 = front) against the greatest: how it closes at both ends, times
/// how it tapers to a pointed tail (by eye).
fn foot_width(t: f32) -> [f32; 2] {
    let env = (PI * t).sin().max(0.0);
    [env.powf(0.55), 0.50 + 0.50 * t.powf(0.6)]
}

/// Its height, likewise.
fn foot_height(t: f32) -> f32 {
    (PI * t).sin().max(0.0).powf(0.45) * (0.55 + 0.45 * t)
}

/// The body of a snail in one piece: the muscular foot with head, tentacles, eyes, operculum (and epipodium for
/// trochids).
///
/// Proportions that the numbers in the formulas give are shares of the foot, or of the tentacles, by eye.
pub fn build_body(b: &BodyParams) -> ProcMesh {
    let mut mesh = ProcMesh::default();
    /// Exponent of the cross-section of the foot (1 = an ellipse, less = boxy), and how far the sole bulges
    /// (share of its height).
    const BOXY: f32 = 0.65;
    const SOLE: f32 = 0.06;
    /// Below this sine of the angle around the foot it is sole.
    const SOLE_FROM: f32 = -0.05;
    /// Radius of the snout at its root (share of the width of the foot).
    const SNOUT_R: f32 = 0.14;
    /// Points along a head tentacle and along one of the fringe.
    const TENTACLE_POINTS: usize = 9;
    const FRINGE_POINTS: usize = 6;
    /// Where the fringe starts, over what share of the foot it runs, and the radius of its tentacles against
    /// those of the head.
    const FRINGE_FROM: f32 = 0.22;
    const FRINGE_OVER: f32 = 0.42;
    const FRINGE_R: f32 = 0.38;
    let rows = 40;
    let segs = 28;
    let base = mesh.vertex_count() as u32;
    let half_l = b.foot_length * 0.5;
    let mut top_y = vec![0.0f32; rows + 1];
    let mut pos = Vec::new();
    let mut info = Vec::new();
    for i in 0..=rows {
        let t = i as f32 / rows as f32; // 0 tail .. 1 head
        let z = -half_l + b.foot_length * t;
        let [close, taper] = foot_width(t);
        let (fw, fh) = (close * taper, foot_height(t));
        let hw = b.foot_width * 0.5 * fw;
        let hh = b.foot_height * fh;
        top_y[i] = hh;
        for k in 0..segs {
            let a = k as f32 / segs as f32 * TAU;
            let (s, c) = a.sin_cos();
            // Superelliptic section with a flat sole and a soft creased margin
            let x = hw * c.signum() * c.abs().powf(BOXY);
            let y = if s >= 0.0 {
                hh * s.powf(0.8)
            } else {
                -hh * SOLE * s.abs().powf(0.4)
            };
            let margin = (1.0 - s.abs()).powi(4) * hw * 0.04;
            pos.push([x + c.signum() * margin, y + hh * SOLE, z]);
            info.push((s, t));
        }
    }
    let nrm = grid_normals(&pos, rows + 1, segs, true, 1.0);
    // Ensure outward normals
    let flip = {
        let mut sc = 0.0;
        for (i, p) in pos.iter().enumerate() {
            sc += dot(nrm[i], [p[0], p[1] - b.foot_height * 0.3, 0.0]);
        }
        sc < 0.0
    };
    for (i, p) in pos.iter().enumerate() {
        let n = if flip { scale3(nrm[i], -1.0) } else { nrm[i] };
        let (s, t) = info[i];
        let dorsal = smoothstep(0.1, 0.8, s);
        let col = if s < SOLE_FROM {
            b.sole
        } else {
            lerp3(b.skin_side, b.skin_dorsal, dorsal)
        };
        let reg = if s < SOLE_FROM {
            region::SOLE
        } else {
            region::SKIN
        };
        mesh.push_vertex(
            *p,
            n,
            [t, s * 0.5 + 0.5],
            [reg, dorsal],
            // Light comes through the thin edge of the foot
            [col[0], col[1], col[2], smoothstep(0.05, 0.75, -s)],
        );
    }
    grid_indices(&mut mesh, base, rows + 1, segs, true);

    let head_z = b.head_ahead();
    let head_y = top_y[(rows as f32 * 0.9) as usize] * 0.85;
    // Snout: short stout tube forward and down to the ground, where the face with the mouth is
    let [mouth_z, disc] = b.mouth();
    let snout = [
        [
            0.0,
            head_y + b.foot_height * 0.15,
            head_z - b.foot_length * 0.06,
        ],
        [
            0.0,
            head_y + b.foot_height * 0.18,
            head_z + b.foot_length * 0.04,
        ],
        [
            0.0,
            head_y * 0.75,
            0.5 * (head_z + b.foot_length * 0.04 + mouth_z),
        ],
        [0.0, 0.5 * disc, mouth_z],
    ];
    let sr = b.foot_width * SNOUT_R;
    push_tube(
        &mut mesh,
        &snout,
        &[sr * 1.1, sr, sr * 0.85, 0.7 * disc],
        b.skin_side,
        region::SKIN,
        12,
    );
    push_ellipsoid(
        &mut mesh,
        [0.0, 0.45 * disc, mouth_z],
        [disc, 0.45 * disc, disc],
        rot_y(0.0),
        b.skin_side, // the shader paints the face on its underside
        region::SOLE,
        0.0,
    );
    // Cephalic tentacles with eyes on short stalks at their outer base
    for side in [-1.0f32, 1.0] {
        let root = [
            side * b.foot_width * 0.16,
            head_y + b.foot_height * 0.25,
            head_z,
        ];
        let n = TENTACLE_POINTS;
        let mut path = Vec::new();
        let mut radii = Vec::new();
        for i in 0..n {
            let f = i as f32 / (n - 1) as f32;
            let l = b.tentacle_length * f;
            // Out, forward and gently arched
            path.push([
                root[0] + side * l * 0.55,
                root[1] + l * 0.30 * (1.0 - f) + l * 0.05,
                root[2] + l * 0.80,
            ]);
            radii.push(b.tentacle_radius * (1.0 - 0.8 * f.powf(1.3)));
        }
        push_tube(&mut mesh, &path, &radii, b.skin_side, region::TENTACLE, 8);
        let eye = [
            root[0] + side * b.tentacle_radius * 2.6,
            root[1] + b.tentacle_radius * 1.2,
            root[2] - b.tentacle_radius,
        ];
        push_ellipsoid(
            &mut mesh,
            eye,
            [b.tentacle_radius * 0.55; 3],
            rot_y(0.0),
            EYE_BLACK,
            region::EYE,
            0.0,
        );
    }
    // Epipodial tentacles (trochids): slender filaments along the upper foot margin
    for side in [-1.0f32, 1.0] {
        for k in 0..b.epipodial {
            let f = FRINGE_FROM + FRINGE_OVER * k as f32 / (b.epipodial.max(2) - 1) as f32;
            let idx = (f * rows as f32) as usize;
            let [close, taper] = foot_width(f);
            let hw = b.foot_width * 0.5 * close * taper;
            let z = -half_l + b.foot_length * f;
            let root = [side * hw * 0.92, top_y[idx] * 0.55, z];
            // Of three lengths in turn
            let len = b.epipodial_reach * b.tentacle_length * (0.25 + 0.1 * ((k * 7) % 3) as f32);
            let path: Vec<[f32; 3]> = (0..FRINGE_POINTS)
                .map(|i| {
                    let g = i as f32 / (FRINGE_POINTS - 1) as f32;
                    // Out, then drooping and swept back
                    [
                        root[0] + side * len * g,
                        root[1] - len * 0.35 * g * g,
                        root[2] - len * 0.35 * g,
                    ]
                })
                .collect();
            let radii: Vec<f32> = (0..FRINGE_POINTS)
                .map(|i| {
                    b.tentacle_radius
                        * FRINGE_R
                        * (1.0 - 0.75 * i as f32 / (FRINGE_POINTS - 1) as f32)
                })
                .collect();
            push_tube(&mut mesh, &path, &radii, b.skin_side, region::TENTACLE, 6);
        }
    }
    mesh
}

/// Rotation (row-major) whose columns are `x`, `y`, `x × y`.
fn basis_from(x: [f32; 3], y: [f32; 3]) -> [[f32; 3]; 3] {
    let y = normalize(y);
    let x = normalize(sub(x, scale3(y, dot(x, y))));
    let z = cross(x, y);
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

/// A complete snail: shell and body meshes in the snail frame.
pub struct SnailModel {
    pub shell: ProcMesh,
    pub body: ProcMesh,
    pub species: ShellSpecies,
    pub foot_length: f32,
    /// How far the mouth is ahead of the middle of the foot, and the radius of the face around it (m);
    /// zero if it does not graze.
    pub mouth: [f32; 2],
    /// The same for the roots of its tentacles, from where on the head turns from side to side.
    pub head_ahead: f32,
}

/// Grow the shell of a species and turn it into its posture. Also returns where its mouth is.
pub(crate) fn carry_shell(species: &ShellSpecies, posture: Posture) -> (ProcMesh, Seat) {
    /// The seat holds on to places this far from the middle of the mouth to its far ends, and the canal is this
    /// far from the front of the lip towards the middle.
    const ENDS: f32 = 0.55;
    const CANAL: f32 = 0.12;
    let sm = grow_shell(&species.form);
    let mut shell = sm.mesh;
    // Shell frame: apex at origin, axis +Y toward apex, aperture roughly along +X.
    let apex_dir = normalize([0.0, posture.lean.cos(), -posture.lean.sin()]);
    // Turn the shell about its axis so that the mouth faces where it should.
    let an = sm.aperture_normal;
    let an_perp = normalize(sub(an, scale3([0.0, 1.0, 0.0], an[1])));
    let want = normalize(posture.mouth_facing);
    let want_perp = sub(want, scale3(apex_dir, dot(want, apex_dir)));
    let want_perp = if length(want_perp) > 1e-4 {
        normalize(want_perp)
    } else {
        normalize(cross(apex_dir, [1.0, 0.0, 0.0]))
    };
    // Local frame (an_perp, +Y, an_perp x Y) maps to (want_perp, apex_dir, want_perp x apex_dir)
    let local = basis_from(an_perp, [0.0, 1.0, 0.0]);
    let world = basis_from(want_perp, apex_dir);
    let local_t = [
        [local[0][0], local[1][0], local[2][0]],
        [local[0][1], local[1][1], local[2][1]],
        [local[0][2], local[1][2], local[2][2]],
    ];
    let r = mat_mul(world, local_t);
    shell.transform(r, 1.0, [0.0; 3]);
    let mouth = mat_vec(r, sm.aperture_center);
    let (lo, hi) = shell.bounds();
    let offset = [
        // Sideways between the middle of its mouth and the middle of the shell: over the foot, a little to the
        // right
        -0.45 * mouth[0] - 0.275 * (lo[0] + hi[0]),
        posture.clearance - lo[1],
        posture.forward - mouth[2],
    ];
    let still = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    shell.transform(still, 1.0, offset);

    let mouth = add(mouth, offset);
    let lip: Vec<[f32; 3]> = sm.lip.iter().map(|p| add(mat_vec(r, *p), offset)).collect();
    let near = lip.iter().map(|p| length(sub(*p, mouth)));
    let mouth_radius = near.fold(f32::MAX, f32::min);
    let farthest = |from: [f32; 3]| {
        let off = |p: &[f32; 3]| length(sub(*p, from));
        *lip.iter()
            .max_by(|a, b| off(a).total_cmp(&off(b)))
            .expect("a lip")
    };
    let end = farthest(mouth);
    let mouth_ends = [end, farthest(end)].map(|p| lerp3(mouth, p, ENDS));
    let front = lip.iter().max_by(|a, b| a[2].total_cmp(&b[2]));
    let seat = Seat {
        mouth,
        mouth_radius,
        mouth_ends,
        inward: scale3(mat_vec(r, an), -1.0),
        canal: lerp3(*front.expect("a lip"), mouth, CANAL),
    };
    (shell, seat)
}

fn build_snail(species: ShellSpecies, (body, posture): (Anatomy, Posture)) -> SnailModel {
    let (shell, seat) = carry_shell(&species, posture);
    SnailModel {
        shell,
        body: body.build(&seat),
        species,
        foot_length: body.foot[0],
        mouth: body.mouth(),
        head_ahead: body.head_ahead(),
    }
}

pub fn trochus_snail() -> SnailModel {
    build_snail(trochus(), trochus_animal())
}

pub fn cerith_snail() -> SnailModel {
    build_snail(cerith(), cerith_animal())
}

pub fn columbella_snail() -> SnailModel {
    build_snail(columbella(), columbella_animal())
}

pub fn nassarius_snail() -> SnailModel {
    build_snail(nassarius(), nassarius_animal())
}

pub fn collonista_snail() -> SnailModel {
    build_snail(collonista(), collonista_animal())
}

pub fn astraea_snail() -> SnailModel {
    build_snail(astraea(), astraea_animal())
}

pub fn turbo_snail() -> SnailModel {
    build_snail(turbo(), turbo_animal())
}

/// The ear shell lies flat on the front half of the animal.
pub fn stomatella_snail() -> SnailModel {
    let (species, body) = (stomatella(), stomatella_body());
    let mut shell = ear_shell(species.form.size_m);
    let seat = [
        0.0,
        body.foot_height * (1.0 - body.shell_embed),
        body.shell_z,
    ];
    shell.transform(rot_y(0.0), 1.0, seat);
    SnailModel {
        shell,
        body: build_body(&body),
        species,
        foot_length: body.foot_length,
        mouth: body.mouth(),
        head_ahead: body.head_ahead(),
    }
}

/// All species with a shell or house, in the order of `reef_core::SnailSpecies::ALL`, which goes on with those without.
pub const SNAILS: [fn() -> SnailModel; 9] = [
    trochus_snail,
    cerith_snail,
    stomatella_snail,
    columbella_snail,
    nassarius_snail,
    hermit_crab,
    collonista_snail,
    astraea_snail,
    turbo_snail,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snails_are_valid_and_stand_on_the_sole() {
        for m in SNAILS.map(|build| build()) {
            m.shell.validate().unwrap();
            m.body.validate().unwrap();
            let (lo, _) = m.body.bounds();
            assert!(
                lo[1] > -0.0005,
                "{} body below sole: {}",
                m.species.name,
                lo[1]
            );
            let (slo, shi) = m.shell.bounds();
            assert!(slo[1] > 0.0, "{} shell below sole", m.species.name);
            assert!(shi[1] < 0.04);
        }
    }
}
