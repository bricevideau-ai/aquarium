# Phase 2 Blueprint — Jaubert Percolation, Marine Biogeochemistry & Coralline Algae

> [!NOTE]
> This blueprint specifies the physical, chemical, and biological model for **Phase 2 (the first living POC)** *before* locking down Phase 0–1 data structures, so every coupling interface between Flow/Light (Phase 1) and Percolation/Chemistry/Biology (Phase 2) is exact from day one.

---

## 1. Coupled Spatial Domains & Grid Alignment

To avoid interpolation artifacts and keep the system scalable, all three transport domains share an exact integer grid hierarchy:

```mermaid
flowchart TB
    Atm["Atmosphere (Room Air)\nO2, pCO2, Temp, RH\nGas exchange k_L(surface agitation)"]
    Bulk["Bulk Water Chemistry Grid\n2 cm isotropic (30 x 15 x 20 = 9,000 cells)\nExact 2x2x2 coarsening of 1 cm LBM flow grid"]
    Surf["2D Surface Patch Graph (~15k-30k patches)\nLive Rock, Glass, Sand Top\nCCA crusts + 1D radial live-rock pore shells"]
    Sand["Jaubert Sand Bed Grid\n2 cm XY x 0.5 cm Z (30 x 20 x 18 = 10,800 cells)\n1-to-1 horizontal match with Bulk grid"]
    Plenum["Plenum Layer (2 cm void)\n2 cm XY x 1 layer (30 x 20 = 600 cells)\nHigh lateral permeability beneath bottom screen"]

    Atm <-->|"Surface O2/CO2 exchange + Evap"| Bulk
    Bulk <-->|"DBL mass transfer (delta_bl)"| Surf
    Bulk <-->|"Pressure-driven Darcy percolation\n+ Diffusion (masked by rock footprint)"| Sand
    Sand <-->|"Screen interface (permeable to water/solutes)"| Plenum
```

- **Why coarse 3D bulk chemistry (`2 cm`) instead of a 0D box?** At `9,000` cells × `11` floats (`~400 KB`), it is nearly free on CPU/GPU, naturally captures dead spots when flow is too weak, and scales directly to meter-scale reefs where water is never well-mixed.
- **Why `2 cm × 2 cm × 0.5 cm` sand columns?** Captures millimeter-scale vertical $\text{O}_2$ / redox / $\text{pH}$ transitions in the `9 cm` coarse aragonite bed while aligning 1-to-1 horizontally with the bulk water cells directly above.

---

## 2. Minimal Conservative Chemical State (11 Species)

Every bulk water cell, sand pore cell, plenum cell, and live-rock internal shell stores the same **11 conservative concentrations** in SI units (`mol/m³` = `mmol/L`):

| # | Symbol | Species | Indo-Pacific Baseline | Role in Jaubert Tank |
| :---: | :--- | :--- | :--- | :--- |
| 0 | `O2` | Dissolved Oxygen | `~0.21` (`6.7 mg/L`) | Aerobic respiration, nitrification, inhibits denitrification |
| 1 | `DIC` | Total Dissolved Inorganic Carbon | `~2.10` | Conservative carbon pool; photosynthesis, respiration, buffering |
| 2 | `TA` | Total Alkalinity (`mol eq/m³`) | `~2.55` (`~7.1 dKH`) | Conservative charge balance; consumed by calcification/nitrification, replenished by denitrification & aragonite dissolution |
| 3 | `Ca` | Calcium ($\text{Ca}^{2+}$) | `~10.5` (`420 mg/L`) | CCA calcification & aragonite dissolution |
| 4 | `Mg` | Magnesium ($\text{Mg}^{2+}$) | `~53.5` (`1300 mg/L`) | High-Mg calcite in CCA; modulates $\text{CaCO}_3$ kinetics |
| 5 | `TAN` | Total Ammonia ($\text{NH}_4^+ + \text{NH}_3$) | `< 0.002` | Initial waste / live-rock curing input; toxic if uncycled |
| 6 | `NO2` | Nitrite ($\text{NO}_2^-$) | `< 0.001` | Intermediate nitrification stage (reproduces cycling spike) |
| 7 | `NO3` | Nitrate ($\text{NO}_3^-$) | `0.005–0.05` (`0.3–3 mg/L`) | Nitrification product; electron acceptor for Jaubert denitrification; CCA nutrient |
| 8 | `PO4` | Inorganic Phosphate ($\text{PO}_4^{3-}$) | `0.0002–0.001` | Essential CCA nutrient; **inhibits calcification** at elevated concentrations |
| 9 | `DOC` | Labile Dissolved Organic Carbon | `~0.05–0.15` | Electron donor for aerobic respiration, denitrification, and sulfate reduction |
| 10 | `H2S` | Total Dissolved Sulfide ($\Sigma\text{H}_2\text{S}$) | `0.0` | **Anoxic breakdown sentinel** when $\text{O}_2$ and $\text{NO}_3^-$ are both exhausted |

