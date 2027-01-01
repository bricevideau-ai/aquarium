class_name HdrScreen
extends Node
## Shows the viewer in high dynamic range: glints, caustics and lamps brighter than white paper.
## Off unless asked for (`--hdr`, or the B key). It takes a screen that is in HDR and, on Windows,
## Direct3D 12 (`--rendering-driver d3d12`). Pictures and films are always saved without it.

## Something to tell the person in front of the screen.
signal told(text: String)

## Frames that the window gets to switch before its state is read
const SWITCH_FRAMES: int = 30

## Asked for on the command line.
var asked := false
## Brightest the screen can show (cd/m²), for one that tells it wrongly; 0 = as it says.
var peak_nits := 0.0
var _seen_max := 1.0
var _switching := false

func _init() -> void:
	name = "HdrScreen"

func _ready() -> void:
	get_window().output_max_linear_value_changed.connect(_on_range_changed)
	if asked:
		turn(true)

func is_on() -> bool:
	return get_window().hdr_output_requested

func turn(on: bool) -> void:
	var window := get_window()
	if on and not DisplayServer.has_feature(DisplayServer.FEATURE_HDR_OUTPUT):
		_tell("HDR: not possible on this system")
		return
	if on and OS.get_name() == "Windows" and RenderingServer.get_current_rendering_driver_name() != "d3d12":
		_tell("HDR: start Godot with --rendering-driver d3d12")
		return
	# Without this the picture is cut off at white before it gets to the screen. It also blends the
	# panels in another way, so it goes off again together with HDR.
	window.use_hdr_2d = on
	window.hdr_output_requested = on
	if on and peak_nits > 0.0:
		DisplayServer.window_set_hdr_output_max_luminance(peak_nits, window.get_window_id())
	_switching = true
	for i in SWITCH_FRAMES:
		await get_tree().process_frame
	_switching = false
	_seen_max = window.get_output_max_linear_value()
	_tell(state())

## What the screen gets now, in words.
func state() -> String:
	if not is_on():
		return "HDR off"
	var id := get_window().get_window_id()
	if not DisplayServer.window_is_hdr_output_enabled(id):
		return "HDR: this screen is not in HDR. Turn on Use HDR for it in Windows' display settings"
	return "HDR on: white at %.0f nits, highlights up to %.0f nits (%.1f times white)" % [
		DisplayServer.window_get_hdr_output_current_reference_luminance(id),
		DisplayServer.window_get_hdr_output_current_max_luminance(id), get_window().get_output_max_linear_value()]

## The window went to another screen, or the screen was set to another brightness.
func _on_range_changed(most: float) -> void:
	if is_on() and not _switching and not is_equal_approx(most, _seen_max):
		_seen_max = most
		_tell(state())

func _tell(text: String) -> void:
	print(text)
	told.emit(text)
