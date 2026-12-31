//! The open sand as an animal that keeps to it sees it: where it fits, and the patch under it.

use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM};
use reef_kernels::{idx_2d, PatchMaterial};
use reef_procgen::BakedAquascape;

use crate::ecology::{EcologyState, FILM_G_M2, FILM_NP};
use crate::matter::Cnp;
use crate::sandbed::SandSurface;

/// Lengths go in 1 mm classes, so that a reloaded tank finds the same ground.
fn class(m: f32) -> f32 {
    (m * 1000.0).ceil() / 1000.0
}

/// Room that an animal on the sand needs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Room {
    /// From its middle to rock beside it, to the glass, and to rock above it (m).
    pub side_m: f32,
    pub glass_m: f32,
    pub height_m: f32,
}

impl Room {
    pub fn new(side_m: f32, glass_m: f32, height_m: f32) -> Self {
        Self {
            side_m: class(side_m),
            glass_m: class(glass_m),
            height_m: class(height_m),
        }
    }

    /// For a round body.
    pub fn ball(radius_m: f32) -> Self {
        let radius_m = class(radius_m);
        Self {
            side_m: radius_m,
            glass_m: radius_m,
            height_m: 2.0 * radius_m,
        }
    }
}

/// Where a body of a given size fits on the sand (derived from the geometry).
#[derive(Clone, Debug, Default)]
pub(crate) struct Ground {
    /// Sand patch nearest to each sand cell.
    pub patch: Vec<u32>,
    pub walkable: Vec<bool>,
    pub room: Room,
}

impl Ground {
    /// Is there room for the body around `q`?
    pub fn fits(&self, sand: &SandSurface, q: [f32; 2]) -> bool {
        let (w, d) = (sand.nx as f32 * sand.dx, sand.nz as f32 * sand.dx);
        if q[0] < 0.0 || q[1] < 0.0 || q[0] >= w || q[1] >= d {
            return false;
        }
        let (i, k) = sand.cell_at(q[0], q[1]);
        self.walkable[idx_2d(i, k, sand.nx)]
    }

    pub fn refresh(&mut self, baked: &BakedAquascape, sand: &SandSurface, room: Room) {
        let n = sand.len();
        if self.walkable.len() == n && self.room == room {
            return;
        }
        self.room = room;
        let (nx, nz) = (sand.nx, sand.nz);
        // Rock standing on the sand, or hanging too low over it (against the initial bed)
        let barred: Vec<usize> = (0..n)
            .filter(|&c| !sand.open[c] || sand.ceiling[c] - sand.h0[c] < room.height_m)
            .collect();
        let edge: Vec<[f32; 2]> = barred
            .iter()
            .filter(|&&c| {
                let (i, k) = (c % nx, c / nx);
                [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(a, b)| {
                        let (i, k) = (i as isize + a, k as isize + b);
                        i >= 0
                            && k >= 0
                            && i < nx as isize
                            && k < nz as isize
                            && barred
                                .binary_search(&idx_2d(i as usize, k as usize, nx))
                                .is_err()
                    })
            })
            .map(|&c| sand.cell_xz(c % nx, c / nx))
            .collect();
        let (w, d) = (nx as f32 * sand.dx, nz as f32 * sand.dx);
        let fits: Vec<bool> = (0..n)
            .map(|c| {
                if barred.binary_search(&c).is_ok() {
                    return false;
                }
                let q = sand.cell_xz(c % nx, c / nx);
                let glass = q[0].min(q[1]).min(w - q[0]).min(d - q[1]);
                glass > room.glass_m && edge.iter().all(|&e| dist(e, q) > room.side_m)
            })
            .collect();
        // Only the largest connected stretch of sand, so that none is put into a dead pocket
        let mut label = vec![0u32; n];
        let (mut count, mut largest) = (0, (0, 0));
        for start in 0..n {
            if !fits[start] || label[start] != 0 {
                continue;
            }
            count += 1;
            label[start] = count;
            let mut stack = vec![start];
            let mut size = 0;
            while let Some(c) = stack.pop() {
                size += 1;
                let (i, k) = (c % nx, c / nx);
                let mut visit = |j: usize| {
                    if fits[j] && label[j] == 0 {
                        label[j] = count;
                        stack.push(j);
                    }
                };
                if i > 0 {
                    visit(c - 1);
                }
                if i + 1 < nx {
                    visit(c + 1);
                }
                if k > 0 {
                    visit(c - nx);
                }
                if k + 1 < nz {
                    visit(c + nx);
                }
            }
            if size > largest.0 {
                largest = (size, count);
            }
        }
        self.walkable = label.iter().map(|&l| l != 0 && l == largest.1).collect();

        if self.patch.len() != n {
            let p = &baked.patches;
            let on_sand: Vec<usize> = (0..p.len())
                .filter(|&i| PatchMaterial::from_u8(p.material[i]) == PatchMaterial::SandTop)
                .collect();
            self.patch = (0..n)
                .map(|c| {
                    let q = sand.cell_xz(c % nx, c / nx);
                    on_sand
                        .iter()
                        .copied()
                        .min_by(|&a, &b| {
                            let f = |i: usize| dist([p.pos_x[i], p.pos_z[i]], q);
                            f(a).total_cmp(&f(b))
                        })
                        .unwrap_or(0) as u32
                })
                .collect();
        }
    }

    /// The sand patch under `q`.
    pub fn patch_at(&self, sand: &SandSurface, q: [f32; 2]) -> usize {
        let (i, k) = sand.cell_at(q[0], q[1]);
        self.patch[idx_2d(i, k, sand.nx)] as usize
    }
}

pub(crate) fn clamp_to_tank(q: [f32; 2], room: f32, baked: &BakedAquascape) -> [f32; 2] {
    let t = &baked.field.tank;
    [
        q[0].clamp(room, t.length_x - room),
        q[1].clamp(room, t.depth_z - room),
    ]
}

/// Lift the share `part` of what lies on `patch`, of which so much sticks: waste, diatoms, cyanobacteria.
pub(crate) fn mop_up(
    e: &mut EcologyState,
    baked: &BakedAquascape,
    patch: usize,
    part: f32,
    sticks: [f32; 3],
) -> Cnp {
    let area = baked.patches.area_m2[patch].max(1e-7);
    let mol = e.detritus_params;
    let off = e.detritus_g_m2[patch] * part * sticks[0];
    e.detritus_g_m2[patch] -= off;
    let detritus = (off * area) as f64;
    let mut film = 0.0;
    for (k, a) in [ALGAE_DIATOM, ALGAE_CYANO].into_iter().enumerate() {
        let cover = &mut e.algae_cover[a * baked.patches.len() + patch];
        let off = *cover * part * sticks[k + 1];
        *cover -= off;
        film += (off * FILM_G_M2[a] * area) as f64;
    }
    e.refresh_cover_sums(patch);
    // Films are built with 70% of the detritus N and P content (see `ecology`)
    Cnp {
        c: (detritus + film) * mol.mol_c_per_g as f64,
        n: (detritus + FILM_NP * film) * mol.mol_n_per_g as f64,
        p: (detritus + FILM_NP * film) * mol.mol_p_per_g as f64,
    }
}

pub(crate) fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Angle in `-pi..pi`.
pub(crate) fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}
