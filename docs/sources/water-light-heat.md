# Water motion, light and heat

Code: `reef-core/src/flow.rs`, `obstruction.rs`, `wavebox.rs`, `light.rs`, `thermal.rs`, `config.rs`, and `reef-kernels/src/lbm.rs`.
How to read the tables: [README](README.md#how-to-read-these-pages).

## Water motion

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Solver | lattice Boltzmann (D3Q19) on 1 cm cells, with a Smagorinsky model for smaller eddies, constant 0.10 | standard method | usual value |
| Seawater density, viscosity | 1023.3 kg/m³, 9.2e-7 m²/s | 1023.2 kg/m³ (GSW) | density checked, viscosity usual value |
| Energy in the small eddies | constant 0.094 (Yoshizawa) | – | usual value, no source opened |
| Pumps | two of 400 L/h, nozzle 12 mm wide, 8.3 tank volumes per hour | Nozzle as on a small pump ([Maxi-Jet 400](https://bulkreefsupply.com/maxi-jet-powerhead-400.html)) | design choice |
| Still layer on surfaces | 1.6 √(ν L/U) Sc^(−1/3), with L = 4 cm and Sc = 500 | laminar boundary layer; mass transfer on reefs follows the time-averaged speed ([Falter et al. 2004][falt]) | form published, **L assumed** |
| Extra transfer in waves | up to 1.4 times | 1.3 to 1.4 on a reef flat (Falter et al.); 1.6 to 2.9 inside branching corals ([Reidenbach et al. 2006][reid]) | the low end was chosen |
| Drag on glass | coefficient 0.0035, plus the viscous stress, for the speed 1.2 cm from the pane | law of the wall for a smooth surface, u+ = ln(y+)/0.41 + 5.1 ([CFD Online][wall]) | stays within 30% of that law from 1 to 20 cm/s (a test checks it) |
| Drag on rock | as on glass | – | **assumed**, and probably low: rock is rougher than glass. The grid carries bumps of a centimetre and more. For finer ones we found no measurement, and the shear at which waste settles and cyanobacteria grow was chosen with this drag |
| Drag on sand | log law over the grains, for the height at which the speed is read | see [sand-bed.md](sand-bed.md) | the same rule for moving grains and for the mixing of porewater |

## Pumps that come and go

Each of up to 8 pumps (a limit of the live water) has its own place, aim, outlet, flow and schedule: all the time, on and off, or a sine wave. The simplest arrangement is that they take turns.

Off by default: both pumps then run all the time. When they take turns, each runs for the same time while the other rests, and moves alone what both moved together. So the tank keeps its flow: in a Jaubert tank more of it would carry oxygen into the sand and stop the denitrification, and less would starve the sand.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Waves | on and off with straight ramps, or a sine; period 1 to 120 s, start, time on, ramp and flow left at rest for each pump | pulse and gyre modes of such pumps, their exact shape not checked | design choice |
| Length of a turn | 1 to 30 s, 10 s suggested | 2 s to 1 min a pulse, pumps on opposite sides in antiphase ([EcoTech "Long Pulse"][eco]); 0.4 to 30 s ([Gyre][gyre]) | what such pumps offer; 10 s is a choice |
| Starting and stopping | 1 s from rest to full, unless set otherwise | – | **assumed** |
| Push on the water | grows with the square of the flow | momentum of a jet | physics |
| Mean flow and its swing | the solver runs 37 s on the fine grid, then averages for at least 37 s over whole cycles, after which all pumps do the same again. If their periods do not fit into each other within 2 minutes, it takes the time after which they nearly do. The next solve repeats the mean flow to 0.5% and the pressure on the sand to 1% (`examples/pump_turns.rs`) | – | checked |
| What the swing does | its root mean square adds to the mean flow for the still layer on surfaces, the grip on sand grains, gas exchange, corals and food | mass transfer on reefs follows the time-averaged speed (Falter et al.) | same rule as for the wave box |
| Extra transfer because the flow reverses | none | 1.6 times at 5 s, 2.9 at 1 s, less for longer periods (Reidenbach et al.) | left out: turns are longer than what was measured. Turns of 1 to 3 s may be underrated |

Left out: the swing does not mix the water further than the mean flow and the small eddies do, and the pressure it puts on the sand moves no water on average, so it carries nothing through the bed.

What it does to the sand of a new default tank with turns of 10 s (`examples/jaubert_bed.rs`, day 30):

| | Both run, 800 L/h | Turns, 800 L/h each | Turns, 400 L/h each |
| --- | --- | --- | --- |
| Mean flow in the tank | 2.5 cm/s | 3.7 cm/s | 2.1 cm/s |
| Pressure differences on the sand | 0.50 Pa | 0.48 Pa | 0.11 Pa |
| Water through the bed | 15 L/day | 18 L/day | 4 L/day |
| Oxygen in the plenum | 1.75 mg/L | 1.15 mg/L | 0 |
| Most H2S in the sand | 0.002 mg/L | 0.11 mg/L | 4.5 mg/L |
| Nitrate in the water | 3.8 mg/L | 2.7 mg/L | 1.8 mg/L |

Pumps that take turns press on the sand from both sides, and much of that cancels in the mean. This is why the flow is kept and not halved.

## Corals in the way

A branch is thinner than a cell of the flow grid (1 cm), so the grid cannot show it. Each cell with stony coral in it slows the water by the drag of the branches inside, and the water still seeps through.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Drag of branches | ½ C a u² with a the frontal area per volume, along each axis on its own | the usual form for canopies and reefs ([Rosman & Hench 2011][rosm]) | published form |
| Drag coefficient C | 2 [(6475 d + 32)/Re + 17 d + 3.2 φ + 0.5], d the branch diameter in m, φ the solid share, Re and u by the speed between the branches | fitted to random arrays of rigid cylinders, d 3 to 25 mm, φ up to 0.4, Re 12 to 3838 ([Sonnenwald et al. 2019][sonn]) | rods, not corals. *Seriatopora* (tips under 1 mm) and the dense heart of old colonies lie outside the fit |
| Plates | loss of a screen as solid as the plate is in that direction, (1 − s)⁻² − 1, s at most 0.9 | – | form **assumed** |
| Speed inside *Stylophora*, 8 × 10 cm | 37% of the speed without it (at 17 cm/s) | about 33 to 60% halfway through a dense *Pocillopora meandrina* at 15 cm/s ([Hossain & Staples 2020][hoss1], [the same][hoss2]) | not fitted; a relative |
| Speed inside *Seriatopora*, 7 × 12 cm | 66% (at 16 cm/s) | about 50% in the looser *P. eydouxi* ([Hossain & Staples 2020][hoss1]) | not fitted; another species, with thicker branches |

In the default tank the water is slower (1 to 5 cm/s), so more of it goes around: the same colonies let through 35% and about 50%.

The flow is solved again, in the background, when at least 15 cm² and 10% of what stands in the way has changed, or when sand has moved by more than half a cell. It takes over one day of the tank's time later (at once in the viewer when nothing else is running). These limits are choices.

## Wave box

A standing wave from linear theory (Lamb, *Hydrodynamics*; Dean & Dalrymple, *Water Wave Mechanics*; neither opened): ω² = g k tanh(k h) with k = nπ/L, which gives 0.94 s in this tank. The maker of the wave box states about 1 s for a single wave ([Tunze manual][tunz]). Our 96 L tank is smaller than any the device is sold for (150 L and more), so the device here is imaginary.

Damping (5% of critical) and the size of the wave are **assumed**. Slow currents that waves cause (streaming, Stokes drift) are left out.

## Light

Where no source is named, this is a **choice or an assumption**. Suggestions are welcome.

| What | In the model |
| --- | --- |
| Weakening in water, five bands from violet to red | 0.020, 0.017, 0.025, 0.065, 0.350 per m. Close to the clearest ocean water of [Smith & Baker 1981][smba], Table I: 0.0209, 0.0168, 0.0271, 0.0648 and 0.350 at 400, 450, 500, 550 and 650 nm |
| Refractive index | 1.338 |
| Light sent back by sand and rock | 70% and 35% |
| Lamp | 61 µmol photons/s, mostly blue, 55 cm above the tank floor |
| Changing its colours | each of the five bands from 0 to 40 µmol/s in the viewer; its heat follows the energy of the light. Coralline algae and hair algae respond to the colours, corals and all others only to the sum |
| Lamps "Sun at the surface", "Sun at 10 m" | 7, 13, 15, 23, 43% and 13, 27, 27, 28, 5% of the photons from violet to red, scaled to the 61 µmol/s of the usual lamp (12, 43, 20, 16, 9%). From the ASTM G173-03 global spectrum (sun 42° high; table as shipped with pvlib), weakened nanometre by nanometre with Table I of Smith & Baker, then corrected for a sun overhead: one air mass instead of 1.5, for scattering by air and haze (formulas of Bird & Riordan, in steps of 10 nm) |
| UV-A (320-400 nm) | 8% of the photons of visible light at the surface, 14% at 10 m, from the same spectra; attenuation as absorption plus half the scattering of sea water. The usual lamp has none: what reef lamps call UV is mostly the violet band. Only the picture has UV, and draws its glow some 15 times too strong |
| Day | sun on the horizon at 6 and 18 h and overhead at noon, as at the equator at an equinox. In between, light under a clear sky after Haurwitz: sin h × exp(-0.059 / sin h). At sunrise 0.4% of noon, and a tenth of that with the sun 2.9° down (fitted to usual figures for twilight, about 400 lux at sunset and 3 lux at its end) |
| Light in a day | as much as ten hours of even light, which growth was fitted to. So noon is 1.35 times the figure given for a lamp or a place |
| Night | 0.3% of the daylight for all that lives. In the picture 14% of noon, in a colour of its own |
| Moonlight "Full moon" | the spectra of the sun times 0.55 (UV), 0.62, 0.68, 0.75, 0.82, 0.92 (red), as the moon is redder than the sun; these shares are assumed |

In 37 cm of water the weakening hardly matters: the red band loses about 12%, the others at most 2%. The shape of the light field comes from shadows and reflections, which are traced.

## Heat and evaporation

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Heat capacity of seawater | 3993 J/kg/K | 3999 (GSW) | measured |
| Heat of evaporation | 2.44 MJ/kg | 2.438 (GSW) | measured |
| Evaporation | 1.9e-8 × (1 + 4.5 × surface agitation in m/s) kg/m²/s per Pa, about 0.7 L/day | 0.113 kg/m²/h for a still pool at 25.6 °C and 50% humidity ([Shah 2011][shah], converted from 0.0232 lb/h/ft²) | still-water rate fitted to it; the effect of agitation is assumed |
| Heat conduction in water, in wet sand | 1.48e-7, 4.5e-7 m²/s | – | usual values |
| Heat through the glass | 5.5 W/m²/K | – | assumed |
| Tank, room | 25.5 °C, 21.5 °C, 50% humidity | – | design choice |

## Open doubts

- The length of 4 cm that sets the still layer is one value for every surface, from a flat pane to a polyp.
- Plants and thin soft corals do not slow the water ([leather corals do](leather-corals.md#in-the-way-of-the-water)), and corals do not weaken the swing of a wave box. Real canopies do, though less than they weaken a steady current ([Lowe et al. 2007](https://data-ww3.ifremer.fr/BIB/Lowe_etal_JGR2007.pdf), not reread).
- The spectrum and strength of the lamp decide every growth rate in the tank.

## References

- Read in December 2026: [Shah 2011][shah], HPAC Engineering; [Sonnenwald et al. 2019][sonn], J. Hydraul. Res.; [Rosman & Hench 2011][rosm], J. Geophys. Res. 116; Hossain & Staples 2020, [PLoS ONE (preprint)][hoss1] and [Fluids 5, 153][hoss2] (all these through an automatic summary of the text); [Smith & Baker 1981][smba], Appl. Opt. 20 (Table I only)
- Used when this part was written, not reread: Haurwitz 1945, J. Meteorol. 2 (clear sky); Bird & Riordan 1986, J. Clim. Appl. Meteorol. 25; [Falter et al. 2004][falt], Limnol. Oceanogr. 49; [Reidenbach et al. 2006][reid], Limnol. Oceanogr. 51; [Tunze manual][tunz]; [Monismith 2007](https://data-ww3.ifremer.fr/BIB/Monismith_ARFM2007.pdf), Annu. Rev. Fluid Mech. 39
- Software: GSW 3

[sonn]: https://eprints.whiterose.ac.uk/136433/
[rosm]: https://people.duke.edu/~jlh82/pubs/Rosman_and_Hench_2011_JGR.pdf
[hoss1]: https://www.biorxiv.org/content/10.1101/839902v1.full
[hoss2]: https://www.mdpi.com/2311-5521/5/3/153

[wall]: https://cfd-online.com/Wiki/Log_law
[falt]: https://data-ww3.ifremer.fr/BIB/Falter_etal_LO2004.pdf
[reid]: https://reidenbach.evsc.virginia.edu/files/reidenbach/files/reidenbach_et_al_2006_wave_morphology.pdf
[tunz]: https://cdn.shopify.com/s/files/1/0486/6372/4197/files/gebrauchsanleitung-und-ersatzteilliste-tunze-wavebox-6208.pdf
[eco]: https://support.ecotechmarine.com/hc/en-us/articles/206231108-VorTech-Modes-Explained
[gyre]: https://reefs.com/magazine/gyre-review/
[smba]: https://frouingroup.ucsd.edu/Aw_Chl/REFRENCES/Smith-Baker-1981.pdf
[shah]: https://www.hpac.com/humidity-control/article/20927124/simplified-method-of-calculating-evaporation-from-swimming-pools
