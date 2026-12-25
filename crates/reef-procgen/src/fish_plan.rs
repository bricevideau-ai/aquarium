//! Outlines and fins of the reef fishes, one [`Plan`] each, and the one mesh builder for all of them.
//! The firefish has a mesh of its own ([`crate::fish`]); channels and bones are the same.
//!
//! The yellow tang and the lyretail anthias are measured on side views of living animals, the
//! clownfish on a film; `docs/sources/reef-fishes.md` says which numbers are published.
//!
//! All lengths are shares of the whole length, from the snout (`s` = 0) to the end of the tail
//! (`s` = 1); heights are above the line from the snout to the middle of the tail.

use crate::fish::{bones, fin, profile, FRONT, PECTORAL_BONES, PELVIC_BONES, SPINE};
use crate::fish::{
    PART_ANAL, PART_BODY, PART_CAUDAL, PART_DORSAL1, PART_DORSAL2, PART_EYE, PART_PECTORAL,
    PART_PELVIC,
};
use crate::proc_mesh::{
    add, grid_indices, grid_normals, icosphere, lerp, normalize, rot_z, scale3, smoothstep,
    ProcMesh,
};
use crate::proc_mesh::{mat_vec, sub};
use std::f32::consts::PI;

type V3 = [f32; 3];
type Line = &'static [(f32, f32)];

/// A fin on the midline. Each ray runs from the back, belly or tail root at its first number to the
/// point `(s, height)` given by the other two.
#[derive(Clone, Copy, Debug)]
pub struct Median {
    pub part: u32,
    pub rays: &'static [[f32; 3]],
}

/// A paired fin: a fan from its root.
#[derive(Clone, Copy, Debug)]
pub struct Paired {
    /// `(s, height)` of its root and half the width of its foot.
    pub root: [f32; 2],
    pub foot: f32,
    pub long: f32,
    /// Angle (rad) of its middle ray below straight back, half the angle of the fan, and how much
    /// longer the first ray is than the last (-1..1).
    pub down: f32,
    pub fan: f32,
    pub lead: f32,
    /// How much shorter the outer rays are than the middle one.
    pub round: f32,
    /// How far it stands off the body.
    pub out: f32,
}

/// Everything that shapes one species.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// Back, belly and half width along the body, up to where the scales end.
    pub top: Line,
    pub bottom: Line,
    pub width: Line,
    pub end: f32,
    /// Heights are drawn out by this.
    pub tall: f32,
    /// Exponent of the cross-section: 1 an ellipse, less boxy, more a blade with sharp edges.
    pub keel: f32,
    /// Height of the snout, and the cleft of the mouth from there to `(s, height)`.
    pub snout: f32,
    pub mouth: [f32; 2],
    /// `(s, height, radius)`.
    pub eye: [f32; 3],
    /// Hind edge of the gill cover: `s`, the height where it reaches furthest back, and the heights
    /// between which it is open.
    pub gill: [f32; 4],
    pub median: &'static [Median],
    pub pectoral: Paired,
    pub pelvic: Paired,
    /// Where the stiff head ends, and the length of the links behind it.
    pub neck: f32,
    pub link: f32,
}

impl Plan {
    /// The blunt snout starts like a ball.
    fn round(s: f32) -> f32 {
        (1.0 - (1.0 - (s / 0.02).clamp(0.0, 1.0)).powi(2)).sqrt()
    }

    pub fn top(&self, s: f32) -> f32 {
        let y = profile(s, self.top) * self.tall;
        self.snout + (y - self.snout) * Self::round(s)
    }

    pub fn bottom(&self, s: f32) -> f32 {
        let y = profile(s, self.bottom) * self.tall;
        self.snout + (y - self.snout) * Self::round(s)
    }

    pub fn width(&self, s: f32) -> f32 {
        profile(s, self.width) * Self::round(s)
    }

    /// Half width of the body at the height `y`.
    pub fn breadth(&self, s: f32, y: f32) -> f32 {
        let (hi, lo) = (self.top(s), self.bottom(s));
        let c = ((y - 0.5 * (hi + lo)) / (0.5 * (hi - lo))).clamp(-1.0, 1.0);
        self.width(s) * (1.0 - c * c).sqrt().powf(self.keel)
    }

