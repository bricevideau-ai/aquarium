//! Carbon, nitrogen and phosphorus on their way through what lives in the tank: what it is made of,
//! how it digests, grows and excretes, and how it shares what the water cannot supply.

use std::collections::HashMap;

use reef_kernels::chem::{SP_CA, SP_DIC, SP_DOC, SP_MG, SP_O2, SP_PO4, SP_TA, SP_TAN};
use reef_kernels::ecology::DetritusParams;
use serde::{Deserialize, Serialize};

/// Carbon, nitrogen and phosphorus (`mol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cnp {
    pub c: f64,
    pub n: f64,
    pub p: f64,
}

impl Cnp {
    pub fn add(&mut self, o: Cnp) {
        self.c += o.c;
        self.n += o.n;
        self.p += o.p;
    }

    pub(crate) fn take_off(&mut self, o: Cnp) {
        self.c -= o.c;
        self.n -= o.n;
        self.p -= o.p;
    }

    /// Takes out the share `k` of all three.
    pub(crate) fn split_off(&mut self, k: f64) -> Cnp {
        let part = self.scaled(k);
        self.take_off(part);
        part
    }

    /// What an animal absorbs of this food, the share `k` of each, but no more carbon than it wants; and the rest.
    pub(crate) fn absorbed(self, k: [f64; 3], wanted_c: f64) -> (Cnp, Cnp) {
        let used = Cnp {
            c: (k[0] * self.c).min(wanted_c),
            n: k[1] * self.n,
            p: k[2] * self.p,
        };
        let mut rest = self;
        rest.take_off(used);
        (used, rest)
    }

    /// Ammonium, nitrate and phosphate that something has taken up.
    pub(crate) fn of_nutrients(tan: f64, no3: f64, po4: f64) -> Cnp {
        Cnp {
            c: 0.0,
            n: tan + no3,
            p: po4,
        }
    }

    pub fn scaled(self, k: f64) -> Cnp {
        Cnp {
            c: self.c * k,
            n: self.n * k,
            p: self.p * k,
        }
    }

    /// What a dry gram of detritus holds.
    pub(crate) fn per_gram(food: &DetritusParams) -> Cnp {
        Cnp {
            c: food.mol_c_per_g as f64,
            n: food.mol_n_per_g as f64,
            p: food.mol_p_per_g as f64,
        }
    }

    /// `g` dry grams of food as rich as detritus.
    pub(crate) fn of_food(g: f32, food: &DetritusParams) -> Cnp {
        Cnp {
            c: (g * food.mol_c_per_g) as f64,
            n: (g * food.mol_n_per_g) as f64,
            p: (g * food.mol_p_per_g) as f64,
        }
    }
}

/// Composition of the soft tissue of an animal, which it keeps whatever it eats: molar ratios.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Makeup {
    pub c_to_n: f64,
    pub c_to_p: f64,
}

impl Makeup {
    /// Tissue with `c` mol of carbon.
    pub fn tissue(self, c: f64) -> Cnp {
        Cnp {
            c,
            n: c / self.c_to_n,
            p: c / self.c_to_p,
        }
    }

    /// Build what has been `absorbed` into `soft` tissue after burning `resp` mol of carbon, or burn
    /// up to `spare` mol of tissue if that is not enough. Returns what does not fit, burnt or
    /// excreted.
    pub fn grow(self, soft: &mut Cnp, absorbed: Cnp, resp: f64, spare: f64) -> Cnp {
        let left = absorbed.c - resp;
        let grown = self.tissue(if left > 0.0 {
            left.min(absorbed.n * self.c_to_n)
                .min(absorbed.p * self.c_to_p)
        } else {
            left.max(-spare)
        });
        soft.add(grown);
        let mut out = absorbed;
        out.take_off(grown);
        out
    }
}

/// Concentrations of `NH3` (mg/L) that kill half of the animals in four days. See
/// `docs/sources/cycling.md`; no value was found for grown snails, urchins and sea cucumbers.
pub(crate) const NH3_LC50_FISH: f32 = 1.5;
pub(crate) const NH3_LC50_INVERTEBRATE: f32 = 1.0;
pub(crate) const NH3_LC50_ACROPORA: f32 = 0.095;
pub(crate) const NH3_LC50_PORITID: f32 = 0.12;
pub(crate) const NH3_LC50_LARGE_POLYPS: f32 = 0.165;
pub(crate) const NH3_LC50_SOFT_CORAL: f32 = 0.34;

/// Days of exposure behind those values.
const LC50_DAYS: f32 = 4.0;

/// How fast ammonia kills: 1 is dead in a day. The dose goes with the square of the concentration
/// (assumed), so that a trace does no harm.
pub(crate) fn nh3_harm_per_day(nh3_mg_l: f32, lc50: f32) -> f32 {
    (nh3_mg_l / lc50).powi(2) / LC50_DAYS
}

