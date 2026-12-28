# Film on the water

Code: `reef-core/src/surface_film.rs`, mucus of the corals in `coral.rs`, air exchange in `chemistry.rs`. How to read the tables: [README](README.md#how-to-read-these-pages).

An oily film gathers on calm water. It slows the exchange of oxygen and CO2 with the air. Currents break it up; an overflow takes it to the skimmer; a surface skimmer in the tank mixes it back in.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Nitrogen in the solid mucus of stony corals | 3 nmol/cm²/h, day and night, less from thin tissue | *Acropora tenuis* by day: 4.2 in summer, 1.8 in winter ([Kurihara et al. 2018][kuri]) | measured on one species, mean of the two; the nights are **assumed** alike |
| Its make-up | that of waste, C:N 6.6 | C:N about 12 to 13 by day, 2 to 6 at night ([same][kuri]) | simplified |
| Share of it that floats up | 50%, the rest drifts | mucus with gas bubbles in it floats and forms films (Huettel et al. 2006, Mar. Ecol. Prog. Ser. 307, 69, abstract) | **assumed** share |
| Drifting waste that sticks to the surface | reaches it at 1.5e-5 m/s | – | **assumed**: the speed of oxygen, for the slower diffusion of a protein |
| Where currents break it up | in an hour at 10 cm/s, slower with the square of the speed; calm corners keep it | – | **assumed** |
| Loss in still water | 30% a day, back into the water | – | **assumed** |
| How much it slows gases | up to 62%, half of that at 2 mg/m² | 23% with many surfactants, 62% in slicks ([Mustaffa et al. 2020][must]); 10 to 50% in tanks (cited by [Yang et al. 2021][tank]) | measured range; the 2 mg/m² is **assumed**, about one layer of protein |
| What an overflow or surface skimmer draws | the topmost 5 mm | the film itself is about 50 µm and closes again within seconds ([Wurl et al. 2011][micro]) | **assumed** |
| What the protein skimmer keeps of the film | 80% | – | **assumed**: it is what sticks to bubbles |

The film is one even layer: it is not drawn, and the refugium's own film stays there. Soft corals and mats give off mucus without nitrogen, as no measurement was found. Dissolved mucus holds no nitrogen in the model either; oils of the food are not counted.

[kuri]: https://pmc.ncbi.nlm.nih.gov/articles/PMC6228548
[must]: https://pmc.ncbi.nlm.nih.gov/articles/PMC7069489
[tank]: https://pmc.ncbi.nlm.nih.gov/articles/PMC8245487
[micro]: https://bg.copernicus.org/articles/8/121/2011/
