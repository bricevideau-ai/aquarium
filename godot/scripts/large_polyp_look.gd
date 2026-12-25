class_name LargePolypLook
extends RefCounted
## Colours and nodes of the corals on tubes, whose polyps are large: one mesh each, shaped by
## large_polyp.gdshader. Of a colour form: rim or tentacles, then disc (Caulastrea) or tips, then bars
## on the rim (Caulastrea) or disc, all in white light; what the first two and the bars give off; how
## deep the lobes of the rim are and how strong its bars.

# `large`: 0 = Caulastrea, 1 = long tentacles; `full`: radius of a full-grown polyp (mm); `reach`:
# length of its tentacles; `give`: length over which 5 cm/s bends them; `room`: around the mouth (m)
const CAULASTREA := {
	"large": 0, "full": 5.2, "reach": 5.5, "give": 9.0, "room": 0.022,
	"forms": [
		# Green throughout
		[Color(0.30, 0.74, 0.30), Color(0.42, 0.90, 0.40), Color(0.72, 0.95, 0.62),
			Vector3(0.02, 0.50, 0.10), Vector3(0.04, 0.70, 0.14), Vector3(0.10, 0.75, 0.25), 0.55, 0.35],
		# Two tones: brown with a green middle
		[Color(0.62, 0.38, 0.25), Color(0.18, 0.84, 0.48), Color(0.93, 0.84, 0.58),
			Vector3(0.03, 0.05, 0.03), Vector3(0.02, 0.80, 0.24), Vector3(0.12, 0.35, 0.12), 0.28, 0.85],
		# Teal-blue
		[Color(0.36, 0.66, 0.74), Color(0.40, 0.68, 0.70), Color(0.62, 0.84, 0.88),
			Vector3(0.0, 0.34, 0.42), Vector3(0.0, 0.46, 0.36), Vector3(0.05, 0.50, 0.60), 0.85, 0.30],
		# Mauve-grey with cream bars and a mint middle
		[Color(0.56, 0.46, 0.52), Color(0.50, 0.80, 0.62), Color(0.92, 0.89, 0.80),
			Vector3(0.05, 0.05, 0.10), Vector3(0.02, 0.50, 0.26), Vector3(0.14, 0.28, 0.24), 0.45, 1.0],
	],
}
const TORCH := {
	"large": 1, "full": 14.0, "reach": 42.0, "give": 15.0, "room": 0.075,
	"forms": [
		# Green to brown, yellow-green tips
		[Color(0.38, 0.52, 0.26), Color(0.80, 0.94, 0.52), Color(0.38, 0.42, 0.22),
			Vector3(0.01, 0.16, 0.04), Vector3(0.01, 0.10, 0.03), Vector3(0.16, 0.85, 0.20), 0.0, 0.0],
		# Gold
		[Color(0.80, 0.58, 0.18), Color(0.96, 0.86, 0.52), Color(0.50, 0.42, 0.20),
			Vector3(0.20, 0.26, 0.02), Vector3(0.04, 0.10, 0.01), Vector3(0.50, 0.65, 0.10), 0.0, 0.0],
		# Grey-blue, white tips
		[Color(0.42, 0.46, 0.50), Color(0.93, 0.92, 0.90), Color(0.36, 0.36, 0.30),
			Vector3(0.0, 0.05, 0.08), Vector3(0.0, 0.04, 0.04), Vector3(0.14, 0.40, 0.50), 0.0, 0.0],
		# Green, pink tips
		[Color(0.30, 0.60, 0.34), Color(0.90, 0.56, 0.74), Color(0.32, 0.44, 0.24),
			Vector3(0.01, 0.34, 0.09), Vector3(0.01, 0.14, 0.04), Vector3(0.45, 0.12, 0.35), 0.0, 0.0],
	],
}
const HAMMER := {
	"large": 1, "full": 15.0, "reach": 25.0, "give": 15.0, "room": 0.055,
	"forms": [
		[Color(0.44, 0.46, 0.24), Color(0.72, 0.90, 0.36), Color(0.38, 0.40, 0.20),
			Vector3(0.01, 0.12, 0.03), Vector3(0.01, 0.08, 0.02), Vector3(0.06, 0.95, 0.16), 0.0, 0.0],
		[Color(0.70, 0.50, 0.20), Color(0.95, 0.80, 0.34), Color(0.46, 0.38, 0.18),
			Vector3(0.12, 0.16, 0.02), Vector3(0.03, 0.08, 0.01), Vector3(0.55, 0.60, 0.05), 0.0, 0.0],
		[Color(0.46, 0.36, 0.46), Color(0.56, 0.84, 0.58), Color(0.36, 0.30, 0.30),
			Vector3(0.03, 0.03, 0.07), Vector3(0.0, 0.05, 0.02), Vector3(0.02, 0.75, 0.30), 0.0, 0.0],
		[Color(0.52, 0.34, 0.27), Color(0.86, 0.74, 0.80), Color(0.44, 0.30, 0.22),
			Vector3(0.05, 0.03, 0.03), Vector3(0.02, 0.04, 0.02), Vector3(0.34, 0.30, 0.46), 0.0, 0.0],
	],
}
const FROGSPAWN := {
	"large": 1, "full": 14.0, "reach": 25.0, "give": 14.0, "room": 0.055,
	"forms": [
		[Color(0.50, 0.44, 0.46), Color(0.46, 0.92, 0.64), Color(0.40, 0.34, 0.32),
			Vector3(0.05, 0.07, 0.12), Vector3(0.01, 0.08, 0.02), Vector3(0.02, 0.90, 0.36), 0.0, 0.0],
		[Color(0.28, 0.56, 0.32), Color(0.86, 0.62, 0.84), Color(0.30, 0.42, 0.22),
			Vector3(0.01, 0.34, 0.09), Vector3(0.01, 0.12, 0.04), Vector3(0.36, 0.16, 0.45), 0.0, 0.0],
		[Color(0.52, 0.42, 0.32), Color(0.94, 0.90, 0.80), Color(0.42, 0.34, 0.24),
			Vector3(0.02, 0.05, 0.02), Vector3(0.01, 0.05, 0.01), Vector3(0.18, 0.44, 0.30), 0.0, 0.0],
		[Color(0.44, 0.42, 0.52), Color(0.60, 0.88, 0.78), Color(0.36, 0.34, 0.34),
			Vector3(0.02, 0.06, 0.12), Vector3(0.0, 0.05, 0.04), Vector3(0.02, 0.60, 0.42), 0.0, 0.0],
	],
}
# From coarse to fine (m from the camera)
const RANGES: Array = [[1.1, 0.0], [0.40, 1.1], [0.0, 0.40]]

