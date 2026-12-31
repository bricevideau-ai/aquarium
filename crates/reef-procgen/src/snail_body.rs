//! Soft bodies of crawling snails, modelled the way the animal is built: a flat muscular foot, the
//! column of muscle that carries the shell, a neck, and a head with a snout and eye stalks. Each
//! part is a simple solid; they are melted together and meshed, so there are no seams. Tentacles,
//! which are too thin for that, are drawn as tubes rooted in the skin.
//!
//! [`Anatomy`] has the measures of a species. The numbers here say how the solids join, as shares of the foot, of
//! the radius of the head (`r`), of the mouth of the shell or of a tentacle, and bend the tubes, by eye.

use crate::proc_mesh::*;
use crate::snail::{push_ellipsoid, push_tube, region, EYE_BLACK};

type V3 = [f32; 3];

/// The foot lets light through at its edge, less and less up to this distance from it (share of its width).
const LIGHT_TO: f32 = 0.42;
/// Thickness of the foot at its edge, and height up to which its side stands (shares of that in the middle).
const EDGE: f32 = 0.11;
const EDGE_SIDE: f32 = 0.07;
/// The foot is widest where [`Anatomy::foot_widest`] says; it closes towards the tail and towards the front
/// with these exponents (larger = keeps its width for longer).
const CLOSES_BACK: f32 = 1.9;
const CLOSES_FRONT: f32 = 3.2;
/// The fringe along the foot runs over this part of its length (0 = tail), at this share of half its width and
/// of its thickness, and is this thick.
const FRINGE: [f32; 2] = [0.12, 0.85];
const FRINGE_OUT: f32 = 0.80;
const FRINGE_HIGH: f32 = 0.62;
const FRINGE_R: f32 = 0.10;
/// Its tentacles: place of the first and how far on the last, points along each, and radius against the head's.
const FRINGE_TENTACLES: [f32; 2] = [0.24, 0.44];
const FRINGE_POINTS: usize = 14;
const FRINGE_TENTACLE_R: f32 = 0.50;
/// Points along a tail cirrus, and its radius at the root (share of the thickness of the foot).
const CIRRUS_POINTS: usize = 10;
const CIRRUS_R: f32 = 0.10;
/// Radius of the eye on a stalk and on the side of a tentacle, against the tentacle; the root of a tentacle with
/// an eye on it is thicker by this.
const EYE_ON_STALK: f32 = 0.70;
const EYE_ON_TENTACLE: f32 = 0.62;
const THICK_ROOT: f32 = 1.35;
/// The pale end of an eye stalk: its radius against the tentacle, which way the eye looks from its middle (outwards,
/// up, ahead) and how far out it sits (radii of the tentacle), and its colour (linear RGB).
const BULB: f32 = 1.45;
const EYE_LOOKS: V3 = [0.70, 0.30, 0.65];
const EYE_OUT: f32 = 1.0;
const BULB_PALE: V3 = [0.27, 0.27, 0.22];
/// The operculum lies on the back of the foot: how far behind its middle and how high (shares of length and
/// thickness), half its thickness and length against its radius, and its tilt (rad).
const OPERCULUM_BACK: f32 = 0.30;
const OPERCULUM_HIGH: f32 = 0.60;
const OPERCULUM_SHAPE: [f32; 2] = [0.12, 0.9];
const OPERCULUM_TILT: f32 = -0.30;
/// Brightness of the inside of the siphon against the skin.
const SIPHON_DARK: f32 = 0.12;
/// Cells of the mesh: share of the length of the foot, and smallest (m).
const CELL: f32 = 0.0115;
const CELL_LEAST_M: f32 = 0.00025;

