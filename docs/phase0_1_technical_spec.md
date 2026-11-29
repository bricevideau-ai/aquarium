# Phase 0–1 Technical Specification — Data Layouts, Physics Math & Formats

> [!NOTE]
> This specification turns our [Architecture Blueprint](file:///C:/Users/brice/.gemini/antigravity/brain/4098400f-8d9f-415a-9c32-699e1a4d81fd/reef_architecture_plan.md) and [Phase 2 Interface Contract](file:///C:/Users/brice/.gemini/antigravity/brain/4098400f-8d9f-415a-9c32-699e1a4d81fd/phase2_biogeochem_cca_plan.md) into concrete data structures, coordinate conventions, solver equations, and file formats ready for implementation.

---

## 1. Exact Geometry, Grid Hierarchy & Memory Layout

### Coordinate System & Tank Bounds (Starter Nano Jaubert)
Right-handed **Y-up**, strict **SI units** (`m`, `s`, `kg`, `°C`, `Pa`, `W`, `µmol/m²/s`):
- Tank interior: `X ∈ [0.00, 0.60] m`, `Y ∈ [0.00, 0.40] m`, `Z ∈ [0.00, 0.40] m` (`Z = 0` back wall, `Z = 0.40` front viewing glass).
- Vertical zones:
  - **Plenum:** `Y ∈ [0.00, 0.02] m`
  - **Coarse aragonite sand bed:** `Y ∈ [0.02, y_sand(x, z)]`, mean top `0.11 m ± 0.01 m`
  - **Water surface:** `Y = 0.37 m` (`3 cm` top rim headspace)
- **Active 3D Water+Interface Domain:** `Y ∈ [0.07, 0.37] m` (`H = 0.30 m`). Overlapping the top `4 cm` of sand (`0.07–0.11 m`) keeps contoured sand ripples comfortably inside the regular 3D lattice.

### Integer-Aligned Multi-Scale Grids (ANARI / VTK / Godot Zero-Copy Layout)
All three simulation grids share exact `2×` integer alignment. To allow **zero-copy** scalar volume handoff to **ANARI (`structuredRegular` `ANARIArray3D`)**, **VTK (`vtkImageData`)**, and **Godot 4 (`ImageTexture3D`)**, all 3D regular volumes use standard **`X`-fastest, `Y`-next, `Z`-slowest** indexing, while the terrain-following 2.5D sand bed stays layer-major for coalesced vertical column sweeps:

```text
idx_3d(ix, iy, iz)   = ix + nx * (iy + ny * iz)             // ANARI / VTK / Godot ImageTexture3D zero-copy
idx_2d(ix, iz)       = ix + nx * iz
idx_sand(ix, k, iz)  = k * (nx_c * nz_c) + (ix + nx_c * iz) // Coalesced vertical sweeps; exports as hexahedra
```

> [!TIP]
> Keeping `idx_3d` in `X → Y → Z` order eliminates transposes and handedness-breaking axis swaps when feeding ANARI, ParaView, or Godot 3D textures. Meanwhile, the contoured Jaubert sand bed exports as an unstructured hexahedral grid (`.vtu` / ANARI unstructured volume), so layer-major indexing gives optimal GPU/SIMD coalescing with zero SciVis conflict.

| Grid | Origin `(m)` | Cell Size | Starter Dimensions | Total Cells | Purpose |
| :--- | :--- | :--- | :--- | :---: | :--- |
| **LBM Flow Grid** | `(0.0, 0.07, 0.0)` | `1.0 cm` isotropic | `60 × 30 × 40` | `72,000` | D3Q19 LBM velocity, LES $\nu_t$, bottom pressure $P_{\text{bed}}$ |
| **Bulk Scalar Grid** | `(0.0, 0.07, 0.0)` | `2.0 cm` isotropic | `30 × 15 × 20` | `9,000` | `2×2×2` coarsening of LBM; Phase 1 `T`, Phase 2 11 solutes |
| **Jaubert Sand + Plenum** | `(0.0, 0.00, 0.0)` | `2.0 cm` XY × `0.5 cm` Y | `30 × 19 × 20` (`18` sand + `1` plenum) | `11,400` | Phase 2 3D Darcy percolation + redox/aragonite reactions |
| **SDF Bake Grid (Temp)** | `(0.0, 0.08, 0.0)` | `0.5 cm` isotropic | `120 × 60 × 80` | `576,000` | Evaluated only during aquascape bake → Surface Nets mesh & patches |

---

## 2. `claspr`-Ready Core Data Structures (`reef-kernels` & `reef-core`)

All hot simulation buffers live in flat `Vec<f32>` / `Vec<u32>` / `Vec<u8>` Structure-of-Arrays (SoA) backed by `#[repr(C)]` POD headers in `reef-kernels` (`#![no_std]` compatible):

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GridDims3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub dx: f32,
    pub origin: [f32; 3],
    pub _pad: u32,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    Fluid = 0,
    SolidRockOrGlass = 1,
    PorousSand = 2,
    TopFreeSlip = 3,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchMaterial {
    LiveRock = 0,
    SandTop = 1,
    GlassFront = 2,
    GlassBack = 3,
    GlassLeft = 4,
    GlassRight = 5,
}
```

### Key SoA Containers
1. **`LbmState` (Phase 1A):**
   - `f_curr: Vec<f32>`, `f_next: Vec<f32>` — length `19 * n_cells`, stored direction-major (`f[q * n_cells + idx]`) for SIMD/GPU coalescing (~`11 MB` total at 72k cells).
   - `cell_kind: Vec<u8>` (`n_cells`), `brinkman_drag: Vec<f32>` (`n_cells`, porous resistance in top sand).
   - `force_x/y/z: Vec<f32>` (`n_cells`, pump momentum source field).
   - **Exported Quasi-Steady Cache (`FlowFieldCache`):**
     - Fine (`1 cm`): `vel_x/y/z`, `nu_turb`, `pressure`
     - Coarsened (`2 cm`, `9k` cells): `bulk_vel_x/y/z`, `bulk_nu_turb`, `bulk_fluid_frac`
     - Interface (`30 × 20` = `600` columns): `bed_pressure_pa`, `bed_shear_pa`, `surface_agitation_ms`
2. **`SurfacePatchGraph` (Phase 0 → 1 → 2 → 4):**
   - Length `N_p` (`~15k–30k` patches):
     - Geometry: `pos_x/y/z`, `norm_x/y/z`, `area_m2`, `material: Vec<u8>`, `bulk_cell_idx: Vec<u32>`, `rock_depth_m: Vec<f32>` (Phase 2 live-rock 1D pore depth).
     - Adjacency (Compressed Sparse Row): `nbr_offsets: Vec<u32>` (`N_p + 1`), `nbr_indices: Vec<u32>`, `nbr_dist_m: Vec<f32>`.
     - Cached Phase 1 Flow: `flow_speed_ms`, `wall_shear_pa`, `dbl_thickness_m`.
     - Cached Phase 1 Light (5 bands × channel): `unit_irrad_band[5 * N_p]` (`µmol/m²/s` per unit fixture power) + `current_par_band[5 * N_p]`.
     - Phase 2 Reserved Hooks: `cca_cover[3 * N_p]`, `cca_thickness_mm`, `cca_health`.
3. **`BulkThermalState` (Phase 1C — Reused for Phase 2 Solutes):**
   - `temp_c: Vec<f32>` (`9k` bulk cells) + `sand_temp_c: Vec<f32>` (`11.4k` sand/plenum cells).
   - Telemetry outputs: `heater_on: bool`, `heater_duty_cycle: f32`, `evap_rate_ml_per_day: f32`, `mean_water_temp_c: f32`.

### Configuration Structs (`tank.toml` / Serde)
- **`AquascapeConfig`**: `seed: u64`, `preset: AquascapePreset` (`CentralBommie`, `TwinIslandCanyon`, `ReefSlopeLedge`), `max_sand_coverage: f32` (default `0.35`), `pieces: Vec<RockPiece>` (auto-populated from preset, later editable manually!).
- **`JaubertBedConfig`**: `plenum_height_m: f32` (`0.02`), `sand_mean_depth_m: f32` (`0.09`), `grain_diameter_mm: f32` (`3.5`), `porosity: f32` (`0.42`), `mid_screen_depth_m: Option<f32>` (`None`).
- **`PumpConfig`** (1–2 pumps): `pos`, `aim_dir`, `flow_rate_lph` (`50.0..2500.0`, default single gentle nano pump `320.0 L/h` aimed gently across upper rockwork), `nozzle_radius_m` (`0.012`), `cone_half_angle_deg` (`18.0`), `power_w` (`4.5`), `schedule: PumpSchedule` (`Steady` or `Pulse`).
- **`LightFixtureConfig`**: `mount_y_m` (`0.55`), `rect_size_xz`, `beam_half_angle_deg` (`50.0`), `peak_photon_flux_5band: [f32; 5]`, `photoperiod` (sunrise/midday/sunset/moonlight curve).
- **`ThermalEvapConfig`**: `heater_pos`, `heater_power_w` (`75.0`), `target_temp_c` (`25.5`), `hysteresis_c` (`0.2`), `room_temp_c` (`21.5`), `room_rh` (`0.50`), `water_level_mode: WaterLevelMode` (`IdealAutoTopOff` default | `OpenEvaporation`).
- **`GlassAlgaePolicy`**: `{ front, back, left, right: PanePolicy }` (`Back = Natural`, viewing panes `Front/Left/Right = Cleaned` by default).

---

## 3. Phase 0: Procedural Live Rock SDF & Surface Nets Baker

### Composable `RockPiece` Placement
```rust
pub struct RockPiece {
    pub id: u32,
    pub seed: u64,
    pub archetype: RockArchetype, // Boulder, Shelf, Arch, Branch, Rubble
    pub position: [f32; 3],
    pub rotation: [f32; 4],       // quaternion
    pub scale: [f32; 3],
    pub cavity_strength: f32,     // Worley pit/crevice intensity
    pub strata_bias: f32,         // horizontal limestone ledge layering
    pub cluster_id: u16,          // touching pieces in same cluster smooth-blend
}
```
1. **Sand Heightfield:** Generate gentle natural aragonite contours `y_sand(x, z) = 0.11 + fbm2d(x, z) * 0.012` (clamped so minimum sand depth above plenum never drops below `7.5 cm`).
2. **Preset Placer:** Places base boulders embedded `0.5–1.0 cm` into the sand, then stacks shelves/arches/branches on top while validating:
   - Minimum `≥ 4 cm` clearance from front/side glass and water surface,
   - Physical support (upper pieces intersect or rest cleanly on base pieces),
   - **Jaubert Open-Sand Budget:** Integrated footprint of rock touching sand stays `≤ max_sand_coverage` (`35%` default → `≥ 65%` open breathing sand).
3. **SDF Evaluation:** Each piece combines an archetype primitive (ellipsoid, flattened shelf slab, torus-arc arch, branching capsules) + 3D domain-warped FBM + **inverted cellular Worley noise** (creating realistic reef limestone holes, overhangs, and crevices). Pieces sharing a `cluster_id` merge with polynomial smooth-min (`k ≈ 0.015 m`).
4. **Surface Extraction (Surface Nets on `5 mm` Grid):**
   - Unlike raw Marching Cubes (which creates skinny sliver triangles), **Surface Nets** places one smooth vertex per sign-changing cube and emits regular quads (`~5–7 mm` edge length).
   - Each quad immediately yields:
     - Native quad indices (`quad_indices: Vec<[u32; 4]>`, **1-to-1 with `SurfacePatchGraph` patches**) for zero-remapping ANARI `quad` geometry and VTK `.vtp` per-cell fields,
     - Derived triangle indices (`tri_indices: Vec<u32>`, 2 tris per quad with smooth SDF-gradient normals) for Godot 4 rendering, AND
     - One uniform-area **Surface Patch** in `SurfacePatchGraph`, with its 4 quad neighbors directly populating the CSR adjacency graph!
   - Interior glass walls and contoured sand top are tessellated into `~1 cm` quad patches and appended to `SurfacePatchGraph` (tagging each glass wall `GlassFront/Back/Left/Right`).
   - **Rock Footprint & Pore Depth Bake:**
     - `sand_open_fraction[30 * 20]`: fraction of `5 mm` sub-samples in each `2 cm` column where `sdf(x, y_sand + 0.005, z) > 0` (open water above sand).
     - `rock_depth_m[patch]`: probed along `-normal` into the SDF to measure local rock thickness (clamped `0..0.06 m`) for Phase 2's 1D internal live-rock pore shells.

---

## 4. Phase 1A: D3Q19 Regularized LBM + Smagorinsky LES

### Adaptive Acoustic Scaling Across `50–2500 L/h`
Because our pump flow spans a `50×` range (gentle Jaubert nano → aggressive wavemaker breakdown), we compute $\Delta t_{\text{lbm}}$ automatically per flow solve to keep the lattice Mach number strictly incompressible ($u_{\text{lat,max}} \approx 0.06 \ll c_s = 0.577$):
- Peak physical jet speed from pump flow $Q$ (`m³/s`) and nozzle area $A$:
  $$U_{\text{phys}} = \max\!\left(\frac{Q}{A},\; 0.05\text{ m/s}\right), \qquad \Delta t_{\text{lbm}} = 0.06 \cdot \frac{\Delta x}{U_{\text{phys}}}$$
  - At gentle nano `320 L/h` (`A ≈ 4.5 cm²`): $U_{\text{phys}} \approx 0.20\text{ m/s} \implies \Delta t \approx 3.0\text{ ms}$.
  - At stress-test `2000 L/h`: $U_{\text{phys}} \approx 0.65\text{ m/s} \implies \Delta t \approx 0.92\text{ ms}$.
- Physical seawater viscosity at `25.5 °C, 35 ppt`: $\nu_0 = 9.2 \times 10^{-7}\text{ m}^2/\text{s}$.

### Regularized Collision + Smagorinsky LES Kernel (`reef-kernels`)
Per fluid cell `idx`:
1. Compute macroscopic density $\rho$, velocity $\mathbf{u}$ (with Guo body-force half-step $\mathbf{u} = (\sum f_q \mathbf{c}_q + \frac{1}{2}\mathbf{F})/\rho$), and non-equilibrium momentum flux tensor $\Pi^{(1)}_{\alpha\beta} = \sum_q c_{q\alpha} c_{q\beta} (f_q - f_q^{\text{eq}})$.
2. Compute local strain-rate magnitude $|S|$ directly from $|\Pi^{(1)}|$ (zero finite-difference neighbors needed!) and Smagorinsky eddy viscosity ($C_s = 0.14$):
   $$\tau_{\text{eff}} = \frac{1}{2}\left(\tau_0 + \sqrt{\tau_0^2 + 18\sqrt{2}\,C_s^2\,|\Pi^{(1)}| / \rho}\right)$$
   This automatically keeps $\tau_{\text{eff}} > 0.51$ at any Reynolds number.
3. Reconstruct regularized $f_q^{(1)}$ from $\Pi^{(1)}$ and collide: $f_q^* = f_q^{\text{eq}} + (1 - 1/\tau_{\text{eff}}) f_q^{(1)} + F_q^{\text{Guo}}$.
4. Apply Brinkman porous drag damping on `CellKind::PorousSand` cells; half-way bounce-back on `SolidRockOrGlass`; specular free-slip reflection on `TopFreeSlip`.

### Derived Exports (After Convergence & 500-Step Time Average)
- **Physical dynamic bottom pressure** for Phase 2 Darcy BC:
  $$P_{\text{bed}}(x, z) = \rho_0 c_s^2 (\bar{\rho}_{\text{lat}} - 1) \left(\frac{\Delta x}{\Delta t_{\text{lbm}}}\right)^2$$
- **Per-patch tangential speed $|\mathbf{u}_t|$, wall shear $\tau_w$, and diffusive boundary layer thickness $\delta_{\text{bl}}$:**
  Sampled at $\mathbf{p}_i + \Delta x\,\mathbf{n}_i$ along the patch normal:
  $$\delta_{\text{bl},i} = \text{clamp}\!\left(c_{\text{bl}} \sqrt{\frac{\nu_0 L_{\text{char}}}{\max(|\mathbf{u}_{t,i}|, 10^{-4})}} \cdot Sc^{-1/3},\; 5\times 10^{-5}\text{ m},\; 3\times 10^{-3}\text{ m}\right)$$
- **Coarsened `2 cm` bulk velocity $\bar{\mathbf{u}}_{\text{bulk}}$** and `surface_agitation_ms` (RMS horizontal speed at top fluid layer).

---

## 5. Phase 1B: 5-Band Backward Monte Carlo Light & PAR Solver

### Spectral Bands & Oligotrophic Indo-Pacific Attenuation $K_d(\lambda)$
| Band | Wavelength | $K_d$ (`m⁻¹`) | Notes |
| :---: | :---: | :---: | :--- |
| 0 | `400–430 nm` (Violet/UV) | `0.020` | Stimulates coral fluorescence & CCA accessory pigments |
| 1 | `430–475 nm` (Royal Blue) | `0.017` | Deepest penetration; primary reef LED & CCA peak |
| 2 | `475–520 nm` (Cyan) | `0.025` | Strong penetration; key CCA phycobilin band |
| 3 | `520–585 nm` (Green/Yellow) | `0.065` | Moderate attenuation; secondary CCA & algal absorption |
| 4 | `585–700 nm` (Red/Far-Red) | `0.350` | Rapid depth attenuation (~20× faster than blue) |

*(In Phase 3, turbidity from suspended detritus/phytoplankton adds an additive $\Delta K_d(\lambda)$ seamlessly.)*

### Backward Path Tracing From Each Surface Patch (Clean Overhang Convergence)
Rather than forward photon spraying (which suffers high variance inside dark crevices), each patch `i` gathers radiance using stratified backward rays (`N_samples = 64`, parallelized over `N_p ≈ 20k` patches):
1. **Direct Next-Event Estimation (NEE):** Sample points on the overhead LED emitter (plus 1st-order virtual mirror images across the 4 interior glass walls for **glass Total Internal Reflection**, gated by the glass-water Fresnel/critical angle $\theta_c \approx 48.6^\circ$!). Apply Snell refraction across the rippled water surface (slope jitter scaled by `surface_agitation_ms`), sphere-trace the rock SDF for occlusion, and attenuate each of the 5 bands by $\exp(-K_d(\lambda) \cdot d_{\text{underwater}})$.
2. **Indirect Bounce (1–2 Bounces):** Cast cosine-weighted hemisphere rays from patch `i`, sphere-trace to the next surface (sand/rock/glass), multiply by surface spectral albedo (white aragonite sand `≈ 0.70`, bare live rock `≈ 0.35`), and evaluate direct NEE at the hit point. This accurately lights the undersides of rock overhangs via **white sand bounce**!
3. **Instant Diurnal Evaluation:** Because fixture geometry is fixed, storing `unit_irrad_band[5 * N_p]` allows arbitrary sunrise/midday/sunset dimming curves and interactive LED channel sliders in $O(N_p)$ microseconds without re-tracing.
4. **Coarse 3D Volumetric Irradiance:** Also evaluates scalar irradiance on the `9,000`-cell `2 cm` bulk grid (`~16` samples/cell) for future phytoplankton/water-column optical absorption.

---

## 6. Phase 1C: Generic 3D Scalar Transport & Thermal/Evaporation Model

### Reusable Pure Scalar Transport Kernel (`reef-kernels`)
To satisfy Phase 2's contract #6, we implement one generic pure kernel over the `30 × 15 × 20` (`9,000`-cell) bulk grid:
```rust
pub fn step_scalar_advect_diffuse_3d(
    dims: &GridDims3D,
    fluid_frac: &[f32],
    vel_x: &[f32], vel_y: &[f32], vel_z: &[f32],
    diffusivity: &[f32], // molecular + nu_turb / Sc_t
    src: &[f32],
    dst: &mut [f32],
    dt: f32,
)
```
- Uses **first-order upwind / MacCormack advection + explicit/sub-stepped diffusion** masked by `fluid_frac` (strictly mass/energy conserving across solid rock boundaries!).
- Phase 1 uses it for temperature `T`; Phase 2 reuses the *exact same function* for all 11 chemical species.

### Thermal & Evaporation Budget
- **Heater:** `75 W` injected into bulk cells intersecting the heater rod; thermostat reads temperature at the heater cell (`ON` below `25.3 °C`, `OFF` above `25.7 °C`).
- **Pump & Light Heat:** Pump wattage (`~4.5 W`) injected at pump cells; absorbed radiant power ($\int I_{\text{abs}}\,dA$) distributed to water/surfaces.
- **Glass Wall Conduction:** Boundary cells lose $q_{\text{glass}} = U_{\text{glass}} A_{\text{face}} (T - T_{\text{room}})$ with $U_{\text{glass}} \approx 5.5\text{ W/(m}^2\cdot\text{K)}$.
- **Evaporative Cooling (Always Active) + Optional Water Removal:**
  - Dalton mass flux per top surface cell using Magnus saturation vapor pressure $e_{\text{sat}}(T)$ and agitation-enhanced mass transfer coefficient $h_m(\text{surface\_agitation})$.
  - Latent heat sink $q_{\text{evap}} = L_v \dot{m}_{\text{evap}}$ (`L_v = 2.44×10⁶ J/kg`) is **always** subtracted from top water cells.
  - Water volume / salinity is modified **only** when `water_level_mode == WaterLevelMode::OpenEvaporation` (default is `IdealAutoTopOff`).

---

## 7. Visualization Abstraction (`reef-vis`), SciVis & Snapshot Architecture

### Renderer-Agnostic `FieldRegistry` (`reef-vis`)
Instead of binding Godot directly to internal `reef-core` structs, `reef-vis` exposes a thin self-describing registry so **Godot 4**, a future **ANARI** backend (`OSPRay` / `VisRTX`), and offline **VTK** exporters consume the exact same contract:
- **`FieldDescriptor`**: `(name, units, domain: Bulk3D | Lbm3D | Sand25D | SurfacePatch, range_hint: [f32; 2], log_scale: bool, data: &[f32])`.
- **Zero-Copy Scalars, Boundary-Packed Vectors:** Scalar fields pass directly as `&[f32]` slices (`X → Y → Z` for 3D volumes, 1-to-1 per quad for surface patches). Vector fields (`vel_x/y/z`, streamlines) stay SoA in `reef-kernels` and pack to AoS `[f32; 3]` (`ANARI_FLOAT32_VEC3`) only inside `reef-vis`.
- **Solid-Voxel `NaN` Masking:** Exported 3D scalar volumes fill interior solid-rock voxels with `f32::NAN` (alongside `solid_mask`) so ANARI/ParaView volume raymarching and slice interpolation never bleed fake zero halos around rock walls.

### Dual `reef-cli` Outputs: Checkpoints (`.reef`) + Standard SciVis (VTK XML)
1. **Binary Checkpoint (`.reef`):** Exact simulation restart & Godot time-lapse playback:
   ```text
   Header (magic "REEF", format_version: u32, flags: u32, sim_time_s: f64)
   ├── Config Section      (JSON/TOML TankConfig + AquascapeConfig)
   ├── Static Geometry     (Optional / hash-referenced: Surface Nets quads+tris, SurfacePatchGraph CSR, sand_open_fraction)
   └── Frame State Payload (zstd-compressed flat SoA f32 arrays: flow cache, PAR cache, bulk T, telemetry, [Phase 2+: 11 solutes, sand grid, CCA])
   ```
2. **Standard SciVis Export (Pure-Rust VTK XML, Zero C++ Deps):**
   - `.vti` (`vtkImageData`): 3D regular bulk/LBM grids (`vel`, `|u|`, `T`, and Phase 2 solutes/pH/$\Omega$/$\text{H}_2\text{S}$) with `NaN`-masked solids.
   - `.vtu` (`vtkUnstructuredGrid`): Terrain-following 2.5D Jaubert sand bed + plenum hexahedra.
   - `.vtp` (`vtkPolyData`): Native Surface Nets quads with per-cell `PAR`, `Blue:Red`, `flow_speed`, `wall_shear`, `dbl_thickness`, and Phase 2 CCA cover.
   - Opens directly in **ParaView** (including ParaView's ANARI renderer), **VisIt**, and **PyVista**.

### Live vs. Replay Modes
- **Live Mode (Godot `gdext`):** `reef-godot` owns a `ReefWorld`, steps time-accelerated ticks off the main thread, and uploads `reef-vis` meshes/attributes/`ImageTexture3D` slices directly to Godot shaders.
- **Replay Mode (Large Reefs / Headless Runs):** `reef-cli` runs headless for simulated weeks/months writing `.reef` keyframes, `.vti/.vtu/.vtp` SciVis frames, and `.csv` telemetry; Godot or ParaView/ANARI inspects the sequence offline.

---

## 8. Phase 0–1 Physics Verification Tests (in `reef-cli`)

Before starting Phase 2, automated tests in `reef-cli` will verify:
1. **Aquascape Invariants:** Deterministic from seed, zero NaN/degenerate quads, valid symmetric CSR adjacency, `open_sand_fraction ≥ 0.60`, rocks supported without floating.
2. **LBM Conservation & Regime Tests:** Zero-pump equilibrium stays quiescent (`|u| < 1e-6`); mass conservation `< 0.1%` drift; smooth stability across both gentle nano (`250 L/h`) and breakdown wavemaker (`2000 L/h`); positive correlation between pump flow rate and bottom $\nabla P_{\text{bed}}$ variance.
3. **Spectral Light Checks:** Open-tank (no rocks) depth profile matches analytical Beer-Lambert exponential decay per band (`Red` decays ~20× faster than `Royal Blue`); overhanging rock underside receives strictly higher PAR with white sand (`albedo 0.70`) than black sand (`albedo 0.0`).
4. **Thermal & Conservation Checks:** Insulated zero-loss tank conserves total thermal energy to `< 1e-4`; thermostat holds steady `25.5 ± 0.25 °C` against `21.5 °C` room ambient with realistic heater duty cycle and evaporation rate (`~200–500 mL/day` depending on surface agitation & humidity).
