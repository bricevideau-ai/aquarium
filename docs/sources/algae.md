# Algae: coralline crusts, films, turf and Sargassum

Code: `reef-core/src/cca.rs` (coralline), `reef-core/src/hair_algae.rs` (hair algae), `reef-kernels/src/ecology.rs` (diatoms, turf, cyanobacteria), `reef-core/src/snail_life.rs` (invisible film), `reef-core/src/macroalga.rs` and `reef-procgen/src/sargassum.rs` (Sargassum).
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
| Lime in new crust | 0.38 mol CaCO3 per m² | – | a film of about 0.08 mm, assumed |
| Lime that living crust goes on laying down | 0.3 mol for each mole it photosynthesizes, by day; less at a low aragonite saturation, in phosphate and under other algae. 1.9 g/m²/day on fully crusted rock in the default tank | At noon 2.0 to 9.6 mmol/m²/h ([Chisholm 2000][chis00]) against a photosynthesis of 12.8 to 22.8 (Chisholm 2003): 0.16 to 0.42. Over a day 0.8 to 9.1 g/m² | derived from the two. By night crusts gained up to 1.1 and lost up to 1.8 mmol/m²/h; the model has none. Thickening takes no nitrogen or phosphorus (**assumed**): the living skin stays as it is |
| Growth of cover | 0.16, 0.18, 0.15 per day at most | – | assumed |
| Best light (weighted by colour) | 135, 65, 24 µmol/m²/s; bleaches above 340, 190, 85 | – | assumed |
| Effect of aragonite saturation (Ω) on growth | (Ω − 1.6)/1.75, at most 1.15 | No net growth at 100 µmol/kg carbonate and 1000 bicarbonate, an Ω of 1.6 ([Comeau et al. 2013][com]) | onset measured, slope assumed |
| Phosphate that halves calcification | 5.5 µmol/L (0.5 mg/L) | – | assumed |
| Best temperature | 25.5 °C; stress above 29 and below 20.5 °C | – | assumed |
| Magnesium in the crust | 12% | – | usual value for high-magnesium calcite |
| Nitrogen and phosphorus in new crust | 0.04 and 0.0025 per mole of CaCO3 | Redfield ratio | assumed |

Photosynthesis itself does not slow down when nitrogen or alkalinity is low. Nitrogen changed the pigments a lot and the electron transport little (Johnson & Carpenter 2018), and more CO2 did not change gross photosynthesis (Briggs & Carpenter 2019). We found no measurement at the low alkalinity of a tank.

The back glass can be scraped every so many days. The living part of the flakes falls on the sand and rots. Their lime is not followed.

The panes that are kept clean are bare all the time unless a number of days between two wipes is set. Algae then grow on them, and snails graze them, until the next wipe. Diatoms, turf, cyanobacteria and biofilm come off as a fine powder that drifts in the water, where it settles, is eaten or is skimmed like other fine waste; hair algae too, except for their tough part, which sinks. That they come off as a powder is what a keeper of such tanks saw, not a measurement. All algae on a pane come off in one wipe (**assumed**).

## Diatoms, turf and cyanobacteria

No rule says who wins. The three share the ground, the light and what reaches the surface, and each grows as fast as light, warmth and the scarcer of nitrogen and phosphate let it. They differ in what they need, in how well they hold on, in who eats them, and in that cyanobacteria can take nitrogen from the air.

