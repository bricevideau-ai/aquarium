extends Gallery
## Close-up gallery of the corals on tubes, for judging their polyps without building a tank: the
## colour forms of one species side by side, behind each a polyp that divides. Run the scene directly;
## user args,
## besides those in gallery.gd:
##   --species <3..14>     Caulastrea, torch, hammer, frogspawn, Goniopora, Lobophyllia, from 13 wall hammer, Favites
##   --one <0..5>         close to one form
##   --height <deg>       lift the camera
##   --near <0.3..1>      move it closer
##   --light <0.14..1>    night to day: how far they are out
##   --plump <0..1>       how well they feel
##   --current <m/s>      still water has none
##   --dead               dead ones, two sizes of each
##   --blue               lamps that make them glow

# Domes of Goniopora and Favites: between two of them, and the radii in the front and the back row (m)
const DOME_APART := 0.17
const DOME_RADII: Array[float] = [0.038, 0.022]

func _ready() -> void:
	var species := int(number("--species", 3))
	var one := int(number("--one", -1))
	var height := number("--height", 55.0)
	var near := number("--near", 1.0)
	var lit := number("--light", 1.0)
	var plump := number("--plump", 1.0)
	var current := number("--current", 0.05)
	build_stage(1.6, ROCK, Color(0.55, 0.65, 0.75), 0.8)
	if has("--blue"):
		env.ambient_light_color = Color(0.20, 0.30, 0.95)
		env.ambient_light_energy = 0.15
		sun.light_energy = 1.0
		sun.light_color = Color(0.15, 0.22, 1.0)
		RenderingServer.global_shader_parameter_set("fluor_excitation", 1.0)

	var kind: Dictionary = StonyCoralView.LOOKS[species]
	if has("--dead"):
		_dead(species, one, height, near)
		return
	if kind.has("flowers"):
		_domes(species, one, height, near, lit, plump)
		return
	LargePolypLook.learn(species)
	var full: float = kind["full"] * 0.001
	var short: bool = kind["large"] != 1
	var apart := 4.0 * full if short else 7.0 * full
	var tall := 0.05
	var count: int = kind["forms"].size()
	for k in count:
		var mat := LargePolypLook.material(kind, k)
		mat.set_shader_parameter("drift", Vector3(current, 0.0, 0.3 * current))
		for row in 2:
			var at := Vector3((k - 0.5 * (count - 1)) * apart, tall, (0.5 - row) * apart)
			var random := fposmod(0.37 * k + 0.61 * row + 0.2, 1.0)
			var turn := Basis(Vector3.UP, 0.6 * k + 0.5).scaled(Vector3.ONE * 0.001)
			var seat := Vector4(random, 0.0 if row == 0 else kind["full"] * (0.5 + 0.25 * (k % 4)), kind["full"] * (1.0 if row == 0 else 0.9), 1.0)
			var nodes := LargePolypLook.nodes(species, kind, mat, Transform3D(turn, at), seat)
			for node in nodes:
				add_child(node)
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("tube", Vector4(0.0, 0.0, 0.9 * seat.z, seat.y))
			LargePolypLook.open(nodes, kind, plump, lit)
			var tube := MeshInstance3D.new()
			var rod := CylinderMesh.new()
			rod.top_radius = full * 0.98
			rod.bottom_radius = full * 0.7
			rod.height = tall
			tube.mesh = rod
			tube.position = at - Vector3(0, 0.5 * tall + 0.4 * full, 0)
			tube.material_override = ground.material_override
			add_child(tube)

	var target := Vector3(0, tall, 0)
	var away := 9.0 * apart
	if one >= 0:
		target = Vector3((one - 0.5 * (count - 1)) * apart, tall, 0.0 if short else 0.5 * apart)
		away = 5.0 * apart if short else 3.6 * apart
	aim(target, away * near, height)

## Goniopora and Favites: a dome of each colour form, those behind smaller ones.
func _domes(species: int, one: int, height: float, near: float, lit: float, plump: float) -> void:
	var kind: Dictionary = StonyCoralView.LOOKS[species]
	var look: Variant = StonyCoralView.dome_look(kind)
	var count: int = kind["forms"].size()
	for k in count:
		var mat: ShaderMaterial = look.material(kind, k)
		for row in 2:
			var at := Vector3((k - 0.5 * (count - 1)) * DOME_APART, 0.0, DOME_APART * (0.5 - row))
			var d := ReefController.build_dome_sample(species, DOME_RADII[row], 10 * k + row)
			CoralKit.learn(d)
			CoralKit.open(d)
			for node: GeometryInstance3D in look.nodes(d, mat):
				add_child(node)
				node.position = at
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("ease", look.open(plump, lit))
	RenderingServer.global_shader_parameter_set("water_motion_on", 0.0)
	var target := Vector3(0, 0.03, 0) if one < 0 else Vector3((one - 0.5 * (count - 1)) * DOME_APART, 0.035, 0.5 * DOME_APART)
	aim(target, (1.35 if one < 0 else 0.42) * near, height)

## Two dead colonies, a small one in front.
func _dead(species: int, one: int, height: float, near: float) -> void:
	for k in 2:
		var size: float = [0.05, 0.10][k]
		var at := Vector3((k - 0.5) * 0.2, 0.0, 0.0)
		var began := Time.get_ticks_msec()
		var d: Dictionary = ReefController.build_stony_sample(species, size, 3 + k, 1.0)
		CoralKit.learn(d)
		CoralKit.open(d)
		var mat := Shaders.material("coral")
		mat.set_shader_parameter("alive", false)
		mat.set_shader_parameter("anchor", at)
		mat.set_shader_parameter("bare", StonyCoralView.LOOKS[species].has("large"))
		var skin := MeshInstance3D.new()
		skin.mesh = d["mesh"]
		skin.material_override = mat
		skin.position = at - d["anchor"]
		add_child(skin)
		print("Triangles: %d, made in %d ms" % [skin.mesh.surface_get_array_index_len(0) / 3, Time.get_ticks_msec() - began])
	var target := Vector3(0.0, 0.03, 0.0) if one < 0 else Vector3((one - 0.5) * 0.2, [0.025, 0.05][one], 0.0)
	aim(target, (0.75 if one < 0 else [0.2, 0.36][one]) * near, height)
