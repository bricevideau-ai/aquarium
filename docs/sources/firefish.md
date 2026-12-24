# Firefish, *Nemateleotris magnifica*

Code: `reef-core/src/fish.rs` (life), `fish_swim.rs` (movement), `reef-procgen/src/fish.rs` and `fish_rig.rs` (body).
How to read the tables: [README](README.md#how-to-read-these-pages).

## From sources

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Largest size | 9 cm | 9.0 cm ([FishBase][fb], [Fishes of Australia][foa]) | this species |
| Fresh mass | 0.00389 × length^3.12 (g, cm) | the same; FishBase estimates it from related fishes, with a range of 0.0018 to 0.0084 for the first number | estimate |
| Temperature | not used | 22 to 28 °C (FishBase) | – |
| Food | drifts by | hovers facing the current and takes zooplankton, copepods and crustacean larvae (FishBase) | this species; here only the food given to the tank |
| Company | one or a pair | lives in pairs for good; young ones share a hole (FishBase) | this species |
| Behaviour | hovers over its hole, flicks its first dorsal fin, hides when alarmed | the same (FishBase) | this species |
| Respiration at rest | exp(−5.71) g C a day at 1 g and 20 °C, × mass^0.76, 0.589 eV | the same ([Barneche et al. 2014][barn]) | average of reef fish families |
| Fins | 28 to 32 rays in the second dorsal, 27 to 30 in the anal | the same (Fishes of Australia) | this species |
| Colours | pale front, orange-red to dusky red behind, green stripes on the tail; violet stripe and red edge at the first dorsal fin | the first three in [Tea & Larson 2023][tea]; the rest after photographs | this species |
| Cleaning | the shrimp dances, the fish holds still within about 10 cm | 10 cm is a usual distance in *Ancylomenes pedersoni* and its clients ([Caves et al. 2018][cav18]) | **other cleaner shrimp, other fish** |

## Assumed

| What | Value |
| --- | --- |
| Respiration when active, when starving | 1.35 times and half of the resting rate |
| Tissue | 0.0095 mol C per g fresh, C:N 4.4, C:P 42 with the bones |
| Food digested | 80% |
| Most it eats a day | 45 mg dry food at 1 g of fish, × mass^0.76 |
| Food it finds | 24 times the drifting food per day of full light, for a 6 cm fish |
| Growth | 1.2 per year towards 9 cm when well fed |
| Death by hunger | at half its normal tissue |
| Itch | back within 4 days, up to 4 cleanings a day; the shrimp gets 0.04% of the fish's tissue a visit |
| Swimming and timing of all movements | by eye |

## Open doubts

- How much a firefish eats and breathes. The result that 0.04 g of dry food a day keeps one fish and starves the second depends on it.
- Whether a firefish really visits *Lysmata* cleaners in a tank as often as drawn here.
- Not modelled: hunting live plankton, spawning, jumping out, fights, harm from parasites, harm from heat or cold.

## References

- Read in December 2026: [FishBase][fb]; [Fishes of Australia][foa]; [Barneche et al. 2014][barn], Ecol. Lett. 17, 1067–1076, doi 10.1111/ele.12309; [Caves, Green & Johnsen 2018][cav18], Proc. R. Soc. B 285, 20180800; [Tea & Larson 2023][tea], Raffles Bull. Zool. 71, 248–266

[fb]: https://www.fishbase.se/summary/SpeciesSummary.php?id=6629
[foa]: https://fishesofaustralia.net.au/home/species/2943
[barn]: https://doi.org/10.1111/ele.12309
[cav18]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6030538/
[tea]: https://lkcnhm.nus.edu.sg/wp-content/uploads/sites/10/2023/03/RBZ-2023-0019.pdf
