class_name SeaweedView
extends TankView
## Seaweeds other than the Sargassum: their colours, one multimesh for each body in use, and the runners of the
## Caulerpas. They are placed again when they have grown or spread.

## By species, in the order of `SeaweedSpecies::ALL`: parameters of the shader, and which one if
## it is not `seaweed`
const LOOKS: Array[Dictionary] = [
	# Halimeda opuntia: bright green, whitish at the edges and where it is old
	{"young_color": Color(0.36, 0.56, 0.13), "old_color": Color(0.42, 0.50, 0.30), "edge_color": Color(0.82, 0.86, 0.64),
		"edge": 0.55, "rough": 0.55, "gloss": 0.35, "thin": 0.10, "limber": 0.10},
	# Caulerpa racemosa: yellow-green grapes
	{"young_color": Color(0.56, 0.68, 0.18), "old_color": Color(0.27, 0.45, 0.12), "edge_color": Color(0.76, 0.84, 0.40),
		"edge": 0.35, "rough": 0.22, "gloss": 0.55, "thin": 0.45, "limber": 0.30},
	# Caulerpa prolifera
	{"young_color": Color(0.34, 0.54, 0.09), "old_color": Color(0.15, 0.34, 0.07), "edge_color": Color(0.48, 0.64, 0.18),
		"edge": 0.25, "rough": 0.34, "gloss": 0.50, "thin": 0.55, "limber": 0.45},
	# Chaetomorpha linum
	{"shader": "seaweed_tangle", "young_color": Color(0.30, 0.56, 0.06), "old_color": Color(0.08, 0.26, 0.04), "edge_color": Color(0.52, 0.72, 0.30),
		"edge": 0.0, "rough": 0.28, "gloss": 0.65, "thin": 0.45, "limber": 0.03, "motley": 0.9, "cells_cm": 14.0, "thread_m": 0.0003},
	# Gracilaria: wine-red, paler at the ends
	{"young_color": Color(0.60, 0.21, 0.17), "old_color": Color(0.32, 0.08, 0.09), "edge_color": Color(0.68, 0.32, 0.22),
		"edge": 0.0, "hungry_color": Color(0.62, 0.45, 0.22), "rough": 0.30, "gloss": 0.55, "thin": 0.40, "limber": 0.40},
	# Ulva
	{"young_color": Color(0.38, 0.62, 0.08), "old_color": Color(0.22, 0.47, 0.06), "edge_color": Color(0.52, 0.72, 0.20),
		"edge": 0.30, "rough": 0.26, "gloss": 0.55, "thin": 0.85, "limber": 0.75, "wrinkle": 0.7},
	# Valonia ventricosa
	{"young_color": Color(0.15, 0.27, 0.10), "old_color": Color(0.04, 0.11, 0.07), "edge_color": Color(0.50, 0.66, 0.74),
		"edge": 0.0, "rough": 0.05, "gloss": 0.80, "thin": 0.30, "limber": 0.0, "glassy": 1.0},
]
## Species that send out runners
const RUNNERS: Array[int] = [1, 2]

static var _meshes: Dictionary = {}

var _mats: Array[ShaderMaterial] = []
## By species, body and size
var _sets: Dictionary = {}
var _runners: Dictionary = {}
var _drawn := -1

func _init(controller: ReefController) -> void:
	super(controller)
	name = "Seaweeds"
	for species in LOOKS.size():
		_mats.append(material(species))

static func material(species: int) -> ShaderMaterial:
	var mat := Shaders.material(LOOKS[species].get("shader", "seaweed"))
	for key: String in LOOKS[species]:
		if key == "shader":
			continue
		mat.set_shader_parameter(key, LOOKS[species][key])
	return mat

static func body(species: int, variant: int, stage: int) -> ArrayMesh:
	var key := Vector3i(species, variant, stage)
	if not _meshes.has(key):
		_meshes[key] = ReefController.build_seaweed_mesh(species, variant, stage)
	return _meshes[key]

## A multimesh of one body, for a `buffer` as `ReefController.seaweed_sets` gives it.
static func crowd(mesh: ArrayMesh, buffer: PackedFloat32Array, mat: ShaderMaterial) -> MultiMeshInstance3D:
	var node := MultiMeshInstance3D.new()
	node.multimesh = MultiMesh.new()
	node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	node.multimesh.use_custom_data = true
	node.multimesh.mesh = mesh
	node.material_override = mat
	fill(node, buffer)
	return node

static func fill(node: MultiMeshInstance3D, buffer: PackedFloat32Array) -> void:
	node.multimesh.instance_count = buffer.size() / 16
	node.multimesh.buffer = buffer

func move(_delta: float, _runs: bool) -> void:
	refresh()

func refresh() -> void:
	var revision := _controller.seaweed_revision()
	if revision == _drawn:
		return
	_drawn = revision
	var seen: Dictionary = {}
	for one: Dictionary in _controller.seaweed_sets():
		var key := Vector3i(one["species"], one["variant"], one["stage"])
		seen[key] = true
		if _sets.has(key):
			fill(_sets[key], one["buffer"])
			continue
		var node := crowd(body(key.x, key.y, key.z), one["buffer"], _mats[key.x])
		node.custom_aabb = TankFrame.ROOM
		_sets[key] = node
		add_child(node)
	for key: Vector3i in _sets.keys():
		if not seen.has(key):
			_sets[key].queue_free()
			_sets.erase(key)
	for species in RUNNERS:
		if not _runners.has(species):
			var node := MeshInstance3D.new()
			node.material_override = _mats[species]
			_runners[species] = node
			add_child(node)
		_runners[species].mesh = _controller.build_seaweed_runners(species)
