# Blue tang, foxface, flame angelfish, gramma, chromis, yellow wrasse, blenny, goby and mandarin

Code: `reef-core/src/fish.rs` (life), `fish_chart.rs`, `fish_home.rs` and `fish_swim.rs` (movement), `reef-procgen/src/fish_plan_more.rs` and `fish_rig.rs` (bodies), `godot/shaders/*_colours.gdshaderinc` (colours).
How to read the tables: [README](README.md#how-to-read-these-pages). Respiration, tissue and cleaning are those of the [firefish](firefish.md); suffocation and the rotting of dead fishes those of the [other reef fishes](reef-fishes.md).

Ten fishes that reefkeepers often add. The choice is ours: common in shops, and unlike each other and those already there in what they do. The tenth, the pink-spotted goby, was asked for by a keeper who had one.

## From sources

Lengths are from the snout to the end of the tail, unless it says otherwise; mass in g from the length in cm.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Blue tang, *Paracanthurus hepatus*: largest size, mass | 31 cm; 0.02291 × length^2.97 | the same ([FishBase][bt]) | this species |
| – food | what drifts by; films at half the pace of a yellow tang; nori | zooplankton, and algae now and then (FishBase) | this species; the shares are assumed |
| Foxface, *Siganus vulpinus*: largest size | **20 cm** | 25 cm without the tail at most, 20 cm usual ([FishBase][ff]) | this species; the usual size, as the record is rare |
| – mass, food | 0.01318 × length^3.06; films, hair algae, seaweed, nori | the same mass; algae on dead corals (FishBase) | this species |
| Flame angelfish, *Centropyge loricula*: largest size, mass | 15 cm; 0.02951 × length^2.89 | the same ([FishBase][fa]) | this species |
| – food, behaviour | films at half the pace of a tang, nori, drifting food; close to its crevice; one to a tank | algae; a male with three to seven females, never far from shelter (FishBase) | this species; one to a tank is our choice, so that none fight |
| Royal gramma, *Gramma loreto*: largest size, mass | 8 cm; 0.01122 × length^3.04 | the same ([FishBase][rg]) | this species |
| – behaviour | within 18 cm of its crevice, belly turned to the rock beside or above it, and seldom more than 2 cm from it | caves and ledges, belly towards the rock, so that it hangs upside down under a roof (FishBase) | this species. It also picks parasites off other fishes there, which it does not here |
| Blue-green chromis, *Chromis viridis*: largest size, mass | 10 cm; 0.02089 × length^2.90 | the same ([FishBase][ch]) | this species |
| – behaviour, food | up to seven, together in the current; what drifts by | large groups over branching corals, plankton (FishBase) | this species |
| Yellow wrasse, *Halichoeres chrysus*: largest size, mass | 12 cm; 0.00977 × length^3.08 | the same ([FishBase][yw]) | this species |
| – sleep | under the sand, into which it dives head first; in a crevice where the bed is too shallow | buries itself at night and when startled, wants a few inches of sand ([Reef Builders][rb]) | this species, from keepers |
| – food | drifting food, copepods and other small animals | small crustaceans, worms and mollusks; "will predate heavily on amphipods, copepods, and other microfauna" (Reef Builders) | this species, from keepers; worms and snails are left out |
| Lawnmower blenny, *Salarias fasciatus*: largest size, mass | 14 cm; 0.00851 × length^3.00 | the same ([FishBase][bl]) | this species |
| – food | films and hair algae, nothing else | scrapes algae off rock, trophic level 2.0 (FishBase) | this species; the detritus it takes in with them is left out |
| Yellow watchman goby, *Cryptocentrus cinctus*: largest size, mass | 12 cm; 0.00741 × length^3.09 | 10 cm without the tail, the same mass ([FishBase][go]) | this species; tail added from photographs |
| – behaviour | digs a [burrow](#the-burrow-of-the-goby) under a rock, keeps guard on its ramp, and hides and sleeps in it. Until it is deep enough, it dives into the sand | lives in a burrow with a pistol shrimp (FishBase) | this species. With a [pistol shrimp](shrimps.md#tiger-pistol-shrimp-alpheus-bellulus) in the tank, the shrimp digs and the goby keeps guard ([Reef Builders][rbg]) |
| Pink-spotted watchman goby, *Cryptocentrus leptocephalus*: largest size, mass | 14.5 cm; 0.00741 × length^3.09 | 12 cm without the tail, the same mass ([FishBase][pg]) | this species; tail added from photographs |
| – behaviour, food | as the yellow one. Each species digs its own burrow, which a pair shares | "will dig its own burrow under live rock"; pairs share one; small invertebrates; quarrels with other gobies ([TFH Magazine][pgt]) | this species. **Its digging pace is that of the yellow one, for its size**; fights are not modelled |
| Mandarin, *Synchiropus splendidus*: largest size | 6 cm | 6 cm ([Wikipedia][ma]) | this species |
| – food | copepods and other small animals on rock and sand, all day; no dry food | copepods, worms, small snails, amphipods and fish eggs in the guts of wild ones; it feeds all day ([Wikipedia][ma], after Sadovy et al. 2001) | this species. Some tank-bred ones learn to take other food |
| Copepods and other small crustaceans at their greatest density | 0.38 g dry per m² | 14.4 g wet of crustaceans per m² of reef, 12.5 ± 2.0 g of them crabs and shrimps and 0.7 ± 0.1 g harpacticoid copepods ([Kramer et al. 2014][kr14]); the other 1.9 g are what counts here. On open rock with fine algae alone, 0.48 ± 0.05 g of harpacticoids ([Kramer et al. 2012][kr], abstract) | worked out from a reef with much rubble and dead coral, which live rock resembles most. It is a small difference of two large numbers, so it may be off by a factor of two; a fifth of the wet mass is taken as dry |

Outlines and colours were measured on photographs of wild fishes on [iNaturalist][inat]. None of them is in this repository. The numbers of fin rays are those in FishBase.

## How hunting works

The model follows how many small crustaceans live on each patch of rock and sand, not their matter. A hunter goes over an area each day, takes the copepods there, and their number falls by the same share; they come back at 22% a day at most, faster where there is waste and diatoms to eat. The matter that it swallows is taken out of the waste on that patch, in which they live, and never more than lies there. So a mandarin can eat a small tank empty. The six-line wrasse and the yellow wrasse hunt the same animals, on half the area, and compete with it.

## The burrow of the goby

Code: `reef-core/src/burrow.rs`; the sand itself is in [sand-bed.md](sand-bed.md).

A hole in a few centimetres of loose sand slides shut. So the goby looks for a rock that reaches only a little way into the sand and digs from its edge to below it: the rock is the roof, and a ramp leads down from the open sand. It carries the sand off by the mouthful, strews it beyond the ramp, and digs out what slides back. The sand it moves is that of the simulation, and none is lost.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Where | under the edge of a rock, chamber 4 to 10 cm in | the long-finned goby *Valenciennea longipinnis* digs under coral pavement and rubble ([Takegaki & Nakazono 1999][tn]) | another goby that digs alone |
| Size | 0.41 to 0.50 L in four tanks, for a goby of 7.8 cm, ramp included; 0.9 to 1.05 mL per cm³ of body length cubed | more than 3 L of water in a burrow 42 cm long, of a pair 13.5 and 15 cm long (same): about 1 mL per cm³ | check, not fitted |
| Whose | a burrow for each species, shared by a pair; another species digs as far away as it can, clear of the first pit and of the sand strewn around it. Where the rocks leave no room, as in about half of the small tanks tried, it has none and dives into the sand | a male and a female share one ([reefs.com][rs]); gobies of this genus are territorial towards each other, "stick to one goby per genus" ([Practical Fishkeeping][pf]); burrows of other shrimpgobies lie 35 cm to 1.5 m apart ([LiveAquaria][la]) | no source was found for two species in one burrow. **Their fights are not modelled** |
| Depth | one body length below the rock, unless a screen or the bottom is in the way | – | assumed |
| Slope of the ramp, and of the sand beside the chamber below the rock | 31° | sand comes to rest at 34° | assumed, a little less than that |
| Sand carried | 1800 mouthfuls in 24 hours of light, each 0.11 mL with its pores for a goby of 6 cm (as length³): 0.14 mL a minute, and some 85 mL in a day of 10 hours. The burrow takes 5 to 6 days. A pink-spotted one, put in at 8 cm, carries 0.2 L a day and has its larger burrow (0.59 to 0.68 L) done in 3 to 4 days | the sand-sifting goby *Valenciennea puellaris* takes about nine mouthfuls a minute, 0.18 cm³ in all ([2019][vp], from the abstract, which gives no length) | **assumed**, close to that. Those are mouthfuls to feed; one that carries sand off is taken to fill its mouth, so ours are larger and fewer. No count was found for a *Cryptocentrus*. A keeper of one in a Jaubert tank called it a real trench digger, and half this rate too slow |
| Sand spat out, as drawn | as many grains of the tank's own sand as fill a mouthful (6 of 3 to 5 mm in the coarse sand), 1.2 m/s from the mouth, 0.35 m/s of it upwards; the water stops them after 3 to 5 cm and they fall on the heap | – | speeds by eye. The snout pushes grains aside where it bites. The grains are solid bodies in the physics of the viewer and change nothing in the simulation, which moves the same mouthful as part of the bed |

**The screen.** Without anything in the way the goby digs on down to the plenum: in a test its burrow holds 2.9 L of sand, six times as much, and lays the deep sand bare. A coarse window screen halfway down in the sand stops it. This follows a real Jaubert tank: its keeper took coarse window screen so that small burrowers get through and the flow is not impeded. In the model it holds back the goby and all other animals that dig and are larger than worms: snails neither sink nor plough through it, nor stir the sand below. Water, waste, worms and other small life pass. The viewer has a switch for it under *Start a new tank*, and `reef-cli run` has `--no-sand-screen`. Tanks saved before have none.

**On guard.** With the burrow done, or a shrimp to dig it, the goby lies in the entrance and does what the next table says. Its catch counts in the simulation; the sand it sifts is only drawn.

| What it does | Here | In the literature | Whose number is it? |
| --- | --- | --- | --- |
| How it lies | propped on its pectoral and pelvic fins, head up by 10° (less where it lies uphill), tail on the ground; the blenny by 6° | a keeper of the pink-spotted goby: they rest on their front fins, the head slightly raised | keeper; angles by eye |
| Looks out | away from the burrow, now this way, now that way (up to 18° aside), and changes place every 5 to 14 s | "pose at the entrance to its burrow, ever alert for danger" ([TFH Magazine][pgt]) | times and angles by eye |
| Warns | quivers its tail when a fish of another species at least 0.8 of its length comes near; a shrimp stays in for 3 to 8 s | flicks its tail when a predator comes, and the shrimp retreats ([LiveAquaria][lb]) | distance and times **assumed** |
| Sifts sand | 4 to 5 mouthfuls a minute, a fifth of its time. Alone it goes all over the tank for that, with a shrimp on short trips. Grains finer than 0.02 of its length leave through the gills, coarser ones it spits out | takes "mouthfuls of newly turned sand", sorts them and spits out the rest; "occasionally", not as well as true sifters (LiveAquaria). *Valenciennea puellaris*, a true sifter: about nine a minute ([2019][vp]). A keeper's pink-spotted goby shifted sand all day all over the tank; fine sand went out through its gills, grains too coarse for that it spat out | keeper; the rate and the limit are **assumed**. No study was found that gives the hours a *Cryptocentrus* spends on guard or feeding |
| Finds | copepods and other small animals of the sand, on half the area of a mandarin and never on rock, besides food that drifts by | small crustaceans on the ground near the burrow, and drifting ones (LiveAquaria) | area **assumed**, as for the wrasses |
| Feeds its shrimp | with pistol shrimps in its burrow, a quarter of what it catches, as far as they have room; drawn with food held in its mouth on the way home | this species was "reported to introduce items such as algae and bivalves into burrows"; *Amblyeleotris latifasciata* let its shrimp take a crab from its mouth ([2014][bw]) | this species; the share is **assumed** |
| Breathes | as often as other fishes, the gill covers 4 times as wide, throat and mouth moving along | – | by eye |

Not modelled: what sifting does to the top of the bed. Water that the goby drives through its burrow, and oxygen that reaches the sand around it. The layers of the bed do follow what it digs, once a day: [sand that moves](sand-bed.md#sand-that-moves-takes-its-layers-along).

## The shoal of chromis

The largest leads: when it moves on, the others follow. One that takes fright takes the others with it. It also bullies the others, the smallest most of all. The time it has for that is limited, so in a larger group each gets less of it, and big fishes of other species take up some of it. The bullied starve only if food is scarce as well.

| What | Here | In the literature | Whose number is it? |
| --- | --- | --- | --- |
| Distance between them | places 1.9 body lengths apart at best; the nearest one is about 1.5 lengths away in a shoal of 7, 2.9 in a pair | groups of 4 keep 30 to 40% further apart than groups of 16 ([Bacchus et al. 2024][bac]) | by eye |
| Dives after the first | within 0.03 to 0.2 s | how soon they start does not depend on the size of the group (same) | time **assumed** |
| One without a shoal | uses 35% more at rest | with its shoal it uses 25.9% less ([Nadler et al. 2016][nad]) | this species |
| One that is bullied all the time | uses 35% more too, finds half as much, has enough at 0.35 less of its normal weight, and grows 60% slower | the lower ranks of young *Dascyllus albisella* grow more slowly ([Booth 1995][boo]); in small groups of chromis they hide and may stop feeding ([CORAL Magazine][cor]) | numbers **assumed** |
| Share of the bullying | 1 : 2 : 3 … from the second largest to the smallest, 1 in all | aggression is spread out in groups of 10 to 12, six at the least (CORAL Magazine) | shares **assumed** |
| Other big fishes | each one more than 1.5 times as long as the bully takes half as much of its attention as its own shoal | a keeper of seven: the bully is "otherwise occupied" | keeper; numbers **assumed** |
| Chases | up to 3 a minute, of 0.8 to 2 s | no count found for this species | **assumed** |

With plenty of food, after 180 days (`tests/fish.rs` has shorter runs): in a pair the smaller one stays at 0.83 of its normal weight and does not grow, while the larger goes from 4.3 to 6.1 cm. In a shoal of 7 the last one is at 1.07 instead of 1.17 and all grow. With two tangs in the tank it is at 1.11.

*Doubt:* Booth found the opposite of what keepers report: low ranks of *D. albisella* grew slower in larger groups, though the small ones survived better there. Here the keepers' view is used, as those are chromis in tanks. Food that runs short in a larger group does slow all of them.

## Too little oxygen

As with the [other reef fishes](reef-fishes.md#too-little-oxygen): the blue tang like the tangs measured, the chromis like the damselfishes, the watchman goby like the goby, all others like the average reef fish.

## Assumed

| What | Value |
| --- | --- |
| Length when bought | blue tang 9 cm, foxface 10, flame angelfish 6.5, gramma 5, chromis 4.5, yellow wrasse 7, blenny 8, goby 6, mandarin 4.5 |
| Mass of the mandarin | 0.0145 × length^3; no measurement found |
| Food digested | 80%; of algae and nori 55% by foxface and blenny, 65% by blue tang and flame angelfish |
| Most eaten a day at 1 g of fish, × mass^0.76 | blue tang and foxface 70 mg, blenny 65 mg, flame angelfish 55 mg, chromis, yellow wrasse and mandarin 50 mg, gramma and goby 45 mg dry |
| Water cleared of food by a fish of 6 cm, in full light | chromis 1.2 L/s, blue tang, gramma and yellow wrasse 1, flame angelfish and goby 0.8, foxface 0.5, blenny and mandarin none |
| Rock and sand hunted over | 2 m² a day by a mandarin of 6 cm, half of that by wrasses of its length |
| Growth when well fed | 0.5 to 0.8 per year towards the largest size |
| Swimming, resting, pecking and timing of all movements | by eye |

## What they eat in the model

With more food than they can eat, a day (`tests/fish.rs`): a blue tang 0.26 g dry, a foxface 0.25 g, a flame angelfish 0.11 g, a yellow wrasse 0.04 g, a goby 0.025 g, a gramma and a chromis 0.022 g. The food of a day drifts in while the lamp is at full strength. A blenny lives on films alone where there are plenty and starves within three months where there are none; a mandarin keeps its weight where copepods are half as dense as they can get, and starves within two months without them, whatever else there is to eat.

Check, one run each: in a young tank of 96 L a mandarin of 4.5 cm finds 0.003 g a day and starves after 40 days. In a replay of a real 310 L tank after a year, next to a six-line wrasse that hunts too, it finds 0.009 to 0.017 g a day and loses 2% of its weight in five days, so it about holds its own there. A blenny in the young tank also finds too little: after 40 days it is at half of its weight, near death.

## Open doubts

- How much ground a mandarin covers decides whether it lives, and that area is assumed. No count of its bites or of the copepods it takes in a day was found that we could open.
- Copepods grow back at a pace assumed for all small crustaceans together.
- Not modelled: angelfishes and blennies that nip at corals, wrasses that eat snails, worms and other small invertebrates, the parasites a gramma or a wrasse picks off, the venom of the foxface, mucus cocoons, changes of sex, spawning, fights other than among chromis.

## References

- Read in December 2026: [Takegaki & Nakazono 1999][tn]; [Reef Builders, watchman goby][rbg]; FishBase, [blue tang][bt], [foxface][ff], [flame angelfish][fa], [royal gramma][rg], [blue-green chromis][ch], [yellow wrasse][yw], [lawnmower blenny][bl], [yellow watchman goby][go]; [Wikipedia, mandarinfish][ma]; [Reef Builders, *Halichoeres chrysus*][rb]
- For the chromis: Bacchus et al. 2024, Front. Fish Sci.; Nadler et al. 2016 (results); Booth 1995 (abstract only); CORAL Magazine, "Social fishes for the marine aquarium"
- [Kramer et al. 2014][kr14], Mar. Ecol. Prog. Ser. 511, 105, results; abstract: [Kramer et al. 2012][kr], Coral Reefs 31

[bac]: https://www.frontiersin.org/articles/10.3389/frish.2023.1294259/full
[nad]: https://pmc.ncbi.nlm.nih.gov/articles/PMC5047653
[boo]: https://data.zhenzhi.com/details/1/1008515453
[cor]: https://www.coralmagazine.com/social-fishes-for-the-marine-aquarium/
[bt]: https://www.fishbase.se/summary/6017
[ff]: https://www.fishbase.se/summary/4629
[fa]: https://www.fishbase.se/summary/7814
[rg]: https://www.fishbase.se/summary/5281
[ch]: https://www.fishbase.org/summary/5679
[yw]: https://www.fishbase.se/summary/4855
[bl]: https://www.fishbase.se/summary/6058
[go]: https://www.fishbase.se/summary/7208
[ma]: https://en.wikipedia.org/wiki/Synchiropus_splendidus
[rb]: https://reefbuilders.com/2017/03/29/halichoeres-chrysus-a-hardy-little-banana-with-fins-thats-just-right-for-beginners
[kr]: https://link.springer.com/doi/10.1007/s00338-012-0924-x
[kr14]: https://researchonline.jcu.edu.au/37688/1/37688%20Kramer%20et%20al%202014.pdf
[inat]: https://www.inaturalist.org
[pg]: https://www.fishbase.se/summary/25799
[pgt]: https://tfhmagazine.com/articles/saltwater/cryptocentrus-leptocephalus
[rs]: https://reefs.com/magazine/aquarium-fish-sharing-a-small-house-without-conflicts-the-pistol-shrimp-and-the-shrimpgoby-s-life/
[pf]: https://www.practicalfishkeeping.co.uk/features/special-relationships-keeping-pistol-shrimps-and-gobies/
[la]: https://www.liveaquaria.com/PIC/article.cfm?aid=336
[vp]: https://pubs.geoscienceworld.org/sepm/palaios/article-abstract/34/4/179/569790
[tn]: https://core.ac.uk/download/483761468.pdf
[lb]: https://www.liveaquaria.com/blogs/stocking-your-aquarium/strange-burrow-fellows-shrimpgobies-family-gobiidae-and-snapping-shrimp
[bw]: https://link.springer.com/doi/10.1007/s00338-014-1143-4
[rbg]: https://reefbuilders.com/2015/12/11/the-hardy-colorful-nano-friendly-yellow-watchman-goby
