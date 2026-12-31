# Sand-sifting star, serpent star

Code: `reef_core::sand_star` (the sand star), `reef_core::snail_life` (the sheet `SERPENT_STAR`), `reef_procgen` with `sand_star`, `sand_star_rig`, `brittle_star` and `brittle_star_rig` (looks and gait).

How to read the tables: [README](README.md#how-to-read-these-pages).

## Sand-sifting star (*Archaster typicus*)

Two kinds of star are sold under this name, *Astropecten* and *Archaster*. A picture from the project owner shows blunt, flat, pale spines, and plates in neat rows with a row of its own down the middle of each arm. Those are the marks of *Archaster* ([Echinoblog][echi]), so that is the one modelled. They live differently: *Astropecten* swallows clams and snails whole, *Archaster* cleans the sand.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Sand it stirs | the top millimetre under it, levelled a little; no furrow | works the top of the sand | [Chan et al. 2018][sing]; the depth is assumed |
| Fresh mass (g) for the length of an arm R (mm) | 0.0007 R^2.499 | the same, for 12 to 81 mm | [Bos et al. 2011][bos] |
| Growth (mm a month) | 0.178 + 5.734 e^(−0.048 R), when well fed | the same, in the Philippines at 28 to 34 °C | [Bos et al. 2011][bos]. In Singapore they grow far slower ([Chan et al. 2018][sing]) |
| Length of an arm when bought | 35 mm | mostly 15 to 40 mm on the shore, 79 mm on average in Singapore | [Bos et al. 2011][bos], [Chan et al. 2018][sing]; as sold: assumed |
| When it is out | around low water, two fifths of each 12.4 h, by day or night; two thirds if hungry | many more on the surface while the sea stood below 0.6 m; the hour of the day made no difference | [Bos et al. 2011][bos]. That it keeps the beat in a tank, and how long it stays out, is assumed |
| Speed | 0.9 m/h while feeding, at 40 mm | about 0.5 m/min | [Bos et al. 2011][bos], for walking; slower while feeding: assumed |
| Food | waste on and just in the sand, films of diatoms and cyanobacteria, leftovers | detritus; puts its stomach out over the sand | [Chan et al. 2018][sing], [Wikipedia][warc] |
| Worms and other small animals of the sand | takes a tenth of those that it passes over | keepers say that it empties the bed of them | [WetWebMedia][wwm], [reefapp][rapp]; the share is assumed |
| Mass of those animals in a full bed | 13 g/m² dry | 13 g/m² free of ash, in the lagoon of New Caledonia | [Chardy & Clavier 1988][chardy] |
| Carbon in soft tissue | 5.6% of the fresh mass | 11.2% burns away (sea stars on average) | [Ricciardi & Bourget 1998][ricc], half of it taken as carbon |
| Lime | 20% of the fresh mass | 33% is dry | the same, less what burns and the salt |
| Upkeep | exp(−7.36) M^0.52 W at 16.5 °C, M g of soft tissue | the same, for *Marthasterias glacialis* | [Twomey et al. 2012][heat]; twice as fast for every 10 °C, half of the animal soft: assumed |
| Most it eats | 0.034 g dry a day × (fresh g)^0.6 | *Astropecten irregularis* eats 2% (large) to 18% (small) of its weight a day at 11 to 16 °C | [Christensen 1970][chri], doubled for the warmth, and doubled again as waste feeds less than clams do (assumed) |
| Share digested | 80% of flesh, 30% of waste and films | - | assumed; waste as in the [cucumber](urchin-and-cucumber.md) |
| Starving | burns down to two fifths as much, and dies at 35% of its normal soft tissue | *Pisaster* of 100 g lost 0.12 g a day for up to 467 days at 12 °C | [Monaco et al. 2014][mona]; the shares are assumed |

A small one lasts about 67 days on bare, dead sand at 25 °C (`crates/reef-core/tests/sand_star.rs`). Keepers tell of months.

What they do to a new default tank (96 L, 40 days, `reef-cli run --days 40`, one run each):

| | Worms, of a full bed | Nitrate | Condition of the stars |
| --- | --- | --- | --- |
| no star | 80% | 1.6 mg/L | |
| one sand star, two serpent stars | 57% | 2.7 mg/L | 1.04 and 1.20 |
| three sand stars | 37% | 4.5 mg/L | the leanest 0.77 and falling |

The model follows how many worms live in the sand, not what they weigh. What a star eats of them therefore comes out of the waste in the sand, which they live on.

## Serpent star (*Ophiolepis superba*)

It lives as the [brittle star](crab-star.md) does, with these differences:

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Width of the disk | 18 mm when bought, up to 27 mm | up to 27 mm; some 30 cm from tip to tip | [SeaLifeBase][slb], [LiveAquaria][live] |
| Food | leftovers and waste | waste and carrion | [SeaLifeBase][slb] |
| Combs the water | no | not found | assumed |
| When it is out | at night, under the rock by day | the same | [LiveAquaria][live], [Reeflings][ree] |
| Flesh, upkeep, growth, gait | those of the brittle star for the width of the disk | not found | assumed |

Both are drawn from photos of wild ones on [iNaturalist](https://www.inaturalist.org) and one picture each from the project owner, by eye. The knobs on the back of *Archaster* stand on a hexagonal lattice along each arm, each a little off its place and of its own size, more so in the middle of the body. Those of the middle row are nearly twice as wide across the arm. This follows the picture from the project owner; on many wild ones sand hides it.

## Not modelled

Sand stars that pair up for weeks before they spawn, their young, and stars that lose arms; a star that senses where food lies buried; sand stars that crowd together; hungry serpent stars that catch small fish or shrimps, of which keepers tell.

## References

All read in December 2026.

- [Bos et al. 2011, *Marine Biology* 158][bos] (mass, growth, tides, speed)
- [Chan et al. 2018, *Zoological Studies* 57][sing]
- [Echinoblog, telling sand stars apart][echi]
- [Ricciardi & Bourget 1998, *Marine Ecology Progress Series* 163][ricc]
- [Twomey et al. 2012, *Philosophical Transactions B* 367][heat] (heat given off by *Marthasterias*)
- [Monaco et al. 2014, *PLOS ONE*][mona] (hunger of *Pisaster*)
- [Christensen 1970, *Ophelia* 8][chri] (*Astropecten irregularis*)
- [Chardy & Clavier 1988, *Marine Biology* 99][chardy]
- Aquarium sites: [WetWebMedia][wwm], [reefapp][rapp], [LiveAquaria][live], [Reeflings][ree]
- [SeaLifeBase, *Ophiolepis superba*][slb], [Wikipedia, *Archaster typicus*][warc]

[bos]: https://link.springer.com/article/10.1007/s00227-010-1588-0
[sing]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6517704
[echi]: https://echinoblog.blogspot.com/2011/04/telling-apart-sand-stars-archaster-vs.html
[ricc]: https://www.vliz.be/imisdocs/publications/ocrd/55005.pdf
[heat]: https://pmc.ncbi.nlm.nih.gov/articles/PMC3479753
[mona]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4148243
[chri]: https://www.vliz.be/imisdocs/publications/ocrd/263024.pdf
[chardy]: https://link.springer.com/article/10.1007/BF00391981
[wwm]: https://www.wetwebmedia.com/sndsftstrbeh.htm
[rapp]: https://reefapp.net/encyclopedia/archaster-typicus
[live]: https://www.liveaquaria.com/product/735/?pcatid=735
[ree]: https://reeflings.com/species/ophiolepis-superba
[slb]: https://sealifebase.ca/summary/2381296
[warc]: https://en.wikipedia.org/wiki/Archaster_typicus
