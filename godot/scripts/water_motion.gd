class_name WaterMotion
extends Node
## Live water motion on the GPU.
##
## Runs the simulation's lattice-Boltzmann LES (same lattice, collision and pump jets) every frame
## as a compute shader, so the water keeps its eddies instead of a frozen time average. On top of
## it a ripple field for the surface and the caustics it casts. Results are published as global
## shader uniforms that any material can sample:
## - `water_velocity` (sampler3D): xyz velocity in m/s, w eddy viscosity in m^2/s, over the box
##   `water_box_min` .. `water_box_min + water_box_size`;
## - `water_surface` (sampler2D): r height (m), g/b slope, a eddy viscosity under the lid;
## - `water_caustics` (sampler3D): r relative irradiance; slice coordinate is
##   sqrt(depth / `water_caustic_depth`).
## Everything is created and run on the render thread (main rendering device).

signal ready_changed(is_ready: bool)

## Lattice refinement relative to the simulation's 1 cm grid (2 = 5 mm cells, 8x the cells).
@export var refine: int = 1
## Upper bound on LBM steps per frame; below real time the water runs in slow motion.
@export var max_steps_per_frame: int = 24
## Never run in slow motion, however long a frame takes (films).
var keep_up := false
var paused := false
## Ripple grid spacing (m).
@export var wave_dx: float = 0.00125
@export var caustic_slices: int = 24
## Deepest caustic slice (m below the surface).
@export var caustic_depth: float = 0.34
## Apparent half-angle of the light source (rad); blurs caustics with depth.
@export var source_half_angle: float = 0.01
## Ripple forcing gains (see surface_waves.glsl).
@export var kinematic_gain: float = 18.0
@export var turbulence_gain: float = 120.0
## Gravity restoring (1/s^2): g * k for ~10 cm waves, beyond the single-speed regime.
@export var gravity_restoring: float = 600.0

var is_ready: bool = false
var _published: bool = false
## Simulated seconds of water per real second over the last frames (1 = real time).
var realtime_ratio: float = 0.0
var water_time_s: float = 0.0

# Plant moved by this water, if any
var _plant: PlantSway
var _sampler: RID

var _rd: RenderingDevice
var _setup: Dictionary
var _n: int = 0
var _dims: Vector3i
var _dt: float = 0.0
var _acc: float = 0.0
var _parity: int = 0
## As in `lbm_step.glsl` (TankConfig::MOST_PUMPS)
const MOST_PUMPS := 8
var _pump_scales := PackedFloat32Array([1, 1, 1, 1, 1, 1, 1, 1])
# Wave box standing wave (empty = none): amplitude_m, k, omega, along_z
var _wave: Dictionary = {}

var _rids: Array[RID] = []
var _lbm_pipeline: RID
var _wave_pipeline: RID
var _caustic_pipeline: RID
var _lbm_sets: Array[RID] = []
# Buffers that change as corals grow and sand moves, by their key in the setup
var _shape_buffers: Dictionary = {}
var _wave_sets: Array[RID] = []
var _caustic_set: RID
var _vel_tex: RID
var _surf_tex: RID
var _caustic_tex: RID
var _wave_grid: Vector2i
var _wave_parity: int = 0
var _wave_seed: int = 1
var _wave_dt: float = 0.0025
var _wave_acc: float = 0.0
var _wave_time: float = 0.0
var _lbm_time: float = 0.0

var _vel_texture: Texture3DRD
var _surf_texture: Texture2DRD
var _caustic_texture: Texture3DRD


## Materials sample the global textures even before (or without) live water: give them
## harmless 1-texel placeholders (zero velocity, flat surface, unit irradiance).
static var _placeholders: Array[Texture] = []