    /// Joints of a paired fin: its root and half-way out.
    pub(crate) fn paired_joints(&self, f: &Paired, right: bool) -> [V3; 2] {
        let side = if right { 1.0 } else { -1.0 };
        let [s, y] = f.root;
        let y = y * self.tall;
        let root = [side * (self.breadth(s, y) - 0.004).max(0.004), y, FRONT - s];
        let reach = 0.42 * f.long;
        let mid = [
            side * reach * f.out,
            -reach * f.down.sin(),
            -reach * f.down.cos(),
        ];
        [root, add(root, mid)]
    }

    fn spine_bones(&self, s: f32, jaw: f32) -> [f32; 4] {
        let x = (s - self.neck) / self.link + 1.0;
        if x < 0.5 {
            return bones(0, 0, 0.0, jaw);
        }
        let k = (x as usize).min(SPINE - 1);
        let t = (x - k as f32).clamp(0.0, 1.0);
        if t < 0.5 {
            bones(k, k.saturating_sub(1), 0.5 - t, jaw)
        } else {
            bones(k, (k + 1).min(SPINE - 1), t - 0.5, jaw)
        }
    }

    /// Distance from the cleft of the mouth and which side of it (positive below).
    fn behind_mouth(&self, s: f32, y: f32) -> (f32, f32) {
        let a = [0.0, self.snout];
        let d = [self.mouth[0], self.mouth[1] - self.snout];
        let q = [s - a[0], y - a[1]];
        let l2 = d[0] * d[0] + d[1] * d[1];
        let t = ((q[0] * d[0] + q[1] * d[1]) / l2).clamp(0.0, 1.0);
        let off = (q[0] - t * d[0]).hypot(q[1] - t * d[1]);
        (off, (q[0] * d[1] - q[1] * d[0]) / l2.sqrt())
    }

    fn body(&self, m: &mut ProcMesh) {
        const COLS: usize = 96;
        let head = 0.36;
        let mut rows: Vec<f32> = (1..=30)
            .map(|i| 0.05 * (i as f32 / 30.0).powf(1.5))
            .collect();
        rows.extend((1..=84).map(|i| 0.05 + (head - 0.05) * i as f32 / 84.0));
        rows.extend((1..=56).map(|i| head + (self.end - head) * i as f32 / 56.0));
        let [gill_s, gill_y, gill_lo, gill_hi] = self.gill;
        let mut pos = Vec::new();
        for &s in &rows {
            let (hi, lo, w) = (self.top(s), self.bottom(s), self.width(s));
            let (mid, half) = (0.5 * (hi + lo), 0.5 * (hi - lo));
            for c in 0..COLS {
                let u = 2.0 * c as f32 / COLS as f32 - 1.0;
                let (sin, cos) = (u * PI).sin_cos();
                let x = w * sin.signum() * sin.abs().powf(self.keel);
                let y = mid + half * cos;
                // Pinched in at the lips, behind the gill cover and around the eye
                let (off, below) = self.behind_mouth(s, y);
                let lips = 0.0040 * (-(off / 0.0022).powi(2)).exp()
                    - 0.0014 * (-((off - 0.0056) / 0.0032).powi(2)).exp();
                let back = s - (gill_s - 4.0 * (y - gill_y).powi(2));
                let gill = if back > 0.0 {
                    0.0036 * (-back / 0.014).exp()
                } else {
                    0.0036 * (back / 0.0022).exp() - 0.0012 * (back / 0.03).exp()
                } * smoothstep(gill_lo, gill_lo + 0.03, y)
                    * (1.0 - smoothstep(gill_hi - 0.03, gill_hi, y));
                let [es, ey, er] = self.eye;
                let r = (s - es).hypot(y - ey) / er;
                let socket = -0.0020
                    * (-((r - 1.14) / 0.15).powi(2)).exp()
                    * smoothstep(0.3, 0.7, sin.abs());
                let inward = lips + gill + socket;
                let d = normalize([x / w.max(1e-4), 0.5 * (y - mid) / half.max(1e-4), 0.0]);
                let p = [x - inward * d[0], y - inward * d[1], FRONT - s];
                pos.push(p);
                let deep = self.mouth[0];
                let jaw = if below > 0.0 {
                    (1.0 - smoothstep(0.7 * deep, 1.6 * deep, s)) * smoothstep(0.0, 0.0015, below)
                } else {
                    0.0
                };
                m.push_vertex(
                    p,
                    [0.0, 1.0, 0.0],
                    [s, u],
                    [PART_BODY as f32, 0.0],
                    self.spine_bones(s, jaw),
                );
            }
        }
        let normals = grid_normals(&pos, rows.len(), COLS, true, 1.0);
        let probe = 100 * COLS + COLS / 4;
        let sign = (normals[probe][0] * pos[probe][0]).signum();
        for (i, n) in normals.iter().enumerate() {
            m.normals[i] = scale3(*n, sign);
        }
        grid_indices(m, 0, rows.len(), COLS, true);
        let tip = m.push_vertex(
            [0.0, self.snout, FRONT],
            [0.0, 0.0, 1.0],
            [0.0, 0.5],
            [PART_BODY as f32, 0.0],
            bones(0, 0, 0.0, 0.5),
        );
        for c in 0..COLS {
            m.push_tri_oriented(tip, c as u32, ((c + 1) % COLS) as u32);
        }
    }

