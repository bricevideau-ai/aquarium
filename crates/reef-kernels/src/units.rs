//! Units, molar masses and other numbers that are the same everywhere.
//!
//! The code computes in SI units and moles. Everything that turns a value into the units people
//! read (mg/L, dKH, days, degrees Celsius) takes its factor from here.

pub const SECONDS_PER_HOUR: f32 = 3600.0;
pub const SECONDS_PER_DAY: f32 = 86_400.0;
pub const HOURS_PER_DAY: f32 = 24.0;
/// The Julian year, to which rates per year are taken to refer.
pub const DAYS_PER_YEAR: f32 = 365.25;
/// Litres per hour in one cubic metre per second.
pub const LPH_PER_M3_S: f32 = 3_600_000.0;
/// Litres in a cubic metre, which is also grams in a kilogram and millimetres in a metre.
pub const LITERS_PER_M3: f64 = 1000.0;
pub const M3_PER_ML: f64 = 1.0e-6;
/// 0 degrees Celsius in kelvin.
pub const ZERO_CELSIUS_K: f64 = 273.15;
/// German degrees of carbonate hardness in 1 meq/L (`mol/m^3`) of alkalinity.
pub const DKH_PER_MEQ_L: f32 = 2.8;

/// Molar masses (`g/mol`). As 1 `mol/m^3` is 1 mmol/L, they also turn `mol/m^3` into mg/L.
pub mod molar_mass {
    pub const O2: f32 = 32.0;
    pub const C: f32 = 12.011;
    pub const N: f32 = 14.007;
    pub const P: f32 = 30.974;
    pub const CA: f32 = 40.078;
    pub const MG: f32 = 24.305;
    pub const NH3: f32 = 17.03;
    pub const NO2: f32 = 46.005;
    pub const NO3: f32 = 62.004;
    pub const PO4: f32 = 94.971;
    pub const H2S: f32 = 34.08;
    /// Lime; the first for sums in double precision.
    pub const CACO3_F64: f64 = 100.09;
    pub const CACO3: f32 = CACO3_F64 as f32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_agree_with_each_other() {
        assert_eq!(SECONDS_PER_DAY, HOURS_PER_DAY * SECONDS_PER_HOUR);
        assert_eq!(LPH_PER_M3_S, LITERS_PER_M3 as f32 * SECONDS_PER_HOUR);
        // Oxygen and hydrogen, to the digits the masses above are given with
        let (o, h) = (15.999, 1.008);
        for (mass, sum) in [
            (molar_mass::O2, 2.0 * o),
            (molar_mass::NH3, molar_mass::N + 3.0 * h),
            (molar_mass::NO2, molar_mass::N + 2.0 * o),
            (molar_mass::NO3, molar_mass::N + 3.0 * o),
            (molar_mass::PO4, molar_mass::P + 4.0 * o),
            (molar_mass::CACO3, molar_mass::CA + molar_mass::C + 3.0 * o),
        ] {
            assert!((mass - sum).abs() < 0.01, "{mass} instead of {sum}");
        }
    }
}
