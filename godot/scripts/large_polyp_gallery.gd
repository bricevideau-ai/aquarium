extends Node3D
## Close-up gallery of the corals on tubes, for judging their polyps without building a tank: the
## colour forms of one species side by side, behind each a polyp that divides. Run the scene directly;
## user args:
##   --screenshot <png>   save a frame and quit
##   --species <3..14>     Caulastrea, torch, hammer, frogspawn, Goniopora, Lobophyllia, from 13 wall hammer, Favites
##   --one <0..5>         close to one form
##   --height <deg>       lift the camera
##   --near <0.3..1>      move it closer
##   --light <0.14..1>    night to day: how far they are out
##   --plump <0..1>       how well they feel
##   --current <m/s>      still water has none
##   --blue               lamps that make them glow

var _shot := ""
var _frame := 0

func _ready() -> void:
	var species := 3
	var one := -1
	var height := 55.0
	var near := 1.0
	var lit := 1.0
	var plump := 1.0
	var current := 0.05
	var blue := false
	var args := OS.get_cmdline_user_args()
	for i in args.size():
		match args[i]:
			"--screenshot":
				_shot = args[i + 1]
			"--species":
				species = int(args[i + 1])
			"--one":
				one = int(args[i + 1])
			"--near":
				near = float(args[i + 1])
			"--height":
				height = float(args[i + 1])
			"--light":
				lit = float(args[i + 1])
			"--plump":
				plump = float(args[i + 1])
			"--current":
				current = float(args[i + 1])
			"--blue":
				blue = true

	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.03, 0.07, 0.12)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.20, 0.30, 0.95) if blue else Color(0.55, 0.65, 0.75)
	env.ambient_light_energy = 0.15 if blue else 0.55
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.ssao_enabled = true
	env.ssao_radius = 0.004
	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-60, 35, 0)
	sun.light_energy = 1.0 if blue else 1.6
	sun.light_color = Color(0.15, 0.22, 1.0) if blue else Color.WHITE
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 0.8
	sun.shadow_bias = 0.002
	sun.shadow_normal_bias = 0.2
	add_child(sun)
	if blue:
		RenderingServer.global_shader_parameter_set("fluor_excitation", 1.0)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(1.6, 1.6)
	ground.mesh = plane
	var stone := StandardMaterial3D.new()
	stone.albedo_color = Color(0.30, 0.25, 0.27)
	stone.roughness = 0.95
	ground.material_override = stone
	add_child(ground)

	var kind: Dictionary = StonyCoralView.LOOKS[species]
	if kind.has("flowers"):
		_domes(species, one, height, near, lit, plump)
		return
	var full: float = kind["full"] * 0.001
	var short: bool = kind["large"] != 1
	var apart := 4.0 * full if short else 7.0 * full
	var tall := 0.05
	var count: int = kind["forms"].size()
	for k in count:
		var mat := LargePolypLook.material(kind, k)
		mat.set_shader_parameter("drift", Vector3(current, 0.0, 0.3 * current))
		for row in 2:
			var at := Vector3((k - 0.5 * (count - 1)) * apart, tall, (0.5 - row) * apart)
			var random := fposmod(0.37 * k + 0.61 * row + 0.2, 1.0)
			var turn := Basis(Vector3.UP, 0.6 * k + 0.5).scaled(Vector3.ONE * 0.001)
			var seat := Vector4(random, 0.0 if row == 0 else kind["full"] * (0.5 + 0.25 * (k % 4)), kind["full"] * (1.0 if row == 0 else 0.9), 1.0)
			var nodes := LargePolypLook.nodes(species, kind, mat, Transform3D(turn, at), seat)
			for node in nodes:
				add_child(node)
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("tube", Vector4(0.0, 0.0, 0.9 * seat.z, seat.y))
			LargePolypLook.open(nodes, kind, plump, lit)
			var tube := MeshInstance3D.new()
			var rod := CylinderMesh.new()
			rod.top_radius = full * 0.98
			rod.bottom_radius = full * 0.7
			rod.height = tall
			tube.mesh = rod
			tube.position = at - Vector3(0, 0.5 * tall + 0.4 * full, 0)
			tube.material_override = stone
			add_child(tube)

	var cam := Camera3D.new()
	cam.fov = 28
	cam.near = 0.005
	add_child(cam)
	var target := Vector3(0, tall, 0)
	var away := 9.0 * apart
	if one >= 0:
		target = Vector3((one - 0.5 * (count - 1)) * apart, tall, 0.0 if short else 0.5 * apart)
		away = 5.0 * apart if short else 3.6 * apart
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(height))
	cam.look_at_from_position(target + dir * away * near, target)

func _process(_delta: float) -> void:
	_frame += 1
	if _shot != "" and _frame == 5:
		get_viewport().get_texture().get_image().save_png(_shot)
		get_tree().quit()

## Goniopora and Favites: a dome of each colour form, those behind smaller ones.
func _domes(species: int, one: int, height: float, near: float, lit: float, plump: float) -> void:
	var kind: Dictionary = StonyCoralView.LOOKS[species]
	var look: Variant = StonyCoralView.dome_look(kind)
	var count: int = kind["forms"].size()
	for k in count:
		var mat: ShaderMaterial = look.material(kind, k)
		for row in 2:
			var at := Vector3((k - 0.5 * (count - 1)) * 0.17, 0.0, 0.17 * (0.5 - row))
			var d := ReefController.build_dome_sample(species, 0.038 if row == 0 else 0.022, 10 * k + row)
			for node: GeometryInstance3D in look.nodes(d, mat):
				add_child(node)
				node.position = at
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("ease", look.open(plump, lit))
	RenderingServer.global_shader_parameter_set("water_motion_on", 0.0)
	var cam := Camera3D.new()
	cam.fov = 28
	cam.near = 0.005
	add_child(cam)
	var target := Vector3(0, 0.03, 0) if one < 0 else Vector3((one - 0.5 * (count - 1)) * 0.17, 0.035, 0.085)
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(height))
	cam.look_at_from_position(target + dir * (1.35 if one < 0 else 0.42) * near, target)
