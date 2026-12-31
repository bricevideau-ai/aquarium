# Starting a tank: bacteria, die-off, ammonia

Code: `reef-kernels/src/chem.rs` (growth of the bacteria), `reef-core/src/percolation.rs` (seeding of dry sand), `reef-core/src/config.rs` (`StartConfig`), `reef-core/src/matter.rs` (harm by ammonia), `reef-core/src/ecology.rs` (die-off, small animals of the sand).

The usual tank of this simulation starts settled: live sand and cured rock. `reef-cli run --fresh`, or *Dry sand, fresh live rock* in the viewer, starts one from scratch: dead sand, and good live rock on which a little died on the way. Bacteria and small animals reach the sand from the rock. Nothing is scripted. The rise and fall of ammonia, then of nitrite, and the algae after them follow from the growth rates below.

## How fast bacteria multiply

Nitrifiers are the slow ones: they need most of a day to a few days to double. Those that live without oxygen on nitrate are ordinary decomposers, and double within hours when they have nitrate, organic food and no oxygen. That they appear last in a new tank is due to the missing nitrate and to the oxygen, not to slow growth.

Each group is a share, from 0 to 1, of what the surfaces hold in a mature tank. It grows by Monod's law on what it lives on, up to that limit, and shrinks when it starves.

| What, per day at 25.5 °C | In the model | Published | Basis |
| --- | --- | --- | --- |
| Decomposers with oxygen, at most | 5.9 | 4 at 20 °C ([ASM1 table][asm1]); 7.1 at 20 °C ([after Wiesmann][wies]) | measured in sewage, raised to our temperature |
| Ammonia oxidizers | 0.60 | *Nitrosomonas* 0.54 at 24 °C ([Blackburne et al. 2007][blac]); 0.5 to 0.77 at 20 °C ([ASM1][asm1], [Wiesmann][wies]); the marine archaeon *Nitrosopumilus* 0.65, doubling in 26 h ([Martens-Habbena et al. 2009][mart]) | measured |
| Nitrite oxidizers | 0.35 | marine *Nitrospira*: 0.28 alone, 0.41 with organic food, 28 to 30 °C ([dissertation, Hamburg][hamb]). *Nitrobacter* 0.67 ([Blackburne][blac]), 1.08 in sewage ([Wiesmann][wies]); *Nitrospina* about 0.7 ([PMC7005884][spin]) | measured; the marine one that lives in filters was chosen, the others are faster |
| Decomposers on nitrate, without oxygen | 0.8 of the rate with oxygen | 0.8 ([ASM1][asm1]); 2.6 against 7.1 ([Wiesmann][wies]) | measured in sewage |
| The same on sulfate | 0.05 of it | *Desulfovibrio* on lactate 0.38 to 0.46 per hour at 25 to 35 °C ([Okabe & Characklis 1992][okab]) | **assumed**: far slower, as food in sand is poorer than lactate |
| Loss: decomposers, nitrifiers, those without oxygen | 0.30, 0.05, 0.015 | 0.3 and 0.05 at 20 °C ([ASM1][asm1]); – for the last | measured, the last **assumed** |
| Share below which the rest goes dormant | 0.02 | – | assumed |
| Effect of temperature | doubles per 10 °C | – | assumed, as for all their reactions |

Many texts name *Nitrobacter* as the bacterium that eats nitrite. It is common in soil and sewage, but its group was not found in freshwater or seawater aquaria ([Hovanec & DeLong 1996][hova96], abstract), nor *Nitrobacter* itself in the filters of saltwater fish farms, where *Nitrospira* ruled ([Water 2022][ras]). The first marine *Nitrospira* came from the Gulf of Maine, where it was common in the cultures ([Ward 2008][ward], p. 206), but *Nitrobacter* was isolated from an atoll too (same book, p. 957). *Nitrospira* grows more slowly but does with far less nitrite ([Nowka et al. 2015][nowk]), and a tank holds little.

