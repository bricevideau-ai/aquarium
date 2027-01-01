class_name LargePolypLook
extends RefCounted
## Colours and nodes of the corals on tubes, whose polyps are large: one mesh each, shaped by
## large_polyp.gdshader. Of a colour form: rim or tentacles, then disc (Caulastrea, Lobophyllia) or tips, then bars
## on the rim (Caulastrea) or disc, all in white light; what the first two and the bars give off; how
## deep the lobes of the rim are and how strong its bars.

# `large`: 0 = Caulastrea, 1 = long tentacles, 2 = Lobophyllia; `full`: radius of a full-grown polyp (mm); `reach`:
# length of its tentacles; `give`: length over which 5 cm/s bends them; `room`: around the mouth (m)
const CAULASTREA := {
	"large": 0, "full": 5.2, "reach": 5.5, "give": 9.0, "room": 0.022,
	"forms": [
		# Green throughout
		[Color(0.22, 0.69, 0.22), Color(0.34, 0.88, 0.32), Color(0.66, 0.94, 0.55),
			Vector3(0.02, 0.50, 0.10), Vector3(0.04, 0.70, 0.14), Vector3(0.10, 0.75, 0.25), 0.55, 0.35],
		# Two tones: brown with a green middle
		[Color(0.55, 0.30, 0.18), Color(0.12, 0.80, 0.40), Color(0.91, 0.80, 0.51),
			Vector3(0.03, 0.05, 0.03), Vector3(0.02, 0.80, 0.24), Vector3(0.12, 0.35, 0.12), 0.28, 0.85],
		# Teal-blue
		[Color(0.28, 0.59, 0.69), Color(0.32, 0.62, 0.64), Color(0.55, 0.80, 0.85),
			Vector3(0.0, 0.34, 0.42), Vector3(0.0, 0.46, 0.36), Vector3(0.05, 0.50, 0.60), 0.85, 0.30],
		# Mauve-grey with cream bars and a mint middle
		[Color(0.48, 0.38, 0.44), Color(0.42, 0.76, 0.55), Color(0.90, 0.86, 0.76),
			Vector3(0.05, 0.05, 0.10), Vector3(0.02, 0.50, 0.26), Vector3(0.14, 0.28, 0.24), 0.45, 1.0],
	],
}
const TORCH := {
	"large": 1, "full": 14.0, "reach": 42.0, "give": 15.0, "room": 0.075,
	"forms": [
		# Gold
		[Color(0.72, 0.45, 0.08), Color(0.94, 0.80, 0.39), Color(0.37, 0.28, 0.10),
			Vector3(0.20, 0.26, 0.02), Vector3(0.04, 0.10, 0.01), Vector3(0.50, 0.65, 0.10), 0.0, 0.0],
		# Green, white to pink tips
		[Color(0.20, 0.50, 0.20), Color(0.92, 0.74, 0.80), Color(0.30, 0.34, 0.12),
			Vector3(0.05, 0.62, 0.12), Vector3(0.10, 0.22, 0.02), Vector3(0.62, 0.44, 0.60), 0.0, 0.0],
		# Purple, green tips
		[Color(0.42, 0.15, 0.32), Color(0.35, 0.86, 0.60), Color(0.27, 0.13, 0.19),
			Vector3(0.24, 0.03, 0.16), Vector3(0.05, 0.02, 0.05), Vector3(0.04, 0.85, 0.48), 0.0, 0.0],
		# Pink, cream tips
		[Color(0.58, 0.28, 0.44), Color(0.94, 0.86, 0.78), Color(0.33, 0.20, 0.25),
			Vector3(0.36, 0.10, 0.32), Vector3(0.08, 0.04, 0.08), Vector3(0.70, 0.55, 0.60), 0.0, 0.0],
		# Apricot, lavender tips
		[Color(0.74, 0.44, 0.25), Color(0.72, 0.58, 0.86), Color(0.45, 0.28, 0.12),
			Vector3(0.50, 0.24, 0.12), Vector3(0.12, 0.08, 0.02), Vector3(0.44, 0.30, 0.72), 0.0, 0.0],
		# Grey-blue, white tips
		[Color(0.28, 0.32, 0.37), Color(0.90, 0.89, 0.86), Color(0.23, 0.23, 0.17),
			Vector3(0.0, 0.05, 0.08), Vector3(0.0, 0.04, 0.04), Vector3(0.14, 0.40, 0.50), 0.0, 0.0],
		# From here on after corals of A. Minnella's reef. Rose, pale green tips
		[Color(0.54, 0.22, 0.38), Color(0.70, 0.84, 0.56), Color(0.32, 0.16, 0.22),
			Vector3(0.26, 0.05, 0.18), Vector3(0.05, 0.05, 0.04), Vector3(0.20, 0.55, 0.20), 0.0, 0.0],
		# Violet-grey, white tips
		[Color(0.36, 0.27, 0.48), Color(0.86, 0.82, 0.95), Color(0.24, 0.20, 0.28),
			Vector3(0.06, 0.03, 0.16), Vector3(0.02, 0.02, 0.06), Vector3(0.30, 0.30, 0.50), 0.0, 0.0],
		# Red
		[Color(0.58, 0.07, 0.09), Color(0.80, 0.18, 0.20), Color(0.36, 0.06, 0.08),
			Vector3(0.40, 0.02, 0.03), Vector3(0.12, 0.01, 0.01), Vector3(0.55, 0.06, 0.08), 0.0, 0.0],
		# Green to the tips
		[Color(0.18, 0.54, 0.20), Color(0.46, 0.92, 0.38), Color(0.22, 0.36, 0.14),
			Vector3(0.03, 0.62, 0.12), Vector3(0.02, 0.22, 0.04), Vector3(0.10, 0.90, 0.20), 0.0, 0.0],
	],
}
const HAMMER := {
	"large": 1, "full": 15.0, "reach": 25.0, "give": 15.0, "room": 0.055,
	"forms": [
		[Color(0.39, 0.21, 0.15), Color(0.68, 0.44, 0.52), Color(0.30, 0.17, 0.11),
			Vector3(0.05, 0.03, 0.03), Vector3(0.02, 0.04, 0.02), Vector3(0.28, 0.14, 0.30), 0.0, 0.0],
		[Color(0.30, 0.32, 0.13), Color(0.62, 0.86, 0.23), Color(0.25, 0.26, 0.10),
			Vector3(0.01, 0.12, 0.03), Vector3(0.01, 0.08, 0.02), Vector3(0.06, 0.95, 0.16), 0.0, 0.0],
		[Color(0.60, 0.37, 0.10), Color(0.93, 0.72, 0.21), Color(0.32, 0.25, 0.08),
			Vector3(0.12, 0.16, 0.02), Vector3(0.03, 0.08, 0.01), Vector3(0.55, 0.60, 0.05), 0.0, 0.0],
		[Color(0.32, 0.23, 0.32), Color(0.43, 0.78, 0.45), Color(0.23, 0.17, 0.17),
			Vector3(0.03, 0.03, 0.07), Vector3(0.0, 0.05, 0.02), Vector3(0.02, 0.75, 0.30), 0.0, 0.0],
		# Yellow-green, violet tips
		[Color(0.50, 0.62, 0.16), Color(0.66, 0.50, 0.78), Color(0.32, 0.36, 0.10),
			Vector3(0.22, 0.55, 0.04), Vector3(0.06, 0.14, 0.02), Vector3(0.24, 0.20, 0.46), 0.0, 0.0],
		# Olive, sand-coloured tips
		[Color(0.26, 0.38, 0.22), Color(0.82, 0.70, 0.50), Color(0.22, 0.28, 0.14),
			Vector3(0.02, 0.20, 0.08), Vector3(0.01, 0.08, 0.02), Vector3(0.24, 0.26, 0.10), 0.0, 0.0],
		# Dusty violet, paler edges
		[Color(0.30, 0.20, 0.32), Color(0.66, 0.52, 0.70), Color(0.24, 0.17, 0.22),
			Vector3(0.05, 0.03, 0.09), Vector3(0.02, 0.02, 0.04), Vector3(0.22, 0.16, 0.34), 0.0, 0.0, 0.7],
	],
}
const FROGSPAWN := {
	"large": 1, "full": 14.0, "reach": 25.0, "give": 14.0, "room": 0.055,
	"forms": [
		[Color(0.37, 0.30, 0.32), Color(0.32, 0.89, 0.52), Color(0.26, 0.21, 0.19),
			Vector3(0.05, 0.07, 0.12), Vector3(0.01, 0.08, 0.02), Vector3(0.02, 0.90, 0.36), 0.0, 0.0],
		[Color(0.16, 0.43, 0.19), Color(0.80, 0.50, 0.78), Color(0.17, 0.28, 0.11),
			Vector3(0.01, 0.34, 0.09), Vector3(0.01, 0.12, 0.04), Vector3(0.36, 0.16, 0.45), 0.0, 0.0],
		[Color(0.39, 0.28, 0.19), Color(0.91, 0.86, 0.72), Color(0.28, 0.21, 0.13),
			Vector3(0.02, 0.05, 0.02), Vector3(0.01, 0.05, 0.01), Vector3(0.18, 0.44, 0.30), 0.0, 0.0],
		[Color(0.30, 0.28, 0.39), Color(0.48, 0.83, 0.70), Color(0.23, 0.21, 0.21),
			Vector3(0.02, 0.06, 0.12), Vector3(0.0, 0.05, 0.04), Vector3(0.02, 0.60, 0.42), 0.0, 0.0],
		# From here on after corals of A. Minnella's reef. Green to the tips
		[Color(0.22, 0.38, 0.22), Color(0.36, 0.90, 0.42), Color(0.20, 0.26, 0.14),
			Vector3(0.02, 0.30, 0.08), Vector3(0.01, 0.12, 0.03), Vector3(0.04, 1.00, 0.24), 0.0, 0.0],
		# Rose
		[Color(0.46, 0.22, 0.33), Color(0.84, 0.58, 0.72), Color(0.28, 0.16, 0.20),
			Vector3(0.14, 0.03, 0.10), Vector3(0.04, 0.02, 0.03), Vector3(0.44, 0.18, 0.34), 0.0, 0.0],
		# Rust, cream-pink tips
		[Color(0.46, 0.16, 0.09), Color(0.93, 0.72, 0.64), Color(0.28, 0.12, 0.08),
			Vector3(0.16, 0.03, 0.01), Vector3(0.05, 0.02, 0.01), Vector3(0.50, 0.30, 0.22), 0.0, 0.0],
		# Lilac-grey
		[Color(0.40, 0.31, 0.42), Color(0.84, 0.76, 0.88), Color(0.26, 0.21, 0.26),
			Vector3(0.05, 0.03, 0.09), Vector3(0.02, 0.02, 0.04), Vector3(0.36, 0.28, 0.44), 0.0, 0.0],
	],
}
const WALL_HAMMER := {
	"large": 1, "full": 11.0, "reach": 13.0, "give": 14.0, "room": 0.040,
	"forms": [
		# Brown, crescents edged in pale mint
		[Color(0.34, 0.21, 0.15), Color(0.68, 0.76, 0.56), Color(0.26, 0.17, 0.11),
			Vector3(0.03, 0.03, 0.03), Vector3(0.01, 0.04, 0.02), Vector3(0.16, 0.34, 0.22), 0.0, 0.0, 0.7],
		# Violet-grey, pale rims
		[Color(0.33, 0.25, 0.34), Color(0.64, 0.52, 0.66), Color(0.24, 0.18, 0.23),
			Vector3(0.05, 0.03, 0.09), Vector3(0.02, 0.02, 0.04), Vector3(0.22, 0.18, 0.32), 0.0, 0.0, 0.7],
		# Green
		[Color(0.22, 0.34, 0.14), Color(0.50, 0.86, 0.34), Color(0.20, 0.25, 0.10),
			Vector3(0.02, 0.22, 0.05), Vector3(0.01, 0.10, 0.02), Vector3(0.06, 0.85, 0.20), 0.0, 0.0, 0.7],
		# Gold
		[Color(0.50, 0.32, 0.10), Color(0.92, 0.72, 0.26), Color(0.32, 0.23, 0.08),
			Vector3(0.12, 0.14, 0.02), Vector3(0.03, 0.07, 0.01), Vector3(0.50, 0.55, 0.06), 0.0, 0.0, 0.7],
	],
}
# Outer beads, middle, inner beads; the last two: how high the beads stand, how strong its ribs
const LOBOPHYLLIA := {
	"large": 2, "full": 13.4, "reach": 9.0, "give": 12.0, "room": 0.035,
	"forms": [
		# Yellow over green, a violet belt and a green middle (Minnella's reef)
		[Color(0.72, 0.66, 0.08), Color(0.22, 0.80, 0.24), Color(0.36, 0.20, 0.52),
			Vector3(0.38, 0.42, 0.02), Vector3(0.02, 0.85, 0.12), Vector3(0.10, 0.03, 0.22), 1.0, 0.0],
		# Turquoise with wine-red rays (Minnella's reef)
		[Color(0.14, 0.40, 0.46), Color(0.16, 0.62, 0.62), Color(0.42, 0.12, 0.24),
			Vector3(0.0, 0.16, 0.22), Vector3(0.0, 0.46, 0.46), Vector3(0.16, 0.02, 0.06), 0.35, 1.0],
		# Red with a grey-green middle
		[Color(0.66, 0.12, 0.10), Color(0.42, 0.56, 0.44), Color(0.50, 0.12, 0.14),
			Vector3(0.45, 0.05, 0.02), Vector3(0.03, 0.30, 0.10), Vector3(0.30, 0.03, 0.03), 0.9, 0.15],
		# Grey-violet with a green middle, as in the wild
		[Color(0.42, 0.36, 0.44), Color(0.36, 0.62, 0.34), Color(0.50, 0.44, 0.42),
			Vector3(0.05, 0.05, 0.09), Vector3(0.02, 0.45, 0.10), Vector3(0.05, 0.06, 0.06), 0.8, 0.35],
	],
}
# From coarse to fine (m from the camera)
const RANGES: Array = [[0.72, 0.0], [0.36, 0.72], [0.22, 0.36], [0.12, 0.22], [0.0, 0.12]]

