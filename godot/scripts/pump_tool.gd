class_name PumpTool
extends Node3D
## Sets the pumps one by one: a card with the place, aim, flow and timing of each, a picture of who runs
## when, and arrows in the tank where they stand. What is changed on the card goes to the tank with
## Apply, since the flow takes minutes to solve; the two controls for all pumps on the Care tab act at once.

## The pumps are set for good: solve the flow with them.
signal settled(pumps: Array)

const MODES := [["steady", "All the time"], ["square", "On and off"], ["sine", "Sine wave"]]
const COLORS: Array[Color] = [Color(1.0, 0.77, 0.42), Color(0.45, 0.80, 1.0), Color(0.56, 0.94, 0.75),
	Color(1.0, 0.55, 0.70), Color(0.80, 0.68, 1.0), Color(0.95, 0.95, 0.55), Color(0.55, 0.65, 1.0), Color(1.0, 0.63, 0.35)]
const MOST_PUMPS := WaterMotion.MOST_PUMPS
## Above this, oxygen gets deep into the sand of the default tank and nitrate climbs.
const MOST_TANKS_PER_HOUR := 10.0
## The arrows in the tank (m)
const ARROW_M := 0.07
const PICKED_ARROW_M := 0.11
const SHAFT_RADIUS := 0.0025
const HEAD_RADIUS := 0.008
const HEAD_M := 0.02
const BODY_RADIUS := 0.011

## The pumps as `ReefController.get_pumps` gives them, with what was changed on the card
var pumps: Array = []
var _controller: ReefController
var _ui: ViewerUi
var _picked := 0
var _filling := false

var _card := PanelContainer.new()
var _scroll := ScrollContainer.new()
var _column := VBoxContainer.new()
var _choice := OptionButton.new()
var _add_btn: Button
var _remove_btn: Button
var _flow := UiKit.number(20000.0, 10.0, "L/h")
var _outlet := UiKit.number(100.0, 1.0, "mm")
var _place: Array[SpinBox] = [UiKit.number(500.0, 0.5, "cm"), UiKit.number(500.0, 0.5, "cm"), UiKit.number(500.0, 0.5, "cm")]
var _turn := UiKit.number(180.0, 1.0, "°")
var _up := UiKit.number(90.0, 1.0, "°")
var _mode := OptionButton.new()
var _start := UiKit.number(120.0, 0.5, "s")
var _period := UiKit.number(120.0, 0.5, "s")
var _on := UiKit.number(120.0, 0.5, "s")
var _ramp := UiKit.number(60.0, 0.1, "s")
var _low := UiKit.number(100.0, 5.0, "%")
var _timed: Array[Control] = []
var _square_only: Array[Control] = []
var _graph := Control.new()
var _curves: Array[PackedFloat32Array] = []
var _graph_s := 20.0
var _verdict := UiKit.note("")
var _apply_btn: Button
var _undo_btn: Button

func _init(controller: ReefController, ui: ViewerUi) -> void:
	_controller = controller
	_ui = ui
	pumps = controller.get_pumps()
	_make_card()
	visible = false
	_ui.pumps_toggle.toggled.connect(func(on):
		visible = on
		_card.visible = on
		_show())
	_ui.flow_slider.drag_ended.connect(func(changed):
		if changed:
			set_flow(_ui.flow_slider.value)
			settled.emit(pumps))
	_ui.turns_spin.value_changed.connect(func(v):
		set_turns(v)
		settled.emit(pumps))

func card() -> PanelContainer:
	return _card

## Take the pumps of the tank on screen, and drop what was not applied.
func meet_tank() -> void:
	_take(_controller.get_pumps())

func set_pumps(new_pumps: Array) -> void:
	_take(new_pumps)

func set_flow(lph: float) -> void:
	_take(_controller.pumps_with_flow(pumps, lph))

func set_turns(seconds: float) -> void:
	_take(_controller.pumps_with_turns(pumps, seconds))

func read(path: String) -> void:
	var from_file: Array = _controller.read_pumps(path)
	if not from_file.is_empty():
		_take(_controller.fit_pumps(from_file))

func _take(new_pumps: Array) -> void:
	pumps = new_pumps
	_picked = clampi(_picked, 0, maxi(pumps.size() - 1, 0))
	_show()

