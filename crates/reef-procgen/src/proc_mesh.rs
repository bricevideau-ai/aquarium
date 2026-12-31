//! Small engine-neutral triangle mesh container shared by the render-only generators
//! (gastropod shells and bodies, visual rock remesh). The Godot crate converts it to `ArrayMesh`.

/// Indexed triangle mesh with the per-vertex channels the viewer shaders read.
#[derive(Clone, Debug, Default)]
pub struct ProcMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Primary texture coordinates.
    pub uvs: Vec<[f32; 2]>,
    /// Secondary channel: meaning depends on the generator (documented there).
    pub uv2s: Vec<[f32; 2]>,
    /// Linear RGBA vertex colour.
    pub colors: Vec<[f32; 4]>,
    /// Triangle list, counter-clockwise when seen from the side the normal points to.
    pub indices: Vec<u32>,
}

impl ProcMesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn push_vertex(
        &mut self,
        p: [f32; 3],
        n: [f32; 3],
        uv: [f32; 2],
        uv2: [f32; 2],
        c: [f32; 4],
    ) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(p);
        self.normals.push(n);
        self.uvs.push(uv);
        self.uv2s.push(uv2);
        self.colors.push(c);
        i
    }

    /// Push a triangle, flipping it if needed so its winding agrees with the vertex normals
    /// (counter-clockwise seen from outside).
    pub fn push_tri_oriented(&mut self, a: u32, b: u32, c: u32) {
        let pa = self.positions[a as usize];
        let pb = self.positions[b as usize];
        let pc = self.positions[c as usize];
        let fn_ = cross(sub(pb, pa), sub(pc, pa));
        let na = self.normals[a as usize];
        let nb = self.normals[b as usize];
        let nc = self.normals[c as usize];
        let navg = [
            na[0] + nb[0] + nc[0],
            na[1] + nb[1] + nc[1],
            na[2] + nb[2] + nc[2],
        ];
        if dot(fn_, navg) >= 0.0 {
            self.indices.extend_from_slice(&[a, b, c]);
        } else {
            self.indices.extend_from_slice(&[a, c, b]);
        }
    }

    /// Append another mesh, offsetting its indices.
    pub fn append(&mut self, other: &ProcMesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.uv2s.extend_from_slice(&other.uv2s);
        self.colors.extend_from_slice(&other.colors);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// Apply `f` to every position and the matching rotation `r` (3x3, row-major) to normals.
    pub fn transform(&mut self, r: [[f32; 3]; 3], scale: f32, offset: [f32; 3]) {
        for p in &mut self.positions {
            let q = mat_vec(r, *p);
            *p = [
                q[0] * scale + offset[0],
                q[1] * scale + offset[1],
                q[2] * scale + offset[2],
            ];
        }
        for n in &mut self.normals {
            *n = normalize(mat_vec(r, *n));
        }
    }

    /// Axis-aligned bounds `(min, max)`.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    /// Check structural validity: finite data, matching channel lengths, indices in range.
    pub fn validate(&self) -> Result<(), String> {
        let n = self.positions.len();
        if self.normals.len() != n
            || self.uvs.len() != n
            || self.uv2s.len() != n
            || self.colors.len() != n
        {
            return Err("channel length mismatch".into());
        }
        if !self.indices.len().is_multiple_of(3) {
            return Err("index count not a multiple of 3".into());
        }
        if let Some(bad) = self.indices.iter().find(|&&i| i as usize >= n) {
            return Err(format!("index {bad} out of range {n}"));
        }
        for (i, p) in self.positions.iter().enumerate() {
            if !p.iter().all(|v| v.is_finite()) {
                return Err(format!("non-finite position at {i}"));
            }
            let nn = self.normals[i];
            let len = dot(nn, nn).sqrt();
            if !len.is_finite() || (len - 1.0).abs() > 1e-2 {
                return Err(format!("bad normal at {i}: {nn:?}"));
            }
        }
        Ok(())
    }
}

#[inline]
pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

/// `a` at length 1; no length stays no length.
#[inline]
pub fn direction(a: [f32; 3]) -> [f32; 3] {
    let l = length(a).max(1e-9);
    a.map(|v| v / l)
}

/// `a` at length 1, or up if it has none.
#[inline]
pub fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = length(a);
    if l > 1e-20 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

#[inline]
pub fn mat_vec(r: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [dot(r[0], v), dot(r[1], v), dot(r[2], v)]
}

#[inline]
pub fn mat_mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    m
}

