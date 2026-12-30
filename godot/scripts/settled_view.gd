class_name SettledView
extends Node3D
## Anemones, giant clams and feather dusters: colours, and one node for each and for each distance.

## By species: shader, and colour forms as parameters of it
const LOOKS: Array[Dictionary] = [
	{"shader": "anemone", "room": 0.75, "forms": [
		# Brown-grey bubbles with a pink tip (commonest in the wild)
		{"stem_color": Color(0.46, 0.36, 0.24), "bubble_color": Color(0.52, 0.50, 0.44), "tip_color": Color(0.86, 0.14, 0.50),
			"foot_color": Color(0.50, 0.24, 0.18), "stem_glow": Vector3(0.02, 0.05, 0.03), "tip_glow": Vector3(0.50, 0.06, 0.25)},
		# Green
		{"stem_color": Color(0.26, 0.46, 0.20), "bubble_color": Color(0.36, 0.64, 0.34), "tip_color": Color(0.78, 0.30, 0.52),
			"foot_color": Color(0.45, 0.22, 0.20), "stem_glow": Vector3(0.03, 0.55, 0.10), "tip_glow": Vector3(0.40, 0.12, 0.25)},
		# Rose
		{"stem_color": Color(0.62, 0.17, 0.13), "bubble_color": Color(0.74, 0.27, 0.22), "tip_color": Color(0.88, 0.30, 0.34),
			"foot_color": Color(0.42, 0.24, 0.17), "stem_glow": Vector3(0.45, 0.07, 0.03), "tip_glow": Vector3(0.60, 0.12, 0.10)},
		# Orange-brown, green in the bubbles
		{"stem_color": Color(0.58, 0.32, 0.12), "bubble_color": Color(0.56, 0.52, 0.22), "tip_color": Color(0.90, 0.40, 0.20),
			"foot_color": Color(0.46, 0.20, 0.14), "stem_glow": Vector3(0.24, 0.20, 0.03), "tip_glow": Vector3(0.60, 0.22, 0.05)},
	]},
	{"shader": "giant_clam", "room": 0.70, "forms": [
		# Blue lines on near black
		{"ground_color": Color(0.05, 0.07, 0.17), "mark_color": Color(0.16, 0.50, 0.88), "edge_color": Color(0.10, 0.66, 0.92),
			"mark_glow": Vector3(0.0, 0.05, 0.16), "lengthwise": 1.0, "spots": 0.15},
		# Olive-gold with a turquoise edge
		{"ground_color": Color(0.36, 0.33, 0.13), "mark_color": Color(0.62, 0.58, 0.32), "edge_color": Color(0.04, 0.66, 0.74),
			"mark_glow": Vector3(0.05, 0.14, 0.03), "lengthwise": 0.0, "spots": 0.85},
		# Turquoise streaks on brown
		{"ground_color": Color(0.17, 0.11, 0.09), "mark_color": Color(0.12, 0.66, 0.66), "edge_color": Color(0.14, 0.42, 0.90),
			"mark_glow": Vector3(0.0, 0.16, 0.14), "lengthwise": 0.15, "spots": 0.4},
		# Purple
		{"ground_color": Color(0.15, 0.08, 0.26), "mark_color": Color(0.48, 0.38, 0.86), "edge_color": Color(0.16, 0.46, 0.92),
			"mark_glow": Vector3(0.05, 0.03, 0.18), "lengthwise": 0.7, "spots": 0.35},
		# Green
		{"ground_color": Color(0.06, 0.18, 0.12), "mark_color": Color(0.20, 0.72, 0.40), "edge_color": Color(0.10, 0.60, 0.80),
			"mark_glow": Vector3(0.0, 0.26, 0.08), "lengthwise": 0.3, "spots": 0.5},
	]},
	{"shader": "feather_duster", "room": 1.60, "forms": [
		# Dark brown and buff
		{"band_color": Color(0.36, 0.16, 0.10), "pale_color": Color(0.82, 0.72, 0.56), "bands": 5.0, "contrast": 0.95},
		# Orange with white bands
		{"band_color": Color(0.74, 0.36, 0.16), "pale_color": Color(0.92, 0.84, 0.72), "bands": 3.0, "contrast": 0.9},
		# Buff, hardly banded
		{"band_color": Color(0.62, 0.46, 0.20), "pale_color": Color(0.88, 0.80, 0.54), "bands": 6.0, "contrast": 0.35},
		# Wine-red and white
		{"band_color": Color(0.36, 0.08, 0.14), "pale_color": Color(0.90, 0.84, 0.80), "bands": 4.0, "contrast": 1.0},
	]},
]
## From here on the coarse body is drawn (m from the camera)
const FAR_M := 1.1
## Time in which they draw in (s) and come out again: anemone, clam, worm
const SHUTS_S: Array[float] = [20.0, 0.35, 0.07]
const OPENS_S: Array[float] = [60.0, 5.0, 14.0]

