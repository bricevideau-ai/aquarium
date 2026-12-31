//! Granular sand-bed physics: mixed-size bed-load transport, slope effects, the nonlinear
//! creep law, particle biodiffusion and the near-wall packing of grains against glass.
//!
//! Sources (full list in docs/sources/sand-bed.md):
//! - Wilcock & Crowe (2003), *Surface-based transport model for mixed-size sediment*,
//!   J. Hydraul. Eng. 129(2): transport function, reference stress and hiding function.
//! - Soulsby & Whitehouse (1997) critical Shields curve (as given in Apsley's lecture notes).
//! - Wong & Parker (2006), corrected Meyer-Peter & Mueller relation (cross-check only).
//! - Roering, Kirchner & Dietrich (1999), nonlinear diffusive transport, WRR 35(3).
//! - Teal et al. (2008), global bioturbation intensity `D_b ~ 20 cm^2/yr`, Aquat. Biol. 2.
//! - Negrini et al. (1999) / Benenati & Brosilow (1962), porosity near a flat wall.

use crate::ecology::{MOST_ANIMALS, MOST_SNAILS};
use crate::units::{DAYS_PER_YEAR, SECONDS_PER_DAY};

pub use crate::seawater::{DENSITY as RHO_W, GRAVITY as G, KINEMATIC_VISCOSITY as NU_W};

/// von Karman constant.
pub const KAPPA: f32 = 0.41;
/// Coral-aragonite grain density (kg/m^3): between calcareous sand (2.65) and aragonite (2.94).
pub const RHO_GRAIN: f32 = 2700.0;
/// Global mean particle biodiffusivity of marine sediments, 20 cm^2/yr (Teal et al. 2008), m^2/s.
pub const DB_REF_M2_S: f32 = 20.0e-4 / (DAYS_PER_YEAR * SECONDS_PER_DAY);
/// Depth (m) at which small burrowing animals mix the sand and its porewater `1/e` as much as at the
/// top, and the same for sand snails.
pub const ANIMAL_REACH_M: f32 = 0.022;
pub const SNAIL_REACH_M: f32 = 0.012;
/// Nikuradse roughness of a bed in grain diameters, and the height at which the log law gives no flow
/// as a share of that roughness.
const ROUGHNESS_GRAINS: f32 = 2.5;
const ROUGHNESS_PER_Z0: f32 = 30.0;
/// How fast porosity falls away from a flat wall, per grain diameter (non-spherical grains).
const WALL_PACKING: f32 = 8.0;
/// A slope never makes the critical stress less than this share of that on a flat bed.
const LEAST_CRITICAL: f32 = 0.05;

/// Submerged specific gravity `s - 1` of the grains.
#[inline]
pub fn submerged_sg() -> f32 {
    RHO_GRAIN / RHO_W - 1.0
}

/// Speed (m/s) at which a grain `d_m` wide sinks in still water, once drag holds its weight less buoyancy: Ferguson &
/// Church 2004, with their numbers for natural sand.
pub fn settling_m_s(d_m: f32) -> f32 {
    const VISCOUS: f32 = 18.0;
    const DRAG: f32 = 1.0;
    let pull = submerged_sg() * G;
    let rough = (0.75 * DRAG * pull * d_m.powi(3)).sqrt();
    pull * d_m * d_m / (VISCOUS * NU_W + rough)
}

/// Acceleration (m/s^2) of a grain let go in water: its weight less buoyancy, and it takes along water of half its volume
/// (added mass of a sphere).
pub fn sinks_off_m_s2() -> f32 {
    const ADDED: f32 = 0.5;
    G * (RHO_GRAIN - RHO_W) / (RHO_GRAIN + ADDED * RHO_W)
}

/// Dimensionless grain size `D* = d ((s-1) g / nu^2)^(1/3)`.
#[inline]
pub fn dimensionless_grain_size(d_m: f32) -> f32 {
    d_m * (submerged_sg() * G / (NU_W * NU_W)).cbrt()
}

/// Soulsby & Whitehouse (1997) critical Shields parameter for an isolated size class.
#[inline]
pub fn critical_shields_soulsby(d_m: f32) -> f32 {
    let ds = dimensionless_grain_size(d_m);
    0.30 / (1.0 + 1.2 * ds) + 0.055 * (1.0 - (-0.020 * ds).exp())
}

/// Critical bed shear stress (Pa) for an isolated grain of diameter `d_m` on a flat bed.
#[inline]
pub fn critical_stress_pa(d_m: f32) -> f32 {
    critical_shields_soulsby(d_m) * submerged_sg() * RHO_W * G * d_m
}

/// Log-law drag coefficient `C_d = [kappa / ln(z / z0)]^2` for a velocity sampled `z_m` above
/// a bed of Nikuradse roughness `k_s = 2.5 d50` (`z0 = k_s / 30`).
#[inline]
pub fn log_law_drag(z_m: f32, d50_m: f32) -> f32 {
    let z0 = ROUGHNESS_GRAINS * d50_m / ROUGHNESS_PER_Z0;
    let z = z_m.max(3.0 * z0);
    let l = (z / z0).ln();
    (KAPPA / l).powi(2)
}