/// A living snail outside its shell. Lengths in metres, colours linear RGB, frame as in
/// [`crate::snail`]: sole on `y = 0`, head towards `+Z`.
#[derive(Clone, Debug)]
pub struct Anatomy {
    /// Length and greatest width of the foot, and its thickness in the middle.
    pub foot: V3,
    /// How far back from the front end the foot is widest (share of its length), and how drawn
    /// out its tail is (1 = round, larger = more pointed).
    pub foot_widest: f32,
    pub tail: f32,
    /// Corners of the front of the foot drawn out into horns, and a pair of tails (nassariids).
    pub foot_horns: f32,
    pub tail_cirri: f32,
    /// Middle of the head, and its radius.
    pub head: V3,
    pub head_radius: f32,
    /// Snout: length, radius at its root, radius at its tip.
    pub snout: V3,
    /// Radius of the round face at the end of the snout, pressed on the ground, with the mouth in its
    /// middle (0 = none). `snail_body.gdshader` draws and moves the mouth.
    pub mouth_disc: f32,
    pub tentacle_length: f32,
    pub tentacle_radius: f32,
    /// Eye stalks beside the tentacles: length. Without stalks the eyes sit on a swelling that
    /// far up the tentacle.
    pub eye_stalk: f32,
    pub stalked_eyes: bool,
    /// Pairs of tentacles along the side of the foot, on a low fringe (trochids).
    pub epipodial: usize,
    /// Breathing tube held up in front of the shell: length and radius.
    pub siphon: [f32; 2],
    pub operculum_radius: f32,
    pub skin: V3,
    pub skin_side: V3,
    pub sole: V3,
    pub operculum: V3,
}

impl Anatomy {
    /// The same animal, `k` times as large.
    pub fn grown(self, k: f32) -> Self {
        Self {
            foot: scale3(self.foot, k),
            head: scale3(self.head, k),
            head_radius: k * self.head_radius,
            snout: scale3(self.snout, k),
            mouth_disc: k * self.mouth_disc,
            tentacle_length: k * self.tentacle_length,
            tentacle_radius: k * self.tentacle_radius,
            eye_stalk: k * self.eye_stalk,
            siphon: self.siphon.map(|v| k * v),
            operculum_radius: k * self.operculum_radius,
            ..self
        }
    }
}

/// Where the shell sits: the middle of its mouth, how wide that is, and the front end of its
/// canal, from which the siphon comes.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub mouth: V3,
    pub mouth_radius: f32,
    /// Points well inside the two far ends of the mouth.
    pub mouth_ends: [V3; 2],
    /// Direction from the mouth into the shell.
    pub inward: V3,
    pub canal: V3,
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn ellipsoid(p: V3, c: V3, r: V3) -> f32 {
    let q = sub(p, c);
    let k0 = length([q[0] / r[0], q[1] / r[1], q[2] / r[2]]);
    let k1 = length([
        q[0] / (r[0] * r[0]),
        q[1] / (r[1] * r[1]),
        q[2] / (r[2] * r[2]),
    ]);
    if k1 < 1e-6 {
        return -r[0].min(r[1]).min(r[2]);
    }
    k0 * (k0 - 1.0) / k1
}

/// Round cone from `a` (radius `ra`) to `b` (radius `rb`).
fn cone(p: V3, a: V3, b: V3, ra: f32, rb: f32) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    length(sub(p, add(a, scale3(ab, t)))) - lerp(ra, rb, t)
}

/// Upright cylinder around `c` with rounded edges: radius `r`, half the height `h`.
fn puck(p: V3, c: V3, r: f32, h: f32) -> f32 {
    let round = 0.8 * h;
    let out = [
        (p[0] - c[0]).hypot(p[2] - c[2]) - (r - round),
        (p[1] - c[1]).abs() - (h - round),
    ];
    out[0].max(0.0).hypot(out[1].max(0.0)) + out[0].max(out[1]).min(0.0) - round
}

impl Anatomy {
    /// Middle of the mouth (how far ahead of the middle of the foot) and radius of its face.
    pub fn mouth(&self) -> [f32; 2] {
        if self.mouth_disc > 0.0 {
            [self.head[2] + self.snout[0], self.mouth_disc]
        } else {
            [0.0; 2]
        }
    }

    /// How far the roots of the tentacles are ahead of the middle of the foot.
    pub fn head_ahead(&self) -> f32 {
        self.head[2] + 0.35 * self.head_radius
    }

