class_name Gallery
extends Node3D
## What the close-up galleries share: the light, the ground, the camera, the user args and the pictures.
## Every gallery knows these user args:
##   --screenshot <png>   save a frame and quit
##   --film <dir> <n>     save n frames, 30 per second, and quit
## A gallery calls `build_stage` and `aim` in its `_ready`, and moves its subject in `_move`, not in `_process`.

## Time between two frames of a film (s)
const FRAME_S := 1.0 / 30.0
const SEA := Color(0.03, 0.07, 0.12)
const ROCK := Color(0.30, 0.25, 0.27)
const SAND := Color(0.34, 0.31, 0.29)
## Frames that a film leaves out while the picture settles
const FILM_LEAD := 3

## Frame that `--screenshot` saves
var shot_frame := 5
## Frames drawn so far
var frame := 0

var env := Environment.new()
var sun := DirectionalLight3D.new()
var ground := MeshInstance3D.new()
var cam := Camera3D.new()

var _shot := word("--screenshot")
var _film := word("--film")
var _film_frames := int(word("--film", "0", 2))

## Whether the user arg `name` is given
static func has(name: String) -> bool:
	return name in OS.get_cmdline_user_args()

## The word that follows the user arg `name`, or the `nth` one after it
static func word(name: String, otherwise := "", nth := 1) -> String:
	var args := OS.get_cmdline_user_args()
	var at := args.rfind(name)
	return args[at + nth] if at >= 0 and at + nth < args.size() else otherwise

## The number that follows the user arg `name`
static func number(name: String, otherwise: float) -> float:
	return float(word(name, str(otherwise)))

## Whether pictures are being saved, so that time goes by the frame and not by the clock
func is_recording() -> bool:
	return _film != "" or _shot != ""

func is_filming() -> bool:
	return _film != ""

## Water, sun and a square of ground, `ground_m` wide. Shadows are fine enough for small animals up to
## `shadows_m` from the camera; 0 leaves Godot's own.
func build_stage(ground_m: float, ground_color: Color, ambient: Color, shadows_m := 0.6) -> void:
	env.background_mode = Environment.BG_COLOR
	env.background_color = SEA
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = ambient
	env.ambient_light_energy = 0.55
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.ssao_enabled = true
	env.ssao_radius = 0.004
	var world := WorldEnvironment.new()
	world.environment = env
	add_child(world)

	sun.rotation_degrees = Vector3(-60, 35, 0)
	sun.light_energy = 1.6
	sun.shadow_enabled = true
	if shadows_m > 0.0:
		sun.directional_shadow_max_distance = shadows_m
		sun.shadow_bias = 0.002
		sun.shadow_normal_bias = 0.2
	add_child(sun)

	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * ground_m
	ground.mesh = plane
	var stone := StandardMaterial3D.new()
	stone.albedo_color = ground_color
	stone.roughness = 0.95
	ground.material_override = stone
	add_child(ground)

	cam.fov = 28
	cam.near = 0.005
	add_child(cam)

## Show grains of sand on a tray around the origin instead of the smooth ground.
func lay_grains(grains: MultiMesh) -> MultiMeshInstance3D:
	var laid := MultiMeshInstance3D.new()
	laid.multimesh = grains
	laid.material_override = Shaders.material("coral_pebble")
	laid.custom_aabb = AABB(Vector3(-0.3, -0.05, -0.3), Vector3(0.6, 0.1, 0.6))
	add_child(laid)
	# So deep, no light reaches it: it shows as dim sand between the grains
	ground.position.y = -0.03
	var dim: StandardMaterial3D = ground.material_override
	dim.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	dim.albedo_color = SAND.darkened(0.6)
	return laid

## Looks at `target` from `away` (m), `height` degrees above the ground and `angle` degrees around it
func aim(target: Vector3, away: float, height: float, angle := 0.0) -> void:
	var dir := Vector3(0, 0, 1).rotated(Vector3.RIGHT, -deg_to_rad(height)).rotated(Vector3.UP, deg_to_rad(angle))
	cam.look_at_from_position(target + dir * away, target)

## Saves what is on the screen
func save_picture(path: String) -> void:
	get_viewport().get_texture().get_image().save_png(path)

## Moves the subject; for the galleries of animals
func _move(_dt: float) -> void:
	pass

func _process(delta: float) -> void:
	_move(FRAME_S if is_recording() else delta)
	frame += 1
	if _shot != "" and frame == shot_frame:
		save_picture(_shot)
		get_tree().quit()
	if is_filming() and frame > FILM_LEAD:
		var saved := frame - FILM_LEAD
		get_viewport().get_texture().get_image().save_jpg("%s/f%04d.jpg" % [_film, saved - 1], 0.95)
		if saved >= _film_frames:
			get_tree().quit()
