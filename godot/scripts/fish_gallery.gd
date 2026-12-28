extends Node3D
## Close-up gallery of the fishes, for judging body, fins and swimming without building a tank.
## Run the scene directly; user args:
##   --screenshot <png>   save a frame and quit
##   --shots <dir>        save a set of views and quit
##   --film <dir> <n>     save n frames, 30 per second, and quit
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --near <m>           distance of the camera
##   --species <n>        number of reef_procgen::fish_rig::Shape (0 = firefish)
##   --night              in the colours it sleeps in
##   --leads              the largest of its group
##   --seed <0..1>        another individual
##   --effort <0..1>      how hard it breathes: 1 when oxygen is about to run out
##   --swim, --folded, --gape   what it does (the camera follows a swimmer)

const LENGTHS: Array[float] = [0.062, 0.11, 0.11, 0.07, 0.085, 0.06, 0.06]
const AT := Vector3(0, 0.05, 0)

var _species := 0
var _length := 0.062
var _night := 0.0
var _leads := 0.0
var _seed := 0.37
var _shot := ""
var _shots := ""
var _film := ""
var _todo := 0
var _frame := 0
var _swim := false
var _folded := false
var _gape := false
var _effort := 0.0
var _angle := 90.0
var _height := 5.0
var _near := 0.17
var _cam: Camera3D
var _body: MeshInstance3D
var _puppet := FishPuppet.new()

const VIEWS: Array = [[90.0, 4.0, 0.17], [90.0, 6.0, 0.065], [35.0, 12.0, 0.15], [180.0, 10.0, 0.13], [120.0, 55.0, 0.17], [-60.0, 5.0, 0.15]]

func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	for i in args.size():
		match args[i]:
			"--screenshot":
				_shot = args[i + 1]
			"--shots":
				_shots = args[i + 1]
			"--film":
				_film = args[i + 1]
				_todo = int(args[i + 2])
			"--angle":
				_angle = float(args[i + 1])
			"--height":
				_height = float(args[i + 1])
			"--near":
				_near = float(args[i + 1])
			"--species":
				_species = int(args[i + 1])
			"--night":
				_night = 1.0
			"--leads":
				_leads = 1.0
			"--seed":
				_seed = float(args[i + 1])
			"--effort":
				_effort = float(args[i + 1])
			"--swim":
				_swim = true
			"--folded":
				_folded = true
			"--gape":
				_gape = true

	_length = LENGTHS[_species]

	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.03, 0.10, 0.13)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.60, 0.68, 0.75)
	env.ambient_light_energy = 0.6
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.ssao_enabled = true
	env.ssao_radius = 0.004
	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-60, 65, 0)
	sun.light_energy = 1.6
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 0.6
	sun.shadow_bias = 0.002
	sun.shadow_normal_bias = 0.2
	add_child(sun)
	var ground := MeshInstance3D.new()
	var pm := PlaneMesh.new()
	pm.size = Vector2(1.6, 1.6)
	ground.mesh = pm
	var gmat := StandardMaterial3D.new()
	gmat.albedo_color = Color(0.34, 0.31, 0.29)
	gmat.roughness = 0.95
	ground.material_override = gmat
	add_child(ground)

	_body = MeshInstance3D.new()
	_body.mesh = ReefController.build_fish_mesh(_species)
	for k in 2:
		var mat := ShaderMaterial.new()
		mat.shader = AnimalView.fish_shader(_species, k)
		mat.set_shader_parameter("species", _species)
		mat.set_shader_parameter("night", _night)
		mat.set_shader_parameter("body_length", _length)
		mat.set_shader_parameter("seed", _seed)
		mat.set_shader_parameter("leads", _leads)
		_body.set_surface_override_material(k, mat)
	_body.custom_aabb = AABB(Vector3(-0.5, -0.1, -0.5), Vector3(1, 0.5, 4))
	add_child(_body)
	_puppet.reset(11, _species)
	for i in 60:
		_pose(1.0 / 30.0)

	_cam = Camera3D.new()
	_cam.fov = 28
	_cam.near = 0.005
	add_child(_cam)
	_aim()

func _place() -> Vector3:
	return AT + Vector3(0, 0, (3.0 * _length * _frame / 30.0) if _swim else 0.0)

func _aim() -> void:
	var target := _place() + Vector3(0, 0.006, -0.002) * _length / 0.062
	if _near < 0.1:
		target = _place() + Vector3(0, 0.0, 0.016) * _length / 0.062
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(_height)).rotated(Vector3.UP, deg_to_rad(_angle))
	_cam.look_at_from_position(target + dir * _near * _length / 0.062, target)

func _pose(dt: float) -> void:
	var nose := Vector3(0, 0.0 if _swim else 0.22, 1)
	var pose: Dictionary = _puppet.pose(_place(), nose, _length, 0.1 if _folded else 1.0,
		(_frame / 45) if _film != "" else 0, 1.0 if _gape else 0.0, _effort, dt)
	for k in 2:
		for key: String in pose:
			(_body.get_surface_override_material(k) as ShaderMaterial).set_shader_parameter(key, pose[key])

func _process(delta: float) -> void:
	_pose(1.0 / 30.0 if _film != "" or _shot != "" or _shots != "" else delta)
	if _shots != "":
		# Each view gets a few frames to settle
		var k := _frame / 8
		if _frame % 8 == 7:
			get_viewport().get_texture().get_image().save_png("%s/view%d.png" % [_shots, k])
		if k >= VIEWS.size():
			get_tree().quit()
			return
		_angle = VIEWS[k][0]
		_height = VIEWS[k][1]
		_near = VIEWS[k][2]
	_aim()
	_frame += 1
	if _shot != "" and _frame == 12:
		get_viewport().get_texture().get_image().save_png(_shot)
		get_tree().quit()
	if _film != "" and _frame > 3:
		get_viewport().get_texture().get_image().save_jpg("%s/f%04d.jpg" % [_film, _frame - 4], 0.95)
		if _frame - 3 >= _todo:
			get_tree().quit()
