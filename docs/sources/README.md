# Sources and assumptions

What the simulation takes from published work, what it assumes, and where we have doubts. It is written so that someone who knows a species, or seawater, or sand, can check our numbers without reading the code.

**Found something wrong, or know a better number?** [Open an issue](https://github.com/bricevideau-ai/aquarium/issues) with the row it concerns and, if you can, a link to the source. A measured value for anything marked *assumed* is just as welcome.

| Topic | Page |
| --- | --- |
| Seawater, gas exchange, bacteria, sulfide, dissolution of the sand | [chemistry.md](chemistry.md) |
| Water through the sand, moving grains | [sand-bed.md](sand-bed.md) |
| Flow, waves, light, heat, evaporation | [water-light-heat.md](water-light-heat.md) |
| Coralline crusts, film algae, cyanobacteria, Sargassum | [algae.md](algae.md) |
| Stylophora, Seriatopora, Montipora | [stony-corals.md](stony-corals.md) |
| Xenia, Briareum, Zoanthus | [mat-corals.md](mat-corals.md) |
| Discosoma, Rhodactis, Ricordea | [mushroom-corals.md](mushroom-corals.md) |
| Trochus, ceriths, Stomatella, dove snails, Nassarius | [snails.md](snails.md) |
| Collector urchin, sea cucumber | [urchin-and-cucumber.md](urchin-and-cucumber.md) |
| Cleaner, fire and peppermint shrimp | [shrimps.md](shrimps.md) |
| Firefish | [firefish.md](firefish.md) |

## How to read these pages

Each table sets the value in the code beside the published one. The *Basis* column says how much weight it bears:

- **measured**, or **this species**: published for the thing itself.
- **relative**, or another species named: measured on something similar and carried over.
- **hobby**: reported by aquarium keepers, not measured.
- **fitted**: chosen so that the model as a whole behaves like a known system.
- **assumed**: our choice. Nothing was found, or nothing was looked for.

A dash under *Published* means that we have no source.

The references at the end of each page say how far each source was checked:

- **Read in December 2026**: the page or paper was opened again for this collection, and it holds the numbers quoted. It was not always read from beginning to end.
- **Abstract**: only a summary could be opened. Numbers that it does not show are marked.
- **Not reread**: used when that part of the model was written, and not checked again since.
- **Not opened**: known through another work, through software, or from general knowledge.

The sources and tables were gathered with the help of an AI model (Claude), which also wrote most of the code. Links and numbers were checked as described above, but no expert in these fields has reviewed them yet. That review is what these pages are for.

We link to sources and state what we took from them. Papers are not copied here. Some links lead to a summary, with the full text behind a paywall.

## The assumptions that matter most

These have no measurement behind them, and the results depend on them:

1. **How clogged the live sand is.** The bed lets through 5% of what clean sand would, fitted to the oxygen Jaubert reports under his beds ([sand-bed.md](sand-bed.md)).
2. **How fast bacteria work in the sand.** All five maximum rates are fitted ([chemistry.md](chemistry.md)).
3. **How fast algae films and coralline crusts grow** ([algae.md](algae.md)).
4. **The metabolism of Montipora, Briareum, Zoanthus and the mushrooms.** No rates were found for these species.
5. **How much snails, shrimps and the firefish need to eat**, and how many of their young survive.
6. **The lamp**: its strength, its colours and how the sand and rock reflect it ([water-light-heat.md](water-light-heat.md)).

## Where the model and its sources disagree

Found while these pages were put together. The model has not been changed for them yet.

| What | In the model | Source |
| --- | --- | --- |
| Photosynthesis and respiration of coralline crusts | 0.16 and 0.035 mol O2/m²/day | 0.31 to 0.55 and 0.065 to 0.108, so 2 to 3 times higher ([algae.md](algae.md)) |
| Mature coralline crust | stops laying down lime | goes on, at 0.8 to 9.1 g/m²/day ([algae.md](algae.md)) |
| Light that harms *Ricordea florida* | above 250 µmol/m²/s | does best at 40 to 60 and is stressed in open shallow water ([mushroom-corals.md](mushroom-corals.md)) |
| Photosynthesis of *Stylophora* | 1.40 µmol O2/cm²/h | from 0.20 to about 1.2 ([stony-corals.md](stony-corals.md)) |
| Oxygen that slows denitrification and sulfate reduction | 15 and 4 µmol/L | 7 and 0.7 ([chemistry.md](chemistry.md)) |
| Molting of cleaner shrimps | every 15 days at 28 °C, 18 at 25.5 °C | every 15 days at 24 to 25 °C ([shrimps.md](shrimps.md)) |
| Largest collector urchin | 100 mm | up to 160 mm ([urchin-and-cucumber.md](urchin-and-cucumber.md)) |
| Carbon the sea cucumber absorbs | 30% | 30% in one study, 9.5% in another ([urchin-and-cucumber.md](urchin-and-cucumber.md)) |

## Keeping these pages true

When a constant in the code changes, change its row here in the same pull request. When a new species or process is added, give it a table: value, source, basis. The older design documents ([phase 0 and 1](../phase0_1_technical_spec.md), [phase 2](../phase2_biogeochem_cca.md)) describe the plan at the time, and some of their numbers have since been replaced. Where they differ, the code and these pages hold.
