extends Gallery
## Close-up gallery of the procedurally grown snails (4 individuals per species), for judging
## shells and bodies without building a tank. Run the scene directly; user args,
## besides those in gallery.gd:
##   --view <0|1|2|3>     0 = all species, 1 = Trochus close, 2 = Cerith close, 3 = apertures
##   --view <8|9>         Stomatella from above, from the side
##   --view <10+species>  two animals of a species from the side, 20+ from the front, 30+ from above,
##                        40+ from the side, 50+ from below, as through the glass
##   --crust <0..1>       coralline on the shells; without it, it differs from snail to snail
##   --stretched <0..1>   how far the foot is stretched out of the shell

# Where the row of each species stands (m), and how far the camera steps back for one of 10 and more
const ROWS: Array[float] = [-0.025, 0.025, 0.075, 0.12, 0.165, 0.21, 0.24, 0.30, 0.36, 0.42]
const FAR: Array[float] = [0.9, 0.8, 1.2, 0.36, 0.75, 0.75, 0.22, 1.0, 1.4, 1.0]
const MIDDLE_X: Array[float] = [-0.03, -0.03, -0.03, -0.041, -0.036, -0.016, -0.047, -0.03, -0.024, -0.03]
# From where: the side, the front, above, the side, below
const FROM: Array[Vector3] = [Vector3(-0.035, 0.018, 0.085), Vector3(0.0, 0.018, 0.095), Vector3(0.0, 0.09, 0.03),
	Vector3(0.06, 0.02, 0.06), Vector3(0.0, -0.09, -0.002)]
# Between two animals of a row (m)
const APART := 0.032

var _view := int(number("--view", 0))
# How much coralline there is on the shells, and how far the foot is out
var crust := number("--crust", -1.0)
var stretched := number("--stretched", 0.5)

func _ready() -> void:
	shot_frame = 8
	build_stage(0.6, Color(0.72, 0.68, 0.6), Color(0.45, 0.6, 0.75), 0.0)
	env.ambient_light_energy = 0.45
	env.ssao_intensity = 1.5
	sun.rotation_degrees = Vector3(-55, 25, 0)
	sun.light_color = Color(0.92, 0.97, 1.0)
	cam.fov = 30
	cam.near = 0.002
	var fill := DirectionalLight3D.new()
	fill.rotation_degrees = Vector3(-20, 200, 0)
	fill.light_energy = 0.35
	fill.light_color = Color(0.6, 0.75, 1.0)
	add_child(fill)

	var shell_shader := load("res://shaders/snail_shell.gdshader")
	for species in ROWS.size():
		if _view >= 10 and species != _view % 10:
			continue
		var nv := ReefController.shell_variant_count(species)
		var mesh: ArrayMesh = ReefController.build_snail_mesh(species)
		var smat := ShaderMaterial.new()
		smat.shader = shell_shader
		smat.set_shader_parameter("pigment_atlas", ReefController.build_shell_texture(species))
		smat.set_shader_parameter("variants", nv)
		var bmat := ShaderMaterial.new()
		bmat.shader = SnailLook.body_shader(species)
		SnailLook.dress(species, smat, bmat)
		bmat.set_shader_parameter("stretched_still", stretched)
		mesh.surface_set_material(0, smat)
		mesh.surface_set_material(1, bmat)
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = mesh
		mm.instance_count = nv
		for k in nv:
			var x := (k - (nv - 1) * 0.5) * APART
			var z := ROWS[species]
			var yaw := 0.5 + 0.35 * k
			if _view >= 4 and _view < 8:
				yaw = 0.0
			if _view == 3:
				# Upside down, aperture toward the camera
				mm.set_instance_transform(k, Transform3D(Basis(Vector3.RIGHT, PI * 0.5) * Basis(Vector3.UP, 0.3), Vector3(x, 0.012, z)))
			else:
				mm.set_instance_transform(k, Transform3D(Basis(Vector3.UP, yaw), Vector3(x, 0, z)))
			mm.set_instance_custom_data(k, Color(k, k / float(nv), fmod(0.25 + 0.25 * k, 1.01), crust if crust >= 0.0 else fmod(0.35 * k, 1.0)))
		var mmi := MultiMeshInstance3D.new()
		mmi.multimesh = mm
		add_child(mmi)

	if _view >= 50:
		ground.visible = false
	if _view >= 10:
		var species := _view % 10
		var far := FAR[species]
		var at := Vector3(MIDDLE_X[species], 0.005 * far, ROWS[species])
		var from := FROM[_view / 10 - 1]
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
			cam.look_at_from_position(Vector3(0.048, 0.085, 0.075 + 0.04), Vector3(0.048, 0.0, 0.077))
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
