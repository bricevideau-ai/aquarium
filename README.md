# Aquarium — Procedurally Generated Reef Ecosystem Simulator

A bottom-up, physically and biologically grounded simulation of a procedurally generated **Indo-Pacific Jaubert (plenum) reef tank ecosystem**, built in Rust + Godot 4 with zero-copy SciVis/ANARI compatibility and future GPU acceleration (including [`claspr`](https://github.com/bricevideau-ai/claspr)).

## Workspace Layout

| Crate / Folder | Purpose |
| :--- | :--- |
| `crates/reef-kernels` | `no_std`-friendly, `#[repr(C)]` flat SoA pure compute kernels (D3Q19 Regularized LBM + Smagorinsky LES, conservative explicit & implicit 3D scalar transport, SDF math) |
| `crates/reef-procgen` | Composable `RockPiece` SDF aquascape presets (`central-bommie`, `twin-island-canyon`, `reef-slope-ledge`) respecting the Jaubert open-sand rule (`>= 60%`) + Surface Nets quad/CSR patch baker |
| `crates/reef-core` | Multi-timescale `ReefWorld`, quasi-steady LBM flow, 5-band backward Monte Carlo PAR (Snell refraction, glass TIR, white-sand overhang bounce), thermal & optional evaporation model, `.reef` checkpoints |
| `crates/reef-vis` | Renderer-agnostic `FieldRegistry`, `NaN`-masked `X -> Y -> Z` 3D regular volumes (zero-copy for ANARI `structuredRegular`, VTK, and Godot `ImageTexture3D`), and pure-Rust VTK XML exporter (`.vti` / `.vtu` / `.vtp`) |
| `crates/reef-cli` | Headless simulation runner, automated Phase 0–1 physics verification suite, CSV telemetry & VTK/`.reef` export |
| `crates/reef-godot` | Thin `gdext` (Godot 4) bridge exposing interactive meshes, Viridis scientific overlays, 3D flow vectors, and telemetry |
| `godot/` | Godot 4 viewer project (`scenes/main.tscn`) |
| `docs/` | Living architecture & technical blueprints ([architecture.md](docs/architecture.md), [phase0_1_technical_spec.md](docs/phase0_1_technical_spec.md), [phase2_biogeochem_cca.md](docs/phase2_biogeochem_cca.md)) |

## Quick Start

### 1. Run Unit & Physics Verification (Headless)

```bash
cargo test                                  # fast unit, conservation & checkpoint tests (~3 min)
cargo run --release -p reef-cli -- verify   # long-horizon scenarios (~15 min on 4 cores)
cargo run --release -p reef-cli -- verify --group ecology   # one group: presets, jaubert, clogged, ecology
```

CI runs `cargo test` on Ubuntu and Windows and the `verify` groups as parallel Ubuntu jobs.

### 2. Run a 60-Day Nano Jaubert Simulation & Export SciVis Bundle

```bash
# Default gentle Jaubert nano circulation (two pumps, 800 L/h in all) — cycles & grows 3-morphotype CCA
cargo run --release -p reef-cli -- run --preset central-bommie --seed 42 --flow-lph 800 --days 60 --out outputs/demo

# Stress-test breakdown regime (2200 L/h wavemaker — flushes O2 deep into sand bed)
cargo run --release -p reef-cli -- run --preset central-bommie --seed 42 --flow-lph 2200 --days 60 --out outputs/high_flow
```

Each run writes `tank.toml`, `state.reef`, `telemetry.csv`, and standard VTK XML files (`flow_lbm.vti`, `bulk_water.vti`, `jaubert_sand.vtu`, `surfaces.vtp`) ready for **ParaView** (including ParaView's ANARI renderer), **VisIt**, or **PyVista**.

`state.reef` is a full checkpoint: flow, light, temperature, all chemistry, CCA, algae, the macroalga, detritus, microfauna and snails. Continue a run from it with `--resume`:

```bash
cargo run --release -p reef-cli -- run --resume outputs/demo/state.reef --days 30 --out outputs/demo_day90
```

### 3. Open the Interactive Godot 4 Viewer

```bash
cargo build -p reef-godot
# On a fresh clone, run one headless import (or open in the Godot Editor once) to register the GDExtension:
godot --headless --import --path godot
godot --path godot
```

*(Or open `godot/project.godot` in Godot 4 (`4.6+`) and press Play `F5`.)*

The simulation runs on a background thread, so the viewer stays responsive while it builds a tank, re-solves the flow or fast-forwards days. **Save** and **Load** in the HUD write and read a full checkpoint at `user://tank.reef`.

#### Procedural visuals

Everything drawn is generated, with render-only detail kept separate from what the simulation uses (`reef-procgen`: `shell`, `snail`, `visual_rock`):

- **Snail shells** grow as a generating curve swept along a logarithmic helico-spiral (Raup / Cortie model as written up by Picado), with spiral cords, Gaussian beads, axial ribs, varices and an oblique, thickened lip. Their colour patterns are the space-time record of a reaction-diffusion (Barkley excitable) medium running along the growing lip (Meinhardt, *The Algorithmic Beauty of Sea Shells*), which writes the oblique flames and chevrons of trochids. Each species has four individuals in its pigment atlas, plus per-snail colour jitter and algal fouling. Bodies have the foot, head, cephalic and epipodial tentacles, eyes and operculum.
- **Live rock** is re-meshed at 1.6 mm from the simulation's rock field plus erosion (solution cavities, sponge/worm bore holes, knobs, roughness), with cavity occlusion baked from the distance field. It stays within ~5 mm of the 5 mm simulation surface, so snails still sit on it; its ecology colours come from the nearest simulation patch.
- **Floating-looking lobes**: rock held only by a thin neck is cut away. The cutoffs are part of the tank config (`aquascape.attachment`, `reef_procgen::RockAttachment`), so a saved tank keeps its rock. If a lobe still seems to float, raise "Cut rock necks under" in the HUD and press **Rebuild** (this starts a new tank), or start the viewer with `-- --rock-neck 10`. `--rock-visual-neck` and `--rock-pit-depth` tune the finer drawn rock. The CLI takes `--rock-neck-mm`, `--rock-visual-neck-mm` and `--rock-pit-depth-mm`.
- **Sand grains** are fractured and partly tumbled per instance in the shader (six random fracture planes), with corallite pores, coralline fragments and shell bits.
- **Water**: overhead LED lighting, AgX tonemapping and an in-tank fog volume for depth haze and light shafts.

#### Live water motion (GPU)

The simulation keeps a time-averaged flow (it steps an hour at a time). The viewer instead runs the same lattice-Boltzmann LES live on the GPU (`godot/scripts/water_motion.gd`, compute shaders in `godot/shaders/compute/`):

- **Flow**: `lbm_step.glsl` is a port of `reef_kernels::lbm::lbm_step_cell` (D3Q19, regularized collision, Smagorinsky, Guo forcing, Brinkman sand, free-slip lid), started from the simulation's mean flow and driven by the same pump jets with their pulse schedules. `ReefController.live_flow_setup(refine)` / `reef_core::live_flow_setup` build its inputs: `refine` 1 is the 1 cm simulation lattice, 2 (default on a real GPU) is 5 mm, with the time step shrinking to keep the lattice velocity scale. It runs in real time while the GPU keeps up (at most `max_steps_per_frame` steps a frame, then slow motion).
- **Surface**: `surface_waves.glsl` is a damped capillary-gravity ripple field (1.25 mm grid), forced by upwelling under the lid (kinematic condition), sub-grid turbulence and surface-current shear, and carried by the surface current.
- **Caustics**: `caustics.glsl` turns the ripples into irradiance under the surface from the Jacobian of the refraction map (24 depth slices, blurred by the LED's apparent size). Rock and sand multiply their direct light by it in a `light()` function (`caustic_light.gdshaderinc`), so caustics respect shadows; the light shafts sample the same field.
- **Particles**: marine snow is advected by the live velocity on the GPU, with a random walk for unresolved eddies.

- **Wave box** (`reef_core::wavebox`, HUD toggle or `--wavebox <mm>`): a standing (seiche) wave at the tank's sloshing period, from linear wave theory (`omega^2 = g k tanh(k h)`, `k = n pi / L`; about 0.94 s for the default 60 cm tank over ~25 cm of water, matching Tunze's "about 1 s" for its Wavebox). In the live water the lid of the LES moves with the wave's surface velocity (Ladd moving-wall term), so the sloshing flow, its interaction with the rock and the ripples it carries are computed; the surface also rocks by the analytic `eta`. The simulation keeps its mean flow (a linear standing wave has no mean) and adds the wave's orbital velocity to the near-wall and surface statistics.

The simulation's flow cache now also keeps turbulent kinetic energy (velocity variance over the averaging window plus the Smagorinsky sub-grid part). Each surface patch's boundary layer and wall shear use the RMS speed of mean flow, turbulence and wave motion combined, with a mass-transfer gain for oscillatory flow (Falter et al. 2004; Reidenbach et al. 2006). Gas exchange and evaporation see the wave's surface velocity. `.reef` checkpoints are now format 3 (format 2 files are refused).

The fields are global shader uniforms (`water_velocity`, `water_surface`, `water_caustics`, see `water_common.gdshaderinc`) so future corals, algae and animals can sample the live flow. Compute shaders need importing: open the project in the editor once, or run `godot --headless --import --path godot`. `--flow-refine N` overrides the lattice; `--water-warmup S` runs S seconds of water before a `--screenshot`; `REEF_WATER_DEBUG=/tmp/prefix` also dumps slices of the fields.

#### Cutting through the reef

**Cut Through Reef** in the HUD takes away the front, back, left or right of the tank up to a vertical plane; **Cut depth** moves the plane. The cut shows the solid rock and the sand below it in the chosen sand view, read from the simulation's sand cells and blended between them (`crates/reef-godot/src/section.rs`; the shaders drop the removed part with `section_cut.gdshaderinc`). From the command line: `--cut front,0.5` (side, depth 0-1), for example with `--bed 4` for H2S. Porewater H2S is drawn on a logarithmic scale, 0.01 to 10 mg/L. Time since surfaced is only recorded at the glass, so that view is grey on the cut.

#### Live sand surface

The top of the sand is a 2.5 mm heightfield (`reef_core::sandbed`, formulas in `reef_kernels::granular`) that changes by bed load from the near-bed flow (Wilcock & Crowe 2003, coarse aragonite plus a 0.4 mm fines class), bioturbation creep (Roering et al. 1999 nonlinear law, particle biodiffusivity from the meiofauna and ceriths), avalanches above 38 deg back to the 34 deg angle of repose, and animals. Ceriths plough a furrow along each hop; `plough`, `excavate`, `sift` and `convey` are ready for future diggers and all conserve sand volume. Every cell has a Hirano active layer and a substrate with their own fines fraction; the columns along the glass keep a 2 mm layered record (fines, time since surfaced) mixed by biodiffusion and sorted by sieving, which the cutaway draws (bed overlays 6 and 7). The flow, light and chemistry grids still see the initial bed. `cargo run --release -p reef-core --example sand_bed -- <days> [state.reef] [out.reef]` prints the near-bed flow and daily sand statistics (`DIG=x,z,r,depth` digs a test pit first); `--example sand_wall -- state.reef` prints wall columns. The viewer takes `--load state.reef`. `.reef` checkpoints are now format 6 (format 4 and 5 saves predate the current thin-neck rock cut and need a new tank). Sources and assumptions: the "Sand bed granular physics" doc.

A new tank starts with one 0.25 g sprig of *Sargassum ilicifolium* on the rock (`reef_core::macroalga`; `macroalga.sargassum = false` in the tank config leaves it out). It takes nitrate, ammonium, phosphate and dissolved inorganic carbon from the water cells its leaves occupy, stores them (Droop quota), photosynthesises in the light that reaches it, and lengthens branch by branch until it trails under the surface. It keeps a tough holdfast that sprouts again when the plant is grazed bare, and from 3 g on it seeds the rock around it: up to eight plants, each with its own share of light and nutrients. Its canopy shades the rock and sand below, it leaks dissolved organic carbon, and shed leaves rot and give their nutrients back. Carbon, nitrogen and phosphorus are accounted for exactly (`tests/macroalga.rs`). In the viewer the plant is a generated mesh (`reef_procgen::sargassum`) whose branches are simulated on the GPU as floating, bending chains pushed by the live flow (`plant_sway.glsl`). The HUD box "Sargassum (macroalga)" adds a sprig or takes the plant out, with the nutrients in it; `--no-sargassum` starts without one. `.reef` checkpoints are now format 13; format 12 files load with *Stylophora* as their only stony coral, format 11 files load without *Xenia*, format 10 files without corals, format 9 files without sea cucumbers, format 8 files with their one plant, format 7 files without any. `cargo run --release -p reef-core --example sargassum_growth -- <days> [start.reef] [out.reef]` prints its growth next to the water chemistry (`BARE=1` for the same tank without it, `URCHINS=1` with an urchin). Not modelled: the plant slowing the flow and seasons.

Collector urchins (*Tripneustes gratilla*, `reef_core::urchin`) are off by default: the HUD field "Collector urchins", `--urchins N` in the viewer and `reef-cli run --urchins N` put in animals 2 cm across. They walk over rock and glass, mostly at night, browse the Sargassum within reach and scrape algae and coralline off along their path, which stays bare until it is overgrown again. Food passes through a gut; carbon, nitrogen and phosphorus go to growth, respiration, excretion, feces and litter without loss (`tests/urchin.rs`). The skeleton is built from the water's calcium, magnesium and alkalinity, and an urchin that finds too little to eat dies. The drawn animal is a generated mesh (`reef_procgen::urchin`); on the back glass its trail is cut into the drawn coralline at 2 mm. Not modelled: spawning and covering itself with rubble.

Sea cucumbers (the black *Holothuria atra*, `reef_core::cucumber`) are also off by default: the HUD field "Sea cucumbers", `--cucumbers N` in the viewer and `reef-cli run --cucumbers N` put in animals 8 cm long. One creeps over the open sand day and night, swallows the top grains with the detritus, diatoms, cyanobacteria and buried waste among them, digests part of that, dissolves a trace of the aragonite in its gut and drops the rest behind it as pellets that crumble within two days. The sand is really moved: it is taken from and given back to the live sand surface with its fines, so the animal leaves a shallow track of clean grains and a trail of pellets. Carbon, nitrogen, phosphorus and sand volume are conserved (`tests/cucumber.rs`). An animal that finds too little shrinks, and dies below a fifth of its best weight. The drawn animal is a generated mesh (`reef_procgen::cucumber`) bent along its simulated path by `cucumber.gdshader`. `CUCUMBERS=1` adds one to the `sargassum_growth` example. Not modelled: splitting in two, the toxin of a dying animal, climbing on rock, and any extra porewater flushing.

Snails (`reef_core::snail_life`) live from what they find. Each has a body condition, its soft tissue against that of a well-fed snail in the same shell: food above its upkeep adds tissue, then shell (made from calcium and alkalinity of the water) and eggs; a hungry snail burns its tissue, slows down and dies below 0.4. A new tank starts with four *Trochus* and four ceriths; the HUD fields and `--trochus N`, `--cerith N`, `--stomatella N` set the numbers, and `reef-cli run` takes the same options. Ceriths lay egg masses that hatch as crawling young. *Stomatella* (off by default), a flat ear shell carried by an animal too large for it, hides under the rock by day and grazes at night, and sheds eggs and sperm on nights around the full moon, every 29.5 days. *Trochus* do not breed. Young ones appear a few millimetres long after a nursery time, as many as the parents' eggs and the food allow, up to 60 of a kind. Besides the algae you can see, rock and glass carry a thin invisible film of microalgae and bacteria that grows on light and dissolved organic carbon and feeds the *Trochus* and *Stomatella*. Nori hung for them (HUD field, `--nori 0.1` in g/day) is taken out and replaced every day. Carbon, nitrogen, phosphorus and alkalinity balance (`tests/snails.rs`). `TROCHUS`, `CERITH`, `STOMATELLA` and `NORI` set them in the `sargassum_growth` example. The film's rates, the tissue and shell masses, the upkeep and the number of surviving young are assumed. Not modelled: a *Stomatella* shedding its tail, old age, predators and visible egg strings.

Stony corals (*Stylophora pistillata*, `reef_core::coral`) are off by default too: the HUD field "Stylophora", `--corals N` in the viewer and `reef-cli run --corals N` put up to four fragments 3.5 cm high on the rock. A colony is a tree of branches under a film of tissue whose symbiotic algae photosynthesise in the light it gets; it also strains drifting particles from the water and takes up ammonium, nitrate and phosphate. It calcifies day and night, faster in the light and in water with more aragonite saturation and bicarbonate, and takes one calcium and two alkalinity from the water for each mole. That aragonite is its growth: most of it lengthens the tips, which fork, keep clear of each other and of rock, sand and glass, and round the colony off. Unfed or in the dark it starves, outside 20 to 30 C it bleaches, and a dead one leaves its skeleton. Carbon, nitrogen, phosphorus, calcium and alkalinity balance (`tests/coral.rs`). The drawn colony (`reef_procgen::stony`) is the simulated tree melted into one skin, with a polyp every 1.4 mm that opens at night. Large colonies draw alkalinity down fast, as in a real tank without dosing. `CORALS=1` (and `CORAL_CM=8`) adds them to the `sargassum_growth` example. Not modelled: spawning, breaking, stinging neighbours, being eaten, and any effect of the coral on the flow.

Two more stony corals share all of that. *Seriatopora hystrix* (HUD field "Hystrix", `--hystrix N`, `HYSTRIX=2` in the example) is a thicket of thin branches that taper to sharp tips, 2 to 4 mm thick further down, with its polyps in rows along them. *Montipora capricornis* (HUD field "Montipora", `--montipora N`, `MONTIPORA=2`) is one thin sheet that winds up a short column like a loose scroll (`reef_core::coral_sheet`): its rim grows outwards in lobes and soft waves, new turns start on top, and the plates shade what is below, their own lower turns included. Its polyps are tiny and sit on the upper face only. A new stony coral needs an entry in `StonySpecies` with its own `Traits` (rates, growth form, sizes), a `Look` in `reef_procgen::stony`, and colours in `STONY_CORALS` of `main_viewer.gd`. Photosynthesis and respiration of the hystrix are measured; its calcification, and all rates of the Montipora, are assumed to be near those of *Stylophora*. Not modelled: branches that fuse where they touch, and how light and current change the shape of the plates.

Pulsing soft corals (*Xenia umbellata*, `reef_core::mat_coral`) are off by default as well: the HUD field "Xenia", `--xenia N` in the viewer and `reef-cli run --xenia N` put in up to four fragments of 25 polyps. Each head is a fleshy stalk under a crown of polyps; it photosynthesises, takes up dissolved organic carbon, ammonium, nitrate and phosphate, buds new polyps and divides once it is large, so that a fragment becomes a mat that creeps over lit rock and, if nobody cleans it, the back glass. It uses neither calcium nor alkalinity. The polyps beat about 40 times a minute, more slowly in heat, at low pH or when hungry, and a coral that beats less photosynthesises less. Its crowns shade what grows below; snails and urchins walk around the stalks. Hungry heads draw in their polyps and in the end rot. Carbon, nitrogen, phosphorus and alkalinity balance (`tests/mat_coral.rs`). The drawn heads (`reef_procgen::mat_coral`) carry polyps (`reef_procgen::polyp`) that open and close their eight feathered tentacles in `xenia.gdshader` and lean with the live current. Other corals that spread as a mat with polyps on top can reuse all of this: a new one needs an entry in `MatSpecies` with its own `Traits` (rates, sizes, spacing, stalk or crust, beat or none, lime or none), a `PolypShape`, and a shader and colours in `MAT_CORALS` of `main_viewer.gd`; all species share the room and the light. Taking a fragment out takes out all that has grown from it. `XENIA=2` adds it to the `sargassum_growth` example. Not modelled: its toxins, overgrowing living corals, anything that eats it, sudden crashes of a whole stand, its sclerites, spawning, and any effect of its beat on the flow.

The second mat coral is *Briareum violaceum* (HUD field "Briareum", `--briareum N`, `BRIAREUM=2` in the example; fragments of 20 polyps). It has no stalks: pads of purple crust 2.5 mm thick hug the rock and join into one skin under a lawn of polyps with hardly a stalk, whose arms are long green strings that float in the current and do not beat. How far they are out is one number between closed, with only bumps on the crust, and fully extended: it falls with bad condition and bleaching, at night, when a snail or urchin comes close, and for a few days about every two months while the colony sheds its skin. That is for looks only: feeding and photosynthesis follow light and condition. In good conditions a patch gets some 2.5 cm wider a month. The crust is full of needles of calcite, so it does take calcium and alkalinity, a few times less than a stony coral, and slows down where alkalinity is low. Its green protein glows under the UV lamp, where a polyp is out. Its rates are assumed from relatives and aquarium experience, as none are published. Not modelled: overgrowing its neighbours alive, which real ones do.

"Hold night" in the HUD shows the tank after dark, and "UV light at night" (`--night --uv`) lights it with a dim violet lamp under which living things fluoresce as measured: the corals green (510 to 516 nm) and cyan (490 to 501 nm) by their proteins (*Briareum* green too, its strength is assumed), the coralline algae orange-red, and all chlorophyll deep red. The lamp is only for looking and changes nothing in the simulation.

`godot --path godot res://scenes/shell_gallery.tscn` opens a close-up gallery of the snails (`-- --view 1` Trochus, `2` / `6` Cerith, `4` side, `5` from below, `8` / `9` *Stomatella*). In the main viewer, `-- --view tx,ty,tz,distance,yaw,pitch` places the camera, and the scroll wheel now zooms in to 3 cm.
