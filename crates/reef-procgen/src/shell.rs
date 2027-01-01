//! Procedural gastropod shells grown the way real shells grow.
//!
//! **Form.** A shell is the surface swept by its aperture outline (the *generating curve*) as it
//! grows along a logarithmic helico-spiral. We use the Raup (1966) / Cortie (1989) model in the
//! form given by Picado ("Seashells: the plainness and beauty of their mathematical
//! description"): at growth angle `θ ≤ 0` (0 = aperture) every length is scaled by
//! `g(θ) = exp(θ·cot α)`, and the curve centre sits on a cone of half-angle `β` around the
//! coiling axis. Successive whorls touch when the whorl height along the cone is
//! `2h = 2(G-1)/(G+1)` with `G = exp(2π cot α)` the size gain per whorl, which is how the
//! presets below are sized. Sculpture (spiral cords, beads, axial ribs, varices, the Picado
//! nodule term) displaces the curve along its own normal; it is expressed in units of the
//! local whorl size, so it grows with the shell.
//!
//! **Colour.** Pigment is laid down only at the growing lip, so the colour pattern is the
//! space-time record of a 1-D reaction-diffusion system running along the lip (Meinhardt,
//! "The Algorithmic Beauty of Sea Shells"). We run Barkley's excitable medium with sparse
//! spontaneous pacemakers: travelling pigment waves write oblique lines, colliding waves
//! annihilate into Λ chevrons and new pacemakers open V's, the flame and zigzag patterns of
//! trochids and many other shells. Rows of the texture are growth time, columns the position
//! along the generating curve.

use crate::proc_mesh::*;
use reef_kernels::sdf_math::{hash_f32, hash_u32, value_noise_2d};
use std::f32::consts::{PI, TAU};

/// Side of the shell, in `uv2.y` for the shader.
const REGION_OUTER: f32 = 0.0;
/// Outer side of the newest shell.
const REGION_FRESH: f32 = 0.2;
const REGION_LIP: f32 = 0.5;
const REGION_INNER: f32 = 1.0;
/// Relief given to the lip and to the pillar, in `uv2.x`.
const SMOOTH_RELIEF: f32 = 0.3;

/// Spiral ridge running along the shell (constant position on the generating curve).
#[derive(Clone, Copy, Debug)]
pub struct SpiralCord {
    /// Position on the generating curve (control-point parameter, see [`ShellParams::profile`]).
    pub u: f32,
    /// Half-width in control-point units.
    pub width: f32,
    /// Height in units of the local whorl half-height.
    pub height: f32,
    /// Beads per whorl on this cord (0 = smooth cord).
    pub beads_per_turn: f32,
    /// 0..1: how much of the cord height is concentrated in the beads.
    pub bead_contrast: f32,
}

/// A row of long, blunt spines around the edge of each whorl, which the next whorl leaves standing.
#[derive(Clone, Copy, Debug)]
pub struct Spines {
    /// Position on the generating curve, and half-width of the root there (control points).
    pub u: f32,
    pub width: f32,
    pub per_turn: f32,
    /// Length in units of the local whorl half-height, and how much it varies from one to the next (0..1).
    pub length: f32,
    pub uneven: f32,
    /// Half-width of the root along the whorl, as a share of the distance between two.
    pub share: f32,
    /// How much they point to the tip of the shell (rise over run), their ends more than their roots.
    pub rise: f32,
}

/// Parameters of one shell form. Lengths are relative; the mesh is scaled to `size_m`.
#[derive(Clone, Debug)]
pub struct ShellParams {
    /// Number of whorls from apex to aperture.
    pub turns: f32,
    /// Size gain per whorl `G` (sets α via `G = exp(2π cot α)`).
    pub gain_per_turn: f32,
    /// Spire half-angle β in degrees (half the apical angle).
    pub spire_half_angle_deg: f32,
    /// Generating curve control points `(dr, dz)` relative to the curve centre, in units of the
    /// whorl half-height `h` (radial outward, axial toward the apex). Whorls abut when the upper
    /// suture is at `(-sin β, cos β)` and the lower at `(sin β, -cos β)`. Closed Catmull-Rom
    /// loop, control point 0 = upper suture.
    pub profile: Vec<[f32; 2]>,
    /// Sampling weight of each profile segment (segment `i` runs from control point `i` to
    /// `i + 1`): visible faces get more vertices and texels than surfaces hidden inside the
    /// spire. Missing entries default to 1.
    pub profile_weights: Vec<f32>,
    pub cords: Vec<SpiralCord>,
    pub spines: Option<Spines>,
    /// Axial ribs per whorl and their height (units of `h`), sharpness exponent.
    pub axial_ribs_per_turn: f32,
    pub axial_rib_height: f32,
    pub axial_rib_sharpness: f32,
    /// Range of the profile (control-point parameter) that carries axial ribs.
    pub axial_rib_u: [f32; 2],
    /// Varices (thickened former lips): spacing in whorls and height in units of `h`.
    pub varix_every_turns: f32,
    pub varix_height: f32,
    /// Obliquity of the aperture: how far (radians of growth) the columellar side of the lip
    /// lags behind the outer lip. 0 = lip in a radial plane.
    pub lip_obliquity: f32,
    /// Control-point parameter of the most advanced point of the lip, and how far along the profile from there it
    /// lags the full [`Self::lip_obliquity`] behind (control points).
    pub lip_lead_u: f32,
    pub lip_slant_over: f32,
    /// Outer lip thickening (units of `h`) over the last fraction of a whorl.
    pub lip_flare: f32,
    /// Newest part of the shell (whorls), still smooth and pale.
    pub fresh_turns: f32,
    /// Shell wall thickness at the lip (units of `h`).
    pub wall_thickness: f32,
    /// Whorls at the apex that stay smooth (protoconch).
    pub protoconch_turns: f32,
    /// The whorls wind around a solid pillar instead of leaving a hole along the axis.
    pub pillar: bool,
    /// Largest dimension of the finished shell in metres.
    pub size_m: f32,
    /// Samples along the generating curve and along the growth spiral.
    pub profile_samples: usize,
    pub growth_samples: usize,
}

/// Pigment pattern parameters (Barkley excitable medium along the growing lip).
#[derive(Clone, Debug)]
pub struct PigmentParams {
    /// Diffusion of the excitable variable (sets wave speed, so line obliquity).
    pub diffusion: f32,
    /// Barkley `a`, `b`, `ε`.
    pub a: f32,
    pub b: f32,
    pub eps: f32,
    /// Probability per cell per growth row that a resting cell fires spontaneously.
    pub pacemaker_rate: f32,
    /// Integration sub-steps per texture row (more = more growth time between rows).
    pub substeps: usize,
    /// Per-row persistence of pigment secretion after a wave passes (0 = thin lines, toward 1 =
    /// broad flames trailing behind each wave).
    pub trail: f32,
}

/// Colour scheme of a shell pattern (sRGB 0..1).
#[derive(Clone, Debug)]
pub struct ShellPalette {
    pub ground: [f32; 3],
    pub ground_alt: [f32; 3],
    pub pigment: [f32; 3],
    pub pigment_alt: [f32; 3],
    /// Dark spiral lines between cords (strength 0..1).
    pub spiral_line_strength: f32,
    /// Range of the profile parameter where the pigment pattern is drawn at full strength.
    pub pattern_u: [f32; 2],
    /// Strength of irregular blotches over the ground (0..1): `ground_alt` patches netted with
    /// `pigment`, `ground` left as pale spots.
    pub mottle: f32,
    /// How many times smaller than usual the blotches are, across a whorl and along it.
    pub fineness: [f32; 2],
    /// How much the cords are strung with short dashes of pigment (0..1).
    pub dashes: f32,
    /// Colours of other individuals of the species, which take turns with the ones above: `ground`, `ground_alt`,
    /// `pigment`, `pigment_alt`.
    pub morphs: Vec<[[f32; 3]; 4]>,
}

/// A shell species preset: form, pigment model and colours.
#[derive(Clone, Debug)]
pub struct ShellSpecies {
    pub name: &'static str,
    pub form: ShellParams,
    pub pigment: PigmentParams,
    pub palette: ShellPalette,
}