/// Wilcock & Crowe (2003) dimensionless transport `W*` for a ratio `phi = tau / tau_ri`.
#[inline]
pub fn wilcock_crowe_w_star(phi: f32) -> f32 {
    if phi <= 0.0 {
        0.0
    } else if phi < 1.35 {
        0.002 * phi.powf(7.5)
    } else {
        14.0 * (1.0 - 0.894 / phi.sqrt()).max(0.0).powf(4.5)
    }
}

/// Wilcock & Crowe reference shear stress of the mean surface size (dimensionless), given the
/// sand (fines) fraction of the bed surface.
#[inline]
pub fn wilcock_crowe_tau_rm_star(sand_frac: f32) -> f32 {
    0.021 + 0.015 * (-20.0 * sand_frac.clamp(0.0, 1.0)).exp()
}

/// Wilcock & Crowe hiding exponent `b` for size `d_i` against surface mean `d_sm`.
#[inline]
pub fn wilcock_crowe_hiding_b(d_i: f32, d_sm: f32) -> f32 {
    0.67 / (1.0 + (1.5 - d_i / d_sm).exp())
}

/// Two-class (coarse + fines) bed surface for the Wilcock & Crowe model.
#[derive(Clone, Copy, Debug)]
pub struct TwoClassBed {
    pub d_coarse_m: f32,
    pub d_fine_m: f32,
}

impl TwoClassBed {
    /// Geometric mean surface size (m) for a surface fines fraction `f`.
    #[inline]
    pub fn d_sm(&self, f: f32) -> f32 {
        let f = f.clamp(0.0, 1.0);
        ((1.0 - f) * self.d_coarse_m.ln() + f * self.d_fine_m.ln()).exp()
    }

    /// Reference stresses (Pa) `[coarse, fine]` for a surface fines fraction `f`.
    pub fn reference_stress_pa(&self, f: f32) -> [f32; 2] {
        let d_sm = self.d_sm(f);
        let tau_rm = wilcock_crowe_tau_rm_star(f) * submerged_sg() * RHO_W * G * d_sm;
        let r = |d: f32| tau_rm * (d / d_sm).powf(wilcock_crowe_hiding_b(d, d_sm));
        [r(self.d_coarse_m), r(self.d_fine_m)]
    }

    /// Volumetric bed-load rate per unit width (m^2/s, solid volume) `[coarse, fine]` for bed
    /// shear `tau_pa`, surface fines fraction `f`, and a critical-stress factor `crit_scale`
    /// (bed slope effect, 1 on a flat bed).
    pub fn bedload_m2_s(&self, tau_pa: f32, f: f32, crit_scale: f32) -> [f32; 2] {
        if tau_pa <= 0.0 {
            return [0.0; 2];
        }
        let f = f.clamp(0.0, 1.0);
        let tr = self.reference_stress_pa(f);
        let u_star = (tau_pa / RHO_W).sqrt();
        let scale = u_star.powi(3) / (submerged_sg() * G);
        let cs = crit_scale.max(LEAST_CRITICAL);
        [
            wilcock_crowe_w_star(tau_pa / (tr[0] * cs)) * (1.0 - f) * scale,
            wilcock_crowe_w_star(tau_pa / (tr[1] * cs)) * f * scale,
        ]
    }
}

/// Wong & Parker (2006) corrected MPM relation, volumetric bed load (m^2/s) for uniform grains.
pub fn wong_parker_m2_s(tau_pa: f32, d_m: f32) -> f32 {
    let r = submerged_sg();
    let theta = tau_pa / (r * RHO_W * G * d_m);
    let q_star = 3.97 * (theta - 0.0495).max(0.0).powf(1.5);
    q_star * (r * G * d_m).sqrt() * d_m
}

/// Critical-stress factor on a sloping bed (Apsley's notes, after Dey / Whitehouse):
/// `beta_s` is the bed slope angle along the flow (positive uphill), `beta_n` across it.
pub fn slope_critical_factor(tan_s: f32, tan_n: f32, tan_phi: f32) -> f32 {
    let phi = tan_phi.atan();
    let bs = tan_s.atan();
    let along = ((phi + bs).sin() / phi.sin()).max(LEAST_CRITICAL);
    let bn = tan_n.atan();
    let across = (bn.cos() * (1.0 - (tan_n * tan_n) / (tan_phi * tan_phi))).max(LEAST_CRITICAL);
    along * across
}

/// Roering et al. (1999) nonlinear slope factor `1 / (1 - (S / S_c)^2)`, capped at `cap` so an
/// explicit step stays stable (steeper slopes are handled by avalanching).
#[inline]
pub fn nonlinear_creep_factor(slope: f32, s_c: f32, cap: f32) -> f32 {
    let r = (slope / s_c).min(0.999);
    (1.0 / (1.0 - r * r)).min(cap)
}

