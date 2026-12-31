extends Gallery
## Close-up gallery of the fishes, for judging body, fins and swimming without building a tank.
## Run the scene directly; user args,
## besides those in gallery.gd:
##   --shots <dir>        save a set of views and quit
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --near <m>           distance of the camera
##   --species <n>        number of reef_procgen::fish_rig::Shape (0 = firefish)
##   --night              in the colours it sleeps in
##   --leads              the largest of its group
##   --seed <0..1>        another individual
##   --effort <0..1>      how hard it breathes: 1 when oxygen is about to run out
##   --sits               it rests on the ground, and warns with its tail now and then
##   --swim, --folded, --gape   what it does (the camera follows a swimmer)

# Body length of each species (m)
const LENGTHS: Array[float] = [0.062, 0.11, 0.11, 0.07, 0.085, 0.06, 0.06,
	0.10, 0.12, 0.07, 0.05, 0.05, 0.08, 0.09, 0.065, 0.05, 0.10]
const AT := Vector3(0, 0.05, 0)
# Height of the middle of one that rests on the ground (body lengths)
const BELLY := 0.115

# What --shots saves: angle, height (degrees) and distance (m) of the camera
const VIEWS: Array = [[90.0, 4.0, 0.17], [90.0, 6.0, 0.065], [35.0, 12.0, 0.15], [180.0, 10.0, 0.13], [120.0, 55.0, 0.17], [-60.0, 5.0, 0.15]]
# Frames for each of these views to settle
const VIEW_FRAMES := 8
# The camera's distances and aims are for a firefish and grow with the length of the fish
const FIREFISH_M := LENGTHS[0]
# Body lengths a second of a swimmer
const SWIMS := 3.0

var _species := int(number("--species", 0))
var _length := LENGTHS[_species]
var _shots := word("--shots")
var _swim := has("--swim")
var _sits := has("--sits")
var _folded := has("--folded")
var _gape := has("--gape")
var _effort := number("--effort", 0.0)
var _angle := number("--angle", 90.0)
var _height := number("--height", 5.0)
var _near := number("--near", 0.17)
var _body: MeshInstance3D
var _puppet := FishPuppet.new()

func _ready() -> void:
	shot_frame = 12
	build_stage(1.6, SAND, Color(0.60, 0.68, 0.75))
	env.background_color = Color(0.03, 0.10, 0.13)
	env.ambient_light_energy = 0.6
	sun.rotation_degrees = Vector3(-60, 65, 0)

	_body = MeshInstance3D.new()
	_body.mesh = ReefController.build_fish_mesh(_species)
	for k in 2:
		var mat := ShaderMaterial.new()
		mat.shader = AnimalView.fish_shader(_species, k)
		mat.set_shader_parameter("species", _species)
		mat.set_shader_parameter("night", 1.0 if has("--night") else 0.0)
		mat.set_shader_parameter("body_length", _length)
		mat.set_shader_parameter("seed", number("--seed", 0.37))
		mat.set_shader_parameter("leads", 1.0 if has("--leads") else 0.0)
		_body.set_surface_override_material(k, mat)
	_body.custom_aabb = AABB(Vector3(-0.5, -0.1, -0.5), Vector3(1, 0.5, 4))
	add_child(_body)
	_puppet.reset(11, _species)
	for i in 60:
		_pose(FRAME_S)
	_aim()

func _place() -> Vector3:
	if _sits:
		return Vector3(0, BELLY * _length, 0)
	return AT + Vector3(0, 0, (SWIMS * _length * frame / 30.0) if _swim else 0.0)

func _aim() -> void:
	var target := _place() + Vector3(0, 0.006, -0.002) * _length / FIREFISH_M
	if _near < 0.1:
		target = _place() + Vector3(0, 0.0, 0.016) * _length / FIREFISH_M
	aim(target, _near * _length / FIREFISH_M, _height, _angle)

func _pose(dt: float) -> void:
	var nose := Vector3(0, 0.0 if _swim else 0.1 if _sits else 0.22, 1)
	_puppet.sits = _sits
	_puppet.warnings = frame / 60
	var pose: Dictionary = _puppet.pose(_place(), nose, _length, 0.1 if _folded else 1.0,
		(frame / 45) if is_filming() else 0, 1.0 if _gape else 0.0, _effort, dt)
	for k in 2:
		for key: String in pose:
			(_body.get_surface_override_material(k) as ShaderMaterial).set_shader_parameter(key, pose[key])

func is_recording() -> bool:
	return super() or _shots != ""

func _move(dt: float) -> void:
	_pose(dt)
	if _shots != "":
		var k := frame / VIEW_FRAMES
		if frame % VIEW_FRAMES == VIEW_FRAMES - 1:
			save_picture("%s/view%d.png" % [_shots, k])
		if k >= VIEWS.size():
			get_tree().quit()
			return
		_angle = VIEWS[k][0]
		_height = VIEWS[k][1]
		_near = VIEWS[k][2]
	_aim()
