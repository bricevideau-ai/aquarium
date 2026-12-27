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
- Nitrate does **not** agree with the real tank: it climbs by up to 1.8 mg/L a day, about 7 mmol of nitrogen, and a weekly change of 10% hardly slows it. A [refugium](refugium.md#on-the-garden-tank) like that of the real tank slows it by about 15% only. The live rock does not make up for it: over a day it gives off as much nitrogen as it turns into gas, to within 0.25 µmol/m²/h, at 0.03 to 20 mg/L of nitrate. Coral rubble on a reef removes about 0.2 µmol N/m²/h, turf 0.8 ([El-Khaled et al. 2020][elkh], 0.01 and 0.04 nmol N2O/cm²/h), and live rock in tanks too little to measure in four days ([Li et al. 2017][li]). To hold nitrate here, 2 m² of rock would need some 150.
- The skimmer catches a tenth of the food's weight, against 40% in [a real tank](skimmer.md#against-a-real-week-of-skimmate): fishes and corals take most of it first.
- Sulfide builds up somewhere in the sand (1.3 to 1.5 mg/L on day 5, 6 on day 11 with the more clogged sand).

[kori]: https://korallenriff.de/en/article/379_17__Part_4_Filter_systems__Berlin_system.html
[rped]: https://reefpedia.org/en/the-berlin-method-all-you-need-to-know-about-it/
[salt]: https://www.thatpetplace.com/salt-mix-guide
[rhf]: https://reefs.com/?p=208527
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[elkh]: https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2020.00411/xml
[li]: https://castjournals.cast.org.cn/joweb/aos/EN/PDF/10.1007/s13131-017-1092-1
