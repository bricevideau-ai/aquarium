class_name LampPanel
extends VBoxContainer
## Controls of the lamps, the same for the light of the day and that of the night: ready colours, how much there is of
## each, and UV. What grows follows the five colours of the day; its UV and all of the night are only for looking.

signal changed
## A value was set for good (not while a slider is dragged).
signal settled

const MOST_UMOL_S: float = 40.0
## [name, what it does, colour of its label], from short to long waves as in the simulation.
const BANDS := [
	["Violet", "400-430 nm. Hardly visible, but it makes corals glow. What reef lamps call UV is mostly this.", Color(0.75, 0.55, 1.0)],
	["Royal blue", "430-475 nm. The main light of a reef lamp.", Color(0.50, 0.65, 1.0)],
	["Cyan", "475-520 nm.", Color(0.45, 0.90, 0.95)],
	["Green, yellow", "520-585 nm. Makes the tank look brighter and whiter.", Color(0.75, 0.95, 0.45)],
	["Red", "585-700 nm. Warm looks; hair algae like it.", Color(1.0, 0.55, 0.45)],
]

## The light of the day or of the night. Dictionaries of it have `flux`, the five colours, and `uv`.
class Lamp:
	signal moved
	signal settled
	var bands: Array[HSlider] = []
	var uv: HSlider
	var ready_made: Array
	var tuning := VBoxContainer.new()
	var _choice := OptionButton.new()
	var _values: Dictionary = {}
	var _format: String
	# Set on the command line: goes before what a loaded tank had
	var asked := false

	func _init(into: Control, title: String, hint: String, ready_lamps: Array, most: float, step: float, format: String,
			uv_title: String, uv_hint: String) -> void:
		ready_made = ready_lamps
		_format = format
		for lamp: Dictionary in ready_made:
			_choice.add_item(lamp["name"])
		_choice.add_item("Own colours")
		_choice.set_item_disabled(ready_made.size(), true)
		_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_choice.item_selected.connect(func(k):
			put(ready_made[k])
			moved.emit()
			settled.emit())
		into.add_child(UiKit.row([title, _choice], hint))
		var open := UiKit.check("Tune its colours", false, "How much light of each colour it gives")
		open.toggled.connect(func(on): tuning.visible = on)
		into.add_child(open)
		tuning.visible = false
		into.add_child(tuning)
		for band in BANDS:
			bands.append(_slider(tuning, band[0], most, step, band[1], band[2]))
		uv = _slider(into, uv_title, most, step, uv_hint, UiKit.TEXT)

	func _slider(into: Control, text: String, most: float, step: float, hint: String, color: Color) -> HSlider:
		var slider := UiKit.slider(0.0, most, step, 0.0)
		slider.tooltip_text = hint
		slider.value_changed.connect(func(_v): _show_values(); moved.emit())
		slider.drag_ended.connect(func(was_moved): if was_moved: settled.emit())
		var value := UiKit.label("", UiKit.DIM)
		value.custom_minimum_size.x = 48.0
		value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		_values[slider] = value
		var row := UiKit.row([text, slider, value], hint)
		var label: Label = row.get_child(0)
		label.custom_minimum_size.x = 118.0
		label.add_theme_color_override("font_color", color)
		into.add_child(row)
		return slider

	func light() -> Dictionary:
		var flux := PackedFloat32Array()
		for slider in bands:
			flux.append(slider.value)
		return {"flux": flux, "uv": uv.value}

	## Show `light` without telling anyone.
	func put(light_now: Dictionary) -> void:
		var flux: PackedFloat32Array = light_now["flux"]
		for b in mini(flux.size(), bands.size()):
			# Lamps over a deep tank can be stronger than the sliders usually go
			bands[b].max_value = maxf(bands[b].max_value, flux[b])
			bands[b].set_value_no_signal(flux[b])
		uv.set_value_no_signal(light_now["uv"])
		_show_values()

	func _show_values() -> void:
		for slider: HSlider in _values:
			_values[slider].text = _format % slider.value
		var now := light()
		_choice.select(ready_made.size())
		for k in ready_made.size():
			var flux: PackedFloat32Array = ready_made[k]["flux"]
			if absf(ready_made[k]["uv"] - now["uv"]) < 0.06 \
					and range(flux.size()).all(func(b): return absf(flux[b] - now["flux"][b]) < 0.06):
				_choice.select(k)

	## From the command line: the name of a ready one, or "7.5,26,12.5,9.5,5.5", and UV behind it if there is some.
	func ask(text: String) -> bool:
		for lamp: Dictionary in ready_made:
			if lamp["arg"] == text:
				put(lamp)
				asked = true
				return true
		var numbers := Array(text.split_floats(","))
		if numbers.size() != bands.size() and numbers.size() != bands.size() + 1:
			return false
		put({"flux": PackedFloat32Array(numbers.slice(0, bands.size())),
			"uv": numbers[bands.size()] if numbers.size() > bands.size() else 0.0})
		asked = true
		return true

	func ask_uv(value: float) -> void:
		uv.set_value_no_signal(value)
		_show_values()
		asked = true

