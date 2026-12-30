# Firefish, *Nemateleotris magnifica*

Code: `reef-core/src/fish.rs` (life), `fish_chart.rs`, `fish_home.rs` and `fish_swim.rs` (movement), `reef-procgen/src/fish.rs` and `fish_rig.rs` (body).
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
| Respiration at rest | 1.67 mg C a day at 1 g and 20 °C, × mass^0.76, 0.589 eV: 0.31 mg O₂ an hour at 0.83 g and 28.5 °C | the same for young *Amphiprion chrysopterus* ([Norin et al. 2018][nor]); exponent and temperature from [Barneche et al. 2014][barn] | **other fishes**. *Chromis atripectoralis* of 8.1 g: 1.79 mg an hour ([Rummer et al. 2016][rum]), here 1.75. Barneche's average of reef fish families, used before, is twice as high |
| Respiration over a day and a night | 1.27 times that at rest | *A. chrysopterus*: 0.48 mg an hour by day, 0.31 at rest ([Norin et al. 2018][nor]) | **other fish** |
| Fins | 28 to 32 rays in the second dorsal, 27 to 30 in the anal | the same (Fishes of Australia) | this species |
| Colours | pale front, orange-red to dusky red behind, green stripes on the tail; violet stripe and red edge at the first dorsal fin | the first three in [Tea & Larson 2023][tea]; the rest after photographs | this species |
| Cleaning | the shrimp dances, the fish holds still within about 10 cm | 10 cm is a usual distance in *Ancylomenes pedersoni* and its clients ([Caves et al. 2018][cav18]) | **other cleaner shrimp, other fish** |

The outline and the place of the colours were measured on photographs of wild ones on iNaturalist in December 2026: 0.17 to 0.20 of the whole length deep (here 0.18), pale up to 0.4 of the length, orange from there and dusky before the tail.

## Assumed

| What | Value |
| --- | --- |
| Respiration when starving | half of the normal rate |
| Tissue | 0.0095 mol C per g fresh, C:N 4.4, C:P 42 with the bones |
| Food digested | 80% |
| Most it eats a day | 45 mg dry food at 1 g of fish, × mass^0.76 |
| Food it finds | 24 times the drifting food per day of full light, for a 6 cm fish |
| Growth | 1.2 per year towards 9 cm when well fed |
| Death by hunger | at half its normal tissue |
| Itch | back within 4 days, up to 4 cleanings a day; the shrimp gets 0.04% of the fish's tissue a visit |
| Swimming and timing of all movements | by eye |

## Open doubts

- How much a firefish eats and breathes; nobody has measured one. With this respiration a fish of 1 g needs 11 mg of dry food a day to keep its weight. Clownfish (*A. percula*) on flakes needed 43 kJ per kg^0.80 a day, about 9 mg at 1 g ([feeding trial][feed], abstract and summary).
- Whether a firefish really visits *Lysmata* cleaners in a tank as often as drawn here.
- Not modelled: hunting live plankton, spawning, jumping out, fights, harm from parasites, harm from heat or cold.

## References

- Read in December 2026: [FishBase][fb]; [Fishes of Australia][foa]; [Barneche et al. 2014][barn], Ecol. Lett. 17, 1067–1076, doi 10.1111/ele.12309; [Caves, Green & Johnsen 2018][cav18], Proc. R. Soc. B 285, 20180800; [Tea & Larson 2023][tea], Raffles Bull. Zool. 71, 248–266; [Norin et al. 2018][nor], Proc. R. Soc. B 285, doi 10.1098/rspb.2018.0282; [Rummer et al. 2016][rum] (tables)

[fb]: https://www.fishbase.se/summary/SpeciesSummary.php?id=6629
[foa]: https://fishesofaustralia.net.au/home/species/2943
[barn]: https://doi.org/10.1111/ele.12309
[cav18]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6030538/
[tea]: https://lkcnhm.nus.edu.sg/wp-content/uploads/sites/10/2023/03/RBZ-2023-0019.pdf
[nor]: https://pmc.ncbi.nlm.nih.gov/articles/PMC5904320
[rum]: https://researchonline.jcu.edu.au/45323/1/45323%20Rummer%20et%20al%202016.pdf
[feed]: https://en.engormix.com/aquaculture/articles/feed-requirements-maintenance-growth-t39628.htm