    /// How thick the foot is at `p`, seen from below: 0 at its edge, 1 where no light comes through.
    fn thickness(&self, p: V3) -> f32 {
        let half = 0.5 * self.foot[0];
        if p[2] > half {
            return 1.0;
        }
        let inside = (self.half_width((0.5 * p[2] / half + 0.5).clamp(0.0, 1.0)) - p[0].abs())
            .min(half - p[2].abs());
        smoothstep(0.0, LIGHT_TO * self.foot[1], inside)
    }

    /// Half the width of the foot at `t` (0 = tail, 1 = front end).
    fn half_width(&self, t: f32) -> f32 {
        let wide = 1.0 - self.foot_widest;
        let w = if t < wide {
            let u = 1.0 - (t / wide).clamp(0.0, 1.0);
            (1.0 - u.powf(CLOSES_BACK)).max(0.0).powf(0.55 * self.tail)
        } else {
            let u = (t - wide) / (1.0 - wide);
            (1.0 - u.clamp(0.0, 1.0).powf(CLOSES_FRONT)).max(0.0).sqrt()
        };
        0.5 * self.foot[1] * w
    }

    fn foot_distance(&self, p: V3) -> f32 {
        let [len, _, thick] = self.foot;
        let t = p[2] / len + 0.5;
        let hw = self.half_width(t.clamp(0.0, 1.0)).max(1e-5);
        let across = (p[0].abs() / hw).min(1.5);
        // A thin edge that rises to the back of the foot, higher towards the head
        let rise = (1.0 - across * across).max(0.0).powf(1.25);
        let length_wise = smoothstep(0.0, 0.45, t) * (1.0 - 0.45 * smoothstep(0.8, 1.0, t));
        let top = EDGE * thick + 0.89 * thick * rise * (0.25 + 0.75 * length_wise);
        let ends = (p[2].abs() - 0.5 * len).max(0.0);
        let side = (p[0].abs() - hw).max(0.0);
        let above = if side > 0.0 {
            p[1] - EDGE_SIDE * thick
        } else {
            p[1] - top
        };
        let out = [side, above.max(0.0).max(-p[1]), ends];
        if out.iter().any(|v| *v > 0.0) {
            length(out)
        } else {
            // Inside: the nearest of top, sole and edge
            (p[1] - top).max(-p[1]).max(p[0].abs() - hw)
        }
    }

