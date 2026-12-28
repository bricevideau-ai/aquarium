//! What a keeper puts in the water: water changes, limewater as top-off, and two-part dosing.
//! Sources in `docs/sources/water-care.md`.

use crate::config::WaterLevelMode;
use crate::world::ReefWorld;
use reef_kernels::chem::{
    INDO_PACIFIC_BASELINE, N_SPECIES, SP_CA, SP_DIC, SP_DOC, SP_NO2, SP_NO3, SP_PO4, SP_TA, SP_TAN,
};
use reef_kernels::units::SECONDS_PER_DAY;

/// Alkalinity of one dKH (mol/m^3).
const DKH: f32 = 0.357;
/// Alkalinity of saturated limewater (mol/m^3).
const LIMEWATER_TA: f64 = 41.0;

/// Some of the open water goes out, with what drifts in it, and as much fresh seawater comes in. The
/// water in sand and rock stays.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaterChangeConfig {
    /// Share of the open water changed each time.
    pub share: f32,
    pub every_days: f32,
    /// Alkalinity of the new water (dKH): 7 in reef water, up to 13 in enriched salts.
    pub kh_dkh: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DosingConfig {
    /// Share of the top-off that is saturated limewater.
    pub limewater: f32,
    /// Alkalinity dosed as bicarbonate, with the calcium that goes with it (dKH per day).
    pub two_part_dkh_per_day: f32,
}

/// Seawater from salt: that of a reef without nutrients or organics, and more or less bicarbonate and
/// calcium, in the proportion of lime, for its alkalinity.
fn new_water(kh_dkh: f32) -> [f32; N_SPECIES] {
    let mut water = INDO_PACIFIC_BASELINE;
    for sp in [SP_TAN, SP_NO2, SP_NO3, SP_PO4, SP_DOC] {
        water[sp] = 0.0;
    }
    let more = kh_dkh * DKH - water[SP_TA];
    water[SP_TA] += more;
    water[SP_DIC] += more;
    water[SP_CA] += 0.5 * more;
    water
}

impl ReefWorld {
    /// Put new water of `kh_dkh` in place of `share` of the open water.
    pub fn change_water(&mut self, share: f32, kh_dkh: f32) {
        let share = share.clamp(0.0, 1.0);
        let put_in = self
            .bulk_chem
            .dilute(&self.flow, new_water(kh_dkh.max(0.0)), share);
        for (sum, mol) in self.dosed_mol.iter_mut().zip(put_in) {
            *sum += mol;
        }
        self.ecology.take_drifting(share);
        self.ecology.silicate_umol_l *= 1.0 - share;
    }

    /// The keeper's work of a step of `dt_s`, at the end of it.
    pub(crate) fn care_for_water(&mut self, dt_s: f32) {
        let days = dt_s as f64 / SECONDS_PER_DAY as f64;
        if let Some(dosing) = self.config.dosing {
            let water_m3 = self.bulk_chem.open_water(&self.flow, SP_TA).0;
            let two_part = (dosing.two_part_dkh_per_day.max(0.0) * DKH) as f64 * water_m3 * days;
            let topped_up = self.config.thermal.water_level_mode == WaterLevelMode::IdealAutoTopOff;
            let top_off_m3 = if topped_up {
                self.thermal.last_evap_rate_ml_per_day as f64 * 1e-6 * days
            } else {
                0.0
            };
            let lime = dosing.limewater.clamp(0.0, 1.0) as f64 * top_off_m3 * LIMEWATER_TA;
            for (sp, mol) in [
                (SP_TA, two_part + lime),
                (SP_DIC, two_part),
                (SP_CA, 0.5 * (two_part + lime)),
            ] {
                self.bulk_chem.add(sp, mol / water_m3);
                self.dosed_mol[sp] += mol;
            }
        }
        if let Some(change) = self.config.water_change {
            let every = change.every_days as f64 * SECONDS_PER_DAY as f64;
            let before = self.sim_time_s - dt_s as f64;
            if every > 0.0 && (before / every).floor() < (self.sim_time_s / every).floor() {
                self.change_water(change.share, change.kh_dkh);
            }
        }
    }
}
