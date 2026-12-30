extends Gallery
## Close-up gallery of the anemone, the giant clam and the feather duster, for judging their bodies without
## building a tank: the colour forms of one species side by side. Run the scene directly; user args, besides those
## in gallery.gd:
##   --species <0..2>     anemone, clam, feather duster
##   --one <0..4>         close to one form
##   --height <deg>, --angle <deg>   where the camera is
##   --near <0.3..1>      move it closer
##   --out <0..1>         how far they are out
##   --crown <0..1>       how much of its crown a worm has
##   --algae <0..1>       0 = bleached
##   --current <m/s>
##   --blue               lamps that make them glow

const SIZES: Array[float] = [0.12, 0.08, 0.08]

var _clock := 0.0
var _mats: Array[ShaderMaterial] = []

func _ready() -> void:
	var species := int(number("--species", 0))
	var one := int(number("--one", -1))
	var size := SIZES[species]
	build_stage(1.6, ROCK, Color(0.55, 0.65, 0.75), 0.8)
	if has("--blue"):
		env.ambient_light_color = Color(0.20, 0.30, 0.95)
		env.ambient_light_energy = 0.15
		sun.light_energy = 1.0
		sun.light_color = Color(0.15, 0.22, 1.0)
		RenderingServer.global_shader_parameter_set("fluor_excitation", 1.0)
	RenderingServer.global_shader_parameter_set("water_motion_on", 0.0)
	var count: int = SettledView.LOOKS[species]["forms"].size()
	var apart := 1.35 * size
	var current := number("--current", 0.04)
	for k in count:
		var mat := SettledView.material(species, k)
		mat.set_shader_parameter("drift", Vector3(current, 0.0, 0.3 * current))
		_mats.append(mat)
		var body := SettledView.nodes(species, mat)
		for node in body:
			add_child(node)
		var at := Vector3((k - 0.5 * (count - 1)) * apart, 0.0, 0.0)
		var turn := Basis(Vector3.UP, 0.7 * k - 0.4).scaled(Vector3.ONE * size)
		SettledView.dress(body, {"at": Transform3D(turn, at), "species": species, "random": fposmod(0.37 * k + 0.2, 1.0),
			"crown": number("--crown", 1.0), "algae": number("--algae", 1.0)}, number("--out", 1.0))
	var target := Vector3(0, (0.7 if species == 2 else 0.2) * size, 0)
	var away := (1.25 * apart * count) if one < 0 else 3.4 * size
	if one >= 0:
		target.x = (one - 0.5 * (count - 1)) * apart
	aim(target, away * number("--near", 1.0), number("--height", 45.0), number("--angle", 0.0))

func _move(dt: float) -> void:
	_clock += dt
	for mat in _mats:
		mat.set_shader_parameter("sway_clock", _clock)
