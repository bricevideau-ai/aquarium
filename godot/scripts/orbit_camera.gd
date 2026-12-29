extends Camera3D
## Simple orbital camera centered on the tank.
## Left-drag: orbit | Right-drag or Shift+Left-drag: pan | Scroll: zoom

## Nearest and farthest (m)
const NEAREST := 0.03
const FARTHEST := 3.0
## One notch of the wheel
const ZOOM := 0.1
## Radians a pixel, and the lowest and highest it may look from
const TURN := 0.008
const LOWEST := -1.2
const HIGHEST := 1.45
## Shift a pixel, as a share of the distance
const PAN := 0.0008
## Distance from which the usual tank is seen whole (m)
const WHOLE_TANK := 0.96

@export var target: Vector3 = Vector3(0.30, 0.22, 0.20)
@export var distance: float = WHOLE_TANK
@export var yaw: float = 0.28
@export var pitch: float = 0.24

var _dragging_orbit := false
var _dragging_pan := false

func _ready() -> void:
	# Close enough to inspect snails and rock pores
	near = 0.004
	_update_transform()

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_LEFT:
			if event.shift_pressed:
				_dragging_pan = event.pressed
			else:
				_dragging_orbit = event.pressed
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			_dragging_pan = event.pressed
		elif event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			_zoom(1.0 - ZOOM)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			_zoom(1.0 + ZOOM)
	elif event is InputEventMouseMotion:
		if _dragging_orbit:
			yaw -= event.relative.x * TURN
			pitch = clamp(pitch + event.relative.y * TURN, LOWEST, HIGHEST)
			_update_transform()
		elif _dragging_pan:
			var right := global_transform.basis.x
			var up := global_transform.basis.y
			target -= right * event.relative.x * PAN * distance
			target += up * event.relative.y * PAN * distance
			_update_transform()

func _zoom(by: float) -> void:
	distance = clamp(distance * by, NEAREST, FARTHEST)
	_update_transform()

## Look at the whole tank from in front.
func show_tank() -> void:
	var usual := TankFrame.usual()
	set_view(TankFrame.size * Vector3(0.5, 0.55 if usual else 0.48, 0.5), WHOLE_TANK * TankFrame.wider(),
		yaw if usual else 0.0, pitch if usual else 0.06)

## Stop following the mouse: something else has taken hold of it.
func let_go() -> void:
	_dragging_orbit = false
	_dragging_pan = false

func set_view(new_target: Vector3, new_distance: float, new_yaw: float, new_pitch: float) -> void:
	target = new_target
	distance = new_distance
	yaw = new_yaw
	pitch = new_pitch
	_update_transform()

func _update_transform() -> void:
	var offset := Vector3(
		cos(pitch) * sin(yaw),
		sin(pitch),
		cos(pitch) * cos(yaw)
	) * distance
	global_position = target + offset
	look_at(target, Vector3.UP)
