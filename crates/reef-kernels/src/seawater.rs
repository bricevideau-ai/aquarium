//! Physical properties of the tank's seawater, at 25.5 C and 35 ppt.

use crate::units::ZERO_CELSIUS_K;

/// Temperature (C) at which rates are given, and which the tank is kept at by default.
pub const REFERENCE_TEMP_C: f32 = 25.5;
/// Density (`kg/m^3`), and the same for sums in single precision.
pub const DENSITY_F64: f64 = 1023.3;
pub const DENSITY: f32 = DENSITY_F64 as f32;
/// Kinematic viscosity (`m^2/s`).
pub const KINEMATIC_VISCOSITY: f32 = 9.2e-7;
/// Dynamic viscosity (`Pa s`).
pub const DYNAMIC_VISCOSITY: f32 = 9.4e-4;
/// Heat capacity (`J/(kg K)`).
pub const HEAT_CAPACITY: f32 = 3993.0;
/// Molecular diffusivity of heat (`m^2/s`).
pub const THERMAL_DIFFUSIVITY: f32 = 1.48e-7;
/// Heat that evaporation takes (`J/kg`), at about 25 C.
pub const LATENT_HEAT: f32 = 2.44e6;
/// How much better turbulence carries momentum than heat (turbulent Prandtl number) or solutes
/// (turbulent Schmidt number). The usual value, used for both.
pub const TURBULENT_PRANDTL: f32 = 0.85;
/// Gravity (`m/s^2`).
pub const GRAVITY: f32 = 9.81;

/// Kelvin from degrees Celsius.
#[inline]
pub fn kelvin(temp_c: f32) -> f32 {
    temp_c + ZERO_CELSIUS_K as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_viscosities_differ_by_the_density() {
        let ratio = DYNAMIC_VISCOSITY / (KINEMATIC_VISCOSITY * DENSITY);
        assert!((ratio - 1.0).abs() < 0.01, "{ratio}");
    }
}