    /// The solids of head and neck, melted together with softness `k`.
    fn distance(&self, p: V3, seat: &Seat) -> f32 {
        let m = [p[0].abs(), p[1], p[2]];
        let [_, _, thick] = self.foot;
        let r = self.head_radius;
        let k = 0.9 * r;
        let mut d = self.foot_distance(p);
        // The muscle that carries the shell
        let root = [0.0, 0.4 * thick, seat.mouth[2] * 0.5];
        let deep = add(seat.mouth, scale3(seat.inward, 0.6 * seat.mouth_radius));
        let (wide, fill) = (1.05 * seat.mouth_radius, 0.92 * seat.mouth_radius);
        d = smooth_min(d, cone(p, root, seat.mouth, wide, fill), 1.2 * r);
        d = smooth_min(d, cone(p, seat.mouth, deep, fill, 0.8 * fill), 0.4 * r);
        for end in seat.mouth_ends {
            d = smooth_min(d, cone(p, seat.mouth, end, 0.7 * fill, 0.4 * fill), 0.6 * r);
        }
        // Neck from under the shell to the head
        let neck = [
            seat.mouth[0] * 0.5,
            seat.mouth[1].min(0.92 * self.head[1]),
            0.6 * seat.mouth[2],
        ];
        d = smooth_min(d, cone(p, neck, self.head, 1.15 * r, 0.92 * r), k);
        d = smooth_min(
            d,
            ellipsoid(p, self.head, [1.05 * r, 0.88 * r, 1.1 * r]),
            0.5 * k,
        );
        // Snout, bent down to the ground, with a lip at its end
        let [reach, wide, tip] = self.snout;
        let bend = add(self.head, [0.0, -0.10 * reach, 0.55 * reach]);
        let disc = self.mouth_disc;
        let low = if disc > 0.0 {
            0.5 * disc
        } else {
            (self.head[1] - 0.62 * reach).max(1.05 * tip)
        };
        let end = [0.0, low, self.head[2] + reach];
        let mut snout = cone(p, self.head, bend, wide, 0.5 * (wide + tip));
        snout = smooth_min(
            snout,
            cone(p, bend, end, 0.5 * (wide + tip), tip),
            0.6 * wide,
        );
        let lips = if disc > 0.0 {
            puck(p, [0.0, 0.30 * disc, end[2]], disc, 0.36 * disc)
        } else {
            ellipsoid(p, end, [1.25 * tip, 0.8 * tip, 0.7 * tip])
        };
        snout = smooth_min(snout, lips, 0.5 * tip);
        d = smooth_min(d, snout, 0.6 * k);
        // Roots of the tentacles, and eye stalks
        let t = self.tentacle(1.0);
        d = smooth_min(
            d,
            cone(
                m,
                scale3(add(t[0], self.head), 0.5),
                t[2],
                1.8 * self.tentacle_radius,
                self.tentacle_radius,
            ),
            1.2 * self.tentacle_radius,
        );
        if self.stalked_eyes {
            let (from, eye) = self.eye(1.0);
            d = smooth_min(
                d,
                cone(
                    m,
                    from,
                    eye,
                    1.7 * self.tentacle_radius,
                    1.35 * self.tentacle_radius,
                ),
                1.2 * self.tentacle_radius,
            );
        }
        // The fringe along the upper side of the foot
        if self.epipodial > 0 {
            let t = (p[2] / self.foot[0] + 0.5).clamp(FRINGE[0], FRINGE[1]);
            let line = [
                FRINGE_OUT * self.half_width(t),
                FRINGE_HIGH * thick,
                (t - 0.5) * self.foot[0],
            ];
            d = smooth_min(
                d,
                length(sub(m, line))
                    - FRINGE_R * thick * (4.0 * (t - FRINGE[0]) * (FRINGE[1] - t)).max(0.0).sqrt(),
                0.25 * thick,
            );
        }
        // Horns at the front corners of the foot, and the two tails behind
        if self.foot_horns > 0.0 {
            let z = 0.5 * self.foot[0];
            // From just behind the front end, out to the side and a little back
            let w = self.half_width(0.93);
            let from = [0.75 * w, 0.18 * thick, 0.90 * z];
            let to = [
                w + self.foot_horns,
                0.14 * thick,
                0.90 * z - 0.45 * self.foot_horns,
            ];
            d = smooth_min(
                d,
                cone(m, from, to, 0.16 * thick, 0.05 * thick),
                0.3 * thick,
            );
        }
        // Nothing bulges out under the sole
        d.max(-p[1])
    }

    /// Middle line of the head tentacle on `side`, from inside the head to its tip: out to the
    /// side, then forward, the end a little lower.
    fn tentacle(&self, side: f32) -> Vec<V3> {
        const N: usize = 26;
        let r = self.head_radius;
        let root = add(self.head, [side * 0.50 * r, 0.42 * r, 0.35 * r]);
        let l = self.tentacle_length;
        let at = |i: usize| {
            let f = i as f32 / (N - 1) as f32;
            [
                root[0] + side * l * (0.62 * f - 0.14 * f * f),
                root[1] + l * (0.34 * f - 0.36 * f * f),
                root[2] + l * (0.60 * f + 0.22 * f * f),
            ]
        };
        (0..N).map(at).collect()
    }

    /// Root and end of the eye stalk on `side`, or the place of the eye on the tentacle.
    fn eye(&self, side: f32) -> (V3, V3) {
        let r = self.head_radius;
        if self.stalked_eyes {
            let from = add(self.head, [side * 0.72 * r, 0.30 * r, 0.10 * r]);
            (
                from,
                add(from, scale3([side * 0.60, 0.25, 0.76], self.eye_stalk)),
            )
        } else {
            let path = self.tentacle(side);
            let step = self.tentacle_length / (path.len() - 1) as f32;
            let at = path[((self.eye_stalk / step) as usize).min(path.len() - 1)];
            (
                at,
                add(
                    at,
                    [
                        side * 0.9 * self.tentacle_radius,
                        0.5 * self.tentacle_radius,
                        0.0,
                    ],
                ),
            )
        }
    }

