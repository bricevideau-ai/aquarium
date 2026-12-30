# Mat corals: Xenia, Briareum, Zoanthus

Code: `reef-core/src/mat_coral.rs` (life and growth, one `Traits` per species), `reef-procgen/src/polyp.rs` (shapes), `godot/shaders/xenia.gdshader` and its relatives.
How to read the tables: [README](README.md#how-to-read-these-pages). The mushrooms use the same code and have [their own page](mushroom-corals.md).

## *Xenia umbellata*

The best documented of the three.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Photosynthesis, gross | 87 mg O2/m²/h at most, 74 at 115 µmol/m²/s | 74 at about 100 µmol/m²/s, literature 22 to 140 ([Mezger et al. 2022][mezg]) | this species |
| Respiration | 36 mg O2/m²/h | 36, literature 11 to 60 (same) | this species |
| Organic carbon taken up | dissolved up to 2.2e-7 mol/m²/s, particles 9e-7 m/s of water cleared | 4.8 mg dissolved and 0.32 mg particulate C/m²/h ([Bednarz et al. 2012][bedn]; the page did not load when we checked) | this species; half-saturation assumed |
| Beat | 40 a minute at 26 °C, 56% fewer at 32 °C | 35 to 44, 56% fewer at 32 °C ([Vollstedt et al. 2020][voll]) | this species |
| Beat at pH 8.0, 7.8, 7.6 | 17, 26, 32% fewer | the same ([Tilstra et al. 2023][tils]) | this species |
| Beat when hungry | 54% at condition 0.6 | 21 instead of 39 without food; the current made no difference ([Hill et al. 2023][hill]) | this species; tie to condition assumed |
| At rest | photosynthesis 7.11 times lower, respiration 2.06 times | the same ([Kremien et al. 2013][krem]) | relative, *Heteroxenia fuscescens* |
| Tissue | C:N 9, 0.32 mol C/m² | C:N 9.0 (Tilstra et al. 2023) | C:N this species; amount and C:P assumed |
| Polyp surface | 1.15 cm² | derived from rates per polyp in [Kim et al. 2022][kim] and per area above | derived |
| Head | stalk 12 mm wide, 22 mm long; crown about 5 cm | stalks 1 to 2 cm, crowns of about 5 cm ([Nadir et al. 2023][nadi]) | this species |
| Polyp | body 11 mm, arms 6.5 mm | 4.5 to 5 mm and 3 to 4 mm in *X. konohana* ([Koido et al. 2022][koid]) | **longer than published**, drawn after living colonies |
| Shape of an open polyp | a cup: the arms leave the body almost flat and curve up; shut, a round ribbed bud | – | film of a living colony, sent by the owner of this project |
| Movement | closes in 28% of a beat, opens in 43%, then rests | Samson et al. 2019, J. Exp. Biol. 222 ([doi][sams]; we could not confirm the two percentages) | relative or same genus |
| Budding | 3.5% per day at best | healthy stands double in about a month ([Capman][capm]) | hobby |
| Too warm, too cold | above 30.5 °C, below 19 °C | held out to about 31 °C (Vollstedt et al. 2020) | cold limit assumed |
| Too dark to settle | 45 µmol/m²/s | – | assumed |

It takes no lime: the tiny needles in its flesh are left out.

## *Briareum violaceum*

**No growth, photosynthesis or calcification rate was found for this species.**

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Crust | purple throughout, packed with needles | magenta needles to 1 mm ([Samimi-Namin & van Ofwegen 2016][sami]) | this species |
| Side branches of the arms | too small to draw | "very small" (same) | this species |
| Arms, fully out | 15 mm long, 0.5 mm thick to the tip; red-brown at the root, green only towards the tip | – | film of a living colony, sent by the owner of this project: 20 to 30 times as long as wide; the length itself is assumed |
| Arms in the current | bend over within 3 mm in 5 cm/s; all their movement comes from the water, they have none of their own | – | set by eye after that film, where they turn by some 10 degrees within a few seconds and neighbours go together; its current is not known. Eddies finer than the live flow are drawn as half the current, not solved |
| Growth | 8% per day at best, a patch about 2.5 cm wider a month | about an inch a month ([Goemans][goem]) | hobby, read as the width of a patch |
| Low alkalinity | full speed at 3 meq/L, half at 1.5, none at 0.5 | slows below 3 meq/L (Goemans) | hobby; numbers below 3 assumed |
| Lime | 6.7e-5 mol per polyp, about 0.05 g/cm² of crust | – | assumed |
| Photosynthesis, respiration | 100, 22 mg O2/m²/h | – | assumed, to allow that growth |
| Tissue, nutrients | like *Xenia*, a third of its dissolved organic carbon | – | assumed |
| Closed at night | yes | [Zoo page](https://dwazoo.com/animal/green-star-polyps/) and keepers | hobby |
| Shedding | shut for 4 days every 60, then opens over 3 | keepers report [days of closure](https://www.nano-reef.com/forums/topic/143659-green-star-polyp-new-and-closed-up/); the owner of this project saw it too | hobby, timing assumed |
| Closes when touched | animals within 1.5 cm | – | seen in tanks, distance assumed |
| Too warm, too cold | 30.5 °C, 18 °C | – | assumed |

## *Zoanthus sansibaricus*

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Polyp | disc to 8 mm, column 7.5 mm, 52 tentacles | 3 to 12 mm wide, to 20 mm high, 40 to 58 tentacles ([Reimer & Hickman 2009][reim], not reread) | this species |
| Respiration | 10.5 mg O2/m²/h, 1.2% of its carbon a day | 0.6 to 3.0% a day in zoantharians and soft corals with algae ([Biomass, metabolic rates and feeding… 1991][mfr]) | relatives |
| Carbon per polyp | 4 mg | 9 mg in *Z. sociatus* (same) | **assumed**, less than half of the relative's |
| Photosynthesis | 88 mg O2/m²/h at most, light saturation from 150 µmol/m²/s | still rises at 360 µmol/m²/s in *Z. sociatus*, whose algae cover 48% of its respiration ([Steen & Muscatine 1984][steen], not reread) | assumed |
| Food | clears 2e-6 m/s of water | feeding can cover 10 to 100% of the need (the 1991 study) | assumed |
| Budding | 5.5% per day at best | doubling in one to two months in tanks | hobby |
| Spacing | 7.6 mm between discs | – | set by the drawn size; the hexagonal packing is not forced |
| Open at night | 85% | – | seen in tanks |
| Too warm, too cold | 30.5 °C, 15 °C | lives as far north as Kagoshima | assumed |

## Shared assumptions

- The ground under a foot, of stony corals too, gets no light: the coral covers it, and no snail can get there. Before (December 2026), hair algae grew on those spots alone, up to 18 g/m², in a tank with corals on a quarter of the rock.
- A crown shades another below it by its share of the area, so that small polyps on a ledge hardly darken a large cap. Before (December 2026) the share went by width: 399 *Zoanthus* some 17 cm above a toadstool 19 cm wide left it 1% of the light, where 74% is right. How dark a crown is (optical depth 0.5) is assumed.
- The current each of them likes has [its own page](current-and-corals.md).
- Nutrient uptake (half-saturation 4, 3 and 0.8 µmol/L for ammonium, nitrate and phosphate) is copied from the stony corals, where it is assumed as well.
- Dissolved organic carbon is half saturated at 0.1 mmol/L.
- There is no limit to the number of heads: light, room, food and current decide. Until December 2026 there was one of 600, then of 2000, to keep the simulation fast. Beyond it no head divided, so full-grown ones stopped growing and took up little nitrogen. A tank with corals on half of its rock had reached it.

## Open doubts

- Any measured rate for *Briareum violaceum* or *Zoanthus sansibaricus*.
- *Xenia* keeps the simulated sand free of sulfide because it takes up organic carbon. This follows from one uptake measurement and an assumed half-saturation.
- Not modelled: harm from too much light, stinging and overgrowing neighbours, animals that eat them, the poison of *Zoanthus*, longer stalks in shade.

## References

- Read in December 2026: [Mezger et al. 2022][mezg], Sci. Rep.; [Vollstedt et al. 2020][voll], PeerJ 8, e9182; [Tilstra et al. 2023][tils], PLoS ONE; [Hill et al. 2023][hill], Ecol. Evol.; [Kremien et al. 2013][krem], PNAS 110, 8978–8983; [Kim et al. 2022][kim], PeerJ 10, e12589; [Nadir et al. 2023][nadi], Front. Mar. Sci. 10, 1021679; [Koido et al. 2022][koid], ZooKeys 1085; [Samimi-Namin & van Ofwegen 2016][sami], ZooKeys 557; [Capman][capm], aquarium observations; [Goemans][goem], Living Marine Aquarium Manual, ch. 16
- Abstract: [Biomass, metabolic rates and feeding of some common reef zoantharians and octocorals, 1991][mfr], Aust. J. Mar. Freshw. Res. 42, 729–741
- Not reread: [Bednarz et al. 2012][bedn], J. Exp. Biol. 215, 3672; [Samson et al. 2019][sams], J. Exp. Biol. 222; [Reimer & Hickman 2009][reim], Galapagos Research 66; [Steen & Muscatine 1984][steen], Biol. Bull. 167, 477–487

[mezg]: https://doi.org/10.1038/s41598-022-26325-5
[bedn]: https://cob.silverchair.com/jeb/article/215/20/3672
[voll]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7316076/
[tils]: https://pmc.ncbi.nlm.nih.gov/articles/PMC10651030/
[hill]: https://pmc.ncbi.nlm.nih.gov/articles/PMC10472534/
[krem]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3670383/
[kim]: https://peerj.com/articles/12589
[nadi]: https://www.frontiersin.org/articles/10.3389/fmars.2023.1021679/full
[koid]: https://pmc.ncbi.nlm.nih.gov/articles/PMC8831390
[sams]: https://doi.org/10.1242/jeb.192518
[capm]: https://web.augsburg.edu/~capman/aquaria/SpeciesInfoFiles/soft_XeniaRedSea.html
[sami]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4740834/
[goem]: https://www.saltcorner.com/LMAM/ShowChapter.php?ChapterID=22
[reim]: https://www.darwinfoundation.org/en/documents/368/GR_66_2009.pdf
[steen]: https://biodiversitylibrary.org/part/40386
[mfr]: https://publish.csiro.au/mf/MF9910729
