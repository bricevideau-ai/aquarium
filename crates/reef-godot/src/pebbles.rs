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

use crate::bedvis::sulfide_stain;
use crate::flowvis::next_rand;
use crate::loose_sand::{seen_layers, Lying, TankBed, SPARE};
use crate::paint::SPREAD;
use crate::surfacevis::COVERING_G_M2;
use crate::{procvis, ReefController};

/// Radius (m) of the next grain: coral rubble 2.5 to 8.4 mm wide, more of the small ones.
fn grain_radius(rng: &mut u32) -> f32 {
    const LEAST_M: f32 = 0.00125;
    const MORE_M: f32 = 0.00295;
    const FEW_LARGE: f32 = 1.55;
    LEAST_M + next_rand(rng).powf(FEW_LARGE) * MORE_M
}

/// Brightness of the next grain against the others of its kind.
fn grain_tone(rng: &mut u32) -> f32 {
    0.86 + next_rand(rng) * 0.22
}

/// Colour of a grain by a random number `pick` (0..1) and its `tone`. Aragonite reef sand is mostly cream-white
/// coral, some of it greyer or yellowed, with a few pink fragments of coralline algae and bits of brown shell (by
/// eye). Alpha tells the shader the kind: 0 coral, 0.5 coralline, 1 shell.
fn grain_color(pick: f32, tone: f32) -> Color {
    /// Those with a pick above the first number, linear RGB, and kind.
    const KINDS: [(f32, [f32; 3], f32); 4] = [
        (0.975, [0.40, 0.28, 0.19], 1.0),
        (0.955, [0.52, 0.36, 0.38], 0.5),
        (0.80, [0.54, 0.51, 0.43], 0.0),
        (0.68, [0.58, 0.53, 0.42], 0.0),
    ];
    const CREAM: ([f32; 3], f32) = ([0.66, 0.62, 0.52], 0.0);
    let kind = KINDS.iter().find(|k| pick > k.0);
    let (color, alpha) = kind.map_or(CREAM, |k| (k.1, k.2));
    let [r, g, b] = color.map(|c| c * tone);
    Color::from_rgba(r, g, b, alpha)
}

/// Colour of a grain from under the sand, by two random numbers.
pub(crate) fn buried_grain_color([pick, tone]: [f32; 2]) -> Color {
    grain_color(pick, 0.86 + tone * 0.22)
}

/// Half the size of the next grain (m): longer than wide, and flat.
fn grain_half(rng: &mut u32) -> [f32; 3] {
    let r = grain_radius(rng);
    [(1.08, 0.72), (0.55, 0.36), (0.80, 0.48)]
        .map(|(least, more)| r * (least + next_rand(rng) * more))
}

/// How the next grain is turned: any way about the vertical, and tipped a little.
fn grain_turn(rng: &mut u32) -> Basis {
    /// The range in which it is tipped (rad).
    const TIPPED: f32 = 0.62;
    let yaw = next_rand(rng) * std::f32::consts::TAU;
    let pitch = (next_rand(rng) - 0.5) * TIPPED;
    let roll = (next_rand(rng) - 0.5) * TIPPED;
    Basis::from_euler(EulerOrder::YXZ, Vector3::new(pitch, yaw, roll))
}

/// The middle of the next grain stands this share of its height over the sand, give or take (m).
fn grain_stands(rng: &mut u32, high: f32) -> f32 {
    const PROUD: f32 = 0.34;
    const UNEVEN_M: f32 = 0.0015;
    high * PROUD + (next_rand(rng) - 0.35) * UNEVEN_M
}

/// Grains on a level tray around the origin, half `wide` (m), for a gallery.
pub(crate) fn tray(wide: f32) -> (Vec<Lying>, Vec<Color>) {
    /// One for each square of this size (m), as in the tank.
    const APART_M: f32 = 0.0052;
    let n = (wide / APART_M) as i32;
    let mut rng = SPREAD;
    let mut grain = |i: i32, j: i32| {
        let place = |k: i32, r: f32| (k as f32 + r - 0.5) * APART_M;
        let (x, z) = (place(i, next_rand(&mut rng)), place(j, next_rand(&mut rng)));
        let half = grain_half(&mut rng);
        let y = grain_stands(&mut rng, half[1]);
        let at = Transform3D::new(grain_turn(&mut rng), Vector3::new(x, y, z));
        let tone = grain_tone(&mut rng);
        (Lying { at, half }, grain_color(next_rand(&mut rng), tone))
    };
    (-n..=n)
        .flat_map(|i| (-n..=n).map(move |j| (i, j)))
        .map(|(i, j)| grain(i, j))
        .unzip()
}

