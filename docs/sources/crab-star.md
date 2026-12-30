# Emerald crab, brittle star

Code: `reef_core::snail_life` (life, the sheets `EMERALD_CRAB` and `BRITTLE_STAR`) and `ecology` (where they go), `reef_procgen` with `crab`, `crab_rig`, `brittle_star`, `brittle_star_rig` and `stepping` (looks and gait).

How to read the tables: [README](README.md#how-to-read-these-pages).

Both share the code of the snails: they graze, scavenge, breathe and starve the same way, with sheets of their own. By day they sit under the rock, and at night they walk over rock and sand. They do not climb glass.

## Emerald crab (*Mithraculus sculptus*)

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Length of the back | 22 mm when bought, up to 4 cm | up to about 4 cm | [Wikipedia][wmit] |
| Food | hair algae and turf first, then what lies about; sunken food and carcasses over algae | eats most seaweeds, and shelters in coralline algae, which it keeps clean | [Stachowicz & Hay 1996][stac] |
| Pellets before algae | yes | took pellets (77%) and mysids (69%) over bubble algae | [Nova Southeastern University][nova] |
| Dry flesh, dry shell | 0.67 g each at 22 mm, with the cube of the length | not found | assumed: a fresh mass of 0.45 g times the cube of the length in cm, a seventh of it flesh and a seventh lime |
| Upkeep | 5% of its flesh a day | - | that of a crustacean of its mass, as for the [shrimps](shrimps.md) |
| Most it eats, ground grazed | half its flesh a day, 0.42 m² a day | not found | by mass from the hermit crab, doubled because it has only the night |
| Molting | every 60 days if it has eaten enough; grows only then | crabs grow only when they molt | days assumed |
| After a molt | hides for a day and does not eat, while lime from the water hardens the new shell | - | general knowledge, the time assumed |
| Shed shell | 6% of its flesh goes with it; the lime dissolves or lies on | not found | assumed |

## Brittle star (*Ophiocoma echinata*)

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Width of the disk | 18 mm when bought, up to 32 mm | up to 32 mm, arms up to 150 mm | [Animal Diversity Web][adw] |
| Food | waste, algae, leftovers, and crumbs that it combs from the water | detritus and filter feeding, at night | the same |
| Dry flesh | 0.154 g at 18 mm | 0.019 mg C × mm^2.796 | [brittle stars of cold water][int], their carbon taken as 40% of the dry mass |
| Upkeep | 3.2% of its flesh a day | 0.6 nmol O2/h × mm^2.60 near 0 °C | the same, twice as fast for every 10 °C (assumed) |
| Skeleton | 80% of the dry mass | not found | assumed |
| Most it eats, ground swept, water combed | a third of its flesh a day, 0.12 m² a day, 0.3 L/h | not found | assumed |
| Growth of the disk | 0.4 mm a month at best | not found | assumed |
| Spines | four on either side of a joint | the same | [Animal Diversity Web][adw] |
| Gait | one arm leads, those beside it row, any arm can lead, and the disk does not turn | the same | [Brown University][brown], on Astley 2012 |

Drawn from photos of wild ones on [iNaturalist](https://www.inaturalist.org), by eye. The colours of the crab (green, bottle green, olive and pale sea green) also follow three pictures from the project owner. In two of those the back is smooth and oval; the model keeps the knobbly back of the wild ones and of the third picture.

## Not modelled

A hungry emerald crab taking snails, polyps or small fish, which keepers report; crabs that eat *Sargassum*; crabs that fight; arms that brittle stars lose and grow again (about ten months, [Animal Diversity Web][adw]); young of either, whose larvae drift in the plankton.

## References

All read in December 2026, unless noted.

- [Stachowicz & Hay 1996][stac], *Oecologia* (abstract)
- [Nova Southeastern University, crabs and bubble algae][nova] (abstract)
- [Respiration and mass of polar brittle stars, *Marine Ecology Progress Series* 422][int]
- [Animal Diversity Web, *Ophiocoma echinata*][adw]
- [Brown University on the gait of brittle stars][brown]
- [Wikipedia, *Mithraculus sculptus*][wmit]

[stac]: https://link.springer.com/doi/10.1007/BF00328741
[nova]: https://nsuworks.nova.edu/occ_facarticles/404
[int]: https://www.int-res.com/articles/meps2010/422/m422p139.pdf
[adw]: https://animaldiversity.org/accounts/Ophiocoma_echinata/
[brown]: https://archive2.news.brown.edu/2007-2015/articles/2012/05/brittlestar.html
[wmit]: https://en.wikipedia.org/wiki/Mithraculus_sculptus
