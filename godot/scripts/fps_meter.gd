class_name FpsMeter
extends Node
## How fast the viewer draws, and whether the graphics card or the processor holds it up. With `--measure-fps S` it
## prints that for S seconds of a tank that is ready, then quits. Run Godot with `--disable-vsync` for that, or it waits
## for the screen.

## How often it is counted again (s)
const EVERY_S := 0.5
## Names of the timestamps around the live water, among those of the frame
const WATER_FROM := "water from"
const WATER_TO := "water to"
## The same for the pebbles
const GRAINS_FROM := "grains from"
const GRAINS_TO := "grains to"

## Still pictures and films want no numbers in them
var shown := true
## Seconds to measure, from the command line
var measure_s := 0.0
var _viewer: Node3D
var _label: Label
var _rd := RenderingServer.get_rendering_device()
var _sums := {}
var _frames := 0
var _longest := 0.0
var _last_us := 0
var _since_us := 0
var _began_us := 0
var _scripts_ms := 0.0

func _init(viewer: Node3D, label: Label) -> void:
	name = "FpsMeter"
	_viewer = viewer
	_label = label

func _ready() -> void:
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	get_tree().process_frame.connect(func(): _began_us = Time.get_ticks_usec())
	RenderingServer.frame_pre_draw.connect(func(): _scripts_ms = 0.001 * (Time.get_ticks_usec() - _began_us))
	RenderingServer.frame_post_draw.connect(_count)
	forget()
	if measure_s > 0.0:
		_measure()

func _process(_delta: float) -> void:
	_label.get_parent().visible = shown
	if measure_s <= 0.0 and has(EVERY_S):
		_label.text = in_words(counted())
		forget()

## Start to count afresh.
func forget() -> void:
	_sums = {"picture": 0.0, "water": 0.0, "grains": 0.0, "scripts": 0.0, "drawing": 0.0}
	_frames = 0
	_longest = 0.0
	_last_us = Time.get_ticks_usec()
	_since_us = _last_us

## What was counted since `forget`: `fps`, then in ms the frame, the longest of them, the work of the graphics card (the
## `picture`, and the live `water` and the pushed `grains` that it computes) and of the processor (`scripts`, and `drawing`).
func counted() -> Dictionary:
	var n := maxi(_frames, 1)
	var ms := 0.001 * (_last_us - _since_us) / n
	var out := {"fps": 1000.0 / maxf(ms, 1e-3), "frame": ms, "longest": _longest}
	for key: String in _sums:
		out[key] = _sums[key] / n
	return out

## Whether `seconds` have been counted, and a frame at least.
func has(seconds: float) -> bool:
	return _frames > 0 and _last_us - _since_us >= 1e6 * seconds

static func in_words(c: Dictionary) -> String:
	return "%.0f fps   longest frame %.0f ms   graphics card %.1f ms   processor %.1f ms" % [
		c["fps"], c["longest"], c["picture"] + c["water"] + c["grains"], c["scripts"] + c["drawing"]]

func _measure() -> void:
	while not _viewer.is_settled():
		if _viewer.has_no_tank():
			get_tree().quit(1)
			return
		await get_tree().process_frame
	# The times of the graphics card come some frames late
	for i in 60:
		await get_tree().process_frame
	forget()
	while not has(measure_s):
		await get_tree().process_frame
	var c := counted()
	print("%s\npicture %.1f ms, water %.1f ms, pebbles %.2f ms, scripts %.1f ms, drawing %.1f ms, at %s" % [in_words(c),
		c["picture"], c["water"], c["grains"], c["scripts"], c["drawing"], get_viewport().get_visible_rect().size])
	get_tree().quit()

func _count() -> void:
	var t := Time.get_ticks_usec()
	_longest = maxf(_longest, 0.001 * (t - _last_us))
	_last_us = t
	_frames += 1
	var vp := get_viewport().get_viewport_rid()
	_sums["picture"] += RenderingServer.viewport_get_measured_render_time_gpu(vp)
	_sums["drawing"] += RenderingServer.viewport_get_measured_render_time_cpu(vp) + RenderingServer.get_frame_setup_time_cpu()
	_sums["scripts"] += _scripts_ms
	_sums["water"] += _between(WATER_FROM, WATER_TO)
	_sums["grains"] += _between(GRAINS_FROM, GRAINS_TO)

## Time that the graphics card took between these timestamps, of the last frame that it has finished (ms).
func _between(begins: String, ends: String) -> float:
	if _rd == null:
		return 0.0
	var from := 0
	var sum := 0
	for i in _rd.get_captured_timestamps_count():
		match _rd.get_captured_timestamp_name(i):
			begins: from = _rd.get_captured_timestamp_gpu_time(i)
			ends: sum += _rd.get_captured_timestamp_gpu_time(i) - from
	return 1e-6 * sum
