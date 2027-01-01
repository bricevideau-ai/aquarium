class_name StonyCoralView
extends TankView
## The stony corals in the tank.

# Stony corals: per colony a skin and its polyps, finer the nearer they are (m from the camera)
const POLYP_RANGES: Array = [[0.85, 1.7], [0.28, 0.85], [0.12, 0.28], [0.0, 0.12]]
# The polyps hide most of the skin, so its mesh may be this much coarser
const SKIN_BIAS: float = 0.3
# In the order of reef_core::coral::StonySpecies. `forms`, one for each colony: skin, polyp and
# tentacle tip in white light, then green and cyan fluorescent protein; `glow`: fluorescence of the
# skin between the polyps
const LOOKS: Array = [
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.79, 0.36, 0.58), Color(0.44, 0.66, 0.36), Color(0.80, 0.95, 0.76), Vector2(1.0, 0.9)],
			[Color(0.56, 0.38, 0.76), Color(0.60, 0.52, 0.74), Color(0.86, 0.90, 0.98), Vector2(0.45, 1.3)],
			[Color(0.76, 0.60, 0.42), Color(0.50, 0.38, 0.22), Color(0.92, 0.88, 0.76), Vector2(0.35, 0.5)],
			[Color(0.52, 0.68, 0.34), Color(0.38, 0.62, 0.30), Color(0.84, 0.95, 0.72), Vector2(1.5, 0.6)],
			# From here on after branching corals of A. Minnella's reef: slate blue, green, deep purple,
			# cream and mint, yellow-green
			[Color(0.40, 0.49, 0.62), Color(0.34, 0.42, 0.50), Color(0.78, 0.86, 0.94), Vector2(0.1, 1.0)],
			[Color(0.22, 0.60, 0.32), Color(0.18, 0.50, 0.26), Color(0.66, 0.94, 0.66), Vector2(1.9, 0.5)],
			[Color(0.33, 0.21, 0.52), Color(0.30, 0.24, 0.46), Color(0.78, 0.70, 0.92), Vector2(0.0, 0.7)],
			[Color(0.60, 0.64, 0.45), Color(0.42, 0.58, 0.40), Color(0.88, 0.96, 0.82), Vector2(0.9, 0.9)],
			[Color(0.62, 0.72, 0.14), Color(0.46, 0.62, 0.12), Color(0.90, 0.96, 0.50), Vector2(2.2, 0.1)],
		],
	},
	{
		"glow": Vector3(0.0, 0.10, 0.14),
		"forms": [
			[Color(0.84, 0.44, 0.60), Color(0.62, 0.36, 0.38), Color(0.96, 0.86, 0.86), Vector2(0.0, 1.0)],
			[Color(0.72, 0.76, 0.42), Color(0.46, 0.46, 0.20), Color(0.94, 0.95, 0.76), Vector2(0.0, 1.0)],
			[Color(0.80, 0.68, 0.52), Color(0.48, 0.34, 0.20), Color(0.95, 0.90, 0.80), Vector2(0.0, 0.8)],
			[Color(0.50, 0.55, 0.78), Color(0.42, 0.36, 0.40), Color(0.86, 0.90, 0.98), Vector2(0.0, 1.3)],
			# Magenta, lilac
			[Color(0.76, 0.22, 0.46), Color(0.50, 0.20, 0.34), Color(0.95, 0.70, 0.84), Vector2(0.0, 0.8)],
			[Color(0.60, 0.40, 0.64), Color(0.44, 0.32, 0.46), Color(0.90, 0.82, 0.95), Vector2(0.0, 1.0)],
		],
	},
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.80, 0.28, 0.12), Color(0.58, 0.22, 0.12), Color(0.94, 0.74, 0.56), Vector2(0.15, 0.2)],
			[Color(0.34, 0.58, 0.28), Color(0.24, 0.42, 0.20), Color(0.72, 0.90, 0.60), Vector2(1.2, 0.2)],
			[Color(0.52, 0.34, 0.60), Color(0.36, 0.42, 0.52), Color(0.80, 0.82, 0.96), Vector2(0.2, 0.7)],
			[Color(0.60, 0.42, 0.26), Color(0.40, 0.28, 0.16), Color(0.88, 0.80, 0.66), Vector2(0.4, 0.2)],
			# Pink
			[Color(0.84, 0.42, 0.54), Color(0.62, 0.30, 0.40), Color(0.96, 0.80, 0.84), Vector2(0.0, 0.3)],
		],
	},
	LargePolypLook.CAULASTREA,
	LargePolypLook.TORCH,
	LargePolypLook.HAMMER,
	LargePolypLook.FROGSPAWN,
	GonioporaLook.LOOK,
	LargePolypLook.LOBOPHYLLIA,
	# Acropora: staghorn, tenuis, table, humilis. The fifth entry is the colour of the growing ends and of
	# the rims of the tubes, with how much of it
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.36, 0.44, 0.30), Color(0.52, 0.66, 0.30), Color(0.80, 0.90, 0.80), Vector2(0.7, 0.9), Color(0.50, 0.56, 0.86, 0.85)],
			[Color(0.30, 0.52, 0.22), Color(0.46, 0.68, 0.26), Color(0.80, 0.95, 0.70), Vector2(1.6, 0.6), Color(0.72, 0.88, 0.52, 0.7)],
			[Color(0.50, 0.36, 0.20), Color(0.42, 0.30, 0.16), Color(0.86, 0.80, 0.66), Vector2(0.3, 0.3), Color(0.84, 0.82, 0.76, 0.9)],
			[Color(0.24, 0.32, 0.62), Color(0.36, 0.42, 0.50), Color(0.80, 0.86, 0.96), Vector2(0.2, 1.2), Color(0.62, 0.66, 0.92, 0.8)],
			# Lime with yellow ends (Minnella's reef)
			[Color(0.66, 0.76, 0.14), Color(0.74, 0.80, 0.20), Color(0.94, 0.98, 0.56), Vector2(1.8, 0.2), Color(0.94, 0.98, 0.40, 0.9)],
		],
	},
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.62, 0.42, 0.62), Color(0.50, 0.40, 0.44), Color(0.84, 0.88, 0.76), Vector2(0.4, 0.6), Color(0.70, 0.84, 0.46, 0.8)],
			[Color(0.26, 0.38, 0.66), Color(0.40, 0.56, 0.40), Color(0.80, 0.90, 0.90), Vector2(0.5, 1.2), Color(0.74, 0.82, 0.92, 0.7)],
			[Color(0.44, 0.56, 0.24), Color(0.46, 0.60, 0.26), Color(0.84, 0.90, 0.66), Vector2(1.4, 0.4), Color(0.56, 0.50, 0.82, 0.8)],
			[Color(0.76, 0.56, 0.44), Color(0.54, 0.44, 0.24), Color(0.90, 0.86, 0.72), Vector2(0.4, 0.4), Color(0.94, 0.84, 0.66, 0.7)],
			# Olive with mint to cream ends (Minnella's reef)
			[Color(0.56, 0.60, 0.40), Color(0.66, 0.78, 0.58), Color(0.90, 0.96, 0.84), Vector2(0.9, 0.5), Color(0.94, 0.98, 0.84, 0.95)],
			# Lime with yellow ends (Minnella's reef)
			[Color(0.62, 0.72, 0.14), Color(0.70, 0.78, 0.20), Color(0.94, 0.98, 0.56), Vector2(1.8, 0.2), Color(0.94, 0.98, 0.40, 0.9)],
		],
	},
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.52, 0.66, 0.50), Color(0.40, 0.60, 0.42), Color(0.82, 0.92, 0.80), Vector2(1.0, 0.7), Color(0.84, 0.90, 0.76, 0.85)],
			[Color(0.52, 0.40, 0.24), Color(0.40, 0.30, 0.16), Color(0.86, 0.80, 0.66), Vector2(0.3, 0.3), Color(0.86, 0.80, 0.66, 0.8)],
			[Color(0.46, 0.34, 0.56), Color(0.42, 0.40, 0.46), Color(0.84, 0.84, 0.94), Vector2(0.3, 0.8), Color(0.74, 0.66, 0.90, 0.8)],
			[Color(0.34, 0.46, 0.60), Color(0.36, 0.48, 0.46), Color(0.80, 0.90, 0.95), Vector2(0.4, 1.2), Color(0.70, 0.84, 0.92, 0.8)],
		],
	},
	{
		"glow": Vector3.ZERO,
		"forms": [
			[Color(0.34, 0.22, 0.50), Color(0.44, 0.36, 0.50), Color(0.80, 0.80, 0.92), Vector2(0.2, 0.8), Color(0.66, 0.62, 0.86, 0.8)],
			[Color(0.36, 0.46, 0.58), Color(0.40, 0.48, 0.44), Color(0.82, 0.88, 0.92), Vector2(0.4, 1.0), Color(0.76, 0.84, 0.90, 0.8)],
			[Color(0.34, 0.54, 0.38), Color(0.38, 0.62, 0.36), Color(0.80, 0.94, 0.76), Vector2(1.2, 0.6), Color(0.74, 0.88, 0.72, 0.8)],
			[Color(0.54, 0.40, 0.26), Color(0.42, 0.32, 0.18), Color(0.88, 0.80, 0.66), Vector2(0.3, 0.3), Color(0.58, 0.60, 0.88, 0.8)],
		],
	},
	LargePolypLook.WALL_HAMMER,
	BrainLook.LOOK,
]
# Polyps draw in for the spines of an urchin, and come out again more slowly (s, assumed)
const IN_S := 1.5
const OUT_S := 60.0
const LOOK_EVERY_S := 0.1
# What is drawn of each coral, by seed: a node with its skeleton and small polyps ("node"), their materials ("mats"), its
# dome ("dome", the nodes), its large polyps ("large", each the nodes) in a node of their own ("crown"), the materials that
# sway ("swaying"), the entry in LOOKS ("kind"), how far large polyps are out by day ("expansion") and for the urchins
# around ("calm")
var _corals: Dictionary = {}
# Corals whose large polyps have to be placed: seed, what was told, and how many are done
var _to_place: Array = []
var _calm_wait := 0.0
var _sway_clock := 0.0