### Carbonate System Solver (Derived, Not Transported)
Because $\text{pH}$ is non-conservative under mixing, we **never** advect or diffuse $\text{pH}$. Instead, a fast pure-Rust carbonate equilibrium kernel (`reef-kernels`, ~4 Newton-Raphson iterations using Millero/Mehrbach seawater constants at local $T, S$) computes from `(DIC, TA, Ca, T, S)`:
- $\text{pH}$ (total scale), $[\text{CO}_2^*]$ (for air-sea exchange), $[\text{HCO}_3^-]$, $[\text{CO}_3^{2-}]$, and
- **Aragonite saturation state:**
  $$\Omega_{\text{arag}} = \frac{[\text{Ca}^{2+}][\text{CO}_3^{2-}]}{K_{sp,\text{arag}}^{*}(T, S)}$$
  - Open water (`pH ~8.2`): $\Omega_{\text{arag}} \approx 3.5–4.0 > 1$ → favors CCA calcification.
  - Deep sand/plenum (`pH ~7.3–7.6` from respiration $\text{CO}_2$): $\Omega_{\text{arag}} < 1$ → **spontaneous aragonite dissolution**, naturally replenishing $\text{Ca}^{2+}$, $\text{DIC}$, and $\text{TA}$ with zero artificial bonuses!

---

## 3. Jaubert Percolation & Transport Model

Water and solutes move through the coarse aragonite bed (`2–5 mm` grains, porosity $\phi \approx 0.42$, intrinsic permeability $k \sim 2\times 10^{-8}\text{ m}^2$ via Kozeny-Carman) via three coupled mechanisms:

