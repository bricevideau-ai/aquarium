# Procedurally Generated Reef Ecosystem — Architecture & Phase 0–1 Blueprint

> [!NOTE]
> This is a living design document covering the overall multi-phase architecture and the detailed technical design for **Phase 0 (Physical Tank & Procedural Aquascape)** and **Phase 1 (Water Flow, Spectral Light & Heat)** before any code is written.

---

## 1. Vision, Reference Biotope & Starter Tank

### Reference Ecosystem: Indo-Pacific Shallow Reef (Coral Triangle)
Anchoring the simulation to a single real-world biotope keeps water parameters, lighting spectra, growth rates, and trophic interactions scientifically coherent:
- **Temperature:** `25.5 °C` (typical natural range `24.5–26.5 °C`)
- **Salinity:** `35.0 ppt` (`SG ≈ 1.0264` at `25.5 °C`)
- **Target Reef Chemistry (Phase 2+):** `pH 8.15–8.25`, Alkalinity `~2.7 meq/L` (`7.5 dKH`), `Ca²⁺ ~420 mg/L`, `Mg²⁺ ~1300 mg/L`, oligotrophic `NO₃⁻` / `PO₄³⁻`
- **Ecological Progression:** Bare live rock & aragonite → Crustose Coralline Algae (CCA) → Microfauna, biofilm & lower algae (diatoms, film/turf) → Herbivorous/detritivorous invertebrates (*Trochus*, *Cerithium*, *Nassarius*, etc.) → Corals, macroalgae, and fish.

### Starter POC Tank (Parametric & Scalable)
- **Dimensions:** `0.60 m` (X, length) × `0.40 m` (Y, height) × `0.40 m` (Z, depth) — `96 L` gross volume
- **Coordinate Convention:** Right-handed **Y-up**, strict **SI units** (`m`, `s`, `kg`, `°C`/`K`, `mol/m³`, `µmol/m²/s`, `Pa`), matching Godot 4 directly.
- **Jaubert Vertical Stack (Y-axis):**
  - `0.000 – 0.020 m` (`2 cm`): **Plenum void** (supported by egg-crate/spacers)
  - `0.020 m`: **Bottom mesh screen** (permeable to water/solutes/microbes, impermeable to coarse aragonite)
  - `0.020 – 0.110 m` (`~9 cm`): **Coarse aragonite sand bed** (`2–5 mm` grain size, porosity `ϕ ≈ 0.42`, slightly contoured top surface)
  - `mid_screen_depth: Option<f32>`: **Mid-bed window screen** that stops digging gobies and snails (4.5 cm down by default)
  - `0.110 – 0.370 m` (`~26 cm`): **Open water column** (`~62 L` open water + `~14 L` sand/plenum pore water ≈ `~76 L` net water)
  - `0.370 – 0.400 m` (`3 cm`): **Top headspace / glass rim**

---

## 2. Multi-Timescale & Multi-Scale Architecture

A reef spans **milliseconds** (turbulent jets, surface ripples) to **months** (plenum maturation, coralline crust expansion, coral calcification). Running 60 Hz fluid dynamics for 6 simulated months is infeasible, so the simulation separates **fast quasi-steady physical fields** from **slow transport & ecological dynamics**:

