# Corals with large polyps: Caulastrea, Euphyllia, Lobophyllia and Goniopora

*Caulastrea furcata* (candy cane, trumpet coral) and four that aquarists call *Euphyllia*: the torch (*E. glabrescens*), the branching hammer (*E. paraancora*), the branching frogspawn (*E. paradivisa*) and the wall hammer (*E. ancora*). The last three now belong to *Fimbriaphyllia* ([Luzon et al. 2017][luzo]). *Lobophyllia hemprichii* (lobed brain coral) grows the same way and has [its own section](#lobophyllia); *Goniopora* (flowerpot coral), a dome under long polyps, [another](#goniopora), and so has the brain coral [*Favites*](#favites).

Code: `CAULASTREA`, `EUPHYLLIA`, `TORCH`, `HAMMER`, `FROGSPAWN`, `WALL_HAMMER` and `LOBOPHYLLIA` in `reef-core/src/coral.rs` (rates), `coral_tubes.rs` (growth), `reef-procgen/src/large_polyp.rs` and `godot/shaders/large_polyp.gdshader` (drawing). For *Goniopora*, `GONIOPORA` in `coral.rs`, `coral_dome.rs`, `flowerpot.rs` and `goniopora.gdshader`; for *Favites*, `FAVITES`, `brain.rs` and `brain.gdshader`.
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
| Photosynthesis and respiration of *Caulastrea* | 1.45 and 0.34 µmol O2/cm²/h | large polyps breathe a little more per surface than small ones across 13 species ([Re et al. 2026][re26]) | **assumed**, so that light alone feeds it where keepers have it |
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

## Lobophyllia

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Growth | 9 mm of tube in a year of a tank at 10 cm/s and 20 µmol/L nitrate, 30 mm at the very most | fragments 10.2 and 11.7 mm longer after six months ([study][lobg]), so about 10 to 12 mm a year at each end | this species; that the length counts both ends is our reading |
| Calices | 16 to 27 mm wide | 16.5 to 26.8 mm ([Coral Traits][lobt]) | this species |
| When a polyp divides | after 16 to 28 mm of tube, so every two or three years | – | **assumed** |
| Photosynthesis and respiration | 1.45 and 0.36 µmol O2/cm²/h | its polyps breathe the most of 13 species, each (Re et al. 2026; we read no number) | **assumed**, so that light alone feeds it where keepers have it |
| Light it is used to | saturates at 35 to 160 µmol/m²/s | up to 100 is enough ([Tidal Gardens][tida]) | hobby |
| Too warm, too cold | above 30 °C, below 20 °C | – | assumed |
| Tissue, density of the skeleton | 3.0 mol C/m²; 1.7 g/cm³ | – | assumed |
| The disc by day (picture) | a sunken ribbed disc in a ring of beaded or smooth flesh that hangs over the rim, in rings of two or three colours | "two or more colours" in rings around the mouths (Corals of the World); flesh with "pimples" ([Wild Singapore][wild]); two close-ups of Andrea Minnella's | this species, by eye |
| After dark (picture) | 40 clear tentacles with white tips, 9 mm long | only at night, with white tips, to about 5 cm (Wild Singapore) | this species; ours are much shorter, the length they have when not feeding is **assumed** |

## Goniopora

The model's *Goniopora* is not one species. Red ones in the trade are mostly named *G. lobata* or *G. djiboutiensis* ([guide][allc]); growth was measured on *G. columna*. The skeleton is a dome of small calices, one ball that swells outward on every side with light and room. Over it stands a lawn of long polyps, each with 24 tentacles.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Lime | 1.29 mg CaCO3/cm²/day in a year of a tank at 10 cm/s and 20 µmol/L nitrate; the dome swells by 5.5 mm | pieces of 1.93 g gained 0.13 ± 0.03% a day at 25 °C ([Biology 2022][gon1]) | same genus; the surface of those pieces is **assumed** |
| | | keepers report 1 to 2.5 mm a month | hobby, two to five times faster. We follow the measured gain |
| Density of the skeleton | 1.3 g/cm³ | – | assumed |
| Photosynthesis and respiration | 1.60 and 0.38 µmol O2/cm²/h of skeleton | – | **assumed**, so that light alone feeds it where keepers have it |
| Light it is used to | saturates at 40 to 130 µmol/m²/s | grew well at 67 to 100 ([Animals 2022][gon2]); kept at 75 to 150 | same genus, hobby |
| Too warm, too cold | above 29 °C, below 20 °C | polyps 60 to 75% out at 20 °C, 30% or nothing at 30 °C; tissue suffers from 30 to 32 °C (Biology 2022) | same genus |
| Tissue | 2.5 mol C/m² of skeleton | – | assumed |
| Room to other corals | 20 mm beyond its polyps | keepers leave 7 to 10 cm; sweepers reach 10 to 15 cm at night (guide above) | assumed: sweepers are not modelled |
| Length of the polyps | to 40 mm, less on a small dome | to 10 cm in *G. columna* ([Veron 1986, as quoted][gonw]); 2.2 cm in small pieces (Animals 2022) | same genus; the length in tanks is by eye |
| Calices (picture) | about 4 mm apart | 3 to 5 mm in *G. columna*, 1 to 10 in the genus ([Kitano et al. 2014][kita]) | same genus |
| Tentacles (picture) | 24, in one crown | 24 (same) | this genus |
| By day and night (picture) | out by day, drawn in to small rosettes in the dark | out within 20 to 30 minutes of blue or violet light, 0% out in the dark (Animals 2022) | same genus |
| Colours (picture) | red, and mauve with white tips, both after a photo of Andrea Minnella's reef; green with a pale middle; brown with a violet middle | – | by eye. The article names *Goniopora* but not on that photo |

## Favites

A brain coral whose polyps share their walls. It was added for the purple one with green mouths in Andrea Minnella's reef, which the article does not name: that it is a *Favites* is our guess from the common walls. It grows as a dome like *Goniopora*.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Lime | 1.9 mg CaCO3/cm²/day in good light and water | *Dipsastraea speciosa* at Iriomote: 4.5 ± 0.3 mm thicker a year at 1.6 g/cm³, 0.7 g/cm² a year; 2.7 to 3.9 mm and 0.4 to 0.5 g/cm² further north ([J. Jap. Coral Reef Soc. 15][dips]) | a relative |
| Density of the skeleton | 1.6 g/cm³ | the same study | a relative |
| Photosynthesis, respiration and tissue | 1.50 and 0.34 µmol O2/cm²/h; tissue as *Goniopora*, a little less | – | **assumed**, so that light alone feeds it |
| Light it is used to | saturates at 40 to 160 µmol/m²/s | kept at 75 to 150 ([guide][favr]) | hobby |
| Current | best at 6 to 20 cm/s | "moderate" (same; [Reef Builders 2017][favb]) | hobby; speeds assumed |
| Room to other corals | 30 mm | sweeper tentacles reach well beyond it at night (Reef Builders) | assumed: they are neither modelled nor drawn |
| Calices (picture) | about 10 mm wide | under 6 mm in *F. pentagona* ([Wikipedia][favw]) | by eye from the photo, so probably another species |
| Colours (picture) | purple with green mouths after the photo; red with green; brown with green; green | green discs, with brown, red or purple between them (Wikipedia) | by eye |

## Skeletons of dead ones (drawing only)

Code: `reef-procgen/src/calice.rs`. Where a coral has died, its cups show with their septa, the thin walls that stand in them like spokes. To see them: `godot --path godot res://scenes/large_polyp_gallery.tscn -- --species 14 --dead`.

| | In the picture | Published | Basis |
| --- | --- | --- | --- |
| *Goniopora* | 24 septa, cups 0.9 mm deep, a rough columella over 40% of the width | 24 septa in *G. petiolata* ([Shields][gpet]); under 1 mm deep, a broad spongy columella up to half the width in *G. columna* ([Plazi][gcol]) | same genus |
| *Favites* | 48 septa, every other one short, 3.5 mm deep, 0.6 mm over the wall, a columella over 22% of the width | 48 or more, 3 to 6 mm deep, columella under a quarter of the width in the genus ([Plazi][fagen]); up to 1 mm over the wall, half of them short in *F. pentagona* ([Shields][fpar]) | same genus |
| *Euphyllia* | 48 smooth septa that plunge near the middle, no columella | many even septa that plunge steeply near the middle, no columella ([Naturalis][euph]) | same genus; number and depth by eye |
| *Caulastrea*, *Lobophyllia* | 40 septa, toothed in *Lobophyllia* | not found | **by eye** |

Large colonies get half the septa, to save triangles. Read as summaries of a web search in January 2027, not in full.

[gpet]: https://www.dlsu.edu.ph/research-1/centers/shore/coenomap/gonioporaPetiolata.html
[gcol]: https://publication.plazi.org/GgServer/html/725DAE4BFF8AFFF72390FCE7FB3DFC86
[fagen]: https://publication.plazi.org/GgServer/html/6A35B423185FFFD885BA8F29FB56FB38
[fpar]: https://www.dlsu.edu.ph/research-1/centers/shore/coenomap/favitesParvicella.html
[euph]: https://indo-malayan-reef-corals.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=27638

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
- For *Goniopora* and *Lobophyllia*: photosynthesis, respiration, tissue and density of the skeleton, all assumed.
- Current in cm/s that any of the four opens in, or closes in.
- Not modelled: stinging neighbours with long sweeper tentacles (they do keep a distance to other corals), catching large prey, harm from too much light, a polyp leaving its skeleton when it is badly stressed, and the tentacles slowing the water.

## References

- Read in December 2026: [Eyal et al. 2019][eya9]; [Luzon et al. 2017][luzo]; [Re et al. 2026][re26], Commun. Biol.; [colour forms of *E. paradivisa*][colo]; Corals of the World, fact sheets of *E. glabrescens* and *C. furcata* (no link kept); Reef Builders 2018 (*Caulastrea*) and [2024][rb24] (torch); the aquarium guides
- Read in December 2026 for *Lobophyllia* and *Goniopora*: [growth of *Lobophyllia* fragments][lobg]; [Coral Traits][lobt]; [Biology 2022, 11, 436][gon1]; [Animals 2022, 12, 306][gon2]; [Kitano et al. 2014][kita]; Wild Singapore, Wikipedia and the keepers' guides
- Abstract: [growth of *Caulastrea* fragments][caug]
- Not opened: a study of *Caulastrea* under months of raised temperature (Wageningen, edepot 672251), which may hold rates

[eya9]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6408387/
[luzo]: https://pmc.ncbi.nlm.nih.gov/articles/PMC5719963/
[colo]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6437176/
[caug]: https://www.researchgate.net/publication/329066373
[re26]: https://datadryad.org/dataset/doi:10.5061/dryad.cjsxksnn2
[rb24]: https://reefbuilders.com/2024/04/10/the-past-present-and-future-of-torch-corals-euphyllia-glabrescens
[lobg]: https://iopscience.iop.org/article/10.1088/1755-1315/1033/1/012042/pdf
[lobt]: https://www.coraltraits.org/species/931
[tida]: https://www.tidalgardens.com/blog/lobophyllia-coral-care/
[wild]: https://www.wildsingapore.com/wildfacts/cnidaria/coralhard/mussidae/lobophyllia.htm
[gon1]: https://pmc.ncbi.nlm.nih.gov/articles/PMC8945884/
[gon2]: https://www.mdpi.com/2076-2615/12/3/306
[gonw]: https://en.wikipedia.org/wiki/Goniopora_columna
[kita]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4037213
[allc]: https://allcorals.com/guides/goniopora
[riut]: https://riuttareef.com/en/articles/euphyllia-deep-dive/
[gens]: https://gensou.sg/?p=32629
[fish]: https://www.fishlaboratory.com/?p=3142
[wamu]: https://museum.wa.gov.au/online-collections/node/75178
[dips]: https://eprints.lib.hokudai.ac.jp/repo/huscap/all/57395/JCRS_15_37-.pdf
[favr]: https://reeflings.com/species/favites-pentagona
[favb]: https://reefbuilders.com/2017/03/14/favites-pentagona/
[favw]: https://en.wikipedia.org/wiki/Favites_pentagona