## Dry sand and fresh rock

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Dead matter on fresh rock | 3 g dry | – | **assumed**: rock from a shop that shipped it with care. It is a few percent of the life in the hollows of such rock, 340 g of organic carbon per m² of reef ([Scheffers][crypt]) |
| How fast it rots | 20% per day | jellyfish 23% per day at 22 °C ([Frost et al. 2012][jelly]); lamprey carcasses gave up their nitrogen within 3 weeks ([abstract][lamp]) | relative |
| Bacteria left on fresh rock | as on cured rock: nitrifiers at 0.5 and 0.4 of what it can hold | see the next row | assumed |
| Bacteria that settle from the water, per day, relative to a full stock | 5e-5 near the surface, a third of it 10 cm down | reef sand holds 3.1e9 per cm³ ([Schöttner et al. 2011][scho]) | **estimated** from about 1e6 per ml of water, 1.6 changes of the porewater a day, and a tenth of them caught; only the sand's number is measured |
| Small animals of the sand | grow 8.4% per day, 0.2% always drift in | the worm *Capitella* multiplies 1.8 times a week in sediment with 0.5% organic matter at 21 °C ([Ramskov & Forbes 2008][rams]) | growth measured in one worm, the rest assumed |
| What feeds them | waste on and in the sand, the algae on it, and the corals' mucus; they breathe the water they pump | – | assumed; no measurement of how much mucus the small animals of the sand eat was found |
| Corals' mucus that sinks onto the sand | 32% of the carbon they give off; the rest dissolves in the water | 56 to 80% dissolves at once ([Wild et al. 2004][wild], *Acropora*) | measured in one coral, taken for all; spread evenly over the open sand (assumed) |
| How fast it is used up there | 7% per hour | at least 7% per hour ([Wild et al. 2004][wild]) | measured. Counts as food by how much comes in a day, set against waste, which rots 6.6% a day |
| Ammonia that rock removes | 74 mg of N per m² a day from water with 0.8 mg/L, less where the water stands still | 0.141 mg/kg/h at 1 mg/L ([Chinese live rock][lrock]), which is 74 mg/m² a day for pieces of 300 g taken as spheres | **fitted**: nitrifiers work 5.5 times faster in rock than in sand. The still water on the rock lets through 2e-6 m/s on average here. Reef rubble in a strong current takes up 1.6e-5 to 1.1e-4 m/s (Thomas & Atkinson 1997, in [this paper][rubb]) |

Algae take up ammonium five times as readily as nitrate (**assumed**; that they prefer it is well known).

## Ammonia as a poison

Only `NH3` counts, about 5% of the ammonia at pH 8 (dissociation after Clegg & Whitfield 1995, checked with PyCO2SYS). An animal loses tissue at a rate that kills half of its kind in four days at the concentration below, and that goes with the square of it (assumed), so that a trace does nothing.

| Kills half, mg/L of NH3 | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fishes | 1.5 | 0.52 to 2.93 in five species, four days ([table][ammo]) | other species |
| Snails, shrimps, urchins, sea cucumbers | 1.0 | shrimps and small crustaceans 0.64 to 1.66 ([table][ammo], [grass shrimp][gras]), oyster 11.8 | shrimps measured; nothing found for grown snails, urchins and sea cucumbers |
| Branching and plating stony corals | 0.095 | *Acropora formosa* 0.095 in ten days (regrowth of tissue); larvae of *A. palmata* 0.055 to 0.074 in two ([Woodley, NOAA][wood]) | one species, taken as four days for all |
| *Goniopora* | 0.12 | at 33 °C, half of *Porites* die in two days at 1.26 times what kills half of *Acropora* ([2019][turb]) | relative, by that ratio |
| Euphyllias, brain corals and other large polyps | 0.165 | *Turbinaria* 1.74 times *Acropora*, same test; keepers call Euphyllias robust | **assumed**: that ratio, none of them was measured |
| Soft corals, mushrooms, *Zoanthus* | 0.34 | *Xenia umbellata* 0.28 mg/L of nitrogen in four days ([Bussanelo et al. 2024][xeni]) | one species, taken for all |

What ammonia takes from a coral comes off and rots at once, with its nitrogen; when it dies, the rest rots like a body, but faster: `exp(-(t / 2 days)^3)` is left after `t` at 21 °C (**assumed**; keepers see skeletons bare within hours or days). So a dying coral poisons its neighbours.

Single runs with a dead fish on the sand:

| Tank | Ammonia, mg/L of NH3 | Nitrite, mg/L | What dies |
| --- | --- | --- | --- |
| Replay of a real Jaubert tank, 312 L, four soft corals, a tang of 62 g | 0.08 on day 7 | 5.0 on day 13, 0.2 on day 20 | nothing |
| Garden tank, 215 L, full of stony corals, the same tang | 0.29 on day 6, 1.5 on day 7 | 3.8 on day 7 | stony corals on day 7, soft corals by day 9, fishes on day 10 |
| The same, a tang of 43 g (as much per litre as in the first) | 0.23 on day 7, 0.74 on day 8 | 4.1 on day 8 | stony corals on day 8, soft corals by day 10 |

