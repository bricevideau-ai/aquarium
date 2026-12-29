class_name RockTool
extends Node3D
## Lays rocks by hand in a draft that is drawn in place of the rock in the tank: slide them with the
## mouse, turn them on a ring, stack them; then put them in the tank, or start a new one with them.

## Draw the tank again with or without its rock.
signal shown(on: bool)
## Put the draft in the tank, or start a new tank with it.
signal asked(new_tank: bool)
## The tank is drawn empty, for one that is built up from its plenum.
signal emptied(on: bool)

const NONE := Vector2i(-1, 0)
const KIND_NOTES: Dictionary = {
	"Boulder": "Massive, for the base", "Shelf": "Flat, room for corals", "Arch": "A way through for fish",
	"Branch": "Light and open", "Rubble": "Small pieces",
}
const STEP_TURN := PI / 12.0
const STEP_SIZE := 1.1
const STEP_LIFT := 0.005
## How near to the ring the mouse takes hold of it (m).
const RING_GRIP := 0.012

## A draft is being worked on. It stays when another tab is opened.
var active := false
## It is of a new tank that is built up in steps: plenum, rocks, sand, more rocks
var from_empty := false
## Other ways to a new tank, out of the way while a draft is worked on
var new_tank_box: Control
var _controller: ReefController
var _stock: TankStock
var _coral_page: CoralPage
var _camera: Camera3D
var _rock_mat: Material
var _nodes: Dictionary = {}
var _shapes: Dictionary = {}
var _rocks: Dictionary = {}
var _dots: Dictionary = {}
# Rocks still to be drawn before the tank's own rock is hidden
var _to_draw: Array[int] = []
var _on_screen := false
var _picked := -1
enum Hold { NOTHING, ROCK, RING }
var _hold := Hold.NOTHING
## The held rock has been moved
var dragging := false
## The draft is on its way into a tank
var waiting := false
var _grip := Vector3.ZERO
var _ring := MeshInstance3D.new()
var _picked_mat := _overlay(UiKit.ACCENT, 0.07)
var _fault_mat := _overlay(UiKit.BAD, 0.15)

# Panels
var _start_btn := UiKit.main_button("Move and add rocks", begin)
var _build_btn := UiKit.button("Build a tank step by step", begin_empty,
	"Start with an empty tank, with or without a plenum. Lay the first rocks on the bottom if you like,\npour the sand around them, then put more rocks on the sand.")
var _pour_box := VBoxContainer.new()
var _pour_btn := UiKit.main_button("Pour the sand", _pour)
var _plenum_toggle := UiKit.check("Plenum", true,
	"Water below the sand, held open by a screen, as in a Jaubert tank.\nWithout one the sand lies on the bottom, as in a deep sand bed.")
var _grain_spin := UiKit.number(6.0, 0.1, "mm")
var _depth_spin := UiKit.number(15.0, 0.5, "cm")
var _plenum := MeshInstance3D.new()
var _sand := MeshInstance3D.new()
var _wait_note := UiKit.note("The rocks are being laid. Corals can be placed again once they lie.")
var _kinds := VBoxContainer.new()
var _rider_opt := OptionButton.new()
var _rider_colors := HFlowContainer.new()
var _rider_form := 0
var _card := PanelContainer.new()
var _title := UiKit.heading("")
var _size_label := UiKit.label("", UiKit.DIM)
var _fault_note := UiKit.note("", UiKit.POOR)
var _corals_note := UiKit.note("")
var _shape_btn: Button
var _remove_btn: Button
var _bar := PanelContainer.new()
var _sand_label := UiKit.label("")
var _state_label := UiKit.label("")
var _undo_btn: Button
var _put_btn: Button
var _new_btn: Button

func _init(controller: ReefController, stock: TankStock, coral_page: CoralPage, camera: Camera3D,
		reef_mat: ShaderMaterial) -> void:
	_controller = controller
	_stock = stock
	_coral_page = coral_page
	_camera = camera
	_rock_mat = reef_mat
	name = "RockTool"
	var torus := TorusMesh.new()
	torus.inner_radius = 0.97
	torus.outer_radius = 1.0
	torus.rings = 96
	torus.ring_segments = 6
	_ring.mesh = torus
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.albedo_color = Color(0.55, 0.78, 1.0, 0.9)
	mat.no_depth_test = true
	mat.render_priority = 10
	_ring.material_override = mat
	_ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_ring.visible = false
	add_child(_ring)
	for part: Array in [[_plenum, Color(0.30, 0.32, 0.33)], [_sand, Color(0.86, 0.82, 0.73)]]:
		var box := StandardMaterial3D.new()
		box.albedo_color = part[1]
		box.roughness = 0.95
		part[0].mesh = BoxMesh.new()
		part[0].material_override = box
		part[0].visible = false
		add_child(part[0])
	_make_kinds()
	_make_card()
	_make_bar()

