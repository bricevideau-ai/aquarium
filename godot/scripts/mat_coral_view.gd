class_name MatCoralView
extends TankView
## The corals that spread as mats, the mushrooms and the leather corals.

# Corals that grow as mats, in the order of reef_core::mat_coral::MatSpecies. Per head a stalk and
# its polyps, finer the nearer they are (m from the camera). `tones`: colour of the flesh by the colour
# form of a head (for Xenia cream-pink, pink, lilac, tan). `shades`: the polyps hide the ground, not only the stalk
const LOOKS: Array = [
	{
		"shader": "xenia",
		"shades": true,
		"ranges": [[0.55, 0.0], [0.17, 0.55], [0.0, 0.17]],
		"tones": [Color(0.76, 0.54, 0.50), Color(0.76, 0.49, 0.50), Color(0.68, 0.52, 0.63), Color(0.70, 0.50, 0.41)],
	},
	{
		"shader": "briareum",
		"shades": true,
		"ranges": [[0.50, 0.0], [0.15, 0.50], [0.0, 0.15]],
		"tones": [Color(0.40, 0.74, 0.04), Color(0.31, 0.72, 0.10), Color(0.51, 0.74, 0.05), Color(0.35, 0.68, 0.17)],
	},
	{
		"shader": "zoanthus",
		"shades": true,
		"ranges": [[0.60, 0.0], [0.20, 0.60], [0.0, 0.20]],
		# The shader has the colours of each piece
		"tones": [Color.WHITE],
	},
	{
		"shader": "discosoma",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.DISCOSOMA,
	},
	{
		"shader": "rhodactis",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RHODACTIS,
	},
	{
		"shader": "ricordea",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RICORDEA,
	},
	{
		"shader": "sarcophyton",
		"ranges": [[0.62, 0.0], [0.24, 0.62], [0.0, 0.24]],
		"tones": LeatherLook.SARCOPHYTON,
	},
	{
		"shader": "lobophytum",
		"ranges": [[0.42, 0.0], [0.17, 0.42], [0.0, 0.17]],
		"tones": LeatherLook.LOBOPHYTUM,
	},
	{
		"shader": "sinularia",
		"ranges": [[0.36, 0.0], [0.14, 0.36], [0.0, 0.14]],
		"tones": LeatherLook.SINULARIA,
	},
	{
		"shader": "tree_sinularia",
		"ranges": [[0.38, 0.0], [0.15, 0.38], [0.0, 0.15]],
		"tones": LeatherLook.TREE_SINULARIA,
	},
]
# A toadstool takes about half an hour to come out all the way; here it does so 15 times as fast (s)
const LEATHER_OUT_S := 40.0
# The other polyps that hide: how long it takes them to come out and to draw in, and time between two looks (s)
const OUT_S := 6.0
const IN_S := 1.5
const LOOK_EVERY_S := 0.1
var _materials: Array[ShaderMaterial] = []
var _polyps: Array = []
# What is drawn of the heads by seed: a node with all of it, its parts, and the species
var _drawn: Dictionary = {}
# Planes between polyps that touch, by seed
var _walls: Dictionary = {}
# How far the polyps of a head are out, for those that hide, and when to ask again
var _reach: Dictionary = {}
var _reach_wait := 0.0
var _clocks := PackedFloat32Array()
var _sway_clock := 0.0

func _init(controller: ReefController) -> void:
	super(controller)
	name = "MatCorals"
	for kind: Dictionary in LOOKS:
		_materials.append(Shaders.material(kind["shader"]))
	_clocks.resize(LOOKS.size())
	_polyps = ReefController.build_mat_coral_polyps()

func build() -> void:
	keep([])