    fn eyes(&self, m: &mut ProcMesh) {
        let [s, y, r] = self.eye;
        // As the skin leans there, towards the back and towards the snout
        let step = 0.5 * r;
        let lean = ((self.breadth(s, y - step) - self.breadth(s, y + step)) / (2.0 * step)).atan();
        for side in [1.0_f32, -1.0] {
            let mut ball = icosphere(4);
            let flat = [0.45 * r, r, r];
            let turn = rot_z(side * lean);
            let at = [side * (self.breadth(s, y) - 0.22 * r), y, FRONT - s];
            ball.colors.fill(bones(0, 0, 0.0, 0.0));
            for i in 0..ball.vertex_count() {
                let n = ball.positions[i];
                ball.uvs[i] = [n[2], n[1]];
                ball.uv2s[i] = [PART_EYE as f32, side * n[0]];
                let p = std::array::from_fn(|k| flat[k] * n[k]);
                ball.positions[i] = add(at, mat_vec(turn, p));
                let out = std::array::from_fn(|k| n[k] / flat[k]);
                ball.normals[i] = mat_vec(turn, normalize(out));
            }
            m.append(&ball);
        }
    }

    fn median(&self, m: &mut ProcMesh, f: &Median) {
        let last = (f.rays.len() - 1) as f32;
        let line = |k: usize| -> Vec<(f32, f32)> {
            let place = |i: usize| i as f32 / last;
            f.rays
                .iter()
                .enumerate()
                .map(|(i, r)| (place(i), r[k]))
                .collect()
        };
        let (foot, along, high) = (line(0), line(1), line(2));
        let (cols, rows) = if f.part == PART_CAUDAL {
            (68, 16)
        } else {
            (92, 10)
        };
        fin(m, f.part, cols, rows, |u, h| {
            let s0 = profile(u, &foot);
            // The rays start a little under the skin
            let y0 = match f.part {
                PART_CAUDAL => lerp(self.top(s0), self.bottom(s0), u) * 0.94,
                PART_ANAL => self.bottom(s0) + 0.006,
                _ => self.top(s0) - 0.006,
            };
            let (s1, y1) = (profile(u, &along), profile(u, &high) * self.tall);
            let s = lerp(s0, s1, h);
            // Rays bend back towards their tips
            let bow = if f.part == PART_CAUDAL {
                h
            } else {
                h + 0.10 * (PI * h).sin()
            };
            let p = [0.0, lerp(y0, y1, bow), FRONT - s];
            let extra = if f.part == PART_CAUDAL {
                1.0 - 2.0 * u
            } else {
                (y1 - y0).abs()
            };
            // A fin ray moves with the back it stands on
            let hold = if f.part == PART_CAUDAL {
                s
            } else {
                lerp(s0, s, 0.35)
            };
            (p, self.spine_bones(hold, 0.0), extra)
        });
    }

    fn paired(&self, m: &mut ProcMesh, f: &Paired, part: u32, first: usize) {
        for right in [true, false] {
            let side = if right { 1.0 } else { -1.0 };
            let first = first + if right { 0 } else { 2 };
            let root = self.paired_joints(f, right)[0];
            fin(m, part, 40, 14, |u, h| {
                let v = 1.0 - 2.0 * u;
                let turn = f.fan * v - f.down;
                let long = f.long * (1.0 - f.round * v * v + 0.5 * f.lead * (v - 1.0));
                let out = f.out * (1.15 * h - 0.25 * h * h);
                let across = [-side * 0.10, f.foot * f.down.cos(), -f.foot * f.down.sin()];
                let foot = [0.0, v * across[1], v * across[2]];
                let ray = [
                    side * long * out,
                    h * long * turn.sin(),
                    -h * long * turn.cos(),
                ];
                let w = 0.5 - 0.5 * smoothstep(0.0, 0.30, (h - 0.45).abs());
                let (a, b) = if h < 0.45 { (0, 1) } else { (1, 0) };
                (
                    add(add(root, foot), ray),
                    bones(first + a, first + b, w, 0.0),
                    side,
                )
            });
        }
    }