static func set_placeholder_globals() -> void:
	var one := Image.create(1, 1, false, Image.FORMAT_RGBAH)
	one.set_pixel(0, 0, Color(1, 0, 0, 0))
	var zero := Image.create(1, 1, false, Image.FORMAT_RGBAH)
	zero.set_pixel(0, 0, Color(0, 0, 0, 0))
	var vel := ImageTexture3D.new()
	vel.create(Image.FORMAT_RGBAH, 1, 1, 1, false, [zero])
	var caus := ImageTexture3D.new()
	caus.create(Image.FORMAT_RGBAH, 1, 1, 1, false, [one])
	var surf := ImageTexture.create_from_image(zero)
	# The server only holds RIDs: keep the resources alive.
	_placeholders = [vel, caus, surf]
	RenderingServer.global_shader_parameter_set("water_velocity", vel)
	RenderingServer.global_shader_parameter_set("water_caustics", caus)
	RenderingServer.global_shader_parameter_set("water_surface", surf)
	RenderingServer.global_shader_parameter_set("water_motion_on", 0.0)


static func supported() -> bool:
	return RenderingServer.get_rendering_device() != null


## (Re)build from `ReefController.live_flow_setup(refine)`. Returns false if unsupported.
func start(setup: Dictionary) -> bool:
	if setup.is_empty() or not supported():
		return false
	stop()
	_setup = setup
	_wave = setup.get("wave", {})
	_dims = Vector3i(setup["nx"], setup["ny"], setup["nz"])
	_n = _dims.x * _dims.y * _dims.z
	_dt = setup["dt"]
	# The flow it starts from is that at the start of the pumps' cycle
	water_time_s = 0.0
	_wave_grid = Vector2i(
		int(round(float(setup["tank_x"]) / wave_dx)), int(round(float(setup["tank_z"]) / wave_dx))
	)
	_published = false
	RenderingServer.call_on_render_thread(_create_resources)
	is_ready = true
	# Publish a frame later: the RD-backed textures are not usable by materials in the frame
	# they are created in.
	get_tree().process_frame.connect(_try_publish, CONNECT_ONE_SHOT)
	ready_changed.emit(true)
	return true


## Take in how the tank has changed (`ReefController.poll_live_shape`): the water goes on and finds
## its way around grown corals and moved sand.
func follow(shape: Dictionary) -> void:
	if shape.is_empty() or not is_ready:
		return
	RenderingServer.call_on_render_thread(_update_shape.bind(shape))


func _try_publish() -> void:
	if not _published and _vel_texture != null:
		_publish_globals()
		if _plant != null:
			_plant.publish()
		_published = true


## Let this water move a plant. Call again when the plant is first planted or taken out.
func attach_plant(plant: PlantSway) -> void:
	_plant = plant
	if not is_ready:
		return
	plant.unpublish()
	RenderingServer.call_on_render_thread(_create_plant)
	get_tree().process_frame.connect(func():
		if is_ready:
			plant.publish(), CONNECT_ONE_SHOT)


func stop() -> void:
	if not is_ready:
		return
	is_ready = false
	# Point materials back at the placeholders before the GPU textures go away.
	set_placeholder_globals()
	if _plant != null:
		_plant.unpublish()
	_published = false
	RenderingServer.call_on_render_thread(_free_resources)
	ready_changed.emit(false)


func _exit_tree() -> void:
	stop()


## Advance the water by `delta` real seconds (bounded by `max_steps_per_frame`
## unless `keep_up`).
func advance(delta: float) -> void:
	if not is_ready or paused:
		return
	_acc = _acc + delta if keep_up else minf(_acc + delta, _dt * max_steps_per_frame)
	var steps := int(floor(_acc / _dt))
	_acc -= steps * _dt
	_wave_acc = _wave_acc + delta if keep_up else minf(_wave_acc + delta, 0.04)
	var wave_steps := int(floor(_wave_acc / _wave_dt))
	_wave_acc -= wave_steps * _wave_dt
	water_time_s += steps * _dt
	if delta > 0.0:
		realtime_ratio = lerpf(realtime_ratio, steps * _dt / delta, 0.05)
	_update_pump_scales()
	RenderingServer.call_on_render_thread(_run.bind(steps, wave_steps))