| What | Diatoms | Turf | Cyanobacteria |
| --- | --- | --- | --- |
| Fastest growth (per day) | 1.25: mud-flat diatoms left outdoors divided 1.8 to 2.8 times a day in early summer ([Admiraal & Peletier 1980][admi], Table 1), so this is the lower end | 0.46, **assumed** | 0.25 with iron to spare, 0.145 without: mats in the sea gained 18% and 9% a day (Ahern et al. 2007, worked out from 30 days of growth), losses added back; *Roseofilum* 0.21 ([Buerger et al. 2016][buer]). *Lyngbya* 0.42 in constant light ([Franco et al.][franco]) is not used |
| Light at half speed (µmol/m²/s), for growth and for oxygen | 28 | 70 | 18 |
| Nitrogen at half speed (µmol/L) | 4, **assumed** | 0.6: thin seaweeds 0.36 to 0.75 of ammonium, 0.13 to 1.45 of nitrate ([Pedersen & Borum 1997][pebo]) | grow without |
| Phosphate at half speed (µmol/L) | 0.12, **assumed** | 0.1: *Ceramium* grows at its fullest from 0.42 ([Pedersen et al. 2010][pefo], Table 5); a quarter of that for half speed is **assumed** | 0.06: *Lyngbya* grows no faster above 0.18 ([Elmetri & Bell 2004][elme], abstract) |
| Special | silicate, half at 4.5 µmol/L | more red light helps | torn off by the current, half of the most at 0.17 Pa, about 24 cm/s, where reef mats stop (Tebbett et al. 2022; the turn from speed to force is **assumed**) |
| Dry mass at full cover (g/m²) | 1.8 | 7.5 | 4.2 |

- **Nitrogen from the air:** the open-water *Crocosphaera* grows at 0.68 a day on nitrogen gas and at 0.87 with nitrate, so by a fifth more slowly. Nitrate covers 40 to 61% of its need at most, and 0.5 µmol/L is already enough for that ([Garcia & Hutchins 2014][garc]). That ammonium covers all of it is **assumed**. What is fixed enters the tank. Fixation by reef mats is 8 to 110 mg N/m² a day ([review of 2018][mats]); here a full cover that grows by 0.1 a day on nitrogen gas alone fixes 22.
- **What reaches the surface:** what comes through the still layer of water, plus the ammonium and phosphate that waste gives off there, less what the algae take up. So waste feeds whatever grows on it. That rotting matter in the sediment drives mats was shown on Caribbean reefs ([Brocke et al. 2015][brock]).
- **Still layer:** water at 5 cm/s brings 1.6e-5 m/s of ammonium to reef rubble (Thomas & Atkinson 1997, see [cycling.md](cycling.md)), eight times what our still layer lets through to a smooth wall. All algae get this factor (**assumed** to hold at other speeds).
- **Makeup:** all three hold the same nitrogen and phosphorus per gram. *Lyngbya* in a bloom held 3.2% N and 0.12% P ([a bloom in Moreton Bay][blom]) against 5.2 and 0.7% here, so real mats need less, of phosphate above all.

### Why mats bloom

A little cyanobacteria fades in a balanced tank. Once the deep sand has neither oxygen nor nitrate left, it can spread and hold on. This follows from:

| What | Value | Source |
| --- | --- | --- |
| Iron dissolves out of the sand | where oxygen and nitrate are both below 0.3 mg/L, up to 20 µmol/L, less where sulfide binds it | that mats wait for this iron: [Molot et al. 2014][molot], a hypothesis for lakes. Both limits and the 20 are **assumed**; sand in a flume held 260 (Huettel et al. 1998) |
| It rusts on the way up | half in 3.2 minutes at pH 8 and 6.7 mg/L of oxygen, 60 times slower for each unit of pH less | [sea water][rust] |
| Part that reaches the open water | 1% | flume: 3 to 7 µmol/m²/day, where this model gives some 500 off (Huettel et al. 1998) |
| Iron that mats need (µmol per mol C) | 8 on ammonium, 38 when they fix all their nitrogen | *Trichodesmium* (Kustka et al. 2003), taken over |
| Iron from the waste under a mat | 54 µmol per mol C (fish feed) of what rots there at night, where the still layer lets through less oxygen than the 3.3 mmol/m² an hour that a mat uses | mats without any oxygen at night (Brocke et al.); that waste then gives up iron and phosphate: [Wood et al. 2015][wood], in rivers |
| Carbon they leak | 40% of photosynthesis | 1.4 mmol C/m² per hour by day and 3.5 by night, against 8.8 of oxygen made by day and 3.3 used by night ([Brocke et al. 2015, on carbon][brodoc]). It feeds the bacteria that use up oxygen and nitrate in the sand |
| Eaten and broken up by small animals in the sand | 10% a day at a full stock, only from bare sand | chlorophyll fell to a quarter in two weeks (Fenchel 1998). Mats lose all oxygen at night, up to the surface (Brocke et al.), which keeps animals out |
| Grazed by fishes | 16% of what they go over | **assumed**; too little to stop a bloom |
| Slowed by living coralline | by up to 35.5%, turf too | *Ulva* grew 55% faster without it (Vermeij et al. 2011), taken over |
| New spores where coralline lives | none under a full cover, for turf and mats | hardly any *Ulva* spores settled next to it (same). Mats and turf that are already there spread over the crust, only slower |