func _init(controller: ReefController) -> void:
	super(controller)
	name = "Corals"

func build() -> void:
	keep([], {})

## Before `make`.
func learn(d: Dictionary) -> void:
	CoralKit.learn(d)
	if d.has("heads"):
		LargePolypLook.learn(d["species"])

## The nodes of the coral that `d` tells of, first of all the one that holds the others. Any thread may call this.
func make(d: Dictionary) -> Array:
	var kind: Dictionary = LOOKS[d["species"]]
	var dome: bool = kind.has("flowers") and (d.has("blocks") or d.has("flesh"))
	# The flesh of a dome bends, so only the others may have coarser versions
	CoralKit.open(d, TankFrame.is_wide() and not dome)
	var node := Node3D.new()
	var coral := {
		"node": node, "mats": [], "swaying": [], "large": [], "dome": [], "kind": kind,
		"expansion": d["expansion"], "calm": PackedFloat32Array(),
	}
	if dome:
		_add_dome(coral, d)
	else:
		_add_branches(coral, d)
	return [node, coral, d]

## Draw a coral that was made, in place of the one before. Its large polyps follow one by one, see `go_on`.
func put(seed: int, made: Array) -> void:
	var coral: Dictionary = made[1]
	var d: Dictionary = made[2]
	if d.has("heads"):
		if _corals.has(seed):
			for key: String in ["crown", "large", "calm", "swaying"]:
				coral[key] = _corals[seed][key]
		else:
			coral["crown"] = Node3D.new()
			coral["swaying"] = [LargePolypLook.material(coral["kind"], int(d["form"]))]
			add_child(coral["crown"])
		_to_place = _to_place.filter(func(one: Array) -> bool: return one[0] != seed)
		_to_place.append([seed, d, 0])
	if _corals.has(seed):
		_take_away(seed, not d.has("heads"))
	_corals[seed] = coral
	for mat: ShaderMaterial in coral["swaying"]:
		mat.set_shader_parameter("sway_clock", _sway_clock)
	_light_coral(coral)
	add_child(coral["node"])

