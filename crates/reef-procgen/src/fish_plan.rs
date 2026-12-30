//! Outlines and fins of the reef fishes, one [`Plan`] each, and the one mesh builder for all of them.
//! The firefish has a mesh of its own ([`crate::fish`]); channels and bones are the same.
//!
//! The yellow tang and the lyretail anthias are measured on side views of living animals, the
//! clownfish on a film; `docs/sources/reef-fishes.md` says which numbers are published.
//!
//! Nine more plans are in [`crate::fish_plan_more`]. What sets a species apart is in its [`Plan`]. The numbers in the mesh builder draw the folds of the skin
//! (lips, gill cover, eye socket) and the bow of the fin rays alike for all, by eye.
//!
//! All lengths are shares of the whole length, from the snout (`s` = 0) to the end of the tail
//! (`s` = 1); heights are above the line from the snout to the middle of the tail.

use crate::fish::{
    blunt, bones, distance_to, fin, from_mouth, half_way, link_bones, FRONT, PECTORAL_BONES,
    PELVIC_BONES,
};
use crate::fish::{
    PART_ANAL, PART_BODY, PART_CAUDAL, PART_CIRRUS, PART_DORSAL1, PART_DORSAL2, PART_EYE,
    PART_PECTORAL, PART_PELVIC,
};
use crate::proc_mesh::{
    add, grid_indices, grid_normals, icosphere, lerp, normalize, profile, rot_z, scale3,
    smoothstep, ProcMesh,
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
    /// Height of a little tuft over each eye, if there is one.
    pub cirri: Option<f32>,
}

impl Plan {
    /// The blunt snout starts like a ball.
    fn round(s: f32) -> f32 {
        const BLUNT: f32 = 0.02;
        blunt(s, BLUNT)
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
        /// Rooted this far under the skin, and at least this far from the middle.
        const ROOTED: f32 = 0.004;
        const APART: f32 = 0.004;
        /// Place of the second joint along the fin.
        const HALF_WAY: f32 = 0.42;
        let root = [
            side * (self.breadth(s, y) - ROOTED).max(APART),
            y,
            FRONT - s,
        ];
        let reach = HALF_WAY * f.long;
        let mid = [
            side * reach * f.out,
            -reach * f.down.sin(),
            -reach * f.down.cos(),
        ];
        [root, add(root, mid)]
    }

    fn spine_bones(&self, s: f32, jaw: f32) -> [f32; 4] {
        link_bones(s, self.neck, self.link, jaw)
    }

    fn body(&self, m: &mut ProcMesh) {
        const COLS: usize = 96;
        // Rings closest together at the snout, close over the rest of the head
        const SNOUT_TO: f32 = 0.05;
        const HEAD_TO: f32 = 0.36;
        let mut rows: Vec<f32> = (1..=30)
            .map(|i| SNOUT_TO * (i as f32 / 30.0).powf(1.5))
            .collect();
        rows.extend((1..=84).map(|i| SNOUT_TO + (HEAD_TO - SNOUT_TO) * i as f32 / 84.0));
        rows.extend((1..=56).map(|i| HEAD_TO + (self.end - HEAD_TO) * i as f32 / 56.0));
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
                // Pinched in at the lips, behind the hind edge of the gill cover (a bow) and in a ring around
                // the eye; depths and widths by eye
                let (off, below) = from_mouth(self.snout, self.mouth, s, y);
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
                // The lower jaw drops, less towards the throat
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
        // A place on the flank tells which way they point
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
            /// How far the ball stands out and how deep its middle sits, against its radius.
            const OUT: f32 = 0.45;
            const SUNK: f32 = 0.22;
            let flat = [OUT * r, r, r];
            let turn = rot_z(side * lean);
            let at = [side * (self.breadth(s, y) - SUNK * r), y, FRONT - s];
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
        /// Rays start this far under the skin; those of the tail at this share of its height.
        const ROOTED: f32 = 0.006;
        const TAIL_ROOT: f32 = 0.94;
        /// How far a ray bows back towards its tip, and how much of it goes with the back further behind rather
        /// than with the place it stands on.
        const BOW: f32 = 0.10;
        const TRAILS: f32 = 0.35;
        // Lines across the fin, and steps from base to edge
        let (cols, rows) = if f.part == PART_CAUDAL {
            (68, 16)
        } else {
            (92, 10)
        };
        fin(m, f.part, cols, rows, |u, h| {
            let s0 = profile(u, &foot);
            let y0 = match f.part {
                PART_CAUDAL => lerp(self.top(s0), self.bottom(s0), u) * TAIL_ROOT,
                PART_ANAL => self.bottom(s0) + ROOTED,
                _ => self.top(s0) - ROOTED,
            };
            let (s1, y1) = (profile(u, &along), profile(u, &high) * self.tall);
            let s = lerp(s0, s1, h);
            // Rays bend back towards their tips
            let bow = if f.part == PART_CAUDAL {
                h
            } else {
                h + BOW * (PI * h).sin()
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
                lerp(s0, s, TRAILS)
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
                let (a, b, w) = half_way(h);
                (
                    add(add(root, foot), ray),
                    bones(first + a, first + b, w, 0.0),
                    side,
                )
            });
        }
    }

