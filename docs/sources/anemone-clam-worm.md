# Bubble-tip anemone, boring giant clam, feather duster

Code: `reef_core::settled` (life), `reef_procgen::settled` with `anemone`, `giant_clam` and `feather_duster.gdshader` (looks), `reef_core::world` (who draws in when).

How to read the tables: [README](README.md#how-to-read-these-pages).

Three animals that stay where they have settled. What they catch or make goes into a store; they breathe from it and build the rest into tissue of fixed composition. What does not fit leaves as mucus (carbon), ammonium and phosphate. Nothing is made or lost (`tests/settled.rs`).

## Bubble-tip anemone (*Entacmaea quadricolor*)

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fresh mass against width | 32 g × (width / 9.8 cm)^2.13 | 32 to 171 g with oral discs of 9.8 to 21.5 cm; 61 to 274 g at 10.9 to 23.5 cm | [Scott et al. 2014](https://pmc.ncbi.nlm.nih.gov/articles/PMC4196916/); the exponent is fitted to the ends of the first range |
| Breathing | 3.9 µmol O2/h at 1 g, exponent 0.80 (114 µmol/h at 68 g) | 114 ± 14 µmol/h in the dark, crowns of 10 to 18 cm | [Szczebak et al. 2013](https://cob.silverchair.com/jeb/article-pdf/216/6/970/1872722/970.pdf); mass and exponent assumed |
| Current | breathing falls by a quarter or so in still water, no further rise above 2 cm/s | 86 µmol/h at 0.5 cm/s, 109 at 2 cm/s | the same |
| Ammonium uptake | at most 0.12 µmol/g/h | 0.12 µmol/g/h | Roopin & Chadwick 2009, as quoted by [Cantrell 2014](https://etd.auburn.edu/bitstream/handle/10415/4284/CantrellThesisFINALJULY2014.pdf?sequence=2) |
| Nitrate, phosphate uptake | 0.05 and 0.006 µmol/g/h | not found | assumed, half-saturation as in corals |
| Carbon in the flesh | 1.67 mmol per fresh gram, C:N 5.8, C:P 140 | 22 to 27 mg protein per fresh gram | the same thesis; protein taken as 60% of the organic matter, ratios assumed |
| Photosynthesis | 3.2 times the breathing at most, half-way light around 100 µmol/m²/s | not found | assumed |
| Starving | gives up size once it is 15% too thin | starved ones lose mass, fed ones gain width; ammonium keeps starved ones from shrinking | Scott et al. 2014, Cantrell 2014; the threshold is assumed |
| Bleaching | outside 21 to 29.5 °C | bleached crowns shrank from 13.3 to 9.3 cm | [PMC7596230](https://pmc.ncbi.nlm.nih.gov/articles/PMC7596230); limits assumed |
| Splitting | in two halves somewhere between 15 and 22 cm, when there is room | halves survive in 89 to 94% of cases; 0 to 0.75 offspring each in an experiment | Scott et al. 2014 for cut ones; the size is assumed, and both halves live |
| Growth | 0.45 mm/day at most when small, up to 30 cm | up to about 30 cm | [Wikipedia](https://en.wikipedia.org/wiki/Entacmaea_quadricolor); the pace is assumed |
| Creeping | looks around once a day, up to 10 cm, if light or current do not suit it | keepers know it well; no rate found | assumed |

Clownfish take an anemone before any coral as their home. Their food scraps and ammonium are not passed to it directly: it takes both from the water like everybody else.

## Boring giant clam (*Tridacna crocea*)

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Dry flesh, shell | 3.23 × 10⁻⁷ L^3.4 g, 2.05 × 10⁻⁵ L^3.51 g (L in mm) | the same | [Klumpp & Griffiths 1994](https://int-res.com/articles/meps/115/m115p103.pdf). The power of ten of the first was hard to read in the copy at hand and was chosen to give a sensible mass |
| Breathing | 0.455 W^0.597 µmol O2/min | the same | the same |
| Photosynthesis | 2.944 W^0.677 µmol O2/min at most, light scale 644 µmol/m²/s | the same; it breaks even at 91 µmol/m²/s | the same |
| Filtering | 0.585 W^0.905 L/h, 55.4% of the catch absorbed | the same | the same |
| Growth in length | 1.4 mm a month when small, less towards 15 cm | 1.4 mm a month over the first 17 months; largest 15 cm | Hart et al. 1998, as quoted [here](https://revistas.usp.br/bjoce/article/download/39747/42606/46925); [Wikipedia](https://en.wikipedia.org/wiki/Tridacna_crocea) |
| Nutrient uptake | 1.5, 0.6 and 0.06 µmol per dry gram and hour | small clams take up the most; no rate per gram found | assumed |
| Shell in poor water | slower below an aragonite saturation of 2, none below 1 | not found for this species | assumed |
| Hunger | dies at 45% of its healthy flesh | not found | assumed |

Over a whole day of 12 h of light, with its nights of breathing, a small clam breaks even at a midday light of about 250 to 300 µmol/m²/s. In a 60-day run two clams at 248 and 285 µmol/m²/s hardly grew and fell to 61% and 89% of their healthy flesh, so the default lamp is too weak for them away from the very top of the rock. This follows from the published numbers above and agrees with the strong light that keepers give this species.

## Feather duster (*Sabellastarte spectabilis*)

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Size | crown 5 cm when bought, 10 cm at most | body over 80 mm long and 10 to 12 mm thick, crevices, leathery tube of mud, crown banded in dark brown and buff | [Bishop Museum](https://data.bishopmuseum.org/HBS/invertguide/species/sabellastarte_spectabilis.htm) |
| Dry mass | 1.2 g with a crown of 8 cm, by the cube of the width | not found | worked out from that body, a sixth of it dry (assumed) |
| Filtering | 3.78 L per dry gram and hour | 3.78 in *Sabella spallanzanii* | [Clapin 1996](https://core.ac.uk/download/41535757.pdf), a relative |
| Growth of the crown | 0.38 mm/day at most when small | 4.3 cm in at most 16 weeks, from a piece of a worm | a [rearing study](https://core.ac.uk/download/197773955.pdf) of this species |
| Breathing | 8 µmol O2/h at 1 dry gram, exponent 0.80 | not found | assumed |
| The crown's part in it | 80% | about 80% in *Eudistylia*, a relative | from general knowledge, the paper was not opened |
| Throwing off the crown | at 60% of its healthy flesh; back within 30 days | keepers report both; no measurement found | assumed |

## Shared assumptions

- Store of 5% of the tissue; growth in size starts at 95% of the healthy flesh.
- Ammonia harms them like other invertebrates (`docs/sources/cycling.md`).
- The best place for each is judged by light at noon and by current; a newly bought one is also put rather to the front.
- In the viewer a worm shoots into its tube within a tenth of a second when an animal comes within a centimetre, and comes out again within 15 s; a clam flinches. Distances and times are assumed.

## Looks

Shapes and colours follow photographs of wild animals on [iNaturalist](https://www.inaturalist.org) (research-grade observations of the three species): round bubbles with fine pale lines and a pink tip; a mantle in round lobes that mesh along a winding seam, with dark eye spots and a bright blue edge; a crown in two spiral halves with bands that line up into rings.

## How far the sources were checked

Read in December 2026: Klumpp & Griffiths, Szczebak et al., Scott et al., the Bishop Museum page, both Wikipedia pages and the rearing study. Clapin 1996 and Cantrell 2014 were read in part. Hart et al. 1998 and Roopin & Chadwick 2009 were not opened: their numbers come from the works that quote them.

## Not modelled

Anemones that walk to a better place (ours stays where it is put), sting corals or are drawn into a pump; a clam's hold on the rock (it is drawn as if it had bored in); eggs and larvae of all three; the lime of a dead clam's shell, which is left out of the water's budget.
