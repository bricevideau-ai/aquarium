class_name ReefLight
extends RefCounted
## The lamps over the tank, the light in the room, and the haze of the water.

## Light of the night against that of midday: more than the moon gives, so that the reef can be seen
const NIGHT: float = 0.14
## How much brighter than the night it is when polyps are all in, or all out
const DAYBREAK: float = 0.4
# Lamps as set in main.tscn
const SPOT_COLOR := Color(0.76, 0.92, 1.0)
const AMBIENT_COLOR := Color(0.62, 0.76, 0.90)
const AMBIENT_ENERGY: float = 0.26
const FILL_ENERGY: float = 0.11
const DAY_TINT := Color(0.88, 0.95, 1.0)
const SUN_ENERGY: float = 1.05
const SPOT_ENERGY: float = 0.78
const MOON_TINT := Color(0.24, 0.44, 0.85)
## Colour of the UV lamp, and of the room in its light
const VIOLET := Color(0.17, 0.05, 1.0)
const VIOLET_AMBIENT := Color(0.25, 0.22, 1.0)
const VIOLET_AMBIENT_ENERGY: float = 0.02
## The UV lamp at its most by day, against the other colours, and how much that is (µmol/s). It is drawn some 15 times as
## strong as it is, or its glow would be lost in the light of the day.
const UV_DAY: float = 0.35
const UV_DAY_UMOL_S: float = 40.0
## How bright the panel of the lamp itself is
const PANEL_NIGHT: float = 0.5
const PANEL_DAY: float = 1.4
const PANEL_DEEPER: float = 2.0
## How far shadows reach at first, in what steps that changes, and how far haze does in the usual tank (m)
const SHADOWS_M: float = 1.6
const SHADOW_STEP_M: float = 0.1
const HAZE_M: float = 2.5
## The lamp is a panel, so its shadows have soft edges. They are blurred by a set amount: shadows that
## follow the size of the lamp (light_angular_distance) are grainy and cost a tenth of the speed.
## Blur of a map that reaches 1 m.
const SUN_SOFT_M: float = 2.56
## For the shadows that the lamp throws sideways, far away on the glass
const SPOT_BLUR: float = 10.0
## What red, green and blue see of each band (violet, royal blue, cyan, green-yellow, red), roughly
## as a camera does. Only changes against the usual lamp count, so that one looks as it always did.
const BAND_SEEN: Array[Vector3] = [
	Vector3(0.10, 0.02, 0.65), Vector3(0.08, 0.10, 1.00), Vector3(0.10, 0.55, 0.50),
	Vector3(0.45, 1.00, 0.05), Vector3(0.90, 0.12, 0.01)]
## How well each band makes proteins and chlorophyll glow; they are excited at 405-488 nm.
const BAND_EXCITES: Array[float] = [1.0, 1.0, 0.5, 0.0, 0.0]
## How much of a change of colour is seen: eyes and cameras get used to part of it.
const COLOUR_KEPT: float = 0.6
## How bright red, green and blue look.
const SEEN_BRIGHT := Vector3(0.21, 0.72, 0.07)
const FLUOR_DAY: float = 0.12
const FLUOR_UV: float = 6.0
var _sun: DirectionalLight3D
var _spot: SpotLight3D
var _fill: Light3D
var _panel: StandardMaterial3D
var _fill_color: Color
var _usual_flux: PackedFloat32Array
var _usual_moon: PackedFloat32Array
var _env: Environment
# Softness of the sun's shadows (see SUN_SOFT_M)
var _soft := SUN_SOFT_M
## A camera set for stronger lamps than usual; 1 for the usual tank.
var _exposure := 1.0

func _init(sun: DirectionalLight3D, spot: SpotLight3D, fill: Light3D, panel: StandardMaterial3D, env: Environment,
		usual_flux: PackedFloat32Array, usual_moon: PackedFloat32Array) -> void:
	_sun = sun
	_spot = spot
	_fill = fill
	_panel = panel
	_env = env
	_usual_flux = usual_flux
	_usual_moon = usual_moon
	_fill_color = _fill.light_color
	_sun.global_transform.basis = Basis.looking_at(Vector3(0.18, -1.0, -0.28).normalized(), Vector3(0, 0, -1))
	_sun.light_color = Color(0.86, 0.93, 1.0)
	# One shadow map, which draws everything once (see `follow`)
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	_sun.directional_shadow_max_distance = SHADOWS_M
	_sun.shadow_normal_bias = 0.6
	_sun.shadow_bias = 0.02
	_sun.shadow_blur = SUN_SOFT_M / SHADOWS_M
	_spot.shadow_enabled = true
	_spot.shadow_bias = 0.005
	_spot.shadow_normal_bias = 0.5
	_spot.shadow_blur = SPOT_BLUR
	_env.tonemap_mode = Environment.TONE_MAPPER_AGX
	_env.tonemap_exposure = 1.0
	# HollowShade does it for less
	_env.ssao_enabled = false
	_env.volumetric_fog_enabled = true
	_env.volumetric_fog_density = 0.0
	_env.volumetric_fog_albedo = Color(0.70, 0.88, 1.0)
	_env.volumetric_fog_length = HAZE_M
	_env.volumetric_fog_detail_spread = 1.5
	_env.volumetric_fog_gi_inject = 0.0