    /// Body and eyes.
    pub fn mesh(&self) -> ProcMesh {
        let mut m = ProcMesh::default();
        self.body(&mut m);
        self.eyes(&mut m);
        m
    }

    /// The fins, which let light through: drawn after the body.
    pub fn fins(&self) -> ProcMesh {
        let mut m = ProcMesh::default();
        for f in self.median {
            self.median(&mut m, f);
        }
        self.paired(&mut m, &self.pectoral, PART_PECTORAL, PECTORAL_BONES);
        self.paired(&mut m, &self.pelvic, PART_PELVIC, PELVIC_BONES);
        debug_assert!(m.validate().is_ok());
        m
    }

    /// Distance (in body lengths) from the skin of a straight fish to `p`: see
    /// [`crate::fish::body_distance`].
    pub fn body_distance(&self, p: V3) -> f32 {
        let s = FRONT - p[2];
        let near = s.clamp(0.02, self.end);
        let (hi, lo, w) = (
            self.top(near),
            self.bottom(near),
            self.width(near).max(0.004),
        );
        let (mid, half) = (0.5 * (hi + lo), 0.5 * (hi - lo));
        let y = p[1] - mid;
        let r = (p[0] / w).hypot(y / half).max(1e-3);
        let across = p[0].hypot(y) * (1.0 - 1.0 / r);
        if s == near {
            across
        } else {
            across.max(0.0).hypot(s - near)
        }
    }

    /// See [`crate::fish::flank`].
    pub fn flank(&self, s: f32, side: f32) -> (V3, V3) {
        let y = lerp(self.bottom(s), self.top(s), 0.62);
        let at = |s: f32, y: f32| [side * self.breadth(s, y), y, FRONT - s];
        let along = sub(at(s + 0.01, y), at(s - 0.01, y));
        let up = sub(at(s, y + 0.01), at(s, y - 0.01));
        let n = normalize(crate::proc_mesh::cross(up, along));
        (at(s, y), scale3(n, (n[0] * side).signum()))
    }
}

/// Yellow tang, *Zebrasoma flavescens*.
pub static YELLOW_TANG: Plan = Plan {
    top: &[
        (0.0, 0.008),
        (0.03, 0.028),
        (0.06, 0.044),
        (0.10, 0.070),
        (0.13, 0.102),
        (0.155, 0.150),
        (0.18, 0.205),
        (0.21, 0.246),
        (0.25, 0.275),
        (0.30, 0.305),
        (0.36, 0.332),
        (0.43, 0.345),
        (0.52, 0.340),
        (0.60, 0.312),
        (0.66, 0.270),
        (0.71, 0.210),
        (0.75, 0.145),
        (0.785, 0.082),
        (0.81, 0.050),
        (0.84, 0.038),
        (0.87, 0.040),
    ],
    bottom: &[
        (0.0, -0.010),
        (0.03, -0.034),
        (0.06, -0.042),
        (0.10, -0.050),
        (0.13, -0.068),
        (0.16, -0.100),
        (0.20, -0.142),
        (0.25, -0.172),
        (0.30, -0.187),
        (0.40, -0.198),
        (0.50, -0.193),
        (0.60, -0.168),
        (0.68, -0.128),
        (0.74, -0.084),
        (0.79, -0.050),
        (0.83, -0.039),
        (0.87, -0.040),
    ],
    width: &[
        (0.0, 0.013),
        (0.03, 0.021),
        (0.08, 0.030),
        (0.15, 0.047),
        (0.22, 0.063),
        (0.30, 0.073),
        (0.40, 0.076),
        (0.50, 0.069),
        (0.60, 0.056),
        (0.70, 0.038),
        (0.78, 0.022),
        (0.83, 0.013),
        (0.87, 0.002),
    ],
    end: 0.865,
    tall: 1.0,
    keel: 1.12,
    snout: -0.004,
    mouth: [0.024, -0.016],
    eye: [0.290, 0.162, 0.044],
    gill: [0.335, 0.03, -0.10, 0.17],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.300, 0.300, 0.300],
                [0.350, 0.352, 0.352],
                [0.410, 0.440, 0.408],
                [0.470, 0.545, 0.452],
                [0.530, 0.645, 0.474],
                [0.590, 0.735, 0.472],
                [0.640, 0.798, 0.432],
                [0.685, 0.834, 0.355],
                [0.722, 0.848, 0.262],
                [0.755, 0.846, 0.165],
                [0.785, 0.830, 0.078],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.385, 0.385, -0.200],
                [0.440, 0.455, -0.224],
                [0.500, 0.550, -0.236],
                [0.560, 0.645, -0.230],
                [0.620, 0.730, -0.214],
                [0.675, 0.795, -0.184],
                [0.720, 0.826, -0.140],
                [0.755, 0.832, -0.092],
                [0.785, 0.812, -0.054],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.845, 1.000, 0.160],
                [0.845, 0.994, 0.105],
                [0.845, 0.984, 0.050],
                [0.845, 0.980, 0.000],
                [0.845, 0.984, -0.050],
                [0.845, 0.994, -0.105],
                [0.845, 1.000, -0.160],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.320, -0.028],
        foot: 0.020,
        long: 0.150,
        down: 0.35,
        fan: 0.62,
        lead: 0.45,
        round: 0.10,
        out: 0.34,
    },
    pelvic: Paired {
        root: [0.300, -0.172],
        foot: 0.012,
        long: 0.130,
        down: 0.50,
        fan: 0.24,
        lead: -0.35,
        round: 0.10,
        out: 0.08,
    },
    neck: 0.36,
    link: 0.056,
};

