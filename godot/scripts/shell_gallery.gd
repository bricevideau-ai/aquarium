extends Node3D
## Close-up gallery of the procedurally grown snails (4 individuals per species), for judging
## shells and bodies without building a tank. Run the scene directly; user args:
##   --screenshot <png>   save a frame and quit
##   --view <0|1|2|3>     0 = all species, 1 = Trochus close, 2 = Cerith close, 3 = apertures
##   --view <8|9>         Stomatella from above, from the side
##   --view <10+species>  two animals of a species from the side, 20+ from the front, 30+ from above,
##                        40+ from the side, 50+ from below, as through the glass

var _shot := ""
var _frames := -1
var _view := 0

func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	var i := 0
	while i < args.size():
		if args[i] == "--screenshot" and i + 1 < args.size():
			_shot = args[i + 1]
			_frames = 8
			i += 1
		elif args[i] == "--view" and i + 1 < args.size():
			_view = int(args[i + 1])
			i += 1
		i += 1

	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.03, 0.07, 0.12)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.45, 0.6, 0.75)
	env.ambient_light_energy = 0.45
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.ssao_enabled = true
	env.ssao_radius = 0.004
	env.ssao_intensity = 1.5
	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)

	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-55, 25, 0)
	sun.light_energy = 1.6
	sun.light_color = Color(0.92, 0.97, 1.0)
	sun.shadow_enabled = true
	add_child(sun)
	var fill := DirectionalLight3D.new()
	fill.rotation_degrees = Vector3(-20, 200, 0)
	fill.light_energy = 0.35
	fill.light_color = Color(0.6, 0.75, 1.0)
	add_child(fill)

	# Sand-coloured ground plate
	var ground := MeshInstance3D.new()
	var pm := PlaneMesh.new()
	pm.size = Vector2(0.6, 0.6)
	ground.mesh = pm
	var gmat := StandardMaterial3D.new()
	gmat.albedo_color = Color(0.72, 0.68, 0.6)
	gmat.roughness = 0.95
	ground.material_override = gmat
	add_child(ground)

	var shell_shader := load("res://shaders/snail_shell.gdshader")
	var nv := ReefController.shell_variant_count()
	for species in 7:
		if _view >= 10 and species != _view % 10:
			continue
		var mesh: ArrayMesh = ReefController.build_snail_mesh(species)
		var smat := ShaderMaterial.new()
		smat.shader = shell_shader
		smat.set_shader_parameter("pigment_atlas", ReefController.build_shell_texture(species))
		smat.set_shader_parameter("variants", nv)
		var bmat := ShaderMaterial.new()
		bmat.shader = SnailLook.body_shader(species)
		SnailLook.dress(species, smat, bmat)
		mesh.surface_set_material(0, smat)
		mesh.surface_set_material(1, bmat)
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = mesh
		mm.instance_count = nv
		for k in nv:
			var x := (k - (nv - 1) * 0.5) * 0.032
			var z: float = [-0.025, 0.025, 0.075, 0.12, 0.165, 0.21, 0.24][species]
			var yaw := 0.5 + 0.35 * k
			if _view >= 4 and _view < 8:
				yaw = 0.0
			if _view == 3:
				# Upside down, aperture toward the camera
				mm.set_instance_transform(k, Transform3D(Basis(Vector3.RIGHT, PI * 0.5) * Basis(Vector3.UP, 0.3), Vector3(x, 0.012, z)))
			else:
				mm.set_instance_transform(k, Transform3D(Basis(Vector3.UP, yaw), Vector3(x, 0, z)))
			mm.set_instance_custom_data(k, Color(k, k / float(nv), 0.25 + 0.25 * k, 1.0))
		var mmi := MultiMeshInstance3D.new()
		mmi.multimesh = mm
		add_child(mmi)

	if _view >= 50:
		ground.visible = false
	var cam := Camera3D.new()
	cam.fov = 30
	cam.near = 0.002
	add_child(cam)
	if _view >= 10:
		var row: float = [-0.025, 0.025, 0.075, 0.12, 0.165, 0.21, 0.24][_view % 10]
		var far: float = [0.9, 0.8, 1.2, 0.36, 0.75, 0.75, 0.22][_view % 10]
		var at := Vector3([-0.03, -0.03, -0.03, -0.041, -0.036, -0.016, -0.047][_view % 10], 0.005 * far, row)
		var from: Vector3 = [Vector3(-0.035, 0.018, 0.085), Vector3(0.0, 0.018, 0.095), Vector3(0.0, 0.09, 0.03), Vector3(0.06, 0.02, 0.06), Vector3(0.0, -0.09, -0.002)][_view / 10 - 1]
		cam.look_at_from_position(at + from * far, at)
		return
	match _view:
		1:
			cam.look_at_from_position(Vector3(0.0, 0.035, -0.025 + 0.075), Vector3(0.0, 0.006, -0.025))
		2:
			cam.look_at_from_position(Vector3(0.02, 0.03, 0.025 + 0.07), Vector3(0.0, 0.005, 0.025))
		4:
			# Side view (from +X) of the first individual of each species
			cam.look_at_from_position(Vector3(0.09, 0.012, 0.0), Vector3(-0.048, 0.008, 0.0))
		5:
			# From below, through the ground plate (hidden); head toward the top of the image
			ground.visible = false
			cam.look_at_from_position(Vector3(-0.032, -0.09, 0.0), Vector3(-0.032, 0.0, 0.0), Vector3(0, 0, 1))
		8:
			cam.look_at_from_position(Vector3(0.0, 0.10, 0.075 + 0.05), Vector3(0.0, 0.0, 0.077))
		9:
			cam.look_at_from_position(Vector3(-0.115, 0.022, 0.125), Vector3(-0.045, 0.005, 0.077))
		7:
			# Cerith from straight ahead at ground level
			cam.look_at_from_position(Vector3(-0.048, 0.004, 0.12), Vector3(-0.048, 0.006, 0.025))
		6:
			# Cerith from the front left, at snail height
			cam.look_at_from_position(Vector3(-0.09, 0.022, 0.085), Vector3(-0.048, 0.006, 0.025))
		_:
			cam.look_at_from_position(Vector3(0.0, 0.09, 0.17), Vector3(0.0, 0.004, 0.0))

func _process(_d: float) -> void:
	if _frames > 0:
		_frames -= 1
		if _frames == 0:
			get_viewport().get_texture().get_image().save_png(_shot)
			get_tree().quit()
