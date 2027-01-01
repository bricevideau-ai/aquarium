//! Bridge for the water: inputs of the live flow, waves, drifting particles, arrows and streamlines.

use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

use reef_core::worker::Tweak;
use reef_core::{FlowSolveOptions, LiveFlowSetup, ReefWorld};
use reef_kernels::sdf_math::hash_u32;
use reef_kernels::{idx_3d, CellKind};

use crate::paint::{beside, colormap_viridis, cross3, normalize3, to_byte, SPREAD};
use crate::ReefController;

/// Fixed physical speed scale (m/s) for flow arrows & streamlines.
const FLOW_VIS_REF_SPEED_MS: f32 = 0.16;
/// Slower water than this has no arrow, and ends a streamline.
const STILL_MS: f32 = 0.0015;
/// Shortest arrow, and how much longer the longest is (m); length and half width of its head against that, and
/// brightness of its tail against the tip (RGB).
const ARROW_M: [f32; 2] = [0.008, 0.036];
const HEAD: [f32; 2] = [0.30, 0.16];
const TAIL_DARK: [f32; 3] = [0.45, 0.45, 0.55];
const N_FLOW_PARTICLES: usize = 420;

/// What the live water knows of the tank and its pumps, and what is newer and on its way.
#[derive(Default)]
pub(crate) struct LiveShape {
    revision: u32,
    known: Arc<ShapeBytes>,
    coming: Option<Receiver<NewShape>>,
    news: VecDeque<VarDictionary>,
}

struct NewShape {
    bytes: Arc<ShapeBytes>,
    /// What differs: which buffer, from which byte on, and the bytes.
    pieces: Vec<(&'static str, usize, Vec<u8>)>,
    /// `dt`, `u_scale` and `tau0`
    scales: [f32; 3],
}

/// The part of a [`LiveFlowSetup`] that changes as corals grow and sand moves, packed for the GPU.
#[derive(Default)]
struct ShapeBytes {
    cells: Vec<u8>,
    actuators: Vec<u8>,
    canopy: Vec<u8>,
}

/// Flags of a cell for `lbm_step.glsl`, which then has less to look up: nothing solid around it, and corals in it.
const OPEN: u32 = 1 << 24;
const THICKET: u32 = 1 << 25;

/// Whether the cell and all those around it are water or sand, none of them outside the lattice.
fn is_open(s: &LiveFlowSetup, i: usize) -> bool {
    const SOLID: u8 = CellKind::SolidRockOrGlass as u8;
    let (nx, ny) = (s.dims.nx as usize, s.dims.ny as usize);
    let c = [i % nx, i / nx % ny, i / (nx * ny)];
    let n = [nx, ny, s.dims.nz as usize];
    let inside = (0..3).all(|a| c[a] > 0 && c[a] + 1 < n[a]);
    inside
        && (c[2] - 1..c[2] + 2).all(|z| {
            (c[1] - 1..c[1] + 2).all(|y| {
                let from = nx * (y + ny * z) + c[0] - 1;
                s.cell_kind[from..from + 3].iter().all(|k| *k != SOLID)
            })
        })
}

impl ShapeBytes {
    fn of(s: &LiveFlowSetup) -> Self {
        let cell = |i: usize| {
            let drag = to_byte(s.brinkman_drag[i]) as u32;
            let mut word = s.cell_kind[i] as u32 | (s.actuator_pump[i] as u32) << 8 | drag << 16;
            if is_open(s, i) {
                word |= OPEN;
            }
            if s.canopy[i][..3].iter().any(|d| *d > 0.0) {
                word |= THICKET;
            }
            word.to_le_bytes()
        };
        let vec4 = |v: &[[f32; 4]]| v.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        Self {
            cells: (0..s.dims.len()).flat_map(cell).collect(),
            actuators: vec4(&s.actuator),
            canopy: vec4(&s.canopy),
        }
    }

