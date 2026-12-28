# Protein skimmer

Code: `reef-core/src/skimmer.rs`, `BulkChemState::air` in `chemistry.rs`. How to read the tables: [README](README.md#how-to-read-these-pages).

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Share of the dissolved organics that sticks to bubbles | 30% | seven skimmers took out 20 to 37% of the organic carbon and then stopped ([Feldman et al. 2010][perf]) | measured |
| Caught of that share each time the water passes | 20% | 5 to 39%, from their rates (0.007 to 0.048 per minute) on 114 L at 450 to 1500 L/h ([same][perf]) | measured, one mean for all skimmers |
| Drifting waste caught per pass | 20% | a foam column on seawater fish tanks took out 20% of the particles an hour ([Ifremer][airl], abstract, no flow given) | **assumed** as for the dissolved organics |
| Fish droppings | a quarter too fine to settle; pellets come down where the current lets them, the rest drifts | settling tanks missed about 20 to 31% of the feces of trout (computed from [this feeding trial][wur]) | **freshwater fish**; the currents that let waste settle are **assumed** ([chemistry](chemistry.md)) |
| Film on the water | comes with the water over the overflow, 80% kept | – | see [surface-film.md](surface-film.md) |
| Oxygen and CO2 | each pass brings the water that went through into balance with the air | – | **assumed** |
| Nitrate and phosphate | not touched: neither sticks to bubbles | – | well known |

Of the organics that get into the water, 30% can be skimmed; bacteria and corals use both kinds alike (**assumed**).

## Against a real week of skimmate

A reef tank of 660 L fed 0.87 g a day gave 8.5 g of dry skimmate in a week, 2.4 g of it organic: 40% of the food's weight ([Feldman et al.][skim]). The model's 97 L tank with two clownfish, fed 0.13 g a day (`--example skimmed`), days 5 to 30:

| Skimmer | Taken out, of the food's weight | Nitrate gained per day, days 20 to 30 |
| --- | --- | --- |
| none | 0 | 0.36 mg/L |
| 300 L/h | 40 to 54% as waste, 1 to 5% of its carbon dissolved | 0.20 mg/L |
| 1000 L/h | 44 to 51%, 1 to 3% | 0.21 mg/L |

So it takes out about as much as the real one did, or somewhat more. The real tank was full of corals and other animals that eat what drifts by, the model's was not. Three times the flow hardly changes it.

With water changes and dosing: [water-care.md](water-care.md).

Not modelled: algae and bacteria that drift. A skimmer takes out 28 to 39% of the bacteria and then stops ([Feldman et al.][bact]), but skimmed reef tanks hold only some 1e5 per ml, less than 0.1 µmol/L of nitrogen; in a bloom they would count. Also left out: the shells of diatoms and the lime that made up over half of the real skimmate, trace metals, bacteria in the foam, wet or dry skimming, and foam that collapses after feeding.

[perf]: https://reefs.com/?p=209134
[airl]: https://archimer.ifremer.fr/doc/00138/24910
[wur]: https://edepot.wur.nl/648934
[bact]: https://reefs.com/?p=208934
[skim]: https://reefs.com/?p=209155
