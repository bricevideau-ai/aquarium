//! Phase 1B: 5-Band Backward Monte Carlo Spectral Light & PAR Solver.
//!
//! Computes physically grounded underwater PAR (`umol photons / m^2 / s`) across 5 spectral bands:
//! `[Violet 400-430nm, Royal Blue 430-475nm, Cyan 475-520nm, Green/Yellow 520-585nm, Red 585-700nm]`,
//! including:
//! - Wavelength-dependent Beer-Lambert seawater attenuation `K_d(lambda)` (red dies ~20x faster than blue)
//! - Rippled air-water Fresnel transmittance & Snell refraction
//! - Interior glass Total Internal Reflection (TIR)
//! - Sphere-traced live-rock shadowing and 1-bounce diffuse indirect illumination (white aragonite sand bounce!)

use rayon::prelude::*;
use reef_kernels::scalar::MIN_FLUID_FRAC;
use reef_kernels::sdf_math::{hash_f32, hash_u32};
use reef_kernels::{GridDims3D, PatchMaterial};
use reef_procgen::{AquascapeField, BakedAquascape};

use crate::config::LightFixtureConfig;
use crate::flow::FlowFieldCache;

pub const N_BANDS: usize = 5;

/// Oligotrophic Indo-Pacific Case-1 seawater diffuse attenuation coefficients `K_d(lambda)` in `m^-1`.
pub const BAND_KD_OLIGOTROPHIC: [f32; N_BANDS] = [0.020, 0.017, 0.025, 0.065, 0.350];

/// Refractive index of 35 ppt seawater.
const N_WATER: f32 = 1.338;
/// The glass reflects all light that meets it at a grazing angle, as the air is behind it: beyond 48.6
/// degrees from straight on, less what the pane absorbs. Of the rest it reflects little.
const TIR_COS: f32 = 0.66;
const TIR_REFLECTED: f32 = 0.88;
const PARTLY_REFLECTED: f32 = 0.08;
/// The lamp and its four images in the panes.
const N_EMITTERS: usize = 5;
/// Light that comes in flatter than this (cosine to straight up) is left out.
const LEAST_UPWARD: f32 = 0.05;
/// Cosines of the edge of the beam, and exponents of the beam, that a lamp can have.
const BEAM_EDGE_COS: [f32; 2] = [0.1, 0.99];
const BEAM_EXPONENT: [f32; 2] = [1.0, 16.0];
/// How far ripples tilt the surface: when still, what the mean current at the surface adds per m/s, and
/// the most.
const RIPPLES_STILL: f32 = 0.04;
const RIPPLES_PER_CURRENT: f32 = 0.8;
const RIPPLES_MOST: f32 = 0.25;
/// Least red light in the blue to red ratio (`umol/m^2/s`).
const LEAST_RED: f32 = 0.05;
/// Samples of the lamp at the place where a bounced ray lands.
const SAMPLES_AFTER_BOUNCE: u32 = 4;

/// Rays marched from a surface to the lamp (m): where they start, how near the rock counts as a hit, and
/// the shortest step; and how many steps they take.
const SHADOW_START_M: f32 = 0.006;
const SHADOW_HIT_M: f32 = 0.0015;
const SHADOW_STEP_M: f32 = 0.004;
const SHADOW_STEPS: usize = 48;
/// The same for rays that look for the next surface, with how far they go, and how near a pane they end.
const BOUNCE_START_M: f32 = 0.007;
const BOUNCE_HIT_M: f32 = 0.002;
const BOUNCE_STEP_M: f32 = 0.005;
const BOUNCE_STEPS: usize = 56;
const BOUNCE_REACH_M: f32 = 0.65;
const BOUNCE_WALL_M: f32 = 0.001;
/// How far off sand, rock and patches the light there is taken, so that the surface does not shade itself.
const OFF_SAND_M: f32 = 0.002;
const OFF_ROCK_M: f32 = 0.003;
const OFF_PATCH_M: f32 = 0.002;
/// Tell the random numbers of one patch or cell from those of the next.
const PATCH_SALT: u32 = 747_796_405;
const CELL_SALT: u32 = 1_597_334_677;

