# Snails: Trochus, Astraea, spiny star snail, Turbo, ceriths, Stomatella, dove snails, Nassarius, Collonista; hermit crabs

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

A snail walks on until it has passed over as much ground in a day as the table says, some of it twice. Before December 2026 it went over one spot of rock in ten minutes, and since the spots are only some 4 mm wide, a *Trochus* could not reach its 350 cm².

Also assumed: death below 40% of the normal tissue, weakness below 70%, every other snail a female, 40% of the food sinking in pieces at 18:00 while *Nassarius* are kept, pieces crumbling within a day, and a sense of smell reaching about 45 cm.

## Collonista

Tiny top-shells that come with live rock. A tank starts without them. They use the same code as the other snails.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Size | 4.5 mm, at most 6 mm | up to 6 mm ([Shimek 2004][shim]); many below 3 mm ([Aquatic Community][aqco]) | hobby authors |
| Activity | in the shade of the rock by day, on rock and glass at night | nocturnal (same); cover every surface at night ([Coral Ever After](https://coraleverafter.org/?tag=collonista)) | hobby authors |
| Food | biofilm and diatoms, less turf | eat diatoms ([Shimek 2004][shim]) | hobby author |
| Breeding | spawn into the water on any night, young appear after 30 days, 1 mm long | "reproduce well in aquaria" ([Shimek 2004][shim]); short drifting stage ([Aquatic Community][aqco]) | times and size **assumed** |

**Estimated** from *Trochus*: 1.6 mg of dry tissue (length cubed), upkeep of 5.9% and a ration of 70% of the tissue a day (mass to the power −1/4), 14 cm² grazed a day (mass to the power 3/4).

**Assumed**: 1 mm of growth a month at best, a clutch every 20 days, two surviving young a clutch. In a tank with plenty of food, ten become over thirty within 100 days, and none lives through 40 days without food (`tests/snails.rs`).

The shell (round, cream with red-brown streaks), the pale body and the white lid are drawn from descriptions, without measurements.

## Astraea and Turbo

*Lithopoma tectum* (the "Astraea" of the shops) and *Turbo fluctuosus* use the code of *Trochus* too.

| What | Astraea | Turbo | Published | Basis |
| --- | --- | --- | --- | --- |
| Shell when bought | 24 mm | 34 mm | - | hobby |
| Largest shell | 62 mm | 85 mm | [63 mm][wast]; [25 to 86 mm][wtur] | these species |
| Dry flesh | 0.24 g | 0.69 g | - | **estimated** from *Trochus* by length cubed |
| Upkeep a day | 1.7% | 1.3% | - | **estimated** from *Trochus*, mass to the power −1/4 |
| Most it eats a day | 20% of its flesh | 15.5% | 8.1 to 9.5% of 1.5 g at 20 °C in *Turbo sarmaticus* ([Foster & Hodgson 1998][turbo]), about 14 to 16% at 25.5 °C and the mass of ours | the same genus for *Turbo* |
| Ground grazed a day | 590 cm² | 1300 cm² | - | **estimated** from *Trochus*, mass to the power 3/4 |
| Folds on a whorl | 23 | - | [about 23][wast] | this species |
| Life once grown | 2.5 years | 1.5 years | 2 to 3 and 1 to 2 years ([Aquarium Breeder][ablives]) | hobby, sources not named |
| Growth of the shell at best | 1.5 mm a month | 2.5 mm a month | - | assumed |

*Turbo* takes hair algae more readily than *Astraea*, as keepers report; how much more is **assumed**. Neither breeds here. Not modelled: an *Astraea* on its back that cannot right itself.

Their shells are drawn from photos of wild ones on [iNaturalist](https://www.inaturalist.org), by eye.

## Spiny star snail

*Lithopoma phoebium*, the long-spined "Astraea" of the shops, picked from the project owner's photo of one. It lives as *Astraea* does, with the figures of *Trochus* where size matters.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Shell when bought | 25 mm across with its spines | 13 to 25 mm ([LiveAquaria][lasp]) | hobby, this species |
| Largest shell | 75 mm | 70 mm ([Bailey-Matthews museum][bmsm]), 76 mm ([Animalia][anph]) | this species |
| Spines on a whorl | 12 | 12 to 17, triangular, worn down in some (same museum) | this species |
| Food | films, turf and hair algae; hair algae as readily as *Trochus* | prefers hair algae, also takes cyanobacteria and diatoms ([LiveAquaria][lasp]) | hobby; amounts **assumed** |
| Dry flesh, upkeep, ration, ground grazed | those of *Trochus* | - | **estimated**: without its spines it is about as wide |
| Growth, life once grown | those of *Astraea* | - | assumed |

It does not breed here. Not modelled: like *Astraea*, it can hardly right itself when it lies on its back. The shell is half as high as it is wide with its spines, measured in the owner's photo. The length and lift of the spines and the colours are drawn by eye from that and from photos of wild ones on [iNaturalist](https://www.inaturalist.org).

## How the shell sits on the animal

All these snails coil to the right, as nearly all snails do: with the tip up and the opening towards you, the opening is on the right. Until the end of December 2026 the model drew them mirrored.

In *Trochus*, *Astraea*, the spiny star snail and *Collonista* the lip slants strongly and lies over the head like the brim of a hat. Only the tentacles, the eyes on their stalks and the end of the snout show, and the foot is shorter than the shell is wide. In *Turbo* the tip points back and the mouth lies flat along the foot. The dove snail, *Nassarius* and the ceriths carry the shell lengthwise, its front end over the head.

This follows five pictures from the project owner: a *Trochus*, an *Astraea* (thin dark lines on pale skin, ringed tentacles, dark eyes at the end of pale stalks), a *Turbo*, a dove snail and a *Nassarius*; and photos of crawling *Calliostoma annulatum*, a related top snail, on [iNaturalist](https://www.inaturalist.org). Angles, heights and colours are set by eye. The *Astraea* in the picture has long spines around its edge: it is our spiny star snail. The dove snail in the picture has a white foot; ours keeps the colours of the owner's own.

## How they look from below, through the glass

Code: `godot/shaders/snail_body.gdshader` and `reef-procgen/src/snail_body.rs`. Only the picture: nothing here changes what a snail eats or where it goes.

| What | In the model | Seen or published | Basis |
| --- | --- | --- | --- |
| Muscle waves of *Trochus* and *Stomatella* | run forward, the two halves of the sole in turn | direct and ditaxic in *Monodonta labio*, forward and backward ([Kuroda et al. 2014][kuro]) | same family |
| Length of a wave | a third of the foot | about a third in *Tegula funebralis* at normal speed (cited in [Donovan & Carefoot 1997][dono]) | relative |
| Way made with each wave | a fifth of the foot, **estimated** | abalone: 8.7 + 2.4 × speed waves a minute, speed in shell lengths a minute (same) | relative |
| Licks of the tongue | one in 1.15 s | about that in the project owner's video of a *Turbo* | another family, one animal |
| Mouth | pink pit with a slit in a round pale face, which gapes ahead and closes towards the foot | two videos of *Turbo* on the glass | another family |
| Width of the face | 36% of the foot of *Trochus* | 43 to 46% in both videos | made smaller, **assumed** |
| Sole | pale, light shining through the edge, a fine furrow along the middle | both videos; the furrow in one of them | another family |

Assumed: the colours of the mouth in all grazers, the pauses between bouts of licking, and that ceriths, dove snails and *Nassarius* show no waves.

## Hermit crabs

Small Diogenidae such as *Clibanarius* and *Calcinus*, drawn after photos of *Calcinus elegans*. They use the same code as the snails.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| They graze algae | turf, hair algae, films, detritus | tiles on Palau's forereefs lost turf to small grazers; hermit crabs of this family removed over four times as much as dove snails in tanks ([Altman-Kurosaki et al. 2018][palau], abstract). *C. corallinus* left 9.1% less chlorophyll on coral rubble after 72 hours ([2023][coral]) | same family |
| Ground grazed a day | 500 cm² | four times that of our dove snail (same) | the ratio is measured, the area is not |
| Upkeep | 5% of the tissue a day | from the breathing of a 0.5 g shrimp, see [shrimps](shrimps.md) | another crustacean |
| Hair algae in a tank | cleared together with the snails | the project owner's tank, [diary of January 2013](https://lamethodejaubert.forumactif.com/t315-mon-bac-de-400l-en-jaubert) | one tank, six crabs |
| Leftovers and dead animals | eaten, on the sand | same diary: they came down only for food | hobby |

Assumed: shell of 18 mm, 0.10 g of dry tissue, at most 30% of the tissue eaten a day, half of it absorbed, 0.05 g of lime in its armour, a molt every 45 days at 18 mm (longer in proportion for larger ones; no interval for a grown Diogenid was found), after which it keeps still for a day and does not eat, climbs all rock, corners and undersides included, but no glass (hobby experience). It grows only when it molts, as much as it has eaten, and finds a larger empty shell. The cast skin lies about until it is eaten or rots, and gives its lime back. Not modelled: fights over shells, and attacks on living snails.

## Sources that disagree

- **Do *Stomatella* lay egg capsules?** [Reef Builders](https://reefbuilders.com/2024/01/24/stomatella-snails-are-the-unsung-heroes-of-clean-up-crew/) and Coral Ever After say they spawn into the water; one keeper on [Reef2Reef](https://www.reef2reef.com/threads/snail-egg-id.405016/) found capsules that turned out to be theirs. The model spawns into the water.
- **Ceriths.** Houbrick 1984 (Am. Malacol. Bull. 2, 1–20) reports both direct development and drifting larvae within *Cerithium*. The model follows the species with direct development.

## Open doubts

- Dry tissue, food needs and grazed area of any of the five snails or of the hermit crabs.
- How many young survive in a tank, and how often the dove snails lay. Until December 2026 the tank kept at most 240 of them, and 60 of the other snails. That limit had no biological reason and is gone: food alone decides now. Keepers say the same of their tanks, where hundreds live: they "won't breed past their food source" ([Reef Central][rcdove], [another keeper][rcmicro]). No fish hunts snails here, and no published survival or density of a dove snail was found.
- How long snails live without anything that hunts them. **Assumed** on average, once grown, every day being as likely the last: 3 years for *Trochus*, 1.5 for ceriths, *Nassarius* and dove snails. [Aquarium Breeder][ablives] gives 2 to 3 years, up to 15, for *Trochus*, and 1 to 2, up to 3, for ceriths and *Nassarius*, without naming its sources. Shell growth on real shores says how old the oldest get: 12 to 15 years in the large *Trochus niloticus* ([Smith, Guam][trochuslives]), 1.6 to 4.3 in *Cerithium atratum* ([Petracco et al. 2012][cerithlives], table 1), about 3 to 3.5 in *Nassarius vibex* ([Cabrini][nassalives]). If every day is as likely the last, one in a hundred reaches 4.6 times the average, which fits *Trochus*. On those shores ceriths and *Nassarius* die faster (2.7 to 4.1 a year), but there they are hunted. No study of dove snails was found. *Stomatella*, *Collonista* and hermit crabs do not die of age, for want of a number.
- Not modelled: *Trochus* breeding (keepers report it), *Stomatella* dropping its tail, clogged pumps, harm from hydrogen sulfide to buried snails.

## References

- Read in December 2026: [Cannon 1975][cann], Pac. Sci. 29, 353–359; [Castell Perez 1996][cast], thesis, James Cook University; [CIESM atlas][cies]; [Bandel, Spawning and development of some Columbellidae from the Caribbean Sea of Colombia][band], The Veliger 16(3), from p. 271
- Read: [Foster & Hodgson 1998, Consumption and apparent dry matter digestibility of six intertidal macroalgae by *Turbo sarmaticus*][turbo], Aquaculture, Tables 2 and 3
- Abstract: [Effects of starvation on the physiology and foraging behaviour of two subtidal nassariid gastropods][nass], J. Exp. Mar. Biol. Ecol. 409, 53–61, 2011; [Houbrick 1984](https://repository.si.edu/bitstream/handle/10088/6218/sms_houbrick_1984.pdf)
- Abstract: [Altman-Kurosaki et al. 2018, Microherbivores are significant grazers on Palau's forereefs][palau], Mar. Biol. 165, 74
- Read in part: [Kuroda et al. 2014, Common mechanics of mode switching in locomotion of limbless and legged animals][kuro], J. R. Soc. Interface 11, 20140205; [Donovan & Carefoot 1997][dono], on the crawling of abalone, *Haliotis kamtschatkana*
- Read in part: [Grazing activity of *Clibanarius corallinus* on epilithic algae in Australian coral reefs][coral], J. Crustac. Biol. 43, ruad044, 2023
- Shapes, not reread: [Marine Species Identification Portal](https://ns-mollusca.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=121666), [Trochidae](https://eol.org/pages/2395/articles), [*Cerithium echinatum*](https://api.eol.org/pages/52589503/articles)

[kuro]: https://eprints.lib.hokudai.ac.jp/repo/huscap/all/59227/JRSocInterface_11_95_20140205.pdf
[dono]: https://fire.biol.wwu.edu/donovan/papers/DonovanCarefoot1997.pdf
[palau]: https://link.springer.com/article/10.1007/s00227-018-3327-x
[coral]: https://academic.oup.com/jcb/article/43/3/ruad044/7241176
[cann]: https://core.ac.uk/download/5094135.pdf
[rcdove]: https://archive.reefcentral.com/forums/archive/index.php/t-480570.html
[rcmicro]: https://forums.reefcentral.com/threads/micro-strombus-snails-can-they-overbreed-to-become-a-pest.1723641
[cast]: https://researchonline.jcu.edu.au/24099/2/02whole.pdf
[cies]: https://www.ciesm.org/atlas/Stomatellaimpertusa.html
[band]: https://archive.org/download/biostor-129082/biostor-129082.pdf
[nass]: https://scholars.cityu.edu.hk/en/publications/effects-of-starvation-on-the-physiology-and-foraging-behaviour-of/
[turbo]: https://www.sciencedirect.com/science/article/abs/pii/S0044848698003159
[shim]: http://reefkeeping.com/issues/2004-05/rs/index.php
[aqco]: https://www.aquaticcommunity.com/SwSnails/Collonista.php
[lasp]: https://www.liveaquaria.com/products/spiny-star-astraea
[bmsm]: https://www.shellmuseum.org/post/2019/04/19/the-longspine-star-snail
[anph]: https://www.animalia.bio/lithopoma-phoebium
[wast]: https://en.wikipedia.org/wiki/Lithopoma_tectum
[wtur]: https://en.wikipedia.org/wiki/Turbo_fluctuosus
[ablives]: https://aquariumbreeder.com/how-long-do-aquarium-and-land-snails-live/
[trochuslives]: https://www.uog.edu/_resources/files/ml/theses/MLThesis_SmithB.D.pdf
[cerithlives]: https://pdfs.semanticscholar.org/4d5c/d6fb0cc0b7793dcc72bd294181b3ff03cdde.pdf
[nassalives]: https://www.unirio.br/cead/ccbs/ibio/ppgbio/dissertacoes-e-teses/dissertacoes/turma-2011/cabrini-tatiana-medeiros-barbosa-biologia-populacional-de-nassarius-vibex-say-1822-em-uma-praia-protegida-no-sudeste-do-brasil
