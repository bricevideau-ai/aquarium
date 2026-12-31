//! Settle sand grains under gravity into the band of sand against the glass walls (render only).
//!
//! Position-based dynamics: each grain is a flat-lying ellipsoid with horizontal radius `rh`
//! and vertical half-height `h`. Pairs are separated in the metric where the two grains'
//! summed radii are 1, so flat grains stack flat. Grains are poured as a loose lattice and
//! fall onto the plenum screen, each other, the glass and the rock, wedging into the corners
//! on their own. Coulomb friction keeps a grain resting on others from sliding off.

use rayon::prelude::*;

/// One grain: centre and shape.
#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub pos: [f32; 3],
    /// Horizontal radius (m).
    pub rh: f32,
    /// Vertical half-height (m).
    pub h: f32,
}

/// Where the grains may go.
pub struct PackDomain<'a> {
    /// Glass walls at x = 0, x = `length_x`, z = 0 and z = `depth_z` (m).
    pub length_x: f32,
    pub depth_z: f32,
    /// Top of the plenum screen under the sand, or the lowest place of `floor` (m).
    pub y_floor: f32,
    /// Height of a floor that is not even (m).
    pub floor: Option<&'a (dyn Fn(f32, f32) -> f32 + Sync)>,
    /// Grain centres stay within this distance of the nearest glass wall: the sand behind,
    /// which is not simulated, holds them in (m).
    pub band_m: f32,
    /// Clearance between a grain and the glass (m).
    pub glass_gap_m: f32,
    /// Signed distance to rock, negative inside (m).
    pub rock_sdf: &'a (dyn Fn([f32; 3]) -> f32 + Sync),
}

