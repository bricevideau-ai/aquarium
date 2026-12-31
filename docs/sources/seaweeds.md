# Halimeda, Caulerpa, Chaetomorpha, Gracilaria, sea lettuce and bubble algae

Code: `reef-core/src/seaweed_traits.rs` (one sheet of numbers per species), `reef-core/src/seaweed.rs` (what they do with them), `reef-procgen/src/seaweed.rs` (bodies).
How to read the tables: [README](README.md#how-to-read-these-pages). *Sargassum* has its own table in [algae.md](algae.md).

All rates are per gram of dry mass without lime. Where a paper gives fresh mass or oxygen, we took 6% dry mass for *Caulerpa* and one CO2 for each O2. A species wins or loses against the others only by these numbers: they shade each other, share the water and the ground, and are eaten.

## Growth and tissue

| Species | Fastest growth in the model (per day) | Published | Nitrogen: least, enough, full (% of dry mass) | Published | Basis |
| --- | --- | --- | --- | --- | --- |
| *Halimeda opuntia* | 0.055, of which 0.010 is lost again | Growth 22 to 45% slower at an aragonite saturation of 0.7 to 1.4 than at 3 ([Frontiers 2022][hal22]) | 1.0, 2.7, 4.0 | 1.3 to 1.4 of the mass with lime, which is 3.7 to 4 without; 0.7 to 1.0 in another set ([PANGAEA 847446][hal13]) | tissue measured, growth **assumed** |
| *Caulerpa racemosa* | 0.090 | as *C. prolifera* | 1.7, 5.2, 6.0 | as *C. prolifera* | another species |
| *Caulerpa prolifera* | 0.090 | 0.09 at most with nitrogen to spare; 0.05 reached ([MEPS 298:101][prol]) | 1.7, 5.2, 6.0 | 1.71 least, 5.2 critical (same) | this species |
| *Chaetomorpha linum* | 0.12 | growth and stores of the plants of the Peel-Harvey Estuary ([Lavery & McComb 1991][lav]) | 0.6, 1.2, 3.5 | critical 1.2 (same) | this species |
| *Gracilaria* | 0.075 | 0.040 to 0.057 in *G. tenuistipitata* ([PMC4192001][gten]), 0.035 in *G. pacifica* ([Naldi & Wheeler 2002][naldi]) | 0.8, 2.0, 5.0 | 4 to 6 when full (Naldi & Wheeler 2002) | relatives |
| *Ulva lactuca* | 0.20 | 0.043 to 0.155 ([Hawaii][ulva]) | 0.8, 2.0, 5.0 | 1.1 to 3.3 (same) | this species |
| *Valonia ventricosa* | 0.055 | – | 0.8, 1.3, 1.7 | its relative *Dictyosphaeria* stores little nitrogen and needs about 1 µmol/L in the water ([MEPS 145:95][dict]) | **assumed** after a relative |

The fastest growth is that of tissue with all it needs. In moderate light (about 100 µmol/m²/s at midday) and 10 µmol/L nitrate the model gives, over the first ten days: *Ulva* 10% a day, *Gracilaria* 4%, *Chaetomorpha* 3 to 4%, *Halimeda*, *Valonia* and *C. prolifera* 2.5 to 3%, *C. racemosa* 2%. `cargo run --release -p reef-core --example seaweed_growth` prints it, and `tests/seaweeds.rs` checks that it stays within the published ranges.

Phosphorus shares, carbon shares (30 to 40%) and the critical phosphorus of *Caulerpa* and *Valonia* are **assumed**; those of *Chaetomorpha* (critical 0.05%) and *Ulva* (0.025%) are from Lavery & McComb 1991.

## Light

| Species | Photosynthesis at most, breath (µmol C/g/h) | Light where it saturates (Ik, µmol/m²/s) | Published | Basis |
| --- | --- | --- | --- | --- |
| *Halimeda* | 290, 30 | 100 | 290 is the mean of tropical seaweeds, 3.5 mg C/g/h, range 1.3 to 4.6 ([Smithsonian][trop]) | group mean |
| *C. racemosa* | 230, 29 | 100 | net 7.5 to 12 and breath 1.2 to 1.8 µmol O2/g fresh/h, Ik 99 to 230 ([Scientia Marina 1302][race]) | this species |
| *C. prolifera* | 200, 24 | 45 | 1.2 to 5.6 and 0.2 to 1.1 mg O2/g/h (38 to 176 and 5 to 33 µmol), Ik 11 to 52 through the year ([Oecologia aquatica][prolp]) | this species; the gross rate is a little above the highest net one |
| *Chaetomorpha* | 420, 30 | 90 | – | from its fastest growth; **assumed** |
| *Gracilaria* | 290, 22 | 150 | Ik 380 to 480 in full sun (Smithsonian) | group mean; lower Ik **assumed** for the dimmer light of a tank |
| *Ulva* | 600, 45 | 55 | growth saturated at 55 (Lavery & McComb 1991) | rate from its fastest growth; Ik this species |
| *Valonia* | 150, 14 | 100 | *Dictyosphaeria* 110 to 290, Ik 320 to 370 (Smithsonian) | relative; lower Ik **assumed** |

Leaf areas of 0.004 to 0.03 m²/g are **assumed**. That of *Halimeda* follows from discs 0.5 mm thick, those of *Chaetomorpha* and *Ulva* count that light shines through them. Fronds dim the light as leaves do (as for *Sargassum*), also for the corals and algae below. The shade of corals dims them.

## Food from the water

| Species | Ammonium: fastest uptake (µmol/g/h), half at (µmol/L) | Nitrate | Phosphate | Basis |
| --- | --- | --- | --- | --- |
| *Halimeda* | 12, 3 | 6, 3 | 0.6, 0.5 | **assumed** |
| *Caulerpa* | 40, 10 | 20, 10 | 2, 1 | **assumed** |
| *Chaetomorpha* | 62, 14 | 17, 14 | 21.5, 10.4 | slopes of 4.4 and 1.2 L/g/h and the phosphate pair from Lavery & McComb 1991 |
| *Gracilaria* | 30, 15 | 37, 61.5 | 2, 1.5 | nitrate from *G. tenuistipitata* (PMC4192001), the rest **assumed** |
| *Ulva* | 35, 20 | 15, 10 | 8.8, 3.65 | ammonium slope and phosphate from Lavery & McComb 1991, nitrate **assumed** |
| *Valonia* | 8, 2.5 | 4, 5 | 0.4, 0.4 | **assumed** so that it needs about 1 µmol/L |

Slow water limits uptake as for *Sargassum*. A tenth of the sugar leaks out, dead tissue rots at 3% a day.

## Lime of Halimeda

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Share of lime in dry mass | 65% | 56 to 70% in new segments of *H. discoidea* ([Peach 2016][peach]), 75 to 83% in *H. tuna* ([Vroom 2003][vroom]); organic carbon to 17.8% in *H. opuntia* (Frontiers 2022) | measured |
| Effect of aragonite saturation Ω | growth goes with Ω/(Ω + 1), 1 at Ω = 3 | 22 to 45% slower at 0.7 to 1.4 (Frontiers 2022) | fitted; it gives 45 and 22% |
| Where the lime goes | dead segments fall as sand and are not followed further; they do not dissolve | *Halimeda* makes reef sand | simplified |

It takes one calcium and two alkalinity for each lime, like a coral.

## Spreading and dying

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| *Caulerpa* | a runner reaches a new spot 2 to 5 cm away, on rock, crust or sand | runners grew 0.4 to 1.9 cm a day ([NOAA][noaa]) | pace **assumed** within that |
| *Halimeda*, *Gracilaria*, *Chaetomorpha* | pieces take hold 3 to 24 cm away | they spread by pieces | distances **assumed** |
| *Ulva*, *Valonia* | spores settle within 40 and 5 cm, best on bare lit rock | – | **assumed** |
| Spawning of *Caulerpa* and *Halimeda* | each morning a grown plant has 1 chance in 330 to turn into gametes; one tuft in ten is left, the rest rots within days and takes oxygen | 3 to 5% of the plants of a species on one morning, up to 15 to 20%; they die of it, *Caulerpa* is gone within a day ([Clifton 1997][clif]) | event measured, chance through the year **assumed** |
| Full size of a tuft | 5.5 cm (*C. racemosa*), 11 cm (*C. prolifera*), 9 cm (*Halimeda*), 15 cm (*Gracilaria*, *Ulva*), 18 cm (*Chaetomorpha* ball), 2.5 cm (*Valonia*) | – | from photographs; masses **assumed** |

## Who eats them

Share of the appetite for the best food, all **assumed** in number, in this order: urchins eat *Gracilaria* first (as *Tripneustes* did in [PeerJ 1235][trip]), then *Ulva*; tangs *Ulva* and *Gracilaria* (tangs in Hawaii take *Gracilaria* and some *Dictyosphaeria*, [thesis][tang]); emerald crabs *Ulva*, bubble algae and *Gracilaria*. *Halimeda* is hardly touched, as in the sea ([PMC9075691][halg]). *Caulerpa* and *Chaetomorpha* are in between. That emerald crabs eat bubble algae was tested ([Figueiredo][figu]), but no rate is given; in the model they still up to half of their appetite with seaweeds that they find within 4 cm at night.

## Bodies

Drawn after photographs of wild plants on [iNaturalist](https://www.inaturalist.org); no picture is copied here. Discs of *Halimeda* 7 mm, grapes of *C. racemosa* 4 mm, blades of *C. prolifera* up to 11 × 1.9 cm, threads of *Chaetomorpha* 0.5 mm, branches of *Gracilaria* 2 to 3.5 mm thick.

## What is missing

- *Valonia* bubbles do not burst and shed spores when a crab opens them, as keepers report.
- No *Caulerpa* poison: fishes that eat it are not harmed.
- The epiphytes that grow on old fronds.

## References

Read in December 2026, unless noted.

- [*Halimeda opuntia* under low aragonite saturation, *Frontiers in Marine Science* 2022][hal22]
- [Composition of *Halimeda opuntia* with added nitrate and phosphate, PANGAEA 847446][hal13]
- [Peach 2016, calcification of *Halimeda discoidea*][peach]
- [Vroom et al. 2003, field biology of *Halimeda tuna*][vroom]
- [*Caulerpa prolifera*: growth against nitrogen, *Marine Ecology Progress Series* 298][prol] (abstract)
- [*Caulerpa prolifera*: photosynthesis through the year, *Oecologia aquatica*][prolp]
- [*Caulerpa racemosa*: photosynthesis and biomass, *Scientia Marina*][race]
- [Growth of *Caulerpa* runners in Salt River Canyon][noaa]
- [Lavery & McComb 1991, *Chaetomorpha linum* and *Ulva rigida*][lav]
- [*Gracilaria tenuistipitata*: growth and nitrate uptake][gten]
- [Naldi & Wheeler 2002, *Ulva* and *Gracilaria pacifica*][naldi]
- [Bloom-forming and other seaweeds of Hawaii with added nutrients][ulva]
- [Nutrients and *Dictyosphaeria cavernosa*, *Marine Ecology Progress Series* 145][dict] (abstract)
- [Photosynthesis of tropical seaweeds, Smithsonian repository][trop]
- [Clifton 1997, mass spawning of green algae on coral reefs][clif]
- [Feeding of *Tripneustes gratilla* on invasive algae, *PeerJ* 1235][trip]
- [Feeding of Hawaiian tangs][tang]
- [Grazing on *Halimeda*][halg]
- [Figueiredo, emerald crabs and bubble algae][figu]

[hal22]: https://www.frontiersin.org/articles/10.3389/fmars.2022.968740
[hal13]: https://doi.pangaea.de/10.1594/PANGAEA.847446
[prol]: https://www.int-res.com/abstracts/meps/v298/p101-114
[lav]: https://core.ac.uk/download/77129686.pdf
[gten]: https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4192001/
[naldi]: https://biomar.fciencias.unam.mx/Sobretiros/informacion2019/1LITERATURANUTRIENTESBAJOANALISIS/Naldi2002.pdf
[ulva]: https://seaweedecologylab.ucsd.edu/wp-content/uploads/sites/439/2010/09/Responses-of-bloom-forming-and-non-bloom-forming-macroalgae-to-nutrient-enrichment-in-Hawaii-USA.pdf
[dict]: https://www.int-res.com/abstracts/meps/v145/p95-108
[trop]: https://repository.si.edu/server/api/core/bitstreams/21367d70-5ec7-4f21-a1c7-b655e98cb54a/content
[race]: https://scientiamarina.revistas.csic.es/index.php/scientiamarina/article/download/1302/1383/1361
[prolp]: https://revistes.ub.edu/index.php/oecologiaaquatica/article/view/26992/28044
[peach]: https://core.ac.uk/download/51094498.pdf
[vroom]: https://seaweedecologylab.ucsd.edu/wp-content/uploads/sites/439/2010/09/Halimeda-nat-hist.pdf
[noaa]: https://www.aoml.noaa.gov/general/lib/CREWS/Cleo/St.%20Croix/salt_river88.pdf
[clif]: http://clifton.webhost.lclark.edu/Clifton-Sci97.pdf
[trip]: https://peerj.com/articles/1235
[tang]: https://core.ac.uk/download/10598341.pdf
[halg]: https://www.ncbi.nlm.nih.gov/pmc/articles/PMC9075691/
[figu]: https://core.ac.uk/download/51077288.pdf