/// Particle biodiffusivity (m^2/s) at `depth_m` below the sand surface for a meiofauna density
/// (`0..1`, 1 = the global-mean community) and a sand-snail stirring index (`0..2`).
#[inline]
pub fn particle_biodiffusivity(infauna: f32, snail_stir: f32, depth_m: f32) -> f32 {
    if depth_m < 0.0 {
        return 0.0;
    }
    let inf = infauna.clamp(0.0, MOST_ANIMALS) * (-depth_m / ANIMAL_REACH_M).exp();
    let snl = snail_stir.clamp(0.0, MOST_SNAILS) * (-depth_m / SNAIL_REACH_M).exp();
    DB_REF_M2_S * (inf + snl)
}

/// Porosity at distance `y_m` from a flat glass wall in a packing of grains of size `d_m` with
/// bulk porosity `eps_b`: `eps_b + (1 - eps_b) exp(-g y / d)`, `g = 8` (`WALL_PACKING`) for non-spherical grains.
#[inline]
pub fn wall_porosity(y_m: f32, d_m: f32, eps_b: f32) -> f32 {
    eps_b + (1.0 - eps_b) * (-WALL_PACKING * y_m.max(0.0) / d_m).exp()
}

/// Mean porosity over the first grain diameter next to a wall.
pub fn wall_zone_mean_porosity(eps_b: f32) -> f32 {
    eps_b + (1.0 - eps_b) * (1.0 - (-WALL_PACKING).exp()) / WALL_PACKING
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sand of 0.2 mm sinks at 2 cm/s or so, and coral rubble of 5 mm at 0.3 m/s.
    #[test]
    fn grains_sink_as_measured() {
        assert!((0.015..0.03).contains(&settling_m_s(0.0002)));
        assert!((0.28..0.36).contains(&settling_m_s(0.005)));
        assert!((4.5..6.0).contains(&sinks_off_m_s2()));
    }

    fn bed() -> TwoClassBed {
        TwoClassBed {
            d_coarse_m: 0.0035,
            d_fine_m: 0.0004,
        }
    }

    #[test]
    fn critical_stress_of_coarse_coral_sand() {
        let tc = critical_stress_pa(0.0035);
        assert!((2.5..3.2).contains(&tc), "tau_c(3.5 mm) = {tc}");
        let tf = critical_stress_pa(0.0004);
        assert!((0.15..0.3).contains(&tf), "tau_c(0.4 mm) = {tf}");
    }

    #[test]
    fn fines_are_hidden_among_coarse_grains() {
        let r = bed().reference_stress_pa(0.03);
        // Hidden fines need far more than the 0.21 Pa an isolated fine grain needs
        assert!(r[1] > 4.0 * critical_stress_pa(0.0004), "{r:?}");
        assert!(r[1] < r[0]);
        // A fine-rich surface is easier to move
        let r_sandy = bed().reference_stress_pa(0.4);
        assert!(r_sandy[0] < r[0] && r_sandy[1] < r[1]);
    }

    #[test]
    fn wilcock_crowe_is_continuous_and_matches_wong_parker_scale() {
        let a = wilcock_crowe_w_star(1.35 - 1e-4);
        let b = wilcock_crowe_w_star(1.35);
        assert!((a - b).abs() / b < 0.05, "{a} vs {b}");
        // Uniform coarse bed well above threshold: within a factor 3 of Wong & Parker
        let tau = 8.0;
        let wc = bed().bedload_m2_s(tau, 0.0, 1.0)[0];
        let wp = wong_parker_m2_s(tau, 0.0035);
        assert!(wc / wp > 1.0 / 3.0 && wc / wp < 3.0, "wc {wc} wp {wp}");
    }

    #[test]
    fn upslope_is_harder_and_sideslope_easier() {
        let t = 38f32.to_radians().tan();
        assert!(slope_critical_factor(0.3, 0.0, t) > 1.0);
        assert!(slope_critical_factor(-0.3, 0.0, t) < 1.0);
        assert!(slope_critical_factor(0.0, 0.3, t) < 1.0);
    }

    #[test]
    fn wall_zone_is_looser() {
        assert!((wall_porosity(0.0, 0.0035, 0.42) - 1.0).abs() < 1e-6);
        assert!((wall_porosity(0.0175, 0.0035, 0.42) - 0.42).abs() < 1e-3);
        let m = wall_zone_mean_porosity(0.42);
        assert!((m - 0.4925).abs() < 0.002, "{m}");
    }

    #[test]
    fn particle_mixing_is_slower_than_solute_mixing() {
        let d = particle_biodiffusivity(1.0, 0.0, 0.0);
        assert!((d - 6.34e-11).abs() < 1e-12, "{d}");
    }
}
