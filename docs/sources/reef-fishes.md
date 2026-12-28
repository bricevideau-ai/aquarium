# Tangs, clownfish, anthias, cardinalfish and wrasse

Code: `reef-core/src/fish.rs` (life), `fish_swim.rs` (movement), `reef-procgen/src/fish_plan.rs` and `fish_rig.rs` (bodies), `godot/shaders/*_colours.gdshaderinc` (colours).
How to read the tables: [README](README.md#how-to-read-these-pages). Respiration, tissue and cleaning are those of the [firefish](firefish.md).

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

Outlines and colours were measured on photographs: those of the article for the yellow tang and the anthias, a film of clownfish for these, and observations on [iNaturalist][inat] for the cardinalfish and the wrasse. None of them is in this repository.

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
- Not modelled: hunting live plankton, copepods and worms (which the wrasse, cardinalfish and anthias live on in the sea), change of sex, spawning, the cardinalfish's brood in its mouth, fights, diseases.

## References

- Read in December 2026: FishBase, [yellow tang][yt], [purple tang][pt], [clownfish][cf], [anthias][an], [cardinalfish][bc], [wrasse][sw]; [Fishes of Australia][foa]; [Wikipedia, Banggai cardinalfish][bcw]; [danireef.com, Andrea Minnella's aquarium][dani]
- [Perevolotsky et al. 2020][per] film *Z. xanthurum* closing its mouth on filaments and tearing them off with a flick of the head. The flick is not drawn.

[yt]: https://www.fishbase.se/summary/6018
[pt]: https://www.fishbase.se/summary/12023
[cf]: https://www.fishbase.se/summary/6509
[an]: https://www.fishbase.se/summary/6568
[bc]: https://www.fishbase.se/summary/15426
[sw]: https://www.fishbase.org/summary/5617
[foa]: https://fishesofaustralia.net.au/home/species/266
[bcw]: https://en.wikipedia.org/wiki/Banggai_cardinalfish
[per]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7735264
[inat]: https://www.inaturalist.org
[dani]: https://www.danireef.com/2023/04/19/euphyllia-on-display-in-andrea-minnellas-stunning-aquarium/
[gen24]: https://www.frontiersin.org/articles/10.3389/fmars.2024.1330477/full
