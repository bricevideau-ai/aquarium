# Algae: coralline crusts, films, turf and Sargassum

Code: `reef-core/src/cca.rs` (coralline), `reef-kernels/src/ecology.rs` (diatoms, turf, cyanobacteria), `reef-core/src/snail_life.rs` (invisible film), `reef-core/src/macroalga.rs` and `reef-procgen/src/sargassum.rs` (Sargassum).
How to read the tables: [README](README.md#how-to-read-these-pages).

## Coralline crusts

Three forms, named after the light they like: pink (like *Porolithon*), purple (like *Lithophyllum*) and burgundy (like *Mesophyllum*). They are types, not species. Apart from photosynthesis and respiration the numbers are **assumed**.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fastest photosynthesis | 0.43 mol O2/m²/day at full cover | about 0.31 to 0.55 (12.8 to 22.8 mmol/m²/h, gross, on the Great Barrier Reef, [Chisholm 2003][chis03]) | measured, middle of the range |
| Respiration | 0.086 mol O2/m²/day | about 0.065 to 0.108 (2.7 to 4.5 mmol/m²/h, same) | measured, middle of the range |
| Calcification | 0.38 mol CaCO3 per m² of new crust, none afterwards | Living crusts lay down 0.8 to 9.1 g/m²/day for as long as they live ([Chisholm 2000][chis00]) | **mature crust wrongly takes no lime** |
| Growth of cover | 0.16, 0.18, 0.15 per day at most | – | assumed |
| Best light (weighted by colour) | 135, 65, 24 µmol/m²/s; bleaches above 340, 190, 85 | – | assumed |
| Effect of aragonite saturation | (Ω − 1.15)/2.2, at most 1.15 | – | assumed |
| Phosphate that halves calcification | 5.5 µmol/L (0.5 mg/L) | – | assumed |
| Best temperature | 25.5 °C; stress above 29 and below 20.5 °C | – | assumed |
| Magnesium in the crust | 12% | – | usual value for high-magnesium calcite |
| Nitrogen and phosphorus in new crust | 0.04 and 0.0025 per mole of CaCO3 | Redfield ratio | assumed |

The two rates are for a day of light at the full midday value, so the comparison in the first two rows uses the published hourly rates times 24, as the model does.

## Diatoms, turf and cyanobacteria

Everything here is **assumed**; no source is recorded. The rules follow what aquarium keepers see: diatoms bloom while there is silicate, turf wants light and nutrients, cyanobacteria like still, dirty places and need no nitrate.

| What | Diatoms | Turf | Cyanobacteria |
| --- | --- | --- | --- |
| Fastest growth (per day) | 0.58 | 0.46 | 0.52 |
| Light at half speed (µmol/m²/s) | 28 | 70 | 18 |
| Nitrogen at half speed (µmol/L) | 4 | 18 | none needed |
| Phosphate at half speed (µmol/L) | 0.12 | 0.45 | 0.28 |
| Special | silicate, half at 4.5 µmol/L | more red light helps | half speed at 0.0032 Pa of shear; waste helps |
| Dry mass at full cover (g/m²) | 1.8 | 7.5 | 4.2 |

## Invisible film

A film of bacteria and single-celled algae too thin to see, which feeds the rock-grazing snails. **Assumed** throughout: at most 1.2 g/m², 0.06 g/m² out of reach in pits, growth up to 2 per day in full light.

## *Sargassum ilicifolium*

Most rates come from its relative *S. baccularia* on inshore reefs of the Great Barrier Reef.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Ammonium uptake, fastest and half-saturation | 13.02 µmol/g dry/h, 4.81 µmol/L | the same ([Schaffelke & Klumpp 1998a][sk]) | relative. Nitrate is given the same values, which is **assumed** |
| Phosphate uptake | 0.43 µmol/g dry/h, 0.26 µmol/L | the same | relative |
| Tissue nitrogen: no growth, no longer limiting | 0.6%, 0.86% of dry mass | the same | relative; full store of 2.5% assumed |
| Tissue phosphorus | 0.06%, 0.09% | the same | relative; full store of 0.22% assumed |
| Growth | up to 5.5% per day before losses | up to about 3% per day in the field, losses included | adjusted |
| Photosynthesis | 270 µmol C/g dry/h, saturates from 110 µmol/m²/s | Within the range of two temperate species ([Ito 2023][ito]; the page did not load when we checked) | relative |
| Organic carbon leaked | 10% of photosynthesis | *Dictyota* 21.6%, turf 9.6%, coralline 9.4% ([Haas et al. 2013][haas]) | other algae |
| Respiration | 30 µmol C/g dry/h, half in deep shade | – | assumed |
| Leaves shed | 0.8% per day, 3% when starved; rot at 3% per day | – | assumed |
| Size | leaves, floats and stems as published, to 60 cm in the tank | leaves to 75 mm, floats 2 to 7 mm, stems 1 to 2.5 mm, plant to 2 m ([Florabase][flora]) | this species |
| Holdfast | sprouts again, 1% lost per day when bare | 1 of 53 lost in 24 days; 70% gone after 4 months under grazing ([Loffler 2019][loff]) | Great Barrier Reef Sargassum |
| Holdfasts per m² of a full bed | 35 | 27 to 38 (same) | the same |
| Where embryos land | 96% within 25 cm | Kendrick & Walker 1991 and Stiger & Payri 1999, quoted by Loffler; about 98% within 1 m in [Kendrick & Walker 1995][kw] | relatives |
| New plants | 0.3 embryos a day take hold per fertile plant of 3 g or more | about 0.005 per plant and day on cleared plots (Loffler) | **assumed**, 60 times more than in the sea, where most wash away |
| Bending in the current | leaves fold as the water speeds up | Shown on the red alga *Chondrus* ([Boller & Carrington 2006][bol]) | other alga; stiffness of 6 MPa and lift of the floats assumed |

## Open doubts

- **Where the carbon of the coralline crusts goes.** Their photosynthesis takes carbon out of the water, but it does not feed their growth and none of it comes back as organic carbon. At the published rates this pulls the water's carbon dioxide down more than it should, raises the pH, and so probably speeds up new crust and the fall of alkalinity.
- Mature crust should keep calcifying. This would lower alkalinity noticeably: at 1.7 g/m²/day, 0.11 m² of crust uses about 1.9 mmol a day.
- Film algae rest on observation only. Measured growth and nutrient constants would be welcome.
- Not modelled: the plant slowing the water, seasons, trimming, coralline on snail shells.

## References

- Read in December 2026: [Chisholm 2000][chis00], Limnol. Oceanogr. 45, 1476–1484, doi 10.4319/lo.2000.45.7.1476; [Chisholm 2003][chis03], Limnol. Oceanogr. 48, 1376–1387; [Schaffelke & Klumpp 1998a][sk], Mar. Ecol. Prog. Ser. 164, 199–211; [Haas et al. 2013][haas], PeerJ 1, e108; [Florabase][flora]; [Loffler 2019][loff], thesis, James Cook University, doi 10.25903/5d942f23045ff
- Abstract: Schaffelke & Klumpp 1998b, [Mar. Ecol. Prog. Ser. 170, 95–105](https://int-res.com/abstracts/meps/v170/p95-105); [Kendrick & Walker 1995][kw], J. Exp. Mar. Biol. Ecol. 192, 273–288; [Boller & Carrington 2006][bol], J. Exp. Biol. 209, 1894–1903
- Not reread: [Ito 2023][ito], Kagoshima University

[chis00]: https://biomar.fciencias.unam.mx/Sobretiros/Informacion%20algas/Algas/alfabetico/c/Calcification%20by%20crustose%20coralline.......Limn.%20_%20Ocean.%202000.pdf
[chis03]: https://doi.org/10.4319/lo.2003.48.4.1376
[sk]: https://marineagronomy.org/sites/default/files/Schaffelke%20Sargassum%20growth.pdf
[haas]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3719129
[flora]: https://florabase.dbca.wa.gov.au/browse/profile/27245
[loff]: https://researchonline.jcu.edu.au/60508/1/JCU_60508_loffler_2019_thesis.pdf
[kw]: https://research-repository.uwa.edu.au/en/publications/dispersal-of-propagules-of-sargassum-spp-sargassaceae-phaeophyta-/
[bol]: https://core.ac.uk/download/212937992.pdf
[ito]: https://ir.kagoshima-u.ac.jp/record/16505