/// Settle `grains` in place over `substeps` substeps of `dt` seconds.
pub fn settle(grains: &mut [Grain], dom: &PackDomain, substeps: usize, dt: f32) {
    let n = grains.len();
    if n == 0 {
        return;
    }
    let max_r = grains.iter().fold(0.0_f32, |m, g| m.max(g.rh).max(g.h));
    let cell = 2.0 * max_r + SKIN;
    let ncx = (dom.length_x / cell).ceil() as usize + 1;
    let ncz = (dom.depth_z / cell).ceil() as usize + 1;
    let y_top = grains.iter().fold(dom.y_floor, |m, g| m.max(g.pos[1])) + cell;
    let ncy = ((y_top - dom.y_floor) / cell).ceil() as usize + 2;
    let n_cells = ncx * ncy * ncz;
    let cell_of = |p: [f32; 3]| -> usize {
        let ix = ((p[0] / cell).max(0.0) as usize).min(ncx - 1);
        let iy = (((p[1] - dom.y_floor) / cell).max(0.0) as usize).min(ncy - 1);
        let iz = ((p[2] / cell).max(0.0) as usize).min(ncz - 1);
        (iy * ncz + iz) * ncx + ix
    };

    let mut prev: Vec<[f32; 3]> = grains.iter().map(|g| g.pos).collect();
    let mut floors = vec![dom.y_floor; n];
    let mut vel = vec![[0.0_f32; 3]; n];
    let mut rock_d = vec![1.0_f32; n];
    let mut rock_at: Vec<[f32; 3]> = grains.iter().map(|g| g.pos).collect();
    let mut start = vec![0u32; n_cells + 1];
    let mut order = vec![0u32; n];
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut built_at: Vec<[f32; 3]> = grains.iter().map(|g| g.pos).collect();
    // Neighbour-list skin (m)
    const SKIN: f32 = 0.0015;
    let g = GRAVITY;
    // Gravity (m/s^2)
    const GRAVITY: f32 = 9.81;
    const ROCK_NEAR_M: f32 = 0.008;
    // Passes over the contacts in the last substep, so that no grain ends up inside another
    const LAST_ITERS: usize = 40;
    // Step for the slope of the distance to the rock (m)
    const SLOPE_M: f32 = 0.0005;
    // Friction: tangential slip at a contact is cut by this fraction per substep
    const FRICTION: f32 = 0.6;
    const ITERS: usize = 4;
    const TERMINAL_M_S: f32 = 0.15;
    let drag = 1.0 - g * dt / TERMINAL_M_S;

    for step in 0..substeps {
        // Predict
        for i in 0..n {
            prev[i] = grains[i].pos;
            vel[i][1] -= g * dt;
            for (k, v) in vel[i].iter().enumerate() {
                grains[i].pos[k] += v * dt;
            }
        }
        if let Some(floor) = dom.floor {
            let at = |(f, g): (&mut f32, &Grain)| *f = floor(g.pos[0], g.pos[2]);
            floors.par_iter_mut().zip(grains.par_iter()).for_each(at);
        }
        // Neighbour pairs, rebuilt once some grain has moved half the skin since the last build
        let moved = grains
            .iter()
            .zip(&built_at)
            .map(|(g, b)| {
                let d = [g.pos[0] - b[0], g.pos[1] - b[1], g.pos[2] - b[2]];
                d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
            })
            .fold(0.0_f32, f32::max);
        if pairs.is_empty() || moved > (0.5 * SKIN) * (0.5 * SKIN) {
            start.iter_mut().for_each(|s| *s = 0);
            for gr in grains.iter() {
                start[cell_of(gr.pos) + 1] += 1;
            }
            for c in 0..n_cells {
                start[c + 1] += start[c];
            }
            let mut fill = start.clone();
            for (i, gr) in grains.iter().enumerate() {
                let c = cell_of(gr.pos);
                order[fill[c] as usize] = i as u32;
                fill[c] += 1;
            }
            let gref = &*grains;
            pairs = (0..n)
                .into_par_iter()
                .flat_map_iter(|i| {
                    let a = gref[i];
                    let pi = a.pos;
                    let ix = ((pi[0] / cell).max(0.0) as usize).min(ncx - 1);
                    let iy = (((pi[1] - dom.y_floor) / cell).max(0.0) as usize).min(ncy - 1);
                    let iz = ((pi[2] / cell).max(0.0) as usize).min(ncz - 1);
                    let mut out = Vec::new();
                    for cy in iy.saturating_sub(1)..(iy + 2).min(ncy) {
                        for cz in iz.saturating_sub(1)..(iz + 2).min(ncz) {
                            for cx in ix.saturating_sub(1)..(ix + 2).min(ncx) {
                                let c = (cy * ncz + cz) * ncx + cx;
                                for &j in &order[start[c] as usize..start[c + 1] as usize] {
                                    if (j as usize) <= i {
                                        continue;
                                    }
                                    let b = gref[j as usize];
                                    let d = [b.pos[0] - pi[0], b.pos[1] - pi[1], b.pos[2] - pi[2]];
                                    let r = a.rh + b.rh + SKIN;
                                    let hh = a.h + b.h + SKIN;
                                    if (d[0] * d[0] + d[2] * d[2]) / (r * r)
                                        + d[1] * d[1] / (hh * hh)
                                        < 1.0
                                    {
                                        out.push((i as u32, j));
                                    }
                                }
                            }
                        }
                    }
                    out
                })
                .collect();
            built_at
                .iter_mut()
                .zip(grains.iter())
                .for_each(|(b, g)| *b = g.pos);
        }
        // Grain contacts, Gauss-Seidel, a few passes with the walls between
        let passes = if step + 1 == substeps {
            LAST_ITERS
        } else {
            ITERS
        };
        for pass in 0..passes {
            let fr = if pass == 0 { FRICTION } else { 0.0 };
            for &(i, j) in &pairs {
                let (i, j) = (i as usize, j as usize);
                let (a, b) = (grains[i], grains[j]);
                let d = [
                    b.pos[0] - a.pos[0],
                    b.pos[1] - a.pos[1],
                    b.pos[2] - a.pos[2],
                ];
                let r = a.rh + b.rh;
                let hh = a.h + b.h;
                let s2 = (d[0] * d[0] + d[2] * d[2]) / (r * r) + d[1] * d[1] / (hh * hh);
                if !(1e-12..1.0).contains(&s2) {
                    continue;
                }
                let s = s2.sqrt();
                // Scale the separation out to contact; lighter grain moves more
                let (va, vb) = (a.rh * a.rh * a.h, b.rh * b.rh * b.h);
                let wa = vb / (va + vb);
                let k = 1.0 / s - 1.0;
                for m in 0..3 {
                    grains[i].pos[m] -= d[m] * k * wa;
                    grains[j].pos[m] += d[m] * k * (1.0 - wa);
                }
                if fr == 0.0 {
                    continue;
                }
                // Friction on the slip across the contact normal (scaled metric)
                let nrm = [d[0] / (r * r), d[1] / (hh * hh), d[2] / (r * r)];
                let nl = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
                let nrm = [nrm[0] / nl, nrm[1] / nl, nrm[2] / nl];
                let mut rel = [0.0_f32; 3];
                for m in 0..3 {
                    rel[m] = (grains[j].pos[m] - prev[j][m]) - (grains[i].pos[m] - prev[i][m]);
                }
                let rn = rel[0] * nrm[0] + rel[1] * nrm[1] + rel[2] * nrm[2];
                for m in 0..3 {
                    let t = (rel[m] - rn * nrm[m]) * fr;
                    grains[i].pos[m] += t * wa;
                    grains[j].pos[m] -= t * (1.0 - wa);
                }
            }
            walls(grains, &floors, dom);
        }
        // Rock: a grain's distance is re-read near the rock, or once it has moved far enough
        // since the last read that it could have reached the rock (distance is 1-Lipschitz)
        rock_d
            .par_iter_mut()
            .zip(rock_at.par_iter_mut())
            .zip(grains.par_iter())
            .for_each(|((d, at), gr)| {
                let m = [gr.pos[0] - at[0], gr.pos[1] - at[1], gr.pos[2] - at[2]];
                let moved = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                if step == 0 || *d < ROCK_NEAR_M || moved > *d - ROCK_NEAR_M {
                    *d = (dom.rock_sdf)(gr.pos);
                    *at = gr.pos;
                }
            });
        let mut pushes: Vec<(usize, [f32; 3])> = (0..n)
            .into_par_iter()
            .filter_map(|i| {
                let gr = grains[i];
                let reach = gr.rh.min(gr.h).max(0.5 * gr.rh);
                if rock_d[i] >= reach {
                    return None;
                }
                let e = SLOPE_M;
                let p = gr.pos;
                let f = |q: [f32; 3]| (dom.rock_sdf)(q);
                let gx = f([p[0] + e, p[1], p[2]]) - f([p[0] - e, p[1], p[2]]);
                let gy = f([p[0], p[1] + e, p[2]]) - f([p[0], p[1] - e, p[2]]);
                let gz = f([p[0], p[1], p[2] + e]) - f([p[0], p[1], p[2] - e]);
                let gl = (gx * gx + gy * gy + gz * gz).sqrt().max(1e-9);
                let push = reach - rock_d[i];
                Some((i, [gx / gl * push, gy / gl * push, gz / gl * push]))
            })
            .collect();
        for (i, p) in pushes.drain(..) {
            for m in 0..3 {
                grains[i].pos[m] += p[m];
            }
            // Resting on rock: friction as on a grain
            let mut slip = [0.0; 3];
            for m in 0..3 {
                slip[m] = grains[i].pos[m] - prev[i][m];
            }
            for m in [0, 2] {
                grains[i].pos[m] -= slip[m] * FRICTION;
            }
        }
        walls(grains, &floors, dom);
        // Velocities from the positions, with water drag: grains sink at about
        // TERMINAL_M_S, as sand poured into the tank does
        for i in 0..n {
            for m in 0..3 {
                vel[i][m] = (grains[i].pos[m] - prev[i][m]) / dt * drag;
            }
        }
    }
}

