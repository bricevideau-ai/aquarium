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

The [Berlin tank](water-care.md#a-berlin-tank) with 2 dKH a day dosed and no water changes, for 14 days, alone and with a refugium of 40 × 30 cm and about 30 L (`--example berlin`). 900 L/h run through it; it starts with 5 g (dry) of *Sargassum* under a lamp of 60 µmol/s, lit by night.

| | Alone | With refugium | The real tank ([DaniReef][dani]) |
| --- | --- | --- | --- |
| Nitrate, day 14 | 17.9 mg/L | 15.5 | 0.5 to 1 |
| Phosphate, day 14 | 1.8 mg/L | 1.3 | 0.03 to 0.05 |
| pH, mean of the last 7 days | 7.64 to 7.92 | 7.68 to 7.91 | – |

- The swing of the pH gets smaller by a sixth, mostly because the nights are less acid. A keeper who measured his own tank found that a refugium lit by night does not guarantee a steady pH ([reefs.com][stab]).
- It slows the nitrate by about 15%, far from enough. Large algae hold about 5% nitrogen when dry (Holmes-Farley, [quoted here][n5]): the 7 mmol of nitrogen that build up in the tank each day would take 2 g of new dry algae a day, and 5 g of *Sargassum* do not grow that fast.
- So the refugium does **not** explain the low nitrate of the real tank. The food (3.1 g a day) is an assumption, and hydrogen sulfide in the sand reaches 9 mg/L in both runs, which speaks for too much waste in it. This is open.

[brs]: https://www.bulkreefsupply.com/content/post/12-things-every-reefer-should-know-about-refugiums
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[stab]: https://reefs.com/?p=208951
[n5]: https://www.reef2reef.com/threads/question-about-cheto-and-nutrient-density.318584/
