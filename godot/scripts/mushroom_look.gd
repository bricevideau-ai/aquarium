class_name MushroomLook
## Colours of the mushroom corals. Each strain: tentacles, middle, rim, bare skin, and what its
## proteins give off under the UV lamp (red, green, blue; strengths are set by eye).

const DISCOSOMA: Array = [
	# Red, blue, green striped, and purple, as sold for aquaria
	[Color(0.62, 0.20, 0.12), Color(0.42, 0.20, 0.17), Color(0.80, 0.40, 0.36), Color(0.45, 0.16, 0.10), Vector3(0.50, 0.07, 0.0)],
	[Color(0.22, 0.32, 0.56), Color(0.24, 0.40, 0.50), Color(0.42, 0.50, 0.72), Color(0.20, 0.24, 0.42), Vector3(0.0, 0.05, 0.10)],
	[Color(0.24, 0.42, 0.22), Color(0.20, 0.50, 0.36), Color(0.45, 0.66, 0.36), Color(0.20, 0.28, 0.16), Vector3(0.02, 0.45, 0.10)],
	[Color(0.40, 0.24, 0.42), Color(0.30, 0.26, 0.42), Color(0.60, 0.40, 0.58), Color(0.32, 0.18, 0.32), Vector3(0.05, 0.02, 0.05)],
]
const RHODACTIS: Array = [
	# Brown fingers over a green disc, olive, tan and lilac, blue-green
	[Color(0.46, 0.32, 0.15), Color(0.40, 0.34, 0.16), Color(0.48, 0.42, 0.24), Color(0.27, 0.42, 0.22), Vector3(0.04, 0.55, 0.16)],
	[Color(0.36, 0.38, 0.18), Color(0.46, 0.50, 0.30), Color(0.52, 0.54, 0.40), Color(0.28, 0.32, 0.18), Vector3(0.02, 0.30, 0.08)],
	[Color(0.54, 0.40, 0.32), Color(0.48, 0.36, 0.36), Color(0.60, 0.46, 0.62), Color(0.40, 0.32, 0.42), Vector3(0.05, 0.10, 0.10)],
	[Color(0.24, 0.42, 0.38), Color(0.24, 0.50, 0.42), Color(0.40, 0.58, 0.52), Color(0.20, 0.36, 0.30), Vector3(0.0, 0.40, 0.25)],
]
const RICORDEA: Array = [
	# Orange with a blue-green middle and a pink rim, green, blue, and yellow with a lilac rim
	[Color(0.78, 0.38, 0.10), Color(0.22, 0.46, 0.46), Color(0.76, 0.40, 0.56), Color(0.38, 0.20, 0.10), Vector3(0.48, 0.20, 0.02)],
	[Color(0.40, 0.62, 0.30), Color(0.28, 0.58, 0.42), Color(0.66, 0.80, 0.24), Color(0.22, 0.30, 0.15), Vector3(0.02, 0.60, 0.14)],
	[Color(0.36, 0.44, 0.74), Color(0.30, 0.36, 0.64), Color(0.42, 0.68, 0.66), Color(0.18, 0.21, 0.38), Vector3(0.0, 0.12, 0.30)],
	[Color(0.72, 0.62, 0.22), Color(0.34, 0.54, 0.34), Color(0.58, 0.40, 0.66), Color(0.34, 0.29, 0.12), Vector3(0.22, 0.45, 0.04)],
]

static func dress(node: GeometryInstance3D, strain: Array, disc_m: float) -> void:
	var names := ["tone", "centre_tone", "rim_tone", "skin_tone", "proteins"]
	for k in names.size():
		node.set_instance_shader_parameter(names[k], strain[k])
	node.set_instance_shader_parameter("disc", disc_m)
