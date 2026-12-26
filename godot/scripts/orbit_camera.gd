extends Camera3D
## Simple orbital camera centered on the tank.
## Left-drag: orbit | Right-drag or Shift+Left-drag: pan | Scroll: zoom

@export var target: Vector3 = Vector3(0.30, 0.22, 0.20)
@export var distance: float = 0.96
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
			distance = clamp(distance * 0.9, 0.03, 3.0)
			_update_transform()
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			distance = clamp(distance * 1.1, 0.03, 3.0)
			_update_transform()
	elif event is InputEventMouseMotion:
		if _dragging_orbit:
			yaw -= event.relative.x * 0.008
			pitch = clamp(pitch + event.relative.y * 0.008, -1.2, 1.45)
			_update_transform()
		elif _dragging_pan:
			var right := global_transform.basis.x
			var up := global_transform.basis.y
			target -= right * event.relative.x * 0.0008 * distance
			target += up * event.relative.y * 0.0008 * distance
			_update_transform()

## Look at the whole tank from in front.
func show_tank() -> void:
	var usual := TankFrame.usual()
	set_view(TankFrame.size * Vector3(0.5, 0.55 if usual else 0.48, 0.5), 0.96 * TankFrame.wider(),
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
