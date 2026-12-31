# Sources and assumptions

What the simulation takes from published work, what it assumes, and where we have doubts. It is written so that someone who knows a species, or seawater, or sand, can check our numbers without reading the code.

**Found something wrong, or know a better number?** [Open an issue](https://github.com/bricevideau-ai/aquarium/issues) with the row it concerns and, if you can, a link to the source. A measured value for anything marked *assumed* is just as welcome.

| Topic | Page |
| --- | --- |
| Seawater, gas exchange, bacteria, sulfide, dissolution of the sand | [chemistry.md](chemistry.md) |
| Protein skimmer | [skimmer.md](skimmer.md) |
| Oily film on the water, nitrogen in coral mucus | [surface-film.md](surface-film.md) |
| Water changes, limewater, two-part dosing | [water-care.md](water-care.md) |
| Refugium | [refugium.md](refugium.md) |
| Start-up of a new tank: growth of bacteria, die-off, ammonia | [cycling.md](cycling.md) |
| Water through the sand, moving grains | [sand-bed.md](sand-bed.md) |
| Flow, waves, light, heat, evaporation | [water-light-heat.md](water-light-heat.md) |
| Coralline crusts, film algae, cyanobacteria, Sargassum | [algae.md](algae.md) |
| Halimeda, Caulerpa, Chaetomorpha, Gracilaria, sea lettuce, bubble algae | [seaweeds.md](seaweeds.md) |
| Stylophora, Seriatopora, Montipora | [stony-corals.md](stony-corals.md) |
| Acropora: staghorn, tenuis, table, humilis | [acropora.md](acropora.md) |
| Caulastrea, torch, hammer, frogspawn, wall hammer, Lobophyllia, Goniopora, Favites | [large-polyp-corals.md](large-polyp-corals.md) |
| Xenia, Briareum, Zoanthus | [mat-corals.md](mat-corals.md) |
| Discosoma, Rhodactis, Ricordea | [mushroom-corals.md](mushroom-corals.md) |
| Sarcophyton, Lobophytum, Sinularia | [leather-corals.md](leather-corals.md) |
| The current each coral likes | [current-and-corals.md](current-and-corals.md) |
| Trochus, Astraea, spiny star snail, Turbo, ceriths, Stomatella, dove snails, Nassarius, hermit crabs | [snails.md](snails.md) |
| Emerald crab, brittle star | [crab-star.md](crab-star.md) |
| Sand-sifting star, serpent star | [sea-stars.md](sea-stars.md) |
| Collector and long-spined urchins, sea cucumber | [urchin-and-cucumber.md](urchin-and-cucumber.md) |
| Bubble-tip anemone, giant clam, feather duster | [anemone-clam-worm.md](anemone-clam-worm.md) |
| Cleaner, fire, peppermint and coral banded shrimp | [shrimps.md](shrimps.md) |
| Firefish | [firefish.md](firefish.md) |
| Tangs, clownfish, anthias, cardinalfish, wrasse | [reef-fishes.md](reef-fishes.md) |
| Blue tang, foxface, flame angelfish, gramma, chromis, yellow wrasse, blenny, watchman gobies, mandarin | [more-reef-fishes.md](more-reef-fishes.md) |
| Tanks laid out after real ones | [showcase-tanks.md](showcase-tanks.md) |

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

## Where the numbers are in the code

- Every number that is a choice or a measurement should be a constant with a name, and a comment that gives its unit and where it comes from. It stands at the top of the file that uses it.
- Those that several files share have their own place in `crates/reef-kernels/src`: `units.rs` (units, molar masses), `seawater.rs` (density, viscosity, heat) and `rates.rs` (how rates follow temperature and concentration).
- The coefficients of published fits, such as the solubility of oxygen, stay in their formula in the order of the paper, so that they can be compared term by term.
- `scripts/list_bare_numbers.py` counts the numbers without a name in each file, and lists them for the files you give it. The water, the sand, light, algae films, coralline, corals, seaweed, the animals with all their ways of moving, the refugium and the pumps have been gone through. So have the shapes of the rock and the sand, and the bodies of corals, seaweed and animals (`crates/reef-procgen`). In the bodies, what can be compared with a living animal has a name or stands in a table that says what it is; the numbers left in the formulas draw a curve between them, by eye. The part of the viewer that is written in Rust (`crates/reef-godot`) has been gone through in the same way, and so have the command line tool and the export of results. In the scripts and shaders of the viewer (`godot`), what the simulation shares with them and what says how things behave has a name; places and sizes on the panels, and the numbers that shape a colour or a pattern by eye, stand where they are used.

## The assumptions that matter most

These have no measurement behind them, and the results depend on them:

1. **How clogged the live sand is.** The bed lets through 5% of what clean sand would, fitted to the oxygen Jaubert reports under his beds ([sand-bed.md](sand-bed.md)).
2. **How fast bacteria work in the sand.** All five maximum rates are fitted ([chemistry.md](chemistry.md)).
3. **How fast algae films, the algae in the sand and coralline crusts grow** ([algae.md](algae.md)), and how much the worms of the sand pump ([sand-bed.md](sand-bed.md)).
4. **The metabolism of Montipora, Caulastrea, Lobophyllia, Goniopora, Briareum, Zoanthus, the mushrooms, Lobophytum and Sinularia.** No rates per area were found for these species.
5. **How strong a current the soft corals and mushrooms like**, in cm/s. Keepers only say calm, moderate or strong ([current-and-corals.md](current-and-corals.md)).
6. **How much snails, shrimps and fishes need to eat**, and how many of their young survive.
7. **The lamp**: its strength, its colours and how the sand and rock reflect it ([water-light-heat.md](water-light-heat.md)).

## Where the model and its sources disagree

The rule is to follow the literature unless there is a good reason not to. These are the known exceptions, with the reason:

| What | In the model | Source | Why |
| --- | --- | --- | --- |
| Mature coralline crust | stops laying down lime | goes on, at 0.8 to 9.1 g/m²/day ([algae.md](algae.md)) | planned, not built yet |
| Photosynthesis of *Stylophora* | 1.40 µmol O2/cm²/h at most | from 0.20 to about 1.2 ([stony-corals.md](stony-corals.md)) | sources differ sixfold. The highest was measured below full light, and starved or barely fed corals gave the lowest |
| Respiration of *Acropora tenuis* | 0.30 µmol/cm²/h | 0.06 to 0.12 at night in this species, about 0.49 in *A. millepora* ([acropora.md](acropora.md)) | sources differ fourfold; the lowest is far below any other coral here |
| Light that saturates *Gracilaria* and *Valonia* | 150 and 100 µmol/m²/s | 380 to 480, and 320 to 370 in a relative ([seaweeds.md](seaweeds.md)) | measured in full tropical sun; plants grown in the dimmer light of a tank adapt to it |
| Carbon the sea cucumber absorbs | 30% | 30% in one study, 9.5% in another ([urchin-and-cucumber.md](urchin-and-cucumber.md)) | the first study also gives the nitrogen we use |
| Dissolution of the sand | 40 times slower than measured on loose grains | [chemistry.md](chemistry.md) | packed grains under a biofilm; the result hardly depends on it |

## Keeping these pages true

When a constant in the code changes, change its row here in the same pull request. When a new species or process is added, give it a table: value, source, basis. The older design documents ([phase 0 and 1](../phase0_1_technical_spec.md), [phase 2](../phase2_biogeochem_cca.md)) describe the plan at the time, and some of their numbers have since been replaced. Where they differ, the code and these pages hold.
