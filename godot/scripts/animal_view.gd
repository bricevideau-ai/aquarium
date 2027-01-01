class_name AnimalView
extends TankView
## The sea cucumbers, shrimps and fishes in the tank.

# Black sea cucumbers: one mesh each, bent along its path by its own material, and their pellets
var _cucumbers: Array[MeshInstance3D] = []
var _pellets := MultiMeshInstance3D.new()
# Shrimps, their shed shells and their dead: one mesh each, moved by its own bones.
var _shrimps: Array[MeshInstance3D] = []
## By species, made when first needed
var _shrimp_meshes: Dictionary = {}
var _shrimp_shaders: Array[Shader] = []
## Emerald crabs with their empty shells, brittle stars of both kinds, and sand stars
var _crabs: Array[MeshInstance3D] = []
var _crab_mesh: Mesh
var _crab_shaders: Array[Shader] = []
var _stars: Array[MeshInstance3D] = []
var _star_meshes: Array[Mesh] = []
var _sand_stars: Array[MeshInstance3D] = []
var _sand_star_mesh: Mesh
# Fishes, dead ones too: one mesh each (body, fins), moved by its own bones
var _fishes: Array[MeshInstance3D] = []
## By shape, made when first needed
var _fish_meshes: Dictionary = {}

func _init(controller: ReefController, most_cucumbers: int) -> void:
	super(controller)
	var cucumber_mesh: Mesh = ReefController.build_cucumber_mesh()
	for i in most_cucumbers + 1:
		var mat := Shaders.material("cucumber")
		mat.set_shader_parameter("bent", i < most_cucumbers)
		if i == most_cucumbers:
			_pellets.name = "CucumberPellets"
			_pellets.material_override = mat
			add_child(_pellets)
			break
		var body := MeshInstance3D.new()
		body.name = "Cucumber%d" % i
		body.mesh = cucumber_mesh
		body.material_override = mat
		body.visible = false
		# It lies where its path is, not where the mesh is
		body.custom_aabb = TankFrame.ROOM
		add_child(body)
		_cucumbers.append(body)

	_shrimp_shaders = [load("res://shaders/shrimp.gdshader"), load("res://shaders/shrimp_shed.gdshader")]
	_crab_mesh = ReefController.build_crab_mesh()
	_crab_shaders = [load("res://shaders/crab.gdshader"), load("res://shaders/crab_shed.gdshader")]
	_star_meshes = [ReefController.build_star_mesh(0), ReefController.build_star_mesh(1)]
	_sand_star_mesh = ReefController.build_sand_star_mesh()

## Draw the pellets of a new tank.
func build() -> void:
	_pellets.multimesh = _controller.build_pellet_multimesh()

func refresh() -> void:
	place_cucumbers()

func follow() -> void:
	place_cucumbers()

func move(delta: float, _runs: bool) -> void:
	place_shrimps(delta)
	place_crawlers(delta)
	place_fishes(delta)

## Lay the sea cucumbers and their pellets where they are now.
func place_cucumbers() -> void:
	var poses: Array = _controller.cucumber_poses()
	for i in _cucumbers.size():
		var body := _cucumbers[i]
		body.visible = i < poses.size()
		if body.visible:
			var pose: Dictionary = poses[i]
			var mat := body.material_override as ShaderMaterial
			mat.set_shader_parameter("spine", pose["spine"])
			mat.set_shader_parameter("body_length", pose["length"])
			mat.set_shader_parameter("walked", pose["walked"])
	if _pellets.multimesh != null:
		_controller.update_pellet_multimesh(_pellets.multimesh)

## Move the shrimps on by `delta` seconds and lay out what they left behind.
func place_shrimps(delta: float) -> void:
	var poses: Array = _controller.shrimp_poses(delta)
	_enough(_shrimps, poses.size(), "Shrimp", null)
	for i in poses.size():
		var body := _shrimps[i]
		var pose: Dictionary = poses[i]
		var kind: int = pose["species"]
		if not _shrimp_meshes.has(kind):
			_shrimp_meshes[kind] = ReefController.build_shrimp_mesh(kind)
		body.mesh = _shrimp_meshes[kind]
		var shed: bool = pose["state"] == 1
		var mat := body.material_override as ShaderMaterial
		mat.shader = _shrimp_shaders[1 if shed else 0]
		_cast_shadow(body, not shed)
		_pose(mat, pose)
		mat.set_shader_parameter("species", pose["species"])
		mat.set_shader_parameter("eggs", pose["eggs"])
		mat.set_shader_parameter("ripe", pose["ripe"])
		mat.set_shader_parameter("dead", minf(0.4 + pose["age"], 1.0) if pose["state"] == 2 else 0.0)