### 3.1 Quasi-Steady 3D Darcy Percolation Solver (Sand + Plenum)
Flow over contoured sand and around live rock creates dynamic pressure variations $P_{\text{bed}}(x, z)$ at the sand-water interface (computed by Phase 1's LBM solver). Those pressure gradients drive slow 3D porewater loops through the permeable aragonite bed:

$$\nabla \cdot \left( \frac{k(\mathbf{x})}{\mu} \nabla P \right) = 0, \qquad \mathbf{v}_p = -\frac{k}{\phi \mu} \nabla P$$

- **Boundary Conditions:**
  - **Open sand top cells:** Dirichlet pressure $P = P_{\text{bed}}(x, z)$ from Phase 1 LBM.
  - **Rock-covered sand cells:** Impermeable cap ($\partial P / \partial n = 0$), naturally reproducing stagnant pockets if too much sand area is smothered by rockwork!
  - **Tank glass walls & bottom:** No-flux ($\partial P / \partial n = 0$).
  - **Plenum layer (`Y = 0–2 cm`):** High effective lateral permeability (open void), acting as a slow pressure-equalizing reservoir beneath the sand bed.
- **Performance:** On `30 × 20 × 19` (`11,400` cells), solving this linear elliptic PDE takes **~2–5 ms on CPU** and is **cached** until pump settings or aquascape geometry change!

### 3.2 Effective Dispersion, Molecular Diffusion & Bioturbation
Inside the sand bed, each solute $c$ obeys advection-diffusion-reaction:

$$\frac{\partial c}{\partial t} + \nabla \cdot (\mathbf{v}_p c) = \nabla \cdot \left( D_{\text{eff}} \nabla c \right) + R_c(\mathbf{c}, T)$$

where:
$$D_{\text{eff}}(x, y, z) = \frac{D_{\text{mol}}}{\theta^2} + \alpha_L |\mathbf{v}_p| + D_{\text{bio}}(x, y, z)$$
- $\theta^2 \approx 1 - 2\ln\phi$: tortuosity factor.
- $\alpha_L |\mathbf{v}_p|$: mechanical dispersion from pore flow around coarse aragonite grains.
- $D_{\text{bio}}$: bioturbation diffusivity (near zero in Phase 2 bare start; driven by sand microfauna/worms/snails in Phases 3–4, and clamped to zero below `mid_screen_depth` whenever a double screen is enabled!).
- **Numerical integration:** Because vertical spacing is fine (`5 mm`), vertical diffusion is integrated **semi-implicitly (Thomas tridiagonal solver per column)**—unconditionally stable even at large ecological timesteps (`dt = 5–60 min`)!

### 3.3 Live Rock Internal Pores (1D Radial Shells)
Live rock is porous reef limestone that contributes significant nitrification and partial denitrification. Rather than full 3D millimeter meshing inside rocks, each rock surface patch (or rock cluster) connects to a lightweight **4-shell 1D radial diffusion-reaction stack** (`surface → 3 mm → 10 mm → 25 mm core`), sharing the exact same reaction kernel as the sand bed.

---

## 4. Biogeochemical Reactions & Emergent Breakdown Modes

Every sand cell and rock internal shell runs the thermodynamic **marine redox ladder** using smooth Monod / Haldane kinetics:

```mermaid
flowchart LR
    Oxic["1. Oxic Zone\n(O2 > ~0.5 mg/L)\n• Aerobic Respiration (DOC + O2 -> DIC)\n• Nitrification (TAN -> NO2 -> NO3, -2 TA)"]
    Suboxic["2. Hypoxic / Suboxic Zone\n(O2 < ~0.5 mg/L, NO3 present)\n• Denitrification (DOC + NO3 -> DIC + N2 gas, +1 TA)\n• Low pH -> Aragonite Dissolution (+Ca, +DIC, +2 TA)"]
    Anoxic["3. Strictly Anoxic Breakdown\n(O2 ~ 0 AND NO3 ~ 0, excess DOC)\n• Sulfate Reduction (DOC + SO4 -> DIC + H2S)\n• Toxic H2S buildup (re-oxidized if it reaches oxic cap)"]

    Oxic -->|"O2 consumed with depth"| Suboxic
    Suboxic -->|"NO3 exhausted"| Anoxic
```

### Microbial Guild Maturation (Reproducing the Tank Cycle)
To reproduce the realistic **3–6 week startup cycle** of a new Jaubert tank rather than instantaneous steady state, each sand/rock cell tracks compact relative biomass states for four functional guilds (`0..1` normalized capacity):
1. `aerobic_heterotrophs` (fast doubling: hours–1 day)
2. `aob` (ammonia-oxidizing bacteria/archaea, slower: days)
3. `nob` (nitrite-oxidizing bacteria, slower: days → creates the classic $\text{NO}_2^-$ peak!)
4. `denitrifiers` & `srb` (grow in hypoxic/anoxic depth zones over weeks)

### Emergent Failure Modes (No Hard-Coded "Fail" Flags!)
Because transport and kinetics are coupled physically, bad setups break down on their own:
1. **Flow Too Strong (`e.g., 1500+ L/h` aimed down in a 96 L nano):** Large $\nabla P_{\text{bed}}$ drives fast Darcy percolation $\mathbf{v}_p$ → $\text{O}_2$ penetrates deep into the sand bed → oxygen inhibition ($K_{I,\text{O2}} / (K_{I,\text{O2}} + [\text{O}_2])$) shuts down denitrification → **$\text{NO}_3^-$ climbs steadily**.
2. **Flow Too Weak (`e.g., < 100 L/h` or dead surface):** Low surface $k_L$ reduces $\text{O}_2$/$\text{CO}_2$ gas exchange → nighttime $\text{O}_2$ sag & $\text{pH}$ drop; thick boundary layers $\delta_{\text{bl}}$ starve CCA of $\text{HCO}_3^-$ and $\text{Ca}^{2+}$.
3. **Excessive Rock Footprint / Fine Clogged Sand / Organic Overload:** Covered or low-permeability pockets run out of both $\text{O}_2$ and $\text{NO}_3^-$ → sulfate reduction produces **$\text{H}_2\text{S}$** zones beneath rocks or in the plenum.
4. **Unbalanced Light / Chemistry:** Extreme $\text{PO}_4^{3-}$ inhibits CCA calcification; depleted $\text{TA}/\text{Ca}^{2+}$ drops $\Omega_{\text{arag}} \to 1$ and stalls crust growth.

---

## 5. Crustose Coralline Algae (CCA) — Phase 2 Living POC

### Indo-Pacific CCA Functional Morphotypes (3 Species Groups)
Modeling 3 ecologically distinct Indo-Pacific morphotypes on our 2D surface patch graph creates visually and scientifically rich zonation across rock tops, vertical faces, glass walls, and shaded overhangs:

| Morphotype | Real-World Analog | Optimal PAR (`µmol/m²/s`) | Spectral Preference | Visual & Habitat Niche |
| :--- | :--- | :---: | :--- | :--- |
| **Sun-tolerant Pink** | *Porolithon onkodes* | `80 – 220` | Broad + Blue | Pale pink/lavender; upper rock shelves & strong flow |
| **Mid-light Purple** | *Lithophyllum* / *Titanoderma* | `25 – 110` | Strong Royal Blue / Cyan | Classic deep pink-purple; vertical rock faces & back glass |
| **Cryptic Burgundy** | *Mesophyllum* / *Peyssonnelia* | `5 – 45` | Blue / Green bounce | Deep maroon/burgundy; undersides of overhangs & caves |

### Per-Patch State & Growth Law (SoA, `claspr`-Ready)
Each surface patch $i$ (on `Material::LiveRock` or `Material::Glass`) stores:
- `cca_cover[3][i]` (`f32`, sum $\le 1.0$, fractional coverage per morphotype)
- `cca_thickness[i]` (`f32`, mm — drives subtle surface thickness/roughness & calcification history)
- `cca_health[i]` (`f32`, `0..1` — drops toward `0` under photoinhibition, thermal stress, or prolonged $\Omega_{\text{arag}} < 1$, turning crusts visibly **chalky white / bleached**!)

Net physiological growth rate $G_{i,m}$ for morphotype $m$ on patch $i$:
$$G_{i,m} = G_{\max,m} \cdot f_{\text{light}}(\text{PUR}_{i,m}) \cdot f_{\text{flow}}(\delta_{\text{bl},i}) \cdot f_{\text{calc}}(\Omega_{\text{arag}}, [\text{PO}_4]) \cdot f_{\text{nut}}([\text{N}], [\text{P}]) \cdot f_T(T_i)$$

- **$f_{\text{light}}$ (Steele / Platt P-I curve with photoinhibition):** Driven by species-weighted **PUR** from Phase 1's 5 spectral bands; excess PAR bleaches shade-adapted morphotypes!
- **$f_{\text{flow}}$:** Mass-transfer limitation $\propto \frac{1}{1 + \delta_{\text{bl}} / \delta_0}$ (very thin DBL in moderate flow = fast uptake; thick stagnant DBL = starved).
- **$f_{\text{calc}}$:** Positive only when $\Omega_{\text{arag}} > 1.2$, saturating around $\Omega \approx 3.5–4.5$, damped by elevated $[\text{PO}_4^{3-}]$.
- **Spatial Spread:**
  - *Vegetative radial spread:* Occupied patches expand into adjacent rock/glass neighbors along the **2D surface patch adjacency graph** at a rate proportional to `cca_cover * G`.
  - *Spore settlement:* Low-rate background spore inoculation from existing live-rock CCA onto bare rock and glass patches (slower colonization factor on smooth glass than porous rock).
- **Per-Pane Glass Algae Policy (`GlassAlgaePolicy`):**
  - Each viewing wall (`Front`, `Back`, `Left`, `Right`) independently configures `PanePolicy::Cleaned` (maintained bare, no colonization) vs. `PanePolicy::Natural` (allows CCA/algae colonization and snail grazing). Default: `Back = Natural`, `Front/Left/Right = Cleaned` (matching typical reef-keeping where viewing panes are kept clear while the back glass develops coralline).
  - Independently, the Godot viewer provides a quick render toggle to hide algae on any viewing glass pane even when simulated.
- **Two-Way Tank Coupling:**
  - Growing CCA draws `Ca²⁺`, `Mg²⁺` (~12 mol% high-Mg calcite), `DIC`, `TA`, `N`, and `P` from the adjacent `2 cm` bulk water cell.
  - Diurnal photosynthesis (+$\text{O}_2$, -$\text{DIC}$) during photoperiod and dark respiration (-$\text{O}_2$, +$\text{DIC}$) at night produce authentic **day/night pH and $\text{O}_2$ oscillations**!

---

## 6. Interface Contract: What Phase 2 Requires From Phases 0 & 1

Designing Phase 2 upfront surfaces **six exact requirements** that Phase 0 and Phase 1 must satisfy so there is zero refactoring later:

| # | Phase 0 / 1 Component | Required Output / Invariant for Phase 2 |
| :---: | :--- | :--- |
| **1** | **Grid Dimensions** | `1 cm` LBM grid (`60 × 30 × 40`) must be an exact `2 × 2 × 2` multiple of the `2 cm` bulk chemistry grid (`30 × 15 × 20`), which matches the `30 × 20` horizontal Jaubert sand/plenum columns 1-to-1. |
| **2** | **Rock Placement (Phase 0)** | Must bake a per-column `sand_open_fraction[30 * 20]` mask indicating where live rock seals the sand surface against vertical Darcy percolation. |
| **3** | **Surface Patch Graph (Phase 0)** | Must include **both live rock and interior glass walls** (`Material::LiveRock`, `Material::Glass`, `Material::Sand`), with explicit neighbor adjacency, patch area, backing bulk-cell index, and `rock_depth` for live-rock 1D pore shells. |
| **4** | **LBM Flow Outputs (Phase 1A)** | Must export: (a) coarsened `2 cm` velocity $\bar{\mathbf{u}}$ & eddy diffusivity $\nu_t$; (b) `bed_pressure[30 * 20]` (Pa) on the sand surface for Darcy BC; (c) `surface_agitation[30 * 20]` for gas exchange $k_L$; and (d) per-patch `flow_speed`, `wall_shear`, and `dbl_thickness` ($\delta_{\text{bl}}$). |
| **5** | **Spectral Light Outputs (Phase 1B)** | Must store **5-band spectral irradiance per patch** across diurnal photoperiod keyframes (day + night), enabling both species-specific PUR and day/night photosynthesis/respiration cycles. |
| **6** | **Scalar Transport Kernel (Phase 1C)** | Phase 1's 3D temperature advection-diffusion kernel on the `2 cm` grid should be written generically over any flat `&[f32]` scalar field so Phase 2 reuses the *exact same kernel* for all 11 dissolved chemical species! |

---

## 7. Phase 2 Verification Experiments (Headless `reef-cli` + Godot Overlays)

Before adding Phase 3 (feeding, lower algae, microfauna), Phase 2 will be validated with four automated headless experiments in `reef-cli` and matching visual slices in Godot 4:
1. **Healthy Jaubert Startup (90 simulated days, `350 L/h` gentle flow):** Verify classic `TAN → NO2 → NO3` cycle, steady vertical $\text{O}_2$ gradient (`~6.7 mg/L` top → `< 0.5 mg/L` at `5–7 cm` → hypoxic/anoxic plenum), low `H2S ≈ 0`, spontaneous deep-bed pH drop (`~7.5`) with aragonite alkalinity buffering, and realistic 3-morphotype CCA zonation across ledges, sides, overhangs, and back glass.
2. **Excessive Flow Breakdown (`1800 L/h` aimed downward):** Verify Darcy advection flushes $\text{O}_2$ deep into the sand bed, shutting down denitrification and driving persistent $\text{NO}_3^-$ accumulation.
3. **Smothered / Stagnant Bed Breakdown (`> 70%` rock sand coverage or fine clogged sand + high DOC):** Verify $\text{O}_2$ & $\text{NO}_3^-$ exhaustion and emergence of localized $\text{H}_2\text{S}$ pockets under covered rock zones.
4. **Diurnal Swing Check:** Verify realistic 24-hour $\text{O}_2$ and $\text{pH}$ oscillation driven by CCA photosynthesis/respiration and surface gas exchange.
