//! How strong a current each coral likes, shared by the stony and the mat corals.
//!
//! In still water a layer of stagnant water on the tissue slows the exchange of oxygen, carbon
//! dioxide and nutrients; a harsh current bends the polyps until they stay shut. Between the two
//! lies the range a species does best in ([`CurrentTaste::best`]).
//!
//! Sources:
//! - *Acropora formosa*: net photosynthesis and respiration ~25% lower in unstirred water,
//!   calcification ~60% lower in the dark and ~25% in the light (Dennison & Barnes 1988);
//! - *Galaxea fascicularis*, 42 weeks: grows 0.0094 a day at 1.2 cm/s, 0.0119 at 9 and 17.5 and
//!   0.0128 at 24.5 cm/s (Schutter et al. 2010);
//! - *Pocillopora acuta* (family of *Stylophora* and *Seriatopora*) and *Montipora capitata*, 8
//!   weeks: 75% and 48% of their best growth at ~0.7 cm/s, best at ~12 and ~47 cm/s, 49% of it in
//!   the strongest pumping (Lentz et al. 2024);
//! - *Sinularia flexibilis*, a soft coral, grows best at 11 cm/s, and draws in above (Khalesi et al.).
//!
//! What each species likes is explained in `docs/sources`, on the page of the species.

use crate::flow::FlowFieldCache;
use reef_kernels::CellKind;

/// The speeds in the literature are those of the free water, not of the layer the rock slows
/// down, so they are compared with the speed this far off the polyps (m).
const OFF_M: f32 = 0.025;
/// Gas exchange suffers less from still water than growth does: this share of it (25% against a
/// third).
const GAS: f32 = 0.75;

/// What a species makes of the current. Speeds in m/s, as [`speed_at`] gives them.
#[derive(Clone, Copy, Debug)]
pub struct CurrentTaste {
    /// Growth in still water relative to its best.
    pub still: f32,
    /// Does best between these.
    pub best: [f32; 2],
    /// So strong that it grows half as fast.
    pub harsh: f32,
}

/// Whether a spot suits a species.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    TooCalm,
    Good,
    TooStrong,
}

impl CurrentTaste {
    /// How well fresh water reaches the tissue: 0 in still water to 1. A laminar layer thins with
    /// the root of the speed.
    fn renewal(&self, speed: f32) -> f32 {
        (speed.max(0.0) / self.best[0]).sqrt().min(1.0)
    }

    /// How far the polyps stay out in a strong current, 0 to 1 (the shape is assumed).
    pub fn open(&self, speed: f32) -> f32 {
        let over = (speed - self.best[1]).max(0.0) / (self.harsh - self.best[1]);
        1.0 / (1.0 + over * over)
    }

    /// Growth relative to that in the current it likes best.
    pub fn growth(&self, speed: f32) -> f32 {
        (1.0 - (1.0 - self.still) * (1.0 - self.renewal(speed))) * self.open(speed)
    }

    /// Photosynthesis, respiration and uptake relative to those in the current it likes best, as
    /// far as the water limits them.
    pub fn exchange(&self, speed: f32) -> f32 {
        1.0 - GAS * (1.0 - self.still) * (1.0 - self.renewal(speed))
    }

    /// Photosynthesis with the polyps partly shut: half of it goes on in the tissue (assumed).
    pub fn lit(&self, speed: f32) -> f32 {
        0.5 + 0.5 * self.open(speed)
    }

    pub fn verdict(&self, speed: f32) -> Verdict {
        if speed < self.best[0] {
            Verdict::TooCalm
        } else if speed > self.best[1] {
            Verdict::TooStrong
        } else {
            Verdict::Good
        }
    }
}

/// Where to look, in units of `OFF_M`: under an overhang or next to a wall, as far out as there is water.
const OUT: [f32; 4] = [1.0, 0.6, 0.2, 0.0];

/// Speed of the water that passes a coral at `p` which grows towards `out` (m/s): mean flow,
/// turbulence and the swing of a wave box together. For a spot on the rock, `out` is its normal.
pub fn speed_at(flow: &FlowFieldCache, p: [f32; 3], out: [f32; 3]) -> f32 {
    let d = flow.lbm_dims;
    let at = OUT
        .map(|s| std::array::from_fn(|k| p[k] + s * OFF_M * out[k]))
        .into_iter()
        .find(|q: &[f32; 3]| {
            let (x, y, z) = d.world_to_clamped_cell(*q);
            flow.cell_kind[d.idx(x, y, z)] != CellKind::SolidRockOrGlass as u8
        })
        .unwrap_or(p);
    let (x, y, z) = d.world_to_clamped_cell(at);
    let i = d.idx(x, y, z);
    let wave = flow.wave.map_or(0.0, |w| {
        // Mean square of a swing
        let u = w.velocity_amplitude(at);
        0.5 * u.iter().map(|u| u * u).sum::<f32>()
    });
    (flow.vel_mag[i].powi(2) + 2.0 * flow.tke_m2s2[i] + wave).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::coral::StonySpecies;
    use crate::mat_coral::MatSpecies;

    use super::*;

    #[test]
    fn growth_follows_the_measurements() {
        let near = |t: &CurrentTaste, cm_s: f32, measured: f32| {
            let g = t.growth(0.01 * cm_s);
            assert!((g - measured).abs() < 0.09, "{g} at {cm_s} cm/s");
        };
        // Pocillopora acuta and Galaxea, relative to their best
        let stylophora = &StonySpecies::Stylophora.traits().current;
        near(stylophora, 0.7, 0.75);
        near(stylophora, 1.2, 0.79);
        near(stylophora, 11.8, 1.0);
        near(stylophora, 51.0, 0.49);
        let montipora = &StonySpecies::Montipora.traits().current;
        near(montipora, 0.7, 0.48);
        near(montipora, 11.8, 0.85);
        near(montipora, 51.0, 0.49);
        // It pulses: the current made no difference
        let xenia = &MatSpecies::Xenia.traits().current;
        assert!(xenia.growth(0.0) == 1.0 && xenia.exchange(0.0) == 1.0);
        // Stirring: a quarter more photosynthesis and respiration
        assert!((stylophora.exchange(0.0) - 0.75).abs() < 0.01);
    }

    #[test]
    fn every_species_has_a_range_it_likes() {
        let stony = StonySpecies::ALL.map(|s| s.traits().current);
        let mats = MatSpecies::ALL.map(|s| s.traits().current);
        for t in stony.into_iter().chain(mats) {
            let [lo, hi] = t.best;
            assert!(0.0 < lo && lo < hi && hi < t.harsh, "{t:?}");
            assert_eq!(t.growth(0.5 * (lo + hi)), 1.0);
            assert!((t.growth(t.harsh) - 0.5).abs() < 1e-3);
            assert_eq!(t.verdict(0.5 * lo), Verdict::TooCalm);
            assert_eq!(t.verdict(hi), Verdict::Good);
            assert_eq!(t.verdict(t.harsh), Verdict::TooStrong);
        }
    }
}
