# Refugium

Code: `reef-core/src/refugium.rs`. How to read the tables: [README](README.md#how-to-read-these-pages).

A refugium is a second tank like any other, with sand, rock, lamp, pumps, plants and animals of its own. It lives through every step of the main tank, and the two share their water.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Return and inlet | in each tank a jet at the end of the pipe, with a width, place and direction like those of a pump; it moves the water there | – | as for [pumps](water-light-heat.md) |
| Intake | not placed; it draws from the whole tank | – | geometry: 500 L/h drawn in from all sides move at 2 mm/s only 7 cm away, a jet far more over the whole tank |
| Exchange | both waters are well mixed, and what is unlike between them fades with exp(−q (1/V1 + 1/V2) t) | – | exact for two mixed tanks |
| What goes along | everything dissolved, drifting waste, silicate and heat | – | – |
| Salinity | that of the main tank at the start; with open evaporation each tank goes its own way | – | **assumed** |
| Lamp hours | by night, half a day after those of the main tank, or the same | lit at night to offset the swing of the pH ([BRS][brs]) | hobby |
| Plants | *Sargassum*, the only large alga of the model | often *Chaetomorpha* | another species |

Not modelled: small animals and spores that drift from one tank to the other, pipes and what grows in them, and a water level that differs.

## On the garden tank

The [Berlin tank](water-care.md#a-berlin-tank) with 2 dKH a day dosed and no water changes, for 14 days, alone and with a refugium of 40 × 30 cm and about 30 L (`--example berlin`). 900 L/h run through it; it starts with 5 g (dry) of *Sargassum* under a lamp of 30 µmol/s, lit by night.

The tank gets 1 g of food a day (run before droppings could drift, which changes the nitrate alone by 0.3 mg/L).

| | Alone | With refugium | The real tank ([DaniReef][dani]) |
| --- | --- | --- | --- |
| Nitrate, day 14 | 6.5 mg/L | 5.3 | 0.5 to 1 |
| Phosphate, day 14 | 0.29 mg/L | 0.22 | 0.03 to 0.05 |
| pH, mean of the last 7 days | 7.70 to 8.04 | 7.71 to 7.96 | – |

- The swing of the pH gets smaller by a quarter. A keeper who measured his own tank found that a refugium lit by night does not guarantee a steady pH ([reefs.com][stab]).
- It slows the nitrate by about a fifth, not enough. Large algae hold about 5% nitrogen when dry (Holmes-Farley, [quoted here][n5]), and 5 g of *Sargassum* do not grow fast enough.
- So the refugium does **not** explain the low nitrate of the real tank. This is open. With 3.1 g of food a day, which the tank needed when its fishes breathed twice as much, nitrate reached 17.9 mg/L alone and 15.5 with the refugium.

[brs]: https://www.bulkreefsupply.com/content/post/12-things-every-reefer-should-know-about-refugiums
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[stab]: https://reefs.com/?p=208951
[n5]: https://www.reef2reef.com/threads/question-about-cheto-and-nutrient-density.318584/
