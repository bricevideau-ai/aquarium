extends Node3D
## Close-up gallery of the Acropora, for judging them without building a tank: a row for each species
## (staghorn, tenuis, table, humilis) with its four colour forms at growing sizes. Run the scene directly;
## user args:
##   --screenshot <png>   save a frame and quit
##   --view <0..4>        0 = all, 1..4 = one species
##   --one <0..3>         close to one of the species in view
##   --near <factor>      go closer
##   --height <deg>       lift the camera

# Number in reef_core::coral::StonySpecies, and sizes (m)
const SPECIES: Array = [
	[9, [0.07, 0.10, 0.13, 0.16]],
	[10, [0.05, 0.07, 0.09, 0.11]],
	[11, [0.07, 0.10, 0.13, 0.16]],
	[12, [0.05, 0.065, 0.08, 0.10]],
]
const APART := 0.300
const DEEP := 0.260

var _shot := ""
var _frame := 0

func _ready() -> void:
	var view := 0
	var one := -1
	var height := 24.0
	var near := 1.0
	var args := OS.get_cmdline_user_args()
	for i in args.size():
		match args[i]:
			"--screenshot":
				_shot = args[i + 1]
			"--view":
				view = int(args[i + 1])
			"--one":
				one = int(args[i + 1])
			"--height":
				height = float(args[i + 1])
			"--near":
				near = float(args[i + 1])

	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.03, 0.07, 0.12)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.70, 0.72, 0.75)
	env.ambient_light_energy = 0.55
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.ssao_enabled = true
	env.ssao_radius = 0.004
	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-60, 35, 0)
	sun.light_energy = 1.6
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 1.5
	sun.shadow_bias = 0.002
	sun.shadow_normal_bias = 0.2
	add_child(sun)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(2.0, 2.0)
	ground.mesh = plane
	var stone := StandardMaterial3D.new()
	stone.albedo_color = Color(0.30, 0.25, 0.27)
	stone.roughness = 0.95
	ground.material_override = stone
	add_child(ground)

	for row in SPECIES.size():
		if view > 0 and row != view - 1:
			continue
		for k in 4:
			if one >= 0 and k != one:
				continue
			var d: Dictionary = ReefController.build_stony_sample(SPECIES[row][0], SPECIES[row][1][k], 11 + 7 * k + 31 * row)
			var kind: Dictionary = StonyCoralView.LOOKS[SPECIES[row][0]]
			var here := Node3D.new()
			here.position = _place(row, k) - d["anchor"]
			add_child(here)
			for polyp: bool in [false, true]:
				var mat := ShaderMaterial.new()
				mat.shader = load("res://shaders/coral.gdshader")
				mat.set_shader_parameter("is_polyp", polyp)
				mat.set_shader_parameter("anchor", _place(row, k))
				StonyCoralView.paint(mat, kind, kind["forms"][k])
				if not polyp:
					var skin := MeshInstance3D.new()
					skin.mesh = d["mesh"]
					skin.material_override = mat
					here.add_child(skin)
					continue
				for block: Array in d["polyps"]:
					var heads := MultiMeshInstance3D.new()
					heads.multimesh = block[2 if one >= 0 else 1]
					heads.material_override = mat
					heads.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
					here.add_child(heads)

	var cam := Camera3D.new()
	cam.fov = 28
	cam.near = 0.005
	add_child(cam)
	var target := Vector3(0, 0.03, 0)
	var away := 2.3
	if view > 0:
		target += Vector3(0, 0, _place(view - 1, 0).z)
		away = 1.0
		if one >= 0:
			var size: float = SPECIES[view - 1][1][one]
			target = _place(view - 1, one) + Vector3(0, 0.4 * size, 0)
			away = 4.5 * size
	away /= near
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(height))
	cam.look_at_from_position(target + dir * away, target)

func _place(row: int, k: int) -> Vector3:
	return Vector3((k - 1.5) * APART, 0, (row - 1.5) * DEEP)

func _process(_delta: float) -> void:
	_frame += 1
	if _shot != "" and _frame == 5:
		get_viewport().get_texture().get_image().save_png(_shot)
		get_tree().quit()