## Run `seconds` of water time right away (for screenshots and tests).
func warm_up(seconds: float) -> void:
	if not is_ready:
		return
	var steps := int(ceil(seconds / _dt))
	var done := 0
	while done < steps:
		var batch: int = min(64, steps - done)
		water_time_s += batch * _dt
		_update_pump_scales()
		var wave_steps := int(round(batch * _dt / _wave_dt))
		RenderingServer.call_on_render_thread(_run.bind(batch, wave_steps))
		done += batch
	RenderingServer.force_sync()


## Share of the full flow of a pump at time `t` (s), as `PumpSchedule::flow_at`.
static func pump_flow_at(pump: Dictionary, t: float) -> float:
	if pump["mode"] == "steady":
		return 1.0
	var period: float = pump["period_s"]
	var since := fposmod(t - float(pump["start_s"]), period)
	var up := 1.0
	if pump["mode"] == "sine":
		up = 0.5 - 0.5 * cos(TAU * since / period)
	elif float(pump["on_s"]) < period:
		var on: float = pump["on_s"]
		var ramp: float = maxf(pump["ramp_s"], 1e-6)
		up = minf(since / ramp, 1.0) if since < on else 1.0 - minf((since - on) / ramp, 1.0)
	return lerpf(pump["low"], 1.0, up)


func _update_pump_scales() -> void:
	var pumps: Array = _setup.get("pumps", [])
	for i in mini(pumps.size(), MOST_PUMPS):
		# Thrust goes with the square of the flow
		_pump_scales[i] = pump_flow_at(pumps[i], water_time_s) ** 2


func _publish_globals() -> void:
	var origin: Vector3 = _setup["origin"]
	var dx: float = _setup["dx"]
	RenderingServer.global_shader_parameter_set("water_box_min", origin)
	RenderingServer.global_shader_parameter_set("water_box_size", Vector3(_dims) * dx)
	RenderingServer.global_shader_parameter_set("water_surface_y", float(_setup["water_surface_y"]))
	RenderingServer.global_shader_parameter_set("water_caustic_depth", caustic_depth)
	RenderingServer.global_shader_parameter_set(
		"water_tank_xz", Vector2(_setup["tank_x"], _setup["tank_z"])
	)
	RenderingServer.global_shader_parameter_set("water_velocity", _vel_texture)
	RenderingServer.global_shader_parameter_set("water_surface", _surf_texture)
	RenderingServer.global_shader_parameter_set("water_caustics", _caustic_texture)
	RenderingServer.global_shader_parameter_set("water_motion_on", 1.0)


## Change the wave box without restarting the water (Dictionary from ReefController.set_wavebox).
func set_wave(wave: Dictionary) -> void:
	_wave = wave


## Wave box surface elevation amplitude now (m), times cos(k s): eta = this * cos(k s).
func _wave_eta_scale(t: float) -> float:
	if _wave.is_empty():
		return 0.0
	return -float(_wave["amplitude_m"]) * cos(float(_wave["omega"]) * t)


## Direction light travels in air (world space). Caustics are looked up along the ray refracted
## into the water (Snell, n = 1.34): horizontal offset per metre of depth.
func set_light_direction(dir: Vector3) -> void:
	var d := dir.normalized()
	if d.y > -0.05:
		return
	var horiz := Vector2(d.x, d.z)
	var sin_w := horiz.length() / 1.34
	var cos_w := sqrt(1.0 - sin_w * sin_w)
	var shift := Vector2.ZERO if horiz.length() < 1e-6 else horiz.normalized() * (sin_w / cos_w)
	RenderingServer.global_shader_parameter_set("water_caustic_shift", shift)


# --- render thread ---------------------------------------------------------------------------

func _shader(path: String) -> RID:
	var file: RDShaderFile = load(path)
	var shader := _rd.shader_create_from_spirv(file.get_spirv())
	_rids.append(shader)
	return shader


