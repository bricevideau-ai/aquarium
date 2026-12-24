class_name SnailLook
## How shell and skin of each snail species look (index into `SnailSpecies::ALL`), for the tank and
## the gallery.

## Command line arguments of the viewer that stock them.
const ARGS: Array[String] = ["--trochus", "--cerith", "--stomatella", "--columbella", "--nassarius"]
## Name and hint in the panel, from *Stomatella* on.
const FIELDS := [
	["Stomatella", "Flat trochid snails with a small ear-shaped shell. They hide under the rock by day,\ngraze rock and glass at night, and spawn around the full moon."],
	["Dove", "Dove snails (Columbella): small grazers of rock and glass. They glue clear egg capsules\nto both and multiply fast."],
	["Nassarius", "Scavengers that lie buried with only the siphon out of the sand,\nand come out when they smell food."],
]

const SHELL := [
	{"nacreous_interior": true},
	{"nacreous_interior": false},
	{"nacreous_interior": true, "apex_wear": 0.0, "fouling_strength": 0.15, "gloss": 1.0, "growth_lines_per_unit": 110.0},
	{"nacreous_interior": false, "apex_wear": 0.35, "fouling_strength": 0.35, "gloss": 0.6, "white_lip": 0.9},
	{"nacreous_interior": false, "apex_wear": 0.2, "fouling_strength": 0.05, "gloss": 0.9},
]
const BODY := [
	{"rings_on_head": 1.0, "blotches": 0.5, "blotch_color": Color(0.10, 0.07, 0.10), "speckle_amount": 0.35},
	{"blotches": 0.75, "blotch_color": Color(0.25, 0.14, 0.12), "speckle_color": Color(0.95, 0.85, 0.80), "speckle_amount": 0.9},
	{"colour_spread": 1.0},
	{"blotches": 0.55, "blotch_color": Color(0.20, 0.15, 0.12), "speckle_color": Color(1.0, 0.98, 0.9), "speckle_amount": 1.0},
	{"blotches": 0.30, "blotch_color": Color(0.45, 0.42, 0.38), "speckle_color": Color(0.20, 0.19, 0.18), "speckle_amount": 1.0},
]

static func dress(species: int, shell: ShaderMaterial, body: ShaderMaterial) -> void:
	for key: String in SHELL[species]:
		shell.set_shader_parameter(key, SHELL[species][key])
	for key: String in BODY[species]:
		body.set_shader_parameter(key, BODY[species][key])
	body.set_shader_parameter("half_length", ReefController.snail_half_length(species))