#[derive(Clone, Copy, Debug)]
pub struct LightSolveOptions {
    pub direct_samples: u32,
    pub bounce_samples: u32,
    pub volume_samples: u32,
    pub sand_albedo: f32,
    pub rock_albedo: f32,
    pub include_glass_tir: bool,
    pub seed: u32,
}

impl LightSolveOptions {
    /// The usual light with so many rays per patch and cell; few of them for tests.
    pub fn samples(direct: u32, bounce: u32, volume: u32) -> Self {
        Self {
            direct_samples: direct,
            bounce_samples: bounce,
            volume_samples: volume,
            ..Default::default()
        }
    }
}

impl Default for LightSolveOptions {
    fn default() -> Self {
        Self {
            direct_samples: 24,
            bounce_samples: 32,
            volume_samples: 12,
            sand_albedo: 0.70,
            rock_albedo: 0.35,
            include_glass_tir: true,
            seed: 1337,
        }
    }
}

/// Cached spectral irradiance maps (at 100% midday peak fixture output).
/// Diurnal PAR at any hour is `unit_irrad_band * photoperiod.intensity_at_hour(h)`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LightFieldCache {
    pub n_patches: usize,
    pub bulk_dims: GridDims3D,
    /// Per-patch peak irradiance by band (`band * n_patches + patch_idx`, `umol/m^2/s`).
    pub peak_patch_band: Vec<f32>,
    /// Per-patch peak total PAR (`sum_b peak_patch_band`, `umol/m^2/s`).
    pub peak_patch_par: Vec<f32>,
    /// Per-patch Blue-to-Red spectral ratio `(band1 + band2) / max(band4, 0.05)`.
    pub patch_blue_red_ratio: Vec<f32>,
    /// Coarse `2 cm` volumetric scalar PAR at peak midday (`X -> Y -> Z`).
    pub bulk_peak_par: Vec<f32>,
    /// Mean peak PAR on live rock patches.
    pub mean_rock_par: f32,
    /// Mean peak PAR on open sand patches.
    pub mean_sand_par: f32,
}

impl LightFieldCache {
    /// Evaluate current per-patch total PAR at a given hour of day (`0..24`).
    pub fn patch_par_at_hour(&self, cfg: &LightFixtureConfig, hour: f32) -> Vec<f32> {
        let m = cfg.photoperiod.intensity_at_hour(hour);
        self.peak_patch_par.iter().map(|&p| p * m).collect()
    }

    /// The same lamp with another spectrum, from `old` to `new` flux per band. Light is linear, so on
    /// the surfaces this gives what tracing the rays again would. For the open water only the sum of
    /// the bands is kept; its bands are told apart by the depth, straight down.
    pub fn change_spectrum(
        &mut self,
        baked: &BakedAquascape,
        old: &[f32; N_BANDS],
        new: &[f32; N_BANDS],
    ) {
        let n = self.n_patches;
        for b in 0..N_BANDS {
            let r = new[b] / old[b];
            self.peak_patch_band[b * n..(b + 1) * n]
                .iter_mut()
                .for_each(|e| *e *= r);
        }
        self.sum_bands(baked);

        let d = self.bulk_dims;
        let layer = (d.nx * d.ny) as usize;
        for iy in 0..d.ny as usize {
            let depth = baked.field.tank.water_surface_y - d.cell_center(0, iy, 0)[1];
            let through = open_water_band_attenuation(depth.max(0.0));
            let sum = |flux: &[f32; N_BANDS]| -> f32 {
                flux.iter().zip(through).map(|(f, t)| f * t).sum()
            };
            let r = sum(new) / sum(old);
            for iz in 0..d.nz as usize {
                let row = iz * layer + iy * d.nx as usize;
                self.bulk_peak_par[row..row + d.nx as usize]
                    .iter_mut()
                    .for_each(|p| *p *= r);
            }
        }
    }