The stony corals hold about twice as much nitrogen as the tang of 62 g. The first tank ran with every coral at 0.095 mg/L and dead tissue rotting 3% a day, but lost none.

Nitrite does no harm in the model. In seawater the chloride keeps it out of the gills: invertebrates die at 10 to 300 mg/L of nitrogen and fishes at 100 to 1000 ([review][nitr]), far above any new tank.

## Against measured start-ups

| Tank | Ammonia gone | Nitrite at its peak | Nitrite gone |
| --- | --- | --- | --- |
| Freshwater aquaria without added bacteria ([Hovanec et al. 1998][hova]) | day 12 | day 22 to 32 | day 26 to 38 |
| The model's bacteria alone, starting from 0.1% (`reef-kernels/tests/cycling.rs`) | day 19 | day 20 | day 36 |
| Seawater, natural start and with bought bacteria ([VLIZ][vliz]) | | | day 42, day 24 |
| Seawater, 13 to 15 °C ([biofilter][cold]) | day 118 | day 122 | day 158 |
| **The model's new tank**, 26 °C | below 0.3 mg/L on day 12, after a peak of 0.7 on day 4 | day 8, 0.6 mg/L | below 0.5 on day 11 |

Hobby guides give one to several weeks for such a tank. Film algae follow, 5% of the surfaces on day 13, and are gone a week after the snails come in. Turf reaches 7% in a month if nothing eats it, and stays near 1% with four *Trochus* and four ceriths from day 14. That is slower than on reefs, where turf covers bare coral plates within 50 days.

The same tank with snails, two firefish, four *Stylophora* and full feeding from the first day (`new_tank` example) has ammonia above 0.3 mg/L until day 19 and nitrite above 0.5 mg/L until day 29. Its corals lose a third of their reserves in the first ten days; snails and fishes come through.

Nitrification in reef sand is hardly measured. In the top 2 cm of coarse sand behind a reef crest it reached 70 µmol N/m² per hour, and a quarter of that four days later, stirred with 10 µmol/L of ammonium added ([Capone et al. 1992][capo]). In the simulated real tank of 2012 on day 215, fed 0.42 g a day, the same 2 cm would reach 165 under those conditions, 115 as they lie. So a fed tank's sand does two to seven times what this poor reef's sand did; nothing was changed for it.

## When dead sand comes alive

Hobby guides give up to three months until a new bed takes up nitrate. The food for that comes from the algae between the grains ([algae.md](algae.md)), and the oxygen that keeps sulfide away from the worms' pumping ([sand-bed.md](sand-bed.md)). Single runs of the default tank, with four *Trochus* and four ceriths on day 14, corals from day 21, two firefish on day 75, and food rising from 0.02 to 0.1 g a day:

| Sand | Nitrate at its peak | Nitrate on day 75, day 90 | Highest sulfide in the sand after day 15 | Worms on day 90, of a full stock |
| --- | --- | --- | --- | --- |
| Dead | 5.9 mg/L on day 40 | 0.7, 1.2 mg/L | 0.03 mg/L | 74% |
| Dead, without algae on the sand and pumping worms | still rising | 12, 13 mg/L | 0.003 mg/L | 27% |
| Live | 2.3 mg/L on day 21 | 0.5, 1.2 (day 88) mg/L | 0.01 mg/L | 92% |

After the two firefish arrive, nitrate in the first tank creeps up again, to 2.1 mg/L on day 105. Jaubert ([2007][jaub]) saw it go from 70 mg/L to almost none in about eight months, and gives the small life of the sand 12 months.

## Open doubts