/// Purple tang, *Zebrasoma xanthurum*: somewhat less deep than the yellow one.
pub static PURPLE_TANG: Plan = Plan {
    tall: 0.93,
    ..YELLOW_TANG
};

/// Clownfish, *Amphiprion ocellaris*.
pub static CLOWNFISH: Plan = Plan {
    top: &[
        (0.000, 0.0220),
        (0.020, 0.0550),
        (0.050, 0.0880),
        (0.100, 0.1280),
        (0.160, 0.1580),
        (0.240, 0.1820),
        (0.330, 0.1920),
        (0.420, 0.1900),
        (0.520, 0.1760),
        (0.620, 0.1460),
        (0.700, 0.1130),
        (0.760, 0.0860),
        (0.810, 0.0730),
        (0.860, 0.0720),
    ],
    bottom: &[
        (0.000, -0.0120),
        (0.020, -0.0420),
        (0.050, -0.0760),
        (0.100, -0.1160),
        (0.160, -0.1480),
        (0.240, -0.1740),
        (0.330, -0.1860),
        (0.420, -0.1860),
        (0.520, -0.1700),
        (0.600, -0.1420),
        (0.680, -0.1060),
        (0.750, -0.0800),
        (0.810, -0.0710),
        (0.860, -0.0700),
    ],
    width: &[
        (0.000, 0.0220),
        (0.030, 0.0480),
        (0.080, 0.0720),
        (0.150, 0.0900),
        (0.250, 0.0990),
        (0.350, 0.0960),
        (0.500, 0.0790),
        (0.620, 0.0550),
        (0.720, 0.0340),
        (0.790, 0.0200),
        (0.830, 0.0110),
        (0.860, 0.0020),
    ],
    end: 0.855,
    tall: 1.0,
    keel: 0.95,
    snout: 0.008,
    mouth: [0.034, -0.01],
    eye: [0.118, 0.066, 0.033],
    gill: [0.262, -0.020, -0.120, 0.100],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.225, 0.235, 0.182],
                [0.255, 0.275, 0.222],
                [0.300, 0.335, 0.246],
                [0.360, 0.410, 0.250],
                [0.420, 0.475, 0.238],
                [0.475, 0.535, 0.218],
                [0.520, 0.580, 0.210],
                [0.565, 0.645, 0.232],
                [0.610, 0.715, 0.238],
                [0.655, 0.775, 0.216],
                [0.700, 0.815, 0.172],
                [0.735, 0.820, 0.120],
                [0.765, 0.800, 0.086],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.535, 0.540, -0.166],
                [0.565, 0.590, -0.206],
                [0.600, 0.660, -0.236],
                [0.645, 0.735, -0.232],
                [0.690, 0.795, -0.196],
                [0.725, 0.815, -0.146],
                [0.755, 0.800, -0.088],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.825, 0.915, 0.112],
                [0.825, 0.955, 0.104],
                [0.825, 0.982, 0.076],
                [0.825, 0.996, 0.040],
                [0.825, 1.000, 0.000],
                [0.825, 0.996, -0.040],
                [0.825, 0.982, -0.076],
                [0.825, 0.955, -0.104],
                [0.825, 0.915, -0.112],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.285, -0.035],
        foot: 0.030,
        long: 0.185,
        down: 0.12,
        fan: 0.80,
        lead: 0.10,
        round: 0.18,
        out: 0.62,
    },
    pelvic: Paired {
        root: [0.235, -0.165],
        foot: 0.016,
        long: 0.180,
        down: 0.62,
        fan: 0.42,
        lead: 0.10,
        round: 0.16,
        out: 0.20,
    },
    neck: 0.27,
    link: 0.062,
};

