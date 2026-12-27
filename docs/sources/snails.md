# Snails: Trochus, ceriths, Stomatella, dove snails, Nassarius

Code: `reef-core/src/snail_life.rs` (life, one `SnailTraits` per species), `ecology.rs` (moving and grazing), `reef-procgen/src/` (shells and bodies).
How to read the tables: [README](README.md#how-to-read-these-pages).

## From sources

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| *Trochus*, shell growth | 2.5 mm a month at best | 2.27 to 2.57 mm a month on a reef flat ([Castell Perez 1996][cast], thesis) | young *Trochus niloticus* |
| Ceriths, eggs | hatch after 16 days as crawling young | *Cerithium moniliferum*: 1500 to 2000 eggs a mass, 16 days, 225 µm, 431 µm two months later, no drifting stage ([Cannon 1975][cann]) | this genus |
| Ceriths, hidden youth | 75 days, then about 4 mm long | a fraction of a millimetre for months (same) | length assumed |
| *Stomatella*, size | shell 14 mm, animal to 25 mm | *S. impertusa* to 25 mm, active at night, no lid ([CIESM atlas][cies]); shells of *S. varia* 6 to 17 mm (source not recorded) | related species |
| *Stomatella*, spawning | nights around full moon, young appear after 30 days | [Saltwater Aquarium Blog](https://www.saltwateraquariumblog.com/stomatella-snail-care-guide/) | hobby |
| Dove snail, eggs | hatch after 33 days as crawling young | *Columbella mercatoria*: domes of 2 × 3 × 2.5 mm, 16 to 27 eggs, of which 4 to 8 young crawl out after 33 days ([Bandel][band]) | this species |
| Dove snail, eggs per dome | 3 to 9 | 6 to 7 in *Euplica* in tanks ([Coral Ever After](https://coraleverafter.org/?p=986)); 3 to 5 in the project owner's tank | hobby, **differs from Bandel** |
| *Nassarius*, hunger | loses 1.2% of its tissue a day at rest | *N. conoidalis* and *N. siquijorensis* survived 8 to 32 days without food, breathing less ([starvation study 2011][nass], abstract) | relatives |
| *Nassarius*, behaviour | buried with the siphon out, comes up for food | [LiveAquaria](https://www.liveaquaria.com/blogs/species-spotlight/nassarius-sp-snails), [Goemans in TFH](https://www.tfhmagazine.com/articles/saltwater/nassarius-arcularius) | hobby |
| *Nassarius* and *Trochus* do not breed | yes | their larvae drift in the plankton | general knowledge |

## Assumed

No published figures were found for these, except what Trochus and ceriths eat (below the table). They were chosen so that numbers behave as aquarium keepers describe.

| What | Trochus | Cerith | Stomatella | Dove snail | Nassarius |
| --- | --- | --- | --- | --- | --- |
| Shell of a grown one (mm) | 19 | 24 | 14 | 13 | 21 |
| Dry tissue (g) | 0.12 | 0.05 | 0.10 | 0.02 | 0.08 |
| Upkeep (share of tissue per day) | 2% | 2% | 2% | 2% | 1.2% |
| Most it eats (share of tissue per day) | 24% | 24% | 19% | 10% | 300%, rarely |
| Food absorbed | 50% | 50% | 50% | 50% | 70% |
| Ground grazed a day (cm²) | 350 | 200 | 800 | 120 | 80 |
| Growth of the shell at best (mm/month) | 2.5 (measured) | 2.0 | 2.1 | 2.0 | 1.5 |
| Days between clutches | – | 30 | 20, at full moon | 10 | – |
| Young that survive per clutch | – | 1.5 | 3 | 4 | – |

The most a Trochus or cerith eats follows from *Turbo sarmaticus*: 40 to 45 mm animals given soft algae without limit ate 8.1 to 9.5% of their dry body weight a day at 20 °C ([Foster & Hodgson 1998][turbo]). Scaled to our size (mass to the power −1/4, about 1.5 g of dry flesh against 0.12 g, itself **estimated** from shell length) and to 25.5 °C (doubling per 10 °C), that is about 24%. Their digestibility was 9 to 75%, depending on the alga. Full snails go on eating at 30% of this and pass the surplus undigested (**assumed**).

Also assumed: death below 40% of the normal tissue, weakness below 70%, every other snail a female, 40% of the food sinking in pieces at 18:00 while *Nassarius* are kept, pieces crumbling within a day, and a sense of smell reaching about 45 cm.

## Sources that disagree

- **Do *Stomatella* lay egg capsules?** [Reef Builders](https://reefbuilders.com/2024/01/24/stomatella-snails-are-the-unsung-heroes-of-clean-up-crew/) and Coral Ever After say they spawn into the water; one keeper on [Reef2Reef](https://www.reef2reef.com/threads/snail-egg-id.405016/) found capsules that turned out to be theirs. The model spawns into the water.
- **Ceriths.** Houbrick 1984 (Am. Malacol. Bull. 2, 1–20) reports both direct development and drifting larvae within *Cerithium*. The model follows the species with direct development.

## Open doubts

- Dry tissue, food needs and grazed area of any of the five species.
- How many young survive in a tank, and how often the dove snails lay.
- Not modelled: *Trochus* breeding (keepers report it), *Stomatella* dropping its tail, old age, clogged pumps, harm from hydrogen sulfide to buried snails.

## References

- Read in December 2026: [Cannon 1975][cann], Pac. Sci. 29, 353–359; [Castell Perez 1996][cast], thesis, James Cook University; [CIESM atlas][cies]; [Bandel, Spawning and development of some Columbellidae from the Caribbean Sea of Colombia][band], The Veliger 16(3), from p. 271
- Read: [Foster & Hodgson 1998, Consumption and apparent dry matter digestibility of six intertidal macroalgae by *Turbo sarmaticus*][turbo], Aquaculture, Tables 2 and 3
- Abstract: [Effects of starvation on the physiology and foraging behaviour of two subtidal nassariid gastropods][nass], J. Exp. Mar. Biol. Ecol. 409, 53–61, 2011; [Houbrick 1984](https://repository.si.edu/bitstream/handle/10088/6218/sms_houbrick_1984.pdf)
- Shapes, not reread: [Marine Species Identification Portal](https://ns-mollusca.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=121666), [Trochidae](https://eol.org/pages/2395/articles), [*Cerithium echinatum*](https://api.eol.org/pages/52589503/articles)

[cann]: https://core.ac.uk/download/5094135.pdf
[cast]: https://researchonline.jcu.edu.au/24099/2/02whole.pdf
[cies]: https://www.ciesm.org/atlas/Stomatellaimpertusa.html
[band]: https://archive.org/download/biostor-129082/biostor-129082.pdf
[nass]: https://scholars.cityu.edu.hk/en/publications/effects-of-starvation-on-the-physiology-and-foraging-behaviour-of/
[turbo]: https://www.sciencedirect.com/science/article/abs/pii/S0044848698003159
