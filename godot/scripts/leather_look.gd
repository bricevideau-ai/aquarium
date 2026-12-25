class_name LeatherLook
## Colours of the leather corals. Each strain: polyps, flesh, and what its proteins give off under the
## UV lamp (red, green, blue). Set by eye after keepers' descriptions: flesh brown, beige, cream or
## yellow, polyps brown, golden, green or whitish. The first toadstool follows a film of a living one.

const SARCOPHYTON: Array = [
	# Cream with golden brown polyps, the usual one
	[Color(0.56, 0.40, 0.25), Color(0.66, 0.54, 0.38), Vector3(0.0, 0.05, 0.01)],
	# Cream with green polyps
	[Color(0.23, 0.48, 0.07), Color(0.62, 0.52, 0.33), Vector3(0.0, 0.50, 0.10)],
	# Yellow
	[Color(0.83, 0.72, 0.23), Color(0.72, 0.52, 0.10), Vector3(0.14, 0.26, 0.0)],
	# Brown with whitish polyps
	[Color(0.78, 0.68, 0.52), Color(0.30, 0.17, 0.10), Vector3(0.0, 0.03, 0.03)],
]
const LOBOPHYTUM: Array = [
	# Greyish tan with brown polyps
	[Color(0.42, 0.29, 0.13), Color(0.48, 0.36, 0.20), Vector3(0.0, 0.05, 0.01)],
	# Olive with green polyps
	[Color(0.21, 0.43, 0.08), Color(0.37, 0.34, 0.13), Vector3(0.0, 0.40, 0.08)],
	# Pinkish beige
	[Color(0.65, 0.50, 0.32), Color(0.55, 0.32, 0.25), Vector3(0.05, 0.05, 0.02)],
	# Yellow-green
	[Color(0.62, 0.62, 0.19), Color(0.52, 0.48, 0.13), Vector3(0.05, 0.28, 0.02)],
]
const SINULARIA: Array = [
	# Golden
	[Color(0.60, 0.38, 0.13), Color(0.60, 0.42, 0.20), Vector3(0.02, 0.06, 0.0)],
	# Greenish cream
	[Color(0.37, 0.45, 0.14), Color(0.50, 0.52, 0.25), Vector3(0.0, 0.26, 0.05)],
	# Yellow
	[Color(0.57, 0.45, 0.13), Color(0.67, 0.55, 0.16), Vector3(0.08, 0.16, 0.0)],
	# Brown with cream tips
	[Color(0.60, 0.48, 0.28), Color(0.37, 0.25, 0.13), Vector3(0.0, 0.03, 0.02)],
]

const TREE_SINULARIA: Array = [
	# Beige with brown polyps
	[Color(0.50, 0.29, 0.12), Color(0.62, 0.48, 0.38), Vector3(0.0, 0.05, 0.01)],
	# Pinkish
	[Color(0.54, 0.30, 0.18), Color(0.66, 0.44, 0.40), Vector3(0.05, 0.05, 0.02)],
	# Greenish
	[Color(0.40, 0.38, 0.14), Color(0.54, 0.54, 0.34), Vector3(0.0, 0.24, 0.05)],
	# Cream with golden polyps
	[Color(0.56, 0.38, 0.14), Color(0.70, 0.60, 0.42), Vector3(0.02, 0.08, 0.0)],
]

## Give `node`, a skin or its polyps, the colours of a strain. `disc`: radius of the crown (m).
static func dress(node: GeometryInstance3D, strain: Array, disc: float) -> void:
	node.set_instance_shader_parameter("tone", strain[1])
	node.set_instance_shader_parameter("polyp_tone", strain[0])
	node.set_instance_shader_parameter("proteins", strain[2])
	node.set_instance_shader_parameter("disc", disc)
