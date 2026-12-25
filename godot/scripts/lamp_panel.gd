class_name LampPanel
extends VBoxContainer
## Controls of the lamps: how much UV is mixed into the moonlight, and how strong each colour of the
## daytime lamp is. The daytime colours also feed what grows; the UV is only for looking.

signal changed
## A value was set for good (not while a slider is dragged).
signal settled

## [name, what it does, colour of its label], from short to long waves as in the simulation.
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
var _values: Dictionary = {}
# Set on the command line: goes before what a loaded tank had
var _asked := false

func _init(controller: Node) -> void:
	_controller = controller
	var open := CheckButton.new()
	open.text = "Lamp colours"
	open.tooltip_text = "How strong each colour of the daytime lamp is, against the usual lamp."
	_uv = _add_row(self, "UV in moonlight", 100.0,
		"Violet lamp mixed into the light after dark, up to nothing but violet: corals glow green and cyan,\ncoralline algae orange-red. Only for looking: it does not feed or harm anything.", Color.WHITE)
	add_child(open)
	var box := VBoxContainer.new()
	box.visible = false
	open.toggled.connect(func(on): box.visible = on)
	add_child(box)
	for band in BANDS:
		var slider := _add_row(box, band[0], 150.0, band[1], band[2])
		slider.set_value_no_signal(100.0)
		_bands.append(slider)
	var last := HBoxContainer.new()
	_total = Label.new()
	_total.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_total.tooltip_text = "Light the lamp gives off at midday. Corals and algae grow by what reaches them."
	_total.mouse_filter = Control.MOUSE_FILTER_STOP
	last.add_child(_total)
	var reset := Button.new()
	reset.text = "Usual lamp"
	reset.pressed.connect(func(): set_spectrum([1.0, 1.0, 1.0, 1.0, 1.0]); _send(); settled.emit())
	last.add_child(reset)
	box.add_child(last)
	for slider in _bands:
		slider.value_changed.connect(func(_v): _send())
	_uv.value_changed.connect(func(_v): _show_values(); changed.emit())
	_show_values()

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
	for slider: HSlider in _values:
		_values[slider].text = "%d %%" % int(slider.value)
	var usual: PackedFloat32Array = _controller.usual_lamp_spectrum()
	var now := spectrum()
	var sum := 0.0
	for b in usual.size():
		sum += usual[b] * now[b]
	_total.text = "%.0f µmol/s in all" % sum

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

## Strength of each band of the daytime lamp against the usual one.
func spectrum() -> PackedFloat32Array:
	var out := PackedFloat32Array()
	for slider in _bands:
		out.append(slider.value / 100.0)
	return out

func set_spectrum(strengths: Array) -> void:
	for b in mini(strengths.size(), _bands.size()):
		_bands[b].set_value_no_signal(float(strengths[b]) * 100.0)
	_show_values()

## Percent for each band from the command line, "100,100,50,20,0".
func ask(text: String) -> void:
	set_spectrum(Array(text.split_floats(",")).map(func(p): return p / 100.0))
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
		set_spectrum(Array(_controller.lamp_spectrum()))