func _buffer(bytes: PackedByteArray) -> RID:
	var rid := _rd.storage_buffer_create(bytes.size(), bytes)
	_rids.append(rid)
	return rid


func _texture(type: int, size: Vector3i) -> RID:
	var fmt := RDTextureFormat.new()
	fmt.texture_type = type
	fmt.format = RenderingDevice.DATA_FORMAT_R16G16B16A16_SFLOAT
	fmt.width = size.x
	fmt.height = size.y
	fmt.depth = size.z
	fmt.usage_bits = (
		RenderingDevice.TEXTURE_USAGE_SAMPLING_BIT
		| RenderingDevice.TEXTURE_USAGE_STORAGE_BIT
		| RenderingDevice.TEXTURE_USAGE_CAN_UPDATE_BIT
		| RenderingDevice.TEXTURE_USAGE_CAN_COPY_TO_BIT
		| RenderingDevice.TEXTURE_USAGE_CAN_COPY_FROM_BIT
	)
	var rid := _rd.texture_create(fmt, RDTextureView.new(), [])
	_rd.texture_clear(rid, Color(0, 0, 0, 0), 0, 1, 0, 1)
	return rid


func _uniform(type: int, binding: int, ids: Array) -> RDUniform:
	var u := RDUniform.new()
	u.uniform_type = type
	u.binding = binding
	for id in ids:
		u.add_id(id)
	return u


func _create_resources() -> void:
	_rd = RenderingServer.get_rendering_device()
	var lbm_shader := _shader("res://shaders/compute/lbm_step.glsl")
	var wave_shader := _shader("res://shaders/compute/surface_waves.glsl")
	var caustic_shader := _shader("res://shaders/compute/caustics.glsl")
	_lbm_pipeline = _rd.compute_pipeline_create(lbm_shader)
	_wave_pipeline = _rd.compute_pipeline_create(wave_shader)
	_caustic_pipeline = _rd.compute_pipeline_create(caustic_shader)
	_rids.append_array([_lbm_pipeline, _wave_pipeline, _caustic_pipeline])

	var f_bytes := PackedByteArray()
	f_bytes.resize(19 * _n * 4)
	var f_a := _buffer(f_bytes)
	var f_b := _buffer(f_bytes)
	var cells := _buffer(_setup["cells"])
	var act := _buffer(_setup["actuators"])
	var canopy := _buffer(_setup["canopy"])
	_shape_buffers = {"cells": cells, "actuators": act, "canopy": canopy}
	var init := _buffer(_setup["init_velocity"])
	_vel_tex = _texture(RenderingDevice.TEXTURE_TYPE_3D, _dims)
	_surf_tex = _texture(RenderingDevice.TEXTURE_TYPE_2D, Vector3i(_wave_grid.x, _wave_grid.y, 1))
	_caustic_tex = _texture(
		RenderingDevice.TEXTURE_TYPE_3D, Vector3i(_wave_grid.x, _wave_grid.y, caustic_slices)
	)
	var sampler_state := RDSamplerState.new()
	sampler_state.mag_filter = RenderingDevice.SAMPLER_FILTER_LINEAR
	sampler_state.min_filter = RenderingDevice.SAMPLER_FILTER_LINEAR
	sampler_state.repeat_u = RenderingDevice.SAMPLER_REPEAT_MODE_CLAMP_TO_EDGE
	sampler_state.repeat_v = RenderingDevice.SAMPLER_REPEAT_MODE_CLAMP_TO_EDGE
	sampler_state.repeat_w = RenderingDevice.SAMPLER_REPEAT_MODE_CLAMP_TO_EDGE
	var sampler := _rd.sampler_create(sampler_state)
	_rids.append(sampler)
	_sampler = sampler

	const SB := RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
	const IMG := RenderingDevice.UNIFORM_TYPE_IMAGE
	const SMP := RenderingDevice.UNIFORM_TYPE_SAMPLER_WITH_TEXTURE
	_lbm_sets.clear()
	for pair in [[f_a, f_b], [f_b, f_a]]:
		var set := _rd.uniform_set_create([
			_uniform(SB, 0, [pair[0]]), _uniform(SB, 1, [pair[1]]), _uniform(SB, 2, [cells]),
			_uniform(SB, 3, [act]), _uniform(SB, 4, [init]), _uniform(IMG, 5, [_vel_tex]),
			_uniform(SB, 6, [canopy]),
		], lbm_shader, 0)
		_lbm_sets.append(set)

	var s_bytes := PackedByteArray()
	s_bytes.resize(_wave_grid.x * _wave_grid.y * 8)
	var s_a := _buffer(s_bytes)
	var s_b := _buffer(s_bytes)
	_wave_sets.clear()
	for pair in [[s_a, s_b], [s_b, s_a]]:
		var set := _rd.uniform_set_create([
			_uniform(SB, 0, [pair[0]]), _uniform(SB, 1, [pair[1]]),
			_uniform(SMP, 2, [sampler, _vel_tex]), _uniform(IMG, 3, [_surf_tex]),
		], wave_shader, 0)
		_wave_sets.append(set)
	_caustic_set = _rd.uniform_set_create([
		_uniform(SMP, 0, [sampler, _surf_tex]), _uniform(IMG, 1, [_caustic_tex]),
	], caustic_shader, 0)

	_vel_texture = Texture3DRD.new()
	_vel_texture.texture_rd_rid = _vel_tex
	_surf_texture = Texture2DRD.new()
	_surf_texture.texture_rd_rid = _surf_tex
	_caustic_texture = Texture3DRD.new()
	_caustic_texture.texture_rd_rid = _caustic_tex

	# Equilibrium populations at the cached mean flow.
	_parity = 0
	_lbm_dispatch(1, 1)
	_create_plant()