    fn each(&self) -> [(&'static str, &[u8]); 3] {
        [
            ("cells", &self.cells),
            ("actuators", &self.actuators),
            ("canopy", &self.canopy),
        ]
    }

    /// Where this differs from `old`, in pieces that a picture can send to the graphics card.
    fn beyond(&self, old: &Self) -> Vec<(&'static str, usize, Vec<u8>)> {
        const PIECE: usize = 1 << 19;
        let mut out = vec![];
        for ((name, new), (_, old)) in self.each().into_iter().zip(old.each()) {
            for (k, piece) in new.chunks(PIECE).enumerate() {
                let from = k * PIECE;
                if old.get(from..from + piece.len()) != Some(piece) {
                    out.push((name, from, piece.to_vec()));
                }
            }
        }
        out
    }
}

fn pumps_of(world: &ReefWorld) -> VarArray {
    let pumps = world.config.pumps.iter();
    pumps.map(|p| crate::pumps::dict(p).to_variant()).collect()
}

fn live_setup(world: &ReefWorld, refine: i32) -> LiveFlowSetup {
    reef_core::live_flow_setup(
        &world.baked,
        &world.config.pumps,
        world.upkeep.shape(),
        &world.flow,
        FlowSolveOptions::default().smagorinsky_cs,
        refine.max(1) as u32,
    )
}

#[godot_api(secondary)]
impl ReefController {
    /// Inputs for the viewer's live (time-resolved) GPU LBM: the same lattice and pump forcing as
    /// the simulation, `refine` times finer. Empty when no tank is loaded. Keys: `nx ny nz dx`
    /// `origin` (Vector3), `dt`, `u_scale`, `tau0`, `cs`, `canopy` (vec4 f32 per cell, drag of the corals), `cells` (u32 per cell: kind | pump << 8 |
    /// drag * 255 << 16 | `OPEN` | `THICKET`), `actuators` (vec4 f32 per cell), `init_velocity` (vec4 f32 per cell,
    /// lattice units), `water_surface_y`, `pumps` (as in `get_pumps`).
    #[func]
    fn live_flow_setup(&mut self, refine: i32) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(world) = self.sim.view.as_ref() else {
            return d;
        };
        let revision = world.upkeep.revision;
        let s = live_setup(world, refine);
        let n = s.dims.len();
        let bytes = ShapeBytes::of(&s);
        let mut init: Vec<u8> = Vec::with_capacity(n * 16);
        for i in 0..n {
            let u = s.init_velocity[i];
            for v in [u[0], u[1], u[2], 1.0] {
                init.extend_from_slice(&v.to_le_bytes());
            }
        }
        d.set("nx", s.dims.nx as i64);
        d.set("ny", s.dims.ny as i64);
        d.set("nz", s.dims.nz as i64);
        d.set("dx", s.dims.dx);
        d.set(
            "origin",
            Vector3::new(s.dims.origin[0], s.dims.origin[1], s.dims.origin[2]),
        );
        d.set("dt", s.dt_s);
        d.set("u_scale", s.u_scale);
        d.set("tau0", s.tau0);
        d.set("cs", s.smagorinsky_cs);
        for (name, bytes) in bytes.each() {
            d.set(name, &PackedByteArray::from(bytes));
        }
        d.set("init_velocity", &PackedByteArray::from(init.as_slice()));
        d.set("water_surface_y", world.config.dimensions.water_surface_y);
        d.set("tank_x", world.config.dimensions.length_x);
        d.set("tank_z", world.config.dimensions.depth_z);
        d.set("pumps", &pumps_of(world));
        d.set("wave", &wave_dict(world.wave()));
        self.live_shape = LiveShape {
            revision,
            known: Arc::new(bytes),
            ..LiveShape::default()
        };
        d
    }

