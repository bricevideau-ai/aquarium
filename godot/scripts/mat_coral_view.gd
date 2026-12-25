class_name MatCoralView
extends Node3D
## The corals that spread as mats, the mushrooms and the leather corals.

# Corals that grow as mats, in the order of reef_core::mat_coral::MatSpecies. Per head a stalk and
# its polyps, finer the nearer they are (m from the camera). `tones`: colour of the flesh by the colour
# form of a head (for Xenia cream-pink, pink, lilac, tan)
const LOOKS: Array = [
	{
		"shader": "res://shaders/xenia.gdshader",
		"ranges": [[0.55, 0.0], [0.17, 0.55], [0.0, 0.17]],
		"tones": [Color(0.76, 0.54, 0.50), Color(0.76, 0.49, 0.50), Color(0.68, 0.52, 0.63), Color(0.70, 0.50, 0.41)],
	},
	{
		"shader": "res://shaders/briareum.gdshader",
		"ranges": [[0.50, 0.0], [0.15, 0.50], [0.0, 0.15]],
		"tones": [Color(0.40, 0.74, 0.04), Color(0.31, 0.72, 0.10), Color(0.51, 0.74, 0.05), Color(0.35, 0.68, 0.17)],
	},
	{
		"shader": "res://shaders/zoanthus.gdshader",
		"ranges": [[0.60, 0.0], [0.20, 0.60], [0.0, 0.20]],
		# The shader has the colours of each piece
		"tones": [Color.WHITE],
	},
	{
		"shader": "res://shaders/discosoma.gdshader",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.DISCOSOMA,
	},
	{
		"shader": "res://shaders/rhodactis.gdshader",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RHODACTIS,
	},
	{
		"shader": "res://shaders/ricordea.gdshader",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RICORDEA,
	},
	{
		"shader": "res://shaders/sarcophyton.gdshader",
		"ranges": [[0.62, 0.0], [0.24, 0.62], [0.0, 0.24]],
		"tones": LeatherLook.SARCOPHYTON,
	},
	{
		"shader": "res://shaders/lobophytum.gdshader",
		"ranges": [[0.42, 0.0], [0.17, 0.42], [0.0, 0.17]],
		"tones": LeatherLook.LOBOPHYTUM,
	},
	{
		"shader": "res://shaders/sinularia.gdshader",
		"ranges": [[0.36, 0.0], [0.14, 0.36], [0.0, 0.14]],
		"tones": LeatherLook.SINULARIA,
	},
	{
		"shader": "res://shaders/tree_sinularia.gdshader",
		"ranges": [[0.38, 0.0], [0.15, 0.38], [0.0, 0.15]],
		"tones": LeatherLook.TREE_SINULARIA,
	},
]
# A toadstool takes about half an hour to come out all the way; here it does so 15 times as fast (s)
const LEATHER_OUT_S := 40.0
var _materials: Array[ShaderMaterial] = []
var _polyps: Array = []
# Nodes of the heads by seed, so that only those that have grown are built again
var _drawn: Dictionary = {}
# Planes between polyps that touch, by seed
var _walls: Dictionary = {}
# How far the polyps of a head are out, for those that hide, and when to ask again
var _reach: Dictionary = {}
var _reach_wait := 0.0
var _clocks := PackedFloat32Array()
var _sway_clock := 0.0
var _controller: ReefController

func _init(controller: ReefController) -> void:
	_controller = controller
	name = "MatCorals"
	for kind: Dictionary in LOOKS:
		var mat := ShaderMaterial.new()
		mat.shader = load(kind["shader"])
		_materials.append(mat)
	_clocks.resize(LOOKS.size())
	_polyps = ReefController.build_mat_coral_polyps()

