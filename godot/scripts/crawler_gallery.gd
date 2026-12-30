extends Gallery
## Close-up gallery of the emerald crab, the brittle star and the long-spined urchin, for judging bodies and gait without building a tank.
## Run the scene directly; user args, besides those in gallery.gd:
##   --view <0..4>        0 = crab, 1 = brittle star, 2 = the crab's empty shell, 3 = both, 4 = long-spined urchin
##   --size <m>           width of the urchin without its spines
##   --banded <0..1>      how strongly its spines are banded, as in young ones
##   --angle <deg>        turn the camera around the subject
##   --height <deg>       lift the camera
##   --walk               they walk, and the camera goes along
##   --hidden             they sit still, as in their den
##   --seed <0..1>        another individual

# Length of the crab's back and width of the star's disk (m), and how far away the camera stands
const CRAB := 0.022
const STAR := 0.018
const AWAY: Array[float] = [0.15, 0.30, 0.15, 0.32, 0.26]
# How fast they walk (m/s)
const WALKS := 0.008
# Time for legs and arms to find their place before the first frame
const SETTLE_FRAMES := 150

var _view := int(number("--view", 0))
var _walk := has("--walk")
var _about := not has("--hidden")
var _crab: MeshInstance3D
var _star: MeshInstance3D
var _puppet := CrawlerPuppet.new()
var _off := Vector3.ZERO

func _ready() -> void:
	shot_frame = 12
	build_stage(0.8, SAND, Color(0.55, 0.65, 0.75))
	_puppet.reset(int(number("--seed", 0.37) * 100.0))
	_crab = _body(ReefController.build_crab_mesh(), "crab_shed" if _view == 2 else "crab", CRAB)
	_star = _body(ReefController.build_star_mesh(), "brittle_star", STAR)
	_crab.visible = _view != 1 and _view != 4
	_star.visible = _view == 1 or _view == 3
	for i in SETTLE_FRAMES:
		_pose((i - SETTLE_FRAMES) * FRAME_S, FRAME_S)
	var target := Vector3(0, 0.004, 0)
	if _view == 4:
		_add_urchin(number("--size", 0.035))
		target.y = 0.03
	aim(target, AWAY[_view], number("--height", 35.0), number("--angle", 30.0))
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
	var at := ahead * WALKS * t if _walk else Vector3.ZERO
	var apart := Vector3(0.06, 0, 0) if _view == 3 else Vector3.ZERO
	var crab: PackedVector4Array
	if _view == 2:
		crab = CrawlerPuppet.shed(at, ahead, CRAB, 3)
	else:
		crab = _puppet.crab(at - apart, ahead, CRAB, _about, dt)
	(_crab.material_override as ShaderMaterial).set_shader_parameter("bones", crab)
	var star: PackedVector4Array = _puppet.star(at + apart, ahead, STAR, _about, dt)
	(_star.material_override as ShaderMaterial).set_shader_parameter("bones", star)

func _move(dt: float) -> void:
	var t := frame * dt
	_pose(t, dt)
	if _walk:
		cam.position = _off + Vector3(0, 0, WALKS * t)
