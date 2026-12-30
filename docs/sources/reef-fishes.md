# Tangs, clownfish, anthias, cardinalfish and wrasse

Code: `reef-core/src/fish.rs` (life), `fish_chart.rs`, `fish_home.rs` and `fish_swim.rs` (movement), `reef-procgen/src/fish_plan.rs` and `fish_rig.rs` (bodies), `godot/shaders/*_colours.gdshaderinc` (colours).
How to read the tables: [README](README.md#how-to-read-these-pages). Respiration, tissue and cleaning are those of the [firefish](firefish.md); what is said below about too little oxygen and about dead fishes holds for the firefish too.

The six species are those of [Andrea Minnella's reef][dani], which this project copies: 1 yellow tang, 1 purple tang, 3 clownfish, 3 anthias, 2 cardinalfish and 1 wrasse. The article does not say how large they are.

## From sources

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Yellow tang, *Zebrasoma flavescens*: largest size | 20 cm | 20 cm ([FishBase][yt]) | this species |
| – mass | 0.0195 × length^2.98 (g, cm) | the same (FishBase) | this species |
| – food | films of algae on rock and glass, nori, seaweed | filamentous algae, trophic level 2.0 (FishBase) | this species |
| – body | depth within the published range; 29 dorsal and 23 anal rays | 1.4 to 1.75; dorsal V, 23–26, anal III, 19–22 (FishBase) | this species |
| Purple tang, *Z. xanthurum*: largest size | **25 cm** | 36.7 cm at most, 10 cm usual ([FishBase][pt]) | this species; the record is far from the usual size |
| – mass | 0.02291 × length^2.97 | the same (FishBase) | this species |
| Clownfish, *Amphiprion ocellaris*: largest size | 11 cm | 11 cm ([FishBase][cf]) | this species |
| – mass | 0.01445 × length^3.00 | the same (FishBase) | this species |
| – company | up to three, the first the largest | groups in one anemone; the largest is the female, and a male takes her place when she dies (FishBase) | this species; the change of sex is not modelled |
| Anthias, *Pseudanthias squamipinnis*: largest size | 15 cm | males 15 cm, females 7 cm ([FishBase][an]) | this species |
| – mass | 0.01862 × length^2.96 | the same (FishBase) | this species |
| – company and food | a group in the current, one purple male with a long third spine; eats what drifts by | harems that feed on zooplankton (FishBase) | this species |
| – food caught | a hungry one of 6 cm clears 1.2 L/s of water | takes 40–50% of the prey that a current of 3 cm/s brings through a 0.3 × 0.3 m flume, about 10% at 15 cm/s ([Genin et al. 2024][gen24]); we work out 1.1–1.4 L/s from this | this species, live *Artemia* of 0.6 mm; crumbs of dry food assumed as easy to see |
| Cardinalfish, *Pterapogon kauderni*: largest size | 8.6 cm | 8.6 cm ([FishBase][bc]) | this species |
| – mass | 0.02399 × length^2.91 | the same (FishBase) | this species |
| – company and food | a small group before its shelter by day | groups of about nine over long-spined urchins, active by day, mostly copepods ([Wikipedia][bcw]) | this species; here it shelters among rocks |
| Wrasse, *Pseudocheilinus hexataenia*: largest size | 10 cm | 10 cm ([FishBase][sw]), 7.5 cm ([Fishes of Australia][foa]) | this species |
| – behaviour | alone, in and out of the rocks, picks at them | shy, among coral branches, small crustaceans (FishBase) | this species |

Outlines and colours were measured on photographs of wild fishes on [iNaturalist][inat], laid over a grid from snout to tail, in December 2026. None of them is in this repository. Male anthias differ by region: red-orange with yellow scales in the Red Sea, on the photographs, and magenta in the Pacific, which is drawn here with the yellow spots on the scales.

## What they do with their time

Drawn only; it does not change what they eat. `cargo run --release -p reef-core --example fish_diary` prints what each one does over some minutes, and in which light it goes to bed.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Tangs by day | from place to place all day, alone, 24 to 30 bites a minute with the pauses | move from place to place and graze for much of the day, alone or in loose groups ([Animal Diversity Web][adw]) | this species; no bite rate was found |
| – a bite | the head flicks aside 0.08 s after the mouth touches | 0.082 ± 0.034 s, *Z. xanthurum* ([Perevolotsky et al. 2020][per]) | this species; how far it turns is by eye |
| – at night | alone in a crevice; the yellow one darker and greyer with a white band | the same (Animal Diversity Web; [Hobson 1972][hob]) | this species |
| Bedtime | wrasses first, at 10% of the light at noon, tangs last, at 1.5%, the others at 5% | off Hawaii small wrasses take cover around sunset, surgeonfishes still mill about over the reef 5 to 15 minutes after it (Hobson 1972) | the order; the light is assumed |
| Clownfish | near their host, a tenth to a third of the time among its tentacles; asleep there | adults active by day ([Schalm et al. 2021][act]) | the time in the host is assumed |
| Cardinalfish | hover close together before the shelter, go into it when frightened | stable, sedentary groups that hover over the urchins and hide among the spines ([Wikipedia][bcw]) | this species |
| Wrasse | hunts over rock, never on glass, and slips into its crevice now and then | secretive, stays among coral branches ([Wikipedia][swi]) | this species; how often is assumed |

## Too little oxygen

Shares are of the oxygen that the water holds in contact with air, about 6.7 mg/L in a reef tank at 25.5 °C. A fish needs the first number to breathe as much as it wants, and loses its balance at the second.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Tangs | 21% and 11% | 21% and 11.0%, *Acanthurus grammoptilus*, young ([Nilsson et al. 2007][nil07], 28 to 30 °C) | same family |
| Clownfish | 25% and 9% | 19 to 33% and 5.6 to 12.5% in seven other damselfishes (same) | same family |
| Cardinalfish | 23% and 8% | 17 to 34% and 6.7 to 11.4% in seven others (same) | same family |
| Firefish | 22% and 8% | 18 to 26% and 6.7 to 10.4%, the goby *Amblygobius rainfordi* (same) | another goby of open sand |
| Anthias, wrasse | 25% and 10% | 31 reef fishes: 20 to 30%, most of them untroubled until below 10% ([Nilsson & Östlund-Nilsson 2004][nil04]) | **other fishes** |
| Breathing harder | from 70% down, 1.7 times as fast at 50% and 2.7 times when it gets short, with wider strokes and an opening mouth; drawn only | a three-spined stickleback went from 95 to 165 strokes a minute at half its oxygen (1.74 times; [Reebs][reebs], a review). Three tropical river fishes also breathed faster the less oxygen there was ([abstract][fluc]). On average half of fishes show some effect at 4.4 mg/L, about 65% (Vaquer-Sunyer & Duarte 2008) | **other fishes**; the start at 70% is assumed |
| Time to suffocate | one hour at the second number; the rate grows with the square of what is missing, so half of them are dead after four days in about 1.6 mg/L | half of the fishes die at 1.54 mg/L on average, 77 experiments; at 2 mg/L or less they last 60 hours on average, one in ten less than an hour ([Vaquer-Sunyer & Duarte 2008][vaq]). Reef fishes took 1 to 2 hours to get from the first number to the second (Nilsson et al. 2007) | **other fishes**; the square is assumed |
| Short of oxygen, a fish | breathes as much less as there is less, and does not eat | the first number is defined by that; not eating is assumed | – |

A fish that has less oxygen where it is than there is in the open water is taken to swim out. Not modelled: fishes that eat less before they are really short (cod stop at 30%), gasping at the surface, where a little more oxygen is to be had, the harm that lasts after a bad night, and heat, which makes them need more (3 °C more raised the first number by 23% in a damselfish and 71% in a cardinalfish, [Nilsson et al. 2010][nil10]). Shrimps, snails and corals do not suffocate yet.

## Dead fishes

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Pace | exp(−(t / 7.2 days)³) of the flesh is left at 21 °C, and it goes twice as fast 10 °C warmer: half is gone after 4.6 days at 25.5 °C | about three quarters of the nitrogen of carp was in the water of ponds after 7 to 14 days at 20 to 26 °C ([Pera][pera], our estimate from the rise in nitrogen per kg of fish, with 27 g N per kg); trout lost 80% of it within 15 to 30 days at 4 to 14 °C (Parmenter & Lamarra 1991, in [Boros et al. 2015][bor]) | **fitted** to both |
| Slow start | as above | carp took up only 1.0 mg of oxygen per kg and minute over the first 59 hours at 18 °C, 0.5 at 12 °C ([carp in tanks, 2025][carp]); that is 3.6 g/kg in those 59 hours, against 4.3 g in the model | check; not fitted to it |
| Nitrogen | all of it as ammonia | mostly ammonium ([Killberg-Thoreson et al. 2014][kil]) | this process; the dissolved organic part is left out |
| Phosphorus | half of it stays in the bones and then rots slowly with the litter | 40 to 50% (Kitchell et al. 1975), 40% after ten months (Parmenter & Lamarra), both in Boros et al. 2015 | other fishes |
| Carbon | 35% dissolves, more where oxygen is short; the rest is burnt | – | assumed, as for detritus |

Whole perch in a cold lake rot more slowly, 3.2% a day ([Premke et al. 2010][pre]). On a real reef fishes eat the dead within a day (Curaçao, [abstract][scav]). Here shrimps, hermit crabs and *Nassarius* do, as much as their appetite for other food allows: five *Nassarius* and six hermit crabs take 10% of a fish of 4 g in two days. That is little of a large fish. Large bristle worms, which gather at a body in many tanks, are not modelled. Dead shrimps and killed snails rot like fishes, for want of a measurement; small bodies are likely to go faster.

Check, one run each: a dead tang of 62 g in a replay of a real 310 L tank with ten fishes, on day 139. The oxygen before dawn falls from 4.9 to 3.2 mg/L on the seventh day with an oily film on the water, and from 5.5 to 4.7 mg/L with a clean surface; ammonia and ammonium reach 3 mg/L. No fish gasps. The owner of the real tank lost a large tang in it, never found the body, and saw no harm to the others.

With 20 g of food at once instead, the oxygen before dawn falls to 2.6 mg/L with the film and 4.5 mg/L without. Again no fish gasps. In the real tank fishes did breathe with trouble on some mornings after too much food. With the film they are now seen to breathe hard after too much food and next to the dead tang, and without it hardly at all.

## Assumed

| What | Value |
| --- | --- |
| Length when bought | tangs 10 cm; clownfish 6.5 cm, the others 5.1 cm; anthias 8.5 cm, the others 6.8 cm; cardinalfish and wrasse 5.5 cm |
| Mass of the wrasse | 0.012 × length^3; no measurement found |
| Food digested | 80%; 55% of the algae and nori that tangs eat |
| Most eaten a day at 1 g of fish, × mass^0.76 | tangs 70 mg, anthias 60 mg, wrasse 50 mg, clownfish and cardinalfish 45 mg dry |
| Water cleared of food by the other fishes of 6 cm, in full light | tangs 0.5 L/s, the others 1 L/s; more with length squared |
| Rock and glass grazed | 0.6 m² a day by a tang of 10 cm, which takes half of the diatoms and 80% of the turf it goes over |
| Growth when well fed | 0.5 to 0.8 per year towards the largest size |
| Which corals stand in for the anemone | torch, hammer and frogspawn first, then toadstool and *Xenia*; without them the clownfish sleep among the rocks. Keepers tell of all of these; no study was looked up |
| Swimming and timing of all movements | by eye |

## What they eat in the model

With more food than they can eat, a day (`tests/fish.rs`): a clownfish 0.037 g dry, an anthias 0.08 g, a cardinalfish 0.04 g, a wrasse 0.03 g. The food of a day drifts in while the lamp is at full strength, as fishes find it by eye. A 10 cm tang keeps its weight and grows with up to 0.5 g of nori a day, and starves within three months on the films of a small tank alone.

## Open doubts

- Scarce food is shared by size and by how well each kind finds it; who chases whom away is left out.
- All daily food: it follows from the assumed rations, not from measurements.
- Anthias are said to need several small meals a day. Here only the total counts.
- Tangs of the same genus often fight. Here two of them only keep out of each other's way, and at most one of each species goes in.
- The wrasse picks copepods off the rock as described for the [mandarin](more-reef-fishes.md#how-hunting-works), on half the area (assumed). Not modelled: hunting live plankton and worms (which the wrasse, cardinalfish and anthias live on in the sea), the slime cocoon in which this wrasse sleeps, change of sex, spawning, the cardinalfish's brood in its mouth, fights, diseases.

## References

- Read in December 2026: [Nilsson et al. 2007][nil07] (table 1), J. Exp. Biol. 210, 1673; [Vaquer-Sunyer & Duarte 2008][vaq] (table 1), PNAS 105; [Boros et al. 2015][bor]; [Premke et al. 2010][pre]; [carp in tanks][carp], Mar. Freshw. Res. 76, MF24183; [Pera][pera], thesis, in part
- Abstract: [Nilsson & Östlund-Nilsson 2004][nil04]; [Nilsson et al. 2010][nil10]; [Killberg-Thoreson et al. 2014][kil]; [scavenging in Curaçao][scav], Mar. Freshw. Res. 62, 510

- Read in December 2026: FishBase, [yellow tang][yt], [purple tang][pt], [clownfish][cf], [anthias][an], [cardinalfish][bc], [wrasse][sw]; [Fishes of Australia][foa]; [Wikipedia, Banggai cardinalfish][bcw]; [danireef.com, Andrea Minnella's aquarium][dani]
- [Perevolotsky et al. 2020][per] film *Z. xanthurum* closing its mouth on filaments and tearing them off with a flick of the head.

[nil04]: https://pmc.ncbi.nlm.nih.gov/articles/PMC1810002
[nil07]: https://journals.biologists.com/jeb/article/210/10/1673/9478/Tribute-to-P-L-Lutz-respiratory-ecophysiology-of
[nil10]: https://researchonline.jcu.edu.au/16140/
[vaq]: https://pmc.ncbi.nlm.nih.gov/articles/PMC2556360
[pera]: https://opus.lib.uts.edu.au/bitstream/10453/184609/1/thesis.pdf
[reebs]: https://www.umoncton.ca/sites/prof.prod.umoncton.ca/files/users/user109/FMA%20low%20oxygen.pdf
[fluc]: https://connectsci.au/mf/article/66/4/293/59692/Sublethal-effects-of-fluctuating-hypoxia-on
[bor]: https://core.ac.uk/download/42942487.pdf
[carp]: https://connectsci.au/mf/article/76/2/MF24183/220846/Carp-carcass-decomposition-and-water-quality
[kil]: https://www.sciencedirect.com/science/article/abs/pii/S1568988314000535
[pre]: https://www.limnology-journal.org/articles/limn/pdf/2010/03/limn10017.pdf
[scav]: https://publish.csiro.au/mf/MF10194
[yt]: https://www.fishbase.se/summary/6018
[pt]: https://www.fishbase.se/summary/12023
[cf]: https://www.fishbase.se/summary/6509
[an]: https://www.fishbase.se/summary/6568
[bc]: https://www.fishbase.se/summary/15426
[sw]: https://www.fishbase.org/summary/5617
[foa]: https://fishesofaustralia.net.au/home/species/266
[bcw]: https://en.wikipedia.org/wiki/Banggai_cardinalfish
[per]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7735264
[adw]: https://animaldiversity.org/accounts/Zebrasoma_flavescens
[hob]: https://spo.nmfs.noaa.gov/sites/default/files/pdf-content/1972/703/hobson.pdf
[act]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7990958
[swi]: https://en.wikipedia.org/wiki/Six-line_wrasse
[inat]: https://www.inaturalist.org
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[gen24]: https://www.frontiersin.org/articles/10.3389/fmars.2024.1330477/full
