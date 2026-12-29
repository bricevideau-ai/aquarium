# Water and porewater chemistry

Code: `reef-kernels/src/chem.rs` (equations and rates), `reef-core/src/chemistry.rs` (gas exchange, live rock, background inputs), `reef-core/src/percolation.rs` (organic matter in the sand).
How to read the tables: [README](README.md#how-to-read-these-pages).

## Seawater constants

These were compared at 25.5 °C and salinity 35 with two independent packages, PyCO2SYS and GSW (TEOS-10).

| What | In the model | Reference value | Basis |
| --- | --- | --- | --- |
| Carbonic acid K1, K2 (mol/kg) | 1.436e-6, 1.102e-9 | the same (PyCO2SYS, Lueker et al. 2000) | measured |
| Water Kw | 6.34e-14 | 6.29e-14 (PyCO2SYS) | measured |
| Boric acid Kb | 2.56e-9 | 2.56e-9 (PyCO2SYS, Dickson 1990) | measured |
| Total boron | 0.0004157 mol/kg at salinity 35 | Uppström 1974 | measured |
| Aragonite solubility | 6.467e-7 mol²/kg² | 6.467e-7 (PyCO2SYS, Mucci 1983) | measured |
| O2 at saturation | 0.2093 mol/m³ | 0.2098 (GSW) | measured, Weiss 1970 |
| CO2 solubility | 0.02869 mol/L/atm | 0.02869 (GSW density × PyCO2SYS, Weiss 1974) | measured |
| Share of sulfide that is H2S gas | about 9% at pH 7.5, 2% at pH 8.2 | Millero 1995, as coded in the seacarb package | measured |
| Diffusion of dissolved substances (`D_MOL`) | 0.58 to 2.25e-9 m²/s, one value each | Boudreau 1997, as tabulated in the marelac package | measured; the value for dissolved organic carbon (0.70e-9) is a guess |

The starting water (`INDO_PACIFIC_BASELINE`) is O2 0.210, DIC 2.05, alkalinity 2.50 (7 dKH), Ca 10.5, Mg 53.5, ammonium 0.0005, nitrite 0.0001, nitrate 0.015, phosphate 0.0005 and dissolved organic carbon 0.060 mol/m³. **Assumed** as a typical reef aquarium mix; no source was recorded.

## Alkalinity bookkeeping

| Process | Change per mole | Source |
| --- | --- | --- |
| Ammonium released | +1 | [Wolf-Gladrow et al. 2007][wg] |
| Nitrification | −2 | same |
| Denitrification | +1 | same |
| Sulfate reduction (per mole of S), sulfide oxidation | +2, −2 | same |
| Calcification, dissolution of CaCO3 | −2, +2 | same |
| Nitrate, phosphate taken up by plants | +1, +1 | same |

A test (`alkalinity_follows_the_charge_of_what_the_tank_takes_up_and_gives_back` in `reef-core/tests/conservation.rs`) checks that alkalinity changes only with the ions that carry it.

## Gas exchange

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| O2 exchange speed, with no [film](surface-film.md) on the water | 1.8e-5 + 1.6e-3 × surface agitation, kept between 1.5e-5 and 4e-4 m/s; 8.5e-5 on average in the default tank | 4e-5 to 1.3e-4 m/s, our estimate from the pump power with the small-eddy model, coefficient about 0.4 ([Katul et al. 2018][katul]) | formula assumed, size checked |
| CO2 exchange speed | 0.92 × that of O2 | 0.94 from Schmidt numbers of about 589 and 666 at 20 °C, exponent −1/2 ([Wanninkhof 1992][wann]) | measured |
| H2S exchange speed | 0.88 × that of O2 | – | assumed from its diffusion |
| CO2 of the room air | 450 ppm, constant | – | **assumed**; at 800 ppm the water settles about 0.2 pH units lower |

## Bacteria in sand and rock

The **shape** of these reactions is standard for sediment models. Their **maximum rates are fitted**, so that a coarse bed uses up its oxygen over 4 to 6 cm without turning sulfidic. They are not measurements, and they are the first thing to doubt.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fastest respiration, ammonium oxidation, nitrite oxidation, denitrification, sulfate reduction (mol/m³ pore water/s) | 9e-6, 1.6e-5, 1.8e-5, 7.5e-6, 9e-7 | – | **fitted** |
| O2 at half speed, respiration | 20 µmol/L | the same ([Krumins et al. 2013][krum], table 5, after Thullner et al. 2005) | published model |
| O2 at half speed, nitrification | 25 µmol/L | – | assumed |
| Nitrate at half speed | 5 µmol/L | the same | published model |
| O2 that halves denitrification | 7 µmol/L | the same, after Wang & Van Cappellen 1996 | published model |
| O2 that halves sulfate reduction | 0.7 µmol/L | the same, after Wang & Van Cappellen 1996 | published model |
| Nitrate that halves sulfate reduction | 4 µmol/L | – | assumed; sulfide release from fish-farm sludge does resume when nitrate runs out ([Schwermer et al. 2010][schw], not reread) |
| Organic carbon, ammonium at half speed | 30, 6 µmol/L | – | assumed |
| Nitrite at half speed | 9 µmol/L | two *Nitrospira* 9 ± 3, a third 27 ± 11; *Nitrobacter* 49 to 544 ([Nowka et al. 2015][nowk]) | measured in cultures; aquaria hold [*Nitrospira*](cycling.md#how-fast-bacteria-multiply) |
| Effect of temperature | doubles per 10 °C | – | assumed, usual value |
| How the four bacterial groups grow, die and spread | see [cycling.md](cycling.md) | | |
| N and P set free per C respired | none: dissolved organic carbon holds none here, what releases it gives them off on its own | – | keeps the books straight |

## Sulfide

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Oxidation in open water | log k = 10.50 + 0.16 pH − 3000/T + 0.44 √I, a half-life of 1 to 2 days | Rate law of Millero et al. 1987, quoted by [Luther et al. 2011][luther] with 0.49 √I | measured. We did not see the original; 0.44 or 0.49 changes the rate by about 10% |
| Oxidation in sand | 0.010 m³/mol/s, i.e. 320,000 per mM per year | 320 to 320,000 ([Krumins et al. 2013][krum]) | the top of the published range |

Luther et al. also found that without traces of metals the reaction is far slower: a half-life of 55 days (at pH 12). Aquarium water holds metals, so the faster law is used.

## Dissolution of the sand

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Aragonite saturation below which sand starts to dissolve | 1.75 | 1.68 to 2.25 ([Kessler et al. 2020][kess]) | measured |
| Rate | 1e-4 mol/m³ pore water/s × (1 − Ω/1.75)² | 0.0038% per hour at Ω 1.2 for 1 to 2 mm reef sand at 26 °C ([Yamamoto et al. 2011][yama]), about 4e-4 mol/m³/s | **assumed to be about 40 times slower** than measured on loose grains, for grains packed under a biofilm |

- The factor of 40 matters less than it looks: a further tenfold change moved dissolution by about 10% in a 5-day test, because the acid made in the bed limits it. Field data agree that reef porewater comes close to aragonite saturation ([Drupp et al. 2016][drupp]).
- **Sources disagree.** The straight line Yamamoto et al. fit to bulk sediment starts to dissolve at Ω of about 3.7, twice our onset.
- For the whole bed the model gives about 2 g CaCO3 per m² of tank floor and day. Field chambers at raised CO2 gave 0.42 without and 1.10 with water moving through the sand ([Cyronak et al. 2013][cyro]), under water much less acid than this tank's.
- That coral sand holds high-magnesium calcite and dissolves early for that reason is cited in the code from [Walter & Burton 1990][walter] and Tribble 1993 (the latter not opened).

## Organic matter

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Decay of fresh food and waste in the sand | 24 per year | 24 per year for fresh plankton (Westrich & Berner 1984, in [this paper][west]); 8 ± 1 for the freshest fraction of a natural sediment (same, quoted by [Burdige 1991][burd]) | measured on plankton |
| Waste that turns into old organic matter | 24% of its carbon | of dead plankton 50% rots fast, 16% slowly, 34% never (same); 16 of the 66 that rot are 24% | measured. What never rots is counted as fast |
| Decay of old organic matter | 0.94 per year | 0.94 ± 0.25 (same) | measured |
| The same without oxygen | 10 times slower | – | assumed |
| Old organic carbon in new live sand | 11 mol/m³ of bed, about 0.01% by weight | – | **fitted** so that hardly any sulfide builds up. It was 36, set before algae grew on the sand: the bacteria were then fed twice |
| Depth where waste is buried | fades over 3 cm | algae reached 3.04 ± 0.19 cm in coarse sand within 13 h ([Huettel & Rusch 2000][huet]) | measured |
| Waste carried into the sand per day | 50% by water flow at 2 mm grains, up to 20% more by animals | 2.02 g/m² a day (same) | raised from 5% after that; the share itself is **assumed** |
| Waste that worms carry | a full stock spreads 20% a day over the top 10 cm | fresh algae were 10 cm deep and more within 1.5 days ([Levin et al. 1997][levi], abstract) | depth measured, rate **assumed** |
| Waste falling off the rock per day | 5% | – | assumed |
| Decay of waste on surfaces | 20% per day, 35% of its carbon as dissolved organic carbon | – | assumed |
| Dissolved organic carbon that bacteria in open water cannot eat | 60 µmol/L | 70 in reef water, of which bacteria took 2% in two days ([Nelson et al. 2013][nels]) | rounded down, as the starting water holds 60 |
| How fast they burn the rest | 20% per day | what three algae leaked: 18 to 22% gone after two days, so 11% per day, starting with few bacteria (same); bacteria fed by *Amansia* asked for 1.8 µmol/L per hour, about 40% per day ([Haas et al. 2011][haas]) | chosen between the two |
| What they build of it | nothing, all is burnt | growth efficiency 0.03 to 0.37, median 0.10 (Haas et al.) | simplified |
| Composition of waste (per g dry) | 0.035 mol C, 0.0053 mol N, 0.00033 mol P | Redfield ratio | usual value |
| Water speed effects on waste | settles below 0.008 Pa, lifts above 0.024 Pa | – | assumed |

Background inputs of a freshly started tank (`BiogeochemInputConfig`: curing rock 5e-4 mol N/day fading over 7 days, organic carbon 1e-3 mol C/day, ammonium 6e-5 mol N/day, phosphate 1.5e-6 mol P/day), and the pores of the live rock (14%, in four shells), are **assumed**.

Without bacteria in open water, the leftovers of hair algae on unwiped panes piled up to 650 µmol C/L (7.8 ppm) in 70 days and used up the oxygen in the sand. Total organic carbon in six reef tanks was 0.5 to 2.7 ppm, the highest in tanks without skimmer or activated carbon ([Feldman][feld]). After a meal it is back to the old value within 4 to 12 hours, faster than here, also because bacteria on rock and sand take part ([Feldman, on feeding][feldf]).

## Phosphate on sand and rock

Lime holds phosphate on its surface and gives it back when the water has less, or turns more acid. What sand and rock hold is followed for each cell (`PhosphateOnGrains` in `reef-kernels/src/chem.rs`), and nothing is lost.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Most that grains hold | 2.0 µmol/g | four fine sediments of Florida Bay in seawater, one day: 9.3 to 10.9 µmol/g; aragonite powder 15.5 ([Millero et al. 2001][mill2]) | a fifth of the sediments, as coarse grains have less surface: **assumed**. Other surfaces change it 3 to 7 times (Burton & Walter 1990, quoted there) |
| Half full | at 41 µmol/L (3.9 mg/L), pH 8.1 | 31 to 67 for the sediments, 27 for aragonite (same) | measured |
| Speed | 80% comes loose within a day in clean water | up to 80% in a day; most of it goes on or off within 30 minutes, the rest over more than a week (same) | measured on powder. The slow part is left out, and so is the way into large grains |
| pH | held per dissolved phosphate, against pH 8.1: 0.2 at 7.35, 0.28 at 7.5, 0.39 at 7.65, 0.54 at 7.8, 0.82 at 8.0, 1.5 from 8.35 on | 0.18, 0.27, 0.39, 0.55, 0.83, and 1.5 at 8.5; less again at 9 (same, read off the curve of figure 11: aragonite in seawater) | measured, with acid added. It follows the share of phosphate that is PO4³⁻, although the authors look for the cause on the surface |
| At the start, and in older saves | in balance with the water | – | **assumed** |

In a tank with 110 kg of sand on day 254, the sand holds 2.9 mmol of phosphate at pH 7.65, and the water 0.4. Strip the water to 0.01 mg/L and it is back at 0.09 a day later; raise it to 0.4 and it is down to 0.22. At pH 8.1 the same sand would hold some 7 mmol. Before, phosphate above 0.11 mg/L vanished into the sand for good.

[Sø et al. 2011][so] fitted calcite in thin salt solutions with reactions in which phosphate paired with calcium takes the place of carbonate. Carried over to seawater, they would make the pH hardly matter as long as CO2 alone lowers it, because carbonate falls too. The measurements on aragonite in seawater were preferred. Bicarbonate also takes places from phosphate in both papers, which is left out: sand with a high alkalinity would hold less.

## A Jaubert bed, for comparison

[Jaubert's patent][jaub] is the yardstick the bed is fitted to: 0.5 to 1.5 mg/L oxygen under the sand, hydrogen sulfide expected below 0.5 mg/L, grains of 2 to 3 mm, calcium 460 to 520 mg/L, pH 7.80 to 8.25. Our bed uses 3.5 mm grains. Natural reef sand can make sulfide too: sulfate reduction of 9 to 42 mmol C/m²/day in [Heron Reef sands][heron] (not reread).

## Open doubts

- The bacterial rates are fitted to one behaviour, not measured.
- Sulfide is left out of the pH calculation; its alkalinity is counted as bicarbonate.
- How much phosphate coarse coral sand holds was not found measured, nor whether CO2 frees it as well as the acid used in the laboratory. Crystals of calcium phosphate, which take years to form, are left out.
- Oxidation of sulfide by nitrate is left out. It made no difference in tests.
- No dosing. Skimming and water changes: [skimmer.md](skimmer.md).

## References

Read: the page was opened in December 2026 and holds the number. Abstract: only the summary could be read. See the [README](README.md#how-to-read-these-pages).

- Read: [Wolf-Gladrow et al. 2007][wg], Mar. Chem. 106, doi 10.1016/j.marchem.2007.01.006
- Read: [Krumins et al. 2013][krum], Biogeosciences 10, 371–398
- Read: [Yamamoto et al. 2011][yama], Biogeosciences Discuss. 8, 8619 (the discussion version; the final paper is Biogeosciences 9, 1441, 2012)
- Read: [Kessler et al. 2020][kess], Geochim. Cosmochim. Acta 279, 16–28
- Read: [Luther et al. 2011][luther], Front. Microbiol. 2, 62
- Read: [Burdige 1991][burd], J. Mar. Res. 49, 727–761
- Read: [Rasheed et al. 2004][rash], Estuar. Coast. Shelf Sci. 59, 139–150, doi 10.1016/j.ecss.2003.08.013
- Read: [Jaubert, US patent 4,995,980][jaub]
- Read: [Wanninkhof 1992][wann], J. Geophys. Res. 97, 7373–7382
- Read: [Katul et al. 2018][katul], Water Resour. Res. 54, 5905–5920, doi 10.1029/2018WR022731
- Abstract: [Drupp et al. 2016][drupp], Mar. Chem. 185, 48–64; [Cyronak et al. 2013][cyro], Geophys. Res. Lett. 40, 4876–4881, doi 10.1002/grl.50948; [Walter & Burton 1990][walter], Am. J. Sci. 290, 601–643; Weiss 1970, Deep-Sea Res. 17, 721–735, doi 10.1016/0011-7471(70)90037-9; Dickson 1990, Deep-Sea Res. A 37, 755–766, doi 10.1016/0198-0149(90)90004-F
- Not opened, values checked only through software: Weiss 1974; Lueker et al. 2000; Mucci 1983; Uppström 1974; Millero 1995; Boudreau 1997
- Read: [Millero et al. 2001][mill2], Aquat. Geochem. 7, 33–56, doi 10.1023/A:1011344117092; [Sø et al. 2011][so], Geochim. Cosmochim. Acta 75, 2911–2923, doi 10.1016/j.gca.2011.02.031
- Not opened: Millero et al. 1987, Environ. Sci. Technol. 21, 439–443; Tribble 1993; Westrich & Berner 1984
- Software: PyCO2SYS 1.8, GSW 3, [marelac](https://rdrr.io/cran/marelac/src/R/diffcoeff.R), [seacarb](https://rdrr.io/cran/seacarb/src/R/Khs.R)

[wg]: https://www.soest.hawaii.edu/oceanography/faculty/zeebe_files/Publications/WolfGladrowMarChem07.pdf
[krum]: https://bg.copernicus.org/articles/10/371/2013/
[yama]: https://bg.copernicus.org/preprints/8/8619/2011/bgd-8-8619-2011.pdf
[kess]: https://doi.org/10.1016/j.gca.2020.04.001
[luther]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3153037
[west]: https://bg.copernicus.org/articles/15/3391/2018/bg-15-3391-2018.pdf
[huet]: https://pure.mpg.de/pubman/item/item_3152656_1/component/file_3152657/Huettel_2000.pdf
[levi]: https://elischolar.library.yale.edu/journal_of_marine_research/2237
[burd]: https://core.ac.uk/download/217283374.pdf
[rash]: https://doi.org/10.1016/j.ecss.2003.08.013
[jaub]: https://patents.google.com/patent/US4995980A/en
[wann]: https://data-ww3.ifremer.fr/BIB/Wanninkhof_JGR1992.pdf
[katul]: https://core.ac.uk/download/224638492.pdf
[drupp]: https://repository.library.noaa.gov/view/noaa/33095
[cyro]: https://researchportal.scu.edu.au/esploro/outputs/journalArticle/Permeable-coral-reef-sediment-dissolution-driven/991012822074602368
[walter]: https://doi.org/10.2475/ajs.290.6.601
[schw]: https://pure.mpg.de/pubman/item/item_2485037_2/component/file_3265346/Schwermer10.pdf
[heron]: https://doi.org/10.3354/meps309093
[nels]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3635233
[haas]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3220721/
[mill2]: https://doi.org/10.1023/A:1011344117092
[so]: https://doi.org/10.1016/j.gca.2011.02.031
[feld]: https://reefs.com/?p=208934
[feldf]: https://reefs.com/?p=208617
[nowk]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4277589
