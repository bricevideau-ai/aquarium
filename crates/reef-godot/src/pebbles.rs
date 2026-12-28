//! Bridge for the loose grains of the sand: on top, and packed against the glass.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use std::sync::atomic::Ordering::Relaxed;

use reef_core::ReefWorld;
use reef_kernels::chem::SP_H2S;
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::units::molar_mass;
use reef_kernels::{idx_2d, idx_sand, PatchMaterial};

use crate::flowvis::next_rand;
use crate::{procvis, ReefController};
/// Sand finer than this is drawn as an even carpet, without single grains.
pub(crate) const FINE_SAND_MM: f32 = 1.2;

#[godot_api(secondary)]
impl ReefController {
    /// Generate a GPU-instanced `MultiMesh` of real 3D tumbled water-worn coral-rubble pebbles
    /// nestled across the open sand surface (giving real 3D silhouette relief, rock-base piling,
    /// and crisp pebble-on-pebble shadows in a single draw call). With `data_cutaway` (a data
    /// overlay on the sand) the grains against the glass are left out: they would cover it.
    #[func]
    fn build_sand_pebble_multimesh(&self, target_count: i32, data_cutaway: bool) -> Gd<MultiMesh> {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_use_colors(true);
        mm.set_use_custom_data(true);
        let Some(world) = self.sim.view.as_ref() else {
            return mm;
        };

        if world.config.bed.grain_diameter_mm < FINE_SAND_MM {
            return mm;
        }

        // Unit icosphere; the pebble shader fractures and rounds every instance differently
        let cuts = if procvis::SEEN_FROM_AFAR.load(Relaxed) {
            1
        } else {
            2
        };
        let mut pebble_mesh = ArrayMesh::new_gd();
        procvis::add_proc_surface(&mut pebble_mesh, &reef_procgen::proc_mesh::icosphere(cuts));
        mm.set_mesh(&pebble_mesh);

        let tank = world.config.dimensions;
        let field = &world.baked.field;
        let desired = target_count.clamp(500, 20_000) as usize;
        let mut rng = (world.config.aquascape.seed as u32) ^ 0x9E37_79B9;

        let mut transforms: Vec<Transform3D> = Vec::with_capacity(desired);
        let mut colors: Vec<Color> = Vec::with_capacity(desired);

        // Jittered stratified grid + extra scatter so the sand bed has dense, non-overlapping organic relief
        let grid_x = ((desired as f32 * (tank.length_x / tank.depth_z)).sqrt()).round() as usize;
        let grid_z = (desired / grid_x.max(1)).max(1);
        let step_x = (tank.length_x - 0.014) / grid_x.max(1) as f32;
        let step_z = (tank.depth_z - 0.014) / grid_z.max(1) as f32;

        for iz in 0..grid_z {
            for ix in 0..grid_x {
                let jx = (next_rand(&mut rng) - 0.5) * 0.92;
                let jz = (next_rand(&mut rng) - 0.5) * 0.92;
                // Natural 2.8-8.5 mm varied tumbled coral rubble nuggets (mix of small grains & hero chunks)
                let base_r = 0.00125 + next_rand(&mut rng).powf(1.55) * 0.00295;
                let sx = base_r * (1.08 + next_rand(&mut rng) * 0.72);
                let sy = base_r * (0.55 + next_rand(&mut rng) * 0.36);
                let sz = base_r * (0.80 + next_rand(&mut rng) * 0.48);

                // Pebbles reach the glass, as real grains do, so no bare strip of sand shows
                // between the last row and the cutaway (which is drawn 1 mm inside the glass)
                let max_r = sx.max(sz) + 0.0012;
                let x =
                    (0.007 + (ix as f32 + 0.5 + jx) * step_x).clamp(max_r, tank.length_x - max_r);
                let z =
                    (0.007 + (iz as f32 + 0.5 + jz) * step_z).clamp(max_r, tank.depth_z - max_r);
                let ys = world.sand.height_at(x, z);

                // Skip points buried inside solid live rock, while letting pebbles pile naturally around rock base!
                let rock_d = field.eval_rock_sdf([x, field.sand_height(x, z) + 0.003, z]);
                if rock_d < -0.0015 {
                    continue;
                }

                // Nestle naturally into the POM pebble bed underneath + gently mound near live rock base
                let rock_bank = if rock_d < 0.028 {
                    (1.0 - rock_d / 0.028).clamp(0.0, 1.0) * 0.0032
                } else {
                    0.0
                };
                // Same pebble relief right up to the glass, where the cutaway carries the same grains on
                let border_scale = 1.0;
                let y = ys
                    + sy * 0.34 * border_scale
                    + (next_rand(&mut rng) - 0.35) * 0.0015 * border_scale
                    + rock_bank;

                let yaw = next_rand(&mut rng) * std::f32::consts::TAU;
                // Sand surface slope: pebbles lie on it
                let sn = world.sand.normal_at(x, z);
                let pitch = (next_rand(&mut rng) - 0.5) * 0.62;
                let roll = (next_rand(&mut rng) - 0.5) * 0.62;

                let tilt = Basis::from_euler(
                    EulerOrder::YXZ,
                    Vector3::new(sn[2].atan2(sn[1]), 0.0, -sn[0].atan2(sn[1])),
                );
                let rot = tilt * Basis::from_euler(EulerOrder::YXZ, Vector3::new(pitch, yaw, roll));
                let scaled = rot * Basis::from_scale(Vector3::new(sx, sy * border_scale, sz));

                // Aragonite reef sand: mostly cream-white coral grains, some greyer or
                // yellowed ones, a few coralline-pink fragments and bits of brown shell.
                // Alpha tags the fragment kind for the shader (0 coral, 0.5 coralline, 1 shell).
                let c_pick = next_rand(&mut rng);
                let tone = 0.86 + next_rand(&mut rng) * 0.22;
                let col = if c_pick > 0.975 {
                    Color::from_rgba(0.40 * tone, 0.28 * tone, 0.19 * tone, 1.0)
                } else if c_pick > 0.955 {
                    Color::from_rgba(0.52 * tone, 0.36 * tone, 0.38 * tone, 0.5)
                } else if c_pick > 0.80 {
                    Color::from_rgba(0.54 * tone, 0.51 * tone, 0.43 * tone, 0.0)
                } else if c_pick > 0.68 {
                    Color::from_rgba(0.58 * tone, 0.53 * tone, 0.42 * tone, 0.0)
                } else {
                    Color::from_rgba(0.66 * tone, 0.62 * tone, 0.52 * tone, 0.0)
                };
                // Where fines fill the pores, fewer coarse grains show at the surface (decided
                // after every draw so the other pebbles keep their places as the sand changes)
                let fines_cover = ((world.sand.fines_at(x, z) - 0.06) / 0.30).clamp(0.0, 0.85);
                if next_rand(&mut rng) < fines_cover {
                    continue;
                }
                transforms.push(Transform3D::new(scaled, Vector3::new(x, y, z)));
                colors.push(col);
            }
        }

        // Real grains packed against the glass from the plenum to the surface, so the sand seen
        // through the glass is lit like the sand top instead of being a painted backdrop
        if !data_cutaway {
            glass_pebbles(world, &mut rng, &mut transforms, &mut colors);
        }

        mm.set_instance_count(transforms.len() as i32);
        for i in 0..transforms.len() {
            mm.set_instance_transform(i as i32, transforms[i]);
            mm.set_instance_color(i as i32, colors[i]);
            mm.set_instance_custom_data(i as i32, Color::from_rgba(0.0, 0.0, 0.0, 0.0));
        }
        self.update_sand_pebble_ecology(mm.clone());
        mm
    }

