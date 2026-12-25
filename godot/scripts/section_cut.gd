class_name SectionCut
extends Node3D
## Takes one side of the reef away to show the sand and rock inside, with its two fields in the panel.

# Cut through the reef: which side is taken away (index in SIDES) and how deep (0..1)
const SIDES: Array[String] = ["off", "front", "back", "left", "right"]
const TANK_SIZE := Vector3(0.6, 0.4, 0.4)
var _side: OptionButton
var _depth: HSlider
var _depth_label: Label
## The faces of the cut have to be built again
var dirty: bool = false
var _sand := MeshInstance3D.new()
var _rock := MeshInstance3D.new()
var _rock_mat: ShaderMaterial
var _reef_shader: Shader
var _reef_shader_cut: Shader
var _reef_mat: ShaderMaterial
var _haze: FogVolume
var _water_y: float
var _controller: ReefController

## `below`: field of the panel to put these under.
func _init(controller: ReefController, below: Control, reef_mat: ShaderMaterial, bed_mat: ShaderMaterial, haze: FogVolume) -> void:
	_controller = controller
	_reef_mat = reef_mat
	_reef_shader = reef_mat.shader
	_reef_shader_cut = Shader.new()
	_reef_shader_cut.code = _reef_shader.code.replace(
		"shader_type spatial;", "shader_type spatial;\n#define SECTION_CUT")
	_haze = haze
	_water_y = haze.size.y
	_rock_mat = ShaderMaterial.new()
	_rock_mat.shader = load("res://shaders/section_rock.gdshader")
	_sand.name = "SectionSand"
	_sand.material_override = bed_mat
	_rock.name = "SectionRock"
	_rock.material_override = _rock_mat
	for m: MeshInstance3D in [_sand, _rock]:
		m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(m)
	_add_fields(below)

func _add_fields(below: Control) -> void:
	var tip := "Takes away one side of the reef to show the sand and rock inside.\nPick a sand view above to see its concentrations on the cut."
	_side = OptionButton.new()
	_side.tooltip_text = tip
	for t: String in ["Off", "From the Front", "From the Back", "From the Left", "From the Right"]:
		_side.add_item("Cut Through Reef: " + t)
	var row := HBoxContainer.new()
	row.tooltip_text = tip
	var lbl := Label.new()
	lbl.text = "Cut depth:"
	row.add_child(lbl)
	_depth = HSlider.new()
	_depth.min_value = 2.0
	_depth.max_value = 98.0
	_depth.step = 0.5
	_depth.value = 50.0
	_depth.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_depth.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_depth)
	_depth_label = Label.new()
	_depth_label.custom_minimum_size.x = 64.0
	_depth_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(_depth_label)
	below.add_sibling(_side)
	_side.add_sibling(row)
	_side.item_selected.connect(func(_i): _change())
	_depth.value_changed.connect(func(_v): _change())
	apply()

func active() -> bool:
	return _side.selected > 0

## Cut from `side` (a name in SIDES), `depth` from 0 to 1.
func set_cut(side: String, depth: float) -> void:
	if side not in SIDES:
		return
	if depth >= 0.0:
		_depth.set_value_no_signal(depth * 100.0)
	_side.select(SIDES.find(side))
	apply()

## Where the cut is: along_x (constant z) or not (constant x), position (m), side taken away.
func plane() -> Dictionary:
	var side := _side.selected
	var along_x := side <= 2
	var length := TANK_SIZE.z if along_x else TANK_SIZE.x
	var depth := length * _depth.value / 100.0
	# Front is +z, right is +x
	var from_far := side == 1 or side == 4
	return {
		"along_x": along_x,
		"depth": depth,
		"pos": length - depth if from_far else depth,
		"sign": 1.0 if from_far else -1.0,
	}

func _change() -> void:
	apply()
	# Rebuilt at most once a frame while the slider is dragged
	dirty = true

## Tell the shaders which part of the tank to leave out.
func apply() -> void:
	var on := _side.selected > 0
	var p := plane()
	var n := Vector3.ZERO
	if on:
		n = (Vector3.BACK if p["along_x"] else Vector3.RIGHT) * float(p["sign"])
	RenderingServer.global_shader_parameter_set(
		"section_plane", Vector4(n.x, n.y, n.z, float(p["pos"]) * float(p["sign"]) if on else 1.0))
	_reef_mat.shader = _reef_shader_cut if on else _reef_shader
	_sand.visible = on
	_rock.visible = on
	_depth.editable = on
	_depth_label.text = "%.1f cm" % (float(p["depth"]) * 100.0) if on else "-"
	# The water haze stops at the cut too
	var lo := Vector3(0.002, 0.0, 0.002)
	var hi := Vector3(TANK_SIZE.x - 0.002, _water_y, TANK_SIZE.z - 0.002)
	if on:
		var axis := 2 if p["along_x"] else 0
		if float(p["sign"]) > 0.0:
			hi[axis] = p["pos"]
		else:
			lo[axis] = p["pos"]
	_haze.size = hi - lo
	_haze.position = (lo + hi) * 0.5

## The faces of the cut, showing sand view `bed_mode`.
func refresh(bed_mode: int) -> void:
	dirty = false
	if _side.selected == 0:
		_sand.mesh = null
		_rock.mesh = null
		return
	var p := plane()
	_sand.mesh = _controller.build_section_sand_mesh(
		bed_mode, p["along_x"], p["pos"], p["sign"])
	_rock.mesh = _controller.build_section_rock_mesh(p["along_x"], p["pos"], p["sign"])

func light(lm: float) -> void:
	_rock_mat.set_shader_parameter("light_intensity", lm)