## Place one of the large polyps that wait for it, and say whether there was one.
func go_on() -> bool:
	if _to_place.is_empty():
		return false
	var next: Array = _to_place[0]
	var k: int = next[2]
	var d: Dictionary = next[1]
	var heads: Array = d["heads"]
	var coral: Dictionary = _corals[next[0]]
	var large: Array = coral["large"]
	if k < heads.size():
		_place_large(coral, d, k)
		next[2] += 1
	elif large.size() > heads.size():
		for node: Node in large.pop_back():
			node.queue_free()
	else:
		_to_place.pop_front()
	return true

func is_placing() -> bool:
	return not _to_place.is_empty()

## Only the corals with these seeds are left. `health`: symbionts and expansion of each.
func keep(seeds: Array, health: Dictionary) -> void:
	for seed: int in _corals.keys():
		if not seeds.has(seed):
			_take_away(seed)
			continue
		var coral: Dictionary = _corals[seed]
		for mat: ShaderMaterial in coral["mats"]:
			mat.set_shader_parameter("symbionts", health[seed].x)
		if not is_equal_approx(coral["expansion"], health[seed].y):
			coral["expansion"] = health[seed].y
			_light_coral(coral)
			for k in coral["large"].size():
				_open_large(coral, k)

func _take_away(seed: int, all := true) -> void:
	var coral: Dictionary = _corals[seed]
	_corals.erase(seed)
	coral["node"].queue_free()
	if all and coral.has("crown"):
		coral["crown"].queue_free()
		_to_place = _to_place.filter(func(one: Array) -> bool: return one[0] != seed)

