# Lysmata shrimps: cleaner, fire and peppermint

Code: `reef-core/src/shrimp.rs` (life), `shrimp_swim.rs` (swimming), `reef-procgen/src/shrimp.rs` and `shrimp_rig.rs` (body, dance).
How to read the tables: [README](README.md#how-to-read-these-pages).

Species: *Lysmata amboinensis* (cleaner), *L. debelius* (fire), *L. wurdemanni* (peppermint).

## Life

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Eggs | 1144 at 42.9 mm, more in larger ones | [Tziouveli 2011][tzio], thesis (numbers taken from the full text; the summary confirms that large ones make about 3 times as many larvae) | *L. amboinensis* |
| Size at which it breeds | 37 mm | becomes male and female at once at 37.1 mm (same) | *L. amboinensis*; other two assumed |
| Eggs hatch | after 13 days at 28 °C | 12 to 13 days (same, full text) | *L. amboinensis* |
| Most it eats | 3.5% of its fresh mass a day (dry food) | same thesis, full text | *L. amboinensis* |
| Molts | every 15 days at 28 °C for 45 mm, slower when cooler | 0.049 to 0.065 a day, about every 15 days, **at 24 to 25 °C** ([Wong & Michiels 2011][wong]); the eggs of others hatched after 13 days at 28 °C and the molt followed within a day, so about every 14 days there ([embryonic development study][embr]); 18.3 to 20.8 days in Fiedler's animals (quoted by Wong & Michiels) | *L. amboinensis*. At this tank's 25.5 °C the model gives about 18 days, within the published 15 to 21 |
| Crowds | in a group of more than two, a freshly molted one is killed, one time in two | all 30 deaths followed a molt; trios and quartets shrank to pairs (same) | *L. amboinensis*; the chance and the same rule for *L. debelius* are assumed |
| Mating | right after a molt, any two grown ones | seen in 20 of 23 molts, both sexes in one animal ([Bauer & Holt 1998][baue]) | *L. wurdemanni* |
| Breathing | rises with mass^0.832, 3 times per 10 °C | mass^0.832; Q10 from 2.98 at 30 °C to 4.70 at 15 °C ([Emmerson 1985][emme]) | **another shrimp**, *Palaemon pacificus* |
| Activity | more by night | Vaughan et al. 2018 ([PubMed 30228312](https://pmc.ncbi.nlm.nih.gov/articles/pmid/30228312), not reread) | *L. amboinensis* |
| Larvae | hatch and are lost | drift for 5 to 6 months (Fletcher et al. 1995, not opened) | *Lysmata* |
| Eats *Stomatella* | all three | aquarium keepers only ([Ultimate Reef](https://www.ultimatereef.net/threads/peppermint-shrimp-is-eating-stomatellas.714455/), [Manhattan Reefs](https://www.manhattanreefs.com/forum/advanced-reefs/90349-what-eats-stomatella-snails-1.html)) | hobby |

**Assumed**: fresh mass 0.0085 × length³ (g, cm), tissue composition, 2% lime, how much drifting food and detritus it catches, shares digested (75% drifting food, 45% detritus, 85% flesh), one hunt every four days when hungry, snails longer than 30% of the shrimp often escaping, death at half its normal tissue.

## Dance and signals

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Hungry ones dance about twice as much | yes | 464 against 227 counts in 70 minutes ([Becker et al. 2005][beck]) | **another cleaner shrimp**, *Urocaridella* |
| Rocking the front legs | quick, back and forth | *L. amboinensis* does it mostly towards predatory fish; cleaning followed in 45% of those cases ([Caves et al. 2019][cav19]) | this species |
| Speed and width of both | 1.15 sways and 3 leg beats a second | – | judged by eye |
| Fish within about 10 cm | see [firefish](firefish.md) | *Ancylomenes pedersoni* ([Caves et al. 2018][cav18]) | another cleaner shrimp |

## Swimming (viewer only)

None of these was measured on *Lysmata*.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Speed | 1.7 body lengths a second | about 7 cm/s ([Lou et al. 2024][lou]); 2.2 lengths a second for an animal of 31 mm, a length we could not confirm | *Palaemon vulgaris* |
| Swimming legs | 7 beats a second, 80° strokes | 6 beats at 6 °C and 9 at 20 °C, 60 to 90° ([Herrera-Amaya et al. 2025][herr]) | *Palaemon vulgaris*, cooler water |
| Tail flick | 12 cm, 1.2 m/s at first | 0.4 to 1.1 m/s on average, 0.7 to 1.8 at most, animals of 11 to 69 mm ([Arnott et al. 1998][arno]); about 15 cm ([Daniel & Meyhöfer 1989][dani], not reread) | *Crangon crangon*; *Pandalus danae* |

## Open doubts

- Whether cleaner shrimps can wipe out *Stomatella* rests on the assumed 30% limit.
- Respiration of any *Lysmata*.
- Not modelled: eating *Aiptasia*, regrowing legs.

## References

- Read in December 2026: [Wong & Michiels 2011][wong], Front. Zool. 8, 30; [Bauer & Holt 1998][baue], Mar. Biol. 132, 223–235; [Becker, Curtis & Grutter 2005][beck], Curr. Biol. 15, 760–764; [Caves, Chen & Johnsen 2019][cav19], Biol. Lett. 15, 20190534; [Caves, Green & Johnsen 2018][cav18], Proc. R. Soc. B 285, 20180800; [Herrera-Amaya et al. 2025][herr], arXiv 2504.04236; [Lou, Tack, Wilhelmus & Li 2024][lou], ASME IMECE2024; [Embryonic development of *Lysmata amboinensis*][embr]
- Abstract: [Tziouveli 2011][tzio], thesis, James Cook University, doi 10.25903/31gp-e807; [Emmerson 1985][emme], Comp. Biochem. Physiol. A 81, 71–78, doi 10.1016/0300-9629(85)90269-5; [Arnott, Neil & Ansell 1998][arno], J. Exp. Biol. 201, 1771–1784

[tzio]: https://researchonline.jcu.edu.au/40038
[wong]: https://doi.org/10.1186/1742-9994-8-30
[baue]: https://research.nhm.org/pdfs/31515/31515.pdf
[embr]: https://www.researchgate.net/publication/346219283_Embryonic_development_of_marine_ornamental_shrimp_Lysmata_amboinensis_De_Man_1888
[emme]: https://www.sciencedirect.com/science/article/pii/0300962985902695
[beck]: https://doi.org/10.1016/j.cub.2005.02.067
[cav19]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6769148
[cav18]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6030538/
[lou]: https://par.nsf.gov/servlets/purl/10613166
[herr]: https://arxiv.org/html/2504.04236v1
[arno]: https://pure.uhi.ac.uk/en/publications/tail-flip-mechanism-and-size-dependent-kinematics-of-escape-swimm/
[dani]: https://cob.silverchair.com/jeb/article/143/1/245/5919/Size-Limits-in-Escape-Locomotion-of-Carridean
