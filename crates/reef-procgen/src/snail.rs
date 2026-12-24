//! Whole crawling snails: soft body (foot, head, tentacles, eyes, operculum and, for trochids,
//! the epipodial tentacles along the foot) plus the grown shell carried in a species-typical
//! posture. Snail frame: sole on `y = 0`, `+Y` up, `+Z` forward, metres.

use crate::proc_mesh::*;
use crate::shell::{cerith, ear_shell, grow_shell, stomatella, trochus, ShellSpecies};
use std::f32::consts::{PI, TAU};

/// Body region codes carried in `uv2.x` for the body shader.
pub mod region {
    pub const SKIN: f32 = 0.0;
    pub const SOLE: f32 = 0.2;
    pub const TENTACLE: f32 = 0.4;
    pub const EYE: f32 = 0.6;
    pub const OPERCULUM: f32 = 0.8;
}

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
    pub siphon_length: f32,
    pub operculum_radius: f32,
    pub operculum_color: [f32; 3],
    /// Shell posture: apex direction pitch from vertical toward the back (radians).
    pub shell_pitch: f32,
    /// Preferred direction for the aperture normal in the snail frame (the shell is turned
    /// about its axis to face it as closely as possible).
    pub aperture_facing: [f32; 3],
    /// Fraction of foot height the shell rim sinks into the body.
    pub shell_embed: f32,
    /// Forward offset of the aperture centre relative to the foot centre (m).
    pub shell_z: f32,
}

pub fn trochus_body() -> BodyParams {
    BodyParams {
        foot_length: 0.024,
        foot_width: 0.013,
        foot_height: 0.0055,
        // Trochus: foot black on top, mottled grey-green sides, pale cream sole
        skin_dorsal: [0.018, 0.020, 0.018],
        skin_side: [0.07, 0.075, 0.06],
        sole: [0.55, 0.48, 0.36],
        tentacle_length: 0.009,
        tentacle_radius: 0.00055,
        epipodial: 6,
        epipodial_reach: 1.0,
        siphon_length: 0.0,
        operculum_radius: 0.0042,
        operculum_color: [0.20, 0.11, 0.04],
        shell_pitch: 0.22,
        aperture_facing: [0.3, -1.0, 0.5],
        shell_embed: 0.75,
        shell_z: 0.0,
    }
}

pub fn cerith_body() -> BodyParams {
    BodyParams {
        foot_length: 0.017,
        foot_width: 0.0085,
        foot_height: 0.0034,
        // Cerith: speckled grey-brown head-foot, paler sole
        skin_dorsal: [0.10, 0.085, 0.06],
        skin_side: [0.16, 0.14, 0.10],
        sole: [0.42, 0.38, 0.30],
        tentacle_length: 0.0055,
        tentacle_radius: 0.00038,
        epipodial: 0,
        epipodial_reach: 1.0,
        siphon_length: 0.0022,
        operculum_radius: 0.0022,
        operculum_color: [0.16, 0.09, 0.035],
        shell_pitch: 1.36,
        aperture_facing: [0.15, -1.0, 0.2],
        shell_embed: 0.35,
        shell_z: 0.004,
    }
}

/// *Stomatella*: a foot far too large for the shell, drawn out into a tail that it can shed, long
/// tentacles, and no operculum.
pub fn stomatella_body() -> BodyParams {
    BodyParams {
        foot_length: 0.036,
        foot_width: 0.0160,
        foot_height: 0.0050,
        // Mottled olive brown, paler along the edge of the foot
        skin_dorsal: [0.075, 0.055, 0.030],
        skin_side: [0.17, 0.125, 0.075],
        sole: [0.55, 0.47, 0.36],
        tentacle_length: 0.0115,
        tentacle_radius: 0.00050,
        epipodial: 7,
        epipodial_reach: 0.5,
        siphon_length: 0.0,
        operculum_radius: 0.0,
        operculum_color: [0.0; 3],
        shell_pitch: 0.0,
        aperture_facing: [0.0, -1.0, 0.0],
        shell_embed: 0.42,
        shell_z: 0.0020,
    }
}

/// Sweep a circle of varying radius along a polyline; ends close to points.
fn push_tube(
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
            u = if t[1].abs() < 0.9 {
                cross(t, [0.0, 1.0, 0.0])
            } else {
                cross(t, [1.0, 0.0, 0.0])
            };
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

fn push_ellipsoid(
    mesh: &mut ProcMesh,
    c: [f32; 3],
    r: [f32; 3],
    rot: [[f32; 3]; 3],
    col: [f32; 3],
    reg: f32,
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
                [reg, v / PI],
                [col[0], col[1], col[2], 1.0],
            );
        }
    }
    grid_indices(mesh, base, rings + 1, segs, true);
}