/// The mesh of all grains: a sphere, which the pebble shader breaks and rounds for each in its own way.
fn no_grains(cuts: usize) -> Gd<MultiMesh> {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_colors(true);
    mm.set_use_custom_data(true);
    let mut mesh = ArrayMesh::new_gd();
    procvis::add_proc_surface(&mut mesh, &reef_procgen::proc_mesh::icosphere(cuts));
    mm.set_mesh(&mesh);
    mm
}

/// `grains` as a picture, with some to spare.
pub(crate) fn drawn_grains(grains: &[Option<Lying>], colors: &[Color]) -> Gd<MultiMesh> {
    let mut mm = no_grains(2);
    let hidden = Transform3D::new(Basis::from_scale(Vector3::ZERO), Vector3::ZERO);
    mm.set_instance_count((grains.len() + SPARE) as i32);
    for i in 0..grains.len() + SPARE {
        let at = grains.get(i).copied().flatten();
        let at = at.map_or(hidden, |g| g.drawn());
        mm.set_instance_transform(i as i32, at);
        mm.set_instance_color(i as i32, colors.get(i).copied().unwrap_or(Color::WHITE));
        mm.set_instance_custom_data(i as i32, Color::from_rgba(0.0, 0.0, 0.0, 0.0));
    }
    mm
}

/// Sand finer than this is drawn as an even carpet, without single grains.
pub(crate) const FINE_SAND_MM: f32 = 1.2;

