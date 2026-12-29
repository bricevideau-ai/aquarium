class_name CoralTool
extends Node3D
## Puts corals where the mouse points: shows how a spot suits the coral that was picked, and moves or
## takes out the ones that are in the tank.

## The corals in the tank are others or elsewhere now.
signal rearranged
## A coral like one in the tank was asked for: entry of `ReefController.stock_list()` and colour form.
signal like_asked(entry: int, form: int)
## The coral that was picked is to be put away again.
signal dropped

const NONE := Vector2i(-1, 0)
## How wide the ring for a new coral is (m).
const NEW_RADIUS := 0.02
## End of the scale for light (umol/m^2/s).
const MOST_PAR := 500.0
## Below this share of its best growth, the current is worth a warning.
const POOR_GROWTH := 0.75
## A coral is said to starve or be weak below these shares of its reserves,
const STARVING := 0.5
const WEAK := 0.8
## and to be bleached or weak below these shares of its algae.
const BLEACHED := 0.4
const PALE := 0.7
## How far the simulation looks for the next coral (m).
const ROOM_SEEN := 0.30

var _controller: ReefController
var _stock: TankStock
var _entry := -1
var _form := 0
## Coral in the tank that was clicked, and whether it is being moved
var _coral := NONE
var _moving := false
var _patch := -1
## The spot was clicked, so the mouse may go to the buttons
var _pinned := false
var _ring := MeshInstance3D.new()
var _ring_mat := StandardMaterial3D.new()

var _card := PanelContainer.new()
var _title := UiKit.heading("")
var _verdict := UiKit.label("", UiKit.GOOD)
var _rows := VBoxContainer.new()
var _buttons := HFlowContainer.new()
var _light_bar := LightBar.new()

## Where the light of a spot lies in what the coral does well in.
class LightBar extends Control:
	var par := 0.0
	var low := 0.0
	var high := 0.0
	func _init() -> void:
		custom_minimum_size = Vector2(0.0, 14.0)
	func _draw() -> void:
		var x := func(v: float) -> float: return size.x * clampf(v / MOST_PAR, 0.0, 1.0)
		draw_rect(Rect2(0.0, 4.0, size.x, 6.0), UiKit.FIELD)
		draw_rect(Rect2(x.call(low), 4.0, x.call(high) - x.call(low), 6.0), UiKit.GOOD.darkened(0.45))
		draw_rect(Rect2(x.call(par) - 1.5, 0.0, 3.0, 14.0), Color.WHITE)

func _init(controller: ReefController, stock: TankStock) -> void:
	_controller = controller
	_stock = stock
	name = "CoralTool"
	var torus := TorusMesh.new()
	torus.inner_radius = 0.93
	torus.outer_radius = 1.0
	torus.rings = 64
	torus.ring_segments = 6
	_ring.mesh = torus
	_ring_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_ring_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_ring_mat.no_depth_test = true
	_ring_mat.render_priority = 10
	_ring.material_override = _ring_mat
	_ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_ring.visible = false
	add_child(_ring)

## The card about a spot or a coral, for the screen's right side.
func card() -> PanelContainer:
	var column := VBoxContainer.new()
	column.custom_minimum_size.x = UiKit.CARD_WIDTH
	_card.add_child(column)
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	column.add_child(UiKit.row([_title, _verdict]))
	column.add_child(_rows)
	column.add_child(_buttons)
	_card.visible = false
	return _card

func hint() -> String:
	if _moving:
		return "Click where it should go. Esc leaves it where it is"
	if _entry >= 0:
		return "Click a spot on the rock. Esc to stop"
	return "Pick a coral, or click one in the tank to move it or take it out"

## Start putting in entry `k` in colour `form`, or stop with -1.
func pick(k: int, form: int) -> void:
	var same := k == _entry
	_entry = k
	_form = form
	if k >= 0:
		_coral = NONE
		_moving = false
	if same and _pinned:
		return
	_let_go()

## Back to nothing chosen.
func stop() -> void:
	if _pinned and (_entry >= 0 or _moving):
		_let_go()
		return
	if _moving:
		_moving = false
		_show_coral()
		return
	_coral = NONE
	_let_go()
	if _entry >= 0:
		dropped.emit()

## Drop everything: another panel is open.
func leave() -> void:
	_entry = -1
	_moving = false
	_coral = NONE
	_let_go()

func _let_go() -> void:
	_pinned = false
	_patch = -1
	_card.visible = false
	_ring.visible = false

## The mouse is over the tank along this ray.
func hover(from: Vector3, dir: Vector3) -> void:
	if _pinned or (_entry < 0 and not _moving):
		return
	var hit: Dictionary = _controller.point_at(from, dir)
	_show_spot(hit.get("patch", -1))

func click(from: Vector3, dir: Vector3) -> void:
	var hit: Dictionary = _controller.point_at(from, dir)
	if hit.has("coral") and not _moving:
		if _entry >= 0:
			dropped.emit()
		_coral = hit["coral"]
		_show_coral()
		return
	if _entry < 0 and not _moving:
		_coral = NONE
		_let_go()
		return
	_pinned = false
	_show_spot(hit.get("patch", -1))
	_pinned = _patch >= 0
	if _pinned:
		_show_spot(_patch)

## The tank has changed: the coral that is shown may have grown or gone.
func refresh() -> void:
	if _coral == NONE:
		return
	if _controller.coral_card(_coral).is_empty():
		_coral = NONE
		_moving = false
		_let_go()
	elif not _moving:
		_show_coral()

