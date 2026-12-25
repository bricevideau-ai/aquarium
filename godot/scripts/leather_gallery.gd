extends Node3D
## Close-up gallery of the leather corals, for judging them without building a tank: a row for each
## species (Sarcophyton, Lobophytum, both Sinularia) with its strains and sizes. Run the scene directly;
## user args:
##   --screenshot <png>   save a frame and quit
##   --view <0..4>        0 = all, 1..4 = one species
##   --one <0..3>         close to one strain of the species in view
##   --height <deg>       lift the camera
##   --ease <0..1>        how far they are open

const SPECIES: Array = [
	[6, "sarcophyton", LeatherLook.SARCOPHYTON, [0.075, 0.110, 0.055, 0.150]],
	[7, "lobophytum", LeatherLook.LOBOPHYTUM, [0.075, 0.100, 0.060, 0.120]],
	[8, "sinularia", LeatherLook.SINULARIA, [0.075, 0.100, 0.055, 0.110]],
	[9, "tree_sinularia", LeatherLook.TREE_SINULARIA, [0.090, 0.110, 0.055, 0.130]],
]
const APART := 0.170
const DEEP := 0.200

var _shot := ""
var _frame := 0

func _ready() -> void:
	var view := 0
	var one := -1
	var height := 24.0
	var ease_by := 1.0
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
			"--ease":
				ease_by = float(args[i + 1])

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
	sun.directional_shadow_max_distance = 0.6
	sun.shadow_bias = 0.002
	sun.shadow_normal_bias = 0.2
	add_child(sun)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(1.2, 1.2)
	ground.mesh = plane
	var stone := StandardMaterial3D.new()
	stone.albedo_color = Color(0.30, 0.25, 0.27)
	stone.roughness = 0.95
	ground.material_override = stone
	add_child(ground)

	for row in SPECIES.size():
		if view > 0 and row != view - 1:
			continue
		var mat := ShaderMaterial.new()
		mat.shader = load("res://shaders/%s.gdshader" % SPECIES[row][1])
		for k in SPECIES[row][2].size():
			var at := _place(row, k)
			var wide: float = SPECIES[row][3][k]
			var d: Dictionary = ReefController.build_leather_sample(SPECIES[row][0], at, wide, 11 + 7 * k + 31 * row)
			var skin := MeshInstance3D.new()
			skin.mesh = d["mesh"]
			var polyps := MultiMeshInstance3D.new()
			polyps.multimesh = d["polyps"]
			for node: GeometryInstance3D in [skin, polyps]:
				node.material_override = mat
				node.custom_aabb = AABB(at - Vector3.ONE * 0.16, Vector3.ONE * 0.32)
				add_child(node)
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("stem", d["stem"])
				node.set_instance_shader_parameter("ease", ease_by)
				LeatherLook.dress(node, SPECIES[row][2][k], 0.5 * wide)

	var cam := Camera3D.new()
	cam.fov = 28
	cam.near = 0.005
	add_child(cam)
	var target := Vector3(0, 0.03, 0)
	var away := 1.7
	if view > 0:
		target += Vector3(0, 0, _place(view - 1, 0).z)
		away = 0.75
		if one >= 0:
			target = _place(view - 1, one) + Vector3(0, 0.035, 0)
			away = 2.6 * SPECIES[view - 1][3][one]
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(height))
	cam.look_at_from_position(target + dir * away, target)

func _place(row: int, k: int) -> Vector3:
	return Vector3((k - 1.5) * APART, 0, (row - 1.5) * DEEP)

func _process(_delta: float) -> void:
	_frame += 1
	if _shot != "" and _frame == 5:
		get_viewport().get_texture().get_image().save_png(_shot)
		get_tree().quit()
