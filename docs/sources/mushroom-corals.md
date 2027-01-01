# Mushroom corals: Discosoma, Rhodactis, Ricordea

Code: `reef-core/src/mat_coral.rs` (`MUSHROOM`, `DISCOSOMA`, `RHODACTIS`, `RICORDEA`), `reef-procgen/src/mushroom.rs` and `godot/` (drawing, strains).
How to read the tables: [README](README.md#how-to-read-these-pages).

**No rate per area of disc was found for any mushroom coral.** Shapes, sizes and ways of multiplying are published; metabolism and speed of growth are assumed.

## What has a source

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| *Rhodactis indosinensis*, size | discs to about 8 cm, usually 5 | 4 to 5 cm on average ([Chen et al. 1995b][chenb], not reread) | this species |
| How it multiplies | splits in two when wider than about 5 cm | Of 99 polyps seen multiplying, 74% split lengthwise, all wider than 5 cm; 23% budded one off at the foot ([Chen et al. 1995a][chena]) | this species; the budding is left out |
| *Discosoma nummiforme*, size | discs to about 5.5 cm | rarely over 5 cm ([Wikipedia](https://en.wikipedia.org/wiki/Discosoma_nummiforme)) | weak source |
| How it multiplies | leaves pieces of its foot behind | seen in *D. neglecta* ([Reef Builders 2024](https://reefbuilders.com/2024/07/05/panic-at-the-discosoma-an-overview-of-discosoma-spp-corallimorphs)) | hobby, relative |
| *Ricordea florida*, size | to about 7 cm | up to about 8 cm, hundreds of beads, one or several mouths ([den Hartog 1980][dhar], not reread) | this species |
| How it multiplies | splits in two | every one to two months in tanks ([Reef2Reef](https://www.reef2reef.com/threads/a-mushy-spotlight-florida-ricordea.8835/)) | hobby |
| Temperature limits of *Ricordea* | 22 to 31 °C | thrives from 22 to 31 °C ([Parr 2019][parr]) | this species |
| Heat, *Discosoma* | bleaches above 30.5 °C | yield of its algae fell from 0.338 to 0.173 at 31.5 °C ([Hoadley et al. 2016][hoad]) | limit assumed below that |
| Closing | at night or when touched, within seconds to a minute | *Rhodactis howesii* closes over prey in 10 to 45 s ([Hamner & Dunn 1980][hamn], not reread) | relative |

## What is assumed

| What | Discosoma | Rhodactis | Ricordea |
| --- | --- | --- | --- |
| Growth at best (per day) | 0.020 | 0.025 | 0.018 |
| Bleaches in light above (µmol/m²/s) | 170 | 350 | 100 |
| Bleaches above (°C) | 30.5 | 30.5 | 31 |
| Suffers from cold below (°C) | 20 | 20 | 22 |
| Light at which photosynthesis is full (µmol/m²/s, follows the light it lives in) | 25 to 160 | 25 to 160 | 20 to 60 |
| Open at night | 60% | 90% | 60% |
| Divides, once large enough and with room | after about 18 days | 7 days | 7 days |

For all three: photosynthesis at most 105 and respiration 24 mg O2/m²/h, tissue 0.85 mol C/m² of disc with C:N 7 and C:P 160, nutrient uptake like the other mat corals. *Ricordea* reaches its full photosynthesis at the 40 to 60 µmol/m²/s where Parr 2019 found it does best. Growth was tuned to double the disc area in one and a half to two months in good water. Recovery from bleaching leans on Kuguru et al. 2007 ([doi](https://doi.org/10.1007/s00227-006-0589-5), not reread). Colours are matched by eye to photographs from the trade, taken under blue light.

## On the sand

All three also settle on open sand, by the same rules of light, current and room as on rock. The owner of this project has seen it, above all on coarse sand. Books and hobby articles speak of rock and of dead coral rubble ([TFH on *Ricordea*](https://www.tfhmagazine.com/articles/saltwater/ricordea-florida)), and **no measurement of grain size was found**.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| What holds a disc on loose grains | the weight in water of one layer of grains under its foot, against the drag on the disc, which is 2.8 times as wide. With 3.5 mm grains it stays up to about 13 cm/s, with 0.5 mm grains up to 5 cm/s | – | mechanics; that it grips one layer of grains is **assumed** |
| Drag of the disc | 0.5, from its area seen from above | – | **assumed** |
| Too strong a current for the grains | nothing settles there, and a disc that is there rolls to the nearest place that will do | – | assumed |
| Sand that is dug away or slides | the disc goes down with its grains | – | assumed |
| Sand that falls on it | takes its light, food and nutrients as far as it covers it; it works its way up by 2 mm a day | – | **assumed** |

Fines among the grains make them lighter on average. Young discs settle up to 4.4 cm from their mother, so a stand on a rock reaches the sand only from its foot; loose pieces can land anywhere.

The current each of them likes has [its own page](current-and-corals.md).

## Open doubts

- **Light for *Ricordea florida*.** Parr 2019 found it does best at 40 to 60 µmol/m²/s and is stressed in the light of open shallow reefs. The model now harms it above 100. That number is assumed, since the summary gives none.
- Any measured respiration, photosynthesis or growth, per area or per weight.
- Not modelled: closing over prey, stinging and overgrowing neighbours (a relative went from 42.5 to 53% of a reef in six months, [Lakshadweep study](https://www.researchsquare.com/article/rs-244068/v1), not reread), creeping towards the shade as *D. unguja* does ([Kuguru et al. 2008](https://int-res.com/abstracts/meps/v369/p115-129), not reread).

## References

- Read in December 2026: [Chen et al. 1995a][chena], Zool. Stud. 34(1), 29–40; [Hoadley et al. 2016][hoad], Coral Reefs, doi 10.1007/s00338-016-1404-5; [Parr 2019][parr], dissertation, Auburn University
- Not reread: [Chen et al. 1995b][chenb], Zool. Stud. 34(2); [den Hartog 1980][dhar], Zool. Verh. 176; [Hamner & Dunn 1980][hamn], Micronesica 16; Kuguru et al. 2007, 2008 and [2010](https://www.sciencedirect.com/science/article/abs/pii/S002209811000256X)

[chena]: https://zoolstud.sinica.edu.tw/Journals/34.1/29.pdf
[chenb]: https://zoolstud.sinica.edu.tw/Journals/34.2/82.pdf
[dhar]: https://repository.naturalis.nl/pub/317681/ZV1980176001.pdf
[hoad]: https://par.nsf.gov/servlets/purl/10041789
[parr]: https://etd.auburn.edu/handle/10415/7063
[hamn]: https://micronesica.org/sites/default/files/tropical_corallimorpharia_coelenterata_anthozoa_feedin_by_envelopment_micronesica_vol._16_no._1_june_1980o.pdf