## Draw the heads that have grown, appeared or gone.
func refresh() -> void:
	var now: Dictionary = _controller.mat_coral_heads()
	for seed: int in _drawn.keys():
		if now.get(seed, -1) != _drawn[seed][0]:
			for node: Node in _drawn[seed][1]:
				node.queue_free()
			_drawn.erase(seed)
	for seed: int in now:
		if _drawn.has(seed):
			continue
		var d: Dictionary = _controller.build_mat_coral_head(seed, _polyps)
		if d.is_empty():
			continue
		var kind: Dictionary = LOOKS[d["species"]]
		var nodes: Array = []
		var stalk := MeshInstance3D.new()
		stalk.mesh = d["mesh"]
		nodes.append(stalk)
		var details: Array = d["polyps"]
		for detail in details.size():
			var polyps := MultiMeshInstance3D.new()
			polyps.multimesh = details[detail]
			polyps.visibility_range_begin = kind["ranges"][detail][0]
			polyps.visibility_range_end = kind["ranges"][detail][1]
			# The stalk and its crown cast the shadow
			polyps.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			nodes.append(polyps)
		var tones: Array = kind["tones"]
		for node: GeometryInstance3D in nodes:
			node.material_override = _materials[d["species"]]
			add_child(node)
			# The current bends it in the shader
			node.custom_aabb = d["bounds"]
			node.set_instance_shader_parameter("anchor", d["anchor"])
			node.set_instance_shader_parameter("stem", d["stem"])
			var tone: Variant = tones[int(d["form"]) % 8 % tones.size()]
			if int(d["species"]) >= CoralPage.LEATHERS:
				LeatherLook.dress(node, tone, d["disc"])
			elif tone is Array:
				MushroomLook.dress(node, tone, d["disc"])
			else:
				node.set_instance_shader_parameter("tone", tone)
			node.set_instance_shader_parameter("morph", float(int(d["form"]) % 8))
			node.set_instance_shader_parameter("health", d["health"])
			node.set_instance_shader_parameter("ease", _reach.get(seed, 1.0))
		_drawn[seed] = [now[seed], nodes, int(d["species"])]
		_walls.erase(seed)
	# Polyps of a mat keep to their side of the planes between them
	var walls: Dictionary = _controller.mat_coral_walls()
	for seed: int in _walls.keys():
		if not walls.has(seed):
			_walls.erase(seed)
	for seed: int in walls:
		if _walls.get(seed) == walls[seed] or not _drawn.has(seed):
			continue
		_walls[seed] = walls[seed]
		for node: GeometryInstance3D in _drawn[seed][1]:
			for k in 8:
				node.set_instance_shader_parameter("wall%d" % k, walls[seed][k])

## Let them beat, sway, and draw their polyps in or out.
func move(delta: float, light_now: float) -> void:
	if _drawn.is_empty():
		return
	var beats: PackedFloat32Array = _controller.mat_coral_beats()
	_sway_clock += delta
	for k in mini(beats.size(), _clocks.size()):
		_clocks[k] += delta * beats[k] / 60.0
		_materials[k].set_shader_parameter("beat_clock", _clocks[k])
		_materials[k].set_shader_parameter("sway_clock", _sway_clock)
	_move_polyps(delta, light_now)

## Polyps that hide do so within seconds and come out again more slowly.
func _move_polyps(delta: float, light_now: float) -> void:
	_reach_wait += delta
	if _reach_wait < 0.1:
		return
	var now: Dictionary = _controller.mat_coral_reach(light_now)
	for seed: int in _reach.keys():
		if not now.has(seed):
			_reach.erase(seed)
	for seed: int in now:
		if not _drawn.has(seed):
			continue
		var goal: float = now[seed]
		var was: float = _reach.get(seed, goal)
		var out_s := LEATHER_OUT_S if _drawn[seed][2] >= CoralPage.LEATHERS else 6.0
		var is_at := lerpf(was, goal, 1.0 - exp(-_reach_wait / (1.5 if goal < was else out_s)))
		_reach[seed] = is_at
		for node: GeometryInstance3D in _drawn[seed][1]:
			node.set_instance_shader_parameter("ease", is_at)
	_reach_wait = 0.0

func light(lm: float) -> void:
	for mat in _materials:
		mat.set_shader_parameter("light_intensity", lm)
