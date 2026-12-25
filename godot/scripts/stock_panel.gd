class_name StockPanel
extends RefCounted
## The fields of the panel that stock the tank, one for each entry of `ReefController.stock_list()`,
## and what the command line asked for.

## Fields of these groups share a row, below the one with the snails of a new tank.
const ROWS: Array = [["snail"], ["urchin", "cucumber", "shrimp", "fish"], ["stony"], ["mat"]]

var list: Array = ReefController.stock_list()
var spins: Array[SpinBox] = []
## Row of the panel by the first group in it.
var rows: Dictionary = {}
# Given on the command line, or asked for before there is a tank: applies to a loaded tank as well
var _asked: Dictionary = {}
var _controller: ReefController

## `placed`: fields that the scene has already, for the first entries. `changed` is called with the
## group and the telemetry once a number has changed.
func _init(controller: ReefController, placed: Array[SpinBox], changed: Callable) -> void:
	_controller = controller
	spins.resize(list.size())
	var above: Control = placed[0].get_parent()
	for groups: Array in ROWS:
		var row := HBoxContainer.new()
		for group: String in groups:
			for k in list.size():
				if list[k]["group"] == group:
					spins[k] = placed[k] if k < placed.size() else _add_field(row, list[k])
		above.add_sibling(row)
		above = row
		rows[groups[0]] = row
	for k in list.size():
		spins[k].max_value = list[k]["most"]
		spins[k].value_changed.connect(func(v):
			changed.call(list[k]["group"], _controller.set_stock(k, int(v))))

func _add_field(row: HBoxContainer, entry: Dictionary) -> SpinBox:
	row.add_child(hint_label(entry["label"], entry["tip"]))
	var spin := SpinBox.new()
	row.add_child(spin)
	return spin

static func hint_label(text: String, hint: String) -> Label:
	var label := Label.new()
	label.text = text
	label.tooltip_text = hint
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	return label

func most(group: String) -> int:
	for entry: Dictionary in list:
		if entry["group"] == group:
			return entry["most"]
	return 0

## Take `value` if `arg` is an option for one of the fields.
func take_arg(arg: String, value: String) -> bool:
	for k in list.size():
		if list[k]["arg"] == arg:
			spins[k].set_value_no_signal(float(value))
			_asked[k] = true
			return true
	return false

func asked(group: String) -> bool:
	return _asked.keys().any(func(k): return list[k]["group"] == group)

## Stock a tank that is being built with what the fields say.
func stock_all() -> void:
	for k in list.size():
		_controller.set_stock(k, int(spins[k].value))

## Stock the tank that is ready with what was asked for.
func stock_asked() -> void:
	for k in list.size():
		if _asked.has(k):
			_controller.set_stock(k, int(spins[k].value))
	_asked.clear()

## Show how many there are, except where a number was asked for.
func show_counts() -> void:
	var now: PackedInt32Array = _controller.stock_counts()
	for k in now.size():
		if not _asked.has(k):
			spins[k].set_value_no_signal(now[k])

## Snails breed and die: show how many there are now, unless a number is being typed.
func show_snails() -> void:
	var now: PackedInt32Array = _controller.stock_counts()
	for k in now.size():
		if list[k]["group"] == "snail" and not _asked.has(k) and not spins[k].get_line_edit().has_focus():
			spins[k].set_value_no_signal(now[k])
