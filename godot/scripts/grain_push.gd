class_name GrainPush
extends RefCounted
## Lets the graphics card move the pebbles that animals push (shaders/compute/loose_grains.glsl). `grain_card.rs` tells
## it what to do for every picture, and is told where the grains lie once the card has got to it.

## As in the shader and grain_card.rs
const MOST := 4096
const IN_CELL := 48
const BESIDE := 32
const NEWS := 8192
const MOST_ANIMALS := 128
const MOST_PARTS := 1024
const LAID_BYTES := 80
const PART_BYTES := 80
const ANIMAL_BYTES := 32
const GROUP := 64
## Steps a second, and the longest time and most steps for a picture
const STEPS_PER_S := 480.0
const LONGEST_S := 1.0 / 30.0
## Passes of the shader
enum { TAKE, CLEAR, SORT, WAKE, MEET, PREDICT, SOLVE, FINISH, TELL }

## Gets the number of a picture and its bytes
var hear: Callable
var _rd: RenderingDevice
var _rids: Array[RID] = []
var _buffers := {}
var _pipeline: RID
var _set: RID
var _slots := 0
var _cells := 0
var _rock := {}
var _tank := Vector2.ZERO

func _init(hear_: Callable) -> void:
	hear = hear_

## Whether this graphics card is fast enough to do it unasked.
static func fits() -> bool:
	return (WaterMotion.supported()
		and RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_DISCRETE_GPU)

## Another tank: how wide it is (x, z; m), 0 without glass, and its rock (`ReefController.rock_distance_grid`).
func set_tank(tank: Vector2, rock: Dictionary) -> void:
	_tank = tank
	_rock = rock
	RenderingServer.call_on_render_thread(_free)

## Do what `orders` say (`Card::orders`) for `delta` seconds.
func run(orders: Dictionary, delta: float) -> void:
	if not orders.is_empty():
		RenderingServer.call_on_render_thread(_run.bind(orders, delta))

## Call this before the viewer closes: what the card has yet to tell must not come once the scripts are gone.
func stop() -> void:
	RenderingServer.call_on_render_thread(_finish)

# --- render thread ---------------------------------------------------------------------------

func _create(slots: int) -> void:
	_rd = RenderingServer.get_rendering_device()
	_slots = slots
	_cells = nearest_po2(maxi(slots / 4, 4096))
	var shader := _rd.shader_create_from_spirv(load("res://shaders/compute/loose_grains.glsl").get_spirv())
	_pipeline = _rd.compute_pipeline_create(shader)
	_rids = [shader, _pipeline]
	var rock: PackedFloat32Array = _rock.get("values", PackedFloat32Array([0.0]))
	var sizes := {
		"at": 16 * slots, "turn": 16 * slots, "half": 16 * slots, "speed": 16 * slots, "spin": 16 * slots,
		"near": 16 * slots, "was": 32 * MOST, "fix": 32 * MOST, "count": 4 * _cells, "ids": 4 * IN_CELL * _cells,
		"awake": 4 + 4 * MOST, "beside": 4 * BESIDE * MOST, "news": LAID_BYTES * NEWS,
		"parts": PART_BYTES * MOST_PARTS, "animals": ANIMAL_BYTES * MOST_ANIMALS, "rock": 4 * rock.size(),
		"told": 16 + 32 * MOST,
	}
	var uniforms: Array[RDUniform] = []
	_buffers.clear()
	for what: String in sizes:
		var bytes := rock.to_byte_array() if what == "rock" else PackedByteArray()
		bytes.resize(sizes[what])
		var buffer := _rd.storage_buffer_create(bytes.size(), bytes)
		_rids.append(buffer)
		_buffers[what] = buffer
		uniforms.append(ComputeKit.uniform(RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER, uniforms.size(), [buffer]))
	_set = _rd.uniform_set_create(uniforms, shader, 0)

func _finish() -> void:
	if _slots > 0:
		# This waits for all pictures, and with that for what was asked for in them
		_rd.buffer_get_data(_buffers["told"], 0, 16)
	_free()

func _free() -> void:
	_slots = 0
	# The uniform set goes with its buffers
	_rids.reverse()
	for rid in _rids:
		_rd.free_rid(rid)
	_rids.clear()

func _run(orders: Dictionary, delta: float) -> void:
	# The tank may have gone in the meantime, and all its grains with it
	if orders["slots"] != _slots:
		_free()
		_create(orders["slots"])
	for what: String in ["news", "parts", "animals"]:
		var bytes: PackedByteArray = orders[what]
		if not bytes.is_empty():
			_rd.buffer_update(_buffers[what], 0, bytes.size(), bytes)
	delta = clampf(delta, 0.0, LONGEST_S)
	var steps := maxi(roundi(delta * STEPS_PER_S), 1)
	_rd.capture_timestamp(FpsMeter.GRAINS_FROM)
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _pipeline)
	_rd.compute_list_bind_uniform_set(cl, _set, 0)
	var size: Vector3i = _rock.get("size", Vector3i.ZERO)
	var pass_over := func(what: int, count: int, step := 0) -> void:
		var push := ComputeKit.push(
			[what, _slots, orders["news_n"], orders["animals_n"], size.x, size.y, size.z, _cells],
			[1000.0 * _tank.x, 1000.0 * _tank.y, 10.0, delta / steps,
			step / float(steps), (step + 1) / float(steps), 0.0, 0.0])
		_rd.compute_list_set_push_constant(cl, push, push.size())
		_rd.compute_list_dispatch(cl, ComputeKit.groups(count, GROUP), 1, 1)
		_rd.compute_list_add_barrier(cl)
	if orders["news_n"] > 0:
		pass_over.call(TAKE, orders["news_n"])
	pass_over.call(CLEAR, _cells)
	pass_over.call(SORT, _slots)
	pass_over.call(WAKE, _slots)
	pass_over.call(MEET, MOST)
	if delta > 0.0:
		for step in steps:
			for what: int in [PREDICT, SOLVE, FINISH]:
				pass_over.call(what, MOST, step)
	pass_over.call(TELL, MOST)
	_rd.compute_list_end()
	_rd.capture_timestamp(FpsMeter.GRAINS_TO)
	var picture: int = orders["picture"]
	_rd.buffer_get_data_async(_buffers["told"], func(bytes: PackedByteArray): hear.call_deferred(picture, bytes))