    /// What is new for the live water since `live_flow_setup`, one piece at a time: `bytes` of the `buffer` `cells`,
    /// `actuators` or `canopy` `from` there on, and at last the new values of `dt`, `u_scale`, `tau0` and `pumps`. Empty
    /// if there is nothing. Worked out on a helper thread; call every frame.
    #[func]
    fn poll_live_shape(&mut self, refine: i32) -> VarDictionary {
        let Some(world) = self.sim.view.as_ref() else {
            return VarDictionary::new();
        };
        let live = &mut self.live_shape;
        if let Some(rx) = &live.coming {
            match rx.try_recv() {
                Ok(new) => {
                    live.known = new.bytes;
                    for (buffer, from, bytes) in new.pieces {
                        let mut d = VarDictionary::new();
                        d.set("buffer", buffer);
                        d.set("from", from as i64);
                        d.set("bytes", &PackedByteArray::from(bytes));
                        live.news.push_back(d);
                    }
                    let mut d = VarDictionary::new();
                    for (name, v) in ["dt", "u_scale", "tau0"].into_iter().zip(new.scales) {
                        d.set(name, v);
                    }
                    d.set("pumps", &pumps_of(world));
                    live.news.push_back(d);
                    live.coming = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => live.coming = None,
            }
        } else if live.news.is_empty() && live.revision != world.upkeep.revision {
            live.revision = world.upkeep.revision;
            let (tx, rx) = channel();
            let (world, known) = (self.sim.copy(), live.known.clone());
            std::thread::spawn(move || {
                reef_core::threads::step_back();
                if let Ok(world) = world.recv() {
                    let s = live_setup(&world, refine);
                    let bytes = ShapeBytes::of(&s);
                    let _ = tx.send(NewShape {
                        pieces: bytes.beyond(&known),
                        bytes: Arc::new(bytes),
                        scales: [s.dt_s, s.u_scale, s.tau0],
                    });
                }
            });
            live.coming = Some(rx);
        }
        live.news.pop_front().unwrap_or_default()
    }

    /// Fit, change or remove the wave box: a standing wave of `amplitude_mm` at the end walls
    /// (at resonance), `mode` 1 (single) or 2 (double), along the tank's length or (`along_z`)
    /// front to back, driven at its resonant period. `amplitude_mm <= 0` removes it. Returns the
    /// wave's parameters for the live water (see `live_flow_setup`'s `wave`).
    #[func]
    fn set_wavebox(&mut self, amplitude_mm: f32, mode: i32, along_z: bool) -> VarDictionary {
        let cfg = (amplitude_mm > 0.0).then(|| reef_core::WaveBoxConfig {
            amplitude_m: amplitude_mm * 1e-3,
            mode: mode.clamp(1, 4) as u32,
            along_z,
            period_s: None,
        });
        self.sim.tweak(Tweak::WaveBox(cfg));
        wave_dict(self.sim.view.as_ref().and_then(|w| w.wave()))
    }

    /// Return surface agitation scale (`0..1`) for driving animated water-surface ripple intensity.
    #[func]
    fn get_surface_agitation_norm(&self) -> f32 {
        /// Speed under the surface that counts as 1, and the limits; before there is a tank, `USUAL`.
        const BRISK_MS: f32 = 0.06;
        const CALMEST: f32 = 0.12;
        const WILDEST: f32 = 1.5;
        const USUAL: f32 = 0.25;
        let Some(world) = self.sim.view.as_ref() else {
            return USUAL;
        };
        let mean_agit = world.flow.surface_agitation_ms.iter().copied().sum::<f32>()
            / world.flow.surface_agitation_ms.len().max(1) as f32;
        (mean_agit / BRISK_MS).clamp(CALMEST, WILDEST)
    }

    /// Advect 420 real-time marine-snow / micro-bubble tracer particles through the cached 3D LBM
    /// velocity field (with subtle LES turbulent jitter) and return their current `PackedVector3Array`.
    #[func]
    fn advance_flow_particles(&mut self, dt_real_s: f32) -> PackedVector3Array {
        /// Longest time (s) that they drift in one go.
        const LONGEST_S: f32 = 0.05;
        /// The eddies that the flow leaves out shake a particle by the root of `SHAKE` times their viscosity
        /// (m/s), within these limits.
        const SHAKE: f32 = 25.0;
        const SHAKEN_MS: [f32; 2] = [0.001, 0.015];
        /// A particle this near to the glass, or to sand and surface, starts anew elsewhere (m), as does this share
        /// of the others in each frame.
        const AT_GLASS_M: f32 = 0.01;
        const AT_SAND_M: f32 = 0.008;
        const RENEWED: f32 = 0.003;
        let mut out = PackedVector3Array::new();
        let Some(world) = self.sim.view.as_ref() else {
            return out;
        };
        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let tank = world.config.dimensions;
        // True 1x real-time physical advection matching the cached 3D LBM velocity field
        let dt = dt_real_s.clamp(0.0, LONGEST_S);

        for p in &mut self.particle_pos {
            let mut respawn = false;
            if let Some((ix, iy, iz)) = dims.world_to_cell(*p) {
                let idx = idx_3d(ix, iy, iz, nx, ny);
                let kind = CellKind::from_u8(world.flow.cell_kind[idx]);
                if kind == CellKind::SolidRockOrGlass || kind == CellKind::PorousSand {
                    respawn = true;
                } else {
                    let vx = world.flow.vel_x[idx];
                    let vy = world.flow.vel_y[idx];
                    let vz = world.flow.vel_z[idx];
                    let jitter = (world.flow.nu_turb[idx] * SHAKE)
                        .sqrt()
                        .clamp(SHAKEN_MS[0], SHAKEN_MS[1]);
                    let jx = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    let jy = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    let jz = (next_rand(&mut self.particle_rng) - 0.5) * jitter;
                    p[0] += (vx + jx) * dt;
                    p[1] += (vy + jy) * dt;
                    p[2] += (vz + jz) * dt;

                    let ys = world.sand.height_at(
                        p[0].clamp(0.0, tank.length_x),
                        p[2].clamp(0.0, tank.depth_z),
                    );
                    if p[0] <= AT_GLASS_M
                        || p[0] >= tank.length_x - AT_GLASS_M
                        || p[2] <= AT_GLASS_M
                        || p[2] >= tank.depth_z - AT_GLASS_M
                        || p[1] <= ys + AT_SAND_M
                        || p[1] >= tank.water_surface_y - AT_SAND_M
                    {
                        respawn = true;
                    }
                }
            } else {
                respawn = true;
            }

            if respawn || next_rand(&mut self.particle_rng) < RENEWED {
                *p = random_fluid_point(world, &mut self.particle_rng);
            }
            out.push(Vector3::new(p[0], p[1], p[2]));
        }
        out
    }

    #[func]
    fn build_flow_vectors_mesh(&self, stride: i32) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };
        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let step = stride.max(2) as usize;