    /// Work out from the light per band what all bands give together.
    fn sum_bands(&mut self, baked: &BakedAquascape) {
        let n = self.n_patches;
        let (mut rock, mut sand) = ((0.0_f64, 0usize), (0.0_f64, 0usize));
        for i in 0..n {
            let bands: [f32; N_BANDS] = std::array::from_fn(|b| self.peak_patch_band[b * n + i]);
            let par = bands.iter().sum::<f32>();
            self.peak_patch_par[i] = par;
            self.patch_blue_red_ratio[i] = (bands[1] + bands[2]) / bands[4].max(LEAST_RED);
            let mean = match PatchMaterial::from_u8(baked.patches.material[i]) {
                PatchMaterial::LiveRock => &mut rock,
                PatchMaterial::SandTop => &mut sand,
                _ => continue,
            };
            mean.0 += par as f64;
            mean.1 += 1;
        }
        self.mean_rock_par = (rock.0 / rock.1.max(1) as f64) as f32;
        self.mean_sand_par = (sand.0 / sand.1.max(1) as f64) as f32;
    }

    /// The light below something that lets the share `through` (`0..1`) pass to each patch.
    pub(crate) fn dimmed(&self, through: impl Fn(usize) -> f32) -> Self {
        let mut out = self.clone();
        let n = out.n_patches;
        for i in 0..n {
            let t = through(i);
            if t < 1.0 {
                out.peak_patch_par[i] *= t;
                for b in 0..N_BANDS {
                    out.peak_patch_band[b * n + i] *= t;
                }
            }
        }
        out
    }
}

