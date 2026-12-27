# Protein skimmer

Code: `reef-core/src/skimmer.rs`, `BulkChemState::air` in `chemistry.rs`. How to read the tables: [README](README.md#how-to-read-these-pages).

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Share of the dissolved organics that sticks to bubbles | 30% | seven skimmers took out 20 to 37% of the organic carbon and then stopped ([Feldman et al. 2010][perf]) | measured |
| Caught of that share each time the water passes | 20% | 5 to 39%, from their rates (0.007 to 0.048 per minute) on 114 L at 450 to 1500 L/h ([same][perf]) | measured, one mean for all skimmers |
| Drifting waste caught per pass | 20% | a foam column on seawater fish tanks took out 20% of the particles an hour ([Ifremer][airl], abstract, no flow given) | **assumed** as for the dissolved organics |
| Oxygen and CO2 | each pass brings the water that went through into balance with the air | – | **assumed** |
| Nitrate and phosphate | not touched: neither sticks to bubbles | – | well known |

Of the organics that get into the water, 30% can be skimmed; bacteria and corals use both kinds alike (**assumed**).

## Against a real week of skimmate

A reef tank of 660 L fed 0.87 g a day gave 8.5 g of dry skimmate in a week, 2.4 g of it organic: 40% of the food's weight ([Feldman et al.][skim]). The model's 97 L tank with two clownfish, fed 0.13 g a day (`--example skimmed`), days 5 to 30:

| Skimmer | Taken out, of the food's weight | Nitrate gained per day, days 20 to 30 |
| --- | --- | --- |
| none | 0 | 0.41 mg/L |
| 300 L/h | 51 to 53% as waste, 1 to 3% of its carbon dissolved | 0.30 mg/L |
| 1000 L/h | 56 to 61%, 1 to 3% | 0.27 mg/L |

So it takes out somewhat more than the real one did. The real tank was full of corals and other animals that eat what drifts by, the model's was not. Three times the flow hardly changes it.

A Berlin tank, with 2 cm of 3.5 mm sand and no plenum, otherwise the same: nitrate reaches 21 mg/L on day 45 without a skimmer and 16 mg/L with one of 300 L/h, still rising in both. It has one rock, no corals and no water changes. The rock hardly takes up nitrate in the model; live rock in a four-day test did not measurably either ([Chinese live rock](https://castjournals.cast.org.cn/joweb/aos/EN/PDF/10.1007/s13131-017-1092-1)).

Not modelled: the shells of diatoms and the lime that made up over half of the real skimmate, trace metals, bacteria in the foam, wet or dry skimming, and foam that collapses after feeding.

[perf]: https://reefs.com/?p=209134
[airl]: https://archimer.ifremer.fr/doc/00138/24910
[skim]: https://reefs.com/?p=209155