    /// A fan of threads over each eye, `high` body lengths tall.
    fn cirri(&self, m: &mut ProcMesh, high: f32) {
        /// Half the angle of the fan (rad), half the width of its foot against its height, and how far it leans out.
        const FAN: f32 = 0.45;
        const FOOT: f32 = 0.12;
        const LEANS: f32 = 0.35;
        /// How deep it is rooted, against the radius of the eye.
        const ROOTED: f32 = 0.2;
        let [s, y, r] = self.eye;
        for side in [1.0_f32, -1.0] {
            let y = (y + (1.0 - ROOTED) * r).min(self.top(s) - ROOTED * r);
            let root = [side * self.breadth(s, y), y, FRONT - s];
            fin(m, PART_CIRRUS, 20, 6, |u, h| {
                let v = 2.0 * u - 1.0;
                let long = h * high * (1.0 - 0.35 * v * v);
                let turn = FAN * v;
                let p = [
                    side * LEANS * long,
                    long * turn.cos(),
                    FOOT * high * v + long * turn.sin(),
                ];
                (add(root, p), bones(0, 0, 0.0, 0.0), side)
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
        if let Some(high) = self.cirri {
            self.cirri(&mut m, high);
        }
        debug_assert!(m.validate().is_ok());
        m
    }

    /// Distance (in body lengths) from the skin of a straight fish to `p`: see
    /// [`crate::fish::body_distance`].
    pub fn body_distance(&self, p: V3) -> f32 {
        distance_to(p, self.end, |s| {
            [self.top(s), self.bottom(s), self.width(s)]
        })
    }

    /// See [`crate::fish::flank`].
    pub fn flank(&self, s: f32, side: f32) -> (V3, V3) {
        /// Where between belly (0) and back (1) a cleaner holds on, and step to either side for the slope.
        const HOLD: f32 = 0.62;
        const STEP: f32 = 0.01;
        let y = lerp(self.bottom(s), self.top(s), HOLD);
        let at = |s: f32, y: f32| [side * self.breadth(s, y), y, FRONT - s];
        let along = sub(at(s + STEP, y), at(s - STEP, y));
        let up = sub(at(s, y + STEP), at(s, y - STEP));
        let n = normalize(crate::proc_mesh::cross(up, along));
        (at(s, y), scale3(n, (n[0] * side).signum()))
    }
}

/// Yellow tang, *Zebrasoma flavescens*.
pub static YELLOW_TANG: Plan = Plan {
    top: &[
        (0.000, 0.0120),
        (0.020, 0.0290),
        (0.050, 0.0540),
        (0.080, 0.0790),
        (0.107, 0.1120),
        (0.130, 0.1600),
        (0.150, 0.1970),
        (0.170, 0.2270),
        (0.190, 0.2490),
        (0.220, 0.2720),
        (0.280, 0.2990),
        (0.360, 0.3130),
        (0.440, 0.3060),
        (0.520, 0.2840),
        (0.600, 0.2440),
        (0.660, 0.1940),
        (0.710, 0.1240),
        (0.745, 0.0720),
        (0.775, 0.0500),
        (0.810, 0.0460),
    ],
    bottom: &[
        (0.000, -0.0120),
        (0.026, -0.0300),
        (0.080, -0.0380),
        (0.110, -0.0540),
        (0.140, -0.0860),
        (0.177, -0.1300),
        (0.250, -0.1820),
        (0.340, -0.2160),
        (0.420, -0.2260),
        (0.500, -0.2180),
        (0.580, -0.1880),
        (0.650, -0.1350),
        (0.700, -0.0820),
        (0.740, -0.0460),
        (0.780, -0.0360),
        (0.810, -0.0360),
    ],
    width: &[
        (0.000, 0.0110),
        (0.030, 0.0200),
        (0.080, 0.0310),
        (0.130, 0.0450),
        (0.200, 0.0630),
        (0.300, 0.0740),
        (0.400, 0.0760),
        (0.500, 0.0680),
        (0.600, 0.0520),
        (0.680, 0.0340),
        (0.740, 0.0200),
        (0.780, 0.0120),
        (0.810, 0.0020),
    ],
    end: 0.805,
    tall: 1.0,
    keel: 1.12,
    snout: 0.0,
    mouth: [0.022, -0.012],
    eye: [0.161, 0.141, 0.030],
    gill: [0.225, 0.02, -0.11, 0.14],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.190, 0.196, 0.256],
                [0.225, 0.250, 0.314],
                [0.280, 0.335, 0.370],
                [0.340, 0.420, 0.402],
                [0.410, 0.510, 0.424],
                [0.480, 0.600, 0.427],
                [0.550, 0.680, 0.400],
                [0.610, 0.735, 0.340],
                [0.660, 0.772, 0.262],
                [0.700, 0.797, 0.175],
                [0.735, 0.806, 0.095],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.370, 0.375, -0.224],
                [0.420, 0.450, -0.262],
                [0.480, 0.530, -0.283],
                [0.540, 0.610, -0.291],
                [0.600, 0.690, -0.280],
                [0.650, 0.750, -0.236],
                [0.690, 0.793, -0.170],
                [0.720, 0.810, -0.105],
                [0.745, 0.803, -0.054],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.785, 1.000, 0.150],
                [0.785, 0.995, 0.100],
                [0.785, 0.987, 0.050],
                [0.785, 0.984, 0.005],
                [0.785, 0.987, -0.045],
                [0.785, 0.993, -0.095],
                [0.785, 0.997, -0.140],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.235, -0.005],
        foot: 0.022,
        long: 0.195,
        down: 0.35,
        fan: 0.55,
        lead: 0.45,
        round: 0.10,
        out: 0.34,
    },
    pelvic: Paired {
        root: [0.270, -0.180],
        foot: 0.012,
        long: 0.135,
        down: 0.45,
        fan: 0.24,
        lead: -0.35,
        round: 0.10,
        out: 0.08,
    },
    neck: 0.27,
    link: 0.062,
    cirri: None,
};