/// Rotation about the X axis by `a` radians (row-major).
pub fn rot_x(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// Rotation about the Y axis by `a` radians (row-major).
pub fn rot_y(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// Rotation about the Z axis by `a` radians (row-major).
pub fn rot_z(a: f32) -> [[f32; 3]; 3] {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// Turn from one organ to the next that spreads them most evenly, as in a sunflower (rad; the golden angle,
/// 137.5 degrees), and the same as part of a full turn.
pub const GOLDEN_ANGLE: f32 = 2.399_963;
pub const GOLDEN_TURN: f32 = 0.381_966;
/// Its multiples, without the whole numbers, spread evenly over 0..1 (the golden ratio less 1).
pub const GOLDEN_SHARE: f32 = 0.618_034;

/// An axis that is not along the unit vector `n`, to start a frame from.
pub fn not_along(n: [f32; 3]) -> [f32; 3] {
    const ALONG: f32 = 0.9;
    if n[1].abs() < ALONG {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    }
}

/// Place `t` (0..1) along a curve that leaves `from` towards `knee` and arrives at `to` from there (a
/// quadratic Bezier curve).
pub fn bow(from: [f32; 3], knee: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    let u = 1.0 - t;
    add(
        add(scale3(from, u * u), scale3(knee, 2.0 * u * t)),
        scale3(to, t * t),
    )
}

/// Two unit vectors square to `dir` and to each other, for the ring of a round organ that points that way.
pub fn across(dir: [f32; 3]) -> [[f32; 3]; 2] {
    const UPRIGHT: f32 = 0.8;
    let beside = if dir[1].abs() < UPRIGHT {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let a = normalize(cross(dir, beside));
    [a, cross(dir, a)]
}

/// Smooth curve through `at` (cubic Hermite).
pub fn profile(s: f32, at: &[(f32, f32)]) -> f32 {
    let k = at
        .iter()
        .rposition(|p| p.0 <= s)
        .unwrap_or(0)
        .min(at.len() - 2);
    let (a, b) = (at[k], at[k + 1]);
    let slope = |i: usize| {
        let (lo, hi) = (at[i.saturating_sub(1)], at[(i + 1).min(at.len() - 1)]);
        (hi.1 - lo.1) / (hi.0 - lo.0)
    };
    let h = b.0 - a.0;
    let t = ((s - a.0) / h).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
        + (t3 - 2.0 * t2 + t) * h * slope(k)
        + (3.0 * t2 - 2.0 * t3) * b.1
        + (t3 - t2) * h * slope(k + 1)
}

/// The way in which `distance` grows at `p`, not of length one.
pub fn uphill(distance: &dyn Fn([f32; 3]) -> f32, p: [f32; 3]) -> [f32; 3] {
    /// Step to either side: skims over the finest pits of the rock (m).
    const STEP_M: f32 = 0.0015;
    std::array::from_fn(|k| {
        let (mut a, mut b) = (p, p);
        a[k] += STEP_M;
        b[k] -= STEP_M;
        distance(a) - distance(b)
    })
}

/// Regular grid of vertices (`rows x cols`, row-major) to triangles. `wrap_cols` closes each row
/// into a loop. Orientation follows the vertex normals.
pub fn grid_indices(mesh: &mut ProcMesh, base: u32, rows: usize, cols: usize, wrap_cols: bool) {
    let col_quads = if wrap_cols { cols } else { cols - 1 };
    for r in 0..rows - 1 {
        for c in 0..col_quads {
            let c1 = (c + 1) % cols;
            let i00 = base + (r * cols + c) as u32;
            let i01 = base + (r * cols + c1) as u32;
            let i10 = base + ((r + 1) * cols + c) as u32;
            let i11 = base + ((r + 1) * cols + c1) as u32;
            mesh.push_tri_oriented(i00, i10, i11);
            mesh.push_tri_oriented(i00, i11, i01);
        }
    }
}

/// Recompute normals of a `rows x cols` vertex grid from its positions by central differences.
/// `sign` flips them; `wrap_cols` treats columns as periodic.
pub fn grid_normals(
    pos: &[[f32; 3]],
    rows: usize,
    cols: usize,
    wrap_cols: bool,
    sign: f32,
) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0, 1.0, 0.0]; rows * cols];
    for r in 0..rows {
        let r0 = r.saturating_sub(1);
        let r1 = (r + 1).min(rows - 1);
        for c in 0..cols {
            let (c0, c1) = if wrap_cols {
                ((c + cols - 1) % cols, (c + 1) % cols)
            } else {
                (c.saturating_sub(1), (c + 1).min(cols - 1))
            };
            let du = sub(pos[r1 * cols + c], pos[r0 * cols + c]);
            let dv = sub(pos[r * cols + c1], pos[r * cols + c0]);
            let n = cross(du, dv);
            if length(n) > 1e-24 {
                out[r * cols + c] = scale3(normalize(n), sign);
            } else if r > 0 {
                out[r * cols + c] = out[(r - 1) * cols + c];
            }
        }
    }
    out
}

/// Unit icosphere with `subdiv` midpoint subdivisions (indexed; normals = positions).
pub fn icosphere(subdiv: usize) -> ProcMesh {
    // The corners and faces of an icosahedron, from three rectangles in the golden ratio
    let phi = (1.0 + 5.0f32.sqrt()) * 0.5;
    let mut pos: Vec<[f32; 3]> = [
        [-1.0, phi, 0.0],
        [1.0, phi, 0.0],
        [-1.0, -phi, 0.0],
        [1.0, -phi, 0.0],
        [0.0, -1.0, phi],
        [0.0, 1.0, phi],
        [0.0, -1.0, -phi],
        [0.0, 1.0, -phi],
        [phi, 0.0, -1.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, -1.0],
        [-phi, 0.0, 1.0],
    ]
    .iter()
    .map(|p| normalize(*p))
    .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..subdiv {
        let mut cache = std::collections::HashMap::new();
        let mut mid = |a: u32, b: u32, pos: &mut Vec<[f32; 3]>| -> u32 {
            let key = (a.min(b), a.max(b));
            *cache.entry(key).or_insert_with(|| {
                let p = normalize(scale3(add(pos[a as usize], pos[b as usize]), 0.5));
                pos.push(p);
                (pos.len() - 1) as u32
            })
        };
        let mut next = Vec::with_capacity(faces.len() * 4);
        for f in &faces {
            let ab = mid(f[0], f[1], &mut pos);
            let bc = mid(f[1], f[2], &mut pos);
            let ca = mid(f[2], f[0], &mut pos);
            next.push([f[0], ab, ca]);
            next.push([f[1], bc, ab]);
            next.push([f[2], ca, bc]);
            next.push([ab, bc, ca]);
        }
        faces = next;
    }
    let mut mesh = ProcMesh::default();
    for p in &pos {
        mesh.push_vertex(*p, *p, [0.0, 0.0], [0.0, 0.0], [1.0; 4]);
    }
    for f in faces {
        mesh.push_tri_oriented(f[0], f[1], f[2]);
    }
    mesh
}
