extends Gallery
## Close-up gallery of the shrimps, for judging bodies, walk and dance without building a
## tank. Run the scene directly; user args,
## besides those in gallery.gd:
##   --view <0..6>        0 = all, 1..5 = one species, 6 = shed shells
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --dance, --walk, --swim, --flick   what they do (the camera follows a swimmer)
##   --eggs               they carry eggs
##   --grains             they walk on a tray of coarse sand

const LENGTHS: Array[float] = [0.050, 0.045, 0.040, 0.050, 0.042]

const SHED := 6
# Half the width of the tray of sand
const TRAY_M := 0.2

# Tail flick: seconds between two, how far it throws the shrimp (m) and how fast it comes to rest (s)
const FLICK_EVERY_S := 1.5
const FLICK_M := 0.12
const FLICK_STOPS_S := 0.10
# Body lengths a second
const WALKS := 0.35
const SWIMS := 1.7

var _view := int(number("--view", 0))
var _dance := has("--dance")
var _walk := has("--walk")
var _swim := has("--swim")
var _flick := has("--flick")
var _eggs := has("--eggs")
var _off := Vector3.ZERO
var _start := Vector3.ZERO
var _bodies: Array[MeshInstance3D] = []
var _puppets: Array = []
var _grains: MultiMesh

func _ready() -> void:
	shot_frame = 12
	build_stage(0.8, SAND, Color(0.55, 0.65, 0.75))

	for k in LENGTHS.size():
		var mat := Shaders.material("shrimp_shed" if _view == SHED else "shrimp")
		mat.set_shader_parameter("species", k)
		mat.set_shader_parameter("body_length", LENGTHS[k])
		mat.set_shader_parameter("seed", 0.37)
		mat.set_shader_parameter("eggs", 0.9 if _eggs else 0.0)
		var body := MeshInstance3D.new()
		body.mesh = ReefController.build_shrimp_mesh(k)
		body.material_override = mat
		body.custom_aabb = AABB(Vector3(-0.5, -0.1, -0.5), Vector3(1, 0.5, 1))
		if _view == SHED:
			body.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		body.visible = _view == 0 or _view == k + 1 or _view == SHED
		add_child(body)
		_bodies.append(body)
		var puppet := ShrimpPuppet.new()
		puppet.reset(k, 11 + 5 * k)
		if has("--grains"):
			_grains = puppet.strew(TRAY_M)
		_puppets.append(puppet)
		# Let the antennae settle
		for i in 90:
			_pose(k, FRAME_S, 0.0)

	if _grains:
		lay_grains(_grains)
	var target := Vector3(0, 0.006, 0)
	var away := 0.36
	if _view >= 1 and _view < SHED:
		target = _place(_view - 1) + Vector3(0, 0.007, 0.004)
		away = 0.19 if _view == 4 else 0.115
	if _flick:
		away *= 3.2
		target += Vector3(0, 0.03, -0.045)
	aim(target, away, number("--height", 22.0), number("--angle", 60.0))
	_off = cam.position - target
	_start = cam.position

func _place(k: int) -> Vector3:
	return Vector3((k - 1.8) * 0.085, 0, 0)

func _pose(k: int, dt: float, walked: float) -> void:
	var at := _place(k) + Vector3(0, 0, walked * LENGTHS[k])
	var fold := 0.0
	if _swim:
		at.y = 0.03
	if _flick:
		# Once a second and a half, as in the tank
		var t := maxf(fmod(frame * FRAME_S, FLICK_EVERY_S) - 0.5, 0.0)
		var gone := FLICK_M * (1.0 - exp(-t / FLICK_STOPS_S))
		at += Vector3(0, 0.6, -0.8) * gone
		fold = minf(t / 0.035, 1.0) * (1.0 - smoothstep(0.06, 0.22, t))
	var bones: PackedVector4Array
	if _view == SHED:
		bones = ShrimpPuppet.fallen(k, at, Vector3(0, 0, 1), LENGTHS[k], k)
	else:
		bones = _puppets[k].pose(at, Vector3(0, 0, 1), LENGTHS[k], _dance, _eggs, fold, dt)
	(_bodies[k].material_override as ShaderMaterial).set_shader_parameter("bones", bones)

func _move(dt: float) -> void:
	var walked := (SWIMS if _swim else WALKS) * frame * dt if _walk or _swim else 0.0
	for k in LENGTHS.size():
		_pose(k, dt, walked)
	if _swim:
		var k := clampi(_view - 1, 0, LENGTHS.size() - 1)
		cam.position = _place(k) + _off + Vector3(0, 0.03, walked * LENGTHS[k])
	elif _walk and _view >= 1 and _view < SHED:
		cam.position = _start + Vector3(0, 0, walked * LENGTHS[_view - 1])