/// Purple tang, *Zebrasoma xanthurum*: lower than the yellow one, with fins cut off square.
pub static PURPLE_TANG: Plan = Plan {
    top: &[
        (0.000, 0.0100),
        (0.020, 0.0260),
        (0.045, 0.0460),
        (0.070, 0.0740),
        (0.094, 0.1050),
        (0.118, 0.1420),
        (0.142, 0.1750),
        (0.165, 0.2060),
        (0.190, 0.2310),
        (0.230, 0.2500),
        (0.300, 0.2620),
        (0.370, 0.2640),
        (0.440, 0.2580),
        (0.520, 0.2360),
        (0.590, 0.1960),
        (0.650, 0.1460),
        (0.710, 0.0880),
        (0.745, 0.0560),
        (0.775, 0.0440),
        (0.810, 0.0440),
    ],
    bottom: &[
        (0.000, -0.0120),
        (0.034, -0.0220),
        (0.070, -0.0360),
        (0.094, -0.0540),
        (0.125, -0.0900),
        (0.154, -0.1220),
        (0.200, -0.1620),
        (0.260, -0.1880),
        (0.334, -0.2010),
        (0.454, -0.2020),
        (0.550, -0.1860),
        (0.635, -0.1440),
        (0.700, -0.0800),
        (0.740, -0.0460),
        (0.780, -0.0360),
        (0.810, -0.0360),
    ],
    eye: [0.166, 0.114, 0.028],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.180, 0.186, 0.232],
                [0.220, 0.250, 0.281],
                [0.280, 0.340, 0.301],
                [0.340, 0.420, 0.312],
                [0.410, 0.510, 0.313],
                [0.480, 0.600, 0.299],
                [0.550, 0.680, 0.268],
                [0.610, 0.745, 0.226],
                [0.660, 0.782, 0.176],
                [0.700, 0.790, 0.120],
                [0.735, 0.785, 0.072],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.360, 0.365, -0.206],
                [0.420, 0.450, -0.232],
                [0.480, 0.540, -0.246],
                [0.540, 0.630, -0.244],
                [0.600, 0.720, -0.232],
                [0.650, 0.785, -0.208],
                [0.690, 0.795, -0.150],
                [0.720, 0.792, -0.095],
                [0.745, 0.780, -0.050],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.785, 1.000, 0.140],
                [0.785, 0.998, 0.090],
                [0.785, 0.988, 0.045],
                [0.785, 0.984, 0.000],
                [0.785, 0.982, -0.045],
                [0.785, 0.980, -0.090],
                [0.785, 0.972, -0.140],
            ],
        },
    ],
    pelvic: Paired {
        root: [0.270, -0.172],
        ..YELLOW_TANG.pelvic
    },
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
    eye: [0.112, 0.058, 0.028],
    gill: [0.262, -0.020, -0.120, 0.100],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.225, 0.235, 0.182],
                [0.255, 0.275, 0.222],
                [0.300, 0.335, 0.246],
                [0.360, 0.410, 0.250],
                [0.420, 0.478, 0.240],
                [0.475, 0.530, 0.206],
                [0.520, 0.565, 0.186],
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
    cirri: None,
};