#[inline]
fn rng_f32(state: &mut u32) -> f32 {
    *state = hash_u32(state.wrapping_add(0x9e37_79b9));
    hash_f32(*state)
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-8 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

#[inline]
fn fresnel_air_water(cos_i: f32) -> f32 {
    let c = cos_i.clamp(0.0, 1.0);
    let r0 = ((1.0 - N_WATER) / (1.0 + N_WATER)).powi(2);
    r0 + (1.0 - r0) * (1.0 - c).powi(5)
}

/// Evaluate direct 5-band irradiance reaching underwater point `p` with surface normal `n`
/// (pass `n = None` for isotropic volumetric scalar irradiance).
fn eval_direct_nee(
    p: [f32; 3],
    n_opt: Option<[f32; 3]>,
    field: &AquascapeField,
    fixture: &LightFixtureConfig,
    opts: &LightSolveOptions,
    surface_ripple_sigma: f32,
    samples: u32,
    rng: &mut u32,
) -> [f32; N_BANDS] {
    let tank = field.tank;
    let y_surf = tank.water_surface_y;
    if p[1] >= y_surf {
        return [0.0; N_BANDS];
    }

    let panel_w = fixture.panel_size_xz[0];
    let panel_d = fixture.panel_size_xz[1];
    let panel_area = (panel_w * panel_d).max(1e-4);
    let [narrow, wide] = BEAM_EDGE_COS;
    let cos_beam_edge = fixture
        .beam_half_angle_deg
        .to_radians()
        .cos()
        .clamp(narrow, wide);
    // Beam intensity normalization: peak intensity I_0 = Phi / (pi * (1 - cos^2(theta_beam)))
    // Using Lambertian-like cosine lobe cos^m(theta) where m fits beam half-angle.
    let [flattest, sharpest] = BEAM_EXPONENT;
    let beam_exp = (-std::f32::consts::LN_2 / cos_beam_edge.ln()).clamp(flattest, sharpest);
    let flux_norm = (beam_exp + 1.0) / (2.0 * std::f32::consts::PI * panel_area);

    // Virtual mirror emitters across the 4 interior glass walls for glass TIR reflections
    let mirrors: [(f32, f32, f32, f32, bool); N_EMITTERS] = [
        (1.0, 0.0, 1.0, 0.0, false),                 // direct overhead emitter
        (-1.0, 0.0, 1.0, 0.0, true),                 // mirror X = 0
        (-1.0, 2.0 * tank.length_x, 1.0, 0.0, true), // mirror X = Lx
        (1.0, 0.0, -1.0, 0.0, true),                 // mirror Z = 0
        (1.0, 0.0, -1.0, 2.0 * tank.depth_z, true),  // mirror Z = Lz
    ];
    let n_emitters = if opts.include_glass_tir {
        N_EMITTERS
    } else {
        1
    };

    let mut acc = [0.0_f32; N_BANDS];
    let inv_s = 1.0 / samples.max(1) as f32;

    for s in 0..samples {
        // Stratified jittered sample on emitter panel
        let u = (s as f32 + rng_f32(rng)) * inv_s;
        let v = rng_f32(rng);
        let lx0 = fixture.center_xz[0] + (u - 0.5) * panel_w;
        let lz0 = fixture.center_xz[1] + (v - 0.5) * panel_d;
        let ly = fixture.mount_y_m;

        for (sx, ox, sz, oz, is_mirror) in mirrors.iter().take(n_emitters) {
            let lx = ox + sx * lx0;
            let lz = oz + sz * lz0;

            let to_light = [lx - p[0], ly - p[1], lz - p[2]];
            let dist2 = dot3(to_light, to_light);
            if dist2 < 1e-6 {
                continue;
            }
            let dist = dist2.sqrt();
            let dir = [to_light[0] / dist, to_light[1] / dist, to_light[2] / dist];
            if dir[1] <= LEAST_UPWARD {
                continue;
            }

            // Surface cosine factor (or isotropic 1.0 for 3D volumetric cell)
            let cos_surf = if let Some(n) = n_opt {
                let c = dot3(n, dir);
                if c <= 0.0 {
                    continue;
                }
                c
            } else {
                1.0
            };

            // Approximate Snell-refracted underwater path distance from p to water surface
            let d_water = (y_surf - p[1]) / dir[1];
            // Check if mirror path hits glass wall below water surface and is reflected there
            let mut tir_factor = 1.0_f32;
            if *is_mirror {
                // Grazing angle against glass normal -> high reflectance above critical angle
                let cos_glass = if *sx < 0.0 {
                    dir[0].abs()
                } else {
                    dir[2].abs()
                };
                tir_factor = if cos_glass < TIR_COS {
                    TIR_REFLECTED
                } else {
                    PARTLY_REFLECTED
                };
            }

            // Sphere-trace underwater ray against rock SDF (only inside tank bounds)
            let max_t = d_water.min(dist);
            if !is_mirror && is_occluded_by_rock(field, p, dir, max_t) {
                continue;
            }
            if *is_mirror {
                // Check occlusion up to the glass wall hit inside the tank
                let t_wall = dist_to_tank_wall(p, dir, tank).min(max_t);
                if is_occluded_by_rock(field, p, dir, t_wall) {
                    continue;
                }
            }

            // Rippled surface normal perturbation for Fresnel + Snell transmittance
            let jx = (rng_f32(rng) - 0.5) * surface_ripple_sigma;
            let jz = (rng_f32(rng) - 0.5) * surface_ripple_sigma;
            let cos_air = (dir[1] + jx * dir[0] + jz * dir[2]).clamp(LEAST_UPWARD, 1.0);
            let transmittance = (1.0 - fresnel_air_water(cos_air)).max(0.0);

            // Fixture angular beam falloff
            let cos_emit = dir[1].clamp(0.0, 1.0);
            let beam = cos_emit.powf(beam_exp);

            // Geometric coupling (solid angle = panel_area * cos_emit / dist^2)
            let geom =
                panel_area * flux_norm * beam * cos_surf * transmittance * tir_factor / dist2;

            for b in 0..N_BANDS {
                let atten = (-BAND_KD_OLIGOTROPHIC[b] * d_water).exp();
                acc[b] += fixture.peak_flux_umol_s[b] * geom * atten * inv_s;
            }
        }
    }

    acc
}

fn dist_to_tank_wall(p: [f32; 3], d: [f32; 3], tank: reef_procgen::TankDimensions) -> f32 {
    let mut t = 1e6_f32;
    if d[0] > 1e-6 {
        t = t.min((tank.length_x - p[0]) / d[0]);
    } else if d[0] < -1e-6 {
        t = t.min(-p[0] / d[0]);
    }
    if d[2] > 1e-6 {
        t = t.min((tank.depth_z - p[2]) / d[2]);
    } else if d[2] < -1e-6 {
        t = t.min(-p[2] / d[2]);
    }
    t.max(0.0)
}

fn is_occluded_by_rock(
    field: &AquascapeField,
    origin: [f32; 3],
    dir: [f32; 3],
    max_t: f32,
) -> bool {
    let mut t = SHADOW_START_M;
    for _ in 0..SHADOW_STEPS {
        if t >= max_t {
            return false;
        }
        let p = [
            origin[0] + dir[0] * t,
            origin[1] + dir[1] * t,
            origin[2] + dir[2] * t,
        ];
        let d = field.eval_rock_sdf(p);
        if d < SHADOW_HIT_M {
            return true;
        }
        t += d.max(SHADOW_STEP_M);
    }
    false
}

struct BounceHit {
    pos: [f32; 3],
    normal: [f32; 3],
    albedo: f32,
    dist: f32,
}

fn trace_underwater_ray(
    field: &AquascapeField,
    origin: [f32; 3],
    dir: [f32; 3],
    opts: &LightSolveOptions,
) -> Option<BounceHit> {
    let tank = field.tank;
    let mut t = BOUNCE_START_M;

    for _ in 0..BOUNCE_STEPS {
        if t > BOUNCE_REACH_M {
            return None;
        }
        let p = [
            origin[0] + dir[0] * t,
            origin[1] + dir[1] * t,
            origin[2] + dir[2] * t,
        ];
        if p[1] >= tank.water_surface_y {
            return None;
        }
        if p[0] <= BOUNCE_WALL_M
            || p[0] >= tank.length_x - BOUNCE_WALL_M
            || p[2] <= BOUNCE_WALL_M
            || p[2] >= tank.depth_z - BOUNCE_WALL_M
        {
            return None; // glass wall (handled by TIR in direct NEE)
        }

        let ys = field.sand_height(p[0], p[2]);
        let d_sand = p[1] - ys;
        if d_sand <= BOUNCE_HIT_M {
            return Some(BounceHit {
                pos: [p[0], ys + OFF_SAND_M, p[2]],
                normal: [0.0, 1.0, 0.0],
                albedo: opts.sand_albedo,
                dist: t,
            });
        }

        let d_rock = field.eval_rock_sdf(p);
        if d_rock <= BOUNCE_HIT_M {
            let n = field.eval_rock_normal(p);
            return Some(BounceHit {
                pos: [
                    p[0] + n[0] * OFF_ROCK_M,
                    p[1] + n[1] * OFF_ROCK_M,
                    p[2] + n[2] * OFF_ROCK_M,
                ],
                normal: n,
                albedo: opts.rock_albedo,
                dist: t,
            });
        }

        t += d_rock.min(d_sand).max(BOUNCE_STEP_M);
    }
    None
}

fn sample_cosine_hemisphere(n: [f32; 3], rng: &mut u32) -> [f32; 3] {
    let r1 = rng_f32(rng);
    let r2 = rng_f32(rng);
    let phi = 2.0 * std::f32::consts::PI * r1;
    let r = r2.sqrt();
    let lx = r * phi.cos();
    let ly = (1.0 - r2).max(0.0).sqrt();
    let lz = r * phi.sin();

    // Orthonormal basis around n
    let up = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tx = normalize3([
        up[1] * n[2] - up[2] * n[1],
        up[2] * n[0] - up[0] * n[2],
        up[0] * n[1] - up[1] * n[0],
    ]);
    let tz = [
        n[1] * tx[2] - n[2] * tx[1],
        n[2] * tx[0] - n[0] * tx[2],
        n[0] * tx[1] - n[1] * tx[0],
    ];
    normalize3([
        tx[0] * lx + n[0] * ly + tz[0] * lz,
        tx[1] * lx + n[1] * ly + tz[1] * lz,
        tx[2] * lx + n[2] * ly + tz[2] * lz,
    ])
}

pub fn solve_spectral_light(
    baked: &BakedAquascape,
    flow: &FlowFieldCache,
    fixture: &LightFixtureConfig,
    opts: LightSolveOptions,
) -> LightFieldCache {
    let n_patches = baked.patches.len();
    let mean_surf_agitation = flow.surface_agitation_ms.iter().copied().sum::<f32>()
        / flow.surface_agitation_ms.len().max(1) as f32;
    let ripple_sigma = (RIPPLES_STILL + mean_surf_agitation * RIPPLES_PER_CURRENT)
        .clamp(RIPPLES_STILL, RIPPLES_MOST);

    // Parallel backward Monte Carlo gathering per surface patch
    let patch_results: Vec<[f32; N_BANDS]> = (0..n_patches)
        .into_par_iter()
        .map(|i| {
            let mut rng = hash_u32((i as u32).wrapping_mul(PATCH_SALT) ^ opts.seed);
            let n = baked.patches.normal(i);
            let p = [
                baked.patches.pos_x[i] + n[0] * OFF_PATCH_M,
                baked.patches.pos_y[i] + n[1] * OFF_PATCH_M,
                baked.patches.pos_z[i] + n[2] * OFF_PATCH_M,
            ];

            // 1. Direct illumination from overhead LED + glass TIR
            let mut total = eval_direct_nee(
                p,
                Some(n),
                &baked.field,
                fixture,
                &opts,
                ripple_sigma,
                opts.direct_samples,
                &mut rng,
            );

            // 2. 1-bounce indirect diffuse illumination (white aragonite sand bounce onto overhangs!)
            if opts.bounce_samples > 0 {
                let inv_b = 1.0 / opts.bounce_samples as f32;
                let mut indirect = [0.0_f32; N_BANDS];
                for _ in 0..opts.bounce_samples {
                    let ray_dir = sample_cosine_hemisphere(n, &mut rng);
                    if let Some(hit) = trace_underwater_ray(&baked.field, p, ray_dir, &opts) {
                        let hit_direct = eval_direct_nee(
                            hit.pos,
                            Some(hit.normal),
                            &baked.field,
                            fixture,
                            &opts,
                            ripple_sigma,
                            SAMPLES_AFTER_BOUNCE,
                            &mut rng,
                        );
                        for b in 0..N_BANDS {
                            let atten = (-BAND_KD_OLIGOTROPHIC[b] * hit.dist).exp();
                            // Cosine-weighted PDF cancels pi/cos_theta -> simply albedo * E_hit
                            indirect[b] += hit.albedo * hit_direct[b] * atten * inv_b;
                        }
                    }
                }
                for b in 0..N_BANDS {
                    total[b] += indirect[b];
                }
            }
            total
        })
        .collect();

    let mut peak_patch_band = vec![0.0_f32; N_BANDS * n_patches];
    for (i, bands) in patch_results.iter().enumerate() {
        for b in 0..N_BANDS {
            peak_patch_band[b * n_patches + i] = bands[b];
        }
    }

    // Coarse 2 cm bulk 3D volumetric scalar PAR
    let bdims = baked.bulk_dims;
    let bnx = bdims.nx as usize;
    let bny = bdims.ny as usize;
    let bulk_peak_par: Vec<f32> = (0..bdims.len())
        .into_par_iter()
        .map(|idx| {
            if flow.bulk_fluid_frac[idx] <= MIN_FLUID_FRAC {
                return 0.0;
            }
            let ix = idx % bnx;
            let iy = (idx / bnx) % bny;
            let iz = idx / (bnx * bny);
            let p = bdims.cell_center(ix, iy, iz);
            let mut rng = hash_u32((idx as u32).wrapping_mul(CELL_SALT) ^ opts.seed);
            let bands = eval_direct_nee(
                p,
                None,
                &baked.field,
                fixture,
                &opts,
                ripple_sigma,
                opts.volume_samples,
                &mut rng,
            );
            bands.iter().sum()
        })
        .collect();

    let mut light = LightFieldCache {
        n_patches,
        bulk_dims: bdims,
        peak_patch_band,
        peak_patch_par: vec![0.0; n_patches],
        patch_blue_red_ratio: vec![0.0; n_patches],
        bulk_peak_par,
        mean_rock_par: 0.0,
        mean_sand_par: 0.0,
    };
    light.sum_bands(baked);
    light
}

/// Analytical Beer-Lambert 1D open-water spectral check helper (used in verification tests).
pub fn open_water_band_attenuation(depth_m: f32) -> [f32; N_BANDS] {
    let mut out = [0.0_f32; N_BANDS];
    for b in 0..N_BANDS {
        out[b] = (-BAND_KD_OLIGOTROPHIC[b] * depth_m).exp();
    }
    out
}
