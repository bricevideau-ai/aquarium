class_name UrchinView
extends TankView
## The collector urchins, and the long-spined ones.

var _collectors := MultiMeshInstance3D.new()
var _collector_mat := Shaders.material("urchin")
# Long-spined urchins: one mesh each, with its own spines
var _diademas: Array[MeshInstance3D] = []
var _diadema_mesh: Mesh = ReefController.build_diadema_mesh()

func _init(controller: ReefController) -> void:
	super(controller)
	_collectors.name = "CollectorUrchins"
	_collectors.material_override = _collector_mat
	add_child(_collectors)

func build() -> void:
	_collectors.multimesh = _controller.build_urchin_multimesh()

func refresh() -> void:
	place(0.0)

func move(delta: float, runs: bool) -> void:
	if runs:
		place(delta)

## Move the urchins on by `delta` seconds.
func place(delta: float) -> void:
	_controller.update_urchin_multimesh(_collectors.multimesh)
	var poses: Array = _controller.diadema_poses(delta)
	_enough(_diademas, poses.size(), "LongSpinedUrchin", _diadema_mesh)
	for i in poses.size():
		dress_diadema(_diademas[i], poses[i], _light_now)

## Set a long-spined urchin down as `pose` tells.
static func dress_diadema(body: MeshInstance3D, pose: Dictionary, light_now: float) -> void:
	var mat := body.material_override as ShaderMaterial
	mat.shader = load("res://shaders/diadema.gdshader")
	body.transform = pose["transform"]
	# In test diameters: its spines reach far beyond the mesh
	body.custom_aabb = AABB(Vector3.ONE * -5.0, Vector3.ONE * 10.0)
	for key: String in pose:
		if key != "transform":
			mat.set_shader_parameter(key, pose[key])
	mat.set_shader_parameter("light_intensity", light_now)

func light(lm: float) -> void:
	super(lm)
	_collector_mat.set_shader_parameter("light_intensity", lm)