/// Lyretail anthias, *Pseudanthias squamipinnis*.
pub static ANTHIAS: Plan = Plan {
    top: &[
        (0.000, 0.0040),
        (0.020, 0.0280),
        (0.050, 0.0620),
        (0.100, 0.1050),
        (0.150, 0.1380),
        (0.200, 0.1580),
        (0.260, 0.1700),
        (0.330, 0.1710),
        (0.420, 0.1580),
        (0.500, 0.1330),
        (0.570, 0.1000),
        (0.630, 0.0670),
        (0.680, 0.0520),
        (0.740, 0.0520),
        (0.800, 0.0560),
    ],
    bottom: &[
        (0.000, -0.0080),
        (0.020, -0.0300),
        (0.050, -0.0580),
        (0.100, -0.0900),
        (0.150, -0.1070),
        (0.200, -0.1160),
        (0.300, -0.1220),
        (0.400, -0.1180),
        (0.470, -0.1050),
        (0.550, -0.0800),
        (0.620, -0.0620),
        (0.700, -0.0560),
        (0.800, -0.0580),
    ],
    width: &[
        (0.000, 0.0140),
        (0.040, 0.0360),
        (0.100, 0.0530),
        (0.180, 0.0650),
        (0.280, 0.0670),
        (0.400, 0.0580),
        (0.520, 0.0420),
        (0.640, 0.0270),
        (0.720, 0.0170),
        (0.770, 0.0090),
        (0.800, 0.0020),
    ],
    end: 0.795,
    tall: 1.0,
    keel: 1.0,
    snout: -0.002,
    mouth: [0.04, -0.026],
    eye: [0.087, 0.042, 0.034],
    gill: [0.235, 0.010, -0.100, 0.090],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.195, 0.200, 0.160],
                [0.225, 0.255, 0.182],
                [0.270, 0.320, 0.194],
                [0.320, 0.385, 0.190],
                [0.380, 0.450, 0.177],
                [0.440, 0.515, 0.160],
                [0.495, 0.570, 0.141],
                [0.540, 0.625, 0.134],
                [0.580, 0.685, 0.139],
                [0.615, 0.715, 0.128],
                [0.640, 0.700, 0.078],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.445, 0.450, -0.116],
                [0.475, 0.510, -0.142],
                [0.515, 0.570, -0.162],
                [0.555, 0.635, -0.171],
                [0.590, 0.690, -0.156],
                [0.610, 0.690, -0.112],
                [0.630, 0.665, -0.066],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.765, 1.000, 0.150],
                [0.765, 0.950, 0.130],
                [0.765, 0.910, 0.095],
                [0.765, 0.884, 0.050],
                [0.765, 0.876, 0.000],
                [0.765, 0.884, -0.050],
                [0.765, 0.910, -0.095],
                [0.765, 0.950, -0.130],
                [0.765, 1.000, -0.150],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.240, -0.018],
        foot: 0.022,
        long: 0.215,
        down: 0.22,
        fan: 0.42,
        lead: 0.10,
        round: 0.22,
        out: 0.42,
    },
    pelvic: Paired {
        root: [0.215, -0.108],
        foot: 0.012,
        long: 0.225,
        down: 0.50,
        fan: 0.16,
        lead: 0.45,
        round: 0.10,
        out: 0.14,
    },
    neck: 0.25,
    link: 0.056,
};

