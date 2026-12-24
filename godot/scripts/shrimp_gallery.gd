extends Node3D
## Close-up gallery of the Lysmata shrimps, for judging bodies, walk and dance without building a
## tank. Run the scene directly; user args:
##   --screenshot <png>   save a frame and quit
##   --film <dir> <n>     save n frames, 30 per second, and quit
##   --view <0..4>        0 = all, 1..3 = one species, 4 = shed shell
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --dance, --walk, --swim, --flick   what they do (the camera follows a swimmer)
##   --eggs               they carry eggs

const LENGTHS: Array[float] = [0.050, 0.045, 0.040]

var _shot := ""
var _film := ""
var _todo := 0
var _frame := 0
var _view := 0
var _dance := false
var _walk := false
var _swim := false
var _flick := false
var _cam: Camera3D
var _off := Vector3.ZERO
var _eggs := false
var _angle := 60.0
var _height := 22.0
var _bodies: Array[MeshInstance3D] = []
var _puppets: Array = []

func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	for i in args.size():
		match args[i]:
			"--screenshot":
				_shot = args[i + 1]
			"--film":
				_film = args[i + 1]
				_todo = int(args[i + 2])
			"--view":
				_view = int(args[i + 1])
			"--angle":
				_angle = float(args[i + 1])
			"--height":
				_height = float(args[i + 1])
			"--dance":
				_dance = true
			"--walk":
				_walk = true
			"--swim":
				_swim = true
			"--flick":
				_flick = true
			"--eggs":
				_eggs = true

	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.03, 0.07, 0.12)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.55, 0.65, 0.75)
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
	var pm := PlaneMesh.new()
	pm.size = Vector2(0.8, 0.8)
	ground.mesh = pm
	var gmat := StandardMaterial3D.new()
	gmat.albedo_color = Color(0.34, 0.31, 0.29)
	gmat.roughness = 0.95
	ground.material_override = gmat
	add_child(ground)

	var mesh: Mesh = ReefController.build_shrimp_mesh()
	for k in 3:
		var mat := ShaderMaterial.new()
		mat.shader = load("res://shaders/shrimp_shed.gdshader" if _view == 4 else "res://shaders/shrimp.gdshader")
		mat.set_shader_parameter("species", k)
		mat.set_shader_parameter("body_length", LENGTHS[k])
		mat.set_shader_parameter("seed", 0.37)
		mat.set_shader_parameter("eggs", 0.9 if _eggs else 0.0)
		var body := MeshInstance3D.new()
		body.mesh = mesh
		body.material_override = mat
		body.custom_aabb = AABB(Vector3(-0.5, -0.1, -0.5), Vector3(1, 0.5, 1))
		if _view == 4:
			body.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		body.visible = _view == 0 or _view == k + 1 or _view == 4
		add_child(body)
		_bodies.append(body)
		var puppet := ShrimpPuppet.new()
		puppet.reset(11 + 5 * k)
		_puppets.append(puppet)
		# Let the antennae settle
		for i in 90:
			_pose(k, 1.0 / 30.0, 0.0)

	var cam := Camera3D.new()
	_cam = cam
	cam.fov = 28
	cam.near = 0.005
	add_child(cam)
	var target := Vector3(0, 0.006, 0)
	var away := 0.30
	if _view >= 1 and _view <= 3:
		target = _place(_view - 1) + Vector3(0, 0.007, 0.004)
		away = 0.115
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(_height)).rotated(Vector3.UP, deg_to_rad(_angle))
	if _flick:
		away *= 3.2
		target += Vector3(0, 0.03, -0.045)
	cam.look_at_from_position(target + dir * away, target)
	_off = cam.position - target

func _place(k: int) -> Vector3:
	return Vector3((k - 1) * 0.075, 0, 0)

func _pose(k: int, dt: float, walked: float) -> void:
	var at := _place(k) + Vector3(0, 0, walked * LENGTHS[k])
	var fold := 0.0
	if _swim:
		at.y = 0.03
	if _flick:
		# Once a second and a half, as in the tank
		var t := maxf(fmod(_frame / 30.0, 1.5) - 0.5, 0.0)
		var gone := 0.12 * (1.0 - exp(-t / 0.10))
		at += Vector3(0, 0.6, -0.8) * gone
		fold = minf(t / 0.035, 1.0) * (1.0 - smoothstep(0.06, 0.22, t))
	var bones: PackedVector4Array
	if _view == 4:
		bones = ShrimpPuppet.fallen(at, Vector3(0, 0, 1), LENGTHS[k], k)
	else:
		bones = _puppets[k].pose(at, Vector3(0, 0, 1), LENGTHS[k], _dance, _eggs, fold, dt)
	(_bodies[k].material_override as ShaderMaterial).set_shader_parameter("bones", bones)

func _process(delta: float) -> void:
	var dt := 1.0 / 30.0 if _film != "" or _shot != "" else delta
	for k in 3:
		_pose(k, dt, (1.7 if _swim else 0.35) * _frame * dt if _walk or _swim else 0.0)
	if _swim:
		var k := clampi(_view - 1, 0, 2)
		_cam.position = _place(k) + _off + Vector3(0, 0.03, 1.7 * _frame * dt * LENGTHS[k])
	_frame += 1
	if _shot != "" and _frame == 12:
		get_viewport().get_texture().get_image().save_png(_shot)
		get_tree().quit()
	if _film != "" and _frame > 3:
		get_viewport().get_texture().get_image().save_jpg("%s/f%04d.jpg" % [_film, _frame - 4], 0.95)
		if _frame - 3 >= _todo:
			get_tree().quit()