func _overlay(color: Color, alpha: float) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	m.albedo_color = Color(color, alpha)
	return m

## What goes on the Landscape page.
func page() -> VBoxContainer:
	var column := VBoxContainer.new()
	_start_btn.tooltip_text = "Rearrange the rocks of this tank. Water, sand, corals and animals stay."
	column.add_child(_start_btn)
	column.add_child(_build_btn)
	_depth_spin.min_value = 2.0
	_grain_spin.min_value = 0.2
	_grain_spin.value = 3.5
	_plenum_toggle.toggled.connect(func(on):
		_controller.draft_plenum(on)
		_refresh())
	_depth_spin.value = 9.0
	_pour_box.add_child(UiKit.note("Rocks added now stand on the bottom, with the sand around them. Rocks added after the sand lie on it."))
	_pour_box.add_child(_plenum_toggle)
	_pour_box.add_child(UiKit.row(["Sand depth", _depth_spin], "Jaubert tanks usually have 8 to 12 cm"))
	_pour_box.add_child(UiKit.row(["Grain size", _grain_spin],
		"Coarse sand, 2 to 5 mm, lets water through and is for Jaubert tanks. A deep sand bed has fine sand, below 1 mm."))
	_pour_box.add_child(_pour_btn)
	_pour_box.visible = false
	column.add_child(_pour_box)
	column.add_child(_kinds)
	_wait_note.visible = false
	column.add_child(_wait_note)
	return column

func card() -> PanelContainer:
	return _card

func bar() -> PanelContainer:
	return _bar

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		_forget_dots()

func _make_kinds() -> void:
	_kinds.visible = false
	_kinds.add_child(UiKit.heading("Add a rock"))
	var names := ReefController.draft_kinds()
	for k in names.size():
		var b := UiKit.button("", _add.bind(k))
		b.custom_minimum_size.y = 50.0
		var lines := VBoxContainer.new()
		lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
		lines.add_theme_constant_override("separation", 0)
		lines.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 6)
		lines.offset_left = 12.0
		lines.add_child(UiKit.label(names[k]))
		lines.add_child(UiKit.label(KIND_NOTES.get(names[k], ""), UiKit.DIM, 13))
		b.add_child(lines)
		_kinds.add_child(b)
	_rider_opt.add_item("No coral", 0)
	for group in CoralPage.GROUPS:
		for k in _stock.list.size():
			if _stock.list[k]["group"] == group:
				_rider_opt.add_item(_stock.list[k]["label"], k + 1)
	_rider_opt.item_selected.connect(func(_i): _show_rider_colors(0))
	_kinds.add_child(UiKit.row(["Comes with", _rider_opt],
		"A coral that grows on the rock when you add it"))
	_kinds.add_child(_rider_colors)

func _make_card() -> void:
	var column := VBoxContainer.new()
	column.custom_minimum_size.x = UiKit.CARD_WIDTH
	_card.add_child(column)
	column.add_child(_title)
	var steps := func(text: String, less: Array, more: Array) -> void:
		column.add_child(UiKit.row([text, UiKit.button(less[0], less[1]), UiKit.button(more[0], more[1])]))
	column.add_child(UiKit.row(["Size", _size_label]))
	steps.call("", ["Smaller", _change.bind("draft_resize", 1.0 / STEP_SIZE)],
		["Larger", _change.bind("draft_resize", STEP_SIZE)])
	steps.call("Turn", ["Left", _turn.bind(Vector3.UP, -STEP_TURN)], ["Right", _turn.bind(Vector3.UP, STEP_TURN)])
	steps.call("Tip over", ["Left", _tip.bind(false, 1.0)], ["Right", _tip.bind(false, -1.0)])
	steps.call("", ["Back", _tip.bind(true, -1.0)], ["Forward", _tip.bind(true, 1.0)])
	steps.call("Height", ["Down", _change.bind("draft_lift", -STEP_LIFT)], ["Up", _change.bind("draft_lift", STEP_LIFT)])
	column.add_child(_corals_note)
	column.add_child(_fault_note)
	var last := HFlowContainer.new()
	_shape_btn = UiKit.button("Other shape", func():
		_controller.draft_reshape(_picked)
		_refresh())
	last.add_child(_shape_btn)
	last.add_child(UiKit.button("Copy", func(): _pick_new(_controller.draft_copy(_picked))))
	_remove_btn = UiKit.button("Take out", func():
		_controller.draft_remove(_picked)
		_pick(-1)
		_refresh())
	last.add_child(_remove_btn)
	column.add_child(last)
	_card.visible = false