/// Share of its soft tissue that an animal which dies when `starved` of it is left loses to ammonia
/// in `days`.
pub(crate) fn nh3_wasting(nh3_mg_l: f32, lc50: f32, starved: f32, days: f32) -> f64 {
    let rate = -starved.ln() * nh3_harm_per_day(nh3_mg_l, lc50);
    (1.0 - (-rate * days).exp()) as f64
}

/// Share of what is in the gut that leaves it in `days`, if food stays `gut_days` on average.
pub(crate) fn gone_in(days: f32, gut_days: f32) -> f64 {
    1.0 - (-(days / gut_days) as f64).exp()
}

/// How much an animal breathes, from `starved` when it has nothing to 1 when it is well `fed` (1).
pub(crate) fn breath(starved: f32, fed: f32) -> f32 {
    starved + (1.0 - starved) * fed
}

/// The body of an animal that sorts its food as it swallows it.
pub(crate) struct Body<'a> {
    pub soft: &'a mut Cnp,
    /// Food that it can digest, and the rest.
    pub gut: &'a mut Cnp,
    pub waste: &'a mut Cnp,
    pub makeup: Makeup,
}

impl Body<'_> {
    /// Pass on the share `passed` of the gut, burn `resp` mol of carbon and grow towards `full` mol of
    /// carbon in the soft tissue. Returns what is burnt or excreted, and the feces.
    pub fn digest(self, passed: f64, resp: f64, full: f64) -> (Cnp, Cnp) {
        let digested = self.gut.scaled(passed);
        let mut feces = self.waste.scaled(passed);
        self.gut.take_off(digested);
        self.waste.take_off(feces);

        // What it has no use for leaves with the feces
        let wanted = (full - self.soft.c).max(0.0) + resp;
        let used = digested.scaled((wanted / digested.c.max(1e-30)).min(1.0));
        let mut surplus = digested;
        surplus.take_off(used);
        feces.add(surplus);

        let spare = 0.5 * self.soft.c;
        (self.makeup.grow(self.soft, used, resp, spare), feces)
    }
}

/// What a step gives to the water cells and takes from them: `mol` per species and cell (`sp * n_bulk + cell`).
pub(crate) struct BulkFlux<'a> {
    pub mol: &'a mut [f32],
    pub n_bulk: usize,
}

impl<'a> BulkFlux<'a> {
    pub fn new(mol: &'a mut [f32], n_bulk: usize) -> Self {
        Self { mol, n_bulk }
    }

    /// Only the cell `cell`.
    pub fn at(&mut self, cell: usize) -> Surroundings<'_> {
        Surroundings {
            flux: self.mol,
            n_bulk: self.n_bulk,
            cell,
        }
    }

    #[inline]
    pub fn give(&mut self, species: usize, cell: usize, mol: f32) {
        self.mol[species * self.n_bulk + cell] += mol;
    }

    #[inline]
    pub fn take(&mut self, species: usize, cell: usize, mol: f32) {
        self.mol[species * self.n_bulk + cell] -= mol;
    }

    /// `mol` of carbon fixed in light, or breathed out if it is negative.
    pub fn fix_carbon(&mut self, cell: usize, mol: f32) {
        self.give(SP_O2, cell, mol);
        self.take(SP_DIC, cell, mol);
    }

    /// Organic matter that rots, in part only as far as dissolved organic carbon. Ammonium comes out as NH3 and
    /// takes up a proton: +1 alkalinity per nitrogen, -1 per phosphorus (Wolf-Gladrow et al. 2007). Nitrification
    /// then costs 2.
    pub fn rot(&mut self, cell: usize, doc: f32, dic: f32, tan: f32, po4: f32) {
        self.give(SP_DOC, cell, doc);
        self.give(SP_DIC, cell, dic);
        self.take(SP_O2, cell, dic);
        self.give(SP_TAN, cell, tan);
        self.give(SP_PO4, cell, po4);
        self.give(SP_TA, cell, tan - po4);
    }

    /// `mol` CaCO3 laid down.
    pub fn calcify(&mut self, cell: usize, mol: f32) {
        self.take(SP_CA, cell, mol);
        self.take(SP_DIC, cell, mol);
        self.take(SP_TA, cell, 2.0 * mol);
    }
}

/// The water cell an animal lives in: moles that it gives to each species there.
pub(crate) struct Surroundings<'a> {
    pub flux: &'a mut [f32],
    pub n_bulk: usize,
    pub cell: usize,
}