func _add_branches(coral: Dictionary, d: Dictionary) -> void:
	var kind: Dictionary = coral["kind"]
	for polyp: bool in [false, true]:
		var mat := Shaders.material("coral")
		mat.set_shader_parameter("is_polyp", polyp)
		mat.set_shader_parameter("anchor", d["anchor"])
		if kind.has("large"):
			mat.set_shader_parameter("bare", true)
		elif kind.has("glow"):
			paint(mat, kind, kind["forms"][int(d["form"]) % kind["forms"].size()])
		mat.set_shader_parameter("symbionts", d["symbionts"])
		mat.set_shader_parameter("alive", d["alive"])
		coral["mats"].append(mat)
		if not polyp:
			var skin := MeshInstance3D.new()
			skin.mesh = d["mesh"]
			skin.material_override = mat
			skin.lod_bias = SKIN_BIAS
			coral["node"].add_child(skin)
			shade_coarser(skin)
			continue
		for block: Array in d.get("polyps", []):
			for detail in block.size():
				var heads := MultiMeshInstance3D.new()
				heads.multimesh = block[detail]
				heads.material_override = mat
				heads.visibility_range_begin = POLYP_RANGES[detail][0]
				heads.visibility_range_end = POLYP_RANGES[detail][1]
				# The skin casts the shadow
				heads.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				coral["node"].add_child(heads)

## Colours of a small-polyped coral in colour form `form`.
static func paint(mat: ShaderMaterial, kind: Dictionary, form: Array) -> void:
	mat.set_shader_parameter("skin_color", form[0])
	mat.set_shader_parameter("polyp_color", form[1])
	mat.set_shader_parameter("point_color", form[2])
	mat.set_shader_parameter("proteins", form[3])
	mat.set_shader_parameter("skin_glow", kind["glow"])
	if form.size() > 4:
		mat.set_shader_parameter("tip_color", form[4])

