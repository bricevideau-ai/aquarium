class_name MushroomLook
## Colours of the mushroom corals. Each strain: tentacles, middle, rim, bare skin, and what its
## proteins give off under the UV lamp (red, green, blue; strengths are set by eye). Some have a
## second colour: its tone, its pattern (see `pattern` in mushroom.gdshaderinc) and its proteins.
## Matched by eye to photographs of corals in the trade, most of them those of
## https://reefbuilders.com/2017/11/30/3-saltwater-shrooms/, less their blue light.

const BLOTCHES := 0.0
const CELLS := 1.0
const SIDE := 2.0
const SINGLE := 3.0
const RING := 4.0

const DISCOSOMA: Array = [
	# Red
	[Color(0.62, 0.20, 0.12), Color(0.42, 0.20, 0.17), Color(0.80, 0.40, 0.36), Color(0.45, 0.16, 0.10), Vector3(0.50, 0.07, 0.0)],
	# Lavender blue
	[Color(0.34, 0.37, 0.66), Color(0.30, 0.38, 0.56), Color(0.52, 0.52, 0.80), Color(0.26, 0.27, 0.48), Vector3(0.02, 0.05, 0.12)],
	# Turquoise with dark warts and a brown middle
	[Color(0.16, 0.54, 0.50), Color(0.34, 0.27, 0.18), Color(0.44, 0.72, 0.62), Color(0.24, 0.32, 0.26), Vector3(0.0, 0.34, 0.22),
		Color(0.16, 0.17, 0.20), Vector4(1.0, 4.0, SINGLE, 0.0), Vector3(0.0, 0.03, 0.03)],
	# Yellow with red patches
	[Color(0.78, 0.66, 0.10), Color(0.66, 0.66, 0.16), Color(0.86, 0.52, 0.12), Color(0.52, 0.36, 0.12), Vector3(0.34, 0.50, 0.0),
		Color(0.68, 0.15, 0.08), Vector4(0.42, 7.0, BLOTCHES, 0.0), Vector3(0.55, 0.05, 0.0)],
	# Crimson, flecked with lilac white ("jawbreaker")
	[Color(0.62, 0.10, 0.12), Color(0.46, 0.12, 0.14), Color(0.72, 0.18, 0.20), Color(0.42, 0.12, 0.12), Vector3(0.55, 0.03, 0.02),
		Color(0.84, 0.70, 0.82), Vector4(0.33, 2.3, BLOTCHES, 0.0), Vector3(0.10, 0.10, 0.16)],
	# Green striped
	[Color(0.24, 0.42, 0.22), Color(0.20, 0.50, 0.36), Color(0.45, 0.66, 0.36), Color(0.20, 0.28, 0.16), Vector3(0.02, 0.45, 0.10)],
	# Orange
	[Color(0.80, 0.26, 0.07), Color(0.60, 0.20, 0.10), Color(0.86, 0.34, 0.12), Color(0.50, 0.18, 0.08), Vector3(0.62, 0.12, 0.0)],
	# Red cells in a yellow net, green at the mouth
	[Color(0.78, 0.62, 0.08), Color(0.36, 0.62, 0.12), Color(0.84, 0.48, 0.10), Color(0.48, 0.24, 0.10), Vector3(0.30, 0.55, 0.0),
		Color(0.70, 0.18, 0.06), Vector4(0.62, 5.5, CELLS, 0.0), Vector3(0.58, 0.06, 0.0)],
]
const RHODACTIS: Array = [
	# Brown fingers over a green disc
	[Color(0.46, 0.32, 0.15), Color(0.40, 0.34, 0.16), Color(0.48, 0.42, 0.24), Color(0.27, 0.42, 0.22), Vector3(0.04, 0.55, 0.16)],
	# Orange around a wide blue-grey middle ("bullseye")
	[Color(0.78, 0.29, 0.08), Color(0.42, 0.50, 0.54), Color(0.82, 0.38, 0.14), Color(0.36, 0.26, 0.20), Vector3(0.60, 0.14, 0.02),
		Color(0.45, 0.50, 0.56), Vector4(0.62, 9.0, RING, 0.0), Vector3(0.04, 0.22, 0.24)],
	# Magenta with yellow and pale tufts, a pale middle and a green rim
	[Color(0.54, 0.13, 0.28), Color(0.62, 0.58, 0.48), Color(0.52, 0.62, 0.28), Color(0.34, 0.16, 0.26), Vector3(0.42, 0.06, 0.08),
		Color(0.80, 0.56, 0.22), Vector4(0.34, 4.5, SINGLE, 0.0), Vector3(0.34, 0.44, 0.04)],
	# Violet grey with fingers swollen to orange bubbles ("bounce")
	[Color(0.38, 0.35, 0.44), Color(0.36, 0.34, 0.50), Color(0.50, 0.46, 0.56), Color(0.24, 0.25, 0.32), Vector3(0.03, 0.10, 0.16),
		Color(0.82, 0.44, 0.10), Vector4(0.40, 9.0, BLOTCHES, 3.6), Vector3(0.52, 0.30, 0.0)],
	# Blue-green
	[Color(0.24, 0.42, 0.38), Color(0.24, 0.50, 0.42), Color(0.40, 0.58, 0.52), Color(0.20, 0.36, 0.30), Vector3(0.0, 0.40, 0.25)],
	# Dark red-brown with turquoise tufts ("rainbow")
	[Color(0.38, 0.18, 0.14), Color(0.28, 0.40, 0.38), Color(0.40, 0.22, 0.18), Color(0.20, 0.17, 0.18), Vector3(0.20, 0.06, 0.04),
		Color(0.36, 0.66, 0.64), Vector4(0.36, 4.0, SINGLE, 0.0), Vector3(0.0, 0.40, 0.32)],
	# Olive
	[Color(0.36, 0.38, 0.18), Color(0.46, 0.50, 0.30), Color(0.52, 0.54, 0.40), Color(0.28, 0.32, 0.18), Vector3(0.02, 0.30, 0.08)],
	# Tan and lilac
	[Color(0.54, 0.40, 0.32), Color(0.48, 0.36, 0.36), Color(0.60, 0.46, 0.62), Color(0.40, 0.32, 0.42), Vector3(0.05, 0.10, 0.10)],
	# Gold around a pink middle, after one of A. Minnella's reef
	[Color(0.80, 0.56, 0.24), Color(0.80, 0.32, 0.40), Color(0.86, 0.66, 0.32), Color(0.55, 0.32, 0.20), Vector3(0.36, 0.24, 0.02),
		Color(0.82, 0.30, 0.40), Vector4(0.62, 9.0, RING, 0.0), Vector3(0.50, 0.06, 0.10)],
]
const RICORDEA: Array = [
	# Orange with a blue-green middle and a pink rim
	[Color(0.78, 0.38, 0.10), Color(0.22, 0.46, 0.46), Color(0.76, 0.40, 0.56), Color(0.38, 0.20, 0.10), Vector3(0.48, 0.20, 0.02)],
	# Green
	[Color(0.33, 0.56, 0.24), Color(0.26, 0.56, 0.38), Color(0.58, 0.74, 0.22), Color(0.20, 0.28, 0.14), Vector3(0.02, 0.60, 0.14)],
	# Half sea green, half gold
	[Color(0.24, 0.52, 0.42), Color(0.30, 0.68, 0.34), Color(0.36, 0.42, 0.56), Color(0.20, 0.20, 0.24), Vector3(0.0, 0.50, 0.22),
		Color(0.74, 0.46, 0.13), Vector4(0.5, 5.0, SIDE, 0.0), Vector3(0.34, 0.26, 0.02)],
	# Blue
	[Color(0.36, 0.44, 0.74), Color(0.30, 0.36, 0.64), Color(0.42, 0.68, 0.66), Color(0.18, 0.21, 0.38), Vector3(0.0, 0.12, 0.30)],
	# Rose with a blue-green middle
	[Color(0.74, 0.28, 0.28), Color(0.24, 0.42, 0.50), Color(0.66, 0.34, 0.50), Color(0.32, 0.15, 0.20), Vector3(0.46, 0.08, 0.06)],
	# Rust brown with green beads towards the rim
	[Color(0.56, 0.31, 0.14), Color(0.50, 0.36, 0.20), Color(0.26, 0.62, 0.42), Color(0.26, 0.16, 0.18), Vector3(0.18, 0.08, 0.02),
		Color(0.28, 0.60, 0.44), Vector4(0.24, 4.0, SINGLE, 0.0), Vector3(0.0, 0.52, 0.22)],
	# Yellow with a lilac rim
	[Color(0.72, 0.62, 0.22), Color(0.34, 0.54, 0.34), Color(0.58, 0.40, 0.66), Color(0.34, 0.29, 0.12), Vector3(0.22, 0.45, 0.04)],
	# Grey blue mixed with orange beads
	[Color(0.36, 0.46, 0.60), Color(0.36, 0.60, 0.50), Color(0.48, 0.44, 0.66), Color(0.20, 0.20, 0.30), Vector3(0.0, 0.16, 0.26),
		Color(0.76, 0.40, 0.16), Vector4(0.45, 7.0, SINGLE, 0.0), Vector3(0.44, 0.18, 0.0)],
]

static func dress(node: GeometryInstance3D, strain: Array, disc_m: float) -> void:
	var names := ["tone", "centre_tone", "rim_tone", "skin_tone", "proteins", "second_tone", "pattern", "second_proteins"]
	for k in strain.size():
		node.set_instance_shader_parameter(names[k], strain[k])
	node.set_instance_shader_parameter("disc", disc_m)