var day: Lamp
var night: Lamp
var _controller: Node
var _total: Label

func _init(controller: Node) -> void:
	_controller = controller
	day = Lamp.new(self, "Day lamp",
		"All give the same amount of light in different colours: a blue reef lamp, the tropical sun at noon over the sea,\nand what is left of it 10 m down in the clearest water.",
		controller.ready_lamps(), MOST_UMOL_S, 0.1, "%.1f", "UV in daylight",
		"320-400 nm (µmol/s), on top of the other colours: corals glow. The glow is drawn stronger than it is,\nor nobody would see it. Only for looking: it does not feed or harm anything.")
	_total = UiKit.note("")
	day.tuning.add_child(_total)
	night = Lamp.new(self, "Moonlight",
		"Colour of the light at night, which is drawn far brighter than it is so that the tank can be seen.\nOnly for looking: what lives in the tank gets 0.3 % of the daylight at night, whatever is set here.",
		controller.ready_moons(), 100.0, 1.0, "%.0f %%", "UV in moonlight",
		"On top of the other colours of the night: corals glow green and cyan, coralline algae orange-red.\nOnly for looking: it does not feed or harm anything.")
	day.moved.connect(func(): _send_day(); changed.emit())
	night.moved.connect(func(): _send_night(); changed.emit())
	for lamp: Lamp in [day, night]:
		lamp.settled.connect(settled.emit)
		lamp.put(lamp.ready_made[0])
	_show_total()

func _show_total() -> void:
	var sum := 0.0
	for flux in spectrum():
		sum += flux
	_total.text = "%.0f µmol/s in all, as a mean over the brightest ten hours; a third more at noon.\nWhat grows follows the light that reaches it." % sum

func _send_day() -> void:
	_show_total()
	_controller.set_lamp_spectrum(spectrum())
	_controller.set_lamp_uv(day.uv.value)

func _send_night() -> void:
	_controller.set_moonlight(night.light()["flux"], night.uv.value)

## Light of the daytime lamp per band, violet to red (µmol/s).
func spectrum() -> PackedFloat32Array:
	return day.light()["flux"]

func usual_spectrum() -> PackedFloat32Array:
	return day.ready_made[0]["flux"]

## What is set here, for `put_back`.
func settings() -> Array[Dictionary]:
	return [day.light(), night.light()]

func put_back(kept: Array[Dictionary]) -> void:
	day.put(kept[0])
	night.put(kept[1])
	_show_total()

## Give a tank that is being built the chosen lamps.
func send_to_new_tank() -> void:
	day.asked = false
	night.asked = false
	_send_day()
	_send_night()

## Show the lamps of a tank that was loaded, or give it those asked for.
func meet_loaded_tank() -> void:
	if day.asked:
		_send_day()
	else:
		day.put({"flux": _controller.lamp_spectrum(), "uv": _controller.lamp_uv()})
	if night.asked:
		_send_night()
	else:
		night.put(_controller.moonlight())
	day.asked = false
	night.asked = false
	_show_total()