The iron is worked out once a day as a steady flow (`reef-core/src/iron.rs`), not followed as a substance: the grains hold far more than the tank uses. Waste out in the open gives no iron, as mats in the sea had that too. Growth measured on mats includes their creeping, so creeping is not added on top.

Trials (2026-12-29). In a 120 cm Berlin tank, mats that started on 5% of rock and sand fell to 2.8 and 3.4% in 8 days. In a tank with 12 cm of sand and a plenum, nitrate ran out around day 225 and the oxygen under the sand 30 days later. The iron leaving the sand rose from 12 to 200 µmol a day, and mats began to spread on the sand. With water and sand chemistry held still from there, they went from 4 to 13% of the sand in 72 days, and to 1% when the iron was left out. Not matched yet: topping up nitrate for a week does not shrink a full bloom faster.

In those trials living crust also closed 30% of the ground to turf and mats, on top of slowing them, and mats on the rock stayed near 2%. The paper gives no reason for that: its *Ulva* floated free, so slower growth is the whole effect. That is gone now. From 5% of rock and sand and with water and sand chemistry held still for 36 days, mats in the deep sand tank grow to 6.4% of the rock and 10.5% of the sand, and fall to 3.6 and 2.5% when the iron is left out. In the Berlin tank they fall to 1.4 and 2.3%. Turf gains as well, from 6 to 21% of the rock in the deep sand tank.

Growth lives on photosynthesis, so both follow the same light. The numbers are chosen to lie within what was measured on relatives, which is where they are fully supplied, not at half speed:

- **Turf:** growth of *Ulva lactuca* is saturated at 55 µmol/m²/s, and eight small green algae grew best at 18 to 175 ([Taylor et al. 2001][taylor], who quote Sand-Jensen 1988 for *Ulva*). No light curve of a reef turf could be opened (Carpenter 1985 would have some).
- **Cyanobacteria:** photosynthesis of *Phormidium corallyticum*, from sick corals, is full from 28 µmol/m²/s ([Richardson & Kuta 2003][rich]). *Lyngbya majuscula* grew fastest at 20 and 45, and little at 110 and more ([Franco et al.][franco]). The model has no such harm from strong light.
- **Diatoms:** nothing was looked for.

## Hair algae