## The nodes of the head that `d` tells of, first of all the one that holds the others. Any thread may call this.
func make(d: Dictionary) -> Array:
	var kind: Dictionary = LOOKS[d["species"]]
	var nodes: Array[GeometryInstance3D] = []
	var stalk := MeshInstance3D.new()
	stalk.mesh = CoralKit.mesh(d["mesh"][0])
	nodes.append(stalk)
	var details: Array = _polyps[d["species"]]
	for detail in details.size():
		var polyps := MultiMeshInstance3D.new()
		polyps.multimesh = CoralKit.crowd(details[detail], d["places"])
		polyps.visibility_range_begin = kind["ranges"][detail][0]
		polyps.visibility_range_end = kind["ranges"][detail][1]
		# The stalk and its crown cast the shadow
		polyps.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		nodes.append(polyps)
	if kind.get("shades", false):
		var shape := MultiMeshInstance3D.new()
		shape.multimesh = (nodes[1] as MultiMeshInstance3D).multimesh
		shape.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
		nodes.append(shape)
	var tones: Array = kind["tones"]
	var head := Node3D.new()
	for node in nodes:
		node.material_override = _materials[d["species"]]
		head.add_child(node)
		# The current bends it in the shader
		node.custom_aabb = d["bounds"]
		node.set_instance_shader_parameter("anchor", d["anchor"])
		node.set_instance_shader_parameter("stem", d["stem"])
		var tone: Variant = tones[int(d["form"]) % tones.size()]
		if int(d["species"]) >= CoralPage.LEATHERS:
			LeatherLook.dress(node, tone, d["disc"])
		elif tone is Array:
			MushroomLook.dress(node, tone, d["disc"])
		else:
			node.set_instance_shader_parameter("tone", tone)
		node.set_instance_shader_parameter("morph", float(int(d["form"]) % 8))
		node.set_instance_shader_parameter("health", d["health"])
	return [head, nodes, int(d["species"])]

## Draw a head that was made, in place of the one before.
func put(seed: int, made: Array) -> void:
	if _drawn.has(seed):
		_drawn[seed][0].queue_free()
	_drawn[seed] = made
	for node: GeometryInstance3D in made[1]:
		node.set_instance_shader_parameter("ease", _reach.get(seed, 1.0))
	if _walls.has(seed):
		part(seed, _walls[seed])
	add_child(made[0])

## The polyps of a head keep to their side of these planes.
func part(seed: int, walls: Array) -> void:
	_walls[seed] = walls
	if _drawn.has(seed):
		for node: GeometryInstance3D in _drawn[seed][1]:
			for k in 8:
				node.set_instance_shader_parameter("wall%d" % k, walls[k])

## Only the heads with these seeds are left.
func keep(seeds: Array) -> void:
	for seed: int in _drawn.keys():
		if not seeds.has(seed):
			_drawn[seed][0].queue_free()
			_drawn.erase(seed)
	for seed: int in _walls.keys():
		if not seeds.has(seed):
			_walls.erase(seed)

## Let them beat, sway, and draw their polyps in or out.
func move(delta: float, _runs: bool) -> void:
	if _drawn.is_empty():
		return
	var beats: PackedFloat32Array = _controller.mat_coral_beats()
	_sway_clock += delta
	for k in mini(beats.size(), _clocks.size()):
		_clocks[k] += delta * beats[k] / 60.0
		_materials[k].set_shader_parameter("beat_clock", _clocks[k])
		_materials[k].set_shader_parameter("sway_clock", _sway_clock)
	_move_polyps(delta)

## Polyps that hide do so within seconds and come out again more slowly.
func _move_polyps(delta: float) -> void:
	_reach_wait += delta
	if _reach_wait < LOOK_EVERY_S:
		return
	var now: Dictionary = _controller.mat_coral_reach(_light_now)
	for seed: int in _reach.keys():
		if not now.has(seed):
			_reach.erase(seed)
	for seed: int in now:
		if not _drawn.has(seed):
			continue
		var goal: float = now[seed]
		var was: float = _reach.get(seed, goal)
		var out_s := LEATHER_OUT_S if _drawn[seed][2] >= CoralPage.LEATHERS else OUT_S
		var is_at := lerpf(was, goal, 1.0 - exp(-_reach_wait / (IN_S if goal < was else out_s)))
		_reach[seed] = is_at
		for node: GeometryInstance3D in _drawn[seed][1]:
			node.set_instance_shader_parameter("ease", is_at)
	_reach_wait = 0.0

func light(lm: float) -> void:
	super(lm)
	for mat in _materials:
		mat.set_shader_parameter("light_intensity", lm)
