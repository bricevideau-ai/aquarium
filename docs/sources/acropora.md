# Acropora: staghorn, tenuis, table, humilis

Four species for four ways of growing: the staghorn *Acropora muricata* (once *A. formosa*), the cushion *A. tenuis*, the table *A. hyacinthus* and the fingers of *A. humilis*. What aquarists sell under these names is often another species or a hybrid, and the names themselves are under revision ([a study of *A. tenuis*][brid]).

Code: `ACROPORA`, `STAGHORN`, `TENUIS`, `TABLE` and `HUMILIS` in `reef-core/src/coral.rs` (rates), `coral_axial.rs` (growth), `reef-procgen/src/stony.rs` (drawing).
How to read the tables: [README](README.md#how-to-read-these-pages). What they share with *Stylophora* (how lime follows aragonite and bicarbonate, food, uptake, bleaching) is in [stony-corals.md](stony-corals.md).

## Rates

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Lime in the light, all but *A. tenuis* | 0.87 µmol CaCO3/cm²/h | 87.3 ± 12.8 µg/cm²/h (0.87 µmol) at 175 µmol/m²/s and 25 °C in *A. hyacinthus* ([Venn et al. 2019][venn]) | *A. hyacinthus*; carried over to the staghorn and *A. humilis* |
| Lime in the dark, all but *A. tenuis* | 0.37 µmol CaCO3/cm²/h | night 0.43 of day in *A. tenuis* (below); *A. millepora* 0.13 µmol/cm²/h ([study][dicd]) | relative |
| Lime of *A. tenuis* | 0.45 in the light, 0.18 in the dark | 0.47 ± 0.14 and 0.20 ± 0.05 in summer, 0.42 ± 0.06 and 0.16 ± 0.06 in winter, at 351 to 394 µmol/m²/s ([Kurihara et al. 2018][kuri]) | this species, mean of the seasons |
| Photosynthesis, fastest gross | *A. tenuis* 1.32 µmol/cm²/h, the others 1.50 | 1.32 ± 0.26 µmol C/cm²/h in *A. tenuis* (same); 1.73 µmol O2/cm²/h in *A. millepora* at 150 µmol/m²/s ([study][dicd]) | this species; the others between the two |
| Respiration | *A. tenuis* 0.30, the others 0.35 µmol/cm²/h | 0.06 to 0.12 µmol C at night in *A. tenuis* (Kurihara et al. 2018); 0.49 as gross less net in *A. millepora* ([study][dicd]) | **sources differ at least fourfold**, we sit between them |
| Light it is used to | saturates at 80 to 350 µmol/m²/s | kept at 200 to 350 ([guide][quee]); 200 to 280 on an *Acropora* in a tank full of them ([DaniReef 2023][dani]) | hobby |
| Tissue | 0.80 mol C/m² | – | assumed |
| Too warm | above 29.5 °C | – | assumed: half a degree below *Stylophora*, as they bleach early |
| Density of new skeleton | 0.88 g/cm³ | 0.88 ± 0.01 in branch tips of *A. muricata*, everywhere on the Great Barrier Reef ([Anderson et al. 2017][ande]) | this species; the others assumed |
| Density further back | pores fill up, to 2.0 g/cm³ for the colony at most | – | assumed. Without it, lime laid down at the measured rate makes branches up to twice as thick in a year |

The surface is that of the branches. The walls of the small tubes on them are not counted.

## Growth

A branch of *Acropora* is led by one polyp, the axial one, at its tip. Side branches bud from the small polyps behind it. Limbs carry the colony outwards; branchlets stand up from them and end at a set length.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Staghorn, longest a tip grows | 96 mm a year | 47.8 mm in half a year at Lizard Island, 38.1 at Davies, 24.9 at Heron (Anderson et al. 2017) | this species, the fastest site |
| Table, rim | at most 46 mm a year; came to 45 in the test tank | 44 mm a year for tables (table S1 of a [reef model][reef], from Stimson 1985 and others) | this growth form |
| *A. tenuis*, tips | at most 35 mm a year; rim came to 29 | 30 mm a year for cushions (same) | this growth form |
| Staghorn, rim | came to 77 mm a year | 44 mm a year (same) | above it: our water is good and constant, and the tips grow at the pace of the fastest site |
| *A. humilis*, tips | at most 25 mm a year; rim came to 19 | area grew a third as fast as that of *A. hyacinthus* in a nursery ([study][nurs]) | set by eye below the others |
| Thickness of branches | staghorn 9, *A. tenuis* 5 to 6, table 6, *A. humilis* 12 mm | *A. humilis* 8 to 24 mm ([van der Meij & Visser 2011][humi]) | *A. humilis*: this species; the others by eye |
| Shape | how steep the limbs are, how far apart buds sit, how long branchlets get | arborescent, corymbose, tabular and digitate (all sources) | **by eye** |
| Colonies put in full-grown | branchlets bud from the outer 5 cm of every branch until no more fit, within the height and width the colony has reached | living area for a given width ([Chandler et al. 2024][chan]): ours have about 0.8 of it, and had 0.4 without this | the area is published, the 5 cm **by eye** |
| Table | one layer: a limb stops when another passes over or under it | – | assumed |

"Came to" is a colony of 3.5 cm in the default tank for 180 days, at 20 cm/s, 20 µmol/L nitrate and constant water.

The current they like is on [its own page](current-and-corals.md).

## How they look (picture only)

| What | In the picture | Published or seen | Basis |
| --- | --- | --- | --- |
| Polyp at the tip | tube 2.6, 2.4, 2.2 and 4.8 mm wide (in the order of the title) | 3.0 to 7.0 mm in *A. humilis* ([van der Meij & Visser 2011][humi]) | *A. humilis*: this species; the others by eye |
| Polyps on the side | tubes about 1.5 to 2 mm wide that lean towards the tip, with a longer outer lip | tube-shaped in *A. muricata*; lips that flare in *A. tenuis*; much smaller cups in *A. hyacinthus* ([1][wmur], [2][wten], [3][whya]) | shape: these species; size by eye |
| Colours | four forms each; tips and the rims of the tubes in a second colour | purple, red, green and blue pigments in colour forms of *A. millepora* ([Gittins et al. 2015][gitt]); photos of corals in tanks | by eye |
| Glow | green in the polyps, cyan on the tentacles, as in *Stylophora* | *A. millepora* also has a red one, 597 nm (same) | **the red one is not drawn** |

## What they do to a tank

The default tank after 120 days, without algae, urchins or dosing, with one of each (5 to 8 cm wide at the end, 290 cm² of flesh together) and without them:

| | With them | Without |
| --- | --- | --- |
| Alkalinity (dKH) | 5.3 | 6.5 |
| Nitrate (mg/L) | 0.4 | 11.6 |
| Rock under coralline crusts | 10% | 68% |
| Sulfide in the sand, at most (mg/L) | 0.61 | 0.001 |

The staghorn grew from 4.8 to 8.4 cm wide between days 30 and 120, the table from 5.2 to 7.3 cm. All four stayed in good condition. The nitrate probably goes the way it does with [large-polyp corals](large-polyp-corals.md#what-they-do-to-a-tank), as nitrogen gas from the sand; we did not trace it.

## Open doubts

- Colonies that grow in the tank bud only behind their tips. When they are old they stay thinner than the published area for their width; only those put in full-grown fill up.
- Respiration, above all, and lime in the dark. Any light curve for one of the four would help.
- Not modelled: too much light, branches that fuse, breakage (how staghorns spread), spawning, stinging, waves shaping the colony, loss of tissue when alkalinity swings.

## References

- Read in December 2026, in part: [Venn et al. 2019][venn], Sci. Rep. 9, 2201; [Kurihara et al. 2018][kuri], PeerJ 6, e5728; [Anderson et al. 2017][ande], Sci. Rep. 7, 2920; [PLoS ONE 2016, e0149598][dicd]; [PLoS ONE 2021, e0244961][nurs]; [van der Meij & Visser 2011][humi], Raffles Bull. Zool. 59, 9–17; [table S1 of ReefMod-GBR][reef]; [Gittins et al. 2015][gitt], Mol. Ecol.; the aquarium pages; Wikipedia for shapes ([1][wmur], [2][wten], [3][whya])
- Opened, but not the part with the measurements of the species: [Zool. J. Linn. Soc. 202, zlad062][brid]
- Not opened: Stimson 1985

[chan]: https://researchonline.jcu.edu.au/85059/1/Chandler%20et%20al.%202024%20Sci%20Rep.pdf
[venn]: https://link.springer.com/10.1038/s41598-018-38168-0
[kuri]: https://peerj.com/articles/5728/
[ande]: https://link.springer.com/10.1038/s41598-017-03085-1
[dicd]: https://journals.plos.org/plosone/article?id=10.1371%2Fjournal.pone.0149598
[nurs]: https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0244961
[reef]: https://www.biorxiv.org/content/biorxiv/early/2020/12/02/2020.12.01.406413/DC2/embed/media-2.pdf
[humi]: https://lkcnhm.nus.edu.sg/app/uploads/2017/06/59rbz009-017.pdf
[gitt]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4949654
[brid]: https://academic.oup.com/zoolinnean/article/202/1/zlad062/7232234
[quee]: https://www.queencitycorals.com/acropora-coral-care-guide/
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[wmur]: https://en.wikipedia.org/wiki/Acropora_muricata
[wten]: https://en.wikipedia.org/wiki/Acropora_tenuis
[whya]: https://en.wikipedia.org/wiki/Acropora_hyacinthus