/// Banggai cardinalfish, *Pterapogon kauderni*.
pub static CARDINALFISH: Plan = Plan {
    top: &[
        (0.0000, 0.0040),
        (0.0200, 0.0280),
        (0.0500, 0.0580),
        (0.1000, 0.1000),
        (0.1600, 0.1300),
        (0.2200, 0.1470),
        (0.2800, 0.1480),
        (0.3400, 0.1390),
        (0.4000, 0.1200),
        (0.4500, 0.0900),
        (0.5000, 0.0650),
        (0.5600, 0.0530),
        (0.6200, 0.0500),
        (0.6900, 0.0540),
    ],
    bottom: &[
        (0.0000, -0.0120),
        (0.0200, -0.0400),
        (0.0500, -0.0780),
        (0.1000, -0.1220),
        (0.1600, -0.1480),
        (0.2200, -0.1620),
        (0.3000, -0.1660),
        (0.3800, -0.1560),
        (0.4400, -0.1250),
        (0.5000, -0.0840),
        (0.5600, -0.0610),
        (0.6300, -0.0500),
        (0.6900, -0.0540),
    ],
    width: &[
        (0.0000, 0.0140),
        (0.0400, 0.0360),
        (0.1000, 0.0540),
        (0.1800, 0.0630),
        (0.2800, 0.0600),
        (0.4000, 0.0420),
        (0.5000, 0.0260),
        (0.6000, 0.0150),
        (0.6700, 0.0070),
        (0.6900, 0.0020),
    ],
    end: 0.685,
    tall: 1.0,
    keel: 1.0,
    snout: -0.004,
    mouth: [0.045, -0.036],
    eye: [0.09, 0.0, 0.043],
    gill: [0.195, 0.0, -0.1, 0.09],
    median: &[
        Median {
            part: PART_DORSAL1,
            rays: &[
                [0.205, 0.213, 0.152],
                [0.214, 0.230, 0.260],
                [0.225, 0.243, 0.335],
                [0.245, 0.272, 0.335],
                [0.262, 0.281, 0.240],
                [0.280, 0.292, 0.158],
            ],
        },
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.350, 0.375, 0.165],
                [0.355, 0.450, 0.245],
                [0.362, 0.550, 0.330],
                [0.370, 0.660, 0.378],
                [0.380, 0.780, 0.390],
                [0.392, 0.700, 0.325],
                [0.405, 0.620, 0.270],
                [0.418, 0.550, 0.215],
                [0.432, 0.500, 0.165],
                [0.445, 0.475, 0.108],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.390, 0.410, -0.175],
                [0.396, 0.465, -0.250],
                [0.404, 0.530, -0.312],
                [0.414, 0.590, -0.348],
                [0.424, 0.660, -0.362],
                [0.436, 0.610, -0.298],
                [0.448, 0.570, -0.240],
                [0.460, 0.540, -0.185],
                [0.475, 0.520, -0.115],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.665, 0.960, 0.205],
                [0.665, 1.000, 0.195],
                [0.665, 0.930, 0.140],
                [0.665, 0.860, 0.095],
                [0.665, 0.790, 0.055],
                [0.665, 0.745, 0.020],
                [0.665, 0.735, 0.000],
                [0.665, 0.745, -0.020],
                [0.665, 0.790, -0.055],
                [0.665, 0.860, -0.095],
                [0.665, 0.930, -0.140],
                [0.665, 1.000, -0.195],
                [0.665, 0.960, -0.205],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.205, -0.030],
        foot: 0.018,
        long: 0.150,
        down: 0.15,
        fan: 0.45,
        lead: 0.10,
        round: 0.20,
        out: 0.45,
    },
    pelvic: Paired {
        root: [0.235, -0.150],
        foot: 0.016,
        long: 0.250,
        down: 0.90,
        fan: 0.26,
        lead: 0.20,
        round: 0.14,
        out: 0.16,
    },
    neck: 0.21,
    link: 0.05,
};

