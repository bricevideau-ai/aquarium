# Leather corals: Sarcophyton, Lobophytum, Sinularia

Code: `reef-core/src/mat_coral.rs` (`SARCOPHYTON`, `LOBOPHYTUM`, `SINULARIA`, `TREE_SINULARIA`), `reef-procgen/src/leather.rs` (shape), `reef-core/src/obstruction.rs` (drag on the water) and `godot/` (drawing, strains).
How to read the tables: [README](README.md#how-to-read-these-pages).

A leather coral is one colony: a stalk under a crown that grows at its rim. Its size is counted in square centimetres of ground under the crown, and all rates are per area of that ground. **Only *Sarcophyton* has measured rates per area. *Lobophytum* shares most of them, and *Sinularia* some.** The *Sinularia* that grows as a small tree is sold without the name of a species. It has the rates of *S. flexibilis* and only its own shape.

## What has a source

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| *Sarcophyton*, widening | 1.17 cm a year at best, at any size | 1.13 cm a year in tanks, 1.0 on the Great Barrier Reef ([*S. glaucum* culture, 2020][cult]); radius of *Sarcophyton* and *Sinularia* about 0.5 cm a year ([Fabricius 1995][fabr]) | this species |
| *Sarcophyton*, photosynthesis at 29 °C and 192 µmol/m²/s | 9.9 µmol O2/m²/s | 21.9 µmol O2/g chlorophyll/s, with 450 mg of it on a m² ([ScienceAsia 2023][scia]) | this genus, colonies from tanks |
| *Sarcophyton*, respiration at 29 °C | 3.0 µmol O2/m²/s | 6.8 µmol O2/g chlorophyll/s (same) | this genus |
| *Sarcophyton*, light it lives best in | 50 to 155 µmol/m²/s where photosynthesis fills up, following the light it gets | half of it at 82, best at 299 in tank colonies and 353 on the reef (same) | this genus; the limits are assumed |
| Photosynthesis over respiration in a day | about 2.5 in *Sarcophyton*, 1.7 in *Lobophytum* | 1.4 to 2.7 in octocorals, below 1 in *L. roxasi* ([1991][mfr]) | relatives |
| *Sinularia flexibilis*, light | 50 to 110 µmol/m²/s, in the same sense | saturates between 100 and 200 ([Khalesi et al. 2011][khal]); grows best at 100, well up to 400 ([Khalesi et al. 2009][khal2]) | this species |
| *Sinularia flexibilis*, what its algae give | about 1.2 times what it breathes in a day | 111 to 127% of it (Khalesi et al. 2011) | this species |
| Carbon in the flesh | 22 mg per g of living colony | 15 to 30 mg in octocorals ([Biomass, metabolic rates and feeding… 1991][mfr]) | relatives |
| Needles | 70% of the dry mass | 26 to 33% of the dry mass is organic (*S. glaucum* culture, 2020) | this species |
| Splitting of *Sinularia* | 0.035 times a year | 0.035 a year, and 1.4% of colonies die in a year (Fabricius 1995) | this genus |
| Heat | the algae suffer above 31 °C | those of *S. ehrenbergi* begin to die within 12 h at 32 °C, not at 30 ([PLoS ONE 2013][heat]) | relative |
| Current, *Sinularia* | does best at 7 to 18 cm/s | grows best at 11 cm/s and draws in above ([Khalesi et al.][flow]) | this species; the width of the range is assumed |
| Current, *Sarcophyton* | does best at 4 to 15 cm/s | grew a little faster at 5 than at 15 cm/s (*S. glaucum* culture, 2020); "moderate" ([guide][toad]) | this species |
| Size and folds | stalks 20 to 50 mm, folds from 4 up, polyps on the cap 2 mm apart | stalks 15 to 60 mm, one to seven or more folds 25 to 70 mm high, large polyps 0.8 to 1.6 mm apart at the rim and 1.5 to 4.8 mm in the middle ([Verseveldt & Benayahu 1978][vers]) | several species, preserved |
| Two kinds of polyps in *Sarcophyton* and *Lobophytum* | between the polyps that open stand small dots, polyps that never do | sometimes more than 20 small polyps between two large ones in a *Sarcophyton* ([Benayahu & van Ofwegen][bena]); "polyps dimorphic" ([genus *Sarcophyton*][imrc]) | this genus |
| Height of *Lobophytum pauciflorum* | 4 to 5 cm | 45 mm ([Coral Trait Database][ctd]) | this species |
| Hiding at night, and for days under a waxy film | shut 5 days every 50 (*Sinularia* 3 every 60) | "several days", now and then (guide); draws in at night ([Fishkeeper][fish]) | hobby; the numbers are assumed |

## What is assumed

| What | Sarcophyton | Lobophytum | Sinularia |
| --- | --- | --- | --- |
| Photosynthesis at most (µmol O2/m²/s) | 12.7, from the measurement | 10.5 | 7.4, from what its algae give |
| Respiration at 25 °C (µmol O2/m²/s) | 2.3, from the measurement | 2.9 | 2.9 |
| Living tissue under each cm² (g) | 0.9 | 1.4 | 1.1 |
| Widens at best by (cm a year) | 1.2, measured | 1.2, as *Sarcophyton* | 2.8 to 3.1: keepers call it a fast grower |
| Leaves a piece or a bud at its foot (times a year) | 0.5 | 0.1 | splits, see above |
| Bleaches in light above (µmol/m²/s) | 450 | 450 | 500 |
| Current that halves growth (cm/s) | 35 | 40 | 35 |

For all of them: C:N 8 and C:P 160, uptake of nutrients and organic carbon four times that of the thin mat corals per area, particles as on 3 L of water a second and m², no growth of needles below 0.5 meq/L of alkalinity and full growth from 2.5, suffering from cold below 20 °C. Shapes, colours and polyps are set by eye after photographs and films of living corals. *Sinularia flexibilis* has long tapered fingers that bend slowly, each on its own; in a film of a gentle current their tips move by a tenth of their length within seconds. In *Sarcophyton*, polyps come out from the rim inwards within about half an hour, and a closed cap is paler, narrower and dotted with the closed polyps. In the viewer that goes 15 times as fast. All of them let water out as they shut and pump themselves full as they open. In the film a *Sarcophyton* becomes about 1.35 times as wide, and about 1.2 times without its polyps, whose length was only estimated. So a shut one is drawn at 80% of its open size. No measured change was found for any of them. The others are assumed: *Lobophytum* 76%, *Sinularia flexibilis* 62% and the tree-like one 68% of their open length, and less thinned than shortened. This is only drawn: light, water and animals meet the open size. A half open *Lobophytum* has open polyps among closed ones, which look like dots too.

Needles of flesh that a hungry colony draws in, or that rots, fall to the sand. They are not followed there, so that lime is lost to the tank.

## In the way of the water

A leather coral wider than a few centimetres turns the water, as [stony corals](water-light-heat.md#corals-in-the-way) do. Stalk, lobes and fingers are cylinders with the same published drag, and the cap is a plate. On a *Sarcophyton* cap stand 18 polyps per cm², 0.8 mm thick and 13 mm long, that count by half because they bend (assumed). The published drag is that of stiff cylinders, so limp fingers are given too much of it in a strong current. The polyps count the same when they are drawn in.

## Open doubts

- **Rates per area** for *Lobophytum* and *Sinularia flexibilis*. The mean growth of the *Sinularia* on the reef, 0.5 cm of radius a year, is that of low, spreading species; no width against time was found for *S. flexibilis*.
- **How much needles and flesh weigh** under a cm² of living crown.
- **How much sugar and mucus they leak.** What the algae make beyond breath and growth leaves as mucus, as with all corals here: two thirds dissolve in the water, the rest sinks onto the sand and feeds its small animals ([cycling.md](cycling.md)). Six stony corals of the Red Sea gave off 0.3 to 6.5 mg of solid carbon per m² of coral an hour ([Naumann et al. 2010](https://doi.org/10.1007/s00338-010-0612-7), abstract). Bacteria in the sand live on it, use up nitrate, and then make sulfide. No measured release was looked for.
- Not modelled: the toxins that leather corals give off and that harm stony corals nearby ("chemical warfare"), breaking of large caps in a storm, overgrowing neighbours, spawning, and being eaten by egg cowries and slugs.

## References

- Read in December 2026: [ScienceAsia 49, 266 (2023)][scia]; [culture of *S. glaucum*, Sci. Rep. 10 (2020)][cult]; [Verseveldt & Benayahu 1978][vers], Zool. Meded. 53; [heat and *S. ehrenbergi*, 2013][heat]; [Coral Trait Database][ctd]; [Benayahu & van Ofwegen 2009][bena], Zool. Meded. 83; [Indo-Malayan reef corals][imrc]; the aquarium pages ([toadstool guide][toad], [Fishkeeper][fish])
- Abstract: [Fabricius 1995][fabr], Mar. Ecol. Prog. Ser. 126, 145–152; [Khalesi et al. 2011][khal] and [2009][khal2], Mar. Biotechnol.; [Mar. Freshw. Res. 42 (1991)][mfr]; [Khalesi et al.][flow] on the current

[cult]: https://link.springer.com/article/10.1038/s41598-020-77071-5
[fabr]: https://int-res.com/abstracts/meps/v126/p145-152
[scia]: https://www.scienceasia.org/2023.49.n2/scias49_266.pdf
[khal]: https://link.springer.com/article/10.1007/s10126-011-9373-8
[khal2]: https://link.springer.com/article/10.1007/s10126-008-9164-z
[mfr]: https://www.publish.csiro.au/mf/MF9910729
[heat]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3566138/
[vers]: https://repository.naturalis.nl/pub/318333/ZM1978053006.pdf
[bena]: https://repository.naturalis.nl/pub/315883/ZM83_0863-0876_Benayahu.pdf
[imrc]: https://indo-malayan-reef-corals.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=27739
[ctd]: https://coraltraits.org/species/2160
[flow]: https://agris.fao.org/search/en/records/6511ae7f58c30050e8a3d3f0
[toad]: https://www.bulkreefsupply.com/content/post/toadstool-leather-coral-care-guide
[fish]: https://www.fishkeeper.co.uk/fish/marine/soft-corals/toadstool-coral