static var _meshes: Dictionary = {}

static func forget_meshes() -> void:
	_meshes.clear()

static func material(kind: Dictionary, form: int) -> ShaderMaterial:
	var look: Array = kind["forms"][form % kind["forms"].size()]
	var short: bool = kind["large"] != 1
	var mat := Shaders.material("large_polyp")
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
	mat.set_shader_parameter("tip_face", look[8] if look.size() > 8 else 0.0)
	return mat

## Have the polyps of this species, before `nodes`.
static func learn(species: int) -> void:
	if not _meshes.has(species):
		_meshes[species] = ReefController.build_large_polyps(species)

## One polyp at five distances, and its shadow.
static func nodes(species: int, kind: Dictionary, mat: Material, at: Transform3D, seat: Vector4) -> Array[MeshInstance3D]:
	var out: Array[MeshInstance3D] = []
	for detail in RANGES.size() + 1:
		var shadow := detail == RANGES.size()
		var node := MeshInstance3D.new()
		node.mesh = _meshes[species][0 if shadow else detail + 1]
		node.material_override = mat
		if shadow:
			TankView.shade_with(node, out)
		else:
			node.visibility_range_begin = RANGES[detail][0]
			node.visibility_range_end = RANGES[detail][1]
		out.append(node)
	place(out, kind, at, seat)
	return out

## Put the nodes of a polyp there.
static func place(of: Array[MeshInstance3D], kind: Dictionary, at: Transform3D, seat: Vector4) -> void:
	# The bounds are in millimetres, as the mesh is
	var room: float = kind["room"] * 1000.0 + seat.y
	for node in of:
		node.transform = at
		node.custom_aabb = AABB(-Vector3.ONE * room, Vector3.ONE * 2.0 * room)
		node.set_instance_shader_parameter("seat", seat)

## Open or draw in a polyp for the light `lm`; `expansion` is how well it feels. Caulastrea and Lobophyllia are plump by
## day and put their tentacles out after dark; the others draw theirs in to about half at night. `calm` is 0 for one that
## an urchin has made draw in.
static func open(of: Array[MeshInstance3D], kind: Dictionary, expansion: float, lm: float, calm := 1.0) -> void:
	var day := ReefLight.day(lm)
	var out_by := 1.0 - day if kind["large"] != 1 else lerpf(0.5, 1.0, day)
	for node in of:
		node.set_instance_shader_parameter("ease", out_by * calm)
		node.set_instance_shader_parameter("plump", expansion)
