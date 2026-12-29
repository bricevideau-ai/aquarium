//! Hair algae: filaments that grow tall on lit rock, sand and glass while the water is rich.
//!
//! The turf of [`crate::ecology`] covers a surface and never rises above it. These have a mass per
//! area instead, so they can bloom: they take nitrogen and phosphate from the water, shade what is
//! below them and themselves, and fall apart when nutrients run out. Sources and assumptions are in
//! `docs/sources/algae.md`.

use crate::ecology::{ammonium_share, EcologyState};
use crate::matter::Cnp;
use crate::snail_life::Water;
use reef_kernels::chem::{SP_DIC, SP_DOC, SP_NO3, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::DetritusParams;
use reef_kernels::units::SECONDS_PER_DAY;

/// Carbon, nitrogen and phosphorus (mol) in a dry gram: a third carbon, at the 550:30:1 of seabed
/// algae and seagrass (Atkinson & Smith 1983).
const C_PER_G: f32 = 0.028;
const N_PER_G: f32 = C_PER_G * 30.0 / 550.0;
const P_PER_G: f32 = C_PER_G / 550.0;

/// Fastest growth in full light (1/day). With night and upkeep, about 0.33 a day is left.
const GROWTH_PER_DAY: f32 = 1.5;
const HALF_PAR: f32 = 100.0;
/// Light caught per gram on a square metre (m^2/g).
const CATCHES_M2_PER_G: f32 = 0.03;
/// Nitrogen and phosphate (mol/m^3) for half speed.
const HALF_N: f32 = 0.0006;
const HALF_P: f32 = 0.0001;
/// How fast moving water brings nutrients to the filaments (m/s).
const SUPPLY_M_PER_S: f32 = 2.0e-5;
/// Burnt, and dying when well fed and when starved (1/day).
const UPKEEP_PER_DAY: f32 = 0.04;
const DEATHS_PER_DAY: f32 = 0.02;
const STARVING_PER_DAY: f32 = 0.04;
/// Part of the carbon of dead filaments that dissolves; the rest of what detritus cannot hold is burnt
/// where they lie.
const DISSOLVES: f32 = 0.25;
/// Least part of the filaments in its way that a snail cuts off, hungry or not.
pub(crate) const CUT_LOOSE: f32 = 0.5;
/// Spores that settle keep every lit surface at this much, as far as growth goes (g/m^2).
const SPORES_G_M2: f32 = 0.1;

/// Dry grams of detritus in a gram of dead filaments: as much as their phosphorus allows.
pub(crate) fn detritus_per_g(dp: &DetritusParams) -> f32 {
    (P_PER_G / dp.mol_p_per_g)
        .min(N_PER_G / dp.mol_n_per_g)
        .min(C_PER_G / dp.mol_c_per_g)
}

impl EcologyState {
    /// Share of the light that gets through the filaments on patch `i`.
    pub(crate) fn light_under_hair(&self, i: usize) -> f32 {
        (-CATCHES_M2_PER_G * self.hair_g_m2[i]).exp()
    }

    /// Take `share` of the filaments off patch `i` and return what they held (`mol`).
    pub(crate) fn take_hair(&mut self, i: usize, share: f32, area_m2: f32) -> Cnp {
        let off = self.hair_g_m2[i] * share;
        self.hair_g_m2[i] -= off;
        Cnp {
            c: (off * area_m2 * C_PER_G) as f64,
            n: (off * area_m2 * N_PER_G) as f64,
            p: (off * area_m2 * P_PER_G) as f64,
        }
    }

    /// Turn `g` dry grams of filaments into detritus, which is returned (g). What detritus does not
    /// hold of them goes to cell `b`: dissolved organic carbon, carbon dioxide and ammonium.
    pub(crate) fn break_up_hair(b: usize, g: f32, water: &mut Water) -> f32 {
        let (dp, n) = (water.stoich, water.n_bulk);
        let solid = g * detritus_per_g(&dp);
        let nitrogen = g * N_PER_G - solid * dp.mol_n_per_g;
        let phosphorus = g * P_PER_G - solid * dp.mol_p_per_g;
        let carbon = g * C_PER_G - solid * dp.mol_c_per_g;
        water.flux_mol[SP_DOC * n + b] += carbon * DISSOLVES;
        water.flux_mol[SP_DIC * n + b] += carbon * (1.0 - DISSOLVES);
        water.flux_mol[SP_O2 * n + b] -= carbon * (1.0 - DISSOLVES);
        water.flux_mol[SP_TAN * n + b] += nitrogen;
        water.flux_mol[SP_PO4 * n + b] += phosphorus;
        water.flux_mol[SP_TA * n + b] += nitrogen - phosphorus;
        solid
    }

    /// Growth and losses of the filaments on patch `i`, paid from and to the water of its cell `b`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grow_hair(
        &mut self,
        i: usize,
        b: usize,
        area_m2: f32,
        par: f32,
        [tan, no3, po4]: [f32; 3],
        dt_days: f32,
        water: &mut Water,
    ) {
        let h = self.hair_g_m2[i];
        let (din, po4) = ((tan + no3).max(0.0), po4.max(0.0));
        let fed = (din / (HALF_N + din)).min(po4 / (HALF_P + po4));
        let depth = CATCHES_M2_PER_G * h.max(SPORES_G_M2);
        let lit = par / (HALF_PAR + par) * (1.0 - (-depth).exp()) / depth;
        let brought =
            SUPPLY_M_PER_S * SECONDS_PER_DAY * dt_days * (din / N_PER_G).min(po4 / P_PER_G);
        let grown = (h.max(SPORES_G_M2) * GROWTH_PER_DAY * lit * fed * dt_days).min(brought);
        let lost = |per_day: f32| h * (1.0 - (-per_day * dt_days).exp());
        let burnt = lost(UPKEEP_PER_DAY);
        let dead = lost(DEATHS_PER_DAY + (STARVING_PER_DAY - DEATHS_PER_DAY) * (1.0 - fed).powi(3));
        self.hair_g_m2[i] = h + grown - burnt - dead;

        let n = water.n_bulk;
        let net = (grown - burnt) * area_m2;
        let as_tan = grown * area_m2 * N_PER_G * ammonium_share(tan, no3);
        let as_no3 = grown * area_m2 * N_PER_G - as_tan;
        let back = burnt * area_m2 * N_PER_G;
        water.flux_mol[SP_DIC * n + b] -= net * C_PER_G;
        water.flux_mol[SP_O2 * n + b] += net * C_PER_G;
        water.flux_mol[SP_TAN * n + b] += back - as_tan;
        water.flux_mol[SP_NO3 * n + b] -= as_no3;
        water.flux_mol[SP_PO4 * n + b] -= net * P_PER_G;
        water.flux_mol[SP_TA * n + b] += as_no3 - as_tan + back + net * P_PER_G;
        self.detritus_g_m2[i] += Self::break_up_hair(b, dead * area_m2, water) / area_m2.max(1e-6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{flow::FlowSolveOptions, light::LightSolveOptions, ReefWorld, TankConfig};
    use reef_kernels::chem::N_SPECIES;

    /// Filaments take what they are made of from the water, bloom when it is rich, and give it all
    /// back when they starve.
    #[test]
    fn hair_blooms_and_gives_everything_back() {
        let flow = FlowSolveOptions {
            coarse_steps: 1,
            warmup_steps: 1,
            average_steps: 1,
            ..Default::default()
        };
        let mut eco = ReefWorld::build(
            TankConfig::default(),
            flow,
            LightSolveOptions {
                direct_samples: 1,
                bounce_samples: 1,
                volume_samples: 1,
                ..Default::default()
            },
        )
        .ecology;
        eco.hair_g_m2[0] = 0.0;
        eco.detritus_g_m2[0] = 0.0;
        let dp = eco.detritus_params;
        let mut flux = vec![0.0; N_SPECIES];
        let mut run = |eco: &mut EcologyState, days: usize, nutrients: [f32; 3]| {
            for hour in 0..24 * days {
                let par = if hour % 24 < 12 { 150.0 } else { 0.0 };
                let mut water = Water {
                    flux_mol: &mut flux,
                    n_bulk: 1,
                    stoich: dp,
                };
                eco.grow_hair(0, 0, 1.0, par, nutrients, 1.0 / 24.0, &mut water);
            }
            let (h, d) = (eco.hair_g_m2[0], eco.detritus_g_m2[0]);
            let c = h * C_PER_G + d * dp.mol_c_per_g + flux[SP_DIC] + flux[SP_DOC];
            let n = h * N_PER_G + d * dp.mol_n_per_g + flux[SP_TAN] + flux[SP_NO3];
            let p = h * P_PER_G + d * dp.mol_p_per_g + flux[SP_PO4];
            assert!(
                c.abs() < 1e-4 && n.abs() < 1e-5 && p.abs() < 1e-6,
                "{c} {n} {p}"
            );
            h
        };
        let tall = run(&mut eco, 24, [0.005, 0.15, 0.003]);
        assert!((20.0..200.0).contains(&tall), "{tall} g/m2 after 24 days");
        let starved = run(&mut eco, 30, [0.0, 0.0002, 0.00001]);
        assert!(starved < 0.2 * tall, "{starved} g/m2 left of {tall}");
    }
}