/// Indo-Pacific top shell as sold for reef tanks (*Trochus* / *Tectus*): straight-sided cone of
/// ~8 flat whorls with an apical angle near 66°, sharp angulated periphery, flat base with a
/// pearly aperture nearly in the basal plane, granulose spiral cords and oblique red-brown
/// flames on cream.
pub fn trochus() -> ShellSpecies {
    ShellSpecies {
        name: "Trochus",
        form: ShellParams {
            turns: 8.0,
            gain_per_turn: 1.36,
            spire_half_angle_deg: 33.0,
            // (dr, dz) in units of h from the curve centre: upper suture, flat outer face, keel,
            // gently convex base running in to a narrow umbilicus, columella, roof (hidden).
            profile: vec![
                [-0.56, 0.86],
                [0.04, 0.05],
                [0.56, -0.86],
                [0.62, -0.97],
                [-0.5, -1.08],
                [-1.9, -1.22],
                [-3.3, -1.12],
                [-3.85, -0.75],
                [-3.85, 0.4],
                [-2.4, 0.78],
                [-1.2, 0.78],
            ],
            profile_weights: vec![4.0, 4.0, 3.0, 1.6, 1.4, 1.2, 0.8, 0.25, 0.2, 0.2, 0.2],
            cords: vec![
                SpiralCord {
                    u: 0.15,
                    width: 0.13,
                    height: 0.06,
                    beads_per_turn: 30.0,
                    bead_contrast: 0.9,
                },
                SpiralCord {
                    u: 0.55,
                    width: 0.12,
                    height: 0.042,
                    beads_per_turn: 36.0,
                    bead_contrast: 0.85,
                },
                SpiralCord {
                    u: 1.0,
                    width: 0.12,
                    height: 0.042,
                    beads_per_turn: 38.0,
                    bead_contrast: 0.85,
                },
                SpiralCord {
                    u: 1.45,
                    width: 0.12,
                    height: 0.048,
                    beads_per_turn: 38.0,
                    bead_contrast: 0.85,
                },
                SpiralCord {
                    u: 2.2,
                    width: 0.22,
                    height: 0.072,
                    beads_per_turn: 24.0,
                    bead_contrast: 0.6,
                },
                SpiralCord {
                    u: 3.6,
                    width: 0.07,
                    height: 0.024,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
                SpiralCord {
                    u: 4.0,
                    width: 0.07,
                    height: 0.024,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
                SpiralCord {
                    u: 4.4,
                    width: 0.07,
                    height: 0.024,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
                SpiralCord {
                    u: 4.8,
                    width: 0.07,
                    height: 0.024,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
                SpiralCord {
                    u: 5.2,
                    width: 0.07,
                    height: 0.024,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
                SpiralCord {
                    u: 5.6,
                    width: 0.07,
                    height: 0.018,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
            ],
            spines: None,
            axial_ribs_per_turn: 0.0,
            axial_rib_height: 0.0,
            axial_rib_sharpness: 1.0,
            axial_rib_u: [0.0, 3.0],
            varix_every_turns: 0.0,
            varix_height: 0.0,
            lip_obliquity: 1.35,
            // Leads at the suture, so that the slanting lip lies over the head like the brim of a hat
            lip_lead_u: 0.0,
            lip_slant_over: 3.0,
            lip_flare: 0.03,
            fresh_turns: 0.0,
            wall_thickness: 0.10,
            protoconch_turns: 1.2,
            pillar: false,
            size_m: 0.019,
            profile_samples: 96,
            growth_samples: 340,
        },
        pigment: PigmentParams {
            diffusion: 30.0,
            a: 0.75,
            b: 0.06,
            eps: 0.045,
            pacemaker_rate: 0.004,
            substeps: 110,
            trail: 0.55,
        },
        palette: ShellPalette {
            ground: [0.84, 0.82, 0.76],
            ground_alt: [0.70, 0.66, 0.60],
            pigment: [0.34, 0.08, 0.12],
            pigment_alt: [0.26, 0.09, 0.14],
            spiral_line_strength: 0.15,
            pattern_u: [0.0, 3.2],
            mottle: 0.25,
            fineness: [0.9, 2.8],
            dashes: 0.5,
            // Wine red on pink, dark purple-grey on greenish white, brown on straw
            morphs: vec![
                [
                    [0.84, 0.76, 0.70],
                    [0.72, 0.56, 0.52],
                    [0.44, 0.20, 0.22],
                    [0.36, 0.14, 0.24],
                ],
                [
                    [0.76, 0.77, 0.68],
                    [0.60, 0.62, 0.52],
                    [0.25, 0.18, 0.22],
                    [0.20, 0.19, 0.17],
                ],
                [
                    [0.82, 0.76, 0.60],
                    [0.72, 0.60, 0.42],
                    [0.44, 0.25, 0.14],
                    [0.50, 0.20, 0.12],
                ],
            ],
        },
    }
}

/// Reef-tank cerith (*Cerithium* sp.): tall turreted spire of ~11 convex whorls, a beaded
/// central spiral cord with weaker cords either side, occasional varices, an oval aperture
/// with a short anterior siphonal canal, mottled brown with pale beads.
pub fn cerith() -> ShellSpecies {
    ShellSpecies {
        name: "Cerithium",
        form: ShellParams {
            turns: 10.5,
            gain_per_turn: 1.20,
            spire_half_angle_deg: 9.0,
            // (dr, dz) in units of h: upper suture, sub-sutural ramp, shoulder, convex face,
            // lower suture, siphonal canal, columella, inner wall (hidden).
            profile: vec![
                [-0.16, 0.99],
                [0.12, 0.80],
                [0.33, 0.25],
                [0.30, -0.45],
                [0.16, -0.99],
                [-0.25, -1.75],
                [-0.75, -1.55],
                [-1.3, -1.2],
                [-1.68, -0.4],
                [-1.65, 0.6],
                [-0.9, 0.99],
            ],
            profile_weights: vec![2.5, 3.0, 3.0, 3.0, 2.0, 1.5, 0.5, 0.3, 0.2, 0.2, 0.2],
            cords: vec![
                SpiralCord {
                    u: 0.55,
                    width: 0.22,
                    height: 0.07,
                    beads_per_turn: 16.0,
                    bead_contrast: 0.7,
                },
                SpiralCord {
                    u: 1.55,
                    width: 0.30,
                    height: 0.22,
                    beads_per_turn: 13.0,
                    bead_contrast: 0.95,
                },
                SpiralCord {
                    u: 2.45,
                    width: 0.22,
                    height: 0.08,
                    beads_per_turn: 16.0,
                    bead_contrast: 0.7,
                },
                SpiralCord {
                    u: 3.25,
                    width: 0.20,
                    height: 0.05,
                    beads_per_turn: 20.0,
                    bead_contrast: 0.5,
                },
                SpiralCord {
                    u: 4.30,
                    width: 0.20,
                    height: 0.04,
                    beads_per_turn: 0.0,
                    bead_contrast: 0.0,
                },
            ],
            spines: None,
            axial_ribs_per_turn: 13.0,
            axial_rib_height: 0.08,
            axial_rib_sharpness: 2.0,
            axial_rib_u: [0.4, 3.6],
            varix_every_turns: 0.66,
            varix_height: 0.10,
            lip_obliquity: 0.15,
            lip_lead_u: 2.0,
            lip_slant_over: 5.5,
            lip_flare: 0.05,
            fresh_turns: 0.0,
            wall_thickness: 0.14,
            protoconch_turns: 1.6,
            pillar: false,
            size_m: 0.024,
            profile_samples: 80,
            growth_samples: 420,
        },
        pigment: PigmentParams {
            diffusion: 0.25,
            a: 0.75,
            b: 0.09,
            eps: 0.05,
            pacemaker_rate: 0.003,
            substeps: 20,
            trail: 0.5,
        },
        palette: ShellPalette {
            // Dark brown-grey ground, pale specks laid down by the pigment waves
            ground: [0.30, 0.24, 0.18],
            ground_alt: [0.42, 0.36, 0.28],
            pigment: [0.86, 0.82, 0.72],
            pigment_alt: [0.74, 0.66, 0.55],
            spiral_line_strength: 0.35,
            pattern_u: [0.0, 4.2],
            mottle: 0.0,
            fineness: [1.0, 1.0],
            dashes: 0.55,
            // Orange with white bands, grey-white with brown specks, nearly black
            morphs: vec![
                [
                    [0.62, 0.36, 0.13],
                    [0.72, 0.48, 0.20],
                    [0.93, 0.89, 0.80],
                    [0.88, 0.80, 0.66],
                ],
                [
                    [0.68, 0.63, 0.55],
                    [0.58, 0.52, 0.43],
                    [0.36, 0.24, 0.16],
                    [0.30, 0.22, 0.18],
                ],
                [
                    [0.17, 0.14, 0.12],
                    [0.26, 0.21, 0.17],
                    [0.74, 0.69, 0.60],
                    [0.62, 0.52, 0.42],
                ],
            ],
        },
    }
}

/// Dove shell (*Columbella*): small, stout and heavy, the body whorl most of its height, with a long
/// narrow mouth under a thickened lip and a smooth surface. White, netted and spotted with brown.
pub fn columbella() -> ShellSpecies {
    let thread = |u: f32| SpiralCord {
        u,
        width: 0.10,
        height: 0.025,
        beads_per_turn: 0.0,
        bead_contrast: 0.0,
    };
    ShellSpecies {
        name: "Columbella",
        form: ShellParams {
            turns: 6.5,
            gain_per_turn: 1.50,
            spire_half_angle_deg: 27.0,
            // Upper suture, swollen shoulder, long body whorl narrowing to the short canal,
            // columella, inner wall (hidden).
            profile: vec![
                [-0.48, 0.87],
                [0.00, 0.72],
                [0.42, 0.12],
                [0.52, -0.95],
                [0.08, -2.00],
                [-0.58, -3.10],
                [-1.30, -3.95],
                [-2.00, -4.40],
                [-2.30, -4.05],
                [-1.70, -2.40],
                [-1.45, -0.90],
                [-1.45, 0.50],
                [-1.00, 0.87],
            ],
            profile_weights: vec![
                2.5, 3.0, 3.0, 3.0, 2.5, 2.0, 1.2, 0.8, 0.5, 0.3, 0.2, 0.2, 0.2,
            ],
            cords: vec![
                thread(4.2),
                thread(4.5),
                thread(4.8),
                thread(5.1),
                thread(5.4),
                thread(5.7),
            ],
            spines: None,
            axial_ribs_per_turn: 0.0,
            axial_rib_height: 0.0,
            axial_rib_sharpness: 1.0,
            axial_rib_u: [0.0, 4.0],
            varix_every_turns: 0.0,
            varix_height: 0.0,
            lip_obliquity: 0.12,
            lip_lead_u: 2.6,
            lip_slant_over: 6.5,
            lip_flare: 0.16,
            fresh_turns: 0.0,
            wall_thickness: 0.26,
            protoconch_turns: 1.5,
            pillar: true,
            size_m: 0.013,
            profile_samples: 56,
            growth_samples: 180,
        },
        pigment: PigmentParams {
            diffusion: 0.45,
            a: 0.75,
            b: 0.08,
            eps: 0.05,
            pacemaker_rate: 0.0045,
            substeps: 24,
            trail: 0.62,
        },
        palette: ShellPalette {
            ground: [0.84, 0.76, 0.62],
            ground_alt: [0.74, 0.47, 0.17],
            pigment: [0.27, 0.13, 0.08],
            pigment_alt: [0.17, 0.10, 0.10],
            spiral_line_strength: 0.10,
            pattern_u: [0.0, 8.0],
            mottle: 1.0,
            fineness: [1.9, 1.9],
            dashes: 0.0,
            // Chestnut net on cream, dark brown on grey-white
            morphs: vec![
                [
                    [0.86, 0.79, 0.66],
                    [0.76, 0.62, 0.42],
                    [0.42, 0.22, 0.11],
                    [0.36, 0.18, 0.10],
                ],
                [
                    [0.80, 0.77, 0.70],
                    [0.62, 0.55, 0.46],
                    [0.22, 0.14, 0.10],
                    [0.25, 0.17, 0.14],
                ],
            ],
        },
    }
}

/// *Nassarius*: an egg-shaped shell with a pointed spire, folded lengthwise and crossed by fine
/// spiral grooves, a round mouth with a notch for the siphon, cream with soft brown bands.
pub fn nassarius() -> ShellSpecies {
    let cord = |u: f32| SpiralCord {
        u,
        width: 0.16,
        height: 0.07,
        // Beads where they cross the ribs
        beads_per_turn: 15.0,
        bead_contrast: 0.7,
    };
    ShellSpecies {
        name: "Nassarius",
        form: ShellParams {
            turns: 7.5,
            gain_per_turn: 1.44,
            spire_half_angle_deg: 23.0,
            // Upper suture, shoulder, round whorl, base drawn in to the short canal, columella,
            // inner wall (hidden).
            profile: vec![
                [-0.39, 0.92],
                [0.08, 0.72],
                [0.42, 0.10],
                [0.52, -0.65],
                [0.30, -1.40],
                [-0.30, -2.05],
                [-1.00, -2.60],
                [-1.55, -2.90],
                [-1.90, -2.55],
                [-1.55, -1.50],
                [-1.40, -0.40],
                [-1.40, 0.50],
                [-0.95, 0.92],
            ],
            profile_weights: vec![
                2.5, 3.0, 3.0, 3.0, 2.2, 1.8, 1.0, 0.6, 0.4, 0.3, 0.2, 0.2, 0.2,
            ],
            cords: [0.5, 0.95, 1.4, 1.85, 2.3, 2.75, 3.2, 3.65, 4.1, 4.55, 5.0]
                .map(cord)
                .to_vec(),
            spines: None,
            axial_ribs_per_turn: 15.0,
            axial_rib_height: 0.17,
            axial_rib_sharpness: 1.5,
            axial_rib_u: [0.2, 4.0],
            varix_every_turns: 0.0,
            varix_height: 0.0,
            lip_obliquity: 0.10,
            lip_lead_u: 2.6,
            lip_slant_over: 6.5,
            lip_flare: 0.12,
            fresh_turns: 0.0,
            wall_thickness: 0.18,
            protoconch_turns: 1.8,
            pillar: true,
            size_m: 0.021,
            profile_samples: 72,
            growth_samples: 320,
        },
        pigment: PigmentParams {
            diffusion: 5.0,
            a: 0.75,
            b: 0.06,
            eps: 0.045,
            pacemaker_rate: 0.0003,
            substeps: 60,
            trail: 0.92,
        },
        palette: ShellPalette {
            ground: [0.84, 0.77, 0.64],
            ground_alt: [0.72, 0.62, 0.48],
            pigment: [0.55, 0.40, 0.27],
            pigment_alt: [0.40, 0.29, 0.21],
            spiral_line_strength: 0.20,
            pattern_u: [0.0, 4.6],
            mottle: 0.45,
            fineness: [1.6, 1.6],
            dashes: 0.0,
            // Olive grey, warm brown
            morphs: vec![
                [
                    [0.62, 0.59, 0.49],
                    [0.50, 0.47, 0.37],
                    [0.32, 0.27, 0.19],
                    [0.27, 0.22, 0.17],
                ],
                [
                    [0.74, 0.62, 0.48],
                    [0.62, 0.48, 0.34],
                    [0.42, 0.26, 0.16],
                    [0.36, 0.22, 0.15],
                ],
            ],
        },
    }
}

/// *Collonista*: a tiny, round, thick-walled top-shell of a few swollen whorls under a low spire,
/// smooth but for faint threads, cream blotched with red-brown.
pub fn collonista() -> ShellSpecies {
    let thread = |u: f32| SpiralCord {
        u,
        width: 0.16,
        height: 0.02,
        beads_per_turn: 0.0,
        bead_contrast: 0.0,
    };
    ShellSpecies {
        name: "Collonista",
        form: ShellParams {
            turns: 5.0,
            gain_per_turn: 1.62,
            spire_half_angle_deg: 36.0,
            // Upper suture, round outer wall and base, columella, inner wall (hidden)
            profile: vec![
                [-0.55, 0.87],
                [0.12, 0.72],
                [0.62, 0.15],
                [0.72, -0.65],
                [0.40, -1.45],
                [-0.40, -1.95],
                [-1.25, -1.95],
                [-1.80, -1.40],
                [-1.90, -0.40],
                [-1.60, 0.45],
                [-0.95, 0.87],
            ],
            profile_weights: vec![2.0, 2.5, 3.0, 3.0, 2.5, 2.0, 1.2, 0.8, 0.4, 0.2, 0.2],
            cords: [0.8, 1.4, 2.0, 2.6, 3.2, 3.8, 4.4].map(thread).to_vec(),
            spines: None,
            axial_ribs_per_turn: 0.0,
            axial_rib_height: 0.0,
            axial_rib_sharpness: 1.0,
            axial_rib_u: [0.0, 4.0],
            varix_every_turns: 0.0,
            varix_height: 0.0,
            lip_obliquity: 0.9,
            // Leads at the suture, so that the slanting lip lies over the head like the brim of a hat
            lip_lead_u: 0.0,
            lip_slant_over: 3.0,
            lip_flare: 0.05,
            fresh_turns: 0.0,
            wall_thickness: 0.16,
            protoconch_turns: 1.2,
            pillar: false,
            size_m: 0.0045,
            // Hundreds of them live in a tank, and none is seen from close by
            profile_samples: 32,
            growth_samples: 90,
        },
        pigment: PigmentParams {
            diffusion: 0.8,
            a: 0.75,
            b: 0.08,
            eps: 0.05,
            pacemaker_rate: 0.003,
            substeps: 24,
            trail: 0.75,
        },
        palette: ShellPalette {
            ground: [0.88, 0.82, 0.72],
            ground_alt: [0.78, 0.60, 0.46],
            pigment: [0.45, 0.20, 0.13],
            pigment_alt: [0.33, 0.15, 0.11],
            spiral_line_strength: 0.06,
            pattern_u: [0.0, 5.0],
            mottle: 0.35,
            fineness: [1.0, 1.0],
            dashes: 0.0,
            morphs: vec![],
        },
    }
}

/// *Lithopoma tectum*, the "Astraea" of the shops: a tall cone of flat whorls crossed by about 23 slanting folds,
/// which stand out as blunt knobs around the edge; a flat, scaly base. Whitish to tan under what grows on it.
pub fn astraea() -> ShellSpecies {
    /// Folds on a whorl (Wikipedia, *Lithopoma tectum*).
    const FOLDS: f32 = 23.0;
    let knobs = |u: f32, width: f32, height: f32| SpiralCord {
        u,
        width,
        height,
        beads_per_turn: FOLDS,
        bead_contrast: 0.95,
    };
    let scaly = |u: f32| SpiralCord {
        u,
        width: 0.10,
        height: 0.06,
        beads_per_turn: 2.0 * FOLDS,
        bead_contrast: 0.6,
    };
    let top = trochus();
    let mut cords = vec![
        knobs(0.30, 0.20, 0.08),
        knobs(1.00, 0.30, 0.10),
        knobs(2.15, 0.50, 0.34),
    ];
    cords.extend([3.3, 3.7, 4.1, 4.5, 4.9, 5.3].map(scaly));
    ShellSpecies {
        name: "Astraea",
        form: ShellParams {
            turns: 6.5,
            gain_per_turn: 1.42,
            spire_half_angle_deg: 32.0,
            cords,
            spines: None,
            axial_ribs_per_turn: FOLDS,
            axial_rib_height: 0.55,
            axial_rib_sharpness: 1.2,
            // Highest at the edge
            axial_rib_u: [0.2, 3.6],
            lip_flare: 0.02,
            fresh_turns: 0.0,
            wall_thickness: 0.13,
            size_m: 0.024,
            profile_samples: 112,
            growth_samples: 480,
            // The base is less hollow than in Trochus, without a navel
            profile: vec![
                [-0.53, 0.85],
                [0.00, 0.06],
                [0.56, -0.80],
                [0.60, -1.02],
                [-0.5, -1.22],
                [-1.5, -1.36],
                [-2.6, -1.40],
                [-3.05, -0.85],
                [-3.05, 0.4],
                [-2.2, 0.84],
                [-1.2, 0.84],
            ],
            ..top.form
        },
        pigment: PigmentParams {
            pacemaker_rate: 0.0012,
            substeps: 40,
            ..top.pigment
        },
        palette: ShellPalette {
            ground: [0.80, 0.76, 0.66],
            ground_alt: [0.66, 0.60, 0.46],
            pigment: [0.52, 0.42, 0.30],
            pigment_alt: [0.44, 0.36, 0.32],
            spiral_line_strength: 0.10,
            pattern_u: [0.0, 3.2],
            mottle: 0.35,
            fineness: [1.0, 1.0],
            dashes: 0.0,
            morphs: vec![],
        },
    }
}

/// *Lithopoma phoebium*, the spiny star "Astraea": a broad cone with a row of long triangular spines around the
/// edge of each whorl, rough with slanting folds above and rows of scales on its flat base.
pub fn star() -> ShellSpecies {
    /// Spines on a whorl: 12 to 17 (Bailey-Matthews museum).
    const SPINES: f32 = 12.0;
    let beads = |u: f32, width: f32, height: f32, per_turn: f32| SpiralCord {
        u,
        width,
        height,
        beads_per_turn: per_turn,
        bead_contrast: 0.85,
    };
    let kin = astraea();
    let mut cords = vec![
        beads(0.35, 0.18, 0.09, 2.0 * SPINES),
        beads(0.85, 0.16, 0.08, 3.0 * SPINES),
        beads(1.35, 0.16, 0.08, 3.0 * SPINES),
    ];
    cords.extend([3.25, 3.65, 4.05, 4.45, 4.85, 5.25].map(|u| beads(u, 0.11, 0.10, 4.0 * SPINES)));
    ShellSpecies {
        name: "Spiny star",
        form: ShellParams {
            turns: 4.5,
            gain_per_turn: 1.75,
            spire_half_angle_deg: 38.0,
            cords,
            spines: Some(Spines {
                u: 2.5,
                width: 1.15,
                per_turn: SPINES,
                length: 1.6,
                uneven: 0.35,
                share: 0.44,
                rise: 0.15,
            }),
            axial_ribs_per_turn: SPINES,
            axial_rib_height: 0.22,
            axial_rib_sharpness: 1.2,
            axial_rib_u: [0.2, 3.2],
            fresh_turns: 0.07,
            // Across with its spines
            size_m: 0.025,
            profile_samples: 120,
            growth_samples: 660,
            profile: vec![
                [-0.56, 0.83],
                [0.12, 0.46],
                [0.56, -0.15],
                [0.62, -0.88],
                [0.05, -1.45],
                [-0.7, -1.70],
                [-1.3, -1.60],
                [-1.85, -1.00],
                [-1.85, 0.2],
                [-1.5, 0.78],
                [-1.05, 0.88],
            ],
            ..kin.form
        },
        pigment: kin.pigment,
        palette: ShellPalette {
            ground: [0.76, 0.72, 0.60],
            ground_alt: [0.60, 0.56, 0.42],
            pigment: [0.42, 0.40, 0.26],
            pigment_alt: [0.50, 0.38, 0.26],
            // Olive, straw, reddish and grey ones
            morphs: vec![
                [
                    [0.80, 0.73, 0.56],
                    [0.68, 0.58, 0.40],
                    [0.55, 0.40, 0.22],
                    [0.48, 0.36, 0.24],
                ],
                [
                    [0.78, 0.68, 0.60],
                    [0.66, 0.50, 0.42],
                    [0.55, 0.32, 0.25],
                    [0.42, 0.34, 0.28],
                ],
                [
                    [0.72, 0.72, 0.66],
                    [0.54, 0.56, 0.46],
                    [0.34, 0.37, 0.26],
                    [0.40, 0.34, 0.30],
                ],
            ],
            ..kin.palette
        },
    }
}

/// *Turbo fluctuosus*: a heavy turban of few, swiftly growing round whorls with a low spire, wound with beaded
/// ridges, those of the shoulder and the middle grown into knobs. Brown to olive, the ridges chequered with
/// cream; pearl inside.
pub fn turbo() -> ShellSpecies {
    let ridge = |u: f32| SpiralCord {
        u,
        width: 0.17,
        height: 0.045,
        beads_per_turn: 38.0,
        bead_contrast: 0.7,
    };
    let knobs = |u: f32, height: f32| SpiralCord {
        u,
        width: 0.34,
        height,
        beads_per_turn: 13.0,
        bead_contrast: 0.9,
    };
    let mut cords = vec![knobs(1.35, 0.24), knobs(3.1, 0.13)];
    cords.extend([0.4, 0.85, 1.85, 2.25, 2.65, 3.6, 4.0, 4.4, 4.8, 5.2].map(ridge));
    let small = collonista();
    ShellSpecies {
        name: "Turbo",
        form: ShellParams {
            turns: 4.8,
            gain_per_turn: 1.95,
            spire_half_angle_deg: 36.0,
            // Upper suture, sloping shoulder, round outer wall and base, columella, inner wall (hidden)
            profile: vec![
                [-0.56, 0.86],
                [0.02, 0.66],
                [0.52, 0.12],
                [0.68, -0.62],
                [0.42, -1.36],
                [-0.25, -1.86],
                [-1.05, -1.98],
                [-1.60, -1.50],
                [-1.75, -0.45],
                [-1.50, 0.45],
                [-0.95, 0.86],
            ],
            cords,
            lip_obliquity: 0.8,
            lip_flare: 0.04,
            fresh_turns: 0.0,
            wall_thickness: 0.12,
            size_m: 0.034,
            profile_samples: 112,
            growth_samples: 460,
            ..small.form
        },
        pigment: PigmentParams {
            diffusion: 0.35,
            pacemaker_rate: 0.006,
            substeps: 22,
            trail: 0.6,
            ..small.pigment
        },
        palette: ShellPalette {
            // Brown to olive patches netted with dark brown leave cream spots
            ground: [0.70, 0.62, 0.43],
            ground_alt: [0.36, 0.28, 0.13],
            pigment: [0.19, 0.12, 0.07],
            pigment_alt: [0.15, 0.14, 0.09],
            spiral_line_strength: 0.40,
            pattern_u: [0.0, 6.0],
            mottle: 1.0,
            fineness: [1.0, 1.0],
            dashes: 0.0,
            morphs: vec![],
        },
    }
}

/// *Stomatella*: a thin glossy ear of about three whorls, the last of which is nearly the whole
/// shell. Its surface comes from [`ear_shell`]; the form here only lays out the pigment atlas,
/// whose columns run around the shell.
pub fn stomatella() -> ShellSpecies {
    let around = |k: usize| {
        let a = k as f32 / 8.0 * TAU;
        [a.cos(), a.sin()]
    };
    let mut form = trochus().form;
    form.profile = (0..8).map(around).collect();
    form.profile_weights = Vec::new();
    form.cords = Vec::new();
    form.size_m = 0.014;
    ShellSpecies {
        name: "Stomatella",
        form,
        pigment: PigmentParams {
            diffusion: 0.8,
            a: 0.75,
            b: 0.07,
            eps: 0.05,
            pacemaker_rate: 0.0016,
            substeps: 26,
            trail: 0.72,
        },
        palette: ShellPalette {
            // Olive to pinkish brown with cream flecks in spiral rows
            ground: [0.34, 0.27, 0.17],
            ground_alt: [0.44, 0.30, 0.25],
            pigment: [0.80, 0.73, 0.58],
            pigment_alt: [0.16, 0.12, 0.09],
            spiral_line_strength: 0.0,
            pattern_u: [0.0, 8.0],
            mottle: 0.75,
            // Its atlas runs from the apex to the lip, not along whorls
            fineness: [1.0, 0.06],
            dashes: 0.0,
            // Green with dark flecks, wine red, purple-black with white ones, plain olive, and gold and cream with rays of
            // blue-green. The skin of the same animal goes with
            // them: see `colour_spread` in `snail_body.gdshader`
            morphs: vec![
                [
                    [0.33, 0.36, 0.17],
                    [0.45, 0.44, 0.24],
                    [0.13, 0.15, 0.08],
                    [0.78, 0.76, 0.58],
                ],
                [
                    [0.42, 0.13, 0.12],
                    [0.52, 0.24, 0.20],
                    [0.82, 0.66, 0.58],
                    [0.20, 0.06, 0.07],
                ],
                [
                    [0.11, 0.08, 0.12],
                    [0.19, 0.14, 0.17],
                    [0.85, 0.83, 0.80],
                    [0.70, 0.66, 0.68],
                ],
                // After a photo from the project owner
                [
                    [0.36, 0.33, 0.07],
                    [0.28, 0.26, 0.05],
                    [0.40, 0.38, 0.12],
                    [0.30, 0.24, 0.05],
                ],
                [
                    [0.88, 0.76, 0.48],
                    [0.80, 0.58, 0.24],
                    [0.34, 0.46, 0.40],
                    [0.56, 0.48, 0.30],
                ],
            ],
        },
    }
}

/// An ear-shaped shell `length_m` long, lying open side down on `y = 0` with the head end at `+Z`
/// and the low spire near the back. Rings around the off-centre apex are former lips, larger by
/// the same factor each time; the suture between the whorls follows a logarithmic spiral.
/// Channels as in [`ShellMesh::mesh`].
pub fn ear_shell(length_m: f32) -> ProcMesh {
    const RINGS: usize = 72;
    const SEGS: usize = 176;
    /// Growth per whorl.
    const GAIN: f32 = 5.0;
    // Shares of the length, by eye: half the width and length, height, and place of the apex (across, ahead)
    const HALF: [f32; 2] = [0.33, 0.5];
    const HEIGHT: f32 = 0.19;
    const APEX: [f32; 2] = [-0.09, -0.34];
    /// Size of the first ring against the last.
    const SMALLEST: f32 = 0.012;
    /// Fine spiral threads around the shell, and how high they stand (share of the length).
    const THREADS: f32 = 22.0;
    const THREAD: f32 = 0.0008;
    /// How much more one side bulges than the other: the outline of an egg.
    const EGG: f32 = 0.10;
    /// The apex end of the atlas is left out: this shell has no worn spire.
    const ATLAS_FROM: f32 = 0.25;
    let half = HALF.map(|v| v * length_m);
    let height = HEIGHT * length_m;
    let apex = APEX.map(|v| v * length_m);
    // Ring sizes: even steps towards the lip, crowded at the apex
    let size = |r: usize| SMALLEST + 0.988 * (r as f32 / (RINGS - 1) as f32).powf(1.6);
    let mut relief = Vec::with_capacity(RINGS * SEGS);
    let mut pos = Vec::with_capacity(RINGS * SEGS);
    for r in 0..RINGS {
        let v = size(r);
        for k in 0..SEGS {
            let a = k as f32 / SEGS as f32 * TAU;
            let whorl = (v.ln() / GAIN.ln() - a / TAU).rem_euclid(1.0);
            // Each whorl bulges and dips into the suture, which fades out on the body whorl
            let coil = 1.0 - smoothstep(0.45, 0.95, v);
            let bulge = (whorl * PI).sin().sqrt() * 0.42 * v.powf(0.7) * coil;
            let threads = (0.5 + 0.5 * (a * THREADS).cos()) * smoothstep(0.1, 0.5, v);
            let egg = 1.0 + EGG * a.sin() * v;
            let y = (1.0 - v.powf(2.3)).max(0.0).powf(0.62) + bulge - 0.10 * coil * v;
            pos.push([
                lerp(apex[0], 0.0, v) + half[0] * v * a.cos() * egg,
                y * height + threads * THREAD * length_m,
                lerp(apex[1], 0.0, v) + half[1] * v * a.sin(),
            ]);
            relief.push(0.25 * threads + bulge);
        }
    }
    let up = grid_normals(&pos, RINGS, SEGS, true, 1.0);
    let sign = if up.iter().map(|n| n[1]).sum::<f32>() < 0.0 {
        -1.0
    } else {
        1.0
    };
    let mut mesh = ProcMesh::default();
    for (i, q) in pos.iter().enumerate() {
        let (r, k) = (i / SEGS, i % SEGS);
        let region = if r == RINGS - 1 {
            REGION_LIP
        } else {
            REGION_OUTER
        };
        mesh.push_vertex(
            *q,
            scale3(up[i], sign),
            [
                k as f32 / SEGS as f32,
                ATLAS_FROM + (1.0 - ATLAS_FROM) * size(r),
            ],
            [relief[i], region],
            [1.0; 4],
        );
    }
    let at = |r: usize, k: usize| (r * SEGS + k % SEGS) as u32;
    for r in 0..RINGS - 1 {
        for k in 0..SEGS {
            mesh.push_tri_oriented(at(r, k), at(r, k + 1), at(r + 1, k));
            mesh.push_tri_oriented(at(r, k + 1), at(r + 1, k + 1), at(r + 1, k));
        }
    }
    mesh
}

/// Closed centripetal-ish (uniform) Catmull-Rom loop through `pts`, evaluated at `u ∈ [0, n)`.
fn catmull_rom_closed(pts: &[[f32; 2]], u: f32) -> [f32; 2] {
    let n = pts.len() as i32;
    let i = u.floor() as i32;
    let t = u - i as f32;
    let p = |k: i32| pts[k.rem_euclid(n) as usize];
    let (p0, p1, p2, p3) = (p(i - 1), p(i), p(i + 1), p(i + 2));
    let t2 = t * t;
    let t3 = t2 * t;
    let mut out = [0.0; 2];
    for k in 0..2 {
        out[k] = 0.5
            * ((2.0 * p1[k])
                + (-p0[k] + p2[k]) * t
                + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t2
                + (-p0[k] + 3.0 * p1[k] - 3.0 * p2[k] + p3[k]) * t3);
    }
    out
}

/// Sample the generating curve uniformly by weighted arc length. Returns
/// `(point, outward normal, u)`.
fn sample_profile(
    pts: &[[f32; 2]],
    weights: &[f32],
    samples: usize,
) -> Vec<([f32; 2], [f32; 2], f32)> {
    /// Steps along the curve for each sample, and step to either side for its slope (control points).
    const FINER: usize = 16;
    const STEP: f32 = 1e-3;
    let n = pts.len() as f32;
    let fine = samples * FINER;
    let mut cum = vec![0.0f32; fine + 1];
    let mut prev = catmull_rom_closed(pts, 0.0);
    for i in 1..=fine {
        let uq = i as f32 / fine as f32 * n;
        let q = catmull_rom_closed(pts, uq);
        let w = weights
            .get(((uq - 1e-6).max(0.0)) as usize)
            .copied()
            .unwrap_or(1.0);
        cum[i] = cum[i - 1] + w * ((q[0] - prev[0]).powi(2) + (q[1] - prev[1]).powi(2)).sqrt();
        prev = q;
    }
    let total = cum[fine];
    // Signed area to orient normals outward regardless of control point order
    let mut area = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    let orient = if area > 0.0 { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(samples);
    let mut j = 0usize;
    for s in 0..samples {
        let target = s as f32 / samples as f32 * total;
        while j < fine && cum[j + 1] < target {
            j += 1;
        }
        let seg = (cum[j + 1] - cum[j]).max(1e-9);
        let u = (j as f32 + (target - cum[j]) / seg) / fine as f32 * n;
        let p = catmull_rom_closed(pts, u);
        let a = catmull_rom_closed(pts, u - STEP);
        let b = catmull_rom_closed(pts, u + STEP);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
        // Outward normal of a counter-clockwise loop is (dy, -dx)
        let nrm = [orient * d[1] / l, -orient * d[0] / l];
        out.push((p, nrm, u));
    }
    out
}

/// Periodic distance between two control-point parameters on a loop of length `n`.
fn loop_dist(a: f32, b: f32, n: f32) -> f32 {
    let d = (a - b).rem_euclid(n);
    d.min(n - d)
}

/// How far the lip at profile parameter `u` is behind its most advanced point (radians of growth).
fn lip_lag(p: &ShellParams, u: f32) -> f32 {
    let off = loop_dist(u, p.lip_lead_u, p.profile.len() as f32);
    p.lip_obliquity * smoothstep(0.0, 1.0, off / p.lip_slant_over)
}

/// Sculpture displacement (units of `h`) at profile parameter `u` and growth turn `turn`
/// (whorls from the apex).
fn sculpture(p: &ShellParams, u: f32, turn: f32, n_ctrl: f32) -> f32 {
    /// A cord is not felt beyond so many half-widths from its middle.
    const CORD_ENDS: f32 = 3.0;
    /// Beads are this sharp (their half-width is 1/4.5 of their distance) and this high, against a smooth cord, so
    /// that both hold about as much shell.
    const BEAD_SHARP: f32 = 4.5;
    const BEAD_HIGH: f32 = 1.6;
    /// Half-width of a varix (whorls).
    const VARIX_WIDTH: f32 = 0.025;
    let mut d = 0.0;
    for c in &p.cords {
        let w = loop_dist(u, c.u, n_ctrl) / c.width.max(1e-4);
        if w > CORD_ENDS {
            continue;
        }
        let profile = (-w * w).exp();
        let bead = if c.beads_per_turn > 0.0 {
            // Picado nodule term: Gaussian bumps repeating along the growth spiral
            let ph = (turn * c.beads_per_turn).fract() - 0.5;
            let g = (-(ph * BEAD_SHARP).powi(2)).exp();
            (1.0 - c.bead_contrast) + c.bead_contrast * BEAD_HIGH * g
        } else {
            1.0
        };
        d += c.height * profile * bead;
    }
    if p.axial_ribs_per_turn > 0.0 && u >= p.axial_rib_u[0] && u <= p.axial_rib_u[1] {
        let span = p.axial_rib_u[1] - p.axial_rib_u[0];
        let along = ((u - p.axial_rib_u[0]) / span * PI).sin();
        let rib =
            (0.5 + 0.5 * (turn * p.axial_ribs_per_turn * TAU).cos()).powf(p.axial_rib_sharpness);
        d += p.axial_rib_height * rib * along;
    }
    if p.varix_every_turns > 0.0 && p.varix_height > 0.0 {
        let ph = (turn / p.varix_every_turns).fract();
        let dist = ph.min(1.0 - ph) * p.varix_every_turns; // whorls
        d += p.varix_height * (-(dist / VARIX_WIDTH).powi(2)).exp();
    }
    // Smooth protoconch, sculpture fading in over the first whorls
    d * smoothstep(p.protoconch_turns * 0.6, p.protoconch_turns + 0.8, turn)
}

/// How far a spine takes a point outwards and towards the tip (units of `h`).
fn spine(p: &ShellParams, u: f32, turn: f32, n_ctrl: f32) -> [f32; 2] {
    /// How hollow the sides of the cone are, how blunt its end (share of its root), and how much steeper the end of
    /// a spine rises than its root.
    const HOLLOW: f32 = 1.5;
    const BLUNT: f32 = 0.35;
    const CURL: f32 = 1.5;
    /// They start small on the first whorls after the smooth ones.
    const GROW_IN_TURNS: f32 = 1.5;
    let Some(s) = p.spines else {
        return [0.0; 2];
    };
    let at = turn * s.per_turn;
    let across = loop_dist(u, s.u, n_ctrl) / s.width;
    let along = (at.fract() - 0.5).abs() / s.share;
    let off = (across * across + along * along).sqrt();
    if off >= 1.0 {
        return [0.0; 2];
    }
    let own = 1.0 - s.uneven * hash_f32(hash_u32(at as u32));
    let grown = smoothstep(p.protoconch_turns, p.protoconch_turns + GROW_IN_TURNS, turn);
    let blunt = |x: f32| (x * x + BLUNT * BLUNT).sqrt() - BLUNT;
    let up = (1.0 - blunt(off) / blunt(1.0)).powf(HOLLOW);
    let out = s.length * own * grown * up;
    [out, s.rise * out * (1.0 + CURL * up)]
}

/// Result of growing a shell.
#[derive(Clone, Debug)]
pub struct ShellMesh {
    /// Outer surface, inner (nacreous) wall and lip, in metres, apex up `+Y`, coiling axis on `Y`,
    /// aperture facing `+Z`. `uv = (position along generating curve 0..1, growth 0..1)`,
    /// `uv2 = (sculpture relief 0..1, region)` with region 0 outer, 1 inner wall, 0.5 lip.
    pub mesh: ProcMesh,
    /// Height of the shell along its axis (m) and its largest radius (m).
    pub height_m: f32,
    pub radius_m: f32,
    /// Lowest point on the axis (m) relative to the apex at the origin (negative).
    pub base_y: f32,
    /// Centre of the aperture (m).
    pub aperture_center: [f32; 3],
    /// Unit normal of the aperture plane, pointing out of the shell.
    pub aperture_normal: [f32; 3],
    /// Outer edge of the lip, once around.
    pub lip: Vec<[f32; 3]>,
}

/// Grow the shell surface described by `p`.
pub fn grow_shell(p: &ShellParams) -> ShellMesh {
    /// A shell must grow at least a little with each whorl.
    const LEAST_GAIN: f32 = 1.01;
    /// Steps of the growth spiral for each row; rows lie closer where the whorl is large, by this exponent of its
    /// size, which counts as no smaller than this.
    const FINER: usize = 8;
    const CLOSER: f32 = 0.75;
    const SMALLEST: f32 = 0.06;
    /// The outer lip flares over this last part of a whorl.
    const FLARE_OVER: f32 = 0.08;
    /// Rings that round the lip, and how far it bulges against its thickness.
    const LIP_STEPS: usize = 4;
    const LIP_BULGE: f32 = 0.45;
    let g_turn = p.gain_per_turn.max(LEAST_GAIN);
    let cot_alpha = g_turn.ln() / TAU;
    let h = (g_turn - 1.0) / (g_turn + 1.0);
    let beta = p.spire_half_angle_deg.to_radians();
    // Cone frame in the radial plane (r, z): generatrix down-and-out, outward cone normal.
    let t_hat = [beta.sin(), -beta.cos()];
    let n_hat = [beta.cos(), beta.sin()];
    let center = t_hat; // A = 1

    let n_ctrl = p.profile.len() as f32;
    let prof = sample_profile(&p.profile, &p.profile_weights, p.profile_samples);
    let cols = prof.len();
    let theta_min = -p.turns * TAU;

    // Growth sampling: denser where the whorl is large (step ∝ 1 / max(g, floor)).
    let fine = p.growth_samples * FINER;
    let mut cumw = vec![0.0f32; fine + 1];
    for i in 1..=fine {
        let th = theta_min + (i as f32 - 0.5) / fine as f32 * (-theta_min);
        let g = (th * cot_alpha).exp();
        cumw[i] = cumw[i - 1] + g.max(SMALLEST).powf(CLOSER);
    }
    let rows = p.growth_samples;
    let mut tau = Vec::with_capacity(rows);
    let mut j = 0usize;
    for r in 0..rows {
        let target = r as f32 / (rows - 1) as f32 * cumw[fine];
        while j < fine && cumw[j + 1] < target {
            j += 1;
        }
        let seg = (cumw[j + 1] - cumw[j]).max(1e-12);
        tau.push(((j as f32 + (target - cumw[j]) / seg) / fine as f32).clamp(0.0, 1.0));
    }

    // Per-column end of growth: the lip is oblique, leading at `lip_lead_u`.
    let theta_end: Vec<f32> = prof.iter().map(|(_, _, u)| -lip_lag(p, *u)).collect();

    // 1 at the lip, 0 where the shell is no longer new
    let fresh = |to_lip: f32| {
        if p.fresh_turns > 0.0 {
            1.0 - smoothstep(0.5 * p.fresh_turns, p.fresh_turns, to_lip)
        } else {
            0.0
        }
    };
    let point = |th: f32, k: usize, inner: Option<f32>| -> ([f32; 3], f32) {
        let (pt, nrm, u) = prof[k];
        let g = (th * cot_alpha).exp();
        let turn = (th - theta_min) / TAU;
        let to_lip = (theta_end[k] - th) / TAU;
        let carved = sculpture(p, u, turn, n_ctrl) * (1.0 - fresh(to_lip));
        let mut d = carved;
        d += p.lip_flare * (1.0 - smoothstep(0.0, FLARE_OVER, to_lip));
        let relief = d;
        // The inner wall runs smoothly at its depth under the sculpture
        let out = match inner {
            Some(depth) => {
                d -= carved + depth;
                [0.0; 2]
            }
            None => spine(p, u, turn, n_ctrl),
        };
        let r = center[0] + h * (pt[0] + nrm[0] * d + out[0]);
        let z = center[1] + h * (pt[1] + nrm[1] * d + out[1]);
        // Dextral coiling: seen from the apex the whorls run clockwise, so the aperture lies on
        // the right when the apex points up and the aperture faces the viewer.
        let (s, c) = th.sin_cos();
        ([g * r * c, g * z, g * r * s], relief)
    };

    let mut mesh = ProcMesh::default();
    // Outer surface
    let mut outer = Vec::with_capacity(rows * cols);
    let mut relief = Vec::with_capacity(rows * cols);
    for (r, &tv) in tau.iter().enumerate() {
        let _ = r;
        for k in 0..cols {
            let th = theta_min + (theta_end[k] - theta_min) * tv;
            let (q, rel) = point(th, k, None);
            outer.push(q);
            relief.push(rel);
        }
    }
    // Inner wall, offset inward by the wall thickness (thins toward the apex like real shells)
    let mut inner = Vec::with_capacity(rows * cols);
    for &tv in tau.iter() {
        for k in 0..cols {
            let th = theta_min + (theta_end[k] - theta_min) * tv;
            let (q, _) = point(th, k, Some(p.wall_thickness));
            inner.push(q);
        }
    }

    // Orientation: outward normal of the generating loop maps to the surface normal whose sign we
    // fix by testing against the radial direction at the periphery of the last whorl.
    let mut n_out = grid_normals(&outer, rows, cols, true, 1.0);
    {
        let probe_row = rows - 2;
        let mut score = 0.0;
        for k in 0..cols {
            let q = outer[probe_row * cols + k];
            let radial = normalize([q[0], 0.0, q[2]]);
            let (_, nrm, _) = prof[k];
            // Profile points facing out of the cone should agree with radial outward
            let w = nrm[0] * n_hat[0] + nrm[1] * n_hat[1];
            score += dot(n_out[probe_row * cols + k], radial) * w;
        }
        if score < 0.0 {
            for n in &mut n_out {
                *n = scale3(*n, -1.0);
            }
        }
    }
    let n_in: Vec<[f32; 3]> = grid_normals(&inner, rows, cols, true, 1.0);
    // Inner normals must point into the cavity: opposite of the matching outer normals.
    let flip_in = {
        let mut s = 0.0;
        for i in (rows / 2) * cols..rows * cols {
            s += dot(n_in[i], n_out[i]);
        }
        s > 0.0
    };
    let n_in: Vec<[f32; 3]> = n_in
        .into_iter()
        .map(|n| if flip_in { scale3(n, -1.0) } else { n })
        .collect();

    let max_rel = relief.iter().cloned().fold(1e-6f32, f32::max);
    let base_outer = mesh.vertex_count() as u32;
    for r in 0..rows {
        for k in 0..cols {
            let i = r * cols + k;
            let new = fresh((theta_end[k] - theta_min) * (1.0 - tau[r]) / TAU);
            mesh.push_vertex(
                outer[i],
                n_out[i],
                [k as f32 / cols as f32, tau[r]],
                [
                    (relief[i] / max_rel).clamp(0.0, 1.0),
                    REGION_OUTER + (REGION_FRESH - REGION_OUTER) * new,
                ],
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }
    grid_indices(&mut mesh, base_outer, rows, cols, true);
    // The first whorl is closed at its tip
    let tip = outer[..cols]
        .iter()
        .fold([0.0; 3], |a, q| add(a, scale3(*q, 1.0 / cols as f32)));
    let tip_at = mesh.vertex_count() as u32;
    mesh.push_vertex(
        tip,
        [0.0, 1.0, 0.0],
        [0.0, 0.0],
        [0.0, REGION_OUTER],
        [1.0; 4],
    );
    for k in 0..cols as u32 {
        mesh.push_tri_oriented(tip_at, base_outer + k, base_outer + (k + 1) % cols as u32);
    }
    // The inner wall is only ever visible through the last whorl; skip the hidden spire.
    let first_inner_row = rows.saturating_sub(rows / 3);
    let base_inner = mesh.vertex_count() as u32;
    for r in first_inner_row..rows {
        for k in 0..cols {
            let i = r * cols + k;
            mesh.push_vertex(
                inner[i],
                n_in[i],
                [k as f32 / cols as f32, tau[r]],
                [0.0, REGION_INNER],
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }
    grid_indices(&mut mesh, base_inner, rows - first_inner_row, cols, true);
    // Lip: a rounded strip joining outer and inner edge of the last row.
    let last = rows - 1;
    let base_lip = mesh.vertex_count() as u32;
    for sidx in 0..=LIP_STEPS {
        let f = sidx as f32 / LIP_STEPS as f32;
        for k in 0..cols {
            let a = outer[last * cols + k];
            let b = inner[last * cols + k];
            let mid = lerp3(a, b, f);
            // Bulge forward along the growth direction to round the lip edge.
            let fwd = normalize(sub(outer[last * cols + k], outer[(last - 1) * cols + k]));
            let bulge = (f * PI).sin() * length(sub(a, b)) * LIP_BULGE;
            let q = add(mid, scale3(fwd, bulge));
            let na = n_out[last * cols + k];
            let nb = n_in[last * cols + k];
            let nrm = normalize(add(
                add(scale3(na, (1.0 - f) * (1.0 - f)), scale3(nb, f * f)),
                scale3(fwd, (f * PI).sin() * 1.5),
            ));
            mesh.push_vertex(
                q,
                nrm,
                [k as f32 / cols as f32, 1.0],
                [SMOOTH_RELIEF, REGION_LIP],
                [1.0, 1.0, 1.0, 1.0],
            );
        }
    }
    grid_indices(&mut mesh, base_lip, LIP_STEPS + 1, cols, true);

    if p.pillar {
        push_pillar(&mut mesh, p, h, center);
    }

    // Scale to the requested size. Apex at origin, axis = +Y.
    let (lo, hi) = mesh.bounds();
    let height = hi[1] - lo[1];
    let radius = mesh
        .positions
        .iter()
        .map(|q| (q[0] * q[0] + q[2] * q[2]).sqrt())
        .fold(0.0f32, f32::max);
    let largest = height.max(2.0 * radius).max(1e-6);
    let s = p.size_m / largest;
    for q in &mut mesh.positions {
        *q = scale3(*q, s);
    }
    let mut ap = [0.0f32; 3];
    for k in 0..cols {
        ap = add(ap, mesh.positions[base_outer as usize + last * cols + k]);
    }
    ap = scale3(ap, 1.0 / cols as f32);
    // Newell's method on the lip ring, signed along the growth direction
    let mut an = [0.0f32; 3];
    let mut grow = [0.0f32; 3];
    for k in 0..cols {
        let a = mesh.positions[base_outer as usize + last * cols + k];
        let b = mesh.positions[base_outer as usize + last * cols + (k + 1) % cols];
        an[0] += (a[1] - b[1]) * (a[2] + b[2]);
        an[1] += (a[2] - b[2]) * (a[0] + b[0]);
        an[2] += (a[0] - b[0]) * (a[1] + b[1]);
        grow = add(
            grow,
            sub(
                a,
                mesh.positions[base_outer as usize + (last - 1) * cols + k],
            ),
        );
    }
    let mut an = normalize(an);
    if dot(an, grow) < 0.0 {
        an = scale3(an, -1.0);
    }
    ShellMesh {
        height_m: height * s,
        radius_m: radius * s,
        base_y: lo[1] * s,
        aperture_center: ap,
        aperture_normal: an,
        lip: (0..cols)
            .map(|k| mesh.positions[base_outer as usize + last * cols + k])
            .collect(),
        mesh,
    }
}

/// The columella: it fills the axis up to the inner side of the whorls and ends at the canal.
fn push_pillar(mesh: &mut ProcMesh, p: &ShellParams, h: f32, center: [f32; 2]) {
    const SEGS: usize = 28;
    /// It touches the inner side of the whorls, a little inside them.
    const OVERLAP: f32 = 1.03;
    /// Rings along the cone of the spire.
    const SPIRE_RINGS: usize = 12;
    /// Its rounded end: how far it goes on (whorl half-heights), and rings on it.
    const END: f32 = 0.5;
    const END_RINGS: [f32; 3] = [0.35, 0.7, 0.95];
    /// Its place in the atlas of colours, along the curve and along the growth: start and how far on.
    const ATLAS: [[f32; 2]; 2] = [[0.30, 0.25], [0.84, 0.12]];
    let bottom = (0..p.profile.len())
        .min_by(|&a, &b| p.profile[a][1].total_cmp(&p.profile[b][1]))
        .expect("a profile");
    // (radius, height) down the axis: along the cone of the spire, then the inner side of the last
    // whorl
    let mut line: Vec<[f32; 2]> = Vec::new();
    let inner: Vec<[f32; 2]> = p.profile[bottom + 1..]
        .iter()
        .rev()
        .filter(|q| q[1] < 0.0)
        .map(|q| [OVERLAP * (center[0] + h * q[0]), center[1] + h * q[1]])
        .collect();
    let top = inner[0];
    line.extend((1..SPIRE_RINGS).map(|i| top.map(|v| v * i as f32 / SPIRE_RINGS as f32)));
    line.extend(&inner);
    let end = inner[inner.len() - 1];
    for f in END_RINGS {
        line.push([end[0] * (1.0 - f * f).sqrt(), end[1] - END * h * f]);
    }
    let ring = |r: usize, k: usize| {
        let (s, c) = (k as f32 / SEGS as f32 * TAU).sin_cos();
        [line[r][0] * c, line[r][1], line[r][0] * s]
    };
    let pos: Vec<[f32; 3]> = (0..line.len() * SEGS)
        .map(|i| ring(i / SEGS, i % SEGS))
        .collect();
    let normals = grid_normals(&pos, line.len(), SEGS, true, 1.0);
    let base = mesh.vertex_count() as u32;
    for (i, (q, n)) in pos.iter().zip(normals).enumerate() {
        // Its end shows beside the canal: coloured like the last whorl, there and back around
        let (r, k) = (i / SEGS, i % SEGS);
        let down = r as f32 / (line.len() - 1) as f32;
        let around = 1.0 - (2.0 * k as f32 / SEGS as f32 - 1.0).abs();
        let uv = [
            ATLAS[0][0] + ATLAS[0][1] * down,
            ATLAS[1][0] + ATLAS[1][1] * around,
        ];
        let out = if dot(n, [q[0], 0.0, q[2]]) < 0.0 {
            -1.0
        } else {
            1.0
        };
        mesh.push_vertex(
            *q,
            scale3(n, out),
            uv,
            [SMOOTH_RELIEF, REGION_OUTER],
            [1.0; 4],
        );
    }
    for r in 0..line.len() - 1 {
        for k in 0..SEGS {
            let at = |r: usize, k: usize| base + (r * SEGS + k % SEGS) as u32;
            mesh.push_tri_oriented(at(r, k), at(r, k + 1), at(r + 1, k));
            mesh.push_tri_oriented(at(r, k + 1), at(r + 1, k + 1), at(r + 1, k));
        }
    }
}

/// Run the Barkley excitable medium along a periodic lip of `width` cells for `height` growth
/// rows. Returns pigment intensity `0..1` per texel (row-major, row 0 = apex).
pub fn pigment_pattern(pg: &PigmentParams, width: usize, height: usize, seed: u32) -> Vec<f32> {
    /// Cells of the lip for each wave at the start, and least of them.
    const CELLS_PER_WAVE: usize = 48;
    const FEWEST_WAVES: usize = 2;
    /// Integration step, in units of the slow variable.
    const DT: f32 = 0.01;
    /// A cell has recovered, and may fire by itself, below this level of the slow variable.
    const RESTED: f32 = 0.1;
    /// A pacemaker is a small group of cells, so it can overcome diffusive leakage.
    const PACEMAKER_CELLS: usize = 3;
    /// Spread the seed over all bits (2^32 over the golden ratio, and a constant of xxHash), for a generator that
    /// must not start at 0.
    const SPREAD: u32 = 0x9e37_79b9;
    const START: u32 = 0x85eb_ca6b;
    /// Steps of the numbers it gives, 0..1: the 24 bits that an `f32` holds.
    const STEPS: f32 = 16_777_216.0;
    let mut rng = seed.wrapping_mul(SPREAD) ^ START;
    // Xorshift (Marsaglia 2003)
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng >> 8) as f32 / STEPS
    };
    let mut u = vec![0.0f32; width];
    let mut v = vec![0.0f32; width];
    let mut lap = vec![0.0f32; width];
    // A few initial pacemakers so the pattern starts at the protoconch
    for _ in 0..(width / CELLS_PER_WAVE).max(FEWEST_WAVES) {
        let i = (next() * width as f32) as usize % width;
        u[i] = 1.0;
    }
    let mut out = vec![0.0f32; width * height];
    let mut trail = vec![0.0f32; width];
    for row in 0..height {
        for i in 0..width {
            if v[i] < RESTED && next() < pg.pacemaker_rate {
                for d in 0..PACEMAKER_CELLS {
                    u[(i + d) % width] = 1.0;
                }
            }
        }
        for _ in 0..pg.substeps {
            for i in 0..width {
                let l = u[(i + width - 1) % width] + u[(i + 1) % width] - 2.0 * u[i];
                lap[i] = l;
            }
            for i in 0..width {
                let uth = (v[i] + pg.b) / pg.a;
                let du = u[i] * (1.0 - u[i]) * (u[i] - uth) / pg.eps + pg.diffusion * lap[i];
                u[i] = (u[i] + DT * du).clamp(0.0, 1.0);
                v[i] += DT * (u[i] - v[i]);
            }
        }
        for i in 0..width {
            // Secretion keeps going for a while after the wave front passes, fading out
            trail[i] = u[i].max(trail[i] * pg.trail);
            out[row * width + i] = trail[i].clamp(0.0, 1.0);
        }
    }
    out
}

/// Albedo atlas for `variants` individuals of a species, stacked vertically, sRGB RGBA8.
/// Alpha carries the raw pigment (shaders use it for wear / fouling contrast).
pub fn shell_albedo_atlas(
    sp: &ShellSpecies,
    width: usize,
    height: usize,
    variants: usize,
    seed: u32,
) -> Vec<u8> {
    /// Keeps the seeds of the variants apart (a prime).
    const VARIANT: u32 = 7919;
    /// Pacemakers and wave speed of an individual against its species: least, and how much more at most.
    const PACEMAKERS_VARY: [f32; 2] = [0.6, 0.9];
    const SPEED_VARIES: [f32; 2] = [0.7, 0.6];
    /// The ground of an individual goes at most this far towards the second colour of its species.
    const GROUND_VARIES: f32 = 0.6;
    /// Outside its region of the curve the pattern fades to this strength, over this many control points.
    const PATTERN_LEFT: f32 = 0.25;
    const PATTERN_FADES: f32 = 0.6;
    /// Grooves begin and are deepest at these distances from the middle of a cord, in its half-widths.
    const GROOVE: [f32; 2] = [0.6, 1.6];
    /// Pigment between these levels goes from the ground to full colour.
    const PIGMENT: [f32; 2] = [0.12, 0.6];
    /// Fineness of the bends that give blotches ragged edges, across (per control point) and along (per whorl).
    const RAGGED: [f32; 2] = [2.9, 25.0];
    /// The waves of pigment are worked out on so many rows, and drawn out over the rows of the picture.
    const PIGMENT_ROWS: usize = 512;
    /// Flames of colour lean the other way on the whorls than the slanting lip that lays them down: so much of its
    /// slant (1 = all) is taken back, by eye.
    const STEEPER: f32 = 1.3;
    /// Dashes on the cords: how many in a whorl, the levels of noise between which they set in, and how far across a
    /// cord they reach, in its half-widths.
    const DASHES: f32 = 90.0;
    const DASH: [f32; 2] = [-0.10, 0.10];
    const DASH_REACH: [f32; 2] = [0.8, 1.4];
    let prof = sample_profile(&sp.form.profile, &sp.form.profile_weights, width);
    let n_ctrl = sp.form.profile.len() as f32;
    let mut out = vec![0u8; width * height * variants * 4];
    for var in 0..variants {
        let vseed = seed.wrapping_add(var as u32 * VARIANT);
        let mut pg = sp.pigment.clone();
        // Individuals differ in pacemaker density and wave speed, like siblings of one species
        let jitter = |k: u32| hash_f32(hash_u32(vseed ^ k));
        pg.pacemaker_rate *= PACEMAKERS_VARY[0] + PACEMAKERS_VARY[1] * jitter(1);
        pg.diffusion *= SPEED_VARIES[0] + SPEED_VARIES[1] * jitter(2);
        let rows = height.min(PIGMENT_ROWS);
        let pig = pigment_pattern(&pg, width, rows, vseed);
        let hue_mix = jitter(3);
        let ground_mix = jitter(4) * GROUND_VARIES;
        let pal = &sp.palette;
        let own = [pal.ground, pal.ground_alt, pal.pigment, pal.pigment_alt];
        let nth = var % (pal.morphs.len() + 1);
        let [ground, ground_alt, pigment, pigment_alt] = match nth {
            0 => own,
            k => pal.morphs[k - 1],
        };
        for row in 0..height {
            for col in 0..width {
                let u = prof[col].2;
                let grown = (row as f32 + 0.5) / height as f32
                    * (1.0 - STEEPER * lip_lag(&sp.form, u) / (TAU * sp.form.turns));
                // Between two rows of the pattern
                let y = grown * rows as f32 - 0.5;
                let above = y.max(0.0) as usize;
                let below = (above + 1).min(rows - 1);
                let part = (y - above as f32).clamp(0.0, 1.0);
                let mut a = lerp(pig[above * width + col], pig[below * width + col], part);
                // Pattern fades outside its region of the generating curve (e.g. trochid base)
                let in_pat = if u >= pal.pattern_u[0] && u <= pal.pattern_u[1] {
                    1.0
                } else {
                    let d = (u - pal.pattern_u[1])
                        .min(n_ctrl - u + pal.pattern_u[0])
                        .abs();
                    PATTERN_LEFT + (1.0 - PATTERN_LEFT) * (1.0 - smoothstep(0.0, PATTERN_FADES, d))
                };
                a *= in_pat;
                // Thin dark spiral lines in the grooves between cords
                let mut groove = 1.0f32;
                for c in &sp.form.cords {
                    let w = loop_dist(u, c.u, n_ctrl) / c.width.max(1e-4);
                    groove = groove.min(smoothstep(GROOVE[0], GROOVE[1], w));
                }
                let between = 1.0 - groove; // 1 on cords
                let gcol = lerp3(
                    ground,
                    ground_alt,
                    (ground_mix + 0.25 * (1.0 - between)).min(1.0),
                );
                let pcol = lerp3(pigment, pigment_alt, hue_mix);
                let mut col3 = lerp3(gcol, pcol, smoothstep(PIGMENT[0], PIGMENT[1], a));
                if pal.mottle > 0.0 {
                    // Blotches keep their size relative to the whorl, so they grow with the shell
                    let turn = grown * sp.form.turns;
                    // Bent coordinates give the blotches ragged edges
                    let bent = [
                        u + 0.30 * value_noise_2d(u * RAGGED[0], turn * RAGGED[1], vseed ^ 21),
                        turn + 0.026 * value_noise_2d(u * RAGGED[0], turn * RAGGED[1], vseed ^ 22),
                    ];
                    // Coarse and fine noise together: amber patches, a net of pigment, and pale spots. Sizes
                    // are per control point and per whorl, by eye
                    let n = |across: f32, along: f32, k: u32| {
                        value_noise_2d(
                            bent[0] * across * pal.fineness[0],
                            bent[1] * along * pal.fineness[1],
                            vseed ^ k,
                        )
                    };
                    let amber = smoothstep(-0.45, -0.10, n(1.5, 15.0, 11) + 0.4 * n(3.3, 34.0, 12));
                    let net = smoothstep(-0.10, 0.12, n(1.8, 21.0, 13) + 0.6 * n(4.1, 45.0, 14));
                    let spot = smoothstep(0.36, 0.50, n(2.3, 25.0, 15));
                    let blotched = lerp3(lerp3(ground, ground_alt, amber), pcol, net);
                    let blotched = lerp3(blotched, ground, spot);
                    col3 = lerp3(col3, blotched, pal.mottle * in_pat);
                }
                if pal.dashes > 0.0 {
                    let turn = row as f32 / height as f32 * sp.form.turns;
                    for (k, c) in sp.form.cords.iter().enumerate() {
                        let off = loop_dist(u, c.u, n_ctrl) / c.width.max(1e-4);
                        if off >= DASH_REACH[1] {
                            continue;
                        }
                        let on = 1.0 - smoothstep(DASH_REACH[0], DASH_REACH[1], off);
                        let n = value_noise_2d(turn * DASHES, k as f32 * 7.3, vseed ^ 31);
                        col3 = lerp3(
                            col3,
                            pcol,
                            pal.dashes * on * in_pat * smoothstep(DASH[0], DASH[1], n),
                        );
                    }
                }
                // Spiral lines darken the grooves for patterned species
                col3 = lerp3(
                    col3,
                    pcol,
                    pal.spiral_line_strength * (groove * 0.5) * (0.5 + 0.5 * a),
                );
                let o = ((var * height + row) * width + col) * 4;
                out[o] = (col3[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                out[o + 1] = (col3[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                out[o + 2] = (col3[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                out[o + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shells_are_valid_and_sized() {
        for sp in [trochus(), cerith()] {
            let s = grow_shell(&sp.form);
            s.mesh.validate().unwrap();
            let largest = s.height_m.max(2.0 * s.radius_m);
            assert!(
                (largest - sp.form.size_m).abs() < 1e-4,
                "{}: {largest}",
                sp.name
            );
            assert!(s.mesh.indices.len() > 10_000);
        }
        // Trochus is about as wide as tall; a cerith is a tall spire.
        let t = grow_shell(&trochus().form);
        let c = grow_shell(&cerith().form);
        let t_ratio = t.height_m / (2.0 * t.radius_m);
        let c_ratio = c.height_m / (2.0 * c.radius_m);
        assert!(t_ratio > 0.7 && t_ratio < 1.4, "trochus h/d {t_ratio}");
        println!("Trochus {t_ratio:.2} as high as wide, cerith {c_ratio:.2}");
        // Spiny star, spines included: about 0.5 in the owner's photo
        let s = grow_shell(&star().form);
        let s_ratio = s.height_m / (2.0 * s.radius_m);
        println!("Spiny star {s_ratio:.2}");
        assert!((0.45..0.62).contains(&s_ratio), "star h/d {s_ratio}");
        assert!(c_ratio > 2.2, "cerith h/d {c_ratio}");
    }

    #[test]
    fn shells_coil_to_the_right() {
        for sp in [
            trochus(),
            cerith(),
            columbella(),
            nassarius(),
            collonista(),
            astraea(),
            star(),
            turbo(),
        ] {
            let s = grow_shell(&sp.form);
            let (at, on) = (s.aperture_center, s.aperture_normal);
            // Seen from the apex they grow clockwise, from +X (right) to +Z (towards the viewer)
            assert!(at[0] * on[2] - at[2] * on[0] > 0.0, "{}", sp.name);
        }
    }

    #[test]
    fn an_ear_shell_is_flat_long_and_open_below() {
        let m = ear_shell(0.02);
        m.validate().unwrap();
        let (lo, hi) = m.bounds();
        let [w, h, l] = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        assert!((l - 0.02).abs() < 0.001, "{l} long");
        assert!((0.5..0.8).contains(&(w / l)), "{w} wide");
        assert!((0.15..0.4).contains(&(h / l)), "{h} high");
        let down = m.normals.iter().filter(|n| n[1] < -0.2).count();
        assert!(down * 50 < m.normals.len(), "{down} normals face down");
    }

    #[test]
    fn pigment_has_lines_not_noise_or_blank() {
        let sp = trochus();
        let pig = pigment_pattern(&sp.pigment, 128, 256, 7);
        let mean = pig.iter().sum::<f32>() / pig.len() as f32;
        assert!(mean > 0.03 && mean < 0.6, "mean pigment {mean}");
        // Travelling waves: neighbouring cells are strongly correlated
        let mut same = 0usize;
        for r in 0..256 {
            for c in 0..127 {
                let a = pig[r * 128 + c] > 0.4;
                let b = pig[r * 128 + c + 1] > 0.4;
                if a == b {
                    same += 1;
                }
            }
        }
        assert!(same as f32 / (256.0 * 127.0) > 0.85);
    }

    #[test]
    fn atlas_has_expected_size() {
        let a = shell_albedo_atlas(&cerith(), 64, 128, 3, 1);
        assert_eq!(a.len(), 64 * 128 * 3 * 4);
    }
}