        let mut verts = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();

        for iz in (2..nz - 1).step_by(step) {
            for iy in (2..ny - 1).step_by(step) {
                for ix in (2..nx - 1).step_by(step) {
                    let idx = idx_3d(ix, iy, iz, nx, ny);
                    if CellKind::from_u8(world.flow.cell_kind[idx]) != CellKind::Fluid {
                        continue;
                    }
                    let vm = world.flow.vel_mag[idx];
                    if vm < STILL_MS {
                        continue;
                    }
                    let c = dims.cell_center(ix, iy, iz);
                    let dir = [
                        world.flow.vel_x[idx] / vm,
                        world.flow.vel_y[idx] / vm,
                        world.flow.vel_z[idx] / vm,
                    ];
                    let norm_v = (vm / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0);
                    let visual_t = norm_v.sqrt();
                    let len = ARROW_M[0] + visual_t * ARROW_M[1];
                    let tip = [
                        c[0] + dir[0] * len,
                        c[1] + dir[1] * len,
                        c[2] + dir[2] * len,
                    ];

                    let col = colormap_viridis(visual_t);
                    let tail_col = Color::from_rgb(
                        col.r * TAIL_DARK[0],
                        col.g * TAIL_DARK[1],
                        col.b * TAIL_DARK[2],
                    );

                    verts.push(Vector3::new(c[0], c[1], c[2]));
                    verts.push(Vector3::new(tip[0], tip[1], tip[2]));
                    colors.push(tail_col);
                    colors.push(col);

                    let side = normalize3(cross3(dir, beside(dir)));
                    let head_back = len * HEAD[0];
                    let head_w = len * HEAD[1];
                    for s in [-1.0_f32, 1.0_f32] {
                        let fin = [
                            tip[0] - dir[0] * head_back + side[0] * head_w * s,
                            tip[1] - dir[1] * head_back + side[1] * head_w * s,
                            tip[2] - dir[2] * head_back + side[2] * head_w * s,
                        ];
                        verts.push(Vector3::new(tip[0], tip[1], tip[2]));
                        verts.push(Vector3::new(fin[0], fin[1], fin[2]));
                        colors.push(col);
                        colors.push(col);
                    }
                }
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::LINES, &arrays);
        mesh
    }

    #[func]
    fn build_streamlines_mesh(&self) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(world) = self.sim.view.as_ref() else {
            return mesh;
        };

