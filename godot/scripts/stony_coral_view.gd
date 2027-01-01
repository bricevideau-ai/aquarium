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
var _calm := PackedFloat32Array()
var _calm_wait := 0.0
# Large polyps of the corals on tubes: their nodes, species and how far they are out by day
var _large: Array = []
var _large_mats: Array[ShaderMaterial] = []
# The same of the domes: nodes, expansion and the script with their look
var _domes: Array = []
var _sway_clock := 0.0
var _mats: Array[ShaderMaterial] = []
var _revision: int = 0

func _init(controller: ReefController) -> void:
	super(controller)
	name = "Corals"

## Draw all of them again next time, whether they have changed or not.
func build() -> void:
	_revision = -1

## Draw the corals again if they have grown, appeared or gone.
func refresh() -> void:
	var rev := _controller.coral_revision()
	if rev == _revision:
		return
	_revision = rev
	for c in get_children():
		c.queue_free()
	_mats.clear()
	_large.clear()
	_large_mats.clear()
	_domes.clear()
	for d: Dictionary in _controller.build_corals():
		var kind: Dictionary = LOOKS[d["species"]]
		var form: Array = kind["forms"][int(d["form"]) % kind["forms"].size()]
		if kind.has("large"):
			_add_large(d, kind, int(d["form"]))
		if d.has("flowers") or d.has("flesh"):
			_add_dome(d, kind)
			continue
		for polyp: bool in [false, true]:
			var mat := Shaders.material("coral")
			mat.set_shader_parameter("is_polyp", polyp)
			mat.set_shader_parameter("anchor", d["anchor"])
			if kind.has("large"):
				mat.set_shader_parameter("bare", true)
			else:
				paint(mat, kind, form)
			mat.set_shader_parameter("symbionts", d["symbionts"])
			mat.set_shader_parameter("alive", d["alive"])
			_mats.append(mat)
			if not polyp:
				var skin := MeshInstance3D.new()
				skin.mesh = d["mesh"]
				skin.material_override = mat
				skin.lod_bias = SKIN_BIAS
				add_child(skin)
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
					add_child(heads)
	light(_light_now)

## Colours of a small-polyped coral in colour form `form`.
static func paint(mat: ShaderMaterial, kind: Dictionary, form: Array) -> void:
	mat.set_shader_parameter("skin_color", form[0])
	mat.set_shader_parameter("polyp_color", form[1])
	mat.set_shader_parameter("point_color", form[2])
	mat.set_shader_parameter("proteins", form[3])
	mat.set_shader_parameter("skin_glow", kind["glow"])
	if form.size() > 4:
		mat.set_shader_parameter("tip_color", form[4])

func _add_large(d: Dictionary, kind: Dictionary, form: int) -> void:
	var heads: Array = d.get("heads", [])
	if heads.is_empty():
		return
	var mat := LargePolypLook.material(kind, form)
	mat.set_shader_parameter("sway_clock", _sway_clock)
	_large_mats.append(mat)
	for head: Dictionary in heads:
		var nodes := LargePolypLook.nodes(d["species"], kind, mat, head["at"], head["seat"])
		var walls: Array = head["walls"]
		for node in nodes:
			node.set_instance_shader_parameter("anchor", d["anchor"])
			node.set_instance_shader_parameter("tube", head["foot"])
			for k in 8:
				node.set_instance_shader_parameter("wall%d" % k, walls[k])
			node.set_instance_shader_parameter("health", Vector2(d["symbionts"], 1.0))
			add_child(node)
		_large.append([nodes, kind, d["expansion"]])

## The script that draws the domes of `kind`.
static func dome_look(kind: Dictionary) -> Variant:
	return BrainLook if kind.get("look") == "brain" else GonioporaLook

func _add_dome(d: Dictionary, kind: Dictionary) -> void:
	var look: Variant = dome_look(kind)
	var mat: ShaderMaterial = look.material(kind, int(d["form"]))
	mat.set_shader_parameter("sway_clock", _sway_clock)
	_large_mats.append(mat)
	var nodes: Array = look.nodes(d, mat)
	for node in nodes:
		node.set_instance_shader_parameter("anchor", d["anchor"])
		node.set_instance_shader_parameter("health", Vector2(d["symbionts"], 1.0))
		add_child(node)
	_domes.append([nodes, d["expansion"], look])

## Let the long tentacles follow the water.
func move(delta: float, _runs: bool) -> void:
	_sway_clock += delta
	for mat in _large_mats:
		mat.set_shader_parameter("sway_clock", _sway_clock)
	_draw_in(delta)

## Draw in the polyps that an urchin comes too close to.
func _draw_in(delta: float) -> void:
	_calm_wait += delta
	if _large.is_empty() or _calm_wait < LOOK_EVERY_S:
		return
	var goals := _controller.large_polyp_calm()
	if goals.size() != _large.size():
		# The corals have changed and are not drawn again yet
		return
	if _calm.size() != goals.size():
		_calm = goals.duplicate()
		_calm_wait = 0.0
		light(_light_now)
		return
	for k in goals.size():
		var was := _calm[k]
		if absf(goals[k] - was) < 0.002:
			continue
		_calm[k] = lerpf(was, goals[k], 1.0 - exp(-_calm_wait / (IN_S if goals[k] < was else OUT_S)))
		var head: Array = _large[k]
		LargePolypLook.open(head[0], head[1], head[2], _light_now, _calm[k])
	_calm_wait = 0.0

## Polyps open wide at night and draw in by day.
func light(lm: float) -> void:
	super(lm)
	for mat in _mats:
		mat.set_shader_parameter("light_intensity", lm)
		mat.set_shader_parameter(
			"extended", lerpf(1.0, 0.40, ReefLight.day(lm)))
	for mat in _large_mats:
		mat.set_shader_parameter("light_intensity", lm)
	for k in _large.size():
		var head: Array = _large[k]
		LargePolypLook.open(head[0], head[1], head[2], lm, _calm[k] if k < _calm.size() else 1.0)
	for dome: Array in _domes:
		for node: GeometryInstance3D in dome[0]:
			node.set_instance_shader_parameter("ease", dome[2].open(dome[1], lm))