```mermaid
flowchart TD
    Geo["Phase 0: Tank Geometry & Live Rock SDF\n(Updates rarely: scaping, coral growth)"]
    Hw["Hardware State\n(Pumps, Light Schedule, Heater)"]

    subgraph FastFields ["Quasi-Steady Physical Fields (Recomputed on change)"]
        Flow["Flow Solver (D3Q19 LBM + LES)\nVelocity u, Shear tau_w, Boundary Layer delta_bl, Bed Pressure"]
        Light["Spectral Light Solver (5-Band Monte Carlo)\nSurface PAR/PUR, 3D Volumetric Irradiance"]
    end

    subgraph SlowSim ["Time-Accelerated Simulation (Minutes -> Days/Months)"]
        Heat["Thermal & Evaporation Model\n(Advected T, Heater PID/Thermostat, Water Loss)"]
        Chem["Phase 2: Jaubert Percolation & Chemistry\n(2.5D Sand/Plenum Redox, O2/pH, Aragonite Buffering)"]
        Eco["Phase 2-4: Biology & Ecology\n(2D Surface CCA/Algae, Microfauna Fields, Invert Agents)"]
    end

    Render["Godot 4 Visualizer\n(3D Meshes, Scientific Overlays, Real-Time Shaders)"]

    Geo --> Flow
    Geo --> Light
    Hw --> Flow
    Hw --> Light
    Hw --> Heat

    Flow --> Heat
    Flow --> Chem
    Flow --> Eco
    Light --> Heat
    Light --> Eco
    Heat --> Chem
    Heat --> Eco
    Chem --> Eco
    Eco -. "Long-term growth changes geometry" .-> Geo

    Flow --> Render
    Light --> Render
    Heat --> Render
    Eco --> Render
```

### Spatial Representation by Natural Dimensionality (Built to Scale)
Instead of a single uniform fine 3D grid (which explodes at $O(N^3)$ when scaling from 96 L to 1000+ L), every physical layer uses the dimensionality it actually needs:

| World Layer | Spatial Structure | Starter Tank Resolution | Scaling Behavior | Primary Data Stored |
| :--- | :--- | :--- | :--- | :--- |
| **Bulk Water Column** | 3D Eulerian Grid | `1.0 cm` cells (`60 × 30 × 40 = 72k` cells) | Coarse grid / chunks | Solid fraction, velocity $\mathbf{u}$, eddy viscosity $\nu_t$, $T$, volumetric light, bulk solutes |
| **Jaubert Sand & Plenum** | 2.5D Layered Columns + Plenum | `2.0 cm` XY × `0.5 cm` Z (`30 × 20 × 18 = 10.8k` cells) | $O(X \cdot Y \cdot Z_{\text{bed}})$ (independent of tank height) | Porosity, permeability, vertical flux, $T$, O₂, pH, redox, NH₄/NO₂/NO₃, Ca²⁺/Alk, infauna bioturbation |
| **Sessile Surfaces** | 2D Surface Patch Graph (on rocks, glass, sand top) | `~5–8 mm` patches (`~15k–30k` patches) | $O(N^2)$ surface area | Position, normal, area, material, neighbor links, cached PAR/PUR, near-wall $|\mathbf{u}|$, $\delta_{\text{bl}}$, detritus, CCA/algae cover |
| **Fauna (Phase 3–4)** | Hybrid Density Fields + Discrete Agents | Per-patch / per-sand-layer densities + agent list | Constant for microfauna; $O(M)$ for macro-inverts | Microfauna densities (pods, worms, microbes); discrete snail/invert positions & states |

---

## 3. Repository & Crate Structure (`claspr`-Ready)

The core simulation is strictly decoupled from Godot 4 so we can run headless long-horizon ecological tests in seconds and swap renderers or plug in GPU acceleration cleanly later.

```text
aquarium/
├── Cargo.toml                  # Rust workspace
├── crates/
│   ├── reef-kernels/           # no_std-friendly pure compute kernels & #[repr(C)] SoA types
│   ├── reef-procgen/           # Composable SDF live rock, sand topography, Surface Nets baker
│   ├── reef-core/              # World state, schedulers, multi-timescale runner, .reef snapshots
│   ├── reef-vis/               # Renderer-agnostic FieldRegistry, VTK XML (.vti/.vtu/.vtp) & future ANARI adapter
│   ├── reef-cli/               # Headless simulation runner, benchmarks, CSV/VTK/.reef export
│   └── reef-godot/             # Thin gdext bridge consuming reef-vis (meshes, attributes, 3D textures)
└── godot/                      # Godot 4 project (camera, UI, shader overlays, eventual PBR)
```