        // Lines start at every pump: this far ahead of it, one in the middle and more on a ring around that (m)
        const AHEAD_M: f32 = 0.055;
        const RING_M: f32 = 0.010;
        const ON_RING: usize = 6;
        // And all over the tank: shares of its length, and heights and depths (m)
        const ACROSS: [f32; 4] = [0.22, 0.42, 0.62, 0.82];
        const HEIGHTS_M: [f32; 3] = [0.15, 0.23, 0.31];
        const DEPTHS_M: [f32; 3] = [0.10, 0.20, 0.30];
        // Longest line; one that has gone `LEAVES` steps ends where it comes this near to a pump
        const STEP_M: f32 = 0.009;
        const STEPS: usize = 110;
        const LEAVES: usize = 10;
        const ENDS_M: f32 = 0.032;

        let dims = world.flow.lbm_dims;
        let nx = dims.nx as usize;
        let ny = dims.ny as usize;
        let nz = dims.nz as usize;
        let mut seeds: Vec<[f32; 3]> = Vec::new();

        for pump in &world.config.pumps {
            let p = pump.position;
            let d = pump.normalized_dir();
            let u_ax = normalize3(cross3(d, beside(d)));
            let v_ax = cross3(d, u_ax);
            for ring in [0.0_f32, RING_M] {
                let n_ang = if ring == 0.0 { 1 } else { ON_RING };
                for k in 0..n_ang {
                    let ang = k as f32 / n_ang as f32 * std::f32::consts::TAU;
                    let sx =
                        p[0] + d[0] * AHEAD_M + (u_ax[0] * ang.cos() + v_ax[0] * ang.sin()) * ring;
                    let sy =
                        p[1] + d[1] * AHEAD_M + (u_ax[1] * ang.cos() + v_ax[1] * ang.sin()) * ring;
                    let sz =
                        p[2] + d[2] * AHEAD_M + (u_ax[2] * ang.cos() + v_ax[2] * ang.sin()) * ring;
                    seeds.push([sx, sy, sz]);
                }
            }
        }

        for &fx in &ACROSS {
            for &fy in &HEIGHTS_M {
                for &fz in &DEPTHS_M {
                    seeds.push([fx * world.config.dimensions.length_x, fy, fz]);
                }
            }
        }

        let sample_vel = |pos: [f32; 3]| -> Option<[f32; 3]> {
            let fx = (pos[0] - dims.origin[0]) / dims.dx - 0.5;
            let fy = (pos[1] - dims.origin[1]) / dims.dx - 0.5;
            let fz = (pos[2] - dims.origin[2]) / dims.dx - 0.5;
            if fx < 0.0 || fy < 0.0 || fz < 0.0 {
                return None;
            }
            let ix0 = fx.floor() as usize;
            let iy0 = fy.floor() as usize;
            let iz0 = fz.floor() as usize;
            if ix0 + 1 >= nx || iy0 + 1 >= ny || iz0 + 1 >= nz {
                return None;
            }
            let tx = fx - ix0 as f32;
            let ty = fy - iy0 as f32;
            let tz = fz - iz0 as f32;

            let c_idx = idx_3d(
                (fx + 0.5).clamp(0.0, (nx - 1) as f32) as usize,
                (fy + 0.5).clamp(0.0, (ny - 1) as f32) as usize,
                (fz + 0.5).clamp(0.0, (nz - 1) as f32) as usize,
                nx,
                ny,
            );
            if CellKind::from_u8(world.flow.cell_kind[c_idx]) == CellKind::SolidRockOrGlass {
                return None;
            }

            let mut out = [0.0_f32; 3];
            for dz in 0..2 {
                let wz = if dz == 0 { 1.0 - tz } else { tz };
                for dy in 0..2 {
                    let wy = if dy == 0 { 1.0 - ty } else { ty };
                    for dx_i in 0..2 {
                        let wx = if dx_i == 0 { 1.0 - tx } else { tx };
                        let w = wx * wy * wz;
                        let i = idx_3d(ix0 + dx_i, iy0 + dy, iz0 + dz, nx, ny);
                        out[0] += w * world.flow.vel_x[i];
                        out[1] += w * world.flow.vel_y[i];
                        out[2] += w * world.flow.vel_z[i];
                    }
                }
            }
            Some(out)
        };

        let mut verts = PackedVector3Array::new();
        let mut colors = PackedColorArray::new();
        let ds = STEP_M;

