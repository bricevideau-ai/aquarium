class_name TankSettings
extends RefCounted
## The settings of the tank that have a control in the panel. A new one needs its control in `ViewerUi`, its value in
## `ReefController.get_tank_settings`, and one line in `_init` here. What starts, loads or leaves a tank goes by
## this list.

## The tank answered to a new value.
signal answered(text: String)

## One or more controls that are sent to the tank with one call.
class Setting:
	var part: String
	## Takes the values of the controls; not valid if only a new tank takes them
	var tell: Callable
	## By their names in `get_tank_settings`
	var controls: Dictionary
	## On the command line. Of a checkbox it stands alone, and turns it over.
	var option: String
	## Given there, and not sent to the tank yet: goes before what a loaded tank has
	var asked := false

	func send() -> Variant:
		asked = false
		return tell.callv(controls.values().map(TankSettings.value_of))

var _all: Array[Setting] = []

func _init(ui: ViewerUi, tank: ReefController) -> void:
	_add("food", tank.set_daily_feed_grams, {"feed_g_per_day": ui.feed_slider}, "--feed")
	_add("food", tank.set_daily_nori_grams, {"nori_g_per_day": ui.nori_spin}, "--nori")
	_add("plants", tank.set_sargassum, {"sargassum": ui.plant_toggle}, "--no-sargassum")
	_add("care", tank.set_scrape_back_glass_days, {"scrape_back_glass_days": ui.scrape_spin}, "--scrape-glass")
	_add("care", tank.set_wipe_glass_days, {"wipe_glass_days": ui.wipe_spin}, "--wipe-glass")
	_add("care", tank.set_skimmer_lph, {"skimmer_lph": ui.skimmer_spin})
	_add("care", tank.set_surface_skimmer_lph, {"surface_skimmer_lph": ui.surface_skimmer_spin})
	_add("care", tank.set_water_change, {
		"water_change_percent": ui.change_spin, "water_change_days": ui.change_days_spin, "water_change_kh": ui.salt_spin})
	_add("care", tank.set_dosing, {"limewater_percent": ui.lime_spin, "two_part_dkh": ui.two_part_spin})
	_add("corals", tank.set_zoanthus_mixed, {"zoanthus_mixed": ui.mixed_toggle}, "--zoanthus-mixed")
	_add("corals", tank.set_leather_cm, {"leather_cm": ui.leather_spin}, "--leather-cm")
	# These go with the call that builds a tank
	_add("panes", tank.set_clean_all_glass, {"clean_back_glass": ui.clean_glass_toggle})
	_add("sand", Callable(), {"fresh": ui.fresh_toggle}, "--fresh")
	_add("sand", Callable(), {"sand_screen": ui.screen_toggle}, "--no-sand-screen")

func _add(part: String, tell: Callable, controls: Dictionary, option := "") -> void:
	var one := Setting.new()
	one.part = part
	one.tell = tell
	one.controls = controls
	one.option = option
	_all.append(one)
	if not tell.is_valid():
		return
	for control: Control in controls.values():
		var moved: Signal = control.toggled if control is BaseButton else control.value_changed
		moved.connect(func(_v):
			var answer: Variant = one.send()
			if answer is String:
				answered.emit(answer))

static func value_of(control: Control) -> Variant:
	return control.button_pressed if control is BaseButton else control.value

## Set a control without telling the tank.
static func put(control: Control, value: Variant) -> void:
	if control is BaseButton:
		control.set_pressed_no_signal(bool(value))
	else:
		control.set_value_no_signal(float(value))

func _of(parts: Array) -> Array[Setting]:
	return _all.filter(func(one): return one.part in parts)

## Take `value` if `option` is that of a number.
func take_option(option: String, value: String) -> bool:
	for one in _all:
		var control: Control = one.controls.values()[0]
		if one.option == option and control is Range:
			put(control, value)
			one.asked = true
			return true
	return false

## Take `option` if it is that of a checkbox.
func take_flag(option: String) -> bool:
	for one in _all:
		var control: Control = one.controls.values()[0]
		if one.option == option and control is BaseButton:
			put(control, not control.button_pressed)
			one.asked = one.tell.is_valid()
			return true
	return false

## Use these parts of the panel for a loaded tank as well.
func ask(part: String) -> void:
	for one in _of([part]):
		one.asked = true

## Tell the tank what the panel says.
func send(parts: Array) -> void:
	for one in _of(parts):
		one.send()

## Tell the tank what was asked for on the command line.
func send_asked() -> void:
	for one in _all:
		if one.asked:
			one.send()

## Show what `tank` is set to (see `get_tank_settings`), but for what was asked for.
func show_tank(tank: Dictionary) -> void:
	for one in _all:
		if not one.asked:
			for key: String in one.controls:
				put(one.controls[key], tank[key])

## Values of these parts by control, for `put_back`.
func values(parts: Array) -> Dictionary:
	var out := {}
	for one in _of(parts):
		for control: Control in one.controls.values():
			out[control] = value_of(control)
	return out

static func put_back(kept: Dictionary) -> void:
	for control: Control in kept:
		put(control, kept[control])