### `claspr` Compatibility Rules (Zero-Cost Upfront Habit)
Because [`claspr`](https://github.com/bricevideau-ai/claspr) compiles single-source Rust (`rust-gpu`) to OpenCL kernels, `reef-kernels` will follow three simple rules from day one:
1. **Flat Structure-of-Arrays (SoA) slices** (`&[f32]`, `&mut [f32]`, `&[u32]`) and `#[repr(C)]` POD parameter structs—no heap allocations, `Vec`, or trait objects inside kernels.
2. **Pure index-addressed per-element functions** (e.g., `lbm_collide_stream_cell(idx, ...)`, `trace_light_ray(ray_idx, ...)`).
3. **CPU execution via `rayon` initially**, behind a lightweight `ComputeBackend` abstraction so hot kernels can be lifted to `claspr` or Vulkan/WGSL compute whenever scaling demands it.

---

## 4. Phase 0 Design: Procedural Live Rock & Tank Assembly

### Composable Rock-Piece SDF Architecture
Phase 0 generates the aquascape fully procedurally from a seed, **but stores it as an explicit list of placed rock pieces** (`Vec<RockPiece>`):
- Each `RockPiece` has: `id`, `seed`, `archetype` (`Boulder`, `Shelf`, `Arch`, `Branch`, `Rubble`), `transform` (position, rotation, scale), `carving_params` (cavity scale, overhang bias, surface roughness), and `macroporosity`.
- The combined rock field is evaluated via smooth-union SDFs over the placed pieces, resting stably on the contoured aragonite sand heightfield.
- **Why this matters:** In Phase 0, an automated placer arranges pieces to create realistic overhangs, crevices, and caves while enforcing **Jaubert constraints** (keeping `≥ 60%` of the sand bed open so the plenum can breathe, maintaining glass clearance for flow and cleaning). Later, a manual aquascaping UI simply lets users move, rotate, add, or remove `RockPiece` entries in the exact same pipeline.

### Dual Baking From the SDF
Whenever the aquascape changes, a deterministic baker derives:
1. **3D Voxel Solid Fraction & Porosity** on the bulk flow/light grid (including sub-voxel surface normals for accurate wall reflection and bounce-back).
2. **Surface Mesh + 2D Surface Patch Graph** (via Marching Cubes / Dual Contouring + area-regularized remeshing):
   - Provides the visual mesh for Godot 4.
   - Provides an explicit adjacency graph of roughly equal-area surface patches (`~5–8 mm` across) covering all rocks, glass walls, and the sand surface—ready for radial CCA growth in Phase 2 and snail pathfinding in Phase 4.

---

## 5. Phase 1 Design: Water Flow, Spectral Light & Heat

### 5.1 Water Flow Solver (D3Q19 LBM + Smagorinsky LES)
- **Lattice:** 3D 19-velocity (`D3Q19`) Lattice Boltzmann Method on the open-water + upper-sand interface grid (`60 × 30 × 40` at `1 cm` = `72k` cells; ping-pong SoA buffers ≈ `11 MB`).
- **Wide Flow Regime (Gentle Jaubert Default → Stress-Test Breakdown):**
  - **Jaubert Nano Default:** Two 400 L/h powerheads (`800 L/h`, `8.3×` tank volume/hr; `5–10×` is the usual advice) in the two back corners, each aimed slightly up at the opposite front corner so their jets cross above the rock rather than hitting it or scouring the sand bed, to preserve the hypoxic/anoxic denitrification zone in the deep sand bed.
  - **Configurable Breakdown Range:** Supports `50 L/h` up to `2500+ L/h` (from near-stagnant flow up to heavy wavemaker jets) specifically so the simulation can **emerge realistic failure modes**—e.g., too little flow causing boundary-layer starvation and dead zones, vs. excessive flow creating strong pressure gradients at the sand surface that flush $\text{O}_2$ into the bed and collapse denitrification.
- **Stability Across Regimes:** Using a **Regularized (or MRT) collision operator** paired with a **Smagorinsky Large-Eddy Simulation (LES)** subgrid turbulence model ($\nu_{\text{eff}} = \nu_0 + (C_s \Delta x)^2 |S|$) keeps the solver accurate at gentle laminar/transitional nano flows ($Re \sim 10^3$) *and* unconditionally stable if a user cranks pumps into turbulent wavemaker regimes ($Re \sim 10^4+$).
- **Boundaries & Forcing:**
  - **Glass & Live Rock:** Half-way bounce-back (cleanly handles jagged caves and overhangs).
  - **Circulation Pumps:** 1–2 configurable submersible pumps (position, aim vector, flow rate `L/h`, jet cone angle, optional gentle alternating/pulse schedule) injecting momentum via Guo forcing.
  - **Top Water Surface:** Free-slip rigid lid for bulk flow, extracting surface velocity/agitation to estimate surface ripple amplitude (for light refraction and gas exchange / evaporation).
  - **Sand-Bed Interface:** Porous resistance (partial bounce-back / Brinkman drag) over the top 1–2 cm of coarse sand.
- **Derived Biological & Percolation Outputs (Cached per Quasi-Steady State):**
  - Bulk 3D time-averaged velocity $\bar{\mathbf{u}}$ and turbulent viscosity $\nu_t$.
  - Per-surface-patch tangential flow speed $|\mathbf{u}_t|$, wall shear stress $\tau_w$, and **diffusive boundary layer thickness** $\delta_{\text{bl}}$ (governs nutrient/$\text{HCO}_3^-$ uptake by coralline algae and detritus settling/resuspension!).
  - **Bottom pressure gradient & shear** ($\nabla_{xz} P(x, z)$, $\tau_{\text{bed}}$) along the sand-water interface (directly drives advective porewater flushing in Phase 2, letting excessive flow naturally disrupt denitrification!).

### 5.2 Spectral Light & PAR Solver (5-Band Monte Carlo Ray-Tracing)
- **Spectral Discretization (5 Bands across `400–700 nm`):**
  1. **Violet / Near-UV** (`400–430 nm`)
  2. **Royal Blue** (`430–475 nm`)
  3. **Cyan** (`475–520 nm`)
  4. **Green / Yellow** (`520–585 nm`)
  5. **Red / Far-Red** (`585–700 nm`)
  - Seawater absorbs red light orders of magnitude faster than blue ($K_d(\lambda)$ from realistic Case-1 oligotrophic reef seawater spectra, extensible later with turbidity/yellowing from DOC & phytoplankton).
  - Retaining 5 bands gives us true **PAR** ($\sum I_b$, `µmol photons/m²/s`) *and* species-specific **PUR** (crucial because Indo-Pacific crustose coralline algae thrives on dimmer blue/green light in crevices where high-PAR green turf algae cannot dominate!).
- **Optical Transport Physics:**
  - Configurable overhead LED/T5 fixture(s): mounting height, emitter dimensions, optics beam angle, per-channel dimming spectrum, and diurnal photoperiod curve (sunrise → midday peak → sunset → moonlight).
  - **Air-Water Interface:** Snell refraction + Fresnel reflection perturbed by flow-driven surface ripple slope statistics.
  - **Tank Glass:** Interior **Total Internal Reflection (TIR)** on side/back glass (a major contributor to light distribution in real glass aquariums!).
  - **Rock & Sand Interactions:** Raymarching against the rock SDF / BVH with **1–2 indirect diffuse bounces**—white aragonite sand (`albedo ~0.65–0.75`) bounces substantial diffuse PAR upward onto rock overhangs!
- **Caching:** Recomputed asynchronously when geometry, turbidity, or fixture keyframes change; diurnal light at any timestamp interpolates smoothly between cached spectral keyframes.

### 5.3 Thermal & Evaporation Model
- **3D Advection-Diffusion:** Temperature $T$ is advected by the cached flow field $\bar{\mathbf{u}}$ with turbulent diffusivity $\alpha + \nu_t / Pr_t$ in open water and slow thermal conduction into the sand bed. (This also dry-runs the exact scalar transport kernel needed for O₂ and dissolved solutes in Phase 2!)
- **Heat Budget:**
  - **Heater:** Submersible thermostat (e.g., `75 W`, setpoint `25.5 °C`, `±0.2 °C` hysteresis).
  - **Internal Heat:** Pump electrical dissipation (`~3–10 W`) + fraction of absorbed optical radiation.
  - **Losses:** Conductive/convective heat transfer through glass walls to room ambient (`~21 °C`) + **latent heat of evaporation** at the air-water surface (driven by surface agitation, water-air temperature difference, and room relative humidity).
- **Optional Water-Level / Osmolator Mode (`WaterLevelMode`):**
  - Evaporative **cooling** is always computed in the heat budget.
  - Physical water removal is optional via `WaterLevelMode`:
    - `IdealAutoTopOff` *(default)*: assumes ideal pure-water replenishment so water height and salinity remain fixed without forcing osmolator management.
    - `OpenEvaporation`: actually reduces water column height and concentrates salinity (for optional manual top-off or osmolator failure scenarios).

---

## 6. Reserved Hooks for Phases 2–4 (No Rewrites Needed)

- **Phase 2 (Jaubert Percolation, Chemistry & CCA):**
  - Sand-water interface pressure gradients $\nabla_{xz} P(x, z)$ + near-bed shear $\tau_{\text{bed}}$ from Phase 1 drive the top boundary condition of the 2.5D sand/plenum advection-diffusion-reaction solver (O₂, redox, pH, Ca²⁺/Alk aragonite dissolution, N-cycle)—naturally reproducing denitrification breakdown if flow is too aggressive.
  - Every surface patch already holds `(PAR_5band, flow_speed, boundary_layer_thickness, temperature, neighbors)`—everything needed for realistic **Crustose Coralline Algae** germination, radial spread, and calcification rate!
- **Phase 3 (Detritus, Lower Algae & Microfauna):**
  - Wall shear stress $\tau_w$ determines where uneaten food and detritus settle vs. stay suspended.
  - Sand-bed microfauna/meiofauna density fields directly modulate effective vertical diffusivity (**bioturbation**) in the Jaubert sand bed.
- **Phase 4 (Snails & Macro-Invertebrates):**
  - The 2D surface patch adjacency graph provides a ready-made navigation mesh for *Trochus*/*Cerithium* snails grazing algae patches and leaving visible cleared trails.

---

## 7. Phase 1 Verification & Visual Overlays (Godot 4)

Before moving to Phase 2, Phase 1 should let us inspect and sanity-check the physical tank in Godot 4 with toggleable scientific overlays:
1. **Aquascape View:** Tank glass, plenum/screen/sand cross-section, procedural live rock, pumps, heater, and overhead light fixture.
2. **Flow Overlay:** 3D slice planes (velocity magnitude & vorticity), streamlines/advected tracer particles, and surface shear / dead-spot coloring on rocks & sand.
3. **Light / PAR Overlay:** Surface PAR heatmap (`µmol/m²/s`), spectral ratio view (Blue:Red), and overhang bounce-light inspection.
4. **Thermal Overlay:** Temperature cross-section + live telemetry graph (water temp, heater duty cycle, evaporation rate `mL/day`, turnover rate).

---

## 8. Resolved Decisions

1. **Rock Generator Presets:** Support seeded Indo-Pacific aquascape presets (*central bommie*, *twin-island canyon*, *slope/ledge*) respecting the `≥ 60%` open-sand Jaubert breathing rule, stored as composable `RockPiece` instances for future manual aquascaping.
2. **Pump Modeling:** 1–2 configurable submersible pumps spanning gentle Jaubert nano circulation (`800 L/h` default) up to high-flow wavemaker regimes (`2500+ L/h`) so flow-induced breakdown modes emerge naturally.
3. **Headless `reef-cli`:** First-class CLI crate from day one for physics validation, benchmarks, and large-scale offline reef runs with snapshot export/playback.
4. **Toolchain & Engine Versions:**
   - **Rust:** Keep core crates cleanly compatible with stable Rust while staying nightly-ready so `claspr` (which uses Rust nightly) can be gated cleanly behind a Cargo feature flag later.
   - **Godot 4 + `gdext`:** Use the latest stable Godot 4.x supported by `godot` (`gdext 0.5+`, e.g., **Godot 4.6** via `features = ["api-4-6"]`).


---

## 9. Conservative Slow-Transport Numerics

The slow dynamics (thermal, chemistry, sand/plenum, ecology) advance in **1-hour macro steps** (`ReefWorld::MACRO_STEP_S`). Each step runs, in order: thermal → sand-bed reactions → CCA → ecology → coupled transport. The transport step is built so that a conservative tracer (Mg²⁺) is conserved to round-off across bulk water, live-rock pores, sand and plenum, and a uniform field stays uniform:

- **Bulk face fluxes.** The 1 cm LBM velocities are summed over each 2 cm coarse face, then a weighted conjugate-gradient pressure projection removes the residual divergence (stored in `f64`). Water pockets enclosed by rock are flagged and excluded from bed exchange.
- **Darcy flow.** Sand/plenum pore-water pressure is solved by conjugate gradient, giving exactly divergence-free face discharges (`q_x`, `q_z`, `q_up`, `q_top`). Once a day the layers follow the live sand surface (`reef_core::bed_shape`), taking along what the sand holds, and the pressure is solved again if they changed enough. The bulk projection is then re-run with the bed exchange `q_top` as its divergence target, so water drawn into the sand leaves the column exactly.
- **One coupled solve per species.** Water column and sand/plenum form a single backward-Euler M-matrix (upwind advection, diffusive conductances, top exchange) solved with ILU(0)-preconditioned BiCGSTAB in `f64` to `1e-9`.
- **Sources and sinks.** Gains are explicit sources; losses become implicit first-order sinks, so concentrations cannot go negative and nothing is clamped or rescaled. Any shortfall between a requested and an applied loss is reported in `BulkChemState::exchange_defect_mol`.
- **Timestep robustness.** Light is averaged over each step (`PhotoperiodConfig::mean_intensity`), and pore-water reactions are sub-stepped at ≤ 15 minutes. `tests/conservation.rs` checks divergence, uniform-field preservation, Mg conservation, and that 1 h steps stay close to a 20-minute reference.

## 10. Checkpoints and the Simulation Thread

- **`.reef` checkpoints (format 44)** hold the tank config (as JSON) and every evolving or expensive-to-solve part of `ReefWorld`: flow, Darcy and light caches, thermal state, bulk, live-rock, sand and plenum chemistry, CCA, ecology including snail RNG state, broods and biofilm, the *Sargassum* and the other seaweeds, the urchins, the sea cucumbers, the shrimps with their shed shells, the stony corals and the mat corals (*Xenia*, *Briareum*, *Zoanthus*, mushrooms). They are encoded with `postcard`. Only the procedural bake is redone on load, from the config. A resumed world continues bit-for-bit (`tests/checkpoint.rs`). Format 19 files load with a flow solved without their corals. Format 16 files load without shrimps, format 14 files without dove snails and *Nassarius* too; formats 7 to 13 also with well-fed snails and a fresh biofilm. Format 11 files load without mat corals, format 10 files without corals, format 9 files without sea cucumbers, format 8 files with their single macroalga, format 7 files without one; older formats are rejected because they could not restore the current tank.
- **`reef_core::worker`** runs the simulation on its own thread. `SimSession` keeps the front-end's copy (`view`) used for drawing. Builds, flow re-solves, stepping, save and load are jobs; each finished job sends back a copy of the world. Live tweaks (feeding, snails, glass cleaning) apply to the view at once and to the simulated world in order, and are re-applied to replies that predate them. A build or load cancels a running fast-forward, and replies older than it are dropped (`tests/worker.rs`). When corals or sand have changed enough, the flow is solved again on yet another thread (`reef_core::obstruction`), on half of the processor. In a run it takes over exactly one simulated day later, so results do not depend on the speed of the computer; an idle worker lets it take over at once and reports `FlowFollowed`. The Godot `ReefController` polls it every frame with `poll_sim()`.
