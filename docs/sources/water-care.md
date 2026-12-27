# Water changes, limewater, two-part dosing

Code: `reef-core/src/water_care.rs`, set by `water_change` and `dosing` in the tank's config. How to read the tables: [README](README.md#how-to-read-these-pages).

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Water change | a share of the open water, at once, with the waste that drifts in it; the water in sand and rock stays | Berlin tanks: 5% a week or 15 to 20% a month ([korallenriff.de][kori]), 10% a week ([Reefpedia][rped]) | the keeper sets how much and how often |
| New water | reef water (420 mg/L calcium, 1300 mg/L magnesium) without nutrients or organics | – | **assumed** |
| Enriched salt | the extra alkalinity as bicarbonate, with half as many moles of calcium: 457 mg/L at 12.2 dKH | 7.7 to 13 dKH; 12.2 dKH with 450 mg/L in one of them ([list of salts][salt]) | hobby |
| Saturated limewater | 41 meq/L, half of it as moles of calcium, no carbon | 0.5 meq/L for 1.2% of the tank's water ([Holmes-Farley][rhf]) | measured |
| How much limewater | up to all of the evaporated water, as it evaporates | most or all of it ([same][rhf]) | hobby |
| Two-part dosing | bicarbonate and calcium, 2 to 1, evenly over the day | equal amounts of both parts ([same][rhf]) | hobby |

What was put in is counted (`ReefWorld::dosed_mol`). Not modelled: the salt that two-part dosing leaves behind, magnesium and trace elements, lime that clouds the water or falls out, and vinegar.

## A Berlin tank

The [garden tank](showcase-tanks.md) is packed with grown stony corals and has 2 cm of sand. `--example berlin` runs it without its held water, with a skimmer of 900 L/h, 1.9 to 3.1 g of food a day (**assumed**) and no refugium. 10% of the water is changed on day 7.

| Care | Food, g/day | kH after 5 days | Nitrate after 5 days | Later |
| --- | --- | --- | --- | --- |
| water changes only, reef water | 3.1 | 2.9 dKH | 3.4 mg/L | 3.3 dKH after the change |
| water changes at 12 dKH, all top-off as limewater, 1 dKH/day dosed | 3.1 | 6.3 | 3.2 | day 11: 6.6 dKH, nitrate 11 mg/L |
| 2 dKH/day dosed, no water changes | 3.1 | 6.0 | 3.3 | |
| as the second, with less food | 1.6 | 6.0 | 2.9 | fishes lose weight |
| the real tank: two-part dosing, water changes only when something is wrong, a lit refugium ([DaniReef][dani]) | ? | 7 to 8 | 0.5 to 1 | |

The last two simulated tanks also have less clogged sand (`live_permeability_fraction` 0.2 instead of 0.05).

- Corals here use about 2 dKH a day, 0.7 meq/L. Reef tanks use 0.13 (light load) to 1.6 meq/L ([Holmes-Farley][rhf]). Water changes alone cannot keep up.
- Nitrate does **not** agree with the real tank: it climbs by up to 1.8 mg/L a day, about 7 mmol of nitrogen, and a weekly change of 10% hardly slows it. The refugium that takes it up in the real tank is missing. Denitrification inside live rock may be too slow in the model as well: this has not been checked.
- The skimmer catches a tenth of the food's weight, against 40% in [a real tank](skimmer.md#against-a-real-week-of-skimmate): fishes and corals take most of it first.
- Sulfide builds up somewhere in the sand (1.3 to 1.5 mg/L on day 5, 6 on day 11 with the more clogged sand).

[kori]: https://korallenriff.de/en/article/379_17__Part_4_Filter_systems__Berlin_system.html
[rped]: https://reefpedia.org/en/the-berlin-method-all-you-need-to-know-about-it/
[salt]: https://www.thatpetplace.com/salt-mix-guide
[rhf]: https://reefs.com/?p=208527
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