static var _meshes: Dictionary = {}

var _controller: ReefController
## By id: the nodes of an animal, and how far it is out
var _bodies: Dictionary = {}
var _out: Dictionary = {}
var _light := 1.0
var _sway_clock := 0.0

func _init(controller: ReefController) -> void:
	_controller = controller

static func material(species: int, look: int) -> ShaderMaterial:
	var kind := LOOKS[species]
	var mat := Shaders.material(kind["shader"])
	var form: Dictionary = kind["forms"][look % kind["forms"].size()]
	for key: String in form:
		mat.set_shader_parameter(key, form[key])
	return mat

## A body as it looks from afar and from close by. The unit of its transform is its size.
static func nodes(species: int, mat: ShaderMaterial) -> Array[MeshInstance3D]:
	if not _meshes.has(species):
		_meshes[species] = ReefController.build_settled_meshes(species)
	var room: float = LOOKS[species]["room"]
	var out: Array[MeshInstance3D] = []
	for detail in 2:
		var node := MeshInstance3D.new()
		node.mesh = _meshes[species][detail]
		node.material_override = mat
		node.custom_aabb = AABB(-Vector3.ONE * room, Vector3.ONE * 2.0 * room)
		if detail == 0:
			node.visibility_range_begin = FAR_M
		else:
			node.visibility_range_end = FAR_M
		out.append(node)
	return out

## What the shaders ask of each one: how far it is `out`, and `pose` as `settled_poses` gives it.
static func dress(body: Array, pose: Dictionary, out: float) -> void:
	var at: Transform3D = pose["at"]
	var random: float = pose["random"]
	var second := random
	match int(pose["species"]):
		0:
			# Some have hardly a bubble
			second = clampf(0.55 + 1.1 * fposmod(random * 7.3, 1.0), 0.1, 1.0)
		2:
			second = pose["crown"]
	for node: MeshInstance3D in body:
		node.transform = at
		node.set_instance_shader_parameter("anchor", at.origin)
		node.set_instance_shader_parameter("seat", Vector2(random, second))
		node.set_instance_shader_parameter("health", Vector2(pose["algae"], 1.0))
		node.set_instance_shader_parameter("ease", out)

## Move them on by `delta` seconds, in `light_now` against midday.
func place(delta: float, light_now: float) -> void:
	_sway_clock += delta
	var seen: Dictionary = {}
	for pose: Dictionary in _controller.settled_poses(light_now):
		var id: int = pose["id"]
		var species: int = pose["species"]
		seen[id] = true
		var fresh := not _bodies.has(id)
		if fresh:
			var mat := material(species, pose["look"])
			mat.set_shader_parameter("light_intensity", _light)
			_bodies[id] = nodes(species, mat)
			for node: Node3D in _bodies[id]:
				node.name = "%s%d" % [LOOKS[species]["shader"].to_pascal_case(), id]
				add_child(node)
		var wanted: float = pose["reach"]
		var now: float = wanted if fresh else _out[id]
		var takes := SHUTS_S[species] if wanted < now else OPENS_S[species]
		now = move_toward(now, wanted, delta / takes)
		_out[id] = now
		dress(_bodies[id], pose, now)
		(_bodies[id][0].material_override as ShaderMaterial).set_shader_parameter("sway_clock", _sway_clock)
	for id: int in _bodies.keys():
		if not seen.has(id):
			for node: Node in _bodies[id]:
				node.queue_free()
			_bodies.erase(id)
			_out.erase(id)

func light(lm: float) -> void:
	_light = lm
	for id: int in _bodies:
		(_bodies[id][0].material_override as ShaderMaterial).set_shader_parameter("light_intensity", lm)