func _make_card() -> void:
	var column := _column
	column.custom_minimum_size.x = UiKit.PAGE_WIDTH
	_verdict.custom_minimum_size.x = UiKit.PAGE_WIDTH
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var margin := MarginContainer.new()
	margin.add_child(column)
	_scroll.add_child(margin)
	_card.add_child(_scroll)
	_card.visible = false
	column.minimum_size_changed.connect(_fit)
	_ui.resized.connect(_fit)
	_choice.item_selected.connect(func(k):
		_picked = k
		_show())
	_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_add_btn = UiKit.button("Add", _add, "One more pump like this one, on the opposite side")
	_remove_btn = UiKit.button("Take out", _remove)
	column.add_child(UiKit.row([_choice, _add_btn, _remove_btn]))
	column.add_child(UiKit.row(["Flow when on", _flow]))
	column.add_child(UiKit.row(["Outlet, width", _outlet],
		"The same flow through a narrow outlet makes a faster jet that pushes the water harder"))
	for spin in _place:
		spin.custom_minimum_size.x = 0.0
	column.add_child(UiKit.label("Place", UiKit.DIM))
	column.add_child(UiKit.row(["From the left", _place[0]]))
	column.add_child(UiKit.row(["Above the tank's floor", _place[1]]))
	column.add_child(UiKit.row(["From the back", _place[2]]))
	_turn.min_value = -180.0
	_up.min_value = -90.0
	column.add_child(UiKit.row(["Points to", _turn], "Seen from above: 0° to the front glass, 90° to the right, -90° to the left"))
	column.add_child(UiKit.row(["Tilted up", _up], "Below 0 it points down"))
	for mode: Array in MODES:
		_mode.add_item(mode[1])
	column.add_child(UiKit.row(["Runs", _mode]))
	_period.min_value = 1.0
	var timed := func(text: String, spin: SpinBox, hint: String, group: Array[Control]) -> void:
		var row := UiKit.row([text, spin], hint)
		column.add_child(row)
		group.append(row)
	timed.call("Starts after", _start, "All pumps go by one clock: this sets who runs when", _timed)
	timed.call("Again every", _period, "Period of the wave", _timed)
	timed.call("Stays on for", _on, "From when it begins to start to when it begins to stop", _square_only)
	timed.call("Ramp, up and down", _ramp, "How long it takes to start and to stop", _square_only)
	timed.call("Flow left at rest", _low, "In percent of the flow when on", _timed)
	_graph.custom_minimum_size = Vector2(UiKit.PAGE_WIDTH, 74.0)
	_graph.draw.connect(_draw_graph)
	column.add_child(_graph)
	column.add_child(_verdict)
	_apply_btn = UiKit.main_button("Apply", func(): settled.emit(pumps))
	_undo_btn = UiKit.button("Undo", meet_tank, "Back to the pumps in the tank")
	var spread := UiKit.button("Spread the starts", _spread,
		"All pumps with a wave take the period of this one and start evenly spread over it")
	column.add_child(UiKit.row([_apply_btn, _undo_btn, spread]))
	# Only what is changed is taken from the card, which rounds the numbers it shows
	for pair: Array in [[_flow, "flow_lph", 1.0], [_outlet, "nozzle_mm", 1.0], [_start, "start_s", 1.0],
			[_period, "period_s", 1.0], [_on, "on_s", 1.0], [_ramp, "ramp_s", 1.0], [_low, "low", 0.01]]:
		pair[0].value_changed.connect(func(v): _change(pair[1], v * pair[2]))
	for k in 3:
		_place[k].value_changed.connect(func(v):
			if not _filling:
				var at: Vector3 = pumps[_picked]["position"]
				at[k] = v / 100.0
				_change("position", at))
	for spin: SpinBox in [_turn, _up]:
		spin.custom_arrow_step = 5.0
		spin.value_changed.connect(func(_v):
			var turn := deg_to_rad(_turn.value)
			var up := deg_to_rad(_up.value)
			_change("aim", Vector3(sin(turn) * cos(up), sin(up), cos(turn) * cos(up))))
	_mode.item_selected.connect(func(k): _change("mode", MODES[k][0]))

func _change(key: String, value: Variant) -> void:
	if _filling or pumps.is_empty():
		return
	pumps[_picked][key] = value
	_take(_controller.fit_pumps(pumps))

## The height the card needs, as far as the window has it.
func _fit() -> void:
	var needs := _column.get_combined_minimum_size().y
	var has := _ui.size.y - UiKit.BELOW_BAR - 40.0
	(_column.get_parent() as MarginContainer).add_theme_constant_override("margin_right", 14 if needs > has else 0)
	_scroll.custom_minimum_size = Vector2(UiKit.PAGE_WIDTH, minf(needs, has))
	_card.reset_size()

func _add() -> void:
	var p: Dictionary = pumps[_picked].duplicate() if not pumps.is_empty() else ReefController.usual_pump()
	if not pumps.is_empty():
		var size := _controller.tank_size()
		p["position"] = Vector3(size.x - p["position"].x, p["position"].y, size.z - p["position"].z)
		p["aim"] = Vector3(-p["aim"].x, p["aim"].y, -p["aim"].z)
	p["name"] = "pump-%d" % (pumps.size() + 1)
	pumps.append(p)
	_picked = pumps.size() - 1
	_show()

func _remove() -> void:
	pumps.remove_at(_picked)
	_picked = clampi(_picked, 0, maxi(pumps.size() - 1, 0))
	_show()

func _spread() -> void:
	var waves := pumps.filter(func(p): return p["mode"] != "steady")
	for i in waves.size():
		waves[i]["period_s"] = _period.value
		waves[i]["start_s"] = _period.value * i / waves.size()
	_take(_controller.fit_pumps(pumps))