    pub fn build(&self, seat: &Seat) -> ProcMesh {
        let mut mesh = self.flesh(seat);
        for side in [-1.0_f32, 1.0] {
            let path = self.tentacle(side);
            let last = (path.len() - 1) as f32;
            let radius = |i: usize| {
                let f = i as f32 / last;
                // Eyes without stalks sit on a thicker base
                let base = if self.stalked_eyes || f * self.tentacle_length > self.eye_stalk {
                    1.0
                } else {
                    THICK_ROOT
                };
                self.tentacle_radius * base * (1.0 - 0.72 * f.powf(1.4))
            };
            let radii: Vec<f32> = (0..path.len()).map(radius).collect();
            push_tube(
                &mut mesh,
                &path,
                &radii,
                self.skin_side,
                region::TENTACLE,
                10,
            );
            let (_, eye) = self.eye(side);
            // Eyes on the tentacles move with them
            let sway = if self.stalked_eyes {
                0.0
            } else {
                self.eye_stalk / self.tentacle_length
            };
            let size = if self.stalked_eyes {
                EYE_ON_STALK
            } else {
                EYE_ON_TENTACLE
            } * self.tentacle_radius;
            let eye = if self.stalked_eyes {
                push_ellipsoid(
                    &mut mesh,
                    eye,
                    [BULB * self.tentacle_radius; 3],
                    rot_y(0.0),
                    BULB_PALE,
                    region::BULB,
                    0.0,
                );
                let out = [side * EYE_LOOKS[0], EYE_LOOKS[1], EYE_LOOKS[2]];
                add(eye, scale3(out, EYE_OUT * self.tentacle_radius))
            } else {
                eye
            };
            push_ellipsoid(
                &mut mesh,
                eye,
                [size; 3],
                rot_y(0.0),
                EYE_BLACK,
                region::EYE,
                sway,
            );
            self.fringe(&mut mesh, side);
            if self.tail_cirri > 0.0 {
                let from = [
                    side * 0.10 * self.foot[2],
                    0.12 * self.foot[2],
                    -0.47 * self.foot[0],
                ];
                let at = |i: usize| {
                    let f = i as f32 / (CIRRUS_POINTS - 1) as f32;
                    add(
                        from,
                        scale3([side * 0.45 * f, 0.25 * f * (1.0 - f), -f], self.tail_cirri),
                    )
                };
                let path: Vec<V3> = (0..CIRRUS_POINTS).map(at).collect();
                let radii: Vec<f32> = (0..CIRRUS_POINTS)
                    .map(|i| CIRRUS_R * self.foot[2] * (1.0 - 0.08 * i as f32))
                    .collect();
                push_tube(&mut mesh, &path, &radii, self.skin_side, region::SKIN, 8);
            }
        }
        if self.siphon[0] > 0.0 {
            self.push_siphon(&mut mesh, seat);
        }
        if self.operculum_radius > 0.0 {
            let r = self.operculum_radius;
            let z = -OPERCULUM_BACK * self.foot[0];
            let y = OPERCULUM_HIGH * self.foot[2];
            let disc = [r, OPERCULUM_SHAPE[0] * r, OPERCULUM_SHAPE[1] * r];
            push_ellipsoid(
                &mut mesh,
                [0.0, y, z],
                disc,
                rot_x(OPERCULUM_TILT),
                self.operculum,
                region::OPERCULUM,
                0.0,
            );
        }
        // Soft as it is, nothing sinks into the ground
        for p in &mut mesh.positions {
            p[1] = p[1].max(0.0);
        }
        mesh
    }

