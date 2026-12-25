class_name TankStock
extends RefCounted
## How many there are of what can live in the tank, one number for each entry of
## `ReefController.stock_list()`, and what the command line asked for.

## A number was set: the group of the entry, and the telemetry after it.
signal changed(group: String, telemetry: String)
## The numbers may be different now.
signal counted

var list: Array = ReefController.stock_list()
var counts := PackedInt32Array()
# Given on the command line, or asked for before there is a tank: applies to a loaded tank as well
var _asked: Dictionary = {}
var _controller: ReefController

func _init(controller: ReefController) -> void:
	_controller = controller
	counts.resize(list.size())
	for k in list.size():
		# A new tank starts with a crew of snails
		counts[k] = 4 if list[k]["arg"] in ["--trochus", "--cerith"] else 0

func most(group: String) -> int:
	for entry: Dictionary in list:
		if entry["group"] == group:
			return entry["most"]
	return 0

## Put in or take out until there are `count` of entry `k`.
func set_count(k: int, count: int) -> void:
	counts[k] = clampi(count, 0, list[k]["most"])
	var telemetry: String = _controller.set_stock(k, counts[k])
	changed.emit(list[k]["group"], telemetry)
	counted.emit()

## Take `value` if `arg` is the option of an entry.
func take_arg(arg: String, value: String) -> bool:
	for k in list.size():
		if list[k]["arg"] == arg:
			counts[k] = clampi(int(value), 0, list[k]["most"])
			_asked[k] = true
			return true
	return false

func asked(group: String) -> bool:
	return _asked.keys().any(func(k): return list[k]["group"] == group)

## A tank with new rocks starts without the corals of the old one.
func leave_corals_out() -> void:
	for k in list.size():
		if list[k]["group"] in ["stony", "mat"]:
			counts[k] = 0

## Stock a tank that is being built.
func stock_all() -> void:
	for k in list.size():
		_controller.set_stock(k, counts[k])

## Stock the tank that is ready with what was asked for.
func stock_asked() -> void:
	for k in list.size():
		if _asked.has(k):
			_controller.set_stock(k, counts[k])
	_asked.clear()

## Animals breed and die, corals die: count again.
func count_again() -> void:
	var now: PackedInt32Array = _controller.stock_counts()
	for k in now.size():
		if not _asked.has(k):
			counts[k] = now[k]
	counted.emit()