func _update_shape(shape: Dictionary) -> void:
	if _rd == null or _lbm_sets.is_empty():
		return
	for key in _shape_buffers:
		var bytes: PackedByteArray = shape[key]
		_rd.buffer_update(_shape_buffers[key], 0, bytes.size(), bytes)


func _create_plant() -> void:
	if _plant != null and _rd != null:
		_plant.create(_rd, _vel_tex, _sampler)


func _free_resources() -> void:
	if _rd == null:
		return
	_vel_texture = null
	_surf_texture = null
	_caustic_texture = null
	if _plant != null:
		_plant.free_gpu()
	# Uniform sets go with the resources they reference.
	for rid in [_vel_tex, _surf_tex, _caustic_tex]:
		if rid.is_valid():
			_rd.free_rid(rid)
	_rids.reverse()
	for rid in _rids:
		if rid.is_valid():
			_rd.free_rid(rid)
	_rids.clear()
	_lbm_sets.clear()
	_wave_sets.clear()
	_shape_buffers.clear()


func _lbm_dispatch(steps: int, mode: int) -> void:
	var push := PackedByteArray()
	push.resize(80)
	push.encode_s32(0, _dims.x)
	push.encode_s32(4, _dims.y)
	push.encode_s32(8, _dims.z)
	push.encode_s32(12, mode)
	var dx: float = _setup["dx"]
	push.encode_float(16, _setup["tau0"])
	push.encode_float(20, _setup["cs"])
	push.encode_float(24, _setup["u_scale"])
	push.encode_float(28, dx * dx / _dt)
	for i in MOST_PUMPS:
		push.encode_float(48 + 4 * i, _pump_scales[i])
	var omega: float = _wave.get("omega", 0.0)
	var v_amp: float = float(_wave.get("amplitude_m", 0.0)) * omega / float(_setup["u_scale"])
	push.encode_float(36, float(_wave.get("k", 0.0)) * dx)
	push.encode_float(40, 1.0 if _wave.get("along_z", false) else 0.0)
	var groups := Vector3i(ceili(_dims.x / 8.0), ceili(_dims.y / 4.0), ceili(_dims.z / 4.0))
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _lbm_pipeline)
	for s in range(steps):
		if s > 0:
			_rd.compute_list_add_barrier(cl)
		# Lid velocity at this step's time (the water clock was advanced for the whole batch).
		var t := _lbm_time + s * _dt
		push.encode_float(32, v_amp * sin(omega * t))
		_rd.compute_list_bind_uniform_set(cl, _lbm_sets[_parity], 0)
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(cl, groups.x, groups.y, groups.z)
		_parity = 1 - _parity
	_rd.compute_list_end()
	_lbm_time += steps * _dt


