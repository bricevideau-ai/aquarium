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

The [garden tank](showcase-tanks.md) is packed with grown stony corals and has 2 cm of sand. `--example berlin` runs it without its held water, with a skimmer of 900 L/h, food as given (**assumed**) and no refugium. 10% of the water is changed on day 7. The fishes keep their weight on 1 g a day; on 0.6 g the leanest is at 0.94 of it after 14 days.

| Care | Food, g/day | kH after 5 days | Nitrate after 5 days | After 14 days |
| --- | --- | --- | --- | --- |
| 2 dKH/day dosed, no water changes | 1.0 | 5.8 dKH | 1.6 mg/L | 5.5 dKH, 6.5 mg/L |
| the same, droppings drift where the current carries them | 1.0 | – | – | 5.4 dKH, 6.3 mg/L |
| the same with 4 fishes (2 clownfish, an anthias, a cardinalfish) and no nori | 0.28 | – | – | 5.3 dKH, **0.18 mg/L**, phosphate 0.05 mg/L |
| as the first, with less food | 0.6 | – | – | 5.5 dKH, 4.8 mg/L |
| the real tank: two-part dosing, water changes only when something is wrong, a lit refugium ([DaniReef][dani]) | ? | 7 to 8 | 0.5 to 1 | |

Earlier runs, when fishes breathed twice as much and food also came at night, so that 3.1 g a day was needed:

| Care | kH after 5 days | Nitrate after 5 days | Later |
| --- | --- | --- | --- |
| water changes only, reef water | 2.9 dKH | 3.4 mg/L | 3.3 dKH after the change |
| water changes at 12 dKH, all top-off as limewater, 1 dKH/day dosed | 6.3 | 3.2 | day 11: 6.6 dKH, nitrate 11 mg/L |
| 2 dKH/day dosed, no water changes | 6.0 | 3.3 | day 14: nitrate 17.9 mg/L |

- Corals here use about 2 dKH a day, 0.7 meq/L. Reef tanks use 0.13 (light load) to 1.6 meq/L ([Holmes-Farley][rhf]). Water changes alone cannot keep up.
- Nitrate does **not** agree with the real tank: it climbs by 0.7 mg/L a day in the second week (up to 1.8 in the earlier runs). A [refugium](refugium.md#on-the-garden-tank) like that of the real tank slows it by about a fifth only. The live rock does not make up for it: over a day it gives off as much nitrogen as it turns into gas, to within 0.25 µmol/m²/h, at 0.03 to 20 mg/L of nitrate. Coral rubble on a reef removes about 0.2 µmol N/m²/h, turf 0.8 ([El-Khaled et al. 2020][elkh], 0.01 and 0.04 nmol N2O/cm²/h), and live rock in tanks too little to measure in four days ([Li et al. 2017][li]). To hold nitrate here, 2 m² of rock would need some 150.
- How many fishes there are decides. A reef tank of 660 L with ten fishes and some 40 stony corals gets 0.13 g of food per 100 L a day and stays below 0.5 mg/L of nitrate ([Feldman et al.][skimm]). With as much food per litre the garden tank does the same. With all its 11 fishes, in 215 L of water, it gets 0.74 g with the nori. What the real tank is fed is not known, nor how it holds its nitrate. The leanest of the 4 fishes was at 0.93 of its normal weight.
- With drifting droppings the skimmer caught 2.7 g in 14 days, a tenth of the food and nori; before, when all droppings fell to the ground, 0.05 g. The nitrate hardly changed.
- The open sand keeps 1.4 to 1.8 mg/L of oxygen at the bottom (day 5) and holds almost no sulfide. Sulfide gathers in the lowest 4 mm under the rims of stones that stand on the glass, up to 4.5 mg/L in the worst spot on day 14. A keeper reports "black residue" where rock sat on the sand ([Reef2Reef][r2r]).

[kori]: https://korallenriff.de/en/article/379_17__Part_4_Filter_systems__Berlin_system.html
[rped]: https://reefpedia.org/en/the-berlin-method-all-you-need-to-know-about-it/
[salt]: https://www.thatpetplace.com/salt-mix-guide
[rhf]: https://reefs.com/?p=208527
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[elkh]: https://www.frontiersin.org/journals/marine-science/articles/10.3389/fmars.2020.00411/xml
[li]: https://castjournals.cast.org.cn/joweb/aos/EN/PDF/10.1007/s13131-017-1092-1
[skimm]: https://reefs.com/?p=209155
[r2r]: https://www.reef2reef.com/threads/rocks-first-or-sand-first.1143583/
