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

## Refractive index of seawater
const SEAWATER_INDEX := 1.34
## Speed of the ripples (m/s): that of the slowest waves on water, where gravity and surface tension meet
const RIPPLE_SPEED := 0.23
## How fast ripples die down (1/s), and how many texels the glass damps them more; by eye
const RIPPLE_DAMPING := 1.2
const GLASS_TEXELS := 3.0
## Time that the ripples make up for at most in a frame (s)
const MOST_RIPPLE_S := 0.04
## Repeat of the clock of the ripples' noise (s), so that it keeps its precision
const NOISE_CLOCK_S := 1000.0
## Focused light: the least that a beam narrows to, and the brightest it gets
const NARROWEST_BEAM := 0.12
const BRIGHTEST := 6.0
## Directions of the lattice (D3Q19), and the work groups of the shaders
const DIRECTIONS := 19
const FLOW_GROUP := Vector3i(8, 4, 4)
const WAVE_GROUP := 8
## Steps of the flow that go to the GPU at once in a warm-up
const WARM_UP_BATCH := 64
## Light from flatter than this does not get into the water in a way worth drawing
const FLATTEST := 0.05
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
	_wave_acc = _wave_acc + delta if keep_up else minf(_wave_acc + delta, MOST_RIPPLE_S)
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
		var batch: int = min(WARM_UP_BATCH, steps - done)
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
## into the water (Snell): horizontal offset per metre of depth.
func set_light_direction(dir: Vector3) -> void:
	var d := dir.normalized()
	if d.y > -FLATTEST:
		return
	var horiz := Vector2(d.x, d.z)
	var sin_w := horiz.length() / SEAWATER_INDEX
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
	f_bytes.resize(DIRECTIONS * _n * 4)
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
			ComputeKit.uniform(SB, 0, [pair[0]]), ComputeKit.uniform(SB, 1, [pair[1]]), ComputeKit.uniform(SB, 2, [cells]),
			ComputeKit.uniform(SB, 3, [act]), ComputeKit.uniform(SB, 4, [init]), ComputeKit.uniform(IMG, 5, [_vel_tex]),
			ComputeKit.uniform(SB, 6, [canopy]),
		], lbm_shader, 0)
		_lbm_sets.append(set)

	var s_bytes := PackedByteArray()
	# Height and its speed
	s_bytes.resize(_wave_grid.x * _wave_grid.y * 2 * 4)
	var s_a := _buffer(s_bytes)
	var s_b := _buffer(s_bytes)
	_wave_sets.clear()
	for pair in [[s_a, s_b], [s_b, s_a]]:
		var set := _rd.uniform_set_create([
			ComputeKit.uniform(SB, 0, [pair[0]]), ComputeKit.uniform(SB, 1, [pair[1]]),
			ComputeKit.uniform(SMP, 2, [sampler, _vel_tex]), ComputeKit.uniform(IMG, 3, [_surf_tex]),
		], wave_shader, 0)
		_wave_sets.append(set)
	_caustic_set = _rd.uniform_set_create([
		ComputeKit.uniform(SMP, 0, [sampler, _surf_tex]), ComputeKit.uniform(IMG, 1, [_caustic_tex]),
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


## `mode`: 0 = step, 1 = fill in the flow it starts from
func _lbm_dispatch(steps: int, mode: int) -> void:
	var dx: float = _setup["dx"]
	var u_scale: float = _setup["u_scale"]
	var omega: float = _wave.get("omega", 0.0)
	var v_amp := float(_wave.get("amplitude_m", 0.0)) * omega / u_scale
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _lbm_pipeline)
	for s in range(steps):
		if s > 0:
			_rd.compute_list_add_barrier(cl)
		# Lid velocity at this step's time (the water clock was advanced for the whole batch).
		var v_lid := v_amp * sin(omega * (_lbm_time + s * _dt))
		var push := ComputeKit.push([_dims.x, _dims.y, _dims.z, mode], [
			_setup["tau0"], _setup["cs"], u_scale, dx * dx / _dt,
			v_lid, float(_wave.get("k", 0.0)) * dx, _wave_axis(), 0.0,
		] + Array(_pump_scales))
		_rd.compute_list_bind_uniform_set(cl, _lbm_sets[_parity], 0)
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(cl, ComputeKit.groups(_dims.x, FLOW_GROUP.x),
			ComputeKit.groups(_dims.y, FLOW_GROUP.y), ComputeKit.groups(_dims.z, FLOW_GROUP.z))
		_parity = 1 - _parity
	_rd.compute_list_end()
	_lbm_time += steps * _dt


## Which way the wave of the wave box runs: 0 = along X, 1 = along Z
func _wave_axis() -> float:
	return 1.0 if _wave.get("along_z", false) else 0.0


func _run(steps: int, wave_steps: int) -> void:
	if _rd == null or _lbm_sets.is_empty():
		return
	_rd.capture_timestamp(FpsMeter.WATER_FROM)
	if steps > 0:
		_lbm_dispatch(steps, 0)
	if wave_steps > 0:
		if _plant != null:
			_plant.run(wave_steps, _wave_dt, _setup)
		_wave_dispatch(wave_steps)
		_caustic_dispatch()
	_rd.capture_timestamp(FpsMeter.WATER_TO)


func _wave_dispatch(wave_steps: int) -> void:
	var origin: Vector3 = _setup["origin"]
	var dx: float = _setup["dx"]
	var height := _dims.y * dx
	var surf_y: float = _setup["water_surface_y"]
	# Middles of the two layers of cells under the surface, as shares of the height
	var v_lid := (surf_y - origin.y - 0.5 * dx) / height
	var v_sub := (surf_y - origin.y - 1.5 * dx) / height
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _wave_pipeline)
	for s in range(wave_steps):
		if s > 0:
			_rd.compute_list_add_barrier(cl)
		_wave_seed += 1
		_wave_time += _wave_dt
		var last := 1 if s == wave_steps - 1 else 0
		var push := ComputeKit.push([_wave_grid.x, _wave_grid.y, _wave_seed, last], [
			wave_dx, _wave_dt, RIPPLE_SPEED, RIPPLE_DAMPING,
			v_sub, v_lid, kinematic_gain, turbulence_gain,
			1.0 / (float(_setup["cs"]) * dx), gravity_restoring, GLASS_TEXELS, fmod(_wave_time, NOISE_CLOCK_S),
			_wave_eta_scale(_lbm_time), float(_wave.get("k", 0.0)), _wave_axis(), 0.0,
		])
		_rd.compute_list_bind_uniform_set(cl, _wave_sets[_wave_parity], 0)
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(
			cl, ComputeKit.groups(_wave_grid.x, WAVE_GROUP), ComputeKit.groups(_wave_grid.y, WAVE_GROUP), 1)
		_wave_parity = 1 - _wave_parity
	_rd.compute_list_end()