    /// Update per-instance `INSTANCE_CUSTOM` `(diatom, turf, cyano, detritus_norm)` on the
    /// 3D coral-rubble pebbles so they reflect live Phase 3 benthic films and clean snail trails.
    #[func]
    fn update_sand_pebble_ecology(&self, mut pebble_mm: Gd<MultiMesh>) {
        let Some(world) = self.sim.view.as_ref() else {
            return;
        };
        let nx = world.baked.bulk_dims.nx as usize;
        let nz = world.baked.bulk_dims.nz as usize;
        let dx = world.baked.bulk_dims.dx;
        let n_p = world.baked.patches.len();
        let diat_s = world.ecology.algae_slice(ALGAE_DIATOM);
        let turf_s = world.ecology.algae_slice(ALGAE_TURF);
        let cyano_s = world.ecology.algae_slice(ALGAE_CYANO);

        // Bin SandTop patch ecology onto the 30x20 horizontal grid for O(1) pebble lookup
        let mut grid_eco = vec![[0.0_f32; 4]; nx * nz];
        let mut grid_cnt = vec![0u32; nx * nz];
        for i in 0..n_p {
            if PatchMaterial::from_u8(world.baked.patches.material[i]) != PatchMaterial::SandTop {
                continue;
            }
            let ix = ((world.baked.patches.pos_x[i] / dx).floor() as isize)
                .clamp(0, nx as isize - 1) as usize;
            let iz = ((world.baked.patches.pos_z[i] / dx).floor() as isize)
                .clamp(0, nz as isize - 1) as usize;
            let col = idx_2d(ix, iz, nx);
            grid_eco[col][0] += diat_s[i];
            grid_eco[col][1] += turf_s[i];
            grid_eco[col][2] += cyano_s[i];
            grid_eco[col][3] += (world.ecology.detritus_g_m2[i] / 3.0).clamp(0.0, 1.0);
            grid_cnt[col] += 1;
        }
        for col in 0..(nx * nz) {
            if grid_cnt[col] > 0 {
                let inv = 1.0 / grid_cnt[col] as f32;
                for c in 0..4 {
                    grid_eco[col][c] *= inv;
                }
            }
        }

        let count = pebble_mm.get_instance_count();
        for i in 0..count {
            let xform = pebble_mm.get_instance_transform(i);
            let p = xform.origin;
            let ix = ((p.x / dx).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let iz = ((p.z / dx).floor() as isize).clamp(0, nz as isize - 1) as usize;
            let e = grid_eco[idx_2d(ix, iz, nx)];
            let depth = world.sand.height_at(p.x, p.z) - p.y;
            if depth > 0.0015 {
                // Buried grain against the glass: no film. Tell the shader instead which way the
                // glass faces and how deep the grain is (negative alpha), for contact shading.
                // In a corner a grain faces two panes and takes light from both: each axis
                // carries its pane's outward normal scaled by how near that pane is compared
                // with the nearest one, so shading runs on continuously round the corner.
                let tank = world.config.dimensions;
                let (dx0, dx1) = (p.x, tank.length_x - p.x);
                let (dz0, dz1) = (p.z, tank.depth_z - p.z);
                let (dxm, sx) = if dx0 < dx1 { (dx0, -1.0) } else { (dx1, 1.0) };
                let (dzm, sz) = if dz0 < dz1 { (dz0, -1.0) } else { (dz1, 1.0) };
                let near = dxm.min(dzm);
                let weight = |d: f32| {
                    let t = ((d - near) / 0.006).clamp(0.0, 1.0);
                    1.0 - t * t * (3.0 - 2.0 * t)
                };
                pebble_mm.set_instance_custom_data(
                    i,
                    Color::from_rgba(sx * weight(dxm), 0.0, sz * weight(dzm), -(depth + 0.001)),
                );
                continue;
            }
            // Grains just turned over by snails, slumps or the flow have no film yet
            let clean = 1.0 - world.sand.fresh_at(p.x, p.z);
            pebble_mm.set_instance_custom_data(
                i,
                Color::from_rgba(e[0] * clean, e[1] * clean, e[2] * clean, e[3] * clean),
            );
        }
    }
}

/// Pebbles against the four glass walls, from the plenum screen up to the sand surface, poured
/// and settled with `reef_procgen::grain_pack`. Same size and colour mix as the surface pebbles; grains in sulfidic sand are stained black like the
/// cutaway, which stays behind them as the fine matrix seen in the gaps.
fn glass_pebbles(
    world: &ReefWorld,
    _rng: &mut u32,
    transforms: &mut Vec<Transform3D>,
    colors: &mut Vec<Color>,
) {
    let tank = world.config.dimensions;
    let field = &world.baked.field;
    let sd = world.sand_chem.dims;
    let h2s_s = world.sand_chem.species_slice(SP_H2S);
    let (snx, snz) = (sd.nx as usize, sd.nz as usize);
    let plenum_y = sd.plenum_height;
    // Thin plate under the sand: grains start a little above it
    let y_floor = plenum_y + 0.001;
    let stain_at = |x: f32, y: f32, z: f32| -> f32 {
        let ix = ((x / sd.dx_horiz) as usize).min(snx - 1);
        let iz = ((z / sd.dx_horiz) as usize).min(snz - 1);
        let ys = field.sand_height(x, z);
        let f = ((y - plenum_y) / (ys - plenum_y).max(1e-3)).clamp(0.0, 0.999);
        let k = 1 + (f * sd.n_sand_layers as f32) as usize;
        let h2s_mg = h2s_s[idx_sand(ix, k, iz, snx, snz)] * molar_mass::H2S;
        ((h2s_mg - 0.50).max(0.0) / 2.2).clamp(0.0, 0.92)
    };
    // Pour a loose lattice of grains into the band against the glass, let them settle under
    // gravity on the plenum screen, each other, the glass and the rock, then keep those below
    // the sand surface. Corners fill on their own.
    let band = crate::sandvis::CUTAWAY_INSET_M;
    const GAP: f32 = 0.0012;
    const SP: f32 = 0.0042;
    const SP_Y: f32 = 0.006;
    let (nx, nz) = ((tank.length_x / SP) as usize, (tank.depth_z / SP) as usize);
    let mut grains = Vec::new();
    let mut looks = Vec::new();
    // Its own seed, so the pour (and so the cache key) does not depend on the surface grains
    let rng = &mut 0x6a55_5e7du32;
    for iz in 0..nz {
        for ix in 0..nx {
            // Lattice counted from the nearer wall, so every glass gets the same first column
            let from_wall = |i: usize, n: usize, l: f32| {
                let k = i.min(n - 1 - i);
                let v = GAP + 0.0024 + k as f32 * SP;
                if i < n - 1 - i {
                    v
                } else {
                    l - v
                }
            };
            let (x0, z0) = (
                from_wall(ix, nx, tank.length_x),
                from_wall(iz, nz, tank.depth_z),
            );
            let wall_d = x0.min(tank.length_x - x0).min(z0).min(tank.depth_z - z0);
            if wall_d > band {
                continue;
            }
            // Poured to the baked bed, so the settled pack is the same all run long (cached)
            let ys = field.sand_height(x0, z0);
            let y_top = y_floor + (ys - y_floor) * 1.4 + 0.004;
            let ny = ((y_top - y_floor) / SP_Y) as usize;
            for jy in 0..ny {
                let base_r = 0.00125 + next_rand(rng).powf(1.55) * 0.00295;
                let rh = base_r * (1.0 + next_rand(rng) * 0.3);
                let h = base_r * (0.58 + next_rand(rng) * 0.34);
                let x = x0 + (next_rand(rng) - 0.5) * 0.0016;
                let z = z0 + (next_rand(rng) - 0.5) * 0.0016;
                let y = y_floor + (jy as f32 + 0.5 + (next_rand(rng) - 0.5) * 0.5) * SP_Y;
                grains.push(reef_procgen::grain_pack::Grain {
                    pos: [x, y, z],
                    rh,
                    h,
                });
                // elongation, yaw, tilt, colour pick, tone
                looks.push([
                    1.15 + next_rand(rng) * 0.45,
                    next_rand(rng),
                    (next_rand(rng) - 0.5) * 0.5,
                    next_rand(rng),
                    0.86 + next_rand(rng) * 0.22,
                ]);
            }
        }
    }
    // Same pour and same rock: reuse the settled pack (the viewer rebuilds this mesh often)
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    for g in &grains {
        g.pos.iter().for_each(|v| v.to_bits().hash(&mut key));
    }
    for k in 0..256 {
        let t = k as f32 / 256.0;
        let p = [
            t * tank.length_x,
            y_floor + (k % 16) as f32 * 0.008,
            (k % 7) as f32 / 6.0 * tank.depth_z,
        ];
        field.eval_rock_sdf(p).to_bits().hash(&mut key);
    }
    let key = key.finish();
    let mut cache = GLASS_SETTLED.lock().unwrap_or_else(|e| e.into_inner());
    match cache.as_ref() {
        Some((k, settled)) if *k == key && settled.len() == grains.len() => {
            grains.copy_from_slice(settled);
        }
        _ => {
            let rock = |p: [f32; 3]| field.eval_rock_sdf(p);
            let dom = reef_procgen::grain_pack::PackDomain {
                length_x: tank.length_x,
                depth_z: tank.depth_z,
                y_floor,
                band_m: band,
                glass_gap_m: GAP,
                rock_sdf: &rock,
            };
            let t0 = std::time::Instant::now();
            reef_procgen::grain_pack::settle(&mut grains, &dom, 300, 0.002);
            godot_print!(
                "Glass sand: settled {} grains in {:.1} s",
                grains.len(),
                t0.elapsed().as_secs_f32()
            );
            *cache = Some((key, grains.clone()));
        }
    }
    drop(cache);

    for (gr, lk) in grains.iter().zip(&looks) {
        let [x, y, z] = gr.pos;
        let ys = world.sand.height_at(x, z);
        // Up to the surface; the top grains may stand a little proud, as grains do
        if y - gr.h * 0.4 > ys {
            continue;
        }
        if field.eval_rock_sdf([x, y, z]) < -0.0005 {
            continue;
        }
        let e = lk[0].sqrt();
        let (a, b) = (gr.rh * e, gr.rh / e);
        // A grain lying against the glass turns its long axis along it
        let d = [x, tank.length_x - x, z, tank.depth_z - z];
        let k = (0..4).min_by(|&i, &j| d[i].total_cmp(&d[j])).unwrap_or(0);
        let yaw = if d[k] < gr.rh + GAP + 0.0015 {
            let along = if k < 2 {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            along + (lk[1] - 0.5) * 0.5
        } else {
            lk[1] * std::f32::consts::TAU
        };
        let rot = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
            * Basis::from_axis_angle(Vector3::BACK, lk[2]);
        let scaled = rot * Basis::from_scale(Vector3::new(a, gr.h, b));
        let (c_pick, tone) = (lk[3], lk[4]);
        let col = if c_pick > 0.975 {
            Color::from_rgba(0.40 * tone, 0.28 * tone, 0.19 * tone, 1.0)
        } else if c_pick > 0.955 {
            Color::from_rgba(0.52 * tone, 0.36 * tone, 0.38 * tone, 0.5)
        } else if c_pick > 0.80 {
            Color::from_rgba(0.54 * tone, 0.51 * tone, 0.43 * tone, 0.0)
        } else if c_pick > 0.68 {
            Color::from_rgba(0.58 * tone, 0.53 * tone, 0.42 * tone, 0.0)
        } else {
            Color::from_rgba(0.66 * tone, 0.62 * tone, 0.52 * tone, 0.0)
        };
        let dark = 1.0 - stain_at(x, y, z);
        transforms.push(Transform3D::new(scaled, Vector3::new(x, y, z)));
        colors.push(Color::from_rgba(
            col.r * dark,
            col.g * dark,
            col.b * dark,
            col.a,
        ));
    }
}

/// The last settled glass pack, by a hash of its pour and of the rock.
static GLASS_SETTLED: std::sync::Mutex<Option<(u64, Vec<reef_procgen::grain_pack::Grain>)>> =
    std::sync::Mutex::new(None);