- The growth rates come from sewage and cultures. We found no measurement in live rock or in reef sand.
- How much dies on the way sets the height of the ammonia peak, and is a guess.
- The rock is smooth below 1 cm in this simulation. The roughness of real rock gives bacteria more room and may speed up the cycle.
- Bought bacteria are not part of it. These tanks had no [skimmer or water changes](skimmer.md).
- Two flows of nitrogen are left out. Bacteria in turf, rock and sand take some from the air ([cyanobacteria](algae.md) do so in the model): at the rates measured in the Red Sea (per cm² and hour: turf 0.57, rubble 0.48, biogenic rock 0.098, sand 0.046, *Xenia* 0.014 and hard corals 0.005 nmol N2; [El-Khaled et al. 2021][elk21]) that would be 0.15 to 0.5 mmol N a day in a 400 L tank, 7 to 20% of what its food brings. A budget of a whole reef in the northern Red Sea, from the same kind of measurement, gives 0.16 to 0.92 mmol N a day per m² of reef seen from above, depending on the season ([Cardini et al. 2016][card]). Over the 0.58 m² floor of such a tank (119 × 49 cm) that is 0.09 to 0.54 mmol N a day, which agrees with our estimate. Part of it comes from microbial mats, 27 to 64% in spring, and the model's cyanobacteria already stand for those. We expect less in a tank with nitrate, which tends to suppress it: the first reef had at most 0.34 µmol/L of nitrate. The second had up to 1.25 µmol/L of nitrate, nitrite and ammonium together, and its spring level of 1.1 did not lower the uptake, but 1 mg/L of nitrate is 16 µmol/L. It may matter once a tank has none. Corals also turn nitrate into gas, at most 0.38 nmol N/cm² a day in three hard corals ([Tilstra et al. 2019][tils]), 2.2 and 2.4 on average over a year in *Stylophora* and *Acropora* and 10 in a sun coral (family Dendrophylliidae, species not determined), without added nitrate ([Hill et al. 2026][seas]), and about six times more in *Xenia* than in hard corals (El-Khaled et al. 2021): a square metre of stony coral would remove about 1% of what the food brings.

## References

Read, at least the part with the numbers, in December 2026: all that are linked, except those marked *abstract*. [Hovanec et al.][hova] was read as text and captions; the days come from there, not from the curves. Clegg & Whitfield 1995 and Thomas & Atkinson 1997 were not opened.

[asm1]: https://arxiv.org/pdf/2203.06243
[wies]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3165423
[blac]: https://webpages.uidaho.edu/ce432/Blackburne-WER-2007.pdf
[mart]: https://doi.org/10.1038/nature08465
[spin]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7005884
[hamb]: https://ediss.sub.uni-hamburg.de/bitstream/ediss/4446/1/Dissertation.pdf
[okab]: https://scholarworks.montana.edu/handle/1/13935
[crypt]: https://pure.uva.nl/ws/files/124669767/Chapter_2.pdf
[jelly]: https://people.clas.ufl.edu/azimmer/files/Publication-pdf/Frost2012_Pulse-perturbations-from-Jellyfish-decomposition.pdf
[lamp]: https://doi.org/10.1007/s10750-015-2302-5
[scho]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3207121
[rams]: https://core.ac.uk/download/188064439.pdf
[jaub]: http://www.jaubert-microcean.com/BEST_MICROCEAN_fr/MICROCEAN_files/Proceedings%20CHS%202007.pdf
[lrock]: https://castjournals.cast.org.cn/joweb/aos/EN/1251507880302690771
[rubb]: https://int-res.com/articles/meps_oa/m386p071.pdf
[ammo]: https://vtechworks.lib.vt.edu/server/api/core/bitstreams/bf5b5e05-628d-4e20-a0f0-46849bfdcf33/content
[gras]: https://vtechworks.lib.vt.edu/server/api/core/bitstreams/b64a817c-68f0-4ef9-a960-f8206b8f74b2/content
[turb]: https://www.e3s-conferences.org/articles/e3sconf/pdf/2019/19/e3sconf_cgeee2018_01002.pdf
[xeni]: https://periodicos.ufc.br/arquivosdecienciadomar/article/view/92219
[wood]: https://cdn.coastalscience.noaa.gov/sdi-f-and-ecp-program-review/19_KSB_5_Ammonia_Corals_Urchins_Woodley.pdf
[nitr]: https://www.globalseafood.org/?p=32150
[hova]: https://pmc.ncbi.nlm.nih.gov/articles/PMC124703
[vliz]: https://www.vliz.be/imisdocs/publications/ocrd/66117.pdf
[cold]: https://www.mdpi.com/2076-3417/15/17/9610
[wild]: https://www.nature.com/articles/nature02344
[elk21]: https://pmc.ncbi.nlm.nih.gov/articles/PMC8175748/
[tils]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6923481
[hova96]: https://pmc.ncbi.nlm.nih.gov/articles/PMC168074
[ras]: https://www.mdpi.com/2073-4441/14/17/2744/html
[nowk]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4277589
[ward]: https://hahana.soest.hawaii.edu/cmoreserver/summercourse/2012/documents/bronk_05-30-12/NITME_Nitrogen_in_the_Marine_Env._2008.pdf
[capo]: https://scispace.com/pdf/microbial-nitrogen-transformations-in-unconsolidated-coral-3ok1xxl5kt.pdf
[seas]: https://doi.org/10.1038/s42003-026-11026-w
[card]: https://doi.org/10.1007/s10021-016-9966-1
