class_name OverlayLegend
## The views of the surface and the sand: name in the menu, then title and the lowest, middle and
## highest number of the legend. The number of a view is what `ReefController` knows it by.

const SURFACE: Array = [
	["Surface: Natural + Live CCA & Algae"],
	["Surface: Daytime PAR (umol/m^2/s)", "Daytime PAR (umol/m^2/s)", "0", "125", "250+"],
	["Surface: Blue:Red Spectral Ratio", "Blue : Red Spectral Ratio", "0", "12.5", "25+"],
	["Surface: Near-Wall Flow Speed", "Near-Wall Flow Speed (m/s)", "0.00", "0.10", "0.20+"],
	["Surface: Wall Shear Stress (log)", "Wall Shear Stress (Pa, log)", "1e-4", "5e-3", "0.25"],
	["Surface: Boundary Layer DBL (mm)", "Boundary Layer DBL (mm)", "0.05", "1.50", "3.00"],
	["Surface: Total CCA Cover (0-100%)", "Total CCA Cover (%)", "0%", "50%", "100%"],
	["Surface: Total Lower Algae (0-100%)", "Total Lower Algae Cover (%)", "0%", "50%", "100%"],
	["Surface: Diatoms Cover (0-100%)", "Golden Diatoms Cover (%)", "0%", "50%", "100%"],
	["Surface: Green Turf Cover (0-100%)", "Green Film/Turf Cover (%)", "0%", "50%", "100%"],
	["Surface: Red Cyano Cover (0-100%)", "Red Cyanobacteria Mat (%)", "0%", "50%", "100%"],
	["Surface: Settled Detritus (g/m^2)", "Settled Benthic Detritus (g/m^2)", "0.0", "2.0", "4.0+"],
	["Surface: Microfauna Pods Density", "Microfauna Pods Density", "0.0", "0.5", "1.0"],
]
const SAND: Array = [
	["Sand Cutaway: Natural + H2S Stain"],
	["Sand Cutaway: Porewater O2 (mg/L)", "Sand Porewater O2 (mg/L)", "0.0 (Hypoxic)", "3.5", "7.0 (Oxic)"],
	["Sand Cutaway: Porewater pH", "Sand Porewater pH", "7.1 (Dissolv)", "7.7", "8.3 (Reef)"],
	["Sand Cutaway: Porewater NO3 (mg/L)", "Sand Porewater NO3 (mg/L)", "0.0", "7.5", "15.0"],
	["Sand Cutaway: Porewater H2S (mg/L, log)", "Sand Porewater H2S (mg/L, log scale)", "<0.01 (Clean)", "0.3", "10+ (Sulfidic)"],
	["Sand Cutaway: Meiofauna Bioturbation", "Sand Bioturbation (1e-9 m^2/s)", "0.0", "2.5", "5.0+"],
	["Sand Cutaway: Fines Fraction (layers)", "Sand Fines Fraction (0.4 mm grains)", "0 %", "4 %", "8 %+"],
	["Sand Cutaway: Time Since Surfaced", "Time Since Sand Was At The Surface", "Fresh", "4 weeks", "Months"],
]
const FLOW: Array = ["", "3D Flow Speed (m/s, fixed scale)", "0.00", "0.04", "0.16+"]
const SURFACED: int = 7

## The legend for what is shown, or an empty array. `cut`: the reef is cut open.
static func pick(surface: int, sand: int, flow: bool, cut: bool) -> Array:
	if surface != 0:
		return SURFACE[surface]
	if sand != 0:
		var view: Array = SAND[sand].duplicate()
		if sand == SURFACED and cut:
			view[1] += "\n(recorded at the glass only: grey on the cut)"
		return view
	return FLOW if flow else []