func _show_spot(patch: int) -> void:
	_patch = patch
	var entry: int = _controller.coral_card(_coral).get("entry", -1) if _moving else _entry
	var spot: Dictionary = {}
	if patch >= 0 and entry >= 0:
		spot = _controller.coral_spot(entry, patch, _coral if _moving else NONE)
	_card.visible = not spot.is_empty()
	_ring.visible = not spot.is_empty()
	if spot.is_empty():
		_patch = -1
		return
	var color := UiKit.GOOD
	var words := "Good spot"
	if spot["refusal"] != "":
		color = UiKit.BAD
		words = "Not here"
	elif spot["par"] < spot["par_low"]:
		color = UiKit.POOR
		words = "Too dim"
	elif spot["par"] > spot["par_high"]:
		color = UiKit.POOR
		words = "Too bright"
	elif spot["current_growth"] < POOR_GROWTH:
		color = UiKit.POOR
		words = "Too calm" if spot["current"] < 0 else "Too strong a current"
	_place_ring(spot["at"], spot["normal"], NEW_RADIUS, color)
	_title.text = "%s here" % _stock.list[entry]["label"]
	_verdict.text = words
	_verdict.add_theme_color_override("font_color", color)
	_clear(_rows)
	if spot["refusal"] != "":
		_rows.add_child(UiKit.note(spot["refusal"], UiKit.TEXT))
	else:
		var likes := "%d, likes %d or more" % [spot["par"], spot["par_low"]]
		if is_finite(spot["par_high"]):
			likes = "%d, likes %d–%d" % [spot["par"], spot["par_low"], spot["par_high"]]
		_rows.add_child(UiKit.row(["Light at noon", UiKit.label(likes, UiKit.DIM)]))
		_light_bar = LightBar.new()
		_light_bar.par = spot["par"]
		_light_bar.low = spot["par_low"]
		_light_bar.high = spot["par_high"]
		_rows.add_child(_light_bar)
		var flow := "%.0f cm/s, likes %.0f–%.0f" % [
			spot["speed"] * 100.0, spot["speed_low"] * 100.0, spot["speed_high"] * 100.0]
		_rows.add_child(UiKit.row(["Current", UiKit.label(flow, UiKit.DIM)]))
		if spot["current"] != 0:
			_rows.add_child(UiKit.note("Too %s for its best: grows at %d%% here" % [
				"calm" if spot["current"] < 0 else "strong", roundi(spot["current_growth"] * 100.0)]))
		var room: float = spot["room"]
		var free := "nothing within %.0f cm" % (ROOM_SEEN * 100.0) if room > ROOM_SEEN - 0.001 else "%.0f cm to the next coral" % (room * 100.0)
		_rows.add_child(UiKit.row(["Room", UiKit.label(free, UiKit.DIM)]))
	_clear(_buttons)
	if _pinned:
		if spot["refusal"] == "":
			_buttons.add_child(UiKit.main_button("Move it here" if _moving else "Place it", _put))
		_buttons.add_child(UiKit.button("Other spot", _let_go))
	_card.reset_size()

func _put() -> void:
	if _moving:
		_controller.move_coral(_coral, _patch)
		_moving = false
		_pinned = false
		rearranged.emit()
		_show_coral()
		return
	_controller.plant_coral(_entry, _patch, _form)
	_let_go()
	rearranged.emit()

func _show_coral() -> void:
	var d: Dictionary = _controller.coral_card(_coral)
	if d.is_empty():
		_let_go()
		return
	_pinned = false
	_patch = -1
	_card.visible = true
	_place_ring(d["at"], d["normal"], maxf(d["radius"] * 1.15, 0.008), UiKit.ACCENT)
	_title.text = _stock.list[d["entry"]]["label"]
	var health := _health(d["condition"], d["symbionts"])
	_verdict.text = health[0]
	_verdict.add_theme_color_override("font_color", health[1])
	_clear(_rows)
	_rows.add_child(UiKit.row(["Size", UiKit.label(d["size"], UiKit.DIM)]))
	var heads: int = d["heads"]
	if heads > 1:
		_rows.add_child(UiKit.row(["Grown from one piece", UiKit.label("%d heads" % heads, UiKit.DIM)]))
	_clear(_buttons)
	_buttons.add_child(UiKit.button("Move", _start_move))
	_buttons.add_child(UiKit.button("Add another", func(): like_asked.emit(d["entry"], d["form"])))
	_buttons.add_child(UiKit.button("Take out", _take_out.bind(false)))
	if heads > 1:
		_buttons.add_child(UiKit.button("Take out all %d" % heads, _take_out.bind(true)))
	_card.reset_size()

func _health(condition: float, symbionts: float) -> Array:
	if condition <= 0.0:
		return ["Dead", UiKit.BAD]
	if symbionts < BLEACHED:
		return ["Bleached", UiKit.BAD]
	if condition < STARVING:
		return ["Starving", UiKit.BAD]
	if condition < WEAK or symbionts < PALE:
		return ["Weak", UiKit.POOR]
	return ["Healthy", UiKit.GOOD]

func _start_move() -> void:
	_moving = true
	_let_go()

func _take_out(all: bool) -> void:
	_controller.take_out_coral(_coral, all)
	_coral = NONE
	_let_go()
	rearranged.emit()

func _place_ring(at: Vector3, normal: Vector3, radius: float, color: Color) -> void:
	_ring.visible = true
	_ring_mat.albedo_color = Color(color, 0.9)
	var up := normal.normalized()
	var side := up.cross(Vector3.RIGHT if absf(up.x) < 0.8 else Vector3.BACK).normalized()
	_ring.transform = Transform3D(Basis(side, up, side.cross(up)).scaled_local(Vector3.ONE * radius), at + up * 0.004)

func _clear(box: Container) -> void:
	for child in box.get_children():
		box.remove_child(child)
		child.queue_free()
