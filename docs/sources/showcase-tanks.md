# Tanks laid out after real ones

A showcase is a tank set up by hand after one that somebody keeps: its size, rocks, pumps, lamps and water, with corals put in full-grown, each at its own place. There is one so far.

Code: `reef-core/src/showcase.rs` (the tanks), `HeldWater` in `config.rs` and `chemistry.rs` (dosing). How to read the tables: [README](README.md#how-to-read-these-pages).

## "Euphyllia garden": the reef of Andrea Minnella

Shown by [DaniReef, 19 April 2023][dani]. The numbers come from the article; places, sizes and colours were read by eye off its front view. None of its pictures is part of this repository.

| What | In the model | In the article | Basis |
| --- | --- | --- | --- |
| Tank | 120 × 50 × 50 cm, water to 46 cm | 120 × 50 × 50 cm, 300 L | measured; water line by eye |
| Sump | none | there is one | left out: the dosing below does its work |
| Pumps | two on the side panes near the back, 9000 L/h each, one after the other, 5 s each | two Jebao SLW-20 at 90 %, used in turn, 9000 L/h or 30 times the tank an hour | measured; time of a turn and place **assumed** |
| Lamps | one panel, 90 × 14 cm, 26 cm above the water | three AI Hydra 26 HD | their height and spread **assumed** |
| Light | about 180 to 260 µmol/m²/s at the feet of the highest corals, 110 to 200 at most of the *Euphyllia* | about 300 at the tops of the tallest corals, 120 to 165 on the *Euphyllia*, 70 on *Zoanthus* | strength of the panel **fitted**, colours **assumed** |
| Alkalinity, calcium, magnesium | 7.5 dKH, 410 and 1325 mg/L | 7 to 8, 400 to 420, 1300 to 1350 | measured, middle of the range |
| Nitrate, phosphate | 0.75 and 0.04 mg/L | 0.5 to 1 and 0.03 to 0.05 | same |
| Sand | 2 cm of coral sand on the floor | a thin layer, for its looks | measured; depth by eye |
| Rock | 26 pieces, and small stones under the corals in front | about 30 kg | shape by eye |
| Coralline on the rock | 70 to 90 % from the first day | rocks purple all over | by eye |
| Food | 2.5 g of dry food and 0.6 g of nori a day | many fishes, fed daily | **assumed**: with 1 g the fishes keep their weight, but *Caulastrea* gets thin (0.87 of its normal tissue after 14 days) |

The model has no space for a bed that lies on the glass, so 3 mm of water stay under the sand.

### The water stays as it is

`held_water` in the tank's config puts the water back to its target at every step, as a dosing pump, a skimmer and an algae filter do together without a fault. Carbonate goes in as bicarbonate; what bacteria, animals and corals add or take is made up for. Sugars and the like (DOC), ammonia and nitrite are kept from rising above their values in reef water. pH, oxygen and temperature are free, but a skimmer airs the water: three times an hour the whole tank comes in balance with the air of the room. His is a Deltec SC1455 with 600 L/h of air, and about 900 L/h go through the sump. By solubility that air can carry the CO2 of some 870 L/h of water; that it does so in full is **assumed**. Without a skimmer the pH fell to 7.5 in a day: for each mole of skeleton that corals build, dosed bicarbonate leaves a mole of CO2, about 0.15 mol a day here. His refugium, lit by a lamp of its own, would take up more CO2; it is left out. The pH goes from 7.8 at night to 8.0 by day. Our pH is on the total scale; an aquarium meter (NBS scale) reads 0.14 higher. How much was put in since the tank was built or loaded is counted (`ReefWorld::dosed_mol`).

While the pumps take turns, each new solution of the flow covers whole turns, so setting up this tank takes some minutes.

Such a tank cannot show what the sand or the corals do to the water. For that there are the others.

### The *Euphyllia* touch

The other tanks keep corals a crown apart. Torch, hammer, frogspawn and wall hammer may stand closer to each other here and everywhere: "hammer and frogspawn tolerate each other" is a keepers' rule, and in the pictures of this tank colonies of all of them have grown into one hedge. Full-grown colonies of them are drawn denser than young ones, with 0.4 times the room between their calices (by eye). *Caulastrea* keeps 1.1 times the room of a young one: closer, most heads end up buried in the dark below others.

### Who stands in for whom

Colonies are grown by the same rules as any other coral until they are as large as in the picture. Where a species is not simulated the nearest one takes its place, with branches up to twice as thick:

| In the real tank | In the model |
| --- | --- |
| *Acropora* and other branching corals of the upper half, most not named | *A. tenuis* for the bushy ones, *A. humilis* for the thick fingers, the staghorn for the antlers, one pink *Stylophora*; chosen by eye |
| *Seriatopora* (*S. caliendrum* or *S. hystrix*), pink | *S. hystrix*, magenta |
| Purple brain coral with green mouths, not named | *Favites*; its place on the left rock is a guess |
| *Lobophyllia* | two small ones; their places are a guess |
| Fishes: two tangs, three clownfish, three anthias, two cardinals, a wrasse | as many; which species of tang, cardinal and wrasse is [a guess](reef-fishes.md) |
| Frag rack | left out |

### How much living coral there is

In the front view his bushy corals are so full that little rock shows between them. Measured colonies say how much living surface that is: for *Acropora* other than staghorns and tables 0.837 · D^2.459 cm², for *Seriatopora* 0.831 · D^2.451, for *Stylophora* 0.878 · D^2.413, for staghorns 0.838 · D^2.024, with D the largest width in cm ([Chandler et al. 2024][chan], colonies of 3 to 150 cm). Such an area comes from pictures all around a colony and misses what is hidden between the branches, so it is rather too low.

| When planted | Living area | Published for the same widths |
| --- | --- | --- |
| All colonies of these four kinds, before they filled up | 0.70 m² | 1.43 m² |
| Now | 1.10 m² | 1.42 m² |
| The largest, green *Acropora*, 26 cm wide | 2200 cm² (was 1130) | 2620 cm² |
| The largest *Seriatopora*, 23 cm wide | 1650 cm² | 1820 cm² |
| The two small *Seriatopora* beside it | 270 cm² each | 620 to 680 cm²: **still too thin** |

With `held_water` off, 1 g of food and 2 dKH dosed a day, the fuller corals leave 5.7 mg/L of nitrate on day 14 instead of 6.3, and alkalinity settles at 5.0 dKH instead of 5.4. (That run had 1.0 m² of these four kinds: three of the bushes were put in later.) So the coral mass is not what keeps his nitrate at 0.5 to 1.

The first line is after 14 days in the tank. How they fill up is described with [*Acropora*](acropora.md#growth).

[chan]: https://researchonline.jcu.edu.au/85059/1/Chandler%20et%20al.%202024%20Sci%20Rep.pdf "Sci. Rep. 14, read in December 2026, in part"
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/ "Read in December 2026"