static var _meshes: Dictionary = {}

static func material(kind: Dictionary, form: int) -> ShaderMaterial:
	var look: Array = kind["forms"][form % kind["forms"].size()]
	var short: bool = kind["large"] == 0
	var mat := ShaderMaterial.new()
	mat.shader = load("res://shaders/large_polyp.gdshader")
	mat.set_shader_parameter("kind", kind["large"])
	mat.set_shader_parameter("full_r", kind["full"])
	mat.set_shader_parameter("reach_mm", kind["reach"])
	mat.set_shader_parameter("give_mm", kind["give"])
	mat.set_shader_parameter("body_color", look[0])
	mat.set_shader_parameter("disc_color", look[1 if short else 2])
	mat.set_shader_parameter("tip_color", look[2 if short else 1])
	mat.set_shader_parameter("body_glow", look[3])
	mat.set_shader_parameter("disc_glow", look[4])
	mat.set_shader_parameter("tip_glow", look[5])
	mat.set_shader_parameter("lobes", look[6])
	mat.set_shader_parameter("bars", look[7])
	return mat

## One polyp at three distances.
static func nodes(species: int, kind: Dictionary, mat: Material, at: Transform3D, seat: Vector4) -> Array[MeshInstance3D]:
	if not _meshes.has(species):
		_meshes[species] = ReefController.build_large_polyps(species)
	var out: Array[MeshInstance3D] = []
	# The bounds are in millimetres, as the mesh is
	var room: float = kind["room"] * 1000.0 + seat.y
	for detail in RANGES.size():
		var node := MeshInstance3D.new()
		node.mesh = _meshes[species][detail]
		node.material_override = mat
		node.transform = at
		node.custom_aabb = AABB(-Vector3.ONE * room, Vector3.ONE * 2.0 * room)
		node.visibility_range_begin = RANGES[detail][0]
		node.visibility_range_end = RANGES[detail][1]
		node.set_instance_shader_parameter("seat", seat)
		out.append(node)
	return out

## Open or draw in a polyp for the light `lm`; `expansion` is how well it feels. Caulastrea is plump by
## day and puts its tentacles out after dark; the others draw theirs in to about half at night.
static func open(of: Array[MeshInstance3D], kind: Dictionary, expansion: float, lm: float) -> void:
	var day := clampf((lm - ReefLight.NIGHT) / 0.4, 0.0, 1.0)
	var out_by := 1.0 - day if kind["large"] == 0 else lerpf(0.5, 1.0, day)
	for node in of:
		node.set_instance_shader_parameter("ease", out_by)
		node.set_instance_shader_parameter("plump", expansion)