Filaments that grow tall while the water is rich, on lit rock, sand and glass. The turf above only covers a surface; these have a mass per area, take carbon, nitrogen and phosphorus from the water, and give all of it back. They shade themselves and what is below them.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Growth over day and night, well fed, before they shade each other | about 33% per day | *Ulva* gained 3 to 43% per day in bays, more with nutrients ([Teichberg et al., table 2][teich]); *Ulva* and *Hypnea* up to 16% in Hawaii ([bloom-forming algae][hawaii]) | relatives; set to match the pictures below |
| Production of a dense stand | at most about 15 g/m² dry a day | reef turf 5 to 20 g/m² a day ([Adey et al.][adey]) | measured on reefs |
| Nitrogen at half speed | 0.6 µmol/L of ammonium and nitrate | thin seaweeds 0.36 to 0.75 of ammonium, 0.13 to 1.45 of nitrate ([Pedersen & Borum 1997][pebo]); *Ulva fasciata* grows at its fullest from 0.5 to 0.8 ([Lapointe 1997][lapo], quoting Lapointe & Tenore 1981) | as turf. *Ulva* reached half speed at 12.2 in Hawaii ([bloom-forming algae][hawaii]), but of all nitrogen, organic included |
| Phosphate at half speed | 0.1 µmol/L | – | **assumed**: at 0.4 the filaments hardly grow in a young tank, against photographs of a real one |
| Light at half speed | 100 µmol/m²/s | – | **assumed** |
| Carbon to nitrogen to phosphorus | 550 : 30 : 1, and 34% carbon | 550 : 30 : 1 for seabed plants (Atkinson & Smith 1983) | measured; the carbon is assumed |
| Nutrients the water can bring | 2e-5 m/s | reef rubble in a strong current 1.6e-5 to 1.1e-4 m/s ([quoted here][rubb]) | relative |
| Burnt, dying, dying when starved | 4%, 2%, 4% per day | – | **assumed** |
| Carbon of dead filaments | a fifth stays solid, a fifth dissolves, three fifths are burnt on the spot | *Ulva* kept dark at 20 °C for 720 days: about 25% solid, 3% dissolved, most of the rest burnt ([nsr 2025][ulva]) | solid part follows from its phosphorus; dissolved part **assumed** higher, because it is what is released on the way |
| Spores that keep settling | as if 0.1 g/m² were always there | – | **assumed**, set with the pictures |
| Cut loose by snails | at least half of the filaments on the ground they graze, eaten or not | seven snails and a hermit crab cleared the tank below in weeks, far more than they could eat | **assumed** |
| Who eats them | snails, hermit crabs and tangs as fast as turf, urchins too; ceriths, which leave turf, at 0.75 of the ground they pass (**assumed**) | in the tank below, snails and hermit crabs "made quick work of it" | seen once |

The pictures are of one real Jaubert tank about 0.89 m high, started with a few live rocks on 12 September 2012: brown film on day 7, single threads of about 1 cm on day 12, a stand of about 3 cm on day 13, and thick fur of several centimetres on every lit shelf and on the sand on day 24. Heights are read off the pictures by eye.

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
- The needs of diatoms and the growth of turf rest on observation only; measured values would be welcome. The way iron takes from the sand to rocks is a single share of what leaves the sand.
- An overfed tank with hardly any current gets only a little more cyanobacteria in 40 days (2.7% against 2.0% with snails and a good current), because turf takes most of the ground. Hobbyists would expect more.
- Lime of mature crust and alkalinity: with 80% of the rock under crust from the start, the default tank falls to 5.5 dKH in 15 days, against 6.2 when mature crust took no lime (single runs). The crust slows itself down, from 3.2 to 1.2 mmol a day, as the saturation falls.
- Not modelled: the plant slowing the water, seasons, trimming, coralline on snail shells.

## References

