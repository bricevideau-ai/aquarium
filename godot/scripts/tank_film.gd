class_name TankFilm
extends Node
## Films the viewer. The viewer itself keeps running (`_process`) on the clock of the film, so
## everything that moves in it moves in the film too, however long a picture takes to draw.
## Run Godot with `--fixed-fps N`: a frame then lasts 1/N s for the scripts, the shaders' TIME and
## the particles alike.
##
## From the command line: `--film out.mp4` (see README.md). From a script that directs the animals:
##     var film: TankFilm = viewer.get_node("TankFilm")
##     if await film.begin(20.0):
##         await film.shoot("out.mp4", 10.0, func(t): ...)
## Do not call `viewer.set_process(false)`: what the script then forgets to move stands still.

## Moving water that goes before the first picture, s: enough for the soft corals to lean and sway.
const WATER_S := 3.0

## From the command line: where to, for how long, how long the tank lives before, and the view
## that the camera glides to.
var path := ""
var seconds := 10.0
var settle_s := 20.0
var glide_to := PackedFloat64Array()
var _viewer: Node3D

func _init(viewer: Node3D) -> void:
	name = "TankFilm"
	_viewer = viewer

## Take `value` if `arg` is an option for films.
func take_arg(arg: String, value: String) -> bool:
	match arg:
		"--film": path = value
		"--film-seconds": seconds = float(value)
		"--film-settle": settle_s = float(value)
		"--film-to": glide_to = value.split_floats(",")
		_: return false
	return true

## Film as the command line asked for, then quit.
func make(camera: Camera3D) -> void:
	var from := [camera.target, camera.distance, camera.yaw, camera.pitch]
	var glide := func(t: float):
		if glide_to.size() == 6:
			var w := smoothstep(0.0, 1.0, t / seconds)
			camera.set_view(from[0].lerp(Vector3(glide_to[0], glide_to[1], glide_to[2]), w),
				lerpf(from[1], glide_to[3], w), lerpf(from[2], glide_to[4], w), lerpf(from[3], glide_to[5], w))
	var made := await begin(settle_s) and await shoot(path, seconds, glide)
	get_tree().quit(0 if made else 1)

## Wait until the tank is ready, then let it live for `settle` seconds without drawing it.
## False if there is no tank, or Godot does not run on a fixed clock.
func begin(settle: float) -> bool:
	# Without this, frames differ by the odd physics step
	Engine.physics_jitter_fix = 0.0
	# Drawing nothing is what makes the wait short
	get_viewport().disable_3d = true
	if not await _clock_is_fixed():
		printerr("Film: start Godot with --fixed-fps 30, or the shaders and particles run at another speed than the film.")
		return false
	# The water needs no more than the last seconds before the film, and is slow to compute
	var water: WaterMotion = _viewer.live_water()
	if water != null:
		water.keep_up = true
		water.paused = true
	while not _viewer.is_settled():
		if _viewer.has_no_tank():
			printerr("Film: there is no tank to film.")
			return false
		OS.delay_msec(5)
		await get_tree().process_frame
	var step := get_process_delta_time()
	var still := maxi(roundi((settle - WATER_S) / step), 0)
	for i in still:
		await get_tree().process_frame
	if water != null:
		water.paused = false
	for i in roundi(minf(settle, WATER_S) / step):
		await get_tree().process_frame
	get_viewport().disable_3d = false
	return true

## Film `length_s` seconds into `to`. `direct` is called before each picture with the time in the film (s).
## The pictures go to `<to>.frames`; ffmpeg, if there is one, makes the film of them.
func shoot(to: String, length_s: float, direct: Callable = Callable()) -> bool:
	var fps := roundi(1.0 / get_process_delta_time())
	var frames := to + ".frames"
	DirAccess.make_dir_recursive_absolute(frames)
	for old in DirAccess.get_files_at(frames):
		if old.begins_with("f") and old.ends_with(".jpg"):
			DirAccess.remove_absolute(frames.path_join(old))
	var count := maxi(roundi(length_s * fps), 1)
	for i in count:
		await get_tree().process_frame
		if direct.is_valid():
			direct.call(float(i) / fps)
		await RenderingServer.frame_post_draw
		var err := get_viewport().get_texture().get_image().save_jpg(frames.path_join("f%05d.jpg" % i), 0.95)
		if err != OK:
			printerr("Film: cannot write to %s (%s)" % [frames, error_string(err)])
			return false
		if (i + 1) % fps == 0:
			print("Film: %d of %d pictures" % [i + 1, count])
	var args := PackedStringArray(["-y", "-loglevel", "error", "-framerate", str(fps),
		"-i", frames.path_join("f%05d.jpg"), "-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2",
		"-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart", to])
	var said: Array = []
	if OS.execute("ffmpeg", args, said, true) != 0:
		printerr("Film: ffmpeg did not make the film, the pictures are in %s\n%s" % [frames, "".join(said)])
		return false
	print("Film: ", to)
	return true

## Whether a frame lasts as long as ever after a pause.
func _clock_is_fixed() -> bool:
	for i in 4:
		await get_tree().process_frame
	var before := get_process_delta_time()
	OS.delay_msec(200)
	await get_tree().process_frame
	await get_tree().process_frame
	return is_equal_approx(before, get_process_delta_time())
