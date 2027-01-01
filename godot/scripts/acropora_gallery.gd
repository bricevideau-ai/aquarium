extends Gallery
## Close-up gallery of the Acropora, for judging them without building a tank: a row for each species
## (staghorn, tenuis, table, humilis) with its four colour forms at growing sizes. Run the scene directly;
## user args,
## besides those in gallery.gd:
##   --view <0..4>        0 = all, 1..4 = one species
##   --one <0..3>         close to one of the species in view
##   --near <factor>      go closer
##   --height <deg>       lift the camera
##   --bare <0..1>        flesh has left so much of their branches from below; 1: they are dead

# Number in reef_core::coral::StonySpecies, and sizes (m)
const SPECIES: Array = [
	[9, [0.07, 0.10, 0.13, 0.16]],
	[10, [0.05, 0.07, 0.09, 0.11]],
	[11, [0.07, 0.10, 0.13, 0.16]],
	[12, [0.05, 0.065, 0.08, 0.10]],
]
const APART := 0.300
const DEEP := 0.260

func _ready() -> void:
	var view := int(number("--view", 0))
	var one := int(number("--one", -1))
	var height := number("--height", 24.0)
	var near := number("--near", 1.0)
	var bare := number("--bare", 0.0)
	build_stage(2.0, ROCK, Color(0.70, 0.72, 0.75), 1.5)

	for row in SPECIES.size():
		if view > 0 and row != view - 1:
			continue
		for k in 4:
			if one >= 0 and k != one:
				continue
			var d: Dictionary = ReefController.build_stony_sample(SPECIES[row][0], SPECIES[row][1][k], 11 + 7 * k + 31 * row, bare)
			CoralKit.learn(d)
			CoralKit.open(d)
			var kind: Dictionary = StonyCoralView.LOOKS[SPECIES[row][0]]
			var here := Node3D.new()
			here.position = _place(row, k) - d["anchor"]
			add_child(here)
			for polyp: bool in [false, true]:
				var mat := Shaders.material("coral")
				mat.set_shader_parameter("is_polyp", polyp)
				mat.set_shader_parameter("alive", d["alive"])
				mat.set_shader_parameter("anchor", _place(row, k))
				StonyCoralView.paint(mat, kind, kind["forms"][k])
				if not polyp:
					var skin := MeshInstance3D.new()
					skin.mesh = d["mesh"]
					skin.material_override = mat
					here.add_child(skin)
					continue
				for block: Array in d["polyps"]:
					var heads := MultiMeshInstance3D.new()
					heads.multimesh = block[2 if one >= 0 else 1]
					heads.material_override = mat
					heads.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
					here.add_child(heads)

	var target := Vector3(0, 0.03, 0)
	var away := 2.3
	if view > 0:
		target += Vector3(0, 0, _place(view - 1, 0).z)
		away = 1.0
		if one >= 0:
			var size: float = SPECIES[view - 1][1][one]
			target = _place(view - 1, one) + Vector3(0, 0.4 * size, 0)
			away = 4.5 * size
	aim(target, away / near, height)

func _place(row: int, k: int) -> Vector3:
	return Vector3((k - 1.5) * APART, 0, (row - 1.5) * DEEP)
