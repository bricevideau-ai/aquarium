class_name SnailView
extends TankView
## The snails in the tank, the nori and morsels they eat, and their eggs.

## Less nori than this is not drawn (g)
const LEAST_NORI_G := 0.0005

## Snails, their shells and their skin, in the order of the simulation's species
var _nodes: Array[MultiMeshInstance3D] = []
var _shell_mats: Array[ShaderMaterial] = []
var _body_mats: Array[ShaderMaterial] = []
var _nori: MeshInstance3D
## Eggs of the ceriths and dove snails, food on the sand, and what they were last built for
var _eggs: MeshInstance3D
var _egg_masses := PackedInt32Array()
var _morsel_mesh: MeshInstance3D
var _morsels := PackedInt32Array()
## Skins that hermit crabs have cast
var _skins: MultiMeshInstance3D
## Says how much a full sheet of nori is (g)
var _full_sheet: Range

## `placed`: nodes that the scene has already, for the first species.
func _init(controller: ReefController, placed: Array[MultiMeshInstance3D], full_sheet: Range) -> void:
	super(controller)
	_full_sheet = full_sheet
	# Procedural snails: surface 0 = grown shell (per-species pigment atlas), 1 = soft body
	for k in SnailLook.SHELL.size():
		var shell := Shaders.material("snail_shell")
		shell.set_shader_parameter("pigment_atlas", ReefController.build_shell_texture(k))
		shell.set_shader_parameter("variants", ReefController.shell_variant_count(k))
		var body := ShaderMaterial.new()
		body.shader = SnailLook.body_shader(k)
		SnailLook.dress(k, shell, body)
		_shell_mats.append(shell)
		_body_mats.append(body)
	_nodes = placed.duplicate()
	while _nodes.size() < _body_mats.size():
		var node := MultiMeshInstance3D.new()
		add_child(node)
		_nodes.append(node)

	_nori = _prop("nori")
	_nori.visible = false
	_eggs = _prop("snail_eggs")
	_morsel_mesh = MeshInstance3D.new()
	var meat := StandardMaterial3D.new()
	meat.vertex_color_use_as_albedo = true
	meat.roughness = 0.45
	_morsel_mesh.material_override = meat
	add_child(_morsel_mesh)
	_skins = MultiMeshInstance3D.new()
	_skins.material_override = Shaders.material("hermit_shed")
	_skins.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_skins.multimesh = ReefController.build_hermit_skins()
	add_child(_skins)

## Draw the snails of a new tank.
func build() -> void:
	for k in _nodes.size():
		var snails: MultiMesh = _controller.build_snail_multimesh(k)
		snails.mesh.surface_set_material(0, _shell_mats[k])
		if snails.mesh.get_surface_count() > 1:
			snails.mesh.surface_set_material(1, _body_mats[k])
		_nodes[k].multimesh = snails
	_mould_bodies()

func _prop(shader: String) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.material_override = Shaders.material(shader)
	add_child(node)
	return node

## Let the body materials know how the snails lie on the ground.
func _mould_bodies() -> void:
	for k in _body_mats.size():
		var lie: ImageTexture = _controller.snail_drape_texture(k)
		_body_mats[k].set_shader_parameter("draped", lie != null)
		_body_mats[k].set_shader_parameter("drape", lie)

## Move the snails, and the nori they eat, to where they are now.
func refresh() -> void:
	for k in _nodes.size():
		if _nodes[k].multimesh != null:
			_controller.update_snail_multimesh(k, _nodes[k].multimesh)
	_mould_bodies()
	var eggs: PackedInt32Array = _controller.egg_masses()
	if eggs != _egg_masses:
		_egg_masses = eggs
		_eggs.mesh = _controller.build_egg_mesh()
	_controller.update_hermit_skins(_skins.multimesh)
	var food: PackedInt32Array = _controller.morsels()
	if food != _morsels:
		_morsels = food
		_morsel_mesh.mesh = _controller.build_morsel_mesh()
	var nori: Vector4 = _controller.nori_sheet()
	_nori.visible = nori.w > LEAST_NORI_G
	var at := Vector3(nori.x, nori.y, nori.z)
	if _nori.visible and (_nori.mesh == null or _nori.position != at):
		_nori.position = at
		_nori.mesh = _controller.build_nori_mesh()
	(_nori.material_override as ShaderMaterial).set_shader_parameter("left", clampf(nori.w / maxf(_full_sheet.value, 0.001), 0.0, 1.0))

func move(delta: float, runs: bool) -> void:
	if runs:
		_controller.advance_snails(delta)
		refresh()

func light(lm: float) -> void:
	super(lm)
	_skins.material_override.set_shader_parameter("light_intensity", lm)
	for mat in _shell_mats + _body_mats:
		mat.set_shader_parameter("light_intensity", lm)
