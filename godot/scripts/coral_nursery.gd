class_name CoralNursery
extends RefCounted
## Brings the corals up to date as they grow. The controller looks for changes and works out the new shapes on a thread
## of its own, other threads make meshes and nodes of them, and the picture only takes the finished corals over.

## Time that a picture spends on it at most, and a little more (ms): while somebody waits for a tank, and later
const HURRIED_MS := 6.0
const TAKES_MS := 1.0
## Corals that are made at once: while somebody waits for a tank, and later
const AT_ONCE := 4
const LATER := 1

var _controller: ReefController
var _stony: StonyCoralView
var _mats: MatCoralView
# Corals that are being made, in order: task, what was told, and where the result goes
var _tasks: Array = []
var _hurried := false
# The list of all corals, which comes last
var _all: Dictionary = {}

func _init(controller: ReefController, stony: StonyCoralView, mats: MatCoralView) -> void:
	_controller = controller
	_stony = stony
	_mats = mats

## There is another tank.
func begin_anew() -> void:
	for made in _tasks:
		WorkerThreadPool.wait_for_task_completion(made[0])
		made[2][0].free()
	_tasks.clear()
	_all = {}
	_hurried = true
	_controller.watch_growth(true)

## Some may have grown, appeared or gone.
func look() -> void:
	_controller.watch_growth(false)

## Whether some are not drawn as they are yet.
func is_busy() -> bool:
	return not _tasks.is_empty() or _controller.is_growing() or not _all.is_empty() or _stony.is_placing()

## Called for every picture.
func step() -> void:
	var until := Time.get_ticks_usec() + int((HURRIED_MS if _hurried else TAKES_MS) * 1000.0)
	while Time.get_ticks_usec() < until:
		if _stony.go_on():
			continue
		if not _tasks.is_empty() and WorkerThreadPool.is_task_completed(_tasks[0][0]):
			var made: Array = _tasks.pop_front()
			WorkerThreadPool.wait_for_task_completion(made[0])
			_view(made[1]).put(made[1]["seed"], made[2])
			continue
		if not _all.is_empty():
			if not _tasks.is_empty():
				return
			_stony.keep(_all["stony"], _all["health"])
			_mats.keep(_all["mats"])
			_all = {}
			_hurried = false
			return
		if _tasks.size() >= (AT_ONCE if _hurried else LATER):
			return
		var d := _controller.next_growth()
		if d.is_empty():
			return
		match d["what"]:
			"all":
				_all = d
			"walls":
				_mats.part(d["seed"], d["walls"])
			_:
				_make(d)

func _make(d: Dictionary) -> void:
	var view := _view(d)
	view.learn(d)
	var result: Array = []
	_tasks.append([WorkerThreadPool.add_task(func(): result.append_array(view.make(d)), false, "coral"), d, result])

func _view(d: Dictionary) -> TankView:
	return _stony if d["what"] == "stony" else _mats
