class_name TankView
extends Node3D
## Something that lives in the tank and is drawn. The viewer calls all of its views in the same way, so a new one
## only has to be added to its list.

## Level-of-detail bias of what only casts a shadow
const SHADE_BIAS := 0.1

var _controller: ReefController
## Light of the lamps now, against midday
var _light_now := 1.0

func _init(controller: ReefController) -> void:
	_controller = controller

## There is a new tank: forget what was drawn for the last one.
func build() -> void:
	pass

## Something may have grown, appeared or gone.
func refresh() -> void:
	pass

## Of corals, which the nursery looks after: have what `make` needs for what `d` tells.
func learn(_d: Dictionary) -> void:
	pass

## The nodes of what `d` tells, first the one that holds the others. Any thread may call it.
func make(_d: Dictionary) -> Array:
	return []

## Draw what was made.
func put(_seed: int, _made: Array) -> void:
	pass

## The simulation has taken a step.
func follow() -> void:
	pass

## Move on by `delta` seconds. `runs`: time passes in the tank.
func move(_delta: float, _runs: bool) -> void:
	pass

func light(lm: float) -> void:
	_light_now = lm

## Let `shape`, the coarsest version of something, cast the shadow of all its `versions`, which then cast none. A spot
## light would draw the shadow of every version, however far away, and the sun that of the finest one four times.
static func shade_with(shape: GeometryInstance3D, versions: Array) -> void:
	for version: GeometryInstance3D in versions:
		version.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	shape.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY

## Let a coarser version of `node` cast its shadow, if its mesh has one: shadows are soft.
static func shade_coarser(node: MeshInstance3D) -> MeshInstance3D:
	var shape := MeshInstance3D.new()
	shape.mesh = node.mesh
	shape.material_override = node.material_override
	shape.lod_bias = SHADE_BIAS
	shade_with(shape, [node])
	node.add_child(shape)
	return shape

## Have a body for each of `count` animals in `bodies`, and hide the others. `mesh` may be null, if they differ.
func _enough(bodies: Array[MeshInstance3D], count: int, kind: String, mesh: Mesh) -> void:
	while bodies.size() < count:
		var fresh := MeshInstance3D.new()
		fresh.name = "%s%d" % [kind, bodies.size()]
		fresh.mesh = mesh
		fresh.material_override = ShaderMaterial.new()
		# Its bones place it, not the node
		fresh.custom_aabb = TankFrame.ROOM
		add_child(fresh)
		bodies.append(fresh)
	for i in bodies.size():
		bodies[i].visible = i < count