/// Lyretail anthias, *Pseudanthias squamipinnis*.
pub static ANTHIAS: Plan = Plan {
    top: &[
        (0.0000, 0.0040),
        (0.0188, 0.0280),
        (0.0470, 0.0620),
        (0.0940, 0.1050),
        (0.1410, 0.1380),
        (0.1880, 0.1580),
        (0.2444, 0.1700),
        (0.3102, 0.1710),
        (0.3948, 0.1580),
        (0.4700, 0.1330),
        (0.5358, 0.1000),
        (0.5922, 0.0670),
        (0.6392, 0.0520),
        (0.6956, 0.0520),
        (0.7520, 0.0560),
    ],
    bottom: &[
        (0.0000, -0.0080),
        (0.0188, -0.0300),
        (0.0470, -0.0580),
        (0.0940, -0.0900),
        (0.1410, -0.1070),
        (0.1880, -0.1160),
        (0.2820, -0.1220),
        (0.3760, -0.1180),
        (0.4418, -0.1050),
        (0.5170, -0.0800),
        (0.5828, -0.0620),
        (0.6580, -0.0560),
        (0.7520, -0.0580),
    ],
    width: &[
        (0.0000, 0.0140),
        (0.0376, 0.0360),
        (0.0940, 0.0530),
        (0.1692, 0.0650),
        (0.2632, 0.0670),
        (0.3760, 0.0580),
        (0.4888, 0.0420),
        (0.6016, 0.0270),
        (0.6768, 0.0170),
        (0.7238, 0.0090),
        (0.7520, 0.0020),
    ],
    end: 0.748,
    tall: 0.90,
    keel: 1.0,
    snout: -0.002,
    mouth: [0.04, -0.026],
    eye: [0.082, 0.034, 0.030],
    gill: [0.221, 0.010, -0.100, 0.090],
    median: &[
        Median {
            part: PART_DORSAL2,
            rays: &[
                [0.183, 0.188, 0.160],
                [0.211, 0.240, 0.182],
                [0.254, 0.301, 0.194],
                [0.301, 0.362, 0.190],
                [0.357, 0.423, 0.177],
                [0.414, 0.484, 0.160],
                [0.465, 0.536, 0.141],
                [0.508, 0.587, 0.134],
                [0.545, 0.644, 0.139],
                [0.578, 0.672, 0.128],
                [0.602, 0.658, 0.078],
            ],
        },
        Median {
            part: PART_ANAL,
            rays: &[
                [0.418, 0.423, -0.116],
                [0.446, 0.479, -0.142],
                [0.484, 0.536, -0.162],
                [0.522, 0.597, -0.171],
                [0.555, 0.649, -0.156],
                [0.573, 0.649, -0.112],
                [0.592, 0.625, -0.066],
            ],
        },
        Median {
            part: PART_CAUDAL,
            rays: &[
                [0.720, 1.000, 0.190],
                [0.720, 0.945, 0.172],
                [0.720, 0.880, 0.135],
                [0.720, 0.832, 0.082],
                [0.720, 0.812, 0.030],
                [0.720, 0.808, 0.000],
                [0.720, 0.812, -0.030],
                [0.720, 0.832, -0.082],
                [0.720, 0.880, -0.135],
                [0.720, 0.945, -0.172],
                [0.720, 1.000, -0.190],
            ],
        },
    ],
    pectoral: Paired {
        root: [0.226, -0.018],
        foot: 0.022,
        long: 0.215,
        down: 0.22,
        fan: 0.42,
        lead: 0.10,
        round: 0.22,
        out: 0.42,
    },
    pelvic: Paired {
        root: [0.202, -0.108],
        foot: 0.012,
        long: 0.225,
        down: 0.50,
        fan: 0.16,
        lead: 0.45,
        round: 0.10,
        out: 0.14,
    },
    neck: 0.24,
    link: 0.056,
    cirri: None,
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
        (0.5000, 0.0590),
        (0.5600, 0.0420),
        (0.6200, 0.0390),
        (0.6900, 0.0420),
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
        (0.5000, -0.0760),
        (0.5600, -0.0490),
        (0.6300, -0.0390),
        (0.6900, -0.0420),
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
    cirri: None,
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
    tall: 0.95,
    keel: 1.0,
    snout: -0.004,
    mouth: [0.036, -0.02],
    eye: [0.110, 0.012, 0.034],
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
    cirri: None,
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
