# Current: what each coral likes

Code: `reef-core/src/current.rs` (the response), and `current` in the `Traits` of each species in `coral.rs` and `mat_coral.rs`.
How to read the tables: [README](README.md#how-to-read-these-pages).

Still water leaves a stagnant layer on the tissue, which slows the exchange of oxygen, carbon dioxide and nutrients. A harsh current bends the polyps until they stay shut. Each species has three numbers: its growth in still water, the range it does best in, and the speed that halves its growth.

**Which speed is meant.** Published speeds are those of the free water in front of the coral. The model takes the speed 2.5 cm off the polyps: mean flow, turbulence and wave box together.

## The numbers

| Species | Growth in still water | Does best at (cm/s) | Halved at (cm/s) | Published | Basis |
| --- | --- | --- | --- | --- | --- |
| *Stylophora* | 67% | 10 to 30 | 50 | bleached colonies recover fast at 20 cm/s and hardly at 3 or less ([Nakamura et al. 2003][naka]); growth of *Pocillopora acuta* below | relative; the range follows both |
| *Seriatopora* | 67% | 8 to 25 | 45 | reefs it was taken from: 10.3 on average, 56.6 at most ([Li et al. 2025][li]); "moderate to high" in tanks ([guide][birds]) | relative, hobby |
| *Montipora* | 40% | 15 to 35 | 50 | growth of *M. capitata* below; "don't worry about having too much flow" ([CORAL Magazine 2018][caps]) | relative, hobby |
| *Acropora*, all four | 67% | 12 to 35 | 55 | lime and metabolism of *A. formosa* in still water ([Dennison & Barnes 1988][denn]); "strong, random, and variable", but no constant jet ([guide][acro]) | still water: this species; the rest hobby, speeds assumed |
| *Caulastrea* | 65% | 4 to 15 | 30 | "low to moderate" ([guide][gens]), "moderate" ([guide][fish]) | hobby; speeds assumed |
| Torch, hammer, frogspawn, wall hammer | 58% | 6 to 25 | 40 | growth of *Galaxea*, of the same family, below; "moderate to high", changing ([Reef Builders 2024][rb24]) | relative; the strong end is hobby, its speed assumed |
| *Lobophyllia* | 70% | 3 to 12 | 28 | "low to moderate"; a strong one presses its flesh onto the skeleton ([guide][tida]) | hobby; speeds assumed |
| *Goniopora* | 65% | 4 to 15 | 30 | "low to moderate, random" ([guide][allc]) | hobby; speeds assumed |
| *Favites* | 62% | 6 to 20 | 38 | "moderate" ([guide][favr]) | hobby; speeds assumed |
| *Xenia* | 100% | 2 to 15 | 30 | no effect of the current on growth or beat ([Hill et al. 2023][hill], given as 200 to 650 L/h, not as a speed); pulses less or stops in a strong one ([Capman][capm]) | this species; the strong end is hobby, its speed assumed |
| *Briareum* | 65% | 6 to 20 | 35 | moderate to strong ([ORA][ora]), 2 to 3 on a scale to 4 ([Goemans][goem]), but too much makes it draw in ([Aquariadise][gsp]) | hobby; speeds assumed |
| *Zoanthus* | 75% | 5 to 20 | 40 | "moderate, steady", shut in too much ([guide][zoa]); *Z. sociatus* lives in strong waves ([Rabelo et al. 2015][rabe]) | hobby; speeds assumed |
| *Discosoma* | 100% | 1 to 6 | 15 | opens largest in slow water ([Advanced Aquarist 2002][adva]); lifts off the rock when it is too strong ([Fragbox][frag]) | hobby; speeds assumed |
| *Rhodactis* | 80% | 4 to 15 | 30 | wants much stronger water motion than most *Discosoma* (Advanced Aquarist 2002) | hobby; speeds assumed |
| *Ricordea* | 80% | 3 to 10 | 25 | "moderate currents" (same) | hobby; speeds assumed |
| *Sarcophyton* | 65% | 4 to 15 | 35 | young ones grew a little faster at 5 than at 15 cm/s ([Sci. Rep. 2020][sarc]); "moderate" in tanks | this species; both ends assumed |
| *Lobophytum* | 60% | 6 to 20 | 40 | keepers give it more than *Sarcophyton* | hobby; speeds assumed |
| *Sinularia* | 60% | 7 to 18 | 35 | grows best at 11 and draws in above ([Khalesi et al.][khal]) | this species; the width assumed |

Growth against measured speed was found only for *Sarcophyton glaucum* and *Sinularia flexibilis*. Leather corals stand clear of the rock: theirs is the speed above the crown.

## How growth follows the current

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Too calm, shape | rises with the root of the speed up to the range | – | theory of a laminar layer |
| *Pocillopora acuta* at 0.7, 12, over 50 cm/s | 76, 100, 46% of its best (as *Stylophora*) | 75, 100, 49% ([Lentz et al. 2024][lent]) | relative of *Stylophora* and *Seriatopora* |
| *Montipora capitata*, same speeds | 53, 93, 45% (as *M. capricornis*) | 48, 85, 49%, and its best at about 47 cm/s (same) | relative |
| *Galaxea fascicularis* at 1.2 cm/s | 78% (as *Stylophora*) | 0.0094 a day against 0.0119 at 9 and 17.5 cm/s ([Schutter et al. 2010][schu]) | another stony coral |
| Photosynthesis and respiration in still water | both 25% lower in *Stylophora* | both about 25% lower unstirred in *Acropora formosa* ([Dennison & Barnes 1988][denn]) | another stony coral |
| Lime in still water | 33% less in *Stylophora*, day and night | about 60% less in the dark, about 25% in the light (same) | simplified to one number |
| Too strong, shape | falls off above the range | *Sinularia flexibilis* grows best at 11 cm/s and draws in above ([Khalesi et al.][khal]) | shape assumed |
| Photosynthesis with polyps shut | half goes on | net photosynthesis of *Galaxea* 30% lower at 25 than at 10 cm/s (Schutter et al. 2010) | assumed |

The highest speed of Lentz et al. is uncertain: their table gives 36 cm/s for the strongest pumping, their text up to 51.5. We use the text. The second strongest, where *Montipora capitata* grew best, is 47 cm/s in the table; the model already gives it 61% there.

A coral put in without choosing a spot, a new head and a loose piece all go where the current suits the species, weighed against light and room.

## Open doubts

- Every speed marked assumed. A measured range for any of the soft corals or mushrooms would help most.
- Stony corals slow the water for themselves and for each other ([how](water-light-heat.md#corals-in-the-way)). The published growth was measured on small colonies, so a large one, calm inside, grows more slowly than they did.
- Not modelled: thin soft corals slowing the water, branches growing thicker or denser in strong water, waste settling on them in calm water, a mushroom drifting off, faster recovery from bleaching in a current.

## References

- Read in December 2026: [Sci. Rep. 10 (2020)][sarc]; [Lentz et al. 2024][lent], Discov. Oceans 1, 31; [Li et al. 2025][li], Front. Mar. Sci. 12, 1548482; [Hill et al. 2023][hill], Ecol. Evol.; [Rabelo et al. 2015][rabe]; [Schutter et al. 2010][schu], Coral Reefs; the aquarium pages
- Abstract: [Nakamura et al. 2003][naka], Mar. Ecol. Prog. Ser. 256, 287–291; [Dennison & Barnes 1988][denn], J. Exp. Mar. Biol. Ecol. 115, 67–77; [Khalesi et al.][khal]

[naka]: https://int-res.com/abstracts/meps/v256/p287-291
[li]: https://www.frontiersin.org/articles/10.3389/fmars.2025.1548482/full
[birds]: https://www.bulkreefsupply.com/content/post/birdsnest-coral-care-guide
[caps]: https://coralmagazine.com/2018/09/07/hats-off-to-monti-caps
[hill]: https://pmc.ncbi.nlm.nih.gov/articles/PMC10472534/
[acro]: https://www.queencitycorals.com/acropora-coral-care-guide/
[capm]: https://web.augsburg.edu/~capman/aquaria/SpeciesInfoFiles/soft_XeniaRedSea.html
[ora]: https://www.orafarm.com/product/green-star-polyps
[goem]: https://www.saltcorner.com/LMAM/ShowChapter.php?ChapterID=22
[gsp]: https://aquariadise.com/green-star-polyps/
[zoa]: https://www.bulkreefsupply.com/content/post/zoanthid-coral-care-guide
[rabe]: https://repositorio.ufc.br/bitstream/riufc/60051/1/2015_art_efrabelo.pdf
[adva]: https://www.advancedaquarist.com/2002/10/inverts
[frag]: https://fragbox.ca/?p=287608
[lent]: https://link.springer.com/article/10.1007/s44289-024-00034-5
[schu]: https://link.springer.com/article/10.1007/s00338-010-0617-2
[denn]: https://ian.umces.edu/publications/effect-of-water-motion-on-coral-photosynthesis-and-calcification/
[sarc]: https://link.springer.com/article/10.1038/s41598-020-77071-5
[gens]: https://gensou.sg/?p=32629
[fish]: https://www.fishlaboratory.com/?p=3142
[rb24]: https://reefbuilders.com/2024/04/10/the-past-present-and-future-of-torch-corals-euphyllia-glabrescens
[tida]: https://www.tidalgardens.com/blog/lobophyllia-coral-care/
[allc]: https://allcorals.com/guides/goniopora
[khal]: https://agris.fao.org/search/en/records/6511ae7f58c30050e8a3d3f0
[favr]: https://reeflings.com/species/favites-pentagona
