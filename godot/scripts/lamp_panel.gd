class_name LampPanel
extends VBoxContainer
## Controls of the lamps: how much light of each colour the daytime lamp gives, and how much UV is mixed
## into the daylight and the moonlight. The daytime colours also feed what grows; the UV is only for looking.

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
var _day_uv: HSlider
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
	_choice = OptionButton.new()
	for lamp: Dictionary in _ready_lamps:
		_choice.add_item(lamp["name"])
	_choice.add_item("Own colours")
	_choice.set_item_disabled(_ready_lamps.size(), true)
	_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_choice.item_selected.connect(func(k):
		set_spectrum(_ready_lamps[k]["flux"])
		_send()
		settled.emit())
	add_child(UiKit.row(["Day lamp", _choice],
		"All give the same amount of light in different colours: a blue reef lamp, the sun over the sea,\nand what is left of it 10 m down in the clearest water."))
	var box := VBoxContainer.new()
	box.visible = false
	var open := UiKit.check("Tune its colours", false, "How much light of each colour the day lamp gives (µmol/s)")
	open.toggled.connect(func(on): box.visible = on)
	add_child(open)
	add_child(box)
	for band in BANDS:
		var slider := UiKit.slider(0.0, MOST_UMOL_S, 0.1, 0.0)
		box.add_child(_row(band[0], slider, band[1], band[2]))
		_bands.append(slider)
	_total = UiKit.note("")
	box.add_child(_total)
	for slider in _bands:
		slider.value_changed.connect(func(_v): _send())
	_day_uv = UiKit.slider(0.0, 100.0, 1.0, 0.0)
	add_child(_row("UV in daylight", _day_uv,
		"Violet lamp on top of the other colours of the day, which stay as they are: corals glow.\nAt dawn and dusk it blends with the moonlight, as all colours do.\nOnly for looking: for violet light that corals grow by, tune the colours of the day lamp."))
	_uv = UiKit.slider(0.0, 100.0, 1.0, 0.0)
	add_child(_row("UV in moonlight", _uv,
		"Violet lamp mixed into the light after dark, up to nothing but violet: corals glow green and cyan,\ncoralline algae orange-red. Only for looking: it does not feed or harm anything."))
	for slider: HSlider in [_day_uv, _uv]:
		slider.value_changed.connect(func(_v): _show_values(); changed.emit())
	set_spectrum(usual_spectrum())

func _row(text: String, slider: HSlider, hint: String, color := UiKit.TEXT) -> HBoxContainer:
	slider.tooltip_text = hint
	slider.drag_ended.connect(func(moved): if moved: settled.emit())
	var value := UiKit.label("", UiKit.DIM)
	value.custom_minimum_size.x = 48.0
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_values[slider] = value
	var row := UiKit.row([text, slider, value], hint)
	var label: Label = row.get_child(0)
	label.custom_minimum_size.x = 118.0
	label.add_theme_color_override("font_color", color)
	return row

func _show_values() -> void:
	for slider: HSlider in [_day_uv, _uv]:
		_values[slider].text = "%d %%" % int(slider.value)
	var sum := 0.0
	for slider in _bands:
		_values[slider].text = "%.1f" % slider.value
		sum += slider.value
	_total.text = "%.0f µmol/s in all at midday. What grows follows the light that reaches it." % sum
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

## Strength of the violet lamp by day, 0 to 1.
func day_uv_share() -> float:
	return _day_uv.value / 100.0

func set_day_uv_share(share: float) -> void:
	_day_uv.set_value_no_signal(share * 100.0)
	_show_values()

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
		# Lamps over a deep tank can be stronger than the sliders usually go
		_bands[b].max_value = maxf(MOST_UMOL_S, flux[b])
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
