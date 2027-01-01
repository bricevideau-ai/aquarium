# Sand bed: water through the sand, and the sand itself

Code: `reef-core/src/percolation.rs` (water through the sand), `reef-core/src/bed_shape.rs` (layers that follow moved sand), `reef-kernels/src/granular.rs` and `reef-core/src/sandbed.rs` (grains), `reef-procgen/src/config.rs` (the bed).
How to read the tables: [README](README.md#how-to-read-these-pages).

## The bed

9 cm of 3.5 mm aragonite grains, porosity 0.42, over a 2 cm plenum, in a 60 × 40 × 40 cm tank filled to 37 cm. This is a **design choice** in the style of Jaubert, whose patent asks for grains of 2 to 3 mm. Hobby accounts of the Monaco system give 2 to 5 mm, 8 to 10 cm deep ([reefs.com](https://reefs.com/?p=208668), not reread).

## Water and solutes moving through the sand

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Permeability of clean sand | Kozeny-Carman with 0.6 × the grain size | 3.75e-10 m² at 0.829 mm (ours 3.0e-10) and 1.37e-11 at 0.221 mm (ours 2.1e-11), [Rasheed et al. 2004][rash] | fitted to these two. The same paper has a third sand of 0.838 mm at 1.22e-10, **three times tighter than ours** |
| Permeability of a live bed | 5% of clean sand | Fed sand columns clogged up to 1000-fold (Taylor & Jaffé 1990, shown by [Brovelli et al.][brov]) | **fitted**, so that the plenum keeps Jaubert's 0.5 to 1.5 mg/L oxygen with the default pumps. It decides how much water crosses the bed, and nobody has measured it in an aquarium |
| Smearing of solutes by the flow | 1.86 grain diameters along it, 0.084 across | Péclet numbers 0.538 and 11.9 ([Jacques & Vermeulen 1957][jacq], table 8) | measured |
| Turbulence reaching into the bed | 5e-4 Re\* Pe_K^1.2 times molecular diffusion, above a threshold of 2000 | [O'Connor & Harvey 2008][oconn] | published fit, numbers checked in [a paper that quotes it][voer]. It is meant for a roughness of about three grain diameters; we use one (**assumed**), which gives less mixing. That paper, too, measured less than the fit gives |
| Depth it fades over | 1.8 cm | exponential, 55 per m ([Chandler et al. 2016][chan]) | the summary confirms the exponential shape, not the 55 |
| Mixing of porewater by small animals and snails | 3.2e-9 and 4.5e-9 m²/s at the surface | – | assumed, of a usual size |
| Water that worms pump through their burrows | 130 L/m² a day for a full stock, fading over 5 cm | 131 L/m² a day on average below the tide and 204 between the tides in the Eastern Scheldt, very uneven ([Biogeosciences 17, 1701][scheldt]). Tracer reached 10 cm within 3 days in Baltic sand ([Powilleit & Forster 2018][powi]) | measured in fine sand and mud; that a full stock pumps this much and the 5 cm are **assumed** |
| Mixing of solid matter | 2% of that, about 20 cm²/year | World average of 20 cm²/year ([Teal et al. 2008][teal]; the code also names Boudreau 1994, not opened) | measured in the sea, on fine sediment |

The importance of water flow for reef sands (particles are carried in and oxygen reaches deeper) is shown by [Huettel & Rusch 2000](https://doi.org/10.4319/lo.2000.45.3.0534) (abstract).

A tank without a plenum has its sand on the bottom of the tank: no water passes below it (`JaubertBedConfig::has_plenum`).

Three beds in the 60 x 40 cm tank with the same pumps and food (0.1 g/day), 45 days, `live_permeability_fraction` 0.2; mean of the open sand, in the lowest sand layer:

| Bed | Water through the sand (L/m2/day) | O2 (mg/L) | H2S (mg/L) | NO3 of the tank water (mg/L) |
|---|---|---|---|---|
| 3.5 mm, 10 cm, plenum | 66 | 2.1 | 0 | 10.4 |
| 3.5 mm, 10 cm, no plenum | 38 | 0.9 | 0.001 | 3.7 |
| 0.5 mm, 12 cm, no plenum | 0.8 | 0.03 | 7.5, still rising | 5.1 |

The fine bed goes sulfidic below about 2 cm, as deep beds of fine sand do. Its H2S is an upper bound: iron binding and oxidation by nitrate are not modelled.

What a rock fills within the bed holds no sand, water, waste or bacteria. A rock laid before the sand was poured stands on the plenum, with the sand around it; sand runs into the hollows below it only as far as its angle of repose lets it (35°, **assumed**), and what is left of them holds none. One laid afterwards lies on the sand, which stays alive below it. Keepers do both ([BRS][brsrock] advises rock first, as rock on sand settles). Waste sinks into the sand down to the first rock. Waste that falls onto a footing comes to lie on the nearest open sand. This keeps used-up water from sitting below pillars: such pockets held the most sulfide. When a buried rock is taken out, sand with tank water in it slides into the hole at its angle of repose.

## Sand that moves takes its layers along

Once a day the layers of the bed follow the live surface (`reef-core/src/bed_shape.rs`), and the flow through the sand is solved again when a 2 cm column has become 2 mm thicker or thinner, or lets through 1.25 times more or less water. Thinner layers bring the plenum nearer to the water above; thicker ones put more sand between them.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Waste, bacteria and phosphate on the grains | go with the sand from where it was taken to the nearest columns that gained some | – | conserved; that they come to lie in the nearest place is **assumed** |
| Pore water of sand that is dug up | mixes with the tank; sand that settles holds tank water | – | conserved, **assumed** complete |
| Permeability as fines gather or leave | falls with the square of the grain surface per volume, relative to sand with its first 3% of fines | Kozeny-Carman with the specific surface of a mixture ([Carrier 2003](https://ascelibrary.com/doi/10.1061/(ASCE)1090-0241(2003)129:11(1054)), not opened) | usual formula. Fines do not take room from the pores here |
| Sand that an animal lays bare under a rock | open to the water above | – | geometry |

All columns start out as thick as the mean: the relief of a new bed is left out.

Over 10 days it makes little difference to the tank water. Default tank (single runs, bed as laid against bed that follows):

| Animals | Columns (mm) | Water through the bed (L/day) | NO3 (mg/L) | Alkalinity (dKH) | Oxygen in the plenum (mg/L) | Highest H2S (mg/L) |
| --- | --- | --- | --- | --- | --- | --- |
| Goby with a burrow | −40 to +13 | 9.2 / 9.6 | 1.670 / 1.683 | 6.635 / 6.640 | 1.29 / 1.31 | 0.008 / 0.001 |
| Two sand stars | −4 to +4 | 12.4 / 12.8 | 2.315 / 2.338 | 6.666 / 6.663 | 1.63 / 1.70 | 0 / 0 |

Nearly all of the difference in flow comes from a correction made along the way: water between the plenum and the lowest layer of sand now has half a layer of sand to cross, not half a layer and half the plenum, which lets 3% more through.

## Grains

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Fines | 0.4 mm, 3% of the volume at the start | Grains below 1/6.5 of the coarse size fall through its pores ([Vyas et al.][vyas]) | size chosen from that, amount assumed |
| Density | 2700 kg/m³ | Calcareous sand 2650 ([Wei et al.][wei]), aragonite 2940 | between the two |
| Slope at which it fails, slope after | 38°, 34° | Peak friction of calcareous sand 35 to 42° (Wei et al.); dry sand rests at about 34° | 4° gap assumed |
| Stress that starts to move a grain | Soulsby & Whitehouse curve: 2.8 Pa coarse, 0.21 Pa lone fines | [Apsley's lecture notes][apsl] | published fit |
| Transport by the flow | Wilcock & Crowe surface-based model for mixed sizes | [Wilcock & Crowe 2003][wc] | published fit, made for river gravel. A test compares it with [Wong & Parker 2006][wp] |
| Drag of the flow on the bed, for moving grains and for the mixing above | log law, roughness 2.5 grain diameters | Nikuradse | usual value |
| Creep of gentle slopes | flux = K ∇h / (1 − (∇h/S)²) | [Roering et al. 1999][roer], made for hillslopes | form published; **K set equal to the mixing by animals is assumed** |
| Mixed top layer | 7 mm, two coarse grains | Hirano's active layer, limits in [Blom & Parker 2004][blom] | assumed |
| Fines sinking when the sand is stirred | mixing rate divided by the grain size; stops where fines fill 35% | – | assumed |
| Film on freshly turned grains | back after 1.5 days | – | assumed |

Rock and glass act as walls. A test checks that every operation keeps the volume of sand.

Animals that dig in other ways (worms that carry fines up, as in [Rhoads & Stanley 1965](https://archives.datapages.com/data/sepm/journals/v33-37/data/035/035004/0956.htm)) are prepared in the code but no such animal is in the tank. A goby digs under rocks, down to a window screen halfway down in the sand, which stops snails, cucumbers and other larger animals as well (`SandSurface::deepest_y`): [the burrow of the goby](more-reef-fishes.md#the-burrow-of-the-goby).

## Loose grains around animals that dig (drawing only)

Code: `reef-godot/src/loose_sand.rs`, `reef-procgen/src/loose_sand.rs`, `settling_m_s` in `reef-kernels/src/granular.rs`. Near a star or snail that goes into coarse sand, each drawn pebble is a body in Jolt, the physics engine that comes with Godot; so are pebbles that an animal throws. None of this changes the simulated bed.

Time it takes, measured in January 2027 on a PC with an RTX 4080 SUPER and 16 threads, for a sand star that digs: about 900 grains that move cost the engine 2.3 ms a step, 3000 cost 4.7 ms and 5600 cost 8.7 ms, besides the time to read where they are. A trial in a compute shader (balls in place of ellipsoids, position-based, 8 small steps a picture, not part of the viewer) took 0.4 ms for 6000, 0.7 ms for 100 000 and 1.9 ms for 250 000, so that all pebbles of a tank could be loose.

### On the graphics card

Code: `godot/shaders/compute/loose_grains.glsl`, `godot/scripts/grain_push.gd`, `reef-godot/src/grain_card.rs`. Where there is a graphics card of its own, it moves the pebbles in place of Jolt (**Animals push pebbles** in the Care tab, `--push-pebbles on|off`). Then not only animals that dig push them, but also crabs with the tips of their legs, snails that crawl on the sand, and sea cucumbers. Shrimps and brittle stars are taken for too light and only stand on them.

All pebbles of the tank are known to the card. They sleep as they were poured; those that an animal touches wake, with those up to four grains further, at most 4096 at once. They are ellipsoids that turn, rub and bear on each other, the animals, the rock (its distance on a 1 cm grid), the glass and a floor under the drawn layers. The card works with 480 steps a second and one round of contacts in each, as in [Müller et al. 2020][pbd] (which has more kinds of contacts and no grains), and tells the processor some pictures later where the grains lie, so that feet find them there.

On the same PC in 4K it takes 0.4 ms a picture in the coral garden with two sea cucumbers, where some 60 to 90 grains move, and 0.8 ms in the default tank with two sea cucumbers and two sand stars. The processor needs up to 1 ms more (one run each).

| What | In the shader | Basis |
| --- | --- | --- |
| Weight of grains that lie in the bed | 5% of the true one; all of it from 4 mm over the bed on | **not physical**, as with Jolt: one round of contacts does not carry a heap at full weight, and the sand sinks together |
| Mass | the same for all sizes, and the lower of two grains counts as heavier, by e^0.5 per mm | **not physical**: with true masses large pebbles sink between small ones. Lighter grains higher up are the "shock propagation" of [Macklin et al. 2014][flex] |
| Size | 97% of the ellipsoid that the drawn corners keep within | by eye: smooth ellipsoids of their mean size pack closer than stones with corners, and the sand would sink |
| Friction | 0.5 between grains, 0.3 on animals | assumed |
| How deep the legs of a crab sink in | 0.6 mm | assumed |

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Speed at which a grain sinks | Ferguson & Church 2004, constants 18 and 1.0 for natural sand: 0.32 m/s at 5 mm | [Ferguson & Church 2004](https://doi.org/10.1306/051204740933) | published fit, constants read in [a notebook that uses it][sylv]. It is for one grain in still water; the drag here grows with the speed, not with its square, so that a grain gets up to speed a little too slowly |
| Pull on a grain let go | weight less buoyancy, with water of half its volume dragged along: 5.2 m/s² | added mass of a sphere | textbook value |
| Weight and drag of grains that lie in the bed | 2% and 12% of the true ones | – | **not physical**: with more, the engine lets grains slip through each other and the star stays bare. Grains in flight have all of both |
| Friction between grains | 0.5 | – | assumed |
| How arms and spines lift grains and let them fall on the animal | `carried` in `reef-procgen/src/loose_sand.rs` | – | assumed, tried out until the grains cover the animal. A buried star in 5 mm pebbles is 84% covered after half a minute (one run) |
| How the pebbles on top lie | poured over the bed of the tank once, 1.4 cm deep, and settled against each other, the rock and the glass (`reef-procgen/src/sand_cover.rs`, `grain_pack.rs`); each then tips away from those it rests on, by 30° at most | – | grains are flat ellipsoids that stay level while they settle; the tipping is **assumed**, and lets some overlap a little |
| Size of the engine's world | 400 units a metre | bodies of 0.1 to 10 units ([Jolt manual][jolt]) | the engine's advice |

## Open doubts

- How clogged a live coarse bed is. The plenum's oxygen, the nitrate and the sulfide all depend on it.
- The plenum of the default tank, with snails but no fish or corals, holds 2.9 mg/L of oxygen on day 60, more than Jaubert's 0.5 to 1.5: the worms pump oxygen down, and little waste uses it up. With corals, fish and full feeding it falls to 0.8 to 1.5 by day 145 (single runs). Twice the old organic matter in the sand lowers it only to 2.6.
- Whether the plenum matters. [Jaubert 2007][jaub] writes that its role "is not substantiated by scientific data", and [Toonen & Wee][toon] found no clear effect of it. In our bed it does: filled with sand, the same bed needs twice the permeability (10% of clean sand) to stay as free of sulfide. That is well within what is not known about clogging.
- The default flow near the sand (below 4.5 cm/s when it was last mapped, with an older and weaker pump) does not move grains. Is that realistic?
- The packing is looser against the glass, which lets more water through there ([Negrini et al. 1999](https://scielo.br/j/bjce/a/cyt8WWQ7pPKjSCky5VgKkbK/?lang=en)). This is left out of the water flow.
- The light on the sand and the heat in it are still computed on the first shape of the sand.
- No fines are made by abrasion or dissolution.

## References

- Read in December 2026: [Rasheed et al. 2004][rash], Estuar. Coast. Shelf Sci. 59, 139–150; [Brovelli et al.][brov]; [Jacques & Vermeulen 1957][jacq], report UCRL-8029
- Abstract: [O'Connor & Harvey 2008][oconn], Water Resour. Res. 44, W12423, doi 10.1029/2008WR007160; [Chandler et al. 2016][chan], Water Resour. Res. 52, 3493–3509, doi 10.1002/2015WR018274
- Used when this part was written, not reread: all others linked above
- Not opened: Ferguson & Church 2004, J. Sediment. Res. 74, 933–937; Taylor & Jaffé 1990, Water Resour. Res. 26, 2153–2159; Soulsby & Whitehouse 1997 (through Apsley); Benenati & Brosilow 1962 (through Negrini)

[sylv]: https://github.com/zsylvester/notebooks/blob/master/grain_settling.ipynb
[jolt]: https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md
[pbd]: https://matthias-research.github.io/pages/publications/PBDBodies.pdf
[flex]: https://doi.org/10.1145/2601097.2601152
[scheldt]: https://bg.copernicus.org/articles/17/1701/2020/bg-17-1701-2020.html
[powi]: https://www.frontiersin.org/articles/10.3389/fmars.2018.00472
[jaub]: http://www.jaubert-microcean.com/BEST_MICROCEAN_fr/MICROCEAN_files/Proceedings%20CHS%202007.pdf
[toon]: https://reefs.com/?p=209014
[rash]: https://doi.org/10.1016/j.ecss.2003.08.013
[voer]: https://pmc.ncbi.nlm.nih.gov/articles/PMC4999055/
[brov]: https://infoscience.epfl.ch/record/128616/files/CloggingEMS.pdf
[jacq]: https://www.osti.gov/servlets/purl/4336744
[oconn]: https://pubs.usgs.gov/publication/70032307
[chan]: https://eprints.whiterose.ac.uk/127343
[teal]: https://repository.derby.ac.uk/download/2b30191d235bf3ab9b62ba46fc3d390407388aecc5a3a90f502b7c862454845b/447262/Teal%20et%20al%202008_Global%20patterns%20of%20bioturbation%20intensity%20and%20mixed%20depth%20of%20marine%20soft%20sediments.pdf
[vyas]: https://arxiv.org/html/2401.02534v2
[wei]: https://bura.brunel.ac.uk/bitstream/2438/22453/2/FullText.pdf
[apsl]: https://personalpages.manchester.ac.uk/staff/david.d.apsley/lectures/hydraulics3/slidesSediment.pdf
[wc]: https://sitesreservoirproject.riptideweb.com/references/REF21/_Ch07_FluvialGeomorphology/WilcockandCrowe_2003.pdf
[wp]: https://documents.epfl.ch/users/b/bl/blanckae/www/HydrauliqueFluviale/Papers/2006_JHE_Wong_Parker.pdf
[roer]: https://scispace.com/pdf/evidence-for-nonlinear-diffusive-sediment-transport-on-532j2v7c1n.pdf
[blom]: https://ris.utwente.nl/ws/files/6467117/Blom04vertical.pdf
[brsrock]: https://www.bulkreefsupply.com/content/post/faq-46-rock-or-sand-which-comes-first
