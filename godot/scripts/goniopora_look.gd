class_name GonioporaLook
extends RefCounted
## Colours and nodes of the flowerpot coral (goniopora.gdshader). Of a colour form: tentacles, disc, ends of
## the tentacles and stalk in white light, then what the tentacles, their ends and the disc give off.

const LOOK := {
	"flowers": true,
	"forms": [
		# Red throughout (Minnella's reef)
		[Color(0.72, 0.10, 0.13), Color(0.74, 0.16, 0.22), Color(0.86, 0.30, 0.28), Color(0.60, 0.08, 0.16),
			Vector3(0.62, 0.03, 0.03), Vector3(0.80, 0.12, 0.08), Vector3(0.55, 0.03, 0.06)],
		# Mauve-pink with white ends (Minnella's reef)
		[Color(0.58, 0.34, 0.50), Color(0.62, 0.40, 0.50), Color(0.92, 0.84, 0.92), Color(0.46, 0.26, 0.36),
			Vector3(0.24, 0.06, 0.20), Vector3(0.50, 0.42, 0.62), Vector3(0.20, 0.08, 0.16)],
		# Green with a pale middle
		[Color(0.24, 0.56, 0.22), Color(0.80, 0.86, 0.60), Color(0.46, 0.80, 0.36), Color(0.32, 0.34, 0.20),
			Vector3(0.03, 0.62, 0.12), Vector3(0.06, 0.85, 0.20), Vector3(0.30, 0.60, 0.16)],
		# Brown with a violet middle, as most wild ones are dull
		[Color(0.48, 0.36, 0.24), Color(0.56, 0.36, 0.62), Color(0.70, 0.58, 0.44), Color(0.38, 0.28, 0.20),
			Vector3(0.05, 0.09, 0.03), Vector3(0.12, 0.20, 0.08), Vector3(0.20, 0.08, 0.32)],
	],
}
# From coarse to fine (m from the camera)
const RANGES: Array = [[0.90, 0.0], [0.30, 0.90], [0.0, 0.30]]
# How far a flower reaches beyond the bounds of the domes' meshes (m)
const REACH_M := 0.055

static func material(kind: Dictionary, form: int) -> ShaderMaterial:
	var look: Array = kind["forms"][form % kind["forms"].size()]
	var mat := Shaders.material("goniopora")
	var names := ["petal_color", "disc_color", "tip_color", "stalk_color", "petal_glow", "tip_glow", "disc_glow"]
	for k in names.size():
		mat.set_shader_parameter(names[k], look[k])
	return mat

## Skin and flowers of a dome, `mesh` and `flowers` of `d`.
static func nodes(d: Dictionary, mat: Material) -> Array[GeometryInstance3D]:
	var skin := MeshInstance3D.new()
	skin.mesh = d["mesh"]
	var out: Array[GeometryInstance3D] = [skin]
	for block: Array in d["flowers"]:
		var versions: Array[GeometryInstance3D] = []
		for detail in block.size():
			var flowers := MultiMeshInstance3D.new()
			flowers.multimesh = block[detail]
			flowers.visibility_range_begin = RANGES[detail][0]
			flowers.visibility_range_end = RANGES[detail][1]
			versions.append(flowers)
		var shadow := MultiMeshInstance3D.new()
		shadow.multimesh = block[0]
		TankView.shade_with(shadow, versions)
		out.append_array(versions)
		out.append(shadow)
	for node in out:
		node.material_override = mat
		# Stalks and tentacles are placed in the shader
		node.extra_cull_margin = REACH_M
	return out

## How far the flowers are out in the light `lm`; `expansion` is how well it feels. They draw in at night.
static func open(expansion: float, lm: float) -> float:
	return expansion * lerpf(0.12, 1.0, ReefLight.day(lm))
