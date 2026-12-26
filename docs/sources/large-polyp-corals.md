# Corals with large polyps: Caulastrea and Euphyllia

*Caulastrea furcata* (candy cane, trumpet coral) and four that aquarists call *Euphyllia*: the torch (*E. glabrescens*), the branching hammer (*E. paraancora*), the branching frogspawn (*E. paradivisa*) and the wall hammer (*E. ancora*). The last three now belong to *Fimbriaphyllia* ([Luzon et al. 2017][luzo]).

Code: `CAULASTREA`, `EUPHYLLIA`, `TORCH`, `HAMMER`, `FROGSPAWN` and `WALL_HAMMER` in `reef-core/src/coral.rs` (rates), `coral_tubes.rs` (growth), `reef-procgen/src/large_polyp.rs` and `godot/shaders/large_polyp.gdshader` (drawing).
How to read the tables: [README](README.md#how-to-read-these-pages). What they share with *Stylophora* (how lime follows aragonite and bicarbonate, food, uptake, bleaching) is in [stony-corals.md](stony-corals.md).

## How they grow

Each polyp sits alone on its own bare tube of skeleton. It lays its lime at the rim, so the tube gets longer and, as the polyp grows, wider. A wide polyp gets a second mouth and pulls apart into two of half the area, each with its own tube.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| *E. paradivisa*, length in a year | 9 to 10 mm for all three, in a year of a tank at 10 cm/s and 20 µmol/L nitrate | 10.83 ± 1.02 mm at 600 µmol/m²/s, 1.98 at 50, 1.23 in the dark ([Eyal et al. 2019][eya9]) | this species |
| *Caulastrea*, length in a year | 17 mm, same tank | fragments grew 8.8 mm in length and 6.4 mm in height in 160 days at 24 to 27 °C, so 14.6 to 20 mm a year ([study][caug]) | this genus |
| Lime of *Euphyllia* | 0.97 µmol CaCO3/cm²/h in the light, 0.37 in the dark, on calice and skirt together | 1.56 g a year on each cm² of calice (Eyal et al. 2019) | this species; the area of the skirt and day against night (as in *Stylophora*) assumed |
| Density of the skeleton | 1.44 g/cm³, all four | 1.44 g/cm³ in *E. paradivisa* (same) | this species; *Caulastrea* assumed |
| Photosynthesis and respiration of *Euphyllia* | 1.32 and 0.25 µmol O2/cm²/h | 12.9 net at most per polyp; it breaks even at 25 µmol/m²/s (same). **The unit of the first is not given clearly in what we read** | this species, on an assumed 12 cm² per polyp |
| Light that saturates it | 50 to 115 µmol/m²/s, as it is used to | 115 in shallow, 64 in deep-water light (same) | this species |
| Photosynthesis and respiration of *Caulastrea* | 1.45 and 0.48 µmol O2/cm²/h | large polyps breathe a little more per surface than small ones across 13 species ([Re et al. 2026][re26]) | assumed |
| Light *Caulastrea* is used to | saturates at 40 to 160 µmol/m²/s | kept at 50 to 250 ([Gensou][gens]) or 30 to 150, above which it may bleach ([Fish Laboratory][fish]) | hobby |
| Too warm, too cold | above 30 °C, below 20 °C | kept at 24 to 28 °C | assumed |
| Calices | *Caulastrea* 7 to 10 mm wide, torch and frogspawn 20 to 28, hammer 21 to 30 | under 10 mm; 20 to 30 in *E. glabrescens* (Corals of the World); 20 to 40 in *E. paraancora* (Luzon et al. 2017) | these species |
| Room between calices | torch, hammer and frogspawn 15 mm | 15 to 30 mm (Corals of the World) | *E. glabrescens* |
| When a polyp divides | *Caulastrea* after 8 to 14 mm of tube, the others after 12 to 22 | they divide through the middle (Reef Builders 2018, [2024][rb24]) | way: these species; how often: **assumed** |
| Wall hammer | tubes 16 to 22 mm wide that stand 1.5 mm apart and divide every 8 to 14 mm; rates of *E. paradivisa* | winding walls whose polyps are never parted ([Western Australian Museum][wamu]) | **a simplification**: the flesh closes over the tubes, so that the wall is not seen to be missing; sizes assumed |
| How long the pulling apart takes | about 25 days in *Caulastrea* | "days/weeks" (seen in the tank of the project's owner, with a photo of one half way) | hobby. **The skeleton cannot fork that fast at the published growth**, so the drawn flesh parts three times as fast as the tubes do |
| Tissue | 2.0 mol C/m² in *Caulastrea*, 2.5 in *Euphyllia* | – | assumed: twice and more that of *Stylophora* |
| Shade of a crown | takes 70 to 100% of the light from what is below | – | assumed |

The current each of them likes has [its own page](current-and-corals.md).

## How they look (picture only)

| What | In the picture | Published or seen | Basis |
| --- | --- | --- | --- |
| *Caulastrea* by day | a thick wrinkled rim, 1.6 times as wide as the tube, around a sunken ribbed disc; pale bars on some | four photos by the project's owner | this genus |
| *Caulastrea* after dark | about 28 short pointed tentacles between rim and disc, 5 mm long | counted on one of these photos; to 2 cm when it feeds (Gensou) | this genus |
| Torch | 96 tentacles to 42 mm, round tips a little wider than the tentacle | "large tubular tentacles with knob-like tips" (Corals of the World); in rings (Reef Builders 2024); a photo of a dozen of them by the project's owner | shape: this species; number and length by eye |
| Hammer | 108 tentacles of 25 mm, plump pads on the ends, oval or bent like an anchor, that nearly touch | anchor or T (Luzon et al. 2017); ovals in a film sent by the owner | same |
| Frogspawn | 64 stout tentacles of 25 mm with 4 to 6 twigs, a small flat cap on each | branching tentacles (same); shape after the same film | same |
| Wall hammer | 88 tentacles of 13 mm, each with a C 6 to 9 mm long at its end | tentacles with C-shaped tips (Western Australian Museum); size and number after a photo of a tank | shape: this species; the rest by eye |
| At night | *Caulastrea* puts its tentacles out; the others draw in to half | tentacles out after dark (Gensou) | hobby; the others assumed |
| *Euphyllia* in bad condition | shut: the tentacles gone but for their round swollen ends, which lie packed on the end of the tube over a short ribbed skirt | a photo of a closed, unhappy hammer or torch by the project's owner | this group |
| Polyps that touch | *Caulastrea* presses flat against its neighbours and swells up a little; long tentacles mingle | the photos of *Caulastrea* | way: this genus; amount by eye |
| Colours | *Caulastrea* green throughout, brown with a green middle, teal, and mauve with cream bars; six forms of the torch, gold, green with pale pink tips, purple with green tips, pink with cream tips, apricot with lavender tips, and grey-blue; four each of the others | photos of *Caulastrea* and, under blue light, of the torch (all but gold and grey-blue); torch grey-blue to grey-green, tips cream, green, pink or white (Corals of the World) | this species, by eye |
| Glow under blue light | mostly green, some cyan or yellow | peaks at 480 and 505 nm in green, 545 in yellow *E. paradivisa* ([study of its colour forms][colo]) | this species; brightness by eye |

The tentacles have no movement of their own. Each is a soft string held at its root, turned into the simulated water flow over a length that its stiffness sets (assumed: 9 to 15 mm at 5 cm/s, shorter in a faster current). Flesh and tentacles swell and shrink with the light and with how well the coral feels.

## What they do to a tank

The default tank after 180 days, without algae, urchins or dosing, with two *Caulastrea* and one each of the torch, hammer and frogspawn (4 to 5 cm wide, 140 cm² of flesh together) and without them:

| | With them | Without |
| --- | --- | --- |
| Alkalinity (dKH) | 5.6 | 6.4 |
| Nitrate (mg/L) | 0.6 | 9.3 |
| Rock under coralline crusts | 28% | 77% |
| Sulfide in the sand, at most (mg/L) | 0.42 | 0.001 |

The flesh they add holds only about an eighth of the missing nitrate. The rest is probably turned into nitrogen gas in the sand, which gets more organic waste from them and runs short of oxygen, as the sulfide shows; we did not trace it.

## Against an aquarists' guide

[Riutta Reef][riut] sums up what keepers of *Euphyllia* go by. It gives no source for single numbers, so nothing here was changed after it.

| | The guide | In the model |
| --- | --- | --- |
| Light | 50 to 150 µmol/m²/s to start with, less is fine too | agrees: saturated at 50 to 115 |
| Temperature | 24 to 26 °C | agrees: harm below 20 and above 30 |
| Stressed polyps | draw in completely | agrees: they shut |
| Current | gentle swaying; the torch stands a little less than the other two | the same for all three, growth best at 6 to 25 cm/s; another guide says "moderate to high" ([Reef Builders 2024][rb24]) |
| Tentacles | to 10 to 15 cm in the hammer, 20 and more in the torch | much shorter, 25 and 42 mm at most |
| Neighbours | hammer and frogspawn mostly tolerate each other, the torch stings both | all keep their distance from any other coral |
| Alkalinity | 7.5 to 9 dKH; swings of more than 0.5 a day can cost tissue | lime follows alkalinity, but swings do no harm |

## Open doubts

- How long the tentacles should be: the guide's are four to six times ours.
- Any measured photosynthesis, respiration or lime for a *Caulastrea*.
- How often polyps divide, and how long the skeleton takes to follow.
- Current in cm/s that any of the four opens in, or closes in.
- Not modelled: stinging neighbours with long sweeper tentacles (they do keep a distance to other corals), catching large prey, harm from too much light, a polyp leaving its skeleton when it is badly stressed, and the tentacles slowing the water.

## References

- Read in December 2026: [Eyal et al. 2019][eya9]; [Luzon et al. 2017][luzo]; [Re et al. 2026][re26], Commun. Biol.; [colour forms of *E. paradivisa*][colo]; Corals of the World, fact sheets of *E. glabrescens* and *C. furcata* (no link kept); Reef Builders 2018 (*Caulastrea*) and [2024][rb24] (torch); the aquarium guides
- Abstract: [growth of *Caulastrea* fragments][caug]
- Not opened: a study of *Caulastrea* under months of raised temperature (Wageningen, edepot 672251), which may hold rates

[eya9]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6408387/
[luzo]: https://pmc.ncbi.nlm.nih.gov/articles/PMC5719963/
[colo]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6437176/
[caug]: https://www.researchgate.net/publication/329066373
[re26]: https://datadryad.org/dataset/doi:10.5061/dryad.cjsxksnn2
[rb24]: https://reefbuilders.com/2024/04/10/the-past-present-and-future-of-torch-corals-euphyllia-glabrescens
[riut]: https://riuttareef.com/en/articles/euphyllia-deep-dive/
[gens]: https://gensou.sg/?p=32629
[fish]: https://www.fishlaboratory.com/?p=3142
[wamu]: https://museum.wa.gov.au/online-collections/node/75178