func _run(steps: int, wave_steps: int) -> void:
	if _rd == null or _lbm_sets.is_empty():
		return
	if steps > 0:
		_lbm_dispatch(steps, 0)
	if wave_steps <= 0:
		return
	if _plant != null:
		_plant.run(wave_steps, _wave_dt, _setup)
	var origin: Vector3 = _setup["origin"]
	var dx: float = _setup["dx"]
	var height := _dims.y * dx
	var surf_y: float = _setup["water_surface_y"]
	var v_lid := (surf_y - origin.y - 0.5 * dx) / height
	var v_sub := (surf_y - origin.y - 1.5 * dx) / height
	var push := PackedByteArray()
	push.resize(80)
	push.encode_s32(0, _wave_grid.x)
	push.encode_s32(4, _wave_grid.y)
	push.encode_float(16, wave_dx)
	push.encode_float(20, _wave_dt)
	push.encode_float(24, 0.23)
	push.encode_float(28, 1.2)
	push.encode_float(32, v_sub)
	push.encode_float(36, v_lid)
	push.encode_float(40, kinematic_gain)
	push.encode_float(44, turbulence_gain)
	push.encode_float(48, 1.0 / (float(_setup["cs"]) * dx))
	push.encode_float(52, gravity_restoring)
	push.encode_float(56, 3.0)
	var groups := Vector2i(ceili(_wave_grid.x / 8.0), ceili(_wave_grid.y / 8.0))
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _wave_pipeline)
	for s in range(wave_steps):
		if s > 0:
			_rd.compute_list_add_barrier(cl)
		_wave_seed += 1
		push.encode_s32(8, _wave_seed)
		push.encode_s32(12, 1 if s == wave_steps - 1 else 0)
		_wave_time += _wave_dt
		push.encode_float(60, fmod(_wave_time, 1000.0))
		push.encode_float(64, _wave_eta_scale(_lbm_time))
		push.encode_float(68, float(_wave.get("k", 0.0)))
		push.encode_float(72, 1.0 if _wave.get("along_z", false) else 0.0)
		_rd.compute_list_bind_uniform_set(cl, _wave_sets[_wave_parity], 0)
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(cl, groups.x, groups.y, 1)
		_wave_parity = 1 - _wave_parity
	_rd.compute_list_end()

	var cpush := PackedByteArray()
	cpush.resize(48)
	cpush.encode_s32(0, _wave_grid.x)
	cpush.encode_s32(4, _wave_grid.y)
	cpush.encode_s32(8, caustic_slices)
	cpush.encode_float(16, _setup["tank_x"])
	cpush.encode_float(20, _setup["tank_z"])
	cpush.encode_float(24, caustic_depth)
	cpush.encode_float(28, tan(source_half_angle))
	cpush.encode_float(32, 1.0 - 1.0 / 1.34)
	cpush.encode_float(36, 0.12)
	cpush.encode_float(40, 6.0)
	cl = _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _caustic_pipeline)
	_rd.compute_list_bind_uniform_set(cl, _caustic_set, 0)
	_rd.compute_list_set_push_constant(cl, cpush, cpush.size())
	_rd.compute_list_dispatch(cl, ceili(_wave_grid.x / 8.0), ceili(_wave_grid.y / 8.0), caustic_slices)
	_rd.compute_list_end()


