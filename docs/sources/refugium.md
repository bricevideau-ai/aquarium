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

[brs]: https://www.bulkreefsupply.com/content/post/12-things-every-reefer-should-know-about-refugiums
