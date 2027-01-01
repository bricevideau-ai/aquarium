class_name SnailLook
## How shell and skin of each snail species look (index into `SnailSpecies::SHELLED`), for the tank and
## the gallery.

const SHELL := [
	{"nacreous_interior": true},
	{"nacreous_interior": false},
	{"nacreous_interior": true, "apex_wear": 0.0, "fouling_strength": 0.15, "gloss": 1.0, "growth_lines_per_unit": 110.0, "rear": Vector2(-0.0056, 0.014), "ribbed": 5},
	{"nacreous_interior": false, "apex_wear": 0.35, "fouling_strength": 0.35, "gloss": 0.6, "white_lip": 0.9},
	{"nacreous_interior": false, "apex_wear": 0.2, "fouling_strength": 0.05, "gloss": 0.9},
	{"nacreous_interior": false, "apex_wear": 0.8, "fouling_strength": 1.0, "least_fouling": 0.6, "gloss": 0.0},
	{"nacreous_interior": true, "apex_wear": 0.15, "fouling_strength": 0.2, "gloss": 0.7},
	{"nacreous_interior": true, "apex_wear": 0.6, "fouling_strength": 0.9, "least_fouling": 0.15},
	{"nacreous_interior": true, "apex_wear": 0.5, "fouling_strength": 0.45, "gloss": 0.35},
	{"nacreous_interior": true, "apex_wear": 0.5, "fouling_strength": 0.9, "least_fouling": 0.25},
]
const BODY := [
	{"rings_on_head": 1.0, "blotches": 0.5, "blotch_color": Color(0.10, 0.07, 0.10), "speckle_amount": 0.35, "pedal_waves": 1.0},
	{"blotches": 0.75, "blotch_color": Color(0.25, 0.14, 0.12), "speckle_color": Color(0.95, 0.85, 0.80), "speckle_amount": 0.9},
	{"colour_spread": 1.0, "pedal_waves": 1.0, "draws_in": 1.0, "feelers": 1.0, "papillae": 1.0},
	{"blotches": 0.55, "blotch_color": Color(0.20, 0.15, 0.12), "speckle_color": Color(1.0, 0.98, 0.9), "speckle_amount": 1.0},
	{"blotches": 0.30, "blotch_color": Color(0.45, 0.42, 0.38), "speckle_color": Color(0.20, 0.19, 0.18), "speckle_amount": 1.0},
	{},
	{"blotches": 0.35, "blotch_color": Color(0.22, 0.16, 0.10), "speckle_amount": 0.3},
	{"fine_lines": 1.0, "speckle_amount": 0.2, "pedal_waves": 1.0},
	{"rings_on_head": 0.6, "blotches": 0.6, "blotch_color": Color(0.05, 0.05, 0.03), "speckle_amount": 0.5, "pedal_waves": 1.0},
	{"fine_lines": 1.0, "speckle_amount": 0.2, "pedal_waves": 1.0},
]
const HERMIT_CRAB := 5

static func body_shader(species: int) -> Shader:
	return load("res://shaders/hermit_crab.gdshader" if species == HERMIT_CRAB else "res://shaders/snail_body.gdshader")

static func dress(species: int, shell: ShaderMaterial, body: ShaderMaterial) -> void:
	for key: String in SHELL[species]:
		shell.set_shader_parameter(key, SHELL[species][key])
	for key: String in BODY[species]:
		body.set_shader_parameter(key, BODY[species][key])
	body.set_shader_parameter("half_length", ReefController.snail_half_length(species))
	body.set_shader_parameter("head_ahead", ReefController.snail_head_ahead(species) / ReefController.snail_half_length(species))
	body.set_shader_parameter("mouth", ReefController.snail_mouth(species))
