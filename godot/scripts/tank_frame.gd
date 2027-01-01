class_name TankFrame
extends RefCounted
## What stands around the water: glass, stand and lamps, and the numbers that go with the size of the
## tank. The scene is laid out for the usual tank of 60 x 40 x 40 cm; any other is fitted here.

const USUAL_SIZE := Vector3(0.6, 0.4, 0.4)
const USUAL_WATER_Y := 0.37
## The water keeps this far from the panes on both sides together (m)
const WATER_GAP := 0.004
## Tanks this many times wider than the usual one are drawn and computed more coarsely
const WIDE := 1.5
## One lamp housing is about this long, and lamps of a row stand this far apart at least (m).
const LAMP_M := 0.34
## The housings of a row are shorter (m)
const ROW_LAMP_M := 0.2
## Holds any tank, for what is moved by shaders beyond the bounds of its mesh.
const ROOM := AABB(Vector3.ZERO, Vector3(2.0, 1.0, 1.0))
## The size of the tank on screen, and the height of its water (m).
static var size := USUAL_SIZE
static var water_y := USUAL_WATER_Y
var _root: Node3D
var _backdrop: MeshInstance3D

func _init(root: Node3D) -> void:
	_root = root
	set_globals()

static func set_globals() -> void:
	RenderingServer.global_shader_parameter_set("water_tank_xz", Vector2(size.x, size.z))
	RenderingServer.global_shader_parameter_set("water_surface_y", water_y)
	RenderingServer.global_shader_parameter_set("glass_stands", 1.0)

## Whether the tank on screen is as big as the usual one.
static func usual() -> bool:
	return size.is_equal_approx(USUAL_SIZE) and is_equal_approx(water_y, USUAL_WATER_Y)

## How much wider the tank is than the usual one.
static func wider() -> float:
	return maxf(size.x / USUAL_SIZE.x, size.z / USUAL_SIZE.z)

## Whether it is so wide that it is drawn and computed more coarsely.
static func is_wide() -> bool:
	return wider() > WIDE

## Width and depth of the water surface (m).
static func water_area() -> Vector2:
	return Vector2(size.x - WATER_GAP, size.z - WATER_GAP)

## Fit the scene to the tank of `frame` (`ReefController.tank_frame`). Returns whether its size is
## another than before.
func fit(frame: Dictionary) -> bool:
	if frame.is_empty():
		return false
	var changed := not size.is_equal_approx(frame["size"]) or not is_equal_approx(water_y, frame["water_y"])
	size = frame["size"]
	water_y = frame["water_y"]
	set_globals()
	if changed:
		_fit_glass()
		# These come with coarser versions in a wide tank
		LargePolypLook.forget_meshes()
		_fit_rays()
	_fit_lamps(frame["lamp_center"], frame["lamp_size"])
	_fit_backdrop(frame["bright_back"])
	return changed

func _part(path: String) -> MeshInstance3D:
	return _root.get_node(path) as MeshInstance3D

func _fit_glass() -> void:
	var middle := Vector3(0.5 * size.x, 0.0, 0.5 * size.z)
	var glass := _part("GlassBox")
	(glass.mesh as BoxMesh).size = size + 0.002 * Vector3.ONE
	glass.position = 0.5 * size
	(glass.get_surface_override_material(0) as ShaderMaterial).set_shader_parameter("half_size", 0.5 * size)
	var table := _part("StandTable")
	(table.mesh as BoxMesh).size = Vector3(size.x + 0.9, 0.045, size.z + 0.65)
	table.position = middle + Vector3(0.0, table.position.y, 0.0)
	var mat := _part("LevelingMat")
	(mat.mesh as BoxMesh).size = Vector3(size.x + 0.006, 0.008, size.z + 0.006)
	mat.position = middle + Vector3(0.0, mat.position.y, 0.0)
	var water := _part("WaterSurface")
	water.position = middle + Vector3(0.0, water_y, 0.0)
	(water.mesh as PlaneMesh).size = water_area()

func _fit_rays() -> void:
	for path: String in ["GodRaysA", "GodRaysB"]:
		var rays := _part(path)
		rays.position = Vector3(0.5 * size.x, 0.65 * water_y, 0.5 * size.z)
		(rays.mesh as PlaneMesh).size = Vector2(0.7 * size.x, 0.68 * water_y)

## A row of lamps as long as the one that was simulated.
func _fit_lamps(center: Vector3, spread: Vector2) -> void:
	var fixture := _root.get_node("LedFixture") as Node3D
	# As drawn, the housing hangs a little below the panel that was simulated
	fixture.position = center - Vector3(0.0, 0.03, 0.0)
	for n in fixture.get_children():
		if n.has_meta("copy"):
			n.free()
	var count := maxi(1, roundi(spread.x / LAMP_M))
	var apart := 0.0 if count == 1 else (spread.x - ROW_LAMP_M) / (count - 1)
	var back := -center.z + 0.005
	for path: String in ["Housing", "EmitterPanel", "BracketLeft", "BracketRight"]:
		var part := fixture.get_node(path) as MeshInstance3D
		if path.begins_with("Bracket"):
			part.position.z = back
			# One rail to the wall for each lamp of a row
			part.visible = count == 1
			continue
		part.scale.x = 1.0 if count == 1 else ROW_LAMP_M / LAMP_M
		part.position.x = -0.5 * apart * (count - 1)
		for k in range(1, count):
			var copy := part.duplicate() as MeshInstance3D
			copy.set_meta("copy", true)
			copy.position.x += k * apart
			fixture.add_child(copy)
	var spot := fixture.get_node("ReefSpotLight") as SpotLight3D
	spot.spot_range = 1.4 * maxf(1.0, 0.8 * wider())
	spot.spot_angle = 58.0 if count == 1 else 68.0

## A bright blue sheet behind the back pane, as many show tanks have.
func _fit_backdrop(bright: bool) -> void:
	if _backdrop == null:
		_backdrop = MeshInstance3D.new()
		_backdrop.name = "Backdrop"
		_backdrop.mesh = QuadMesh.new()
		var mat := Shaders.material("backdrop")
		_backdrop.material_override = mat
		_backdrop.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_root.add_child(_backdrop)
	_backdrop.visible = bright
	(_backdrop.mesh as QuadMesh).size = Vector2(size.x, size.y)
	_backdrop.position = Vector3(0.5 * size.x, 0.5 * size.y, -0.004)