    /// Tentacles along the side of the foot: out, then drooping and swept back.
    fn fringe(&self, mesh: &mut ProcMesh, side: f32) {
        for k in 0..self.epipodial {
            let t = FRINGE_TENTACLES[0]
                + FRINGE_TENTACLES[1] * k as f32 / (self.epipodial.max(2) - 1) as f32;
            let root = [
                side * FRINGE_OUT * self.half_width(t),
                FRINGE_HIGH * self.foot[2],
                (t - 0.5) * self.foot[0],
            ];
            // Of three lengths in turn
            let len = self.tentacle_length * (0.42 + 0.10 * ((k * 7) % 3) as f32);
            let at = |i: usize| {
                let g = i as f32 / (FRINGE_POINTS - 1) as f32;
                add(
                    root,
                    scale3(
                        [
                            side * (0.95 * g - 0.2 * g * g),
                            0.22 * g - 0.55 * g * g,
                            -0.10 * g - 0.35 * g * g,
                        ],
                        len,
                    ),
                )
            };
            let path: Vec<V3> = (0..FRINGE_POINTS).map(at).collect();
            let radii: Vec<f32> = (0..FRINGE_POINTS)
                .map(|i| FRINGE_TENTACLE_R * self.tentacle_radius * (1.0 - 0.055 * i as f32))
                .collect();
            push_tube(mesh, &path, &radii, self.skin_side, region::TENTACLE, 7);
        }
    }

    /// An open tube rising out of the canal of the shell.
    fn push_siphon(&self, mesh: &mut ProcMesh, seat: &Seat) {
        const N: usize = 22;
        let [len, r] = self.siphon;
        let from = add(seat.canal, [0.0, 0.0, -0.18 * len]);
        let at = |i: usize| {
            let g = i as f32 / (N - 1) as f32;
            add(
                from,
                scale3([0.0, 0.10 * g + 0.62 * g * g, 0.95 * g - 0.28 * g * g], len),
            )
        };
        let path: Vec<V3> = (0..N).map(at).collect();
        // Narrowing, with a flared rim
        let radii: Vec<f32> = (0..N)
            .map(|i| {
                let g = i as f32 / (N - 1) as f32;
                r * (1.20 - 0.65 * g + 0.15 * smoothstep(0.85, 1.0, g))
            })
            .collect();
        push_tube(mesh, &path, &radii, self.skin_side, region::SIPHON, 12);
        // Its dark opening
        let (end, before) = (path[N - 1], path[N - 2]);
        let out = normalize(sub(end, before));
        let tilt = rot_x(out[2].atan2(out[1]));
        let hole = [0.8 * radii[N - 1], 0.12 * radii[N - 1], 0.8 * radii[N - 1]];
        push_ellipsoid(
            mesh,
            end,
            hole,
            tilt,
            scale3(self.skin, SIPHON_DARK),
            region::SIPHON,
            1.0,
        );
    }

