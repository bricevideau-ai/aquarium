class_name LeatherLook
## Colours of the leather corals. Each strain: polyps, flesh, and what its proteins give off under the
## UV lamp (red, green, blue). Set by eye after keepers' descriptions: flesh brown, beige, cream or
## yellow, polyps brown, golden, green or whitish.

const SARCOPHYTON: Array = [
	# Tan with golden polyps, the usual one
	[Color(0.55, 0.32, 0.10), Color(0.43, 0.26, 0.13), Vector3(0.0, 0.05, 0.01)],
	# Cream with green polyps
	[Color(0.23, 0.48, 0.07), Color(0.50, 0.36, 0.19), Vector3(0.0, 0.50, 0.10)],
	# Yellow
	[Color(0.83, 0.72, 0.23), Color(0.72, 0.52, 0.10), Vector3(0.14, 0.26, 0.0)],
	# Brown with whitish polyps
	[Color(0.78, 0.68, 0.52), Color(0.30, 0.17, 0.10), Vector3(0.0, 0.03, 0.03)],
]
const LOBOPHYTUM: Array = [
	# Greyish tan with brown polyps
	[Color(0.32, 0.21, 0.08), Color(0.48, 0.36, 0.20), Vector3(0.0, 0.05, 0.01)],
	# Olive with green polyps
	[Color(0.21, 0.43, 0.08), Color(0.37, 0.34, 0.13), Vector3(0.0, 0.40, 0.08)],
	# Pinkish beige
	[Color(0.65, 0.50, 0.32), Color(0.55, 0.32, 0.25), Vector3(0.05, 0.05, 0.02)],
	# Yellow-green
	[Color(0.62, 0.62, 0.19), Color(0.52, 0.48, 0.13), Vector3(0.05, 0.28, 0.02)],
]
const SINULARIA: Array = [
	# Beige with brown polyps
	[Color(0.34, 0.23, 0.08), Color(0.57, 0.45, 0.25), Vector3(0.0, 0.05, 0.01)],
	# Greenish cream
	[Color(0.37, 0.45, 0.14), Color(0.50, 0.52, 0.25), Vector3(0.0, 0.26, 0.05)],
	# Yellow
	[Color(0.57, 0.45, 0.13), Color(0.67, 0.55, 0.16), Vector3(0.08, 0.16, 0.0)],
	# Brown with cream tips
	[Color(0.60, 0.48, 0.28), Color(0.37, 0.25, 0.13), Vector3(0.0, 0.03, 0.02)],
]

## Give `node`, a skin or its polyps, the colours of a strain.
static func dress(node: GeometryInstance3D, strain: Array) -> void:
	node.set_instance_shader_parameter("tone", strain[1])
	node.set_instance_shader_parameter("polyp_tone", strain[0])
	node.set_instance_shader_parameter("proteins", strain[2])