## For what opens or closes with the day: 0 at night, 1 long before midday; `lm` as in `shine`
static func day(lm: float) -> float:
	return clampf((lm - NIGHT) / DAYBREAK, 0.0, 1.0)

## Let haze reach across a tank `wider` than the usual one.
func reach(wider: float) -> void:
	_soft = SUN_SOFT_M * maxf(wider, 1.0)
	_sun.shadow_blur = _soft / _sun.directional_shadow_max_distance
	_env.volumetric_fog_length = HAZE_M * maxf(0.75 * wider, 1.0)

## Keep the shadow map on the tank, as seen `from` there, or the millimetre detail of rocks gets blocky shadows.
func follow(from: Vector3) -> void:
	var to := TankFrame.size - from
	var far := Vector3(maxf(absf(from.x), absf(to.x)), maxf(absf(from.y), absf(to.y)), maxf(absf(from.z), absf(to.z))).length()
	# In steps, so that the shadows do not crawl as the camera moves
	far = ceilf(far / SHADOW_STEP_M) * SHADOW_STEP_M
	if is_equal_approx(far, _sun.directional_shadow_max_distance):
		return
	_sun.directional_shadow_max_distance = far
	# It is counted in texels of the map
	_sun.shadow_blur = _soft / far

## Set the camera for a tank with lamps of its own: they may look twice as bright as the usual ones.
func expose_for(spectrum: PackedFloat32Array) -> void:
	_exposure = minf(1.0, 2.0 / maxf(_tint(spectrum, _usual_flux).dot(SEEN_BRIGHT), 1e-3))

## Haze of the usual tank (1/m).
const HAZE: float = 0.35

## Water that dims and scatters the light; SectionCut keeps it as large as the tank.
static func make_haze() -> FogVolume:
	var fog := FogVolume.new()
	fog.shape = RenderingServer.FOG_VOLUME_SHAPE_BOX
	var fmat := FogMaterial.new()
	# Clear reef water: ~12% loss over the 40 cm tank depth, scattering tinted blue-green
	fmat.density = HAZE
	fmat.albedo = Color(0.55, 0.80, 0.95)
	fmat.height_falloff = 0.0
	fmat.edge_fade = 0.02
	fog.material = fmat
	return fog