func _caustic_dispatch() -> void:
	var push := ComputeKit.push([_wave_grid.x, _wave_grid.y, caustic_slices, 0], [
		_setup["tank_x"], _setup["tank_z"], caustic_depth, tan(source_half_angle),
		1.0 - 1.0 / SEAWATER_INDEX, NARROWEST_BEAM, BRIGHTEST, 0.0,
	])
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _caustic_pipeline)
	_rd.compute_list_bind_uniform_set(cl, _caustic_set, 0)
	_rd.compute_list_set_push_constant(cl, push, push.size())
	_rd.compute_list_dispatch(cl, ComputeKit.groups(_wave_grid.x, WAVE_GROUP),
		ComputeKit.groups(_wave_grid.y, WAVE_GROUP), caustic_slices)
	_rd.compute_list_end()


## Debug statistics of the live fields (reads back from the GPU: slow).
func debug_stats() -> Dictionary:
	var out := {}
	RenderingServer.call_on_render_thread(_debug_stats.bind(out))
	RenderingServer.force_sync()
	return out


## One channel of texel `i` in the bytes of a 16-bit texture
static func _channel(bytes: PackedByteArray, i: int, channel: int) -> float:
	return bytes.decode_half(i * ComputeKit.TEXEL_BYTES + channel * ComputeKit.HALF_BYTES)


static func _velocity(bytes: PackedByteArray, i: int) -> Vector3:
	return Vector3(_channel(bytes, i, 0), _channel(bytes, i, 1), _channel(bytes, i, 2))


func _debug_stats(out: Dictionary) -> void:
	var raw := _rd.texture_get_data(_vel_tex, 0)
	var n := raw.size() / ComputeKit.TEXEL_BYTES
	var max_u := 0.0
	var sum_u := 0.0
	var max_nut := 0.0
	for i in range(n):
		var m := _velocity(raw, i).length()
		max_u = max(max_u, m)
		sum_u += m
		max_nut = max(max_nut, _channel(raw, i, 3))
	out["max_u"] = max_u
	out["mean_u"] = sum_u / max(n, 1)
	out["max_nut"] = max_nut
	var s := _rd.texture_get_data(_surf_tex, 0)
	var hmax := 0.0
	var slope := 0.0
	for i in range(s.size() / ComputeKit.TEXEL_BYTES):
		hmax = max(hmax, abs(_channel(s, i, 0)))
		slope = max(slope, abs(_channel(s, i, 1)))
	out["h_max"] = hmax
	out["slope_max"] = slope
	var c := _rd.texture_get_data(_caustic_tex, 0)
	var cmax := 0.0
	var csum := 0.0
	for i in range(c.size() / ComputeKit.TEXEL_BYTES):
		var v := _channel(c, i, 0)
		cmax = max(cmax, v)
		csum += v
	out["caustic_max"] = cmax
	out["caustic_mean"] = csum / max(c.size() / ComputeKit.TEXEL_BYTES, 1)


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
			var u := _velocity(raw, x + _dims.x * (iy + _dims.y * z))
			var m := clampf(u.length() / 0.06, 0.0, 1.0)
			img.set_pixel(x, z, Color(m, m * m, 0.5 * u.y / 0.02 + 0.5))
	img.save_png(prefix + "_vel.png")
	var s := _rd.texture_get_data(_surf_tex, 0)
	var si := Image.create(_wave_grid.x, _wave_grid.y, false, Image.FORMAT_RGB8)
	for z in range(_wave_grid.y):
		for x in range(_wave_grid.x):
			var h := _channel(s, x + _wave_grid.x * z, 0) / 0.0015 * 0.5 + 0.5
			si.set_pixel(x, z, Color(h, h, h))
	si.save_png(prefix + "_surf.png")
	var c := _rd.texture_get_data(_caustic_tex, 0)
	for k in [1, 20, caustic_slices - 1]:
		var ci := Image.create(_wave_grid.x, _wave_grid.y, false, Image.FORMAT_RGB8)
		for z in range(_wave_grid.y):
			for x in range(_wave_grid.x):
				var v := _channel(c, x + _wave_grid.x * (z + _wave_grid.y * k), 0) / 3.0
				ci.set_pixel(x, z, Color(v, v, v))
		ci.save_png(prefix + "_caustic%d.png" % k)
