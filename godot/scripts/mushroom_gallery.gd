extends Gallery
## Close-up gallery of the mushroom corals, for judging them without building a tank: a row for
## each species (Discosoma, Rhodactis, Ricordea) with its strains, four abreast. Run the scene directly;
## user args,
## besides those in gallery.gd:
##   --view <0..3>        0 = all, 1..3 = one species
##   --one <0..8>         close to one strain of the species in view
##   --height <deg>       lift the camera
##   --ease <0..1>        how far they are open

# Number in reef_core's list of mat corals, shader, strains, and the width of each (m)
const SPECIES: Array = [
	[3, "discosoma", MushroomLook.DISCOSOMA, [0.046, 0.040, 0.046, 0.050, 0.048, 0.030, 0.046, 0.050]],
	[4, "rhodactis", MushroomLook.RHODACTIS, [0.064, 0.056, 0.058, 0.064, 0.036, 0.060, 0.050, 0.058, 0.060]],
	[5, "ricordea", MushroomLook.RICORDEA, [0.048, 0.040, 0.054, 0.032, 0.046, 0.052, 0.036, 0.050]],
]
const APART := 0.068
const DEEP := 0.072

func _ready() -> void:
	var view := int(number("--view", 0))
	var one := int(number("--one", -1))
	var height := number("--height", 42.0)
	var ease_by := number("--ease", 1.0)
	build_stage(1.2, ROCK, Color(0.55, 0.65, 0.75))

	for row in SPECIES.size():
		if view > 0 and row != view - 1:
			continue
		var mat := ShaderMaterial.new()
		mat.shader = load("res://shaders/%s.gdshader" % SPECIES[row][1])
		for k in SPECIES[row][2].size():
			var at := _place(row, k)
			var d: Dictionary = ReefController.build_mushroom_sample(
					SPECIES[row][0], at, SPECIES[row][3][k], 2 if k == 2 and row > 0 else 1, 11 + 7 * k + 31 * row)
			var skin := MeshInstance3D.new()
			skin.mesh = d["mesh"]
			var stubs := MultiMeshInstance3D.new()
			stubs.multimesh = d["polyps"]
			for node: GeometryInstance3D in [skin, stubs]:
				node.material_override = mat
				node.custom_aabb = AABB(at - Vector3.ONE * 0.06, Vector3.ONE * 0.12)
				add_child(node)
				node.set_instance_shader_parameter("anchor", at)
				node.set_instance_shader_parameter("stem", d["stem"])
				node.set_instance_shader_parameter("ease", ease_by)
				MushroomLook.dress(node, SPECIES[row][2][k], d["disc"])

	var target := Vector3(0, 0.005, 0)
	var away := 0.95
	if view > 0:
		target += Vector3(0, 0, _place(view - 1, 0).z + 0.5 * DEEP)
		away = 0.44
		if one >= 0:
			target = _place(view - 1, one) + Vector3(0, 0.008, 0)
			away = 0.13
	aim(target, away, height)

func _place(row: int, k: int) -> Vector3:
	return Vector3((k % 4 - 1.5) * APART, 0, (2 * row + k / 4 - 2.5) * DEEP)