## `lm`: light relative to midday. `day` and `moon`: light of the lamp by day (µmol/s) and at night (percent), each with
## its `flux` per band, violet to red, and its `uv`.
## As on a real lamp, each colour goes straight from what it is at night to what it is by day.
func shine(lm: float, day_light: Dictionary, moon: Dictionary) -> void:
	var dawn := clampf((lm - NIGHT) / (1.0 - NIGHT), 0.0, 1.0)
	var day_tint := _exposure * _tint(day_light["flux"], _usual_flux)
	var moon_tint := _tint(moon["flux"], _usual_moon)
	var day_uv: float = day_light["uv"] / UV_DAY_UMOL_S
	var moon_uv: float = moon["uv"] / 100.0
	var uv_day := _linear(VIOLET) * UV_DAY * day_uv
	var uv_night := _linear(VIOLET) * NIGHT * moon_uv
	var sun_night := _linear(MOON_TINT) * moon_tint * SUN_ENERGY * NIGHT
	var spot_night := _linear(SPOT_COLOR) * moon_tint * SPOT_ENERGY * NIGHT
	var sun_day := _linear(DAY_TINT) * day_tint * SUN_ENERGY
	var spot_day := _linear(SPOT_COLOR) * day_tint * SPOT_ENERGY
	var sun := (sun_night + uv_night * SUN_ENERGY).lerp(sun_day + uv_day * SUN_ENERGY, dawn)
	var spot := (spot_night + uv_night * SPOT_ENERGY).lerp(spot_day + uv_day * SPOT_ENERGY, dawn)
	_set_lamp(_sun, sun)
	_set_lamp(_spot, spot)
	var around := _linear(AMBIENT_COLOR) * AMBIENT_ENERGY * moon_tint.lerp(day_tint, dawn) \
		+ _linear(VIOLET_AMBIENT) * VIOLET_AMBIENT_ENERGY * lerpf(moon_uv, day_uv, dawn)
	_env.ambient_light_energy = _brightest(around)
	_env.ambient_light_color = _color(around / maxf(_brightest(around), 1e-6))
	_set_lamp(_fill, _linear(_fill_color) * FILL_ENERGY * moon_tint.lerp(day_tint, dawn))
	# Glows that stand for light guided to a surface follow both lamps, in each colour
	var midday := _linear(DAY_TINT) * SUN_ENERGY + _linear(SPOT_COLOR) * SPOT_ENERGY
	RenderingServer.global_shader_parameter_set("lamp_light", (sun + spot) / midday)
	# What excites the glow: little of the other colours, much of the UV lamp
	var night_usual := (_brightest(_linear(MOON_TINT)) * SUN_ENERGY + _brightest(_linear(SPOT_COLOR)) * SPOT_ENERGY) * NIGHT
	var excites_night := FLUOR_DAY * _excitation(moon["flux"], _usual_moon) * night_usual \
		+ FLUOR_UV * _brightest(uv_night) * (SUN_ENERGY + SPOT_ENERGY)
	var excites_day := FLUOR_DAY * _excitation(day_light["flux"], _usual_flux) / maxf(_brightest(day_tint), 1e-3) \
		* (_brightest(sun_day) + _brightest(spot_day)) + FLUOR_UV * _brightest(uv_day) * (SUN_ENERGY + SPOT_ENERGY)
	# Shaders multiply it by the brightest colour of the light
	RenderingServer.global_shader_parameter_set("fluor_excitation",
		lerpf(excites_night, excites_day, dawn) / maxf(_brightest(sun) + _brightest(spot), 1e-6))
	if _panel != null:
		# The lamp looks as the light that it gives, in a deeper colour, as the camera makes bright things pale
		var shines := (sun + spot) / maxf(_brightest(sun + spot), 1e-6)
		_panel.emission = _color(Vector3(pow(shines.x, PANEL_DEEPER), pow(shines.y, PANEL_DEEPER), pow(shines.z, PANEL_DEEPER)))
		_panel.emission_energy_multiplier = lerpf(PANEL_NIGHT, PANEL_DAY, dawn) if _brightest(shines) > 0.0 else 0.0

## Colour of a light with this `spectrum` against one with that which is `usual`, linear.
func _tint(spectrum: PackedFloat32Array, usual_spectrum: PackedFloat32Array) -> Vector3:
	var now := Vector3.ZERO
	var usual := Vector3.ZERO
	for b in BAND_SEEN.size():
		usual += BAND_SEEN[b] * usual_spectrum[b]
		now += BAND_SEEN[b] * spectrum[b]
	var raw := now / usual
	var bright := raw.dot(SEEN_BRIGHT)
	if bright <= 0.0:
		return raw
	var kept := Vector3.ZERO
	for c in 3:
		kept[c] = pow(raw[c] / bright, COLOUR_KEPT)
	return kept * bright / kept.dot(SEEN_BRIGHT)

func _excitation(spectrum: PackedFloat32Array, usual_spectrum: PackedFloat32Array) -> float:
	var now := 0.0
	var usual := 0.0
	for b in BAND_EXCITES.size():
		usual += BAND_EXCITES[b] * usual_spectrum[b]
		now += BAND_EXCITES[b] * spectrum[b]
	return now / usual

## Give a lamp the linear colour and strength `light`.
static func _set_lamp(lamp: Light3D, light: Vector3) -> void:
	var most := _brightest(light)
	lamp.light_energy = most
	if most > 0.0:
		lamp.light_color = _color(light / most)

static func _tinted(c: Color, tint: Vector3) -> Color:
	return _color(_linear(c) * tint)

static func _brightest(v: Vector3) -> float:
	return maxf(v.x, maxf(v.y, v.z))

static func _color(v: Vector3) -> Color:
	return Color(v.x, v.y, v.z).linear_to_srgb()

static func _linear(c: Color) -> Vector3:
	var l := c.srgb_to_linear()
	return Vector3(l.r, l.g, l.b)