- Read in December 2026: [Chisholm 2000][chis00], Limnol. Oceanogr. 45, 1476–1484, doi 10.4319/lo.2000.45.7.1476; [Chisholm 2003][chis03], Limnol. Oceanogr. 48, 1376–1387; [Schaffelke & Klumpp 1998a][sk], Mar. Ecol. Prog. Ser. 164, 199–211; [Haas et al. 2013][haas], PeerJ 1, e108; [Florabase][flora]; [Loffler 2019][loff], thesis, James Cook University, doi 10.25903/5d942f23045ff
- Read in December 2026 for the crusts: [Briggs & Carpenter 2019][briggs], Sci. Rep. 9; [Johnson & Carpenter 2018][john]; [Comeau et al. 2013][com], PLoS ONE
- Abstract: [Nguyen et al. 2020][nguy], J. Appl. Phycol. 32, 2583–2597; Schaffelke & Klumpp 1998b, [Mar. Ecol. Prog. Ser. 170, 95–105](https://int-res.com/abstracts/meps/v170/p95-105); [Kendrick & Walker 1995][kw], J. Exp. Mar. Biol. Ecol. 192, 273–288; [Boller & Carrington 2006][bol], J. Exp. Biol. 209, 1894–1903
- Tables or text read by a page reader in December 2026: [*Ulva* in bays][teich], [Hawaiian bloom algae][hawaii], [algal turf scrubbers][adey]. Not opened: Atkinson & Smith 1983, Limnol. Oceanogr. 28, 568–574
- Tables or text read by a page reader in December 2026, for the light of turf and cyanobacteria: [Taylor et al. 2001][taylor], Bot. Mar.; [Richardson & Kuta 2003][rich], FEMS Microbiol. Ecol. 43, 287–298; [Franco et al.][franco], Publiscience 4(1). Not opened: Carpenter 1985, Limnol. Oceanogr. 30, 784–793
- Not reread: [Ito 2023][ito], Kagoshima University

[taylor]: https://biomar.fciencias.unam.mx/Sobretiros/informacion2019/1LITERATURANUTRIENTESBAJOANALISIS/1CARPETASSINDATOS-130/Blooms-13/2001.%20Taylor%20etal.%20Preliminary%E2%80%A6algae%20culture%E2%80%A6%20nutrients%20etc.%20Bot.%20Mar.%202001.pdf
[rich]: https://academic.oup.com/femsec/article/43/3/287/479598
[franco]: https://publiscience.org/wp-content/uploads/2021/08/Effect-of-different-irradiance-levels-on-the-growth-of-Lyngbya-majuscula.pdf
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
[teich]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3627300/table/tbl2
[hawaii]: https://seaweedecologylab.ucsd.edu/wp-content/uploads/sites/439/2010/09/Responses-of-bloom-forming-and-non-bloom-forming-macroalgae-to-nutrient-enrichment-in-Hawaii-USA.pdf
[adey]: https://enst.umd.edu/sites/enst.umd.edu/files/files/documents/Research%26Extension/Algal-Turf-Scrubbing-Article.pdf
[rubb]: https://int-res.com/articles/meps_oa/m386p071.pdf
[ito]: https://ir.kagoshima-u.ac.jp/record/16505
[briggs]: https://doi.org/10.1038/s41598-019-40620-8
[john]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6083234
[com]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3574344
[nguy]: https://doi.org/10.1007/s10811-019-02019-w
[admi]: https://www.int-res.com/articles/meps/2/m002p035.pdf
[ulva]: https://academic.oup.com/nsr/article/12/8/nwaf273/8193708
[buer]: https://www.vliz.be/imisdocs/publications/ocrd/302236.pdf
[elme]: https://int-res.com/abstracts/meps/v281/p27-35
[garc]: https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4263673/
[molot]: https://www.ufz.de/export/data/2/100107_Molot%20et%20al%202014.pdf
[rust]: https://pmc.ncbi.nlm.nih.gov/articles/PMC8851691/
[brodoc]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4649756/
[wood]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4610676/
[mats]: https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2018.00018/full
[brock]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4420485/
[blom]: https://publish.csiro.au/mf/Fulltext/mf07065
[pebo]: https://www.int-res.com/articles/meps/161/m161p155.pdf
[pefo]: https://www.vliz.be/imisdocs/publications/156175.pdf
[lapo]: https://biomar.fciencias.unam.mx/Sobretiros/2019/Informacion%20algas/Algas/alfabetico/l/lapoint.%20ALGAL%20BLOOMS.pdf