## Debug statistics of the live fields (reads back from the GPU: slow).
func debug_stats() -> Dictionary:
	var out := {}
	RenderingServer.call_on_render_thread(_debug_stats.bind(out))
	RenderingServer.force_sync()
	return out


func _debug_stats(out: Dictionary) -> void:
	var raw := _rd.texture_get_data(_vel_tex, 0)
	var n := raw.size() / 8
	var max_u := 0.0
	var sum_u := 0.0
	var max_nut := 0.0
	for i in range(n):
		var ux := raw.decode_half(i * 8)
		var uy := raw.decode_half(i * 8 + 2)
		var uz := raw.decode_half(i * 8 + 4)
		var nt := raw.decode_half(i * 8 + 6)
		var m := sqrt(ux * ux + uy * uy + uz * uz)
		max_u = max(max_u, m)
		sum_u += m
		max_nut = max(max_nut, nt)
	out["max_u"] = max_u
	out["mean_u"] = sum_u / max(n, 1)
	out["max_nut"] = max_nut
	var s := _rd.texture_get_data(_surf_tex, 0)
	var hmax := 0.0
	var slope := 0.0
	for i in range(s.size() / 8):
		hmax = max(hmax, abs(s.decode_half(i * 8)))
		slope = max(slope, abs(s.decode_half(i * 8 + 2)))
	out["h_max"] = hmax
	out["slope_max"] = slope
	var c := _rd.texture_get_data(_caustic_tex, 0)
	var cmax := 0.0
	var csum := 0.0
	for i in range(c.size() / 8):
		var v := c.decode_half(i * 8)
		cmax = max(cmax, v)
		csum += v
	out["caustic_max"] = cmax
	out["caustic_mean"] = csum / max(c.size() / 8, 1)


## Debug: save |u| on the horizontal slice at height fraction `fy`, the surface height and the
## shallowest/deepest caustic slices as PNGs with the given path prefix.
func debug_dump(prefix: String, fy: float) -> void:
	RenderingServer.call_on_render_thread(_debug_dump.bind(prefix, fy))
	RenderingServer.force_sync()


func _debug_dump(prefix: String, fy: float) -> void:
	var raw := _rd.texture_get_data(_vel_tex, 0)
	var iy := clampi(int(fy * _dims.y), 0, _dims.y - 1)
	var img := Image.create(_dims.x, _dims.z, false, Image.FORMAT_RGB8)
	for z in range(_dims.z):
		for x in range(_dims.x):
			var o: int = (x + _dims.x * (iy + _dims.y * z)) * 8
			var ux := raw.decode_half(o)
			var uy := raw.decode_half(o + 2)
			var uz := raw.decode_half(o + 4)
			var m: float = clamp(sqrt(ux * ux + uy * uy + uz * uz) / 0.06, 0.0, 1.0)
			img.set_pixel(x, z, Color(m, m * m, 0.5 * uy / 0.02 + 0.5))
	img.save_png(prefix + "_vel.png")
	var s := _rd.texture_get_data(_surf_tex, 0)
	var si := Image.create(_wave_grid.x, _wave_grid.y, false, Image.FORMAT_RGB8)
	for z in range(_wave_grid.y):
		for x in range(_wave_grid.x):
			var o: int = (x + _wave_grid.x * z) * 8
			var h: float = s.decode_half(o) / 0.0015 * 0.5 + 0.5
			si.set_pixel(x, z, Color(h, h, h))
	si.save_png(prefix + "_surf.png")
	var c := _rd.texture_get_data(_caustic_tex, 0)
	for k in [1, 20, caustic_slices - 1]:
		var ci := Image.create(_wave_grid.x, _wave_grid.y, false, Image.FORMAT_RGB8)
		for z in range(_wave_grid.y):
			for x in range(_wave_grid.x):
				var o: int = (x + _wave_grid.x * (z + _wave_grid.y * k)) * 8
				var v: float = c.decode_half(o) / 3.0
				ci.set_pixel(x, z, Color(v, v, v))
		ci.save_png(prefix + "_caustic%d.png" % k)