## What the shaders of all animals with bones take.
func _pose(mat: ShaderMaterial, pose: Dictionary) -> void:
	mat.set_shader_parameter("bones", pose["bones"])
	mat.set_shader_parameter("body_length", pose["length"])
	mat.set_shader_parameter("seed", pose["seed"])
	mat.set_shader_parameter("light_intensity", _light_now)

func _cast_shadow(body: MeshInstance3D, on: bool) -> void:
	body.cast_shadow = (GeometryInstance3D.SHADOW_CASTING_SETTING_ON if on
		else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)

## Move the emerald crabs, brittle stars and sand stars on by `delta` seconds, and lay out the shells the crabs left.
func place_crawlers(delta: float) -> void:
	var crabs: Array = _controller.crab_poses(delta)
	_enough(_crabs, crabs.size(), "EmeraldCrab", _crab_mesh)
	for i in crabs.size():
		var shed: bool = crabs[i]["shed"]
		_pose_crawler(_crabs[i], crabs[i], _crab_shaders[1 if shed else 0])
		_cast_shadow(_crabs[i], not shed)
	var stars: Array = _controller.star_poses(delta)
	_enough(_stars, stars.size(), "BrittleStar", null)
	for i in stars.size():
		var kind: int = stars[i]["kind"]
		_stars[i].mesh = _star_meshes[kind]
		_pose_crawler(_stars[i], stars[i], load("res://shaders/brittle_star.gdshader"))
		(_stars[i].material_override as ShaderMaterial).set_shader_parameter("serpent", kind == 1)
	var sand_stars: Array = _controller.sand_star_poses(delta)
	_enough(_sand_stars, sand_stars.size(), "SandStar", _sand_star_mesh)
	for i in sand_stars.size():
		_pose_crawler(_sand_stars[i], sand_stars[i], load("res://shaders/sand_star.gdshader"))

func _pose_crawler(body: MeshInstance3D, pose: Dictionary, shader: Shader) -> void:
	var mat := body.material_override as ShaderMaterial
	mat.shader = shader
	_pose(mat, pose)

## Shader of the body (`surface` 0) or fins (1) of a fish: the firefish (shape 0) has its own.
static func fish_shader(shape: int, surface: int) -> Shader:
	var kind := "fish" if shape == 0 else "reef_fish"
	return load("res://shaders/%s%s.gdshader" % [kind, "" if surface == 0 else "_fins"])

func _dress_fish(body: MeshInstance3D, shape: int) -> void:
	if body.get_meta("shape", -1) == shape:
		return
	body.set_meta("shape", shape)
	if not _fish_meshes.has(shape):
		_fish_meshes[shape] = ReefController.build_fish_mesh(shape)
	body.mesh = _fish_meshes[shape]
	for k in 2:
		var mat := ShaderMaterial.new()
		mat.shader = fish_shader(shape, k)
		body.set_surface_override_material(k, mat)

## Move the fishes on by `delta` seconds.
func place_fishes(delta: float) -> void:
	var poses: Array = _controller.fish_poses(delta)
	while _fishes.size() < poses.size():
		var fresh := MeshInstance3D.new()
		fresh.name = "Fish%d" % _fishes.size()
		add_child(fresh)
		_fishes.append(fresh)
	for i in _fishes.size():
		var body := _fishes[i]
		body.visible = i < poses.size()
		if not body.visible:
			continue
		var pose: Dictionary = poses[i]
		_dress_fish(body, pose["species"])
		# Its bones place it, not the node; the box also sorts its clear fins among the water and glass
		var at: Vector4 = pose["bones"][1]
		var reach: float = pose["body_length"]
		body.custom_aabb = AABB(Vector3(at.x, at.y, at.z) - Vector3.ONE * reach, Vector3.ONE * 2.0 * reach)
		for k in 2:
			var mat := body.get_surface_override_material(k) as ShaderMaterial
			for key: String in pose:
				mat.set_shader_parameter(key, pose[key])

func light(lm: float) -> void:
	super(lm)
	for body: GeometryInstance3D in _cucumbers + [_pellets]:
		(body.material_override as ShaderMaterial).set_shader_parameter("light_intensity", lm)
