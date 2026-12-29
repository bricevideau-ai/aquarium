extends Gallery
## Close-up gallery of the leather corals, for judging them without building a tank: a row for each
## species (Sarcophyton, Lobophytum, both Sinularia) with its strains and sizes. Run the scene directly;
## user args,
## besides those in gallery.gd:
##   --view <0..4>        0 = all, 1..4 = one species
##   --one <0..3>         close to one strain of the species in view
##   --height <deg>       lift the camera
##   --ease <0..1>        how far they are open

# Number in reef_core's list of mat corals, shader, strains, and the width of each (m)
const SPECIES: Array = [
	[6, "sarcophyton", LeatherLook.SARCOPHYTON, [0.075, 0.110, 0.055, 0.150]],
	[7, "lobophytum", LeatherLook.LOBOPHYTUM, [0.075, 0.100, 0.060, 0.120]],
	[8, "sinularia", LeatherLook.SINULARIA, [0.075, 0.100, 0.055, 0.110]],
	[9, "tree_sinularia", LeatherLook.TREE_SINULARIA, [0.090, 0.110, 0.055, 0.130]],
]
const APART := 0.170
const DEEP := 0.200

func _ready() -> void:
	var view := int(number("--view", 0))
	var one := int(number("--one", -1))
	var height := number("--height", 24.0)
	var ease_by := number("--ease", 1.0)
	build_stage(1.2, ROCK, Color(0.70, 0.72, 0.75))

	for row in SPECIES.size():
		if view > 0 and row != view - 1:
			continue
		var mat := ShaderMaterial.new()
		mat.shader = load("res://shaders/%s.gdshader" % SPECIES[row][1])
		for k in SPECIES[row][2].size():
			var at := _place(row, k)
			var wide: float = SPECIES[row][3][k]
			var d: Dictionary = ReefController.build_leather_sample(SPECIES[row][0], at, wide, 11 + 7 * k + 31 * row)
			var skin := MeshInstance3D.new()
			skin.mesh = d["mesh"]
			var polyps := MultiMeshInstance3D.new()
			polyps.multimesh = d["polyps"]
			for node: GeometryInstance3D in [skin, polyps]:
				node.material_override = mat
				node.custom_aabb = AABB(at - Vector3.ONE * 0.16, Vector3.ONE * 0.32)
				add_child(node)
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("stem", d["stem"])
				node.set_instance_shader_parameter("ease", ease_by)
				LeatherLook.dress(node, SPECIES[row][2][k], 0.5 * wide)

	var target := Vector3(0, 0.03, 0)
	var away := 1.7
	if view > 0:
		target += Vector3(0, 0, _place(view - 1, 0).z)
		away = 0.75
		if one >= 0:
			target = _place(view - 1, one) + Vector3(0, 0.035, 0)
			away = 2.6 * SPECIES[view - 1][3][one]
	aim(target, away, height)

func _place(row: int, k: int) -> Vector3:
	return Vector3((k - 1.5) * APART, 0, (row - 1.5) * DEEP)
