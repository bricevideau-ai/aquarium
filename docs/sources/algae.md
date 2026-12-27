# Algae: coralline crusts, films, turf and Sargassum

Code: `reef-core/src/cca.rs` (coralline), `reef-kernels/src/ecology.rs` (diatoms, turf, cyanobacteria), `reef-core/src/snail_life.rs` (invisible film), `reef-core/src/macroalga.rs` and `reef-procgen/src/sargassum.rs` (Sargassum).
How to read the tables: [README](README.md#how-to-read-these-pages).

## Coralline crusts

Three forms, named after the light they like: pink (like *Porolithon*), purple (like *Lithophyllum*) and burgundy (like *Mesophyllum*). They are types, not species. Published numbers come from other species or from *Porolithon onkodes* and are used for all three.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fastest photosynthesis | 12 mmol O2/m²/h, gross, at full cover | 6 in *Porolithon onkodes* in the lab ([Briggs & Carpenter 2019][briggs]); 12.8 to 22.8 on the Great Barrier Reef ([Chisholm 2003][chis03]) | measured, between the two studies |
| Net gain over a whole day | about 34 mmol O2/m² in full light under our lamp | 25 ± 1.7 in *Hydrolithon reinboldii* ([Haas et al. 2013][haas]) | follows from the rates above and below |
| Respiration | 3.6 mmol O2/m²/h in full light, less in proportion for a crust that lives in less light | 2.7 to 4.5 (Chisholm 2003); 43% higher in bright than in dim light (Briggs & Carpenter 2019) | measured; the link to light assumed |
| Organic carbon leaked | 2% of gross photosynthesis, about 2.4 mmol/m²/day | 2.28 ± 0.60 mmol/m²/day, 9.4% of the net gain (Haas et al. 2013) | measured |
| Sugars held for the night | up to 60 mmol C/m²; what is over is respired | – | assumed |
| Nitrogen that halves growth | 19 µmol/L (nitrate and ammonium together) | Lime growth rose 1.9 and 2.3 times when 7 µmol/L, mostly ammonium, was raised to 20 and 23 ([Johnson & Carpenter 2018][john]), which gives 19 and 27 | derived from two points; nitrate counts like ammonium, although corallines prefer ammonium ([Nguyen et al. 2020][nguy], abstract) |
| Phosphate that halves growth | 0.08 µmol/L | – | assumed |
| Calcification | 0.38 mol CaCO3 per m² of new crust, none afterwards | Living crusts lay down 0.8 to 9.1 g/m²/day for as long as they live ([Chisholm 2000][chis00]) | **mature crust wrongly takes no lime** |
| Growth of cover | 0.16, 0.18, 0.15 per day at most | – | assumed |
| Best light (weighted by colour) | 135, 65, 24 µmol/m²/s; bleaches above 340, 190, 85 | – | assumed |
| Effect of aragonite saturation (Ω) on growth | (Ω − 1.6)/1.75, at most 1.15 | No net growth at 100 µmol/kg carbonate and 1000 bicarbonate, an Ω of 1.6 ([Comeau et al. 2013][com]) | onset measured, slope assumed |
| Phosphate that halves calcification | 5.5 µmol/L (0.5 mg/L) | – | assumed |
| Best temperature | 25.5 °C; stress above 29 and below 20.5 °C | – | assumed |
| Magnesium in the crust | 12% | – | usual value for high-magnesium calcite |
| Nitrogen and phosphorus in new crust | 0.04 and 0.0025 per mole of CaCO3 | Redfield ratio | assumed |

Photosynthesis itself does not slow down when nitrogen or alkalinity is low. Nitrogen changed the pigments a lot and the electron transport little (Johnson & Carpenter 2018), and more CO2 did not change gross photosynthesis (Briggs & Carpenter 2019). We found no measurement at the low alkalinity of a tank.

The back glass can be scraped every so many days. The living part of what comes off falls on the sand and rots. The flakes of lime are not followed.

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

## Algae between the sand grains

Reef sand is full of single-celled algae. What they make beyond their own needs feeds the bacteria below them: sugar at once, dead cells later. Without them, dry sand never came to use up nitrate.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Oxygen made in strong light | 4.24 mmol/m² an hour | 4.24 in coarse tidal sand in summer ([Billerbeck et al. 2006][bill]) | measured, not on a reef |
| Light at half speed | 100 µmol/m²/s | saturates somewhere between 100 and 1260 (quoted there) | low end taken, as they adapt to dim light |
| Sum over a day in the tank | about 15 mmol/m² | reef sands 19 to 91 ([table 3 here][carib]); 163 ± 43 on a Red Sea reef ([Rasheed et al. 2003][rash3]) | lower than the lowest, as the lamp is far weaker than the sun |
| Breathed at once | 30% | – | assumed |
| Most the sand holds | 10 g/m² dry; 1 g/m² catches half the light | 86 to 307 mg/m² of chlorophyll in the top 2 cm ([Hannides et al. 2014][hann]), which is 8 to 30 g dry at 40 g of carbon per g of chlorophyll (**assumed**) | order of size |
| Burnt, dying | 4% and 6% per day | – | assumed |
| Nitrogen and phosphate at half speed | as the invisible film | – | assumed |
| At the start | 3 g/m² on live sand, almost none on dry sand | – | what a settled tank comes to |

Their oxygen goes into the water above the sand, not between the grains.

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

- Growth should be checked at nitrate alone and at alkalinities below 1 mmol/L: both limits rest on one study each.
- Films, turf and cyanobacteria still have the flaw the crusts had: their photosynthesis is not linked to their growth.
- Mature crust should keep calcifying. This would lower alkalinity noticeably: at 1.7 g/m²/day, 0.11 m² of crust uses about 1.9 mmol a day.
- Film algae rest on observation only. Measured growth and nutrient constants would be welcome.
- Not modelled: the plant slowing the water, seasons, trimming, coralline on snail shells.

## References

- Read in December 2026: [Chisholm 2000][chis00], Limnol. Oceanogr. 45, 1476–1484, doi 10.4319/lo.2000.45.7.1476; [Chisholm 2003][chis03], Limnol. Oceanogr. 48, 1376–1387; [Schaffelke & Klumpp 1998a][sk], Mar. Ecol. Prog. Ser. 164, 199–211; [Haas et al. 2013][haas], PeerJ 1, e108; [Florabase][flora]; [Loffler 2019][loff], thesis, James Cook University, doi 10.25903/5d942f23045ff
- Read in December 2026 for the crusts: [Briggs & Carpenter 2019][briggs], Sci. Rep. 9; [Johnson & Carpenter 2018][john]; [Comeau et al. 2013][com], PLoS ONE
- Abstract: [Nguyen et al. 2020][nguy], J. Appl. Phycol. 32, 2583–2597; Schaffelke & Klumpp 1998b, [Mar. Ecol. Prog. Ser. 170, 95–105](https://int-res.com/abstracts/meps/v170/p95-105); [Kendrick & Walker 1995][kw], J. Exp. Mar. Biol. Ecol. 192, 273–288; [Boller & Carrington 2006][bol], J. Exp. Biol. 209, 1894–1903
- Not reread: [Ito 2023][ito], Kagoshima University

[chis00]: https://biomar.fciencias.unam.mx/Sobretiros/Informacion%20algas/Algas/alfabetico/c/Calcification%20by%20crustose%20coralline.......Limn.%20_%20Ocean.%202000.pdf
[chis03]: https://doi.org/10.4319/lo.2003.48.4.1376
[sk]: https://marineagronomy.org/sites/default/files/Schaffelke%20Sargassum%20growth.pdf
[bill]: https://ftp.soest.hawaii.edu/glazer/Chen%20References/Billerbeck%202006.pdf
[carib]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3867400/table/pone-0082923-t003
[rash3]: https://ftp.soest.hawaii.edu/glazer/Chen%20References/Papers1/Rasheed%202003%20-%20Benthic%20photo%20and%20O2%20consumption%20in%20permeable%20carbonate%20sediments.pdf
[hann]: https://www.soest.hawaii.edu/oceanography/glazer/Brian_T._Glazer/downloads/Hannides14a.pdf
[haas]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3719129
[flora]: https://florabase.dbca.wa.gov.au/browse/profile/27245
[loff]: https://researchonline.jcu.edu.au/60508/1/JCU_60508_loffler_2019_thesis.pdf
[kw]: https://research-repository.uwa.edu.au/en/publications/dispersal-of-propagules-of-sargassum-spp-sargassaceae-phaeophyta-/
[bol]: https://core.ac.uk/download/212937992.pdf
[ito]: https://ir.kagoshima-u.ac.jp/record/16505
[briggs]: https://doi.org/10.1038/s41598-019-40620-8
[john]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6083234
[com]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3574344
[nguy]: https://doi.org/10.1007/s10811-019-02019-w