#[godot_api(secondary)]
impl ReefController {
    /// Generate a GPU-instanced `MultiMesh` of real 3D tumbled water-worn coral-rubble pebbles
    /// nestled across the open sand surface (giving real 3D silhouette relief, rock-base piling,
    /// and crisp pebble-on-pebble shadows in a single draw call). With `data_cutaway` (a data
    /// overlay on the sand) the grains against the glass are left out: they would cover it.
    #[func]
    fn build_sand_pebble_multimesh(
        &mut self,
        target_count: i32,
        data_cutaway: bool,
    ) -> Gd<MultiMesh> {
        // The picture of all grains is coarser from afar
        let cuts = if procvis::SEEN_FROM_AFAR.load(Relaxed) {
            1
        } else {
            2
        };
        let mut mm = no_grains(cuts);
        let Some(world) = self.sim.view.as_ref() else {
            return mm;
        };

        if world.config.bed.grain_diameter_mm < FINE_SAND_MM {
            return mm;
        }

        /// Pebbles on the open sand.
        const FEWEST: i32 = 500;
        const MOST: i32 = 20_000;
        /// They are strewn over a grid that ends this far from the glass (m), each anywhere in most of its cell.
        const EDGE_M: f32 = 0.007;
        const STREWN: f32 = 0.92;
        /// Least gap to the glass (m).
        const GAP_M: f32 = 0.0012;
        /// One whose middle, this far above the sand, is so deep in the rock is left out (m).
        const PROBE_M: f32 = 0.003;
        const IN_ROCK_M: f32 = 0.0015;
        /// They bank up this high against the rock, from this far away (m).
        const BANK_M: f32 = 0.0032;
        const BANK_FROM_M: f32 = 0.028;
        /// Fines begin to hide pebbles at this share of the sand, over the next so much, and hide at most this many.
        const FINES_HIDE: [f32; 2] = [0.06, 0.30];
        const HIDDEN: f32 = 0.85;
        let tank = world.config.dimensions;
        let field = &world.baked.field;
        let desired = target_count.clamp(FEWEST, MOST) as usize;
        let mut rng = (world.config.aquascape.seed as u32) ^ SPREAD;

        let mut tops: Vec<Option<Lying>> = Vec::with_capacity(desired);
        let mut colors: Vec<Color> = Vec::with_capacity(desired);

        // Jittered stratified grid + extra scatter so the sand bed has dense, non-overlapping organic relief
        let grid_x = ((desired as f32 * (tank.length_x / tank.depth_z)).sqrt()).round() as usize;
        let grid_z = (desired / grid_x.max(1)).max(1);
        let step_x = (tank.length_x - 2.0 * EDGE_M) / grid_x.max(1) as f32;
        let step_z = (tank.depth_z - 2.0 * EDGE_M) / grid_z.max(1) as f32;

        for iz in 0..grid_z {
            for ix in 0..grid_x {
                let jx = (next_rand(&mut rng) - 0.5) * STREWN;
                let jz = (next_rand(&mut rng) - 0.5) * STREWN;
                let half = grain_half(&mut rng);
                let [sx, sy, sz] = half;

                // Pebbles reach the glass, as real grains do, so no bare strip of sand shows
                // between the last row and the cutaway (which is drawn 1 mm inside the glass)
                let max_r = sx.max(sz) + GAP_M;
                let x =
                    (EDGE_M + (ix as f32 + 0.5 + jx) * step_x).clamp(max_r, tank.length_x - max_r);
                let z =
                    (EDGE_M + (iz as f32 + 0.5 + jz) * step_z).clamp(max_r, tank.depth_z - max_r);
                let ys = world.sand.height_at(x, z);

                // Skip points buried inside solid live rock, while letting pebbles pile naturally around rock base!
                let rock_d = field.eval_rock_sdf([x, field.sand_height(x, z) + PROBE_M, z]);
                if rock_d < -IN_ROCK_M {
                    continue;
                }

                // Nestle naturally into the POM pebble bed underneath + gently mound near live rock base
                let rock_bank = if rock_d < BANK_FROM_M {
                    (1.0 - rock_d / BANK_FROM_M).clamp(0.0, 1.0) * BANK_M
                } else {
                    0.0
                };
                let y = ys + grain_stands(&mut rng, sy) + rock_bank;

                let turn = grain_turn(&mut rng);
                // Sand surface slope: pebbles lie on it
                let sn = world.sand.normal_at(x, z);
                let tilt = Basis::from_euler(
                    EulerOrder::YXZ,
                    Vector3::new(sn[2].atan2(sn[1]), 0.0, -sn[0].atan2(sn[1])),
                );

                let c_pick = next_rand(&mut rng);
                let tone = grain_tone(&mut rng);
                let col = grain_color(c_pick, tone);
                // Where fines fill the pores, fewer coarse grains show at the surface (decided
                // after every draw so the other pebbles keep their places as the sand changes)
                let fines_cover = ((world.sand.fines_at(x, z) - FINES_HIDE[0]) / FINES_HIDE[1])
                    .clamp(0.0, HIDDEN);
                let covered = next_rand(&mut rng) < fines_cover;
                let at = Transform3D::new(tilt * turn, Vector3::new(x, y, z));
                // One that is covered keeps its number, by which the shader and `loose_sand` know the others
                tops.push((!covered).then_some(Lying { at, half }));
                colors.push(col);
            }
        }

        let on_top = tops.len();
        let size = [tank.length_x, tank.depth_z];
        let (under, tints) = seen_layers(&TankBed(world), [0.0; 2], size);
        tops.extend(under);
        colors.extend(tints);
        let hidden = Transform3D::new(Basis::from_scale(Vector3::ZERO), Vector3::ZERO);
        let drawn = |l: &Option<Lying>| l.map_or(hidden, |l| l.drawn());
        let mut transforms: Vec<Transform3D> = tops.iter().map(drawn).collect();
        // Some to spare for the sand that animals dig up
        transforms.resize(tops.len() + SPARE, hidden);
        colors.resize(tops.len() + SPARE, Color::WHITE);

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
        self.loose_sand.strewn(tops, on_top, &TankBed(world));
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
            grid_eco[col][3] += (world.ecology.detritus_g_m2[i] / COVERING_G_M2).clamp(0.0, 1.0);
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

        /// A grain counts as buried from this depth on (m).
        const BURIED_M: f32 = 0.0015;
        /// In a corner, a pane counts if it is not more than this much further off than the nearest one (m).
        const CORNER_M: f32 = 0.006;
        /// Added to its depth, so that the shader never takes a grain just under the surface for one with films (m).
        const BELOW_ZERO_M: f32 = 0.001;
        let count = pebble_mm.get_instance_count();
        for i in 0..count {
            if self.loose_sand.is_from_below(i as usize) {
                // No films, and no glass to be shaded by
                pebble_mm.set_instance_custom_data(i, Color::from_rgba(0.0, 0.0, 0.0, 0.0));
                continue;
            }
            let xform = pebble_mm.get_instance_transform(i);
            let p = xform.origin;
            let ix = ((p.x / dx).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let iz = ((p.z / dx).floor() as isize).clamp(0, nz as isize - 1) as usize;
            let e = grid_eco[idx_2d(ix, iz, nx)];
            let depth = world.sand.height_at(p.x, p.z) - p.y;
            if depth > BURIED_M {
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
                    let t = ((d - near) / CORNER_M).clamp(0.0, 1.0);
                    1.0 - t * t * (3.0 - 2.0 * t)
                };
                pebble_mm.set_instance_custom_data(
                    i,
                    Color::from_rgba(
                        sx * weight(dxm),
                        0.0,
                        sz * weight(dzm),
                        -(depth + BELOW_ZERO_M),
                    ),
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
    /// Thin plate under the sand: grains start this far above it (m).
    const PLATE_M: f32 = 0.001;
    let y_floor = plenum_y + PLATE_M;
    let stain_at = |x: f32, y: f32, z: f32| -> f32 {
        let ix = ((x / sd.dx_horiz) as usize).min(snx - 1);
        let iz = ((z / sd.dx_horiz) as usize).min(snz - 1);
        let ys = field.sand_height(x, z);
        let f = ((y - plenum_y) / (ys - plenum_y).max(1e-3)).clamp(0.0, 0.999);
        let k = 1 + (f * sd.n_sand_layers as f32) as usize;
        let h2s_mg = h2s_s[idx_sand(ix, k, iz, snx, snz)] * molar_mass::H2S;
        sulfide_stain(h2s_mg)
    };
    // Pour a loose lattice of grains into the band against the glass, let them settle under
    // gravity on the plenum screen, each other, the glass and the rock, then keep those below
    // the sand surface. Corners fill on their own.
    let band = crate::sandvis::CUTAWAY_INSET_M;
    // Between grains and glass, and between the grains as they are poured, sideways and upwards (m)
    const GAP: f32 = 0.0012;
    const SP: f32 = 0.0042;
    const SP_Y: f32 = 0.006;
    /// Half the width of the first grain at the glass (m).
    const FIRST_M: f32 = 0.0024;
    /// They are poured loose, so this much higher than the sand, and a little more (m).
    const LOOSE: f32 = 1.4;
    const MORE_M: f32 = 0.004;
    /// Jitter of the pour, sideways (m) and upwards (share of the distance).
    const JITTER_M: f32 = 0.0016;
    const JITTER_Y: f32 = 0.5;
    /// The rock is looked at in so many places on `HEIGHTS` heights, to tell whether it is the same.
    const PLACES: usize = 256;
    const HEIGHTS: usize = 16;
    const HEIGHT_STEP_M: f32 = 0.008;
    const ROWS: usize = 7;
    /// Steps of the settling, and their length (s).
    const STEPS: usize = 300;
    const STEP_S: f32 = 0.002;
    /// A grain is left out if more than this share of its height below its top stands over the sand, or its middle is
    /// so deep in the rock (m).
    const STANDS_OUT: f32 = 0.4;
    const IN_ROCK_M: f32 = 0.0005;
    /// Within this of touching the glass a grain lies along it (m).
    const ALONG_M: f32 = 0.0015;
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
                let v = GAP + FIRST_M + k as f32 * SP;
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
            let y_top = y_floor + (ys - y_floor) * LOOSE + MORE_M;
            let ny = ((y_top - y_floor) / SP_Y) as usize;
            for jy in 0..ny {
                let base_r = grain_radius(rng);
                let rh = base_r * (1.0 + next_rand(rng) * 0.3);
                let h = base_r * (0.58 + next_rand(rng) * 0.34);
                let x = x0 + (next_rand(rng) - 0.5) * JITTER_M;
                let z = z0 + (next_rand(rng) - 0.5) * JITTER_M;
                let y = y_floor + (jy as f32 + 0.5 + (next_rand(rng) - 0.5) * JITTER_Y) * SP_Y;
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
                    grain_tone(rng),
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
    for k in 0..PLACES {
        let t = k as f32 / PLACES as f32;
        let p = [
            t * tank.length_x,
            y_floor + (k % HEIGHTS) as f32 * HEIGHT_STEP_M,
            (k % ROWS) as f32 / (ROWS - 1) as f32 * tank.depth_z,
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
            reef_procgen::grain_pack::settle(&mut grains, &dom, STEPS, STEP_S);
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
        if y - gr.h * STANDS_OUT > ys {
            continue;
        }
        if field.eval_rock_sdf([x, y, z]) < -IN_ROCK_M {
            continue;
        }
        let e = lk[0].sqrt();
        let (a, b) = (gr.rh * e, gr.rh / e);
        // A grain lying against the glass turns its long axis along it
        let d = [x, tank.length_x - x, z, tank.depth_z - z];
        let k = (0..4).min_by(|&i, &j| d[i].total_cmp(&d[j])).unwrap_or(0);
        let yaw = if d[k] < gr.rh + GAP + ALONG_M {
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
        let col = grain_color(c_pick, tone);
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