func _show() -> void:
	var judged: Dictionary = _controller.judge_pumps(pumps)
	_ui.flow_slider.set_value_no_signal(judged["flow_lph"])
	_ui.turns_spin.set_value_no_signal(judged["turn_s"])
	_ui.show_values()
	if not _card.visible:
		return
	_filling = true
	_choice.clear()
	for i in pumps.size():
		_choice.add_item("Pump %d of %d" % [i + 1, pumps.size()])
	_add_btn.disabled = pumps.size() >= MOST_PUMPS
	_remove_btn.disabled = pumps.is_empty()
	if not pumps.is_empty():
		_choice.select(_picked)
		_fill(pumps[_picked])
	_filling = false
	_graph_s = maxf(judged["cycle_s"], 10.0)
	_curves.clear()
	for p: Dictionary in pumps:
		_curves.append(_controller.pump_curve(p, _graph_s, int(UiKit.PAGE_WIDTH)))
	_graph.queue_redraw()
	var tanks: float = judged["tanks_per_hour"]
	_verdict.text = "%.0f L/h on average, %.1f tanks an hour." % [judged["flow_lph"], tanks]
	var fault: String = judged["fault"]
	if tanks > MOST_TANKS_PER_HOUR:
		_verdict.text += " Over %.0f, oxygen gets deep into the sand and it takes up less nitrate." % MOST_TANKS_PER_HOUR
	if fault != "":
		_verdict.text = fault + ". Move it before it can run."
	_verdict.add_theme_color_override("font_color", UiKit.POOR if fault != "" or tanks > MOST_TANKS_PER_HOUR else UiKit.DIM)
	_apply_btn.disabled = fault != ""
	_fit()
	_draw_arrows()

func _fill(p: Dictionary) -> void:
	_flow.value = p["flow_lph"]
	_outlet.value = p["nozzle_mm"]
	for k in 3:
		_place[k].value = 100.0 * p["position"][k]
	var aim: Vector3 = p["aim"]
	_up.value = rad_to_deg(asin(clampf(aim.y, -1.0, 1.0)))
	if Vector2(aim.x, aim.z).length() > 1e-3:
		_turn.value = rad_to_deg(atan2(aim.x, aim.z))
	var mode: String = p["mode"]
	for k in MODES.size():
		if MODES[k][0] == mode:
			_mode.select(k)
	_start.value = p["start_s"]
	_period.value = p["period_s"]
	_on.value = p["on_s"]
	_ramp.value = p["ramp_s"]
	_low.value = 100.0 * p["low"]
	for row in _timed:
		row.visible = mode != "steady"
	for row in _square_only:
		row.visible = mode == "square"

## Flow of each pump over the time after which all do the same again.
func _draw_graph() -> void:
	var box := _graph.size - Vector2(0.0, 16.0)
	_graph.draw_rect(Rect2(Vector2.ZERO, box), UiKit.FIELD)
	var most := 1.0
	for p: Dictionary in pumps:
		most = maxf(most, p["flow_lph"])
	for i in pumps.size():
		var line := PackedVector2Array()
		var n := _curves[i].size()
		for k in n:
			var flow: float = _curves[i][k] * pumps[i]["flow_lph"] / most
			line.append(Vector2(box.x * k / (n - 1), box.y - 3.0 - (box.y - 6.0) * flow))
		_graph.draw_polyline(line, COLORS[i], 2.5 if i == _picked else 1.2, true)
	var font := _graph.get_theme_default_font()
	_graph.draw_string(font, Vector2(0.0, _graph.size.y - 2.0), "0 s", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, UiKit.DIM)
	_graph.draw_string(font, Vector2(0.0, _graph.size.y - 2.0), "%.0f s" % _graph_s, HORIZONTAL_ALIGNMENT_RIGHT, box.x, 12, UiKit.DIM)

## An arrow for each pump, in its colour of the graph.
func _draw_arrows() -> void:
	for old in get_children():
		old.queue_free()
	for i in pumps.size():
		var length := PICKED_ARROW_M if i == _picked else ARROW_M
		var arrow := Node3D.new()
		var shaft := CylinderMesh.new()
		shaft.top_radius = SHAFT_RADIUS
		shaft.bottom_radius = SHAFT_RADIUS
		shaft.height = length
		var head := CylinderMesh.new()
		head.top_radius = 0.0
		head.bottom_radius = HEAD_RADIUS
		head.height = HEAD_M
		var body := SphereMesh.new()
		body.radius = BODY_RADIUS
		body.height = 2.0 * BODY_RADIUS
		for part: Array in [[shaft, 0.5 * length], [head, length + 0.5 * HEAD_M], [body, 0.0]]:
			var m := MeshInstance3D.new()
			m.mesh = part[0]
			m.position.y = part[1]
			m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			m.material_override = _paint(COLORS[i])
			arrow.add_child(m)
		add_child(arrow)
		arrow.transform = Transform3D(Basis(Quaternion(Vector3.UP, pumps[i]["aim"])), pumps[i]["position"])

func _paint(color: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = color
	m.no_depth_test = true
	m.render_priority = 10
	return m