impl Surroundings<'_> {
    pub fn give(&mut self, species: usize, mol: f64) {
        self.flux[species * self.n_bulk + self.cell] += mol as f32;
    }

    /// Take up what an animal has burnt or excreted, and `lime` mol of CaCO3 dissolved on the way.
    pub fn take_up(&mut self, out: Cnp, lime: f64) {
        self.give(SP_DIC, out.c + lime);
        self.give(SP_O2, -out.c);
        self.give(SP_TAN, out.n);
        self.give(SP_PO4, out.p);
        self.give(SP_TA, out.n - out.p + 2.0 * lime);
        self.give(SP_CA, lime);
    }

    /// Give `mol` of calcite to a skeleton, with the share `mg` of magnesium in place of calcium.
    pub fn lay_calcite(&mut self, mol: f64, mg: f32) {
        self.give(SP_CA, -mol * (1.0 - mg as f64));
        self.give(SP_MG, -mol * mg as f64);
        self.give(SP_DIC, -mol);
        self.give(SP_TA, -2.0 * mol);
    }

    /// Give `mol` CaCO3 to a shell, or get it back.
    pub fn harden(&mut self, mol: f64) {
        self.give(SP_CA, -mol);
        self.give(SP_DIC, -mol);
        self.give(SP_TA, -2.0 * mol);
    }
}

/// What one, by its place `who` in a list, asked of a water cell in the current step (`mol` of `N` species).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<const N: usize> {
    pub who: usize,
    pub bulk: usize,
    pub want: [f32; N],
}

/// All that `pending` asked of a cell.
pub(crate) fn asked_of<const N: usize>(pending: &[Request<N>], bulk: usize) -> [f32; N] {
    (pending.iter().filter(|r| r.bulk == bulk))
        .fold([0.0; N], |a, r| std::array::from_fn(|s| a[s] + r.want[s]))
}

/// All that `pending` asked of each cell it names, on top of what `others` asked of it.
pub(crate) fn asked_by_cell<const N: usize>(
    pending: &[Request<N>],
    others: impl Fn(usize) -> [f32; N],
) -> HashMap<usize, [f32; N]> {
    let mut asked = HashMap::new();
    for r in pending {
        let sum = asked.entry(r.bulk).or_insert_with(|| others(r.bulk));
        for (a, w) in sum.iter_mut().zip(r.want) {
            *a += w;
        }
    }
    asked
}

/// What the water could not supply of the `N` species that corals asked for.
pub(crate) struct Shortfall<'a, const N: usize> {
    species: [usize; N],
    n_bulk: usize,
    /// Per species and cell (`sp * n_bulk + cell`, mol): at first, and less what has been borne.
    first: Vec<f32>,
    left: &'a mut [f32],
    missed: [f64; N],
}

impl<'a, const N: usize> Shortfall<'a, N> {
    pub fn new(species: [usize; N], n_bulk: usize, shortfall: &'a mut [f32]) -> Self {
        Self {
            species,
            n_bulk,
            first: shortfall.to_vec(),
            left: shortfall,
            missed: [0.0; N],
        }
    }

    /// Let one that wanted `want` from `cell` bear its share, where `asked` is what all together asked
    /// of that cell. Returns what it really got (mol).
    pub fn bear(&mut self, cell: usize, want: [f32; N], asked: [f32; N]) -> [f64; N] {
        std::array::from_fn(|s| {
            let i = self.species[s] * self.n_bulk + cell;
            let short = self.first.get(i).copied().unwrap_or(0.0);
            if asked[s] <= 0.0 || short == 0.0 {
                return want[s] as f64;
            }
            let miss = short.min(asked[s]) * want[s] / asked[s];
            self.left[i] -= miss;
            self.missed[s] += miss as f64;
            want[s] as f64 - miss as f64
        })
    }

    /// What has been borne, per species (mol).
    pub fn missed(&self) -> [(usize, f64); N] {
        std::array::from_fn(|s| (self.species[s], self.missed[s]))
    }
}

/// Alkalinity and oxygen (mol) that the uptake of ammonium, nitrate and phosphate gives to the water:
/// nitrate raises alkalinity by one and frees two oxygen, ammonium lowers it by one, phosphate raises
/// it by one.
pub(crate) fn uptake_dues(tan: f64, no3: f64, po4: f64) -> (f64, f64) {
    (no3 - tan + po4, 2.0 * no3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ammonia_kills_by_dose() {
        // At the LC50, after the four days it was measured over
        let left = |c: f32, days: f32| 1.0 - nh3_wasting(c, NH3_LC50_ACROPORA, 0.4, days);
        assert!((left(NH3_LC50_ACROPORA, 4.0) - 0.4).abs() < 1e-5);
        // Corals waste away in a new tank that fishes would survive
        assert!(left(0.07, 10.0) < 0.35);
        assert!(nh3_harm_per_day(0.07, NH3_LC50_FISH) < 1e-3);
    }
}