        for seed in seeds {
            let mut p = seed;
            for step in 0..STEPS {
                if step > LEAVES
                    && world.config.pumps.iter().any(|pm| {
                        let dx = p[0] - pm.position[0];
                        let dy = p[1] - pm.position[1];
                        let dz = p[2] - pm.position[2];
                        dx * dx + dy * dy + dz * dz < ENDS_M * ENDS_M
                    })
                {
                    break;
                }
                let Some(v1) = sample_vel(p) else { break };
                let s1 = (v1[0] * v1[0] + v1[1] * v1[1] + v1[2] * v1[2]).sqrt();
                if s1 < STILL_MS {
                    break;
                }
                let mid = [
                    p[0] + (v1[0] / s1) * (0.5 * ds),
                    p[1] + (v1[1] / s1) * (0.5 * ds),
                    p[2] + (v1[2] / s1) * (0.5 * ds),
                ];
                let Some(v2) = sample_vel(mid) else { break };
                let s2 = (v2[0] * v2[0] + v2[1] * v2[1] + v2[2] * v2[2]).sqrt();
                if s2 < STILL_MS {
                    break;
                }
                let p_next = [
                    p[0] + (v2[0] / s2) * ds,
                    p[1] + (v2[1] / s2) * ds,
                    p[2] + (v2[2] / s2) * ds,
                ];
                let c1 = colormap_viridis((s1 / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0).sqrt());
                let c2 = colormap_viridis((s2 / FLOW_VIS_REF_SPEED_MS).clamp(0.0, 1.0).sqrt());
                verts.push(Vector3::new(p[0], p[1], p[2]));
                verts.push(Vector3::new(p_next[0], p_next[1], p_next[2]));
                colors.push(c1);
                colors.push(c2);
                p = p_next;
            }
        }

        if verts.is_empty() {
            return mesh;
        }

        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
        arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::LINES, &arrays);
        mesh
    }
}

impl ReefController {
    pub(crate) fn seed_flow_particles(&mut self) {
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        self.particle_pos.clear();
        self.particle_pos.reserve(N_FLOW_PARTICLES);
        for _ in 0..N_FLOW_PARTICLES {
            self.particle_pos
                .push(random_fluid_point(world, &mut self.particle_rng));
        }
    }
}

/// The next number in `0..1` from `state`, by the lower 24 bits of its hash.
pub(crate) fn next_rand(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(SPREAD));
    (*state & 0x00ff_ffff) as f32 * (1.0 / (1 << 24) as f32)
}

/// A random place in open water.
fn random_fluid_point(world: &ReefWorld, rng: &mut u32) -> [f32; 3] {
    /// Distance from the glass, and from sand and surface (m); in shallow water it is anywhere in this much.
    const OFF_GLASS_M: f32 = 0.02;
    const OFF_SAND_M: f32 = 0.015;
    const SHALLOW_M: f32 = 0.02;
    /// After so many tries that hit rock, a place that is open in the usual tank.
    const TRIES: usize = 24;
    const OPEN: [f32; 3] = [0.30, 0.28, 0.20];
    let tank = world.config.dimensions;
    let dims = world.flow.lbm_dims;
    let nx = dims.nx as usize;
    let ny = dims.ny as usize;
    for _ in 0..TRIES {
        let x = OFF_GLASS_M + next_rand(rng) * (tank.length_x - 2.0 * OFF_GLASS_M);
        let z = OFF_GLASS_M + next_rand(rng) * (tank.depth_z - 2.0 * OFF_GLASS_M);
        let ys = world.sand.height_at(x, z);
        let room = tank.water_surface_y - ys - 2.0 * OFF_SAND_M;
        let y = ys + OFF_SAND_M + next_rand(rng) * room.max(SHALLOW_M);
        if let Some((ix, iy, iz)) = dims.world_to_cell([x, y, z]) {
            if CellKind::from_u8(world.flow.cell_kind[idx_3d(ix, iy, iz, nx, ny)])
                == CellKind::Fluid
            {
                return [x, y, z];
            }
        }
    }
    OPEN
}

/// A standing wave as a Dictionary for the viewer (`amplitude_m`, `k`, `omega`, `along_z`,
/// `depth_m`, `period_s`); empty when there is none.
fn wave_dict(wave: Option<reef_core::StandingWave>) -> VarDictionary {
    let mut d = VarDictionary::new();
    if let Some(w) = wave {
        d.set("amplitude_m", w.amplitude_m);
        d.set("k", w.k);
        d.set("omega", w.omega);
        d.set("along_z", w.along_z);
        d.set("depth_m", w.depth_m);
        d.set("period_s", w.period_s());
    }
    d
}
