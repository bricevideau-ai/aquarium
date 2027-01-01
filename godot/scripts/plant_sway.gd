class_name PlantSway
extends RefCounted
## Bends the Sargassum in the live water (shaders/compute/plant_sway.glsl). `WaterMotion` runs it
## right after the flow, with the same clock. The moving branch points go to the plant material as
## the texture `nodes_now` (one row per branch); without live water it stays in its still pose.

const SUBSTEPS_MAX := 128
## Branches in a work group of the shader
const GROUP := 32
## Bytes that the shader keeps for a node: where it is and how fast, four floats each
const NODE_BYTES := 32
## The plant stays this far under the surface and away from the panes (m)
const UNDER_SURFACE := 0.006
const FROM_GLASS := 0.012

var material: ShaderMaterial
var _rest := PackedFloat32Array()
var _mechanics := PackedFloat32Array()
var _rock: Dictionary = {}
var _branches: int = 0
var _nodes: int = 0

# Render thread only
var _rd: RenderingDevice
var _pipeline: RID
var _set: RID
var _rids: Array[RID] = []
var _rest_buf: RID
var _mech_buf: RID
var _tex: RID
var _texture: Texture2DRD


## Take the plant from `ReefController.build_sargassum()` (empty = none). A plant that has grown
## keeps moving from where it was. Returns true if the GPU side must be (re)built.
func set_plant(d: Dictionary) -> bool:
	if d.is_empty():
		_rest = PackedFloat32Array()
		return true
	var first := _rest.is_empty()
	_rest = d["rest"]
	_mechanics = d["mechanics"]
	_branches = d["branches"]
	_nodes = d["nodes"]
	var img := Image.create_from_data(
		_nodes, _branches, false, Image.FORMAT_RGBAF, _rest.to_byte_array())
	var still := ImageTexture.create_from_image(img)
	material.set_shader_parameter("nodes_rest", still)
	if first:
		material.set_shader_parameter("nodes_now", still)
	else:
		RenderingServer.call_on_render_thread(_upload.bind(_rest, _mechanics))
	return first


## `ReefController.rock_distance_grid()`: call once per tank, before the water starts.
func set_rock(d: Dictionary) -> void:
	_rock = d


func exists() -> bool:
	return not _rest.is_empty() and not _rock.is_empty()


## Hand the moving pose to the material (a frame after `create`, as for the water textures).
func publish() -> void:
	if _texture != null:
		material.set_shader_parameter("nodes_now", _texture)


## Before the GPU texture goes away.
func unpublish() -> void:
	material.set_shader_parameter("nodes_now", material.get_shader_parameter("nodes_rest"))


# --- render thread ---------------------------------------------------------------------------

func create(rd: RenderingDevice, vel_tex: RID, sampler: RID) -> void:
	free_gpu()
	if not exists():
		return
	_rd = rd
	var file: RDShaderFile = load("res://shaders/compute/plant_sway.glsl")
	var shader := _rd.shader_create_from_spirv(file.get_spirv())
	_pipeline = _rd.compute_pipeline_create(shader)
	var state := PackedByteArray()
	state.resize(_branches * _nodes * NODE_BYTES)
	var state_buf := _buffer(state)
	_rest_buf = _buffer(_rest.to_byte_array())
	_mech_buf = _buffer(_mechanics.to_byte_array())
	var rock_values: PackedFloat32Array = _rock["values"]
	var rock_buf := _buffer(rock_values.to_byte_array())
	var fmt := RDTextureFormat.new()
	fmt.format = RenderingDevice.DATA_FORMAT_R32G32B32A32_SFLOAT
	fmt.width = _nodes
	fmt.height = _branches
	fmt.usage_bits = (
		RenderingDevice.TEXTURE_USAGE_SAMPLING_BIT
		| RenderingDevice.TEXTURE_USAGE_STORAGE_BIT
		| RenderingDevice.TEXTURE_USAGE_CAN_UPDATE_BIT
		| RenderingDevice.TEXTURE_USAGE_CAN_COPY_FROM_BIT
	)
	# Starts in the still pose
	_tex = _rd.texture_create(fmt, RDTextureView.new(), [_rest.to_byte_array()])
	const SB := RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
	_set = _rd.uniform_set_create([
		ComputeKit.uniform(SB, 0, [state_buf]), ComputeKit.uniform(SB, 1, [_rest_buf]), ComputeKit.uniform(SB, 2, [_mech_buf]),
		ComputeKit.uniform(RenderingDevice.UNIFORM_TYPE_SAMPLER_WITH_TEXTURE, 3, [sampler, vel_tex]),
		ComputeKit.uniform(RenderingDevice.UNIFORM_TYPE_IMAGE, 4, [_tex]), ComputeKit.uniform(SB, 5, [rock_buf]),
	], shader, 0)
	_rids.append_array([_tex, _pipeline, shader])
	_texture = Texture2DRD.new()
	_texture.texture_rd_rid = _tex


func free_gpu() -> void:
	if _rd == null:
		return
	_texture = null
	for rid in _rids:
		if rid.is_valid():
			_rd.free_rid(rid)
	_rids.clear()
	_set = RID()
	_rd = null


func run(substeps: int, dt: float, setup: Dictionary) -> void:
	if _rd == null or substeps <= 0:
		return
	var origin: Vector3 = setup["origin"]
	var box := Vector3(setup["nx"], setup["ny"], setup["nz"]) * float(setup["dx"])
	var rock_n: Vector3i = _rock["size"]
	var push := PackedFloat32Array([
		origin.x, origin.y, origin.z, dt,
		box.x, box.y, box.z, float(mini(substeps, SUBSTEPS_MAX)),
		setup["tank_x"], setup["tank_z"], float(setup["water_surface_y"]) - UNDER_SURFACE, FROM_GLASS,
	]).to_byte_array() + PackedInt32Array([rock_n.x, rock_n.y, rock_n.z, _branches]).to_byte_array()
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _pipeline)
	_rd.compute_list_bind_uniform_set(cl, _set, 0)
	_rd.compute_list_set_push_constant(cl, push, push.size())
	_rd.compute_list_dispatch(cl, ComputeKit.groups(_branches, GROUP), 1, 1)
	_rd.compute_list_end()


func _upload(rest: PackedFloat32Array, mechanics: PackedFloat32Array) -> void:
	if _rd == null:
		return
	_rd.buffer_update(_rest_buf, 0, rest.size() * 4, rest.to_byte_array())
	_rd.buffer_update(_mech_buf, 0, mechanics.size() * 4, mechanics.to_byte_array())


## Moving pose read back from the GPU (slow; for tests).
func debug_nodes(out: Dictionary) -> void:
	if _rd != null:
		out["nodes"] = _rd.texture_get_data(_tex, 0).to_float32_array()


func _buffer(bytes: PackedByteArray) -> RID:
	var rid := _rd.storage_buffer_create(bytes.size(), bytes)
	_rids.append(rid)
	return rid
