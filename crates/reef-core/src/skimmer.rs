//! Protein skimmer: water is drawn through fine bubbles, and what sticks to them leaves the tank as
//! foam. It takes out drifting waste and some of the dissolved organics before they rot, and airs
//! the water. Sources in `docs/sources/skimmer.md`.

use crate::world::ReefWorld;
use reef_kernels::chem::SP_DOC;
use reef_kernels::units::SECONDS_PER_HOUR;

/// Share of the dissolved organics that sticks to bubbles: skimmers take out 20 to 37% of it and
/// then stop (Feldman et al. 2009, 2010).
const SKIMMABLE: f64 = 0.30;
/// What a skimmer catches of that, and of drifting waste, each time the water passes (seven skimmers
/// on 114 L caught 5 to 39%; for waste the same is assumed).
const CAUGHT_PER_PASS: f64 = 0.20;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SkimmerConfig {
    /// Water drawn through the skimmer (L/h).
    pub flow_lph: f32,
    /// The water comes over an overflow, which takes the film off the surface.
    #[serde(default)]
    pub overflow: bool,
}

/// What the foam has carried off, and what of the water's organics would stick to bubbles.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Skimmate {
    /// Drifting waste taken out so far (`g` dry).
    pub waste_g: f64,
    /// Dissolved organic carbon taken out so far (`mol C`).
    pub doc_mol: f64,
    /// Dissolved organic carbon in the open water that sticks to bubbles (`mol C`).
    skimmable_mol: f64,
}

impl ReefWorld {
    /// Skim for `dt_s`. `made_mol` is the dissolved organic carbon that got into the water in this step.
    pub(crate) fn skim(&mut self, made_mol: f64, warmth: [f32; 2], dt_s: f32) {
        let Some(SkimmerConfig { flow_lph, .. }) = self.config.skimmer.filter(|s| s.flow_lph > 0.0)
        else {
            return;
        };
        let (water_m3, doc_mol) = self.bulk_chem.open_water(&self.flow, SP_DOC);
        // Bacteria and corals take from both kinds alike
        let s = &mut self.skimmate;
        let left = (doc_mol / (doc_mol + made_mol).max(1e-12)).min(1.0);
        // Nothing is known of the water that a skimmer is first put in
        if s.skimmable_mol == 0.0 {
            s.skimmable_mol = SKIMMABLE * doc_mol;
        }
        s.skimmable_mol =
            ((s.skimmable_mol + SKIMMABLE * made_mol) * left).min(SKIMMABLE * doc_mol);
        let passes =
            flow_lph as f64 * 1e-3 * dt_s as f64 / SECONDS_PER_HOUR as f64 / water_m3.max(1e-9);
        let caught = 1.0 - (-CAUGHT_PER_PASS * passes).exp();
        let doc = caught * s.skimmable_mol;
        s.skimmable_mol -= doc;
        s.doc_mol += doc;
        self.bulk_chem
            .scale_open_water(SP_DOC, 1.0 - doc / doc_mol.max(1e-12));
        let waste = self.ecology.take_drifting(caught as f32);
        s.waste_g += waste as f64;
        self.bulk_chem.air(&self.flow, warmth, passes);
    }
}
