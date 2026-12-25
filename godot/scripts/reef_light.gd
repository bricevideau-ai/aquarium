class_name ReefLight
extends RefCounted
## The lamps over the tank, the light in the room, and the haze of the water.

const NIGHT: float = 0.14
# Lamps as set in main.tscn
const SPOT_COLOR := Color(0.76, 0.92, 1.0)
const AMBIENT_COLOR := Color(0.62, 0.76, 0.90)
const AMBIENT_ENERGY: float = 0.26
const FILL_ENERGY: float = 0.11
const DAY_TINT := Color(0.88, 0.95, 1.0)
const SUN_ENERGY: float = 1.05
const SPOT_ENERGY: float = 0.78
var _sun: DirectionalLight3D
var _spot: SpotLight3D
var _fill: Light3D
var _panel: StandardMaterial3D
var _env: Environment

func _init(sun: DirectionalLight3D, spot: SpotLight3D, fill: Light3D, panel: StandardMaterial3D, env: Environment) -> void:
	_sun = sun
	_spot = spot
	_fill = fill
	_panel = panel
	_env = env
	_sun.global_transform.basis = Basis.looking_at(Vector3(0.18, -1.0, -0.28).normalized(), Vector3(0, 0, -1))
	_sun.light_color = Color(0.86, 0.93, 1.0)
	# The whole scene is ~1 m across: keep the shadow cascades on it, or millimetre rock
	# detail gets blocky shadow-map facets.
	_sun.directional_shadow_max_distance = 1.6
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	_sun.shadow_normal_bias = 0.6
	_sun.shadow_bias = 0.02
	_sun.shadow_blur = 1.0
	_spot.shadow_enabled = true
	_spot.shadow_bias = 0.005
	_spot.shadow_normal_bias = 0.5
	_env.tonemap_mode = Environment.TONE_MAPPER_AGX
	_env.tonemap_exposure = 1.0
	_env.ssao_radius = 0.02
	_env.ssao_intensity = 2.2
	_env.ssao_detail = 1.0
	_env.volumetric_fog_enabled = true
	_env.volumetric_fog_density = 0.0
	_env.volumetric_fog_albedo = Color(0.70, 0.88, 1.0)
	_env.volumetric_fog_length = 2.5
	_env.volumetric_fog_detail_spread = 1.5
	_env.volumetric_fog_gi_inject = 0.0

## Water that dims and scatters the light up to the height `water_y`.
static func make_haze(water_y: float) -> FogVolume:
	var fog := FogVolume.new()
	fog.shape = RenderingServer.FOG_VOLUME_SHAPE_BOX
	fog.size = Vector3(0.596, water_y, 0.396)
	fog.position = Vector3(0.3, water_y * 0.5, 0.2)
	var fmat := FogMaterial.new()
	# Clear reef water: ~12% loss over the 40 cm tank depth, scattering tinted blue-green
	fmat.density = 0.35
	fmat.albedo = Color(0.55, 0.80, 0.95)
	fmat.height_falloff = 0.0
	fmat.edge_fade = 0.02
	fog.material = fmat
	return fog

## `lm`: light relative to midday; `uv_lamp`: the UV lamp comes on as it gets dark.
func shine(lm: float, uv_lamp: bool) -> void:
	_spot.light_energy = SPOT_ENERGY * lm
	_sun.light_energy = SUN_ENERGY * lm
	# Smooth dusk/night tint transition on overhead LED panel & directional light
	var moon_tint := Color(0.24, 0.44, 0.85)
	_sun.light_color = moon_tint.lerp(DAY_TINT, clampf((lm - NIGHT) / (1.0 - NIGHT), 0.0, 1.0))
	_spot.light_color = SPOT_COLOR
	# As it gets dark the UV lamp comes on: little to see of it, much that makes things glow
	var uv := 0.0
	if uv_lamp:
		uv = 1.0 - smoothstep(NIGHT, 0.35, lm)
	var violet := Color(0.17, 0.05, 1.0)
	_sun.light_color = _sun.light_color.lerp(violet, uv)
	_spot.light_color = _spot.light_color.lerp(violet, uv)
	_env.ambient_light_energy = lerpf(AMBIENT_ENERGY, 0.02, uv)
	_env.ambient_light_color = AMBIENT_COLOR.lerp(Color(0.25, 0.22, 1.0), uv)
	_fill.light_energy = FILL_ENERGY * (1.0 - uv)
	RenderingServer.global_shader_parameter_set("lamp_light", _lamp_light())
	RenderingServer.global_shader_parameter_set("fluor_excitation", lerpf(0.12, 6.0, uv))
	if _panel != null:
		_panel.emission_energy_multiplier = 0.45 + 2.15 * lm

## Light of both lamps relative to midday, for each colour. Surfaces that glow with light guided to
## them (sand against the glass) multiply by it, so they dim and turn blue or violet with the lamps.
func _lamp_light() -> Vector3:
	var now := _linear(_sun.light_color) * _sun.light_energy + _linear(_spot.light_color) * _spot.light_energy
	var midday := _linear(DAY_TINT) * SUN_ENERGY + _linear(SPOT_COLOR) * SPOT_ENERGY
	return now / midday

static func _linear(c: Color) -> Vector3:
	var l := c.srgb_to_linear()
	return Vector3(l.r, l.g, l.b)