func _make_bar() -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	_bar.add_child(row)
	_undo_btn = UiKit.button("Undo", func():
		_controller.draft_undo()
		_refresh())
	_new_btn = UiKit.button("New tank with these", func(): asked.emit(true),
		"Start over with these rocks: fresh sand, water and snails.\nOnly corals that come with a new rock are in it.")
	_put_btn = UiKit.main_button("Put them in the tank", func(): asked.emit(false))
	_put_btn.tooltip_text = "Corals and what else grows on a rock go with it.."
	for part: Control in [_sand_label, _state_label, _undo_btn, UiKit.button("Cancel", drop), _new_btn, _put_btn]:
		row.add_child(part)
	_bar.visible = false

func hint() -> String:
	if not active or waiting:
		return ""
	if not _on_screen:
		return "Getting the rocks..."
	return "Drag a rock to slide it, or its ring to turn it. Off balance it slides down; lower it to fix it"

func begin() -> void:
	_controller.draft_begin()
	_begin()

func begin_empty() -> void:
	_controller.draft_begin_empty()
	from_empty = true
	_begin()

func _pour() -> void:
	_controller.draft_pour(_depth_spin.value, _grain_spin.value)
	_refresh()

func _begin() -> void:
	active = true
	_place_dots()
	_refresh()
	open()

## The Landscape tab was opened or left.
func open() -> void:
	_start_btn.visible = not active
	_build_btn.visible = not active
	_new_btn.text = "Fill the tank" if from_empty else "New tank with these"
	_put_btn.visible = not from_empty
	_kinds.visible = active and not waiting
	_wait_note.visible = waiting
	new_tank_box.visible = not active
	_bar.visible = active and not waiting
	visible = active
	if active and _to_draw.is_empty():
		_show_draft(true)

## The draft is drawn instead of the rock in the tank.
func drawn() -> bool:
	return _on_screen

func close() -> void:
	let_go()
	_bar.visible = false
	_card.visible = false
	visible = false
	_show_draft(false)
	if not waiting:
		_pick(-1)

## Forget the draft.
func drop() -> void:
	_controller.draft_drop()
	finish()

## The rocks are being put into a tank: only show them until `finish`.
func wait() -> void:
	waiting = true
	_picked = -1
	_card.visible = false
	_ring.visible = false
	_kinds.visible = false
	_wait_note.visible = true
	_bar.visible = false
	for id: int in _nodes:
		_nodes[id].material_overlay = null
	_controller.draft_show(true)

## The draft has gone into a tank, or was given up.
func finish() -> void:
	if not active:
		return
	active = false
	waiting = false
	from_empty = false
	_pour_box.visible = false
	for id: int in _nodes:
		_nodes[id].queue_free()
	for table: Dictionary in [_nodes, _shapes, _rocks]:
		table.clear()
	_forget_dots()
	_to_draw.clear()
	_picked = -1
	_show_card()
	_start_btn.visible = true
	_build_btn.visible = true
	new_tank_box.visible = true
	_kinds.visible = false
	_wait_note.visible = false
	_bar.visible = false
	_show_draft(false)

func _show_draft(on: bool) -> void:
	if on == _on_screen:
		return
	_on_screen = on
	_plenum.visible = false
	_sand.visible = false
	emptied.emit(on and from_empty)
	_controller.draft_show(on)
	shown.emit(on)

## Call every frame while the tab is open.
func work() -> void:
	if not active or waiting:
		return
	# The button may come up over a panel
	if _hold != Hold.NOTHING and not Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
		let_go()
	if not _to_draw.is_empty():
		# One a frame, so that the window stays alive
		var id: int = _to_draw.pop_back()
		if _nodes.has(id):
			_nodes[id].mesh = _controller.draft_rock_mesh(id)
		if _to_draw.is_empty():
			_show_draft(true)
	var state: Dictionary = _controller.draft_check(_hold == Hold.NOTHING)
	if state["changed"]:
		_refresh()
	var poured: bool = state["poured"]
	if from_empty:
		_pour_box.visible = not poured
		_plenum_toggle.set_pressed_no_signal(state["plenum"] > 0.0)
		_show_bed(state["plenum"], state["sand_top"], poured)
	_sand_label.text = "Open sand %d%%" % roundi(state["open_sand"] * 100.0)
	var faults: int = state["faults"]
	var words := "All rocks rest firmly"
	var color := UiKit.GOOD
	if state["checking"]:
		words = "Checking..."
		color = UiKit.DIM
	elif faults > 0:
		words = "One rock needs a better place" if faults == 1 else "%d rocks need a better place" % faults
		color = UiKit.POOR
	_state_label.text = words
	_state_label.add_theme_color_override("font_color", color)
	_undo_btn.disabled = state["steps"] == 0
	var laid: bool = state["rocks"] > 0
	if not laid:
		_state_label.text = "Add a rock"
	elif from_empty and not poured and faults == 0 and not state["checking"]:
		_state_label.text = "Now pour the sand"
	var ready: bool = not state["checking"] and faults == 0 and laid and poured
	_put_btn.disabled = not ready or state["steps"] == 0 or _controller.is_busy()
	_new_btn.disabled = not ready

