extends Gallery
## Close-up gallery of the seaweeds, for judging their bodies without building a tank. Run the scene directly; user
## args, besides those in gallery.gd:
##   --species <0..6>     Halimeda, grape and blade Caulerpa, Chaetomorpha, Gracilaria, sea lettuce, bubble algae
##   --one <0..4>         close to one body
##   --stage <0..6>       how large they are; without it, small to large
##   --height <deg>, --angle <deg>   where the camera is
##   --near <0.3..1>      move it closer
##   --fed <0..1>         0 = starved

func _ready() -> void:
	var species := int(number("--species", 0))
	var one := int(number("--one", -1))
	var stage := int(number("--stage", -1))
	var full: Vector2 = ReefController.seaweed_full_m(species)
	var size := maxf(full.x, full.y)
	build_stage(20.0 * size, SAND if species == 2 else ROCK, Color(0.55, 0.65, 0.75), 12.0 * size)
	# The camera stands up to a metre away
	env.ssao_radius = 0.1 * size
	RenderingServer.global_shader_parameter_set("water_motion_on", 0.0)
	var mat := SeaweedView.material(species)
	var bubbles := species == 6
	var count := 5
	var apart := (1.0 if bubbles else 0.95) * size
	for k in count:
		var s := stage if stage >= 0 else k + 2
		var x := (k - 0.5 * (count - 1)) * apart
		var z := 0.35 * size * (k % 2)
		var turn := Basis(Vector3.UP, 1.9 * k)
		var buffer := PackedFloat32Array([turn.x.x, turn.y.x, turn.z.x, x, turn.x.y, turn.y.y, turn.z.y, 0.0,
			turn.x.z, turn.y.z, turn.z.z, z, fposmod(0.37 * k, 1.0), number("--fed", 1.0), full.x, 0.0])
		add_child(SeaweedView.crowd(SeaweedView.body(species, k, s), buffer, mat))
	var target := Vector3(0, 0.40 * full.x, 0)
	var away := 1.0 * apart * count
	if one >= 0:
		target.x = (one - 0.5 * (count - 1)) * apart
		target.z = 0.35 * size * (one % 2)
		away = 2.6 * size
	aim(target, away * number("--near", 1.0), number("--height", 22.0), number("--angle", 0.0))