/// Call `meet` for all pairs of grains (i, j) whose distance is less than `within` times their summed radii, with the way from
/// i to j (m).
pub fn each_pair(grains: &[Grain], within: f32, meet: &mut dyn FnMut(usize, usize, [f32; 3])) {
    let widest = grains.iter().fold(1e-6_f32, |m, g| m.max(g.rh).max(g.h));
    let cell = |p: [f32; 3]| p.map(|v| (v / (2.0 * widest * within)).floor() as i32);
    let mut cells = std::collections::HashMap::<[i32; 3], Vec<usize>>::new();
    for (j, b) in grains.iter().enumerate() {
        let [x, y, z] = cell(b.pos);
        let around = (0..27).map(|k| [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1]);
        for &i in around.filter_map(|c| cells.get(&c)).flatten() {
            let a = grains[i];
            let d = std::array::from_fn(|k| b.pos[k] - a.pos[k]);
            let [x, y, z]: [f32; 3] = d;
            let (r, h) = (a.rh + b.rh, a.h + b.h);
            if (x * x + z * z) / (r * r) + y * y / (h * h) < within * within {
                meet(i, j, d);
            }
        }
        cells.entry([x, y, z]).or_default().push(j);
    }
}

/// Glass, band and floor.
fn walls(grains: &mut [Grain], floors: &[f32], dom: &PackDomain) {
    for (gr, floor) in grains.iter_mut().zip(floors) {
        let lo = dom.glass_gap_m + gr.rh;
        gr.pos[0] = gr.pos[0].clamp(lo, dom.length_x - lo);
        gr.pos[2] = gr.pos[2].clamp(lo, dom.depth_z - lo);
        let dists = [
            gr.pos[0],
            dom.length_x - gr.pos[0],
            gr.pos[2],
            dom.depth_z - gr.pos[2],
        ];
        let k = (0..4)
            .min_by(|&a, &b| dists[a].total_cmp(&dists[b]))
            .unwrap_or(0);
        if dists[k] > dom.band_m {
            let over = dists[k] - dom.band_m;
            match k {
                0 => gr.pos[0] -= over,
                1 => gr.pos[0] += over,
                2 => gr.pos[2] -= over,
                _ => gr.pos[2] += over,
            }
        }
        let floor = floor + gr.h;
        if gr.pos[1] < floor {
            gr.pos[1] = floor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grains_fall_and_stop_overlapping() {
        let mut grains = Vec::new();
        for k in 0..400 {
            let x = 0.004 + (k % 10) as f32 * 0.005;
            let z = 0.003 + ((k / 10) % 2) as f32 * 0.004;
            let y = 0.02 + (k / 20) as f32 * 0.006;
            grains.push(Grain {
                pos: [x, y, z],
                rh: 0.002,
                h: 0.0014,
            });
        }
        let rock = |_: [f32; 3]| 1.0;
        let dom = PackDomain {
            length_x: 0.06,
            depth_z: 0.06,
            y_floor: 0.02,
            floor: None,
            band_m: 0.008,
            glass_gap_m: 0.001,
            rock_sdf: &rock,
        };
        let top0 = grains.iter().fold(0.0_f32, |m, g| m.max(g.pos[1]));
        settle(&mut grains, &dom, 400, 0.002);
        let top1 = grains.iter().fold(0.0_f32, |m, g| m.max(g.pos[1]));
        assert!(top1 < top0, "pile compacted: {top0} -> {top1}");
        let mut worst = 0.0_f32;
        for i in 0..grains.len() {
            assert!(grains[i].pos[1] >= 0.02 + grains[i].h - 1e-5);
            for j in i + 1..grains.len() {
                let (a, b) = (grains[i], grains[j]);
                let dx = b.pos[0] - a.pos[0];
                let dy = b.pos[1] - a.pos[1];
                let dz = b.pos[2] - a.pos[2];
                let s = ((dx * dx + dz * dz) / (a.rh + b.rh).powi(2)
                    + dy * dy / (a.h + b.h).powi(2))
                .sqrt();
                worst = worst.max(1.0 - s);
            }
        }
        assert!(worst < 0.15, "overlap {worst}");
    }
}
#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    #[ignore]
    fn bench_band() {
        let mut grains = Vec::new();
        let mut s = 1u32;
        let mut r = || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f32 / 16777216.0
        };
        for ix in 0..142 {
            for iz in 0..95 {
                let x = 0.0036 + ix as f32 * 0.0042;
                let z = 0.0036 + iz as f32 * 0.0042;
                let wd = x.min(0.6 - x).min(z).min(0.4 - z);
                if wd > 0.0085 {
                    continue;
                }
                for jy in 0..22 {
                    let br = 0.00125 + r().powf(1.55) * 0.00295;
                    grains.push(Grain {
                        pos: [x, 0.021 + (jy as f32 + 0.5) * 0.006, z],
                        rh: br * 1.15,
                        h: br * 0.75,
                    });
                }
            }
        }
        let rock = |p: [f32; 3]| {
            ((p[0] - 0.3).powi(2) + (p[1] - 0.1).powi(2) + (p[2] - 0.38).powi(2)).sqrt() - 0.03
        };
        let dom = PackDomain {
            length_x: 0.6,
            depth_z: 0.4,
            y_floor: 0.021,
            floor: None,
            band_m: 0.0085,
            glass_gap_m: 0.0012,
            rock_sdf: &rock,
        };
        let t = std::time::Instant::now();
        settle(&mut grains, &dom, 300, 0.002);
        eprintln!("{} grains {:?}", grains.len(), t.elapsed());
    }
}
