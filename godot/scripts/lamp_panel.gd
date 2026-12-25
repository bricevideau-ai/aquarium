class_name LampPanel
extends VBoxContainer
## Controls of the lamps: how much UV is mixed into the moonlight, and how much light of each colour
## the daytime lamp gives. The daytime colours also feed what grows; the UV is only for looking.

signal changed
## A value was set for good (not while a slider is dragged).
signal settled

## [name, what it does, colour of its label], from short to long waves as in the simulation.
const MOST_UMOL_S: float = 40.0
const BANDS := [
	["Violet", "400-430 nm. Hardly visible, but it makes corals glow.", Color(0.75, 0.55, 1.0)],
	["Royal blue", "430-475 nm. The main light of a reef lamp.", Color(0.50, 0.65, 1.0)],
	["Cyan", "475-520 nm.", Color(0.45, 0.90, 0.95)],
	["Green, yellow", "520-585 nm. Makes the tank look brighter and whiter.", Color(0.75, 0.95, 0.45)],
	["Red", "585-700 nm. Warm looks; hair algae like it.", Color(1.0, 0.55, 0.45)],
]

var _controller: Node
var _uv: HSlider
var _bands: Array[HSlider] = []
var _total: Label
var _choice: OptionButton
var _ready_lamps: Array
var _values: Dictionary = {}
# Set on the command line: goes before what a loaded tank had
var _asked := false

func _init(controller: Node) -> void:
	_controller = controller
	_ready_lamps = controller.ready_lamps()
	var open := CheckButton.new()
	open.text = "Lamp colours"
	open.tooltip_text = "How much light of each colour the daytime lamp gives (µmol/s)."
	_choice = OptionButton.new()
	for lamp: Dictionary in _ready_lamps:
		_choice.add_item(lamp["name"])
	_choice.add_item("Own colours")
	_choice.set_item_disabled(_ready_lamps.size(), true)
	_choice.tooltip_text = "Daytime lamp. All give the same amount of light in different colours: a blue reef lamp,\nthe sun over the sea, and what is left of it 10 m down in the clearest water."
	_choice.item_selected.connect(func(k):
		set_spectrum(_ready_lamps[k]["flux"])
		_send()
		settled.emit())
	_uv = _add_row(self, "UV in moonlight", 100.0,
		"Violet lamp mixed into the light after dark, up to nothing but violet: corals glow green and cyan,\ncoralline algae orange-red. Only for looking: it does not feed or harm anything.", Color.WHITE)
	add_child(_choice)
	add_child(open)
	var box := VBoxContainer.new()
	box.visible = false
	open.toggled.connect(func(on): box.visible = on)
	add_child(box)
	for band in BANDS:
		var slider := _add_row(box, band[0], MOST_UMOL_S, band[1], band[2])
		slider.step = 0.1
		_bands.append(slider)
	_total = Label.new()
	_total.tooltip_text = "Light the lamp gives off at midday. Corals and algae grow by what reaches them."
	_total.mouse_filter = Control.MOUSE_FILTER_STOP
	box.add_child(_total)
	for slider in _bands:
		slider.value_changed.connect(func(_v): _send())
	_uv.value_changed.connect(func(_v): _show_values(); changed.emit())
	set_spectrum(usual_spectrum())

func _add_row(into: Container, text: String, most: float, hint: String, colour: Color) -> HSlider:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = text
	label.tooltip_text = hint
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	label.modulate = colour
	label.custom_minimum_size.x = 130.0
	row.add_child(label)
	var slider := HSlider.new()
	slider.max_value = most
	slider.step = 1.0
	slider.tooltip_text = hint
	slider.custom_minimum_size.x = 150.0
	slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider.drag_ended.connect(func(moved): if moved: settled.emit())
	row.add_child(slider)
	var value := Label.new()
	value.custom_minimum_size.x = 50.0
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(value)
	_values[slider] = value
	into.add_child(row)
	return slider

func _show_values() -> void:
	_values[_uv].text = "%d %%" % int(_uv.value)
	var sum := 0.0
	for slider in _bands:
		_values[slider].text = "%.1f" % slider.value
		sum += slider.value
	_total.text = "%.0f µmol/s in all" % sum
	var now := spectrum()
	_choice.select(_ready_lamps.size())
	for k in _ready_lamps.size():
		var flux: PackedFloat32Array = _ready_lamps[k]["flux"]
		if range(flux.size()).all(func(b): return absf(flux[b] - now[b]) < 0.06):
			_choice.select(k)

func _send() -> void:
	_show_values()
	_controller.set_lamp_spectrum(spectrum())
	changed.emit()

## Share of violet lamp in the light after dark, 0 to 1.
func uv_share() -> float:
	return _uv.value / 100.0

func set_uv_share(share: float) -> void:
	_uv.set_value_no_signal(share * 100.0)
	_show_values()

## Light of the daytime lamp per band, violet to red (µmol/s).
func spectrum() -> PackedFloat32Array:
	var out := PackedFloat32Array()
	for slider in _bands:
		out.append(slider.value)
	return out

func usual_spectrum() -> PackedFloat32Array:
	return _ready_lamps[0]["flux"]

func set_spectrum(flux: PackedFloat32Array) -> void:
	for b in mini(flux.size(), _bands.size()):
		_bands[b].set_value_no_signal(flux[b])
	_show_values()

## Lamp from the command line: the name of one, or "7.5,26,12.5,9.5,5.5" (µmol/s).
func ask(text: String) -> void:
	var flux := PackedFloat32Array(Array(text.split_floats(",")))
	for lamp: Dictionary in _ready_lamps:
		if lamp["arg"] == text:
			flux = lamp["flux"]
	if flux.size() != _bands.size():
		push_error("--lamp %s: not a lamp" % text)
		return
	set_spectrum(flux)
	_asked = true

## Give a tank that is being built the chosen lamp.
func send_to_new_tank() -> void:
	_asked = false
	_controller.set_lamp_spectrum(spectrum())

## Show the lamp of a tank that was loaded, or give it the one asked for.
func meet_loaded_tank() -> void:
	if _asked:
		send_to_new_tank()
	else:
		set_spectrum(_controller.lamp_spectrum())
