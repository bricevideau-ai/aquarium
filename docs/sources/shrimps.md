# Shrimps: cleaner, fire, peppermint, coral banded and pistol

Code: `reef-core/src/shrimp.rs` (life), `shrimp_swim.rs` (swimming), `reef-procgen/src/shrimp.rs` and `shrimp_rig.rs` (body, dance).
How to read the tables: [README](README.md#how-to-read-these-pages).

Species: *Lysmata amboinensis* (cleaner), *L. debelius* (fire), *L. wurdemanni* (peppermint), and *Stenopus hispidus* (coral banded shrimp) and *Alpheus bellulus* (tiger pistol shrimp), which have sections of their own.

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

## Coral banded shrimp, *Stenopus hispidus*

What is not listed here works as in *Lysmata*, with the same numbers.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Molts | every 25 days at 28 °C and 40 mm; larger ones wait longer, and so do all in cooler water | every 25.5 ± 2.3 days (females) and 26 ± 4.1 (males) at 26 °C ([Gregati et al. 2010][greg]; numbers from the [thesis][gret]); every 3 to 8 weeks ([Animal Diversity Web][adw]); longer waits and smaller steps in larger ones ([Chockley & St. Mary 2003][choc]) | this species |
| Eggs hatch | after 19.8 days at 28 °C | 22.8 ± 2.1 days at 26 °C (Gregati et al.); 16 days at 28 °C (Animal Diversity Web) | this species; between the two |
| Eggs | 1025 at 40 mm, more in larger ones | about 1025 larvae a brood, females with a carapace of 11.9 mm on average (Gregati et al.); more eggs in larger ones (Chockley & St. Mary) | this species; total length worked out from the carapace |
| Largest | 62 mm | 60 to 62 mm (Animal Diversity Web) | this species |
| Sexes | male or female for life, only females carry eggs | the same (all of the above) | this species |
| Lives in | pairs of one male and one female; one that has just molted near another of its sex is killed, one time in two | pairs that stay together; fights within a sex (Animal Diversity Web) | this species; the chance is that of *Lysmata* |
| Room | 0.5 m around its home, it walks and does not swim to places | not seen to move more than 0.5 m (Animal Diversity Web) | this species |
| Kills other shrimps | those in reach that have just molted and are not 1.3 times its length, one time in two | aquarium keepers only ([Tropical Fish Hobbyist][tfh]) | hobby; both numbers assumed |
| Hunts | *Stomatella*, *Collonista*, small hermit crabs | small snails and hermit crabs, sometimes (same) | hobby |
| Active | a tenth as much by day as by night | nocturnal (same; Animal Diversity Web) | this species; the tenth is assumed |

**Assumed**: breeding from 32 mm on. Colours and proportions were judged from photos of wild animals on iNaturalist.

Not modelled: picking parasites off fishes and regrowing lost claws.

## Tiger pistol shrimp, *Alpheus bellulus*

Code: `shrimp_den.rs` (what it does in the burrow), `burrow.rs` (the burrow, [shared with the gobies](more-reef-fishes.md#the-burrow-of-the-goby)). What is not listed here works as in *Lysmata*, with the same numbers.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Largest | 50 mm from the eyes to the end of the tail | 4 to 5 cm without the antennae ([Wikipedia][wiki]) | this species |
| How fast it digs | an animal of 42 mm carries out 1.0 mL of sand a minute, as length³, by daylight: its burrow of 0.5 L is done in under two days | five animals with a carapace of 13 to 19 mm made burrows of 0.16 to 0.26 L, 31 to 36 cm long and 4.4 to 5.5 cm deep, in coral sand 7 cm deep; the volume grew more slowly after 90 minutes, and most were done after 210 ([CT scans, 2022][ct]) | this species, 0.2 L in three hours; body length worked out from the carapace. They had no goby and dug under a plate |
| Shape of the burrow | that of a goby's: a chamber below a rock and a ramp, with room for a goby of 7.8 cm | a tunnel 13 to 16 mm wide, straight or branched (same); openings near stones and shells | **simplified**: the sand is a surface, which can hold no tunnel in the open |
| A load | 0.5 mL with its pores (length³), pushed ahead with the claws, two or three times a minute | it pushes the sand out (watched by many; no numbers found) | assumed, to fit the rate |
| Lives with | the first of the watchman gobies in the tank, or alone; two shrimps share one burrow | *Cryptocentrus cinctus* among others ([Wikipedia][wiki], [LiveAquaria][la]); *C. cinctus* and *C. leptocephalus* carry food into the burrow for their shrimps ([Coral Reefs, 2014][cr]) | this species |
| Who digs | the shrimp; the goby stops digging and keeps guard | the same (all of the above) | this species |
| When it comes out | by day, and only while a goby is at the burrow and at ease; it runs in when the goby takes fright or goes to bed. The goby lies on the ramp with its tail to the way in, and the shrimp walks around it. Alone, it comes out by day | the shrimp comes out after the goby, and only if some part of the fish, mostly its tail, is on or in the entrance ([field study][dje]) | **another species**, *A. djeddensis* with *Ctenogobiops feroculus* |
| Antenna | on the tail of the goby, when that is near | kept on the goby while it works outside ([reefs.com][rs]) | several species |
| Food | what drifts by, waste and leftovers within 10 cm of the way in | small invertebrates, detritus, algae and carcasses near the burrow; what the goby brings, and its droppings ([Wikipedia][wiki]) | this species; what the goby brings is left out |

**Assumed**: breeding from 30 mm on, 500 eggs at 40 mm that hatch after 20 days, a molt every 20 days, male or female for life, pace, rests and all other times. Its fresh mass is reckoned as that of the slender *Lysmata*, too little for so stout an animal. Colours and proportions were judged from photos of wild animals on iNaturalist.

Not modelled: the shot of the large claw and what it kills with it, closing the entrance at night, and propping it up with shells and stones. The goby's side, with the tail that warns the shrimp, is [here](more-reef-fishes.md#the-burrow-of-the-goby).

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
- Read in December 2026 for *Stenopus*: [thesis with the study of Gregati et al.][gret] (Portuguese, UNESP); [Animal Diversity Web][adw]; [Tropical Fish Hobbyist][tfh]
- Abstract: [Gregati et al. 2010][greg], Aquaculture 306, 185–190; [Chockley & St. Mary 2003][choc], J. Crustac. Biol. 23(4); [Tziouveli 2011][tzio], thesis, James Cook University, doi 10.25903/31gp-e807; [Emmerson 1985][emme], Comp. Biochem. Physiol. A 81, 71–78, doi 10.1016/0300-9629(85)90269-5; [Arnott, Neil & Ansell 1998][arno], J. Exp. Biol. 201, 1771–1784

[wiki]: https://en.wikipedia.org/wiki/Tiger_pistol_shrimp
[ct]: https://www.ncbi.nlm.nih.gov/pmc/articles/PMC9423611/
[la]: https://www.liveaquaria.com/PIC/article.cfm?aid=336
[cr]: https://link.springer.com/doi/10.1007/s00338-014-1143-4
[dje]: https://core.ac.uk/download/218562365.pdf
[rs]: https://reefs.com/magazine/aquarium-fish-sharing-a-small-house-without-conflicts-the-pistol-shrimp-and-the-shrimpgoby-s-life/
[greg]: https://ri.conicet.gov.ar/handle/11336/16580
[gret]: https://repositorio.unesp.br/bitstreams/232b517a-dc33-460f-a91d-2c7e5d78014e/download
[adw]: https://animaldiversity.org/accounts/Stenopus_hispidus/
[choc]: https://bioone.org/journals/journal-of-crustacean-biology/volume-23/issue-4/C-2392/EFFECTS-OF-BODY-SIZE-ON-GROWTH-SURVIVORSHIP-AND-REPRODUCTION-IN/10.1651/C-2392.full
[tfh]: https://tfhmagazine.com/articles/saltwater/candy-cane-crustaceans-keeping-coral-banded-shrimp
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