func _place_large(coral: Dictionary, d: Dictionary, k: int) -> void:
	var head: Dictionary = d["heads"][k]
	var kind: Dictionary = coral["kind"]
	var large: Array = coral["large"]
	if k < large.size():
		LargePolypLook.place(large[k], kind, head["at"], head["seat"])
	else:
		large.append(LargePolypLook.nodes(d["species"], kind, coral["swaying"][0], head["at"], head["seat"]))
		for node: Node in large[k]:
			coral["crown"].add_child(node)
	for node: GeometryInstance3D in large[k]:
		node.set_instance_shader_parameter("anchor", d["anchor"])
		node.set_instance_shader_parameter("tube", head["foot"])
		for j in 8:
			node.set_instance_shader_parameter("wall%d" % j, head["walls"][j])
		node.set_instance_shader_parameter("health", Vector2(d["symbionts"], 1.0))
	_open_large(coral, k)

func _open_large(coral: Dictionary, k: int) -> void:
	var calm: PackedFloat32Array = coral["calm"]
	LargePolypLook.open(coral["large"][k], coral["kind"], coral["expansion"], _light_now, calm[k] if k < calm.size() else 1.0)

## The script that draws the domes of `kind`.
static func dome_look(kind: Dictionary) -> Variant:
	return BrainLook if kind.get("look") == "brain" else GonioporaLook

func _add_dome(coral: Dictionary, d: Dictionary) -> void:
	var look: Variant = dome_look(coral["kind"])
	var mat: ShaderMaterial = look.material(coral["kind"], int(d["form"]))
	coral["swaying"].append(mat)
	coral["dome"] = look.nodes(d, mat)
	for node: GeometryInstance3D in coral["dome"]:
		node.set_instance_shader_parameter("anchor", d["anchor"])
		node.set_instance_shader_parameter("health", Vector2(d["symbionts"], 1.0))
		coral["node"].add_child(node)

## Let the long tentacles follow the water.
func move(delta: float, _runs: bool) -> void:
	_sway_clock += delta
	for coral: Dictionary in _corals.values():
		for mat: ShaderMaterial in coral["swaying"]:
			mat.set_shader_parameter("sway_clock", _sway_clock)
	_draw_in(delta)

## Draw in the polyps that an urchin comes too close to.
func _draw_in(delta: float) -> void:
	_calm_wait += delta
	if _calm_wait < LOOK_EVERY_S:
		return
	var all := _controller.large_polyp_calm()
	for seed: int in all:
		var goals: PackedFloat32Array = all[seed]
		if not _corals.has(seed) or goals.size() != _corals[seed]["large"].size():
			# The coral has changed and is not drawn again yet
			continue
		var coral: Dictionary = _corals[seed]
		if coral["calm"].size() != goals.size():
			coral["calm"] = goals
			for k in goals.size():
				_open_large(coral, k)
			continue
		for k in goals.size():
			var was: float = coral["calm"][k]
			if absf(goals[k] - was) < 0.002:
				continue
			var is_at := lerpf(was, goals[k], 1.0 - exp(-_calm_wait / (IN_S if goals[k] < was else OUT_S)))
			coral["calm"][k] = is_at
			LargePolypLook.open(coral["large"][k], coral["kind"], coral["expansion"], _light_now, is_at)
	_calm_wait = 0.0

func light(lm: float) -> void:
	super(lm)
	for coral: Dictionary in _corals.values():
		_light_coral(coral)
		for k in coral["large"].size():
			_open_large(coral, k)

## Polyps open wide at night and draw in by day.
func _light_coral(coral: Dictionary) -> void:
	for mat: ShaderMaterial in coral["mats"]:
		mat.set_shader_parameter("light_intensity", _light_now)
		mat.set_shader_parameter("extended", lerpf(1.0, 0.40, ReefLight.day(_light_now)))
	for mat: ShaderMaterial in coral["swaying"]:
		mat.set_shader_parameter("light_intensity", _light_now)
	if not coral["dome"].is_empty():
		var out_by: float = dome_look(coral["kind"]).open(coral["expansion"], _light_now)
		for node: GeometryInstance3D in coral["dome"]:
			node.set_instance_shader_parameter("ease", out_by)