/// Six-line wrasse, *Pseudocheilinus hexataenia*.
pub static WRASSE: Plan = Plan {
    top: &[
        (0.0000, 0.0020),
        (0.0300, 0.0220),
        (0.0800, 0.0500),
        (0.1400, 0.0820),
        (0.2200, 0.1080),
        (0.3200, 0.1260),
        (0.4500, 0.1300),
        (0.5700, 0.1180),
        (0.6700, 0.0950),
        (0.7500, 0.0750),
        (0.8100, 0.0660),
        (0.8600, 0.0640),
    ],
    bottom: &[
        (0.0000, -0.0100),
        (0.0300, -0.0300),
        (0.0800, -0.0550),
        (0.1400, -0.0800),
        (0.2200, -0.1000),
        (0.3200, -0.1180),
        (0.4500, -0.1220),
        (0.5700, -0.1080),
        (0.6700, -0.0850),
        (0.7500, -0.0700),
        (0.8100, -0.0630),
        (0.8600, -0.0620),
    ],
    width: &[
        (0.0000, 0.0090),
        (0.0400, 0.0260),
        (0.1000, 0.0420),
        (0.1800, 0.0540),
        (0.3000, 0.0600),
        (0.4500, 0.0540),
        (0.6000, 0.0380),
        (0.7200, 0.0240),
        (0.8000, 0.0120),
        (0.8500, 0.0020),
    ],
    end: 0.845,
    tall: 1.0,
    keel: 1.0,
    snout: -0.004,
    mouth: [0.036, -0.02],
    eye: [0.125, 0.018, 0.037],
    gill: [0.27, 0.0, -0.09, 0.08],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.235, 0.240, 0.116],
                [0.270, 0.300, 0.150],
                [0.340, 0.385, 0.165],
                [0.420, 0.470, 0.168],
                [0.500, 0.560, 0.162],
                [0.580, 0.650, 0.150],
                [0.650, 0.730, 0.150],
                [0.710, 0.800, 0.145],
                [0.750, 0.830, 0.115],
                [0.780, 0.820, 0.075],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.550, 0.555, -0.114],
                [0.580, 0.610, -0.135],
                [0.640, 0.700, -0.140],
                [0.700, 0.780, -0.135],
                [0.740, 0.820, -0.110],
                [0.775, 0.810, -0.070],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.825, 0.930, 0.112],
                [0.825, 0.962, 0.100],
                [0.825, 0.984, 0.070],
                [0.825, 0.996, 0.036],
                [0.825, 1.000, 0.000],
                [0.825, 0.996, -0.036],
                [0.825, 0.984, -0.070],
                [0.825, 0.962, -0.100],
                [0.825, 0.930, -0.112],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.285, -0.030],
        foot: 0.022,
        long: 0.155,
        down: 0.20,
        fan: 0.62,
        lead: 0.10,
        round: 0.18,
        out: 0.55,
    },
    pelvic: Paired {
        root: [0.295, -0.108],
        foot: 0.010,
        long: 0.130,
        down: 0.35,
        fan: 0.14,
        lead: 0.40,
        round: 0.10,
        out: 0.14,
    },
    neck: 0.26,
    link: 0.06,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fish::BONES;
    use crate::fish_rig::Shape;
    use crate::proc_mesh::length;

    #[test]
    fn meshes_are_sound() {
        for shape in Shape::ALL {
            let Some(plan) = shape.plan() else { continue };
            for m in [plan.mesh(), plan.fins()] {
                m.validate().unwrap();
                assert!(m.vertex_count() < 30_000, "{}", m.vertex_count());
                for c in &m.colors {
                    let bone = |v: f32| (v * 255.0).round() as usize;
                    assert!(bone(c[0]) < BONES && bone(c[1]) < BONES);
                    assert!((0.0..=0.5).contains(&c[2]), "{c:?}");
                }
            }
            let (_, hi) = plan.mesh().bounds();
            assert!((hi[2] - FRONT).abs() < 0.012, "{shape:?}: {hi:?}");
            let (lo, _) = plan.fins().bounds();
            assert!((lo[2] - (FRONT - 1.0)).abs() < 0.02, "{shape:?}: {lo:?}");
        }
    }

    #[test]
    fn skin_faces_outwards_and_flanks_lie_on_it() {
        for shape in Shape::ALL {
            let Some(plan) = shape.plan() else { continue };
            let m = plan.mesh();
            let mut wrong = 0;
            for i in 0..m.vertex_count() {
                let (s, u) = (m.uvs[i][0], m.uvs[i][1].abs());
                let flank = (0.40..0.75).contains(&s) && (0.2..0.8).contains(&u);
                if m.uv2s[i][0] == PART_BODY as f32 && flank {
                    wrong += (m.positions[i][0] * m.normals[i][0] <= 0.0) as usize;
                }
            }
            assert_eq!(wrong, 0, "{shape:?}");
            for s in [0.25, 0.35, 0.47] {
                for side in [-1.0, 1.0] {
                    let (p, n) = plan.flank(s, side);
                    assert!(plan.body_distance(p).abs() < 0.012, "{shape:?} {s}");
                    assert!(n[0] * side > 0.7 && (length(n) - 1.0).abs() < 1e-3);
                }
            }
        }
    }

    #[test]
    fn the_yellow_tang_is_as_deep_as_published() {
        // Body depth 1.4 to 1.75 times in the length without the tail (FishBase)
        let p = &YELLOW_TANG;
        let depth = (0..100)
            .map(|i| i as f32 / 100.0 * p.end)
            .map(|s| p.top(s) - p.bottom(s))
            .fold(0.0, f32::max);
        let ratio = 0.845 / depth;
        assert!((1.4..1.75).contains(&ratio), "{ratio}");
    }
}
