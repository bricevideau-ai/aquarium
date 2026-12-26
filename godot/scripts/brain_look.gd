class_name BrainLook
extends RefCounted
## Colours and nodes of the brain coral Favites (brain.gdshader). Of a colour form: walls, bowl, middle
## around the mouth and the pale of the ribs in white light, then what the walls and the middle give off.

const LOOK := {
	"flowers": true,
	"look": "brain",
	"forms": [
		# Purple with green mouths (Minnella's reef)
		[Color(0.40, 0.19, 0.42), Color(0.30, 0.15, 0.36), Color(0.22, 0.86, 0.22), Color(0.62, 0.44, 0.66),
			Vector3(0.10, 0.01, 0.12), Vector3(0.05, 0.95, 0.12)],
		# Red with green bowls, the "war coral" of the shops
		[Color(0.56, 0.10, 0.08), Color(0.24, 0.50, 0.16), Color(0.42, 0.88, 0.26), Color(0.74, 0.34, 0.26),
			Vector3(0.42, 0.03, 0.02), Vector3(0.08, 0.90, 0.10)],
		# Brown with green bowls, as most wild ones are
		[Color(0.38, 0.27, 0.16), Color(0.30, 0.38, 0.18), Color(0.44, 0.62, 0.28), Color(0.58, 0.47, 0.32),
			Vector3(0.03, 0.05, 0.02), Vector3(0.05, 0.45, 0.10)],
		# Green all over, pale middle
		[Color(0.22, 0.48, 0.22), Color(0.18, 0.38, 0.20), Color(0.76, 0.86, 0.56), Color(0.46, 0.70, 0.40),
			Vector3(0.03, 0.55, 0.12), Vector3(0.20, 0.70, 0.18)],
	],
}
# Nearer than this it is drawn in full (m)
const NEAR_M := 0.80

static func material(kind: Dictionary, form: int) -> ShaderMaterial:
	var look: Array = kind["forms"][form % kind["forms"].size()]
	var mat := ShaderMaterial.new()
	mat.shader = load("res://shaders/brain.gdshader")
	var names := ["wall_color", "bowl_color", "mouth_color", "rib_color", "wall_glow", "mouth_glow"]
	for k in names.size():
		mat.set_shader_parameter(names[k], look[k])
	return mat

## Skeleton and flesh of a dome, `mesh` and `flesh` of `d`.
static func nodes(d: Dictionary, mat: Material) -> Array[GeometryInstance3D]:
	var out: Array[GeometryInstance3D] = []
	for mesh: Mesh in [d["mesh"], d["flesh"][0], d["flesh"][1]]:
		var node := MeshInstance3D.new()
		node.mesh = mesh
		node.material_override = mat
		out.append(node)
	out[1].visibility_range_end = NEAR_M
	out[2].visibility_range_begin = NEAR_M
	return out

## Its flesh is a little fuller by day; how much, in the light `lm`.
static func open(expansion: float, lm: float) -> float:
	return expansion * lerpf(0.75, 1.0, clampf((lm - ReefLight.NIGHT) / 0.4, 0.0, 1.0))
