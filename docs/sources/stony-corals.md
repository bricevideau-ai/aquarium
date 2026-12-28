# Stony corals: Stylophora, Seriatopora, Montipora

Code: `reef-core/src/coral.rs` (life and growth), `coral_sheet.rs` (plates), `reef-procgen/src/stony.rs` (drawing), `godot/shaders/` (glow).
How to read the tables: [README](README.md#how-to-read-these-pages).

## *Stylophora pistillata*

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Calcification | 1.427 µmol CaCO3/cm²/h in the light, 0.549 in the dark | 23.7 µmol/cm²/day at 195 µmol/m²/s, 12 h of light, 25 °C ([Holcomb et al. 2014][holc]) | this species |
| Day against night | 2.6 times | 2.6 times ([Moya et al. 2006][moya]) | this species |
| Bicarbonate | half speed at 1.55 mmol/L, so doubling 2 mmol/L gives 28% more | 27% more at doubled bicarbonate, 30% less at pH 7.6 ([Marubini et al. 2008][maru]; the summary we could read does not give the percentages) | this species |
| Aragonite saturation | rises, then levels off | about 3 times faster from 98 to 390% saturation, then level ([Gattuso et al. 1998][gatt]) | this species |
| Photosynthesis, fastest gross | 1.40 µmol O2/cm²/h | 14.13 µg C/cm²/h at 150 µmol/m²/s, i.e. 1.18 µmol C ([Ezzat et al. 2015][ezza]). **But** [Houlbrèque et al. 2004][houl1] measured only 0.20 in starved and 0.57 in fed corals | this species, high end |
| Respiration | 0.45 µmol O2/cm²/h | 0.43 to 0.44 (Houlbrèque et al. 2004) | this species |
| Tissue | 1.0 mol C/m² (1.2 mg C/cm²) | 0.97 mg protein per cm² ([Tambutté et al. 2015][tamb]) | estimated from the protein; C:N 8.5 and C:P 200 assumed |
| Food | strains 10 mL/cm²/h, absorbs 70% | plankton 1.2 and dissolved nitrogen 1.55 ng N per polyp and hour ([Houlbrèque et al. 2004][houl2]). For live *Artemia*, the rates of [Saper et al. 2023][saper] work out at about 14 mL/cm²/h for *Acropora millepora* and 4 for *Pocillopora acuta* | set to match; absorbed share assumed. Fishes get at the food first, so corals live mostly on droppings and leftovers |
| Nutrient uptake | half-saturation 4, 3, 0.8 µmol/L for ammonium, nitrate, phosphate | – | assumed |
| Skeleton | 2.6 g/cm³, about 11% porous | 8.28 and 15.57% porous in shallow and deep colonies ([Kramer et al. 2022][kram]; its text is not consistent about which is which) | this species |
| Shape | tips fork, keep clear of each other, colony round | [Shaish & Rinkevich 2009][sh09], [Shaish et al. 2007][sh07], Rinkevich & Loya 1983 (not opened) | this species; angles and distances assumed |
| Tip growth | at most 45 mm/year | Colonies gained 22.7 to 34.9 mm of length in a year (Shaish & Rinkevich 2009). This is length added per colony, **not clearly a rate per tip** | high end, assumed |
| Polyps | 1.4 mm apart | calices 0.85 to 1.19 mm wide in shallow water (Kramer et al. 2022) | this species |
| Too warm, too cold | bleaches above 30 °C and below 20 °C, 8% per day and °C, recovers in about 20 days | – | assumed |

## Shade, all stony corals

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Breathing in the shade | down to half, with the light the tissue is used to | half as much at 35 m, in 8% of the light at 3 m, where photosynthesis still reaches 25% ([McCloskey & Muscatine 1984][mccl]) | *Stylophora* |
| Light behind other corals | the sky in 32 equal parts, each weakened by what stands in it | – | geometry; bodies in one part are taken as scattered at random |
| Light on a polyp with a tube | at the top of its open crown | – | geometry |
| Where the light comes from | only from the middle 57% of the sky, within 49° of the vertical, where refraction at the surface puts it | Snell's law: 1/1.33² = 56.5% | geometry; light scattered by water, glass and rock is left out |
| Branches as seen by the light | wider by 0.4 mm (*Seriatopora*), 0.7 mm (*Stylophora*) or 1.2 mm (*Acropora*) on each side, for polyps and their tubes | – | assumed, from the size of the polyps drawn |

## Shaded parts that die, branching corals

Under a dense canopy the inner and lower branches lose their flesh while the colony lives on. Each point of a branch keeps the share of it that is covered with flesh. Bare skeleton neither thickens nor buds, still shades what is below, and is drawn with algae and coralline crusts on it. The dead flesh rots in the tank.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| When a part is given up | when it makes less than 1.3 times what it burns in a day (LIGHT) | the commonest light inside colonies of branching corals is 50 µmol/m²/s, at 5 and at 18 m ([geometric plasticity][plas]) | **assumed**; the threshold is near the light in which living branches are still common |
| A colony in the shade as a whole | parts within 65% of the mean are kept, and the whole goes hungry | – | assumed |
| How fast | gone in 30 days in complete darkness, slower in dim light | *Pocillopora acuta* lost tissue within 10 days at 0 to 0.1 mol/m²/day, *Acropora millepora* none in 30 days in the dark ([Bessell-Browne et al. 2017][bess]) | assumed, between the two |
| Growing back | in 60 days, from a living edge, once the part makes 20% more than it must | – | assumed |
| Help from the rest of the colony | all around a branch, and along it over 1 cm; nothing from further away | the underside of branches in the light stays alive, while stems far below a canopy die (seen in aquariums); in *Stylophora* nothing was seen to move from base to tips in 29 h ([1984][fibr], abstract); in *Favia* products move 10 cm towards wounds ([1997][favi], abstract) | the distance is assumed |

One check: on the largest *Acropora* in photographs of a real tank, about 14 cm high, the lowest 35 to 45% of the front is bare stems (by eye). The copy of it is bare over the lowest 20 to 25%. Its branches are thinner, so its canopy lets more light through. Plates, tubes and domes keep all their flesh in the model.

## *Seriatopora hystrix*

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Photosynthesis | 1.09 µmol O2/cm²/h at most, 0.93 at 180 µmol/m²/s | 29.64 µg O2/cm²/h (0.93 µmol) at 180 µmol/m²/s ([Noonan & Fabricius 2016][noon]) | this species |
| Respiration | 0.30 µmol O2/cm²/h | 9.65 µg O2 (0.30 µmol), same | this species |
| Calcification | 1.20 light, 0.45 dark | – | **assumed**, about 15% below *Stylophora* |
| Tissue | 0.70 mol C/m² | – | assumed |
| Branches | tips 0.9 mm thick, 4 mm further back | 4 to 6 mm in a South China Sea colony, calices to 1 mm ([Li et al. 2025][li]) | tips set by eye |
| Rows of polyps | along the branch | [Naturalis coral guide](https://indo-malayan-reef-corals.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=27712) (not reread) | this species |
| Too warm | above 29.5 °C | – | assumed, half a degree below *Stylophora* |
| Tip growth | at most 60 mm/year | – | assumed |

## *Montipora capricornis*

**No rates were found for this species.** They are assumed to be a little below those of *Stylophora*: photosynthesis 1.30, respiration 0.40, calcification 1.30 and 0.50 µmol/cm²/h.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Shape | one sheet winding up | tiers, whorls or spirals ([CORAL Magazine 2018](https://coralmagazine.com/2018/09/07/hats-off-to-monti-caps), not reread) | hobby |
| Plate | 1.8 mm at the rim, about 4 mm further in | wild ones to 8 to 10 mm ([Reef Builders 2019](https://reefbuilders.com/2019/06/20/montipora-capricornis-australia), not reread) | by eye, as in tanks |
| Polyps | on the upper face only, about 0.7 mm | one-faced plates with corallites of 0.3 to 0.7 mm in related species ([AIMS](https://www.aims.gov.au/sites/default/files/New%20species%20described%20in%20Corals%20of%20the%20World.pdf), not reread) | relatives |
| Skeleton | 1.8 g/cm³ | – | assumed |
| Living surface of the underside | 30% of the top | – | assumed |

The current each of them likes has [its own page](current-and-corals.md).

## Glow under UV (picture only)

| What | In the picture | Published |
| --- | --- | --- |
| Green protein of *Stylophora* | 510 to 516 nm | 516 nm ([Eyal et al. 2015][eyal]); 510 to 515 nm ([Marchioro et al. 2024][marc]) |
| Cyan protein, ends of the tentacles | 490 to 501 nm | the same (Marchioro et al. 2024) |
| *Seriatopora* | cyan | 484 to 487 nm in adults ([Roth et al. 2013][roth]) |
| Chlorophyll | about 680 nm | the same (Eyal et al.), 679 nm (Marchioro et al.) |
| Phycoerythrin of coralline algae | 578 nm | no source opened |

Brightness and colour forms are chosen by eye.

## Open doubts

- Photosynthesis of *Stylophora*: published values differ by a factor of six; the model sits at the top.
- Tip growth: is there a measured rate per branch?
- Any measured rate for *Montipora capricornis*, and calcification or branch growth of *Seriatopora hystrix*.
- Not modelled: sharing of food over more than 1 cm, or between a branch and those that grow out of it, too much light, light and flow shaping the colony, spawning, breakage, stinging, anything that eats coral.

## References

- Read in December 2026: [Holcomb et al. 2014][holc], PeerJ 2, e375; [Moya et al. 2006][moya], J. Exp. Biol. 209, 3413–3419; [Gattuso et al. 1998][gatt], Glob. Planet. Change 18, 37–46; [Ezzat et al. 2015][ezza], Proc. R. Soc. B 282, 20150610; [Houlbrèque et al. 2004][houl1], J. Exp. Biol. 207, 1461; [Houlbrèque et al. 2004][houl2], Mar. Ecol. Prog. Ser. 282, 151–160; [Tambutté et al. 2015][tamb], Nat. Commun. 6, 7368; [Kramer et al. 2022][kram], Commun. Biol. 5, 861; [Shaish & Rinkevich 2009][sh09], PLoS ONE; [Shaish et al. 2007][sh07], PLoS ONE 2, e644; [Noonan & Fabricius 2016][noon], ICES J. Mar. Sci. 73, 715–726; [Li et al. 2025][li], Front. Mar. Sci. 12, 1548482; [Roth et al. 2013][roth], PLoS ONE; [Eyal et al. 2015][eyal], PLoS ONE 10, e0128697; [Marchioro et al. 2024][marc], Front. Mar. Sci. 11, 1483206
- Abstract: [McCloskey & Muscatine 1984][mccl], Production and respiration in the Red Sea coral *Stylophora pistillata* as a function of depth
- Abstract: [Marubini et al. 2008][maru], Coral Reefs 27, 491–499
- Abstracts, or read through a summary: [Implications of geometric plasticity for maximizing photosynthesis in branching corals][plas]; [Bessell-Browne et al. 2017][bess], Sci. Rep. 7; [coral illumination through an optic glass fiber][fibr], Mar. Biol. 80, 7–15 (1984); [oriented intra-colonial transport of ¹⁴C][favi], Mar. Ecol. Prog. Ser. 161, 117–122 (1997)
- Not opened: Rinkevich & Loya 1983

[mccl]: https://scilit.com/publications/11bfd5eec4347bfb4368cff76003d23a
[holc]: https://peerj.com/articles/375
[moya]: https://doi.org/10.1242/jeb.02382
[maru]: https://doi.org/10.1007/s00338-008-0375-6
[gatt]: https://doi.org/10.1016/S0921-8181(98)00035-6
[ezza]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4528508
[houl1]: https://cob.silverchair.com/jeb/article/207/9/1461/15226/Interactions-between-zooplankton-feeding
[houl2]: https://int-res.com/abstracts/meps/v282/p151-160
[tamb]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4490415
[kram]: https://pmc.ncbi.nlm.nih.gov/articles/PMC9402581/
[sh09]: https://pmc.ncbi.nlm.nih.gov/articles/PMC2605567
[sh07]: https://pmc.ncbi.nlm.nih.gov/articles/PMC1924915
[noon]: https://doi.org/10.1093/icesjms/fsv127
[li]: https://www.frontiersin.org/articles/10.3389/fmars.2025.1548482/full
[roth]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3609816
[eyal]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4479885
[marc]: https://www.frontiersin.org/articles/10.3389/fmars.2024.1483206/full
[plas]: https://agris.fao.org/search/en/records/65dee7630f3e94b9e5d29da2
[bess]: https://link.springer.com/10.1038/s41598-017-11783-z
[fibr]: https://cris.haifa.ac.il/en/publications/coral-illumination-through-an-optic-glass-fiber-incorporation-of-/
[favi]: https://cris.haifa.ac.il/en/publications/oriented-intra-colonial-transport-of-sup14supc-labeled-materials-/
[saper]: https://link.springer.com/article/10.1007/s00338-023-02397-1