/// The muscular foot with head, tentacles, eyes, operculum (and epipodium for trochids).
pub fn build_body(b: &BodyParams) -> ProcMesh {
    let mut mesh = ProcMesh::default();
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
        // Rounded front, tapering pointed tail
        let env = (PI * t).sin().max(0.0);
        let fw = env.powf(0.55) * (0.50 + 0.50 * t.powf(0.6));
        let fh = env.powf(0.45) * (0.55 + 0.45 * t);
        let hw = b.foot_width * 0.5 * fw;
        let hh = b.foot_height * fh;
        top_y[i] = hh;
        for k in 0..segs {
            let a = k as f32 / segs as f32 * TAU;
            let (s, c) = a.sin_cos();
            // Superelliptic section with a flat sole and a soft creased margin
            let e = 0.65;
            let x = hw * c.signum() * c.abs().powf(e);
            let y = if s >= 0.0 {
                hh * s.powf(0.8)
            } else {
                -hh * 0.06 * s.abs().powf(0.4)
            };
            let margin = (1.0 - s.abs()).powi(4) * hw * 0.04;
            pos.push([x + c.signum() * margin, y + hh * 0.06, z]);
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
        let col = if s < -0.05 {
            b.sole
        } else {
            lerp3(b.skin_side, b.skin_dorsal, dorsal)
        };
        let reg = if s < -0.05 {
            region::SOLE
        } else {
            region::SKIN
        };
        mesh.push_vertex(
            *p,
            n,
            [t, s * 0.5 + 0.5],
            [reg, dorsal],
            [col[0], col[1], col[2], 1.0],
        );
    }
    grid_indices(&mut mesh, base, rows + 1, segs, true);

    let head_z = half_l * 0.78;
    let head_y = top_y[(rows as f32 * 0.9) as usize] * 0.85;
    // Snout: short stout tube forward and down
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
        [0.0, head_y * 0.75, head_z + b.foot_length * 0.10],
    ];
    let sr = b.foot_width * 0.14;
    push_tube(
        &mut mesh,
        &snout,
        &[sr * 1.1, sr, sr * 0.55],
        b.skin_side,
        region::SKIN,
        12,
    );
    // Cephalic tentacles with eyes on short stalks at their outer base
    for side in [-1.0f32, 1.0] {
        let root = [
            side * b.foot_width * 0.16,
            head_y + b.foot_height * 0.25,
            head_z,
        ];
        let n = 9;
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
            [0.005, 0.005, 0.006],
            region::EYE,
        );
    }
    // Epipodial tentacles (trochids): slender filaments along the upper foot margin
    for side in [-1.0f32, 1.0] {
        for k in 0..b.epipodial {
            let f = 0.22 + 0.42 * k as f32 / (b.epipodial.max(2) - 1) as f32;
            let idx = (f * rows as f32) as usize;
            let t = f;
            let env = (PI * t).sin();
            let hw = b.foot_width * 0.5 * env.powf(0.55) * (0.50 + 0.50 * t.powf(0.6));
            let z = -half_l + b.foot_length * t;
            let root = [side * hw * 0.92, top_y[idx] * 0.55, z];
            let len = b.epipodial_reach * b.tentacle_length * (0.25 + 0.1 * ((k * 7) % 3) as f32);
            let path: Vec<[f32; 3]> = (0..6)
                .map(|i| {
                    let g = i as f32 / 5.0;
                    // Out, then drooping and swept back
                    [
                        root[0] + side * len * g,
                        root[1] - len * 0.35 * g * g,
                        root[2] - len * 0.35 * g,
                    ]
                })
                .collect();
            let radii: Vec<f32> = (0..6)
                .map(|i| b.tentacle_radius * 0.38 * (1.0 - 0.75 * i as f32 / 5.0))
                .collect();
            push_tube(&mut mesh, &path, &radii, b.skin_side, region::TENTACLE, 6);
        }
    }
    // Siphon (ceriths): a short inhalant tube raised forward over the head
    if b.siphon_length > 0.0 {
        let root = [0.0, b.foot_height * 1.2, head_z - b.foot_length * 0.15];
        let path: Vec<[f32; 3]> = (0..7)
            .map(|i| {
                let g = i as f32 / 6.0;
                [
                    0.0,
                    root[1] + b.siphon_length * 0.45 * g,
                    root[2] + b.siphon_length * g,
                ]
            })
            .collect();
        let radii: Vec<f32> = (0..7)
            .map(|i| b.tentacle_radius * (1.6 - 0.5 * i as f32 / 6.0))
            .collect();
        push_tube(&mut mesh, &path, &radii, b.skin_side, region::TENTACLE, 10);
    }
    // Operculum: corneous disc on the back of the foot, behind the shell
    if b.operculum_radius > 0.0 {
        let iz = (rows as f32 * 0.22) as usize;
        let z = -half_l + b.foot_length * 0.22;
        let c = [0.0, top_y[iz] + b.operculum_radius * 0.10, z];
        let tilt = rot_x(-0.55);
        push_ellipsoid(
            &mut mesh,
            c,
            [
                b.operculum_radius,
                b.operculum_radius * 0.12,
                b.operculum_radius * 0.92,
            ],
            tilt,
            b.operculum_color,
            region::OPERCULUM,
        );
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
}

/// Grow the shell and body for a species and seat the shell on the foot.
pub fn build_snail(species: ShellSpecies, body: &BodyParams) -> SnailModel {
    let sm = grow_shell(&species.form);
    let mut shell = sm.mesh;
    // Shell frame: apex at origin, axis +Y toward apex, aperture roughly along +X.
    let apex_dir = normalize([0.0, body.shell_pitch.cos(), -body.shell_pitch.sin()]);
    // Turn the shell about its axis so the aperture normal points toward `aperture_facing`.
    let an = sm.aperture_normal;
    let an_perp = normalize(sub(an, scale3([0.0, 1.0, 0.0], an[1])));
    let want = normalize(body.aperture_facing);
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
    shell.transform(r, 1.0, [0.0, 0.0, 0.0]);
    let ap = mat_vec(r, sm.aperture_center);
    let (lo, _) = shell.bounds();
    let foot_top = body.foot_height * (1.0 - body.shell_embed);
    let offset = [-ap[0] * 0.6, foot_top - lo[1], body.shell_z - ap[2]];
    shell.transform(
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        1.0,
        offset,
    );
    SnailModel {
        shell,
        body: build_body(body),
        species,
    }
}

pub fn trochus_snail() -> SnailModel {
    build_snail(trochus(), &trochus_body())
}

pub fn cerith_snail() -> SnailModel {
    build_snail(cerith(), &cerith_body())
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snails_are_valid_and_stand_on_the_sole() {
        for m in [trochus_snail(), cerith_snail(), stomatella_snail()] {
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
