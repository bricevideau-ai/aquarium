class_name HollowShade
extends CompositorEffect
## Ambient occlusion from the depth of the picture alone (shaders/compute/hollows.glsl). Godot's own draws
## the whole scene once more for its normals, which takes a quarter of the time of a picture in 4K.

## How far away things shade (m), and how much
var reach := 0.02
var strength := 1.6

const GROUP := 8
## Depths closer than this share of `reach` count as one surface
const SAME := 0.15
const CONTEXT := &"hollows"

var _rd: RenderingDevice
var _shade: RID
var _draw: RID
var _shade_pipeline: RID
var _draw_pipeline: RID
var _draw_format := -1
var _sampler: RID
# Stands where the distances are written, while they are read
var _spare: RID


func _init() -> void:
	effect_callback_type = EFFECT_CALLBACK_TYPE_POST_OPAQUE
	access_resolved_depth = true
	RenderingServer.call_on_render_thread(_create)


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and _rd != null:
		# The pipelines go with their shaders
		for rid: RID in [_shade, _draw, _sampler, _spare]:
			if rid.is_valid():
				_rd.free_rid(rid)


func _create() -> void:
	_rd = RenderingServer.get_rendering_device()
	if _rd == null:
		return
	_shade = _rd.shader_create_from_spirv((load("res://shaders/compute/hollows.glsl") as RDShaderFile).get_spirv())
	_draw = _rd.shader_create_from_spirv((load("res://shaders/compute/hollows_draw.glsl") as RDShaderFile).get_spirv())
	_shade_pipeline = _rd.compute_pipeline_create(_shade)
	_sampler = _rd.sampler_create(RDSamplerState.new())


func _render_callback(_type: int, data: RenderData) -> void:
	if _rd == null or not _shade_pipeline.is_valid():
		return
	var buffers: RenderSceneBuffersRD = data.get_render_scene_buffers()
	var full := buffers.get_internal_size()
	if full.x < 2 or full.y < 2:
		return
	var size := full / 2
	var many := buffers.get_msaa_3d() != RenderingServer.VIEWPORT_MSAA_DISABLED
	const USES := RenderingDevice.TEXTURE_USAGE_SAMPLING_BIT | RenderingDevice.TEXTURE_USAGE_STORAGE_BIT
	for name: StringName in [&"away", &"rough", &"even"]:
		if not buffers.has_texture(CONTEXT, name):
			buffers.create_texture(CONTEXT, name, RenderingDevice.DATA_FORMAT_R32_SFLOAT if name == &"away"
				else RenderingDevice.DATA_FORMAT_R16G16_SFLOAT, USES,
				RenderingDevice.TEXTURE_SAMPLES_1, size, 1, 1, true, false)
	var away := buffers.get_texture(CONTEXT, &"away")
	var rough := buffers.get_texture(CONTEXT, &"rough")
	var even := buffers.get_texture(CONTEXT, &"even")
	if not _spare.is_valid():
		var tiny := RDTextureFormat.new()
		tiny.format = RenderingDevice.DATA_FORMAT_R32_SFLOAT
		tiny.usage_bits = RenderingDevice.TEXTURE_USAGE_STORAGE_BIT
		_spare = _rd.texture_create(tiny, RDTextureView.new())
	var lens := data.get_render_scene_data().get_cam_projection()
	# Distances are worked out for a camera with a vanishing point
	if lens.w.w > 0.5:
		return
	var depth := buffers.get_depth_layer(0)

	_rd.draw_command_begin_label("Hollows", Color.WHITE)
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _shade_pipeline)
	for step in 3:
		if step > 0:
			_rd.compute_list_add_barrier(cl)
		var push := PackedInt32Array([size.x, size.y, step]).to_byte_array() + PackedFloat32Array([
			reach, 1.0 / lens.x.x, 1.0 / lens.y.y, lens.z.x / lens.x.x, lens.z.y / lens.y.y,
			lens.w.z, lens.z.z, strength, 0.5 * size.x * lens.x.x]).to_byte_array()
		_rd.compute_list_bind_uniform_set(cl, UniformSetCacheRD.get_cache(_shade, 0, [
			_seen(0, depth if step == 0 else away), _drawn(1, even if step == 2 else rough),
			_seen(2, rough if step == 2 else even), _drawn(3, away if step == 0 else _spare)]), 0)
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(cl, ComputeKit.groups(size.x, GROUP), ComputeKit.groups(size.y, GROUP), 1)
	_rd.compute_list_end()

	# Over the picture with all its samples: glass and water are still to come
	var frame := FramebufferCacheRD.get_cache_multipass([buffers.get_color_layer(0, many)], [], 1)
	var format := _rd.framebuffer_get_format(frame)
	if format != _draw_format:
		_draw_pipeline = _pipeline(format, buffers.get_msaa_3d())
		_draw_format = format
	var push := PackedFloat32Array([lens.w.z, lens.z.z, SAME * reach, 0.0]).to_byte_array()
	var dl := _rd.draw_list_begin(frame)
	_rd.draw_list_bind_render_pipeline(dl, _draw_pipeline)
	_rd.draw_list_bind_uniform_set(dl, UniformSetCacheRD.get_cache(_draw, 0, [_seen(0, depth), _seen(1, even)]), 0)
	_rd.draw_list_set_push_constant(dl, push, push.size())
	_rd.draw_list_draw(dl, false, 1, 3)
	_rd.draw_list_end()
	_rd.draw_command_end_label()


func _seen(binding: int, texture: RID) -> RDUniform:
	return ComputeKit.uniform(RenderingDevice.UNIFORM_TYPE_SAMPLER_WITH_TEXTURE, binding, [_sampler, texture])


func _drawn(binding: int, texture: RID) -> RDUniform:
	return ComputeKit.uniform(RenderingDevice.UNIFORM_TYPE_IMAGE, binding, [texture])


## Multiplies what is there.
func _pipeline(format: int, samples: int) -> RID:
	var each := RDPipelineColorBlendStateAttachment.new()
	each.enable_blend = true
	each.src_color_blend_factor = RenderingDevice.BLEND_FACTOR_DST_COLOR
	each.dst_color_blend_factor = RenderingDevice.BLEND_FACTOR_ZERO
	each.src_alpha_blend_factor = RenderingDevice.BLEND_FACTOR_ZERO
	each.dst_alpha_blend_factor = RenderingDevice.BLEND_FACTOR_ONE
	var blend := RDPipelineColorBlendState.new()
	blend.attachments = [each]
	var multi := RDPipelineMultisampleState.new()
	# Both lists count 1, 2, 4, 8 samples
	multi.sample_count = samples as RenderingDevice.TextureSamples
	return _rd.render_pipeline_create(_draw, format, RenderingDevice.INVALID_FORMAT_ID,
		RenderingDevice.RENDER_PRIMITIVE_TRIANGLES, RDPipelineRasterizationState.new(), multi,
		RDPipelineDepthStencilState.new(), blend)
