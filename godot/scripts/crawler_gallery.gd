extends Gallery
## Close-up gallery of the emerald crab, the brittle stars, the sand star and the long-spined urchin, for judging bodies and gait without building a tank.
## Run the scene directly; user args, besides those in gallery.gd:
##   --view <0..6>        0 = crab, 1 = brittle star, 2 = the crab's empty shell, 3 = both, 4 = long-spined urchin,
##                        5 = serpent star, 6 = sand star
##   --buried <0..1>      how deep the sand star is in the sand
##   --grains <s>         lay grains of sand around the sand star, and let it lie on them for so long (s), then dig in for as
##                        long, stay for a third of that and come up again; with --buried, it only goes that deep
##   --throw              a mouthful of sand is thrown on the grains twice a second or so
##   --size <m>           width of the urchin without its spines
##   --banded <0..1>      how strongly its spines are banded, as in young ones
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --away <m>           how far away it stands
##   --walk               they walk, and the camera goes along
##   --hidden             they sit still, as in their den
##   --seed <0..1>        another individual

# Length of the crab's back, width of the brittle stars' disk and length of the sand star's arm (m), and how far away
# the camera stands
const CRAB := 0.022
const STAR := 0.018
const SAND_STAR := 0.035
const AWAY: Array[float] = [0.15, 0.30, 0.15, 0.32, 0.26, 0.24, 0.19]
# How fast they walk (m/s)
const WALKS := 0.008
const SAND_STAR_WALKS := 0.0004
# Time for legs and arms to find their place before the first frame
const SETTLE_FRAMES := 150

var _view := int(number("--view", 0))
var _walk := has("--walk")
var _about := not has("--hidden")
var _crab: MeshInstance3D
var _star: MeshInstance3D
var _sand_star: MeshInstance3D
var _puppet := CrawlerPuppet.new()
var _off := Vector3.ZERO
var _grains: MultiMeshInstance3D
var _dig_s := number("--grains", 0.0)

func _ready() -> void:
	shot_frame = 12
	build_stage(0.8, SAND, Color(0.55, 0.65, 0.75))
	var kind := 1 if _view == 5 else 0
	_puppet.reset(int(number("--seed", 0.37) * 100.0), kind)
	_crab = _body(ReefController.build_crab_mesh(), "crab_shed" if _view == 2 else "crab", CRAB)
	_star = _body(ReefController.build_star_mesh(kind), "brittle_star", STAR)
	(_star.material_override as ShaderMaterial).set_shader_parameter("serpent", kind == 1)
	_sand_star = _body(ReefController.build_sand_star_mesh(), "sand_star", SAND_STAR)
	_crab.visible = _view in [0, 2, 3]
	_star.visible = _view in [1, 3, 5]
	_sand_star.visible = _view == 6
	if _dig_s > 0.0:
		_grains = MultiMeshInstance3D.new()
		_grains.multimesh = _puppet.strew(0.10)
		_grains.material_override = Shaders.material("coral_pebble")
		_grains.custom_aabb = AABB(Vector3(-0.2, -0.05, -0.2), Vector3(0.4, 0.1, 0.4))
		add_child(_grains)
		# So deep, no light reaches it: it shows as dim sand between the grains
		ground.position.y = -0.03
		var dim: StandardMaterial3D = ground.material_override
		dim.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		dim.albedo_color = SAND.darkened(0.6)
	for i in SETTLE_FRAMES:
		_pose((i - SETTLE_FRAMES) * FRAME_S, FRAME_S)
	var target := Vector3(0, 0.004, 0)
	if _view == 4:
		_add_urchin(number("--size", 0.035))
		target.y = 0.03
	aim(target, number("--away", AWAY[_view]), number("--height", 35.0), number("--angle", 30.0))
	_off = cam.position

func _add_urchin(size: float) -> void:
	var body := MeshInstance3D.new()
	body.mesh = ReefController.build_diadema_mesh()
	body.material_override = ShaderMaterial.new()
	var pose: Dictionary = DiademaPuppet.new().pose(Vector3.ZERO, size, FRAME_S)
	pose["seed"] = number("--seed", 0.37)
	pose["banded"] = number("--banded", 0.0)
	AnimalView.dress_diadema(body, pose, 1.0)
	add_child(body)

func _body(mesh: Mesh, shader: String, length: float) -> MeshInstance3D:
	var mat := Shaders.material(shader)
	mat.set_shader_parameter("body_length", length)
	mat.set_shader_parameter("seed", number("--seed", 0.37))
	var body := MeshInstance3D.new()
	body.mesh = mesh
	body.material_override = mat
	body.custom_aabb = AABB(Vector3(-1, -0.1, -1), Vector3(2, 0.5, 2))
	add_child(body)
	return body

func _pose(t: float, dt: float) -> void:
	var ahead := Vector3(0, 0, 1)
	var at := ahead * _speed() * t if _walk else Vector3.ZERO
	var apart := Vector3(0.06, 0, 0) if _view == 3 else Vector3.ZERO
	var crab: PackedVector4Array
	if _view == 2:
		crab = CrawlerPuppet.shed(at, ahead, CRAB, 3)
	else:
		crab = _puppet.crab(at - apart, ahead, CRAB, _about, dt)
	(_crab.material_override as ShaderMaterial).set_shader_parameter("bones", crab)
	var star: PackedVector4Array = _puppet.star(at + apart, ahead, STAR, _about, dt)
	(_star.material_override as ShaderMaterial).set_shader_parameter("bones", star)
	var sand_star: PackedVector4Array = _puppet.sand_star(at + _lift(), ahead, SAND_STAR, _deep(t), dt)
	(_sand_star.material_override as ShaderMaterial).set_shader_parameter("bones", sand_star)

## A star on grains lies on top of them
func _lift() -> Vector3:
	return Vector3(0, 0.002, 0) if _dig_s > 0.0 else Vector3.ZERO

## How deep the sand star is at the time `t`
func _deep(t: float) -> float:
	var most := number("--buried", 1.0 if _dig_s > 0.0 else 0.0)
	if _dig_s <= 0.0:
		return most
	var u := t / _dig_s
	return most * (clampf(u - 1.0, 0.0, 1.0) - clampf(u - 7.0 / 3.0, 0.0, 1.0))

func _physics_process(delta: float) -> void:
	_puppet.push_sand(delta)

func _speed() -> float:
	return SAND_STAR_WALKS if _view == 6 else WALKS

func _move(dt: float) -> void:
	var t := frame * dt
	_pose(t, dt)
	if _grains:
		if has("--throw") and frame % 60 == 30:
			_puppet.throw_sand(_grains.multimesh, Vector3(-0.05 + frame * 1e-6, 0.03, 0.05), Vector3(0.12, 0.06, -0.02), 12)
		_puppet.move_sand(_grains.multimesh)
	if _walk:
		cam.position = _off + Vector3(0, 0, _speed() * t)