    /// Mesh of everything that is melted together (naive surface nets).
    fn flesh(&self, seat: &Seat) -> ProcMesh {
        let [len, width, thick] = self.foot;
        // Fine enough for the lips and the eye stalks, no finer than can be seen on a small snail
        let cell = (CELL * len).max(CELL_LEAST_M);
        // Room for everything, with three cells to spare
        let hw = (0.5 * width + self.foot_horns).max(seat.mouth[0].abs() + 1.5 * seat.mouth_radius)
            + 3.0 * cell;
        let top = (self.head[1] + 1.5 * self.head_radius + self.eye_stalk)
            .max(seat.mouth[1] + 2.2 * seat.mouth_radius)
            .max(thick)
            + 3.0 * cell;
        let front = (0.5 * len)
            .max(self.head[2] + self.snout[0] + self.head_radius.max(self.mouth_disc))
            + 3.0 * cell;
        let lo = [-hw, -3.0 * cell, -0.5 * len - 3.0 * cell];
        let dims =
            [2.0 * hw, top + 3.0 * cell, front - lo[2]].map(|v| (v / cell).ceil() as usize + 1);
        let [nx, ny, nz] = dims;
        let id = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
        let place = |x: f32, y: f32, z: f32| add(lo, [x * cell, y * cell, z * cell]);
        let mut d = vec![0.0_f32; nx * ny * nz];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    d[id(x, y, z)] = self.distance(place(x as f32, y as f32, z as f32), seat);
                }
            }
        }

        let mut mesh = ProcMesh::default();
        let mut vert = vec![u32::MAX; nx * ny * nz];
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let corner = |c: usize| (x + (c & 1), y + (c >> 1 & 1), z + (c >> 2));
                    let v: [f32; 8] = std::array::from_fn(|c| {
                        let (i, j, k) = corner(c);
                        d[id(i, j, k)]
                    });
                    let (mut sum, mut n) = ([0.0_f32; 3], 0.0);
                    for a in 0..8 {
                        for axis in 0..3 {
                            let b = a | 1 << axis;
                            if a == b || (v[a] < 0.0) == (v[b] < 0.0) {
                                continue;
                            }
                            let f = v[a] / (v[a] - v[b]);
                            for (k, s) in sum.iter_mut().enumerate() {
                                *s += (a >> k & 1) as f32 + if k == axis { f } else { 0.0 };
                            }
                            n += 1.0;
                        }
                    }
                    if n == 0.0 {
                        continue;
                    }
                    let q = scale3(sum, 1.0 / n);
                    let p = place(x as f32 + q[0], y as f32 + q[1], z as f32 + q[2]);
                    vert[id(x, y, z)] = mesh.vertex_count() as u32;
                    self.push_skin(&mut mesh, p, seat, cell);
                }
            }
        }
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let here = d[id(x, y, z)] < 0.0;
                    let around = [
                        (
                            d[id(x + 1, y, z)],
                            [
                                id(x, y - 1, z - 1),
                                id(x, y, z - 1),
                                id(x, y, z),
                                id(x, y - 1, z),
                            ],
                        ),
                        (
                            d[id(x, y + 1, z)],
                            [
                                id(x - 1, y, z - 1),
                                id(x, y, z - 1),
                                id(x, y, z),
                                id(x - 1, y, z),
                            ],
                        ),
                        (
                            d[id(x, y, z + 1)],
                            [
                                id(x - 1, y - 1, z),
                                id(x, y - 1, z),
                                id(x, y, z),
                                id(x - 1, y, z),
                            ],
                        ),
                    ];
                    for (there, q) in around {
                        if here != (there < 0.0) {
                            let q = q.map(|i| vert[i]);
                            mesh.push_tri_oriented(q[0], q[1], q[2]);
                            mesh.push_tri_oriented(q[0], q[2], q[3]);
                        }
                    }
                }
            }
        }
        mesh
    }

    fn push_skin(&self, mesh: &mut ProcMesh, mut p: V3, seat: &Seat, cell: f32) {
        let e = 0.7 * cell;
        let normal = |p: V3| {
            let slope = |k: usize| {
                let (mut a, mut b) = (p, p);
                a[k] += e;
                b[k] -= e;
                self.distance(a, seat) - self.distance(b, seat)
            };
            normalize([slope(0), slope(1), slope(2)])
        };
        // Onto the skin, or the thin edge of the foot comes out jagged
        for _ in 0..2 {
            let off = self.distance(p, seat).clamp(-0.5 * cell, 0.5 * cell);
            p = sub(p, scale3(normal(p), off));
        }
        let n = normal(p);
        // The sole faces down, close to the ground; the skin darkens towards the back
        let under = n[1] < -0.6 && p[1] < 0.10 * self.foot[2];
        let back = smoothstep(0.10, 0.75, p[1] / self.foot[2]) * smoothstep(-0.5, 0.4, n[1]);
        let [c0, c1, c2] = if under {
            self.sole
        } else {
            lerp3(self.skin_side, self.skin, back)
        };
        let reg = if under { region::SOLE } else { region::SKIN };
        let uv = [p[2] / self.foot[0] + 0.5, p[1] / self.foot[2]];
        mesh.push_vertex(p, n, uv, [reg, back], [c0, c1, c2, self.thickness(p)]);
    }
}