## The plenum, and the sand once it is in, of a tank that is built up in steps.
func _show_bed(plenum: float, sand_top: float, poured: bool) -> void:
	var size: Vector3 = _controller.tank_frame()["size"]
	for part: Array in [[_plenum, 0.0, plenum], [_sand, plenum, sand_top]]:
		var high := maxf(part[2] - part[1], 0.001)
		part[0].mesh.size = Vector3(size.x - TankFrame.WATER_GAP, high, size.z - TankFrame.WATER_GAP)
		part[0].position = Vector3(0.5 * size.x, part[1] + 0.5 * high, 0.5 * size.z)
	_plenum.visible = _on_screen and plenum > 0.0
	_sand.visible = _on_screen and poured

func _refresh() -> void:
	_rocks.clear()
	for d: Dictionary in _controller.draft_rocks():
		_rocks[d["id"]] = d
	for id: int in _nodes.keys():
		if not _rocks.has(id):
			_nodes[id].queue_free()
			_nodes.erase(id)
			_shapes.erase(id)
	for id: int in _rocks:
		var d: Dictionary = _rocks[id]
		if not _nodes.has(id):
			var node := MeshInstance3D.new()
			node.material_override = _rock_mat
			add_child(node)
			_nodes[id] = node
			for dot: MeshInstance3D in _dots.get(id, []):
				node.add_child(dot.duplicate())
			if d.has("rider"):
				var rider: Vector2i = d["rider"]
				node.add_child(_dot(rider.x, rider.y, Vector3(0.0, d["half"].y, 0.0), Vector3.UP, 0.010))
		_nodes[id].transform = d["at"]
		if _shapes.get(id, "") != d["shape"]:
			_shapes[id] = d["shape"]
			if _on_screen:
				_nodes[id].mesh = _controller.draft_rock_mesh(id)
			else:
				_to_draw.append(id)
		_nodes[id].material_overlay = _picked_mat if id == _picked else (_fault_mat if d["fault"] != "" else null)
	if not _rocks.has(_picked):
		_picked = -1
	_show_card()

## Where the corals of the tank are: dots in their colours that go along with the rocks.
func _place_dots() -> void:
	_forget_dots()
	for d: Dictionary in _controller.draft_corals():
		var dot := _dot(d["entry"], d["form"], d["at"], d["normal"], maxf(d["radius"], 0.004))
		if not _dots.has(d["rock"]):
			_dots[d["rock"]] = []
		_dots[d["rock"]].append(dot)

func _forget_dots() -> void:
	for rock: int in _dots:
		for dot: MeshInstance3D in _dots[rock]:
			dot.free()
	_dots.clear()

func _dot(entry: int, form: int, at: Vector3, normal: Vector3, radius: float) -> MeshInstance3D:
	var dot := MeshInstance3D.new()
	var ball := SphereMesh.new()
	ball.radius = radius
	ball.height = 1.4 * radius
	ball.radial_segments = 16
	ball.rings = 8
	var mat := StandardMaterial3D.new()
	var colors := _coral_page.colors_of(entry)
	mat.albedo_color = colors[form % colors.size()][0] if not colors.is_empty() else Color.WHITE
	mat.roughness = 0.8
	ball.material = mat
	dot.mesh = ball
	dot.position = at + normal.normalized() * 0.4 * radius
	return dot

func _add(kind: int) -> void:
	var rider := NONE
	var entry := _rider_opt.get_selected_id() - 1
	if entry >= 0:
		rider = Vector2i(entry, _rider_form)
	_pick_new(_controller.draft_add(kind, rider))

