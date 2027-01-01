//! Bridge for the loose grains of the sand: on top, and packed against the glass.

use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{ArrayMesh, MultiMesh};
use godot::prelude::*;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::Ordering::Relaxed;

use reef_core::mat_coral::Form;
use reef_core::ReefWorld;
use reef_kernels::chem::SP_H2S;
use reef_kernels::ecology::{ALGAE_CYANO, ALGAE_DIATOM, ALGAE_TURF};
use reef_kernels::units::molar_mass;
use reef_kernels::{cell_2d, idx_2d, idx_sand, PatchMaterial};
use reef_procgen::proc_mesh::icosphere;
use reef_procgen::sand_cover::{self, Bed, Cover, Pebble};

use crate::bedvis::sulfide_stain;
use crate::flowvis::next_rand;
use crate::loose_sand::{hidden, Lying, TankBed, Tops, SPARE};
use crate::redraw::Scattered;
use crate::surfacevis::{open_to_light, COVERING_G_M2};
use crate::{procvis, ReefController};

/// Radius (m) of the next grain: coral rubble 2.5 to 8.4 mm wide, more of the small ones.
fn grain_radius(rng: &mut u32) -> f32 {
    radius_by(next_rand(rng))
}

fn radius_by(r: f32) -> f32 {
    const LEAST_M: f32 = 0.00125;
    const MORE_M: f32 = 0.00295;
    const FEW_LARGE: f32 = 1.55;
    LEAST_M + r.powf(FEW_LARGE) * MORE_M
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

/// Colour of a grain by two random numbers.
pub(crate) fn buried_grain_color([pick, tone]: [f32; 2]) -> Color {
    grain_color(pick, 0.86 + tone * 0.22)
}

/// The pebbles on top of a bed, with those one sees between them.
pub(crate) struct Laid {
    pub lies: Vec<Option<Lying>>,
    pub colors: Vec<Color>,
    /// The first so many are seen from above.
    pub on_top: usize,
}

/// A settled pebble, moved up by `up` (m).
fn at_rest(p: &Pebble, up: f32) -> Lying {
    let [x, y, z] = p.axes.map(Vector3::from_array);
    let at = Vector3::from_array(p.pos) + Vector3::UP * up;
    Lying {
        at: Transform3D::new(Basis::from_cols(x, y, z), at),
        half: p.half,
    }
}

/// Pebbles on a level tray around the origin, half `wide` (m), for a gallery.
pub(crate) fn tray(wide: f32) -> Laid {
    let bed = Bed {
        size: [2.0 * wide; 2],
        height: &|_, _| 0.0,
        rock_sdf: &|_| 1.0,
    };
    let cover = sand_cover::cover(&bed, &radius_by);
    let lies = |p: &Pebble| {
        let mut l = at_rest(p, 0.0);
        l.at.origin -= Vector3::new(wide, 0.0, wide);
        Some(l)
    };
    Laid {
        lies: cover.pebbles.iter().map(lies).collect(),
        colors: cover.pebbles.iter().map(color_of).collect(),
        on_top: cover.on_top,
    }
}

fn color_of(p: &Pebble) -> Color {
    buried_grain_color([p.looks[0], p.looks[1]])
}

/// The pebbles of a tank on its sand as it is now. They are poured on the bed as it was made, once for each tank.
fn tank_cover(world: &ReefWorld) -> Laid {
    /// Fines begin to hide pebbles at this share of the sand, over the next so much, and hide at most this many.
    const FINES_HIDE: [f32; 2] = [0.06, 0.30];
    const HIDDEN: f32 = 0.85;
    let field = &world.baked.field;
    let tank = world.config.dimensions;
    let key = {
        /// Bed and rock are looked at in so many places, to tell whether they are the same.
        const PLACES: u32 = 4096;
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut key = DefaultHasher::new();
        [tank.length_x, tank.depth_z]
            .iter()
            .for_each(|l| l.to_bits().hash(&mut key));
        for k in 0..PLACES {
            let x = (k as f32 + 0.5) / PLACES as f32 * tank.length_x;
            let z = (k as f32 * std::f32::consts::SQRT_2).fract() * tank.depth_z;
            let y = field.sand_height(x, z);
            y.to_bits().hash(&mut key);
            field.eval_rock_sdf([x, y, z]).to_bits().hash(&mut key);
        }
        key.finish()
    };
    let mut settled = SETTLED.lock().unwrap_or_else(|e| e.into_inner());
    if settled.as_ref().is_none_or(|s| s.0 != key) {
        let bed = Bed {
            size: [tank.length_x, tank.depth_z],
            height: &|x, z| field.sand_height(x, z),
            rock_sdf: &|p| field.eval_rock_sdf(p),
        };
        let t0 = std::time::Instant::now();
        let cover = sand_cover::cover(&bed, &radius_by);
        println!(
            "Sand: settled {} pebbles in {:.1} s",
            cover.pebbles.len(),
            t0.elapsed().as_secs_f32()
        );
        *settled = Some((key, cover));
    }
    let cover = &settled.as_ref().expect("just poured").1;
    /// Under this much of the width of a disc on the sand no pebble stands out: the disc has pressed them down.
    const PRESSED: f32 = 0.9;
    let heads = world.mat_corals.heads.iter();
    let discs: Vec<([f32; 3], f32)> = heads
        .filter(|h| h.traits().form == Form::Disc)
        .filter(|h| world.baked.patches.material[h.patch] == PatchMaterial::SandTop as u8)
        .map(|h| (h.top(), PRESSED * h.crown_m()))
        .collect();
    let pressed = |p: &Pebble| {
        let [x, y, z] = p.pos;
        let under = |(at, r): &([f32; 3], f32)| (at[0] - x).hypot(at[2] - z) < *r;
        y > p.bed && discs.iter().any(under)
    };
    let lies = |p: &Pebble| {
        let [x, _, z] = p.pos;
        // Where fines fill the pores, fewer coarse grains show
        let fines = (world.sand.fines_at(x, z) - FINES_HIDE[0]) / FINES_HIDE[1];
        let shows = p.looks[2] >= fines.clamp(0.0, HIDDEN) && !pressed(p);
        // One that is hidden keeps its number, by which the shader and `loose_sand` know the others
        shows.then(|| at_rest(p, world.sand.height_at(x, z) - p.bed))
    };
    Laid {
        lies: cover.pebbles.iter().map(lies).collect(),
        colors: cover.pebbles.iter().map(color_of).collect(),
        on_top: cover.on_top,
    }
}

/// The pebbles of the last tank, by a hash of its bed and rock.
static SETTLED: std::sync::Mutex<Option<(u64, Cover)>> = std::sync::Mutex::new(None);

/// The mesh of all grains: a sphere, which the pebble shader breaks and rounds for each in its own way.
fn no_grains(cuts: usize) -> Gd<MultiMesh> {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_colors(true);
    mm.set_use_custom_data(true);
    /// How far a ball of so many cuts is off the round one (share of its radius), and a radius that few grains exceed (m)
    const OFF: [f32; 2] = [0.20, 0.065];
    const LARGE_M: f32 = 0.003;
    // A cut only adds vertices, so the coarser balls are in the finer one
    let coarser: Vec<_> = (0..cuts.min(OFF.len()))
        .map(|c| (OFF[c] * LARGE_M, icosphere(c).indices))
        .collect();
    let mut mesh = ArrayMesh::new_gd();
    procvis::add_proc_surface_from_afar(&mut mesh, &icosphere(cuts), &coarser);
    mm.set_mesh(&mesh);
    mm
}

/// Pebbles as a picture, with some to spare.
pub(crate) fn drawn_grains(laid: &Laid) -> Gd<MultiMesh> {
    let mut mm = no_grains(2);
    let count = laid.lies.len() + SPARE;
    mm.set_instance_count(count as i32);
    for i in 0..count {
        let at = laid.lies.get(i).copied().flatten();
        mm.set_instance_transform(i as i32, at.map_or(hidden(), |g| g.drawn()));
        let color = laid.colors.get(i).copied().unwrap_or(Color::WHITE);
        mm.set_instance_color(i as i32, color);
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
    fn build_sand_pebble_multimesh(&mut self, data_cutaway: bool) -> Gd<MultiMesh> {
        // The picture of all grains is coarser from afar
        let cuts = if procvis::SEEN_FROM_AFAR.load(Relaxed) {
            1
        } else {
            2
        };
        let mut mm = no_grains(cuts);
        let strewn =
            (self.sim.view.as_ref()).and_then(|world| Some((world, strew(world, data_cutaway)?)));
        let Some((world, (grains, tops))) = strewn else {
            self.redraw.pebbles_are(None);
            return mm;
        };
        mm.set_instance_count(grains.at.len() as i32);
        for (i, at) in grains.at.iter().enumerate() {
            mm.set_instance_transform(i as i32, *at);
            mm.set_instance_color(i as i32, grains.colors[i]);
            mm.set_instance_custom_data(i as i32, grains.films[i]);
        }
        // Otherwise the engine measures all of them again in every picture in which one has moved
        let all = mm.get_aabb();
        mm.set_custom_aabb(all);
        self.loose_sand.strewn(tops, &TankBed(world));
        self.redraw.pebbles_are(Some((&mm, grains)));
        mm
    }
}

/// The pebbles of a tank as they are drawn, and how those on top lie. None on fine sand.
pub(crate) fn strew(world: &ReefWorld, data_cutaway: bool) -> Option<(Scattered, Tops)> {
    if world.config.bed.grain_diameter_mm < FINE_SAND_MM {
        return None;
    }
    let Laid {
        lies,
        mut colors,
        on_top,
    } = tank_cover(world);
    let drawn = |l: &Option<Lying>| l.map_or(hidden(), |l| l.drawn());
    let mut at: Vec<Transform3D> = lies.iter().map(drawn).collect();
    // Some to spare for the sand that animals dig up
    at.resize(lies.len() + SPARE, hidden());
    colors.resize(lies.len() + SPARE, Color::WHITE);
    let from_below = on_top..at.len();

    // Real grains packed against the glass from the plenum to the surface, so the sand seen
    // through the glass is lit like the sand top instead of being a painted backdrop
    if !data_cutaway {
        glass_pebbles(world, &mut at, &mut colors);
    }
    shade(world, &at[..lies.len()], &mut colors);
    let films = films(world, &at, from_below);
    Some((Scattered { at, colors, films }, Tops::new(lies, on_top)))
}

/// Tell the shader how much of the lamp corals hide from the grains at `at`, in the alpha of their colour: twice the
/// number of steps, on top of the kind.
fn shade(world: &ReefWorld, at: &[Transform3D], colors: &mut [Color]) {
    /// As in coral_pebble.gdshader.
    const STEPS: f32 = 15.0;
    /// Width of the squares in which the patches of the sand are looked up (m).
    const SQUARE_M: f32 = 0.005;
    let open = open_to_light(world);
    let patches = &world.baked.patches;
    let key = |x: f32, z: f32| ((x / SQUARE_M) as i32, (z / SQUARE_M) as i32);
    let mut squares: HashMap<_, [f32; 2]> = HashMap::new();
    for (i, open) in open.into_iter().enumerate() {
        if patches.material[i] == PatchMaterial::SandTop as u8 {
            let sum = (squares.entry(key(patches.pos_x[i], patches.pos_z[i]))).or_default();
            sum[0] += 1.0 - open;
            sum[1] += 1.0;
        }
    }
    for (at, color) in at.iter().zip(colors) {
        if let Some([dark, n]) = squares.get(&key(at.origin.x, at.origin.z)) {
            color.a += 2.0 * (dark / n * STEPS).round();
        }
    }
}

/// What the shader gets to know of each grain at `at`: diatoms, turf, cyanobacteria and detritus on it, or how it lies
/// against the glass. Nothing of those `from_below`, and the ones before them lie on top.
fn films(world: &ReefWorld, at: &[Transform3D], from_below: Range<usize>) -> Vec<Color> {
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
        let [x, _, z] = world.baked.patches.pos(i);
        let (ix, iz) = cell_2d(x, z, dx, nx, nz);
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
    let film = |(i, at): (usize, &Transform3D)| {
        if from_below.contains(&i) {
            // No films, and no glass to be shaded by
            return Color::from_rgba(0.0, 0.0, 0.0, 0.0);
        }
        let p = at.origin;
        let (ix, iz) = cell_2d(p.x, p.z, dx, nx, nz);
        let e = grid_eco[idx_2d(ix, iz, nx)];
        let depth = world.sand.height_at(p.x, p.z) - p.y;
        if depth > BURIED_M && i >= from_below.start {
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
            return Color::from_rgba(
                sx * weight(dxm),
                0.0,
                sz * weight(dzm),
                -(depth + BELOW_ZERO_M),
            );
        }
        // Grains just turned over by snails, slumps or the flow have no film yet
        let clean = 1.0 - world.sand.fresh_at(p.x, p.z);
        Color::from_rgba(e[0] * clean, e[1] * clean, e[2] * clean, e[3] * clean)
    };
    at.iter().enumerate().map(film).collect()
}

/// Pebbles against the four glass walls, from the plenum screen up to the sand surface, poured
/// and settled with `reef_procgen::grain_pack`. Same size and colour mix as the surface pebbles; grains in sulfidic sand are stained black like the
/// cutaway, which stays behind them as the fine matrix seen in the gaps.
fn glass_pebbles(world: &ReefWorld, transforms: &mut Vec<Transform3D>, colors: &mut Vec<Color>) {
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
        let (ix, iz) = sd.column_at(x, z);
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
    /// Those less than this over the sand as it was made are kept, hidden, for when it rises (m).
    const MAY_RISE_M: f32 = 0.015;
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
                floor: None,
                band_m: band,
                glass_gap_m: GAP,
                rock_sdf: &rock,
            };
            let t0 = std::time::Instant::now();
            reef_procgen::grain_pack::settle(&mut grains, &dom, STEPS, STEP_S);
            println!(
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
        let over = y - gr.h * STANDS_OUT;
        if over > field.sand_height(x, z) + MAY_RISE_M {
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
        transforms.push(if over > ys {
            hidden()
        } else {
            Transform3D::new(scaled, Vector3::new(x, y, z))
        });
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