func _show_rider_colors(form: int) -> void:
	_rider_form = form
	for swatch in _rider_colors.get_children():
		swatch.queue_free()
	var forms := _coral_page.colors_of(_rider_opt.get_selected_id() - 1)
	for f in forms.size():
		var swatch := CoralPage.Swatch.new(forms[f][0], forms[f][1])
		swatch.set_pressed_no_signal(f == form)
		swatch.pressed.connect(_show_rider_colors.bind(f))
		_rider_colors.add_child(swatch)

func _pick_new(id: int) -> void:
	_picked = id
	_refresh()

func _pick(id: int) -> void:
	_picked = id
	_refresh() if active else _show_card()

func _change(what: String, by: float) -> void:
	_controller.call(what, _picked, by)
	_refresh()

func _turn(axis: Vector3, angle: float) -> void:
	_controller.draft_turn(_picked, axis, angle, false)
	_refresh()

## Tip the picked rock over as seen from the camera.
func _tip(along_view: bool, way: float) -> void:
	var right := _camera.global_basis.x
	right = Vector3(right.x, 0.0, right.z).normalized()
	_turn(right if along_view else right.cross(Vector3.UP) * -1.0, way * STEP_TURN)

func _show_card() -> void:
	var d: Dictionary = _rocks.get(_picked, {})
	_card.visible = active and visible and not d.is_empty()
	_ring.visible = _card.visible
	if d.is_empty():
		return
	var half: Vector3 = d["half"]
	_title.text = "%s%s" % [d["kind"], " (new)" if d["new"] else ""]
	_size_label.text = "%.0f × %.0f × %.0f cm" % [half.x * 200.0, half.z * 200.0, half.y * 200.0]
	_fault_note.text = d["fault"]
	_fault_note.visible = d["fault"] != ""
	var corals: int = _dots.get(_picked, []).size()
	var words := ""
	if d.has("rider"):
		words = "Comes with %s" % _stock.list[d["rider"].x]["label"]
	elif corals > 0:
		words = "%d coral%s on it. They go along, and out if you take it out." % [corals, "" if corals == 1 else " heads"]
	_corals_note.text = words
	_corals_note.visible = words != ""
	# What grows on a rock keeps its place only if the rock keeps its shape
	_shape_btn.visible = d["new"]
	_place_ring()
	_card.reset_size()

func _place_ring() -> void:
	var d: Dictionary = _rocks[_picked]
	var half: Vector3 = d["half"]
	var radius := maxf(half.x, maxf(half.y, half.z)) + 0.02
	_ring.transform = Transform3D(Basis.from_scale(Vector3(radius, 0.1, radius)), d["at"].origin)

## The left button went down along this ray. True if that took hold of something.
func press(from: Vector3, dir: Vector3) -> bool:
	if not _on_screen or waiting:
		return false
	if _picked >= 0:
		var middle: Vector3 = _rocks[_picked]["at"].origin
		var at := _on_level(from, dir, middle.y)
		var off := Vector2(at.x - middle.x, at.z - middle.z).length() - _ring.transform.basis.x.length()
		if at != Vector3.INF and absf(off) < RING_GRIP:
			_hold = Hold.RING
			_grip = at - middle
			return true
	var hit: Dictionary = _controller.draft_point_at(from, dir)
	if hit.is_empty():
		_pick(-1)
		return false
	_pick(hit["id"])
	_grip = hit["at"] - _rocks[_picked]["at"].origin
	_hold = Hold.ROCK
	return true

func drag(from: Vector3, dir: Vector3) -> void:
	if _hold == Hold.NOTHING or not _rocks.has(_picked):
		return
	var middle: Vector3 = _rocks[_picked]["at"].origin
	var at := _on_level(from, dir, middle.y + (_grip.y if _hold == Hold.ROCK else 0.0))
	if at == Vector3.INF:
		return
	if not dragging:
		dragging = true
		_controller.draft_hold(_picked)
	if _hold == Hold.ROCK:
		_controller.draft_slide(at.x - _grip.x, at.z - _grip.z)
	else:
		var now := at - middle
		var angle := atan2(_grip.x, _grip.z) - atan2(now.x, now.z)
		_controller.draft_turn(_picked, Vector3.UP, -angle, true)
		_grip = now
	_refresh()

func let_go() -> void:
	_hold = Hold.NOTHING
	dragging = false

func holding() -> bool:
	return _hold != Hold.NOTHING

## Where a ray crosses the level `y`, or INF if it does not within sight.
func _on_level(from: Vector3, dir: Vector3, y: float) -> Vector3:
	var t := (y - from.y) / dir.y if absf(dir.y) > 1e-4 else -1.0
	return from + dir * t if t > 0.0 and t < 4.0 else Vector3.INF
