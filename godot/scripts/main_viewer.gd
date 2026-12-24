extends Node3D
## Interactive Godot 4 Phase 0-2 viewer with PBR limestone/CCA/caustics shaders,
## rippled air-water surface, Starphire rimless glass, 60fps flow particles, and Viridis colorbar.

@onready var controller: ReefController = $ReefController
@onready var orbit_camera: Camera3D = $OrbitCamera
@onready var surface_mesh_instance: MeshInstance3D = $TankRoot/SurfaceMesh
@onready var sand_pebbles_multimesh: MultiMeshInstance3D = $TankRoot/SandPebbles
@onready var trochus_multimesh: MultiMeshInstance3D = $TankRoot/TrochusSnails
@onready var cerith_multimesh: MultiMeshInstance3D = $TankRoot/CerithSnails
@onready var bed_hardware_instance: MeshInstance3D = $TankRoot/BedHardwareMesh
@onready var water_surface_instance: MeshInstance3D = $TankRoot/WaterSurface
@onready var god_rays_a: MeshInstance3D = $TankRoot/GodRaysA
@onready var god_rays_b: MeshInstance3D = $TankRoot/GodRaysB
@onready var sun_light: DirectionalLight3D = $SunLight
@onready var led_emitter_mesh: MeshInstance3D = $TankRoot/LedFixture/EmitterPanel
@onready var reef_spot_light: SpotLight3D = $TankRoot/LedFixture/ReefSpotLight
@onready var particles_multimesh: MultiMeshInstance3D = $TankRoot/FlowParticles
@onready var flow_vectors_instance: MeshInstance3D = $TankRoot/FlowVectors
@onready var streamlines_instance: MeshInstance3D = $TankRoot/Streamlines
@onready var hud_root: CanvasLayer = $HUD
@onready var status_label: Label = $HUD/Panel/VBox/StatusLabel
@onready var telem_label: Label = $HUD/Panel/VBox/TelemLabel
@onready var preset_opt: OptionButton = $HUD/Panel/VBox/Controls/PresetOpt
@onready var overlay_opt: OptionButton = $HUD/Panel/VBox/Controls/OverlayOpt
@onready var bed_opt: OptionButton = $HUD/Panel/VBox/Controls/BedOpt
@onready var flow_slider: HSlider = $HUD/Panel/VBox/Controls/FlowRow/FlowSlider
@onready var flow_val_label: Label = $HUD/Panel/VBox/Controls/FlowRow/FlowVal
@onready var feed_slider: HSlider = $HUD/Panel/VBox/Controls/FeedRow/FeedSlider
@onready var feed_val_label: Label = $HUD/Panel/VBox/Controls/FeedRow/FeedVal
@onready var trochus_spin: SpinBox = $HUD/Panel/VBox/Controls/CrewRow/TrochusSpin
@onready var cerith_spin: SpinBox = $HUD/Panel/VBox/Controls/CrewRow/CerithSpin
@onready var particles_toggle: CheckBox = $HUD/Panel/VBox/Controls/ParticlesToggle
@onready var flow_toggle: CheckBox = $HUD/Panel/VBox/Controls/FlowVecToggle
@onready var streamlines_toggle: CheckBox = $HUD/Panel/VBox/Controls/StreamlinesToggle
@onready var back_glass_toggle: CheckBox = $HUD/Panel/VBox/Controls/BackGlassToggle
@onready var clean_glass_toggle: CheckBox = $HUD/Panel/VBox/Controls/CleanGlassToggle
@onready var speed_opt: OptionButton = $HUD/Panel/VBox/Controls/SpeedRow/SpeedOpt
@onready var hold_midday_toggle: CheckBox = $HUD/Panel/VBox/Controls/HoldMiddayToggle
@onready var legend_panel: PanelContainer = $HUD/LegendPanel
@onready var legend_title: Label = $HUD/LegendPanel/VBox/LegendTitle
@onready var legend_min: Label = $HUD/LegendPanel/VBox/Ticks/MinLbl
@onready var legend_mid: Label = $HUD/LegendPanel/VBox/Ticks/MidLbl
@onready var legend_max: Label = $HUD/LegendPanel/VBox/Ticks/MaxLbl

var _seed: int = 42
# Thin-neck rock cutoffs in mm (simulated neck, drawn neck, full pit depth), as in
# reef_procgen::RockAttachment. Used by the next build.
var _rock_attachment_mm := Vector3(8.0, 1.6, 5.0)
var _rock_neck_spin: SpinBox
var _running_time: bool = true
var _screenshot_path: String = ""
var _frames_until_shot: int = -1
var _init_fast_forward_days: float = 0.0
var _sim_accum_s: float = 0.0
var _sim_since_mesh_refresh_s: float = 0.0
var _current_light_m: float = 1.0
# The simulation runs on a background thread (ReefController). These track what was asked of it.
var _tank_ready: bool = false
var _inflight_sim_s: float = 0.0
var _long_job_label: String = ""
const MAX_STEPS_PER_JOB: int = 24
const CHECKPOINT_PATH := "user://tank.reef"

# Sim seconds per real second matching SpeedOpt indices:
# 0: Pause | 1: 1x Real Time | 2: 1 min/s (60x) | 3: 1 hr/s (3600x) | 4: 1 day/s (86400x)
const SPEED_RATES: Array[float] = [0.0, 1.0, 60.0, 3600.0, 86400.0]
const SPEED_QUANTA: Array[float] = [0.0, 1.0, 5.0, 120.0, 3600.0]

var _reef_shader_mat: ShaderMaterial
var _pebble_shader_mat: ShaderMaterial
## Snails, their shells and their skin, in the order of the simulation's species
var _snail_nodes: Array[MultiMeshInstance3D] = []
var _shell_mats: Array[ShaderMaterial] = []
var _body_mats: Array[ShaderMaterial] = []
## Fields of the snails, in the same order
var _snail_spins: Array[SpinBox] = []
## Species whose number was given on the command line, and whether nori was
var _snails_asked := {}
var _nori_asked := false
var _nori_spin: SpinBox
var _nori_instance: MeshInstance3D
## Eggs of the ceriths and dove snails, food on the sand, and what they were last built for
var _egg_instance: MeshInstance3D
var _egg_masses := PackedInt32Array()
var _morsel_instance: MeshInstance3D
var _morsels := PackedInt32Array()
var _bed_shader_mat: ShaderMaterial
var _water_shader_mat: ShaderMaterial
var _godray_shader_mat: ShaderMaterial
# Live GPU water (LES flow, surface ripples, caustics); null when compute is unavailable.
var _water: WaterMotion
var _snow: GPUParticles3D
var _flow_refine: int = 0
var _water_warmup_s: float = 3.0
# Wave box amplitude at the end walls (mm); 0 = none
var _init_load_path: String = ""
var _wavebox_mm: float = 0.0
const WAVEBOX_DEFAULT_MM: float = 4.0
var _wavebox_toggle: CheckBox
var _day_label: Label
# Cut through the reef: which side is taken away (index in SECTION_SIDES) and how deep (0..1)
const SECTION_SIDES: Array[String] = ["off", "front", "back", "left", "right"]
const TANK_SIZE := Vector3(0.6, 0.4, 0.4)
var _section_opt: OptionButton
var _section_slider: HSlider
var _section_val: Label
var _section_dirty: bool = false
var _section_sand := MeshInstance3D.new()
var _section_rock := MeshInstance3D.new()
var _section_rock_mat: ShaderMaterial
var _reef_shader: Shader
# The Sargassum: one mesh, bent on the GPU by the live water
var _urchin_instance := MultiMeshInstance3D.new()
var _urchin_mat: ShaderMaterial
var _urchin_spin: SpinBox
# --urchins given: applies to a loaded tank as well
var _urchins_asked: bool = false
# Black sea cucumbers: one mesh each, bent along its path by its own material, and their pellets
const MAX_CUCUMBERS: int = 3
var _cucumbers: Array[MeshInstance3D] = []
var _pellet_instance := MultiMeshInstance3D.new()
var _cucumber_spin: SpinBox
# --cucumbers given: applies to a loaded tank as well
var _cucumbers_asked: bool = false
# Lysmata shrimps, their shed shells and their dead: one mesh each, moved by its own bones.
# In the order of reef_core::shrimp::ShrimpSpecies
const SHRIMPS: Array[Dictionary] = [
	{"label": "Cleaner shrimps", "arg": "--cleaner-shrimps",
		"tip": "Lysmata amboinensis, put in 42 mm long. Picks up leftovers and detritus, and now and then\ncatches a Stomatella. Rocks from side to side at its station to attract fish, more when hungry.\nLives in pairs: of three, one is killed after a molt."},
	{"label": "Fire shrimps", "arg": "--fire-shrimps",
		"tip": "Lysmata debelius, put in 38 mm long. Shy, comes out at night. Lives in pairs."},
	{"label": "Peppermint shrimps", "arg": "--peppermint-shrimps",
		"tip": "Lysmata wurdemanni, put in 34 mm long. Comes out at night and lives in groups."},
]
var _shrimps: Array[MeshInstance3D] = []
var _shrimp_mesh: Mesh
var _shrimp_shaders: Array[Shader] = []
var _shrimp_spins: Array[SpinBox] = []
# Species given on the command line: apply to a loaded tank as well
var _shrimps_asked: Dictionary = {}
# Fishes, dead ones too: one mesh each (body, fins), moved by its own bones
const FIREFISH_TIP: String = "Nemateleotris magnifica, put in 6 cm long. Hovers over its hole by day, facing the current, and snaps at\ndrifting food; sleeps in the hole. Lives in pairs: two at most. Needs food every day: 0.04 g keeps one,\na pair needs 0.1 g. Visits a cleaner shrimp, if there is one."
var _fishes: Array[MeshInstance3D] = []
var _fish_mesh: Mesh
var _firefish_spin: SpinBox
# --firefish given: applies to a loaded tank as well
var _firefish_asked: bool = false
# Stony corals: per colony a skin and its polyps, finer the nearer they are (m from the camera)
const POLYP_RANGES: Array = [[0.30, 0.0], [0.13, 0.30], [0.0, 0.13]]
# In the order of reef_core::coral::StonySpecies. `forms`, one for each colony: skin, polyp and
# tentacle tip in white light, then green and cyan fluorescent protein; `glow`: fluorescence of the
# skin between the polyps
const STONY_CORALS: Array = [
	{
		"label": "Stylophora", "arg": "--corals", "glow": Vector3.ZERO,
		"tooltip": "Stylophora pistillata, put in as fragments 3.5 cm high. It builds its skeleton from the\ncalcium and alkalinity of the water, feeds on light and drifting particles, and grows\none to three centimetres a year. Each one has its own colour.",
		"forms": [
			[Color(0.79, 0.36, 0.58), Color(0.44, 0.66, 0.36), Color(0.80, 0.95, 0.76), Vector2(1.0, 0.9)],
			[Color(0.56, 0.38, 0.76), Color(0.60, 0.52, 0.74), Color(0.86, 0.90, 0.98), Vector2(0.45, 1.3)],
			[Color(0.76, 0.60, 0.42), Color(0.50, 0.38, 0.22), Color(0.92, 0.88, 0.76), Vector2(0.35, 0.5)],
			[Color(0.52, 0.68, 0.34), Color(0.38, 0.62, 0.30), Color(0.84, 0.95, 0.72), Vector2(1.5, 0.6)],
		],
	},
	{
		"label": "Hystrix", "arg": "--hystrix", "glow": Vector3(0.0, 0.10, 0.14),
		"tooltip": "Seriatopora hystrix, the bird's nest or needle coral, put in as fragments 3.5 cm high: a thicket of\nthin branches with sharp tips and polyps in rows. It calcifies like the Stylophora.",
		"forms": [
			[Color(0.84, 0.44, 0.60), Color(0.62, 0.36, 0.38), Color(0.96, 0.86, 0.86), Vector2(0.0, 1.0)],
			[Color(0.72, 0.76, 0.42), Color(0.46, 0.46, 0.20), Color(0.94, 0.95, 0.76), Vector2(0.0, 1.0)],
			[Color(0.80, 0.68, 0.52), Color(0.48, 0.34, 0.20), Color(0.95, 0.90, 0.80), Vector2(0.0, 0.8)],
			[Color(0.50, 0.55, 0.78), Color(0.42, 0.36, 0.40), Color(0.86, 0.90, 0.98), Vector2(0.0, 1.3)],
		],
	},
	{
		"label": "Montipora", "arg": "--montipora", "glow": Vector3.ZERO,
		"tooltip": "Montipora capricornis, put in as fragments 5 cm across: thin plates that wind up in a scroll, with\ntiny polyps on top. Its rim moves one to three centimetres a year, and shades what is below.",
		"forms": [
			[Color(0.80, 0.28, 0.12), Color(0.58, 0.22, 0.12), Color(0.94, 0.74, 0.56), Vector2(0.15, 0.2)],
			[Color(0.34, 0.58, 0.28), Color(0.24, 0.42, 0.20), Color(0.72, 0.90, 0.60), Vector2(1.2, 0.2)],
			[Color(0.52, 0.34, 0.60), Color(0.36, 0.42, 0.52), Color(0.80, 0.82, 0.96), Vector2(0.2, 0.7)],
			[Color(0.60, 0.42, 0.26), Color(0.40, 0.28, 0.16), Color(0.88, 0.80, 0.66), Vector2(0.4, 0.2)],
		],
	},
]
var _corals := Node3D.new()
var _coral_mats: Array[ShaderMaterial] = []
var _coral_revision: int = 0
var _coral_spins: Array[SpinBox] = []
# Given on the command line: applies to a loaded tank as well
var _corals_asked: Dictionary = {}
# Corals that grow as mats, in the order of reef_core::mat_coral::MatSpecies. Per head a stalk and
# its polyps, finer the nearer they are (m from the camera). `tones`: colour of the flesh by the
# fragment a head descends from (for Xenia cream, pinkish, blue-grey, tan)
const MAT_CORALS: Array = [
	{
		"label": "Xenia", "arg": "--xenia", "shader": "res://shaders/xenia.gdshader",
		"tooltip": "Pulsing Xenia, a soft coral put in as fragments of 25 polyps. It needs light and nutrients but\nno calcium or alkalinity, divides every few weeks and can take over the rock.\nTaking a fragment out also takes out all that has grown from it.",
		"ranges": [[0.55, 0.0], [0.17, 0.55], [0.0, 0.17]],
		"tones": [Color(0.76, 0.65, 0.50), Color(0.76, 0.54, 0.48), Color(0.62, 0.64, 0.64), Color(0.66, 0.50, 0.32)],
	},
	{
		"label": "Briareum", "arg": "--briareum", "shader": "res://shaders/briareum.gdshader",
		"tooltip": "Briareum, a soft coral that covers the rock with a purple crust under a lawn of long polyps.\nThey hide at night, when touched, when it feels bad and while it sheds, a few days every two months.\nPut in as fragments of 20 polyps. It needs light, nutrients and, for the needles of lime in its\ncrust, calcium and alkalinity. Taking a fragment out also takes out all that has grown from it.",
		"ranges": [[0.50, 0.0], [0.15, 0.50], [0.0, 0.15]],
		"tones": [Color(0.40, 0.74, 0.04), Color(0.31, 0.72, 0.10), Color(0.51, 0.74, 0.05), Color(0.35, 0.68, 0.17)],
	},
	{
		"label": "Zoanthus", "arg": "--zoanthus", "shader": "res://shaders/zoanthus.gdshader",
		"tooltip": "Zoanthus, button polyps that spread as a mat, put in as pieces of seven polyps. Each piece has\ncolours of its own. They close when touched and when they feel bad. They need light and\nnutrients, but no calcium or alkalinity. Taking a piece out also takes out all that has grown from it.",
		"ranges": [[0.60, 0.0], [0.20, 0.60], [0.0, 0.20]],
		"most": 8,
		# The shader has the colours of each piece
		"tones": [Color.WHITE],
	},
	{
		"label": "Discosoma", "arg": "--discosoma", "shader": "res://shaders/discosoma.gdshader",
		"tooltip": "Discosoma, a mushroom coral with a nearly smooth disc up to 5 cm wide. It wants half shade and\nlittle else, bleaches in glare, and leaves pieces of its foot behind that grow into new ones. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.DISCOSOMA,
		"most": 8,
	},
	{
		"label": "Rhodactis", "arg": "--rhodactis", "shader": "res://shaders/rhodactis.gdshader",
		"tooltip": "Rhodactis, the hairy mushroom: a disc of 5 to 8 cm shaggy with short fingers. It splits in two,\nand spreads the fastest of the three mushrooms. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RHODACTIS,
		"most": 8,
	},
	{
		"label": "Ricordea", "arg": "--ricordea", "shader": "res://shaders/ricordea.gdshader",
		"tooltip": "Ricordea florida, a mushroom coral packed with round beads, 3 to 6 cm wide. It splits in two every\nmonth or two and needs water of 22 to 31 C. Each has colours of its own.\nTaking one out also takes out all that has grown from it.",
		"ranges": [[0.60, 0.0], [0.22, 0.60], [0.0, 0.22]],
		"tones": MushroomLook.RICORDEA,
		"most": 8,
	},
]
var _mats := Node3D.new()
var _mat_materials: Array[ShaderMaterial] = []
var _mat_polyps: Array = []
# Nodes of the heads by seed, so that only those that have grown are built again
var _mat_drawn: Dictionary = {}
# Planes between polyps that touch, by seed
var _mat_walls: Dictionary = {}
# How far the polyps of a head are out, for those that hide, and when to ask again
var _mat_reach: Dictionary = {}
var _mat_reach_wait := 0.0
var _mat_clocks := PackedFloat32Array()
var _sway_clock := 0.0
var _mat_spins: Array[SpinBox] = []
var _mixed_toggle: CheckBox
# Given on the command line: apply to a loaded tank as well
var _mats_asked: Dictionary = {}
# Night: held by hand or by the tank's clock; the UV lamp then takes over from the moonlight
var _night_toggle: CheckBox
var _uv_toggle: CheckBox
const NIGHT_LIGHT: float = 0.14
# Lamps as set in main.tscn
const SPOT_COLOR := Color(0.76, 0.92, 1.0)
const AMBIENT_COLOR := Color(0.62, 0.76, 0.90)
const AMBIENT_ENERGY: float = 0.26
const FILL_ENERGY: float = 0.11
var _plant_instance := MeshInstance3D.new()
var _plant_mat: ShaderMaterial
var _plant_sway := PlantSway.new()
var _plant_revision: int = 0
var _plant_toggle: CheckBox
var _reef_shader_cut: Shader
var _fog: FogVolume
var _clock_label: Label

func _ready() -> void:
	_setup_lighting_and_water()
	_setup_materials()
	_setup_particles_multimesh()
	_setup_ui()
	_parse_cmdline_args()
	_setup_water_motion()
	if _init_load_path != "":
		# Resume a saved tank instead of building one (--load path.reef)
		_long_job_label = controller.load_checkpoint(_init_load_path)
	else:
		_rebuild_tank()
	if _init_fast_forward_days > 0.0:
		# Queued after the build on the simulation thread
		_long_job_label = controller.request_days(_init_fast_forward_days)

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_H:
			hud_root.visible = not hud_root.visible

func _parse_cmdline_args() -> void:
	var args := OS.get_cmdline_user_args()
	var i := 0
	while i < args.size():
		match args[i]:
			"--screenshot":
				if i + 1 < args.size():
					_screenshot_path = args[i + 1]
					_frames_until_shot = 6
					_running_time = false
					i += 1
			"--flow":
				if i + 1 < args.size():
					var v := float(args[i + 1])
					flow_slider.value = v
					flow_val_label.text = "%d L/h" % int(v)
					i += 1
			"--overlay":
				if i + 1 < args.size():
					overlay_opt.select(int(args[i + 1]))
					i += 1
			"--bed":
				if i + 1 < args.size():
					bed_opt.select(int(args[i + 1]))
					i += 1
			"--cut":
				# --cut side,depth: cut the reef open from front/back/left/right, depth 0-1
				if i + 1 < args.size():
					var c := args[i + 1].split(",")
					var side := SECTION_SIDES.find(c[0])
					if side >= 0:
						if c.size() > 1:
							_section_slider.set_value_no_signal(float(c[1]) * 100.0)
						_section_opt.select(side)
						_apply_section_plane()
					i += 1
			"--preset":
				if i + 1 < args.size():
					preset_opt.select(int(args[i + 1]))
					i += 1
			"--days":
				if i + 1 < args.size():
					_init_fast_forward_days = float(args[i + 1])
					i += 1
			"--hide-flow":
				flow_toggle.button_pressed = false
				streamlines_toggle.button_pressed = false
			"--show-flow":
				flow_toggle.button_pressed = true
				streamlines_toggle.button_pressed = true
			"--load":
				if i + 1 < args.size():
					_init_load_path = args[i + 1]
					i += 1
			"--hide-hud":
				hud_root.visible = false
			"--closeup":
				orbit_camera.set_view(Vector3(0.28, 0.14, 0.24), 0.34, 0.16, 0.28)
			"--view":
				# --view tx,ty,tz,distance,yaw,pitch (orbit camera, metres / radians)
				if i + 1 < args.size():
					var v := args[i + 1].split_floats(",")
					if v.size() == 6:
						orbit_camera.set_view(Vector3(v[0], v[1], v[2]), v[3], v[4], v[5])
					i += 1
			"--closeup-cutaway":
				orbit_camera.set_view(Vector3(0.30, 0.08, 0.38), 0.24, 0.08, 0.14)
			"--flow-refine":
				# Live GPU flow lattice: 1 = 1 cm (simulation grid), 2 = 5 mm
				if i + 1 < args.size():
					_flow_refine = int(args[i + 1])
					i += 1
			"--wavebox":
				# Wave box amplitude at the end walls in mm (single wave along the length)
				if i + 1 < args.size():
					_wavebox_mm = float(args[i + 1])
					_wavebox_toggle.set_pressed_no_signal(_wavebox_mm > 0.0)
					i += 1
			"--water-warmup":
				# Seconds of live water to run before a screenshot
				if i + 1 < args.size():
					_water_warmup_s = float(args[i + 1])
					i += 1
			"--feed":
				if i + 1 < args.size():
					var f := float(args[i + 1])
					feed_slider.value = f
					feed_val_label.text = "%.2f g/d" % f
					i += 1
			"--rock-neck":
				# Cut rock lobes held by necks thinner than this (mm, 2-20)
				if i + 1 < args.size():
					_rock_neck_spin.value = float(args[i + 1])
					i += 1
			"--rock-visual-neck":
				# The same cut on the drawn, eroded rock (mm, 1.6-20)
				if i + 1 < args.size():
					_rock_attachment_mm.y = float(args[i + 1])
					i += 1
			"--rock-pit-depth":
				# Rock depth from which drawn pits are carved at full depth (mm, 2-9)
				if i + 1 < args.size():
					_rock_attachment_mm.z = float(args[i + 1])
					i += 1
			"--no-sargassum":
				_plant_toggle.set_pressed_no_signal(false)
			"--urchins":
				if i + 1 < args.size():
					_urchin_spin.set_value_no_signal(float(args[i + 1]))
					_urchins_asked = true
					i += 1
			"--cucumbers":
				if i + 1 < args.size():
					_cucumber_spin.set_value_no_signal(float(args[i + 1]))
					_cucumbers_asked = true
					i += 1
			"--cleaner-shrimps", "--fire-shrimps", "--peppermint-shrimps":
				if i + 1 < args.size():
					for k in SHRIMPS.size():
						if SHRIMPS[k]["arg"] == args[i]:
							_shrimp_spins[k].set_value_no_signal(float(args[i + 1]))
							_shrimps_asked[k] = true
					i += 1
			"--firefish":
				if i + 1 < args.size():
					_firefish_spin.set_value_no_signal(float(args[i + 1]))
					_firefish_asked = true
					i += 1
			"--night":
				_night_toggle.set_pressed_no_signal(true)
			"--uv":
				# The UV lamp instead of moonlight at night
				_uv_toggle.set_pressed_no_signal(true)
			"--zoanthus-mixed":
				_mixed_toggle.set_pressed_no_signal(true)
			"--nori":
				if i + 1 < args.size():
					_nori_spin.set_value_no_signal(float(args[i + 1]))
					_nori_asked = true
					i += 1
			_:
				var kind := SnailLook.ARGS.find(args[i])
				if kind >= 0 and i + 1 < args.size():
					_snail_spins[kind].set_value_no_signal(float(args[i + 1]))
					_snails_asked[kind] = true
				for k in STONY_CORALS.size():
					if args[i] == STONY_CORALS[k]["arg"] and i + 1 < args.size():
						_coral_spins[k].set_value_no_signal(float(args[i + 1]))
						_corals_asked[k] = true
						i += 1
						break
				for k in MAT_CORALS.size():
					if args[i] == MAT_CORALS[k]["arg"] and i + 1 < args.size():
						_mat_spins[k].set_value_no_signal(float(args[i + 1]))
						_mats_asked[k] = true
						i += 1
						break
		i += 1

## Reef LEDs light from overhead, and the water itself scatters and absorbs: a fog volume
## filling the tank gives the blue-green depth haze and soft light shafts of a real tank.
func _setup_lighting_and_water() -> void:
	sun_light.global_transform.basis = Basis.looking_at(Vector3(0.18, -1.0, -0.28).normalized(), Vector3(0, 0, -1))
	sun_light.light_color = Color(0.86, 0.93, 1.0)
	# The whole scene is ~1 m across: keep the shadow cascades on it, or millimetre rock
	# detail gets blocky shadow-map facets.
	sun_light.directional_shadow_max_distance = 1.6
	sun_light.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun_light.shadow_normal_bias = 0.6
	sun_light.shadow_bias = 0.02
	sun_light.shadow_blur = 1.0
	reef_spot_light.shadow_enabled = true
	reef_spot_light.shadow_bias = 0.005
	reef_spot_light.shadow_normal_bias = 0.5
	var env: Environment = $WorldEnvironment.environment
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.tonemap_exposure = 1.0
	env.ssao_radius = 0.02
	env.ssao_intensity = 2.2
	env.ssao_detail = 1.0
	env.volumetric_fog_enabled = true
	env.volumetric_fog_density = 0.0
	env.volumetric_fog_albedo = Color(0.70, 0.88, 1.0)
	env.volumetric_fog_length = 2.5
	env.volumetric_fog_detail_spread = 1.5
	env.volumetric_fog_gi_inject = 0.0
	var water_y := water_surface_instance.position.y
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
	$TankRoot.add_child(fog)
	_fog = fog

func _setup_materials() -> void:
	_reef_shader_mat = ShaderMaterial.new()
	_reef_shader = load("res://shaders/reef_surface.gdshader")
	_reef_shader_cut = Shader.new()
	_reef_shader_cut.code = _reef_shader.code.replace(
		"shader_type spatial;", "shader_type spatial;\n#define SECTION_CUT")
	_reef_shader_mat.shader = _reef_shader
	surface_mesh_instance.material_override = _reef_shader_mat

	_pebble_shader_mat = ShaderMaterial.new()
	_pebble_shader_mat.shader = load("res://shaders/coral_pebble.gdshader")
	sand_pebbles_multimesh.material_override = _pebble_shader_mat

	# Procedural snails: surface 0 = grown shell (per-species pigment atlas), 1 = soft body
	for k in SnailLook.ARGS.size():
		var shell := ShaderMaterial.new()
		shell.shader = load("res://shaders/snail_shell.gdshader")
		shell.set_shader_parameter("pigment_atlas", ReefController.build_shell_texture(k))
		shell.set_shader_parameter("variants", ReefController.shell_variant_count())
		var body := ShaderMaterial.new()
		body.shader = load("res://shaders/snail_body.gdshader")
		SnailLook.dress(k, shell, body)
		_shell_mats.append(shell)
		_body_mats.append(body)

	_bed_shader_mat = ShaderMaterial.new()
	_bed_shader_mat.shader = load("res://shaders/sand_cutaway.gdshader")
	bed_hardware_instance.material_override = _bed_shader_mat

	_water_shader_mat = ShaderMaterial.new()
	_water_shader_mat.shader = load("res://shaders/water_surface.gdshader")
	water_surface_instance.material_override = _water_shader_mat

	_godray_shader_mat = ShaderMaterial.new()
	_godray_shader_mat.shader = load("res://shaders/god_rays.gdshader")
	god_rays_a.material_override = _godray_shader_mat
	god_rays_b.material_override = _godray_shader_mat

	var lines_mat := ShaderMaterial.new()
	lines_mat.shader = load("res://shaders/flow_lines.gdshader")
	flow_vectors_instance.material_override = lines_mat
	streamlines_instance.material_override = lines_mat

	_urchin_mat = ShaderMaterial.new()
	_urchin_mat.shader = load("res://shaders/urchin.gdshader")
	_urchin_instance.name = "CollectorUrchins"
	_urchin_instance.material_override = _urchin_mat
	$TankRoot.add_child(_urchin_instance)

	var cucumber_mesh: Mesh = ReefController.build_cucumber_mesh()
	for i in MAX_CUCUMBERS + 1:
		var mat := ShaderMaterial.new()
		mat.shader = load("res://shaders/cucumber.gdshader")
		mat.set_shader_parameter("bent", i < MAX_CUCUMBERS)
		if i == MAX_CUCUMBERS:
			_pellet_instance.name = "CucumberPellets"
			_pellet_instance.material_override = mat
			$TankRoot.add_child(_pellet_instance)
			break
		var body := MeshInstance3D.new()
		body.name = "Cucumber%d" % i
		body.mesh = cucumber_mesh
		body.material_override = mat
		body.visible = false
		# It lies where its path is, not where the mesh is
		body.custom_aabb = AABB(Vector3.ZERO, TANK_SIZE)
		$TankRoot.add_child(body)
		_cucumbers.append(body)

	_fish_mesh = ReefController.build_fish_mesh()
	_shrimp_mesh = ReefController.build_shrimp_mesh()
	_shrimp_shaders = [load("res://shaders/shrimp.gdshader"), load("res://shaders/shrimp_shed.gdshader")]

	_corals.name = "Corals"
	$TankRoot.add_child(_corals)
	_mats.name = "MatCorals"
	$TankRoot.add_child(_mats)
	for kind: Dictionary in MAT_CORALS:
		var mat := ShaderMaterial.new()
		mat.shader = load(kind["shader"])
		_mat_materials.append(mat)
	_mat_clocks.resize(MAT_CORALS.size())
	_mat_polyps = controller.build_mat_coral_polyps()

	_plant_mat = ShaderMaterial.new()
	_plant_mat.shader = load("res://shaders/sargassum.gdshader")
	_plant_sway.material = _plant_mat
	_plant_instance.name = "Sargassum"
	_plant_instance.material_override = _plant_mat
	# It bends away from the mesh's own bounds
	_plant_instance.custom_aabb = AABB(Vector3.ZERO, TANK_SIZE)
	$TankRoot.add_child(_plant_instance)

	_section_rock_mat = ShaderMaterial.new()
	_section_rock_mat.shader = load("res://shaders/section_rock.gdshader")
	_section_sand.name = "SectionSand"
	_section_sand.material_override = _bed_shader_mat
	_section_rock.name = "SectionRock"
	_section_rock.material_override = _section_rock_mat
	for m: MeshInstance3D in [_section_sand, _section_rock]:
		m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		$TankRoot.add_child(m)

func _setup_particles_multimesh() -> void:
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.instance_count = 380
	var speck := SphereMesh.new()
	speck.radius = 0.00082
	speck.height = 0.00164
	speck.radial_segments = 6
	speck.rings = 4
	var pmat := StandardMaterial3D.new()
	pmat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	pmat.albedo_color = Color(0.74, 0.90, 1.0, 0.36)
	pmat.emission_enabled = true
	pmat.emission = Color(0.42, 0.74, 0.96)
	pmat.emission_energy_multiplier = 0.52
	pmat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	speck.material = pmat
	mm.mesh = speck
	particles_multimesh.multimesh = mm

func _setup_ui() -> void:
	_wavebox_toggle = CheckBox.new()
	_wavebox_toggle.text = "Wave Box (standing wave, %.0f mm)" % WAVEBOX_DEFAULT_MM
	_wavebox_toggle.tooltip_text = "A pump rocking the water at the tank's sloshing period (~1 s)"
	clean_glass_toggle.add_sibling(_wavebox_toggle)
	_wavebox_toggle.toggled.connect(func(b):
		_wavebox_mm = WAVEBOX_DEFAULT_MM if b else 0.0
		_apply_wavebox()
		if _tank_ready:
			_refresh_meshes())
	_plant_toggle = CheckBox.new()
	_plant_toggle.text = "Sargassum (macroalga)"
	_plant_toggle.tooltip_text = "A brown reef seaweed growing to the surface on the tank's nutrients.\nUnticking takes the plant out with all it has stored; ticking puts in a young one."
	_plant_toggle.button_pressed = true
	clean_glass_toggle.add_sibling(_plant_toggle)
	_plant_toggle.toggled.connect(func(b):
		telem_label.text = controller.set_sargassum(b)
		if _tank_ready:
			_refresh_plant())
	_setup_coral_row()
	_setup_mat_coral_fields()
	_setup_urchin_row()
	_setup_snail_rows()
	_setup_cucumber_row()
	_setup_shrimp_rows()
	_setup_fish_row()
	_setup_night_toggles()
	_setup_rock_neck_row()
	_setup_day_counter()
	_setup_section_row()
	preset_opt.add_item("Central Bommie", 0)
	preset_opt.add_item("Twin Island Canyon", 1)
	preset_opt.add_item("Reef Slope Ledge", 2)

	overlay_opt.add_item("Surface: Natural + Live CCA & Algae", 0)
	overlay_opt.add_item("Surface: Peak PAR (umol/m^2/s)", 1)
	overlay_opt.add_item("Surface: Blue:Red Spectral Ratio", 2)
	overlay_opt.add_item("Surface: Near-Wall Flow Speed", 3)
	overlay_opt.add_item("Surface: Wall Shear Stress (log)", 4)
	overlay_opt.add_item("Surface: Boundary Layer DBL (mm)", 5)
	overlay_opt.add_item("Surface: Total CCA Cover (0-100%)", 6)
	overlay_opt.add_item("Surface: Total Lower Algae (0-100%)", 7)
	overlay_opt.add_item("Surface: Diatoms Cover (0-100%)", 8)
	overlay_opt.add_item("Surface: Green Turf Cover (0-100%)", 9)
	overlay_opt.add_item("Surface: Red Cyano Cover (0-100%)", 10)
	overlay_opt.add_item("Surface: Settled Detritus (g/m^2)", 11)
	overlay_opt.add_item("Surface: Microfauna Pods Density", 12)

	bed_opt.add_item("Sand Cutaway: Natural + H2S Stain", 0)
	bed_opt.add_item("Sand Cutaway: Porewater O2 (mg/L)", 1)
	bed_opt.add_item("Sand Cutaway: Porewater pH", 2)
	bed_opt.add_item("Sand Cutaway: Porewater NO3 (mg/L)", 3)
	bed_opt.add_item("Sand Cutaway: Porewater H2S (mg/L, log)", 4)
	bed_opt.add_item("Sand Cutaway: Meiofauna Bioturbation", 5)
	bed_opt.add_item("Sand Cutaway: Fines Fraction (layers)", 6)
	bed_opt.add_item("Sand Cutaway: Time Since Surfaced", 7)

	speed_opt.add_item("Paused (0x)", 0)
	speed_opt.add_item("1x Real Time (Default)", 1)
	speed_opt.add_item("1 min / sec (60x)", 2)
	speed_opt.add_item("1 hr / sec (Diurnal)", 3)
	speed_opt.add_item("1 day / sec (Time-Lapse)", 4)
	speed_opt.select(1)

	flow_slider.value = 800.0
	flow_val_label.text = "800 L/h"
	flow_slider.value_changed.connect(func(v): flow_val_label.text = "%d L/h" % int(v))
	flow_slider.drag_ended.connect(func(changed):
		if changed:
			_update_pump_flow()
	)
	feed_slider.value = 0.04
	feed_val_label.text = "0.04 g/d"
	feed_slider.value_changed.connect(func(v):
		feed_val_label.text = "%.2f g/d" % v
		telem_label.text = controller.set_daily_feed_grams(float(v))
	)
	preset_opt.item_selected.connect(func(_i): _rebuild_tank())
	overlay_opt.item_selected.connect(func(_i): _refresh_meshes())
	bed_opt.item_selected.connect(func(_i): _refresh_meshes())
	back_glass_toggle.toggled.connect(func(_b): _refresh_meshes())
	clean_glass_toggle.toggled.connect(func(b):
		controller.set_clean_all_glass(b)
		_refresh_meshes()
	)
	speed_opt.item_selected.connect(func(idx):
		_sim_accum_s = 0.0
		# Auto-enable steady midday light on 1 day/sec time-lapse to avoid flashing strobe
		if idx == 4:
			hold_midday_toggle.button_pressed = true
	)
	hold_midday_toggle.toggled.connect(func(b):
		if b:
			_night_toggle.set_pressed_no_signal(false)
		_apply_lighting(1.0))
	particles_toggle.toggled.connect(func(b): particles_multimesh.visible = b and _snow == null)
	flow_toggle.toggled.connect(func(b): flow_vectors_instance.visible = b)
	streamlines_toggle.toggled.connect(func(b): streamlines_instance.visible = b)

## Age of the tank on screen, in the top right corner: days since it was started and its clock.
func _setup_day_counter() -> void:
	var panel := PanelContainer.new()
	panel.name = "DayCounter"
	panel.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 10)
	panel.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	panel.custom_minimum_size.x = 130.0
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", -4)
	panel.add_child(box)
	_day_label = Label.new()
	_day_label.add_theme_font_size_override("font_size", 30)
	_clock_label = Label.new()
	_clock_label.add_theme_font_size_override("font_size", 16)
	for l: Label in [_day_label, _clock_label]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		box.add_child(l)
	hud_root.add_child(panel)
	_update_day_counter()

func _update_day_counter() -> void:
	if not _tank_ready:
		_day_label.text = "Day –"
		_clock_label.text = "--:--"
		return
	var clock: Vector2 = controller.get_tank_clock()
	_day_label.text = "Day %d" % int(clock.x + 1e-4)
	var minutes := int(clock.y * 60.0 + 0.01) % 1440
	_clock_label.text = "%02d:%02d" % [minutes / 60, minutes % 60]

## Cut-through controls under the sand view: which side to take away, and how deep.
func _setup_section_row() -> void:
	var tip := "Takes away one side of the reef to show the sand and rock inside.\nPick a sand view above to see its concentrations on the cut."
	_section_opt = OptionButton.new()
	_section_opt.tooltip_text = tip
	for t: String in ["Off", "From the Front", "From the Back", "From the Left", "From the Right"]:
		_section_opt.add_item("Cut Through Reef: " + t)
	var row := HBoxContainer.new()
	row.tooltip_text = tip
	var lbl := Label.new()
	lbl.text = "Cut depth:"
	row.add_child(lbl)
	_section_slider = HSlider.new()
	_section_slider.min_value = 2.0
	_section_slider.max_value = 98.0
	_section_slider.step = 0.5
	_section_slider.value = 50.0
	_section_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_section_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_section_slider)
	_section_val = Label.new()
	_section_val.custom_minimum_size.x = 64.0
	_section_val.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(_section_val)
	bed_opt.add_sibling(_section_opt)
	_section_opt.add_sibling(row)
	_section_opt.item_selected.connect(func(_i): _update_section())
	_section_slider.value_changed.connect(func(_v): _update_section())
	_apply_section_plane()

## Where the cut is: along_x (constant z) or not (constant x), position (m), side taken away.
func _section_plane() -> Dictionary:
	var side := _section_opt.selected
	var along_x := side <= 2
	var length := TANK_SIZE.z if along_x else TANK_SIZE.x
	var depth := length * _section_slider.value / 100.0
	# Front is +z, right is +x
	var from_far := side == 1 or side == 4
	return {
		"along_x": along_x,
		"depth": depth,
		"pos": length - depth if from_far else depth,
		"sign": 1.0 if from_far else -1.0,
	}

func _update_section() -> void:
	_apply_section_plane()
	# Rebuilt at most once a frame while the slider is dragged
	_section_dirty = true

## Tell the shaders which part of the tank to leave out.
func _apply_section_plane() -> void:
	var on := _section_opt.selected > 0
	var p := _section_plane()
	var n := Vector3.ZERO
	if on:
		n = (Vector3.BACK if p["along_x"] else Vector3.RIGHT) * float(p["sign"])
	RenderingServer.global_shader_parameter_set(
		"section_plane", Vector4(n.x, n.y, n.z, float(p["pos"]) * float(p["sign"]) if on else 1.0))
	_reef_shader_mat.shader = _reef_shader_cut if on else _reef_shader
	_section_sand.visible = on
	_section_rock.visible = on
	_section_slider.editable = on
	_section_val.text = "%.1f cm" % (float(p["depth"]) * 100.0) if on else "-"
	# The water haze stops at the cut too
	var lo := Vector3(0.002, 0.0, 0.002)
	var hi := Vector3(TANK_SIZE.x - 0.002, water_surface_instance.position.y, TANK_SIZE.z - 0.002)
	if on:
		var axis := 2 if p["along_x"] else 0
		if float(p["sign"]) > 0.0:
			hi[axis] = p["pos"]
		else:
			lo[axis] = p["pos"]
	_fog.size = hi - lo
	_fog.position = (lo + hi) * 0.5

func _refresh_section_meshes() -> void:
	_section_dirty = false
	if _section_opt.selected == 0:
		_section_sand.mesh = null
		_section_rock.mesh = null
		return
	var p := _section_plane()
	_section_sand.mesh = controller.build_section_sand_mesh(
		bed_opt.selected, p["along_x"], p["pos"], p["sign"])
	_section_rock.mesh = controller.build_section_rock_mesh(p["along_x"], p["pos"], p["sign"])

func _setup_rock_neck_row() -> void:
	var tip := "Rock lobes held by necks thinner than this are cut away.\nRaise it if a lobe seems to float, then press Rebuild (starts a new tank)."
	var row := HBoxContainer.new()
	row.tooltip_text = tip
	var lbl := Label.new()
	lbl.text = "Cut rock necks under:"
	row.add_child(lbl)
	_rock_neck_spin = SpinBox.new()
	_rock_neck_spin.min_value = 2.0
	_rock_neck_spin.max_value = 20.0
	_rock_neck_spin.step = 0.1
	_rock_neck_spin.custom_arrow_step = 0.5
	_rock_neck_spin.suffix = "mm"
	_rock_neck_spin.custom_minimum_size.x = 120.0
	_rock_neck_spin.value = _rock_attachment_mm.x
	_rock_neck_spin.tooltip_text = tip
	_rock_neck_spin.value_changed.connect(func(v): _rock_attachment_mm.x = v)
	row.add_child(_rock_neck_spin)
	var hint := Label.new()
	hint.text = "(on Rebuild)"
	row.add_child(hint)
	preset_opt.add_sibling(row)

func _update_pump_flow() -> void:
	# Re-solves LBM+Darcy flow on the simulation thread, preserving biology & chemistry
	_long_job_label = controller.update_pump_flow(float(flow_slider.value))
	status_label.text = _long_job_label

## Night on demand, and the lamp that lights it.
func _setup_night_toggles() -> void:
	_uv_toggle = CheckBox.new()
	_uv_toggle.text = "UV light at night (fluorescence)"
	_uv_toggle.tooltip_text = "A dim violet lamp after dark: corals glow green and cyan, coralline algae orange-red.\nOnly for looking: it does not feed or harm anything."
	_uv_toggle.toggled.connect(func(_b): _apply_lighting(1.0))
	_night_toggle = CheckBox.new()
	_night_toggle.text = "Hold night"
	_night_toggle.tooltip_text = "Show the tank as at night whatever its clock says. The simulation keeps its own day."
	var row := HBoxContainer.new()
	row.add_child(_night_toggle)
	row.add_child(_uv_toggle)
	hold_midday_toggle.add_sibling(row)
	_night_toggle.toggled.connect(func(b):
		if b:
			hold_midday_toggle.set_pressed_no_signal(false)
		_apply_lighting(1.0))

func _setup_coral_row() -> void:
	var row := HBoxContainer.new()
	for k in STONY_CORALS.size():
		var spin := _add_coral_field(row, STONY_CORALS[k])
		spin.value_changed.connect(func(v):
			telem_label.text = controller.set_corals(k, int(v))
			if _tank_ready:
				_refresh_corals())
		_coral_spins.append(spin)
	cerith_spin.get_parent().add_sibling(row)

func _setup_mat_coral_fields() -> void:
	var row := HBoxContainer.new()
	for k in MAT_CORALS.size():
		var spin := _add_coral_field(row, MAT_CORALS[k])
		spin.value_changed.connect(func(v):
			telem_label.text = controller.set_mat_coral(k, int(v))
			if _tank_ready:
				_refresh_mat_corals())
		_mat_spins.append(spin)
	_mixed_toggle = CheckBox.new()
	_mixed_toggle.text = "mixed"
	_mixed_toggle.tooltip_text = "Zoanthus put in from now on as single polyps of different colours, sprinkled over one place,\nthat grow into each other. Otherwise each piece is of one colour form."
	_mixed_toggle.toggled.connect(func(on): controller.set_zoanthus_mixed(on))
	row.add_child(_mixed_toggle)
	_coral_spins[0].get_parent().add_sibling(row)

func _add_coral_field(row: HBoxContainer, kind: Dictionary) -> SpinBox:
	var label := Label.new()
	label.text = kind["label"]
	label.tooltip_text = kind["tooltip"]
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	var spin := SpinBox.new()
	spin.max_value = kind.get("most", 4)
	row.add_child(label)
	row.add_child(spin)
	return spin

## Draw the heads that have grown, appeared or gone.
func _refresh_mat_corals() -> void:
	var now: Dictionary = controller.mat_coral_heads()
	for seed: int in _mat_drawn.keys():
		if now.get(seed, -1) != _mat_drawn[seed][0]:
			for node: Node in _mat_drawn[seed][1]:
				node.queue_free()
			_mat_drawn.erase(seed)
	for seed: int in now:
		if _mat_drawn.has(seed):
			continue
		var d: Dictionary = controller.build_mat_coral_head(seed, _mat_polyps)
		if d.is_empty():
			continue
		var kind: Dictionary = MAT_CORALS[d["species"]]
		var nodes: Array = []
		var stalk := MeshInstance3D.new()
		stalk.mesh = d["mesh"]
		nodes.append(stalk)
		var details: Array = d["polyps"]
		for detail in details.size():
			var polyps := MultiMeshInstance3D.new()
			polyps.multimesh = details[detail]
			polyps.visibility_range_begin = kind["ranges"][detail][0]
			polyps.visibility_range_end = kind["ranges"][detail][1]
			# The stalk and its crown cast the shadow
			polyps.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			nodes.append(polyps)
		var tones: Array = kind["tones"]
		for node: GeometryInstance3D in nodes:
			node.material_override = _mat_materials[d["species"]]
			_mats.add_child(node)
			# The current bends it in the shader
			node.custom_aabb = d["bounds"]
			node.set_instance_shader_parameter("anchor", d["anchor"])
			node.set_instance_shader_parameter("stem", d["stem"])
			var tone: Variant = tones[int(d["founder"]) % tones.size()]
			if tone is Array:
				MushroomLook.dress(node, tone, d["disc"])
			else:
				node.set_instance_shader_parameter("tone", tone)
			node.set_instance_shader_parameter("morph", float(int(d["form"]) % 8))
			node.set_instance_shader_parameter("health", d["health"])
			node.set_instance_shader_parameter("ease", _mat_reach.get(seed, 1.0))
		_mat_drawn[seed] = [now[seed], nodes]
		_mat_walls.erase(seed)
	# Polyps of a mat keep to their side of the planes between them
	var walls: Dictionary = controller.mat_coral_walls()
	for seed: int in _mat_walls.keys():
		if not walls.has(seed):
			_mat_walls.erase(seed)
	for seed: int in walls:
		if _mat_walls.get(seed) == walls[seed] or not _mat_drawn.has(seed):
			continue
		_mat_walls[seed] = walls[seed]
		for node: GeometryInstance3D in _mat_drawn[seed][1]:
			for k in 8:
				node.set_instance_shader_parameter("wall%d" % k, walls[seed][k])

## Polyps that hide do so within seconds and come out again more slowly.
func _move_mat_polyps(delta: float) -> void:
	_mat_reach_wait += delta
	if _mat_reach_wait < 0.1:
		return
	var now: Dictionary = controller.mat_coral_reach(_current_light_m)
	for seed: int in _mat_reach.keys():
		if not now.has(seed):
			_mat_reach.erase(seed)
	for seed: int in now:
		if not _mat_drawn.has(seed):
			continue
		var goal: float = now[seed]
		var was: float = _mat_reach.get(seed, goal)
		var is_at := lerpf(was, goal, 1.0 - exp(-_mat_reach_wait / (1.5 if goal < was else 6.0)))
		_mat_reach[seed] = is_at
		for node: GeometryInstance3D in _mat_drawn[seed][1]:
			node.set_instance_shader_parameter("ease", is_at)
	_mat_reach_wait = 0.0

## Draw the corals again if they have grown, appeared or gone.
func _refresh_corals() -> void:
	var rev := controller.coral_revision()
	if rev == _coral_revision:
		return
	_coral_revision = rev
	for c in _corals.get_children():
		c.queue_free()
	_coral_mats.clear()
	for d: Dictionary in controller.build_corals():
		var kind: Dictionary = STONY_CORALS[d["species"]]
		var form: Array = kind["forms"][int(d["form"]) % kind["forms"].size()]
		for polyp: bool in [false, true]:
			var mat := ShaderMaterial.new()
			mat.shader = load("res://shaders/coral.gdshader")
			mat.set_shader_parameter("is_polyp", polyp)
			mat.set_shader_parameter("anchor", d["anchor"])
			mat.set_shader_parameter("skin_color", form[0])
			mat.set_shader_parameter("polyp_color", form[1])
			mat.set_shader_parameter("point_color", form[2])
			mat.set_shader_parameter("proteins", form[3])
			mat.set_shader_parameter("skin_glow", kind["glow"])
			mat.set_shader_parameter("symbionts", d["symbionts"])
			mat.set_shader_parameter("alive", d["alive"])
			_coral_mats.append(mat)
			if not polyp:
				var skin := MeshInstance3D.new()
				skin.mesh = d["mesh"]
				skin.material_override = mat
				_corals.add_child(skin)
				continue
			for block: Array in d.get("polyps", []):
				for detail in block.size():
					var heads := MultiMeshInstance3D.new()
					heads.multimesh = block[detail]
					heads.material_override = mat
					heads.visibility_range_begin = POLYP_RANGES[detail][0]
					heads.visibility_range_end = POLYP_RANGES[detail][1]
					# The skin casts the shadow
					heads.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
					_corals.add_child(heads)
	_light_corals()

## Polyps open wide at night and draw in by day.
func _light_corals() -> void:
	for mat in _coral_mats:
		mat.set_shader_parameter("light_intensity", _current_light_m)
		mat.set_shader_parameter(
			"extended", lerpf(1.0, 0.40, clampf((_current_light_m - NIGHT_LIGHT) / 0.4, 0.0, 1.0)))

func _setup_cucumber_row() -> void:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = "Sea cucumbers"
	label.tooltip_text = "Holothuria atra, put in 8 cm long. It crawls over the sand day and night, mops up\ndetritus and films with the sand they lie on, and leaves clean tracks and pellets.\nWith too little food it shrinks."
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	row.add_child(label)
	_cucumber_spin = SpinBox.new()
	_cucumber_spin.max_value = MAX_CUCUMBERS
	_cucumber_spin.value_changed.connect(func(v):
		telem_label.text = controller.set_cucumbers(int(v))
		_place_cucumbers())
	row.add_child(_cucumber_spin)
	_urchin_spin.get_parent().add_child(row)

func _setup_shrimp_rows() -> void:
	for k in SHRIMPS.size():
		var row := HBoxContainer.new()
		var label := Label.new()
		label.text = SHRIMPS[k]["label"]
		label.tooltip_text = SHRIMPS[k]["tip"]
		label.mouse_filter = Control.MOUSE_FILTER_STOP
		row.add_child(label)
		var spin := SpinBox.new()
		spin.max_value = 6
		spin.value_changed.connect(func(v):
			telem_label.text = controller.set_shrimps(k, int(v))
			_place_shrimps(0.0))
		row.add_child(spin)
		_shrimp_spins.append(spin)
		_urchin_spin.get_parent().add_child(row)

## Move the shrimps on by `delta` seconds and lay out what they left behind.
func _place_shrimps(delta: float) -> void:
	var poses: Array = controller.shrimp_poses(delta)
	while _shrimps.size() < poses.size():
		var fresh := MeshInstance3D.new()
		fresh.name = "Shrimp%d" % _shrimps.size()
		fresh.mesh = _shrimp_mesh
		fresh.material_override = ShaderMaterial.new()
		# Its bones place it, not the node
		fresh.custom_aabb = AABB(Vector3.ZERO, TANK_SIZE)
		$TankRoot.add_child(fresh)
		_shrimps.append(fresh)
	for i in _shrimps.size():
		var body := _shrimps[i]
		body.visible = i < poses.size()
		if not body.visible:
			continue
		var pose: Dictionary = poses[i]
		var shed: bool = pose["state"] == 1
		var mat := body.material_override as ShaderMaterial
		mat.shader = _shrimp_shaders[1 if shed else 0]
		body.cast_shadow = (GeometryInstance3D.SHADOW_CASTING_SETTING_OFF if shed
			else GeometryInstance3D.SHADOW_CASTING_SETTING_ON)
		mat.set_shader_parameter("bones", pose["bones"])
		mat.set_shader_parameter("body_length", pose["length"])
		mat.set_shader_parameter("species", pose["species"])
		mat.set_shader_parameter("eggs", pose["eggs"])
		mat.set_shader_parameter("ripe", pose["ripe"])
		mat.set_shader_parameter("seed", pose["seed"])
		mat.set_shader_parameter("dead", minf(0.4 + pose["age"], 1.0) if pose["state"] == 2 else 0.0)
		mat.set_shader_parameter("light_intensity", _current_light_m)

func _setup_fish_row() -> void:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = "Firefish"
	label.tooltip_text = FIREFISH_TIP
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	row.add_child(label)
	_firefish_spin = SpinBox.new()
	_firefish_spin.max_value = 2
	_firefish_spin.value_changed.connect(func(v):
		telem_label.text = controller.set_fishes(0, int(v))
		_place_fishes(0.0))
	row.add_child(_firefish_spin)
	_urchin_spin.get_parent().add_child(row)

## Move the fishes on by `delta` seconds.
func _place_fishes(delta: float) -> void:
	var poses: Array = controller.fish_poses(delta)
	while _fishes.size() < poses.size():
		var fresh := MeshInstance3D.new()
		fresh.name = "Fish%d" % _fishes.size()
		fresh.mesh = _fish_mesh
		for k in 2:
			var mat := ShaderMaterial.new()
			mat.shader = load("res://shaders/fish.gdshader" if k == 0 else "res://shaders/fish_fins.gdshader")
			fresh.set_surface_override_material(k, mat)
		$TankRoot.add_child(fresh)
		_fishes.append(fresh)
	for i in _fishes.size():
		var body := _fishes[i]
		body.visible = i < poses.size()
		if not body.visible:
			continue
		var pose: Dictionary = poses[i]
		# Its bones place it, not the node; the box also sorts its clear fins among the water and glass
		var at: Vector4 = pose["bones"][1]
		var reach: float = pose["body_length"]
		body.custom_aabb = AABB(Vector3(at.x, at.y, at.z) - Vector3.ONE * reach, Vector3.ONE * 2.0 * reach)
		for k in 2:
			var mat := body.get_surface_override_material(k) as ShaderMaterial
			for key: String in pose:
				mat.set_shader_parameter(key, pose[key])

## Lay the sea cucumbers and their pellets where they are now.
func _place_cucumbers() -> void:
	var poses: Array = controller.cucumber_poses()
	for i in _cucumbers.size():
		var body := _cucumbers[i]
		body.visible = i < poses.size()
		if body.visible:
			var pose: Dictionary = poses[i]
			var mat := body.material_override as ShaderMaterial
			mat.set_shader_parameter("spine", pose["spine"])
			mat.set_shader_parameter("body_length", pose["length"])
			mat.set_shader_parameter("walked", pose["walked"])
	if _pellet_instance.multimesh != null:
		controller.update_pellet_multimesh(_pellet_instance.multimesh)

func _setup_urchin_row() -> void:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = "Collector urchins"
	label.tooltip_text = "Tripneustes gratilla, put in 2 cm across. It eats Sargassum and turf and scrapes\ncoralline off rock and glass, leaving a bare trail. Give the Sargassum a few weeks\nto root first: a young one is eaten down to the rock."
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	row.add_child(label)
	_urchin_spin = SpinBox.new()
	_urchin_spin.max_value = 5
	_urchin_spin.value_changed.connect(func(v):
		telem_label.text = controller.set_urchins(int(v))
		controller.update_urchin_multimesh(_urchin_instance.multimesh))
	row.add_child(_urchin_spin)
	cerith_spin.get_parent().add_sibling(row)

## A row of the panel for the snails that are not in a new tank, one for them and one for nori.
func _setup_snail_rows() -> void:
	_snail_spins = [trochus_spin, cerith_spin]
	_snail_nodes = [trochus_multimesh, cerith_multimesh]
	var row := HBoxContainer.new()
	for k in range(2, SnailLook.ARGS.size()):
		var field: Array = SnailLook.FIELDS[k - 2]
		row.add_child(_hint_label(field[0], field[1]))
		var spin := SpinBox.new()
		row.add_child(spin)
		_snail_spins.append(spin)
		var node := MultiMeshInstance3D.new()
		trochus_multimesh.get_parent().add_child(node)
		_snail_nodes.append(node)
	cerith_spin.get_parent().add_sibling(row)
	for k in _snail_spins.size():
		_snail_spins[k].max_value = 60
		_snail_spins[k].value_changed.connect(func(v):
			telem_label.text = controller.set_snails(k, int(v))
			_place_snails())

	var nori_row := HBoxContainer.new()
	nori_row.add_child(_hint_label("Nori g/day", "Dried seaweed held on top of the rock for the grazing snails.\nWhat they leave is taken out the next day."))
	_nori_spin = SpinBox.new()
	_nori_spin.max_value = 1.0
	_nori_spin.step = 0.01
	_nori_spin.value_changed.connect(func(v): controller.set_daily_nori_grams(v))
	nori_row.add_child(_nori_spin)
	row.add_sibling(nori_row)

	_nori_instance = _snail_prop("res://shaders/nori.gdshader")
	_nori_instance.visible = false
	_egg_instance = _snail_prop("res://shaders/snail_eggs.gdshader")
	_morsel_instance = MeshInstance3D.new()
	var meat := StandardMaterial3D.new()
	meat.vertex_color_use_as_albedo = true
	meat.roughness = 0.45
	_morsel_instance.material_override = meat
	trochus_multimesh.get_parent().add_child(_morsel_instance)

func _hint_label(text: String, hint: String) -> Label:
	var label := Label.new()
	label.text = text
	label.tooltip_text = hint
	label.mouse_filter = Control.MOUSE_FILTER_STOP
	return label

func _snail_prop(shader: String) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	var mat := ShaderMaterial.new()
	mat.shader = load(shader)
	node.material_override = mat
	trochus_multimesh.get_parent().add_child(node)
	return node

## Let the body materials know how the snails lie on the ground.
func _mould_snail_bodies() -> void:
	for k in _body_mats.size():
		var lie: ImageTexture = controller.snail_drape_texture(k)
		_body_mats[k].set_shader_parameter("draped", lie != null)
		_body_mats[k].set_shader_parameter("drape", lie)

## Move the snails, and the nori they eat, to where they are now.
func _place_snails() -> void:
	for k in _snail_nodes.size():
		if _snail_nodes[k].multimesh != null:
			controller.update_snail_multimesh(k, _snail_nodes[k].multimesh)
	_mould_snail_bodies()
	var eggs: PackedInt32Array = controller.egg_masses()
	if eggs != _egg_masses:
		_egg_masses = eggs
		_egg_instance.mesh = controller.build_egg_mesh()
	var food: PackedInt32Array = controller.morsels()
	if food != _morsels:
		_morsels = food
		_morsel_instance.mesh = controller.build_morsel_mesh()
	var nori: Vector4 = controller.nori_sheet()
	var put_in := maxf(_nori_spin.value, 0.001)
	_nori_instance.visible = nori.w > 0.0005
	var at := Vector3(nori.x, nori.y, nori.z)
	if _nori_instance.visible and (_nori_instance.mesh == null or _nori_instance.position != at):
		_nori_instance.position = at
		_nori_instance.mesh = controller.build_nori_mesh()
	(_nori_instance.material_override as ShaderMaterial).set_shader_parameter("left", clampf(nori.w / put_in, 0.0, 1.0))

## Snails breed and die: show how many there are now, unless a number is being typed.
func _sync_snail_fields() -> void:
	var now: PackedInt32Array = controller.snail_counts()
	for k in mini(now.size(), _snail_spins.size()):
		if not _snails_asked.has(k) and not _snail_spins[k].get_line_edit().has_focus():
			_snail_spins[k].set_value_no_signal(now[k])

func _rebuild_tank() -> void:
	# Baking aquascape, LBM+Darcy flow and 5-band PAR run on the simulation thread;
	# _on_tank_ready() finishes the scene when poll_sim() reports "built".
	_tank_ready = false
	_sim_accum_s = 0.0
	_long_job_label = controller.build_tank(
		preset_opt.selected,
		_seed,
		float(flow_slider.value),
		clean_glass_toggle.button_pressed,
		_rock_attachment_mm
	)
	status_label.text = _long_job_label
	# Queued behind the build, so they apply to the new tank
	controller.set_daily_feed_grams(float(feed_slider.value))
	controller.set_daily_nori_grams(_nori_spin.value)
	for k in _snail_spins.size():
		controller.set_snails(k, int(_snail_spins[k].value))
	_snails_asked.clear()
	controller.set_urchins(int(_urchin_spin.value))
	controller.set_cucumbers(int(_cucumber_spin.value))
	for k in SHRIMPS.size():
		controller.set_shrimps(k, int(_shrimp_spins[k].value))
	_shrimps_asked.clear()
	controller.set_fishes(0, int(_firefish_spin.value))
	_firefish_asked = false
	for k in STONY_CORALS.size():
		controller.set_corals(k, int(_coral_spins[k].value))
	controller.set_zoanthus_mixed(_mixed_toggle.button_pressed)
	for k in MAT_CORALS.size():
		controller.set_mat_coral(k, int(_mat_spins[k].value))
	if not _plant_toggle.button_pressed:
		controller.set_sargassum(false)

func _on_tank_ready() -> void:
	_tank_ready = true
	_plant_sway.set_rock(controller.rock_distance_grid())
	_plant_revision = -1
	status_label.text = controller.get_summary()
	telem_label.text = controller.get_telemetry()
	sand_pebbles_multimesh.multimesh = controller.build_sand_pebble_multimesh(9000, bed_opt.selected != 0)
	for k: int in _snails_asked:
		controller.set_snails(k, int(_snail_spins[k].value))
	_snails_asked.clear()
	if _nori_asked:
		_nori_asked = false
		controller.set_daily_nori_grams(_nori_spin.value)
	for k in _snail_nodes.size():
		var snails: MultiMesh = controller.build_snail_multimesh(k)
		snails.mesh.surface_set_material(0, _shell_mats[k])
		if snails.mesh.get_surface_count() > 1:
			snails.mesh.surface_set_material(1, _body_mats[k])
		_snail_nodes[k].multimesh = snails
	if _urchins_asked:
		_urchins_asked = false
		controller.set_urchins(int(_urchin_spin.value))
	_urchin_instance.multimesh = controller.build_urchin_multimesh()
	if _cucumbers_asked:
		_cucumbers_asked = false
		controller.set_cucumbers(int(_cucumber_spin.value))
	for k: int in _shrimps_asked:
		controller.set_shrimps(k, int(_shrimp_spins[k].value))
	_shrimps_asked.clear()
	if _firefish_asked:
		_firefish_asked = false
		controller.set_fishes(0, int(_firefish_spin.value))
	for k: int in _corals_asked:
		controller.set_corals(k, int(_coral_spins[k].value))
	_corals_asked.clear()
	if not _mats_asked.is_empty():
		controller.set_zoanthus_mixed(_mixed_toggle.button_pressed)
	for k: int in _mats_asked:
		controller.set_mat_coral(k, int(_mat_spins[k].value))
	_mats_asked.clear()
	_coral_revision = -1
	_pellet_instance.multimesh = controller.build_pellet_multimesh()
	_mould_snail_bodies()
	_refresh_meshes()
	if _wavebox_mm > 0.0:
		_apply_wavebox()
	_start_water_motion()
	_update_particles(0.016)

## Draw the Sargassum again if it has grown, appeared or gone.
func _refresh_plant() -> void:
	var rev := controller.sargassum_revision()
	if rev == _plant_revision:
		return
	_plant_revision = rev
	var d: Dictionary = controller.build_sargassum()
	_plant_instance.mesh = d.get("mesh")
	if _plant_sway.set_plant(d) and _water != null:
		_water.attach_plant(_plant_sway)

## Fit or remove the wave box in the simulation and the live water.
func _apply_wavebox() -> void:
	if not _tank_ready:
		return
	var wave: Dictionary = controller.set_wavebox(_wavebox_mm, 1, false)
	if _water != null:
		_water.set_wave(wave)
	if not wave.is_empty():
		status_label.text = "Wave box: %.1f mm standing wave, period %.2f s" % [
			float(wave["amplitude_m"]) * 1000.0, float(wave["period_s"])]

func _setup_water_motion() -> void:
	WaterMotion.set_placeholder_globals()
	if not WaterMotion.supported():
		return
	_water = WaterMotion.new()
	_water.name = "WaterMotion"
	add_child(_water)
	_water.set_light_direction(-sun_light.global_transform.basis.z)

## (Re)start the live water from the current tank's flow. Software renderers get the 1 cm
## lattice; real GPUs the 5 mm one unless --flow-refine says otherwise.
func _start_water_motion() -> void:
	if _water == null:
		return
	var refine := _flow_refine
	if refine <= 0:
		var adapter := RenderingServer.get_video_adapter_name().to_lower()
		refine = 1 if adapter.contains("llvmpipe") or adapter.contains("lavapipe") else 2
	_water.refine = refine
	if not _water.start(controller.live_flow_setup(refine)):
		return
	water_surface_instance.mesh = _make_water_surface_mesh()
	_setup_marine_snow()
	if _screenshot_path != "" and _water_warmup_s > 0.0:
		var dbg := OS.get_environment("REEF_WATER_DEBUG")
		if dbg != "":
			# Dump snapshots every half second of water time
			var t := 0.0
			while t < _water_warmup_s - 1e-3:
				var t0 := Time.get_ticks_msec()
				_water.warm_up(0.5)
				var st := _water.debug_stats()
				t += 0.5
				print("water t=%.1f s (%d ms): %s" % [t, Time.get_ticks_msec() - t0, st])
				_water.debug_dump("%s_%04.1f" % [dbg, t], 0.75)
		else:
			_water.warm_up(_water_warmup_s)

## Particles carried by the live flow on the GPU (replace the CPU ones fed by the mean flow).
func _setup_marine_snow() -> void:
	if _snow == null:
		_snow = GPUParticles3D.new()
		_snow.name = "MarineSnow"
		_snow.amount = 1600
		_snow.lifetime = 30.0
		_snow.preprocess = 30.0
		_snow.randomness = 1.0
		_snow.local_coords = false
		_snow.visibility_aabb = AABB(Vector3(-0.05, -0.05, -0.05), Vector3(0.7, 0.5, 0.5))
		var pm := ShaderMaterial.new()
		pm.shader = load("res://shaders/marine_snow.gdshader")
		_snow.process_material = pm
		_snow.draw_pass_1 = particles_multimesh.multimesh.mesh
		$TankRoot.add_child(_snow)
		particles_toggle.toggled.connect(func(b): _snow.visible = b)
	_snow.visible = particles_toggle.button_pressed
	_snow.restart()
	particles_multimesh.visible = false

func _make_water_surface_mesh() -> PlaneMesh:
	var m := PlaneMesh.new()
	m.size = Vector2(0.596, 0.396)
	m.subdivide_width = 298
	m.subdivide_depth = 198
	return m

## Sync the HUD controls to a tank loaded from a checkpoint without re-triggering their handlers.
func _sync_controls_to_tank() -> void:
	var s: Dictionary = controller.get_tank_settings()
	if s.is_empty():
		return
	feed_slider.set_value_no_signal(float(s["feed_g_per_day"]))
	feed_val_label.text = "%.2f g/d" % float(s["feed_g_per_day"])
	flow_slider.set_value_no_signal(float(s["flow_lph"]))
	flow_val_label.text = "%d L/h" % int(s["flow_lph"])
	_sync_snail_fields()
	if not _nori_asked:
		_nori_spin.set_value_no_signal(float(s.get("nori_g_per_day", 0.0)))
	if not _urchins_asked:
		_urchin_spin.set_value_no_signal(float(s.get("urchins", 0)))
	if not _cucumbers_asked:
		_cucumber_spin.set_value_no_signal(float(s.get("cucumbers", 0)))
	_sync_shrimp_fields(s)
	var fishes: PackedInt32Array = s.get("fishes", PackedInt32Array())
	if not fishes.is_empty() and not _firefish_asked:
		_firefish_spin.set_value_no_signal(float(fishes[0]))
	var colonies: PackedInt32Array = s.get("corals", PackedInt32Array())
	for k in mini(colonies.size(), STONY_CORALS.size()):
		if not _corals_asked.has(k):
			_coral_spins[k].set_value_no_signal(float(colonies[k]))
	var fragments: PackedInt32Array = s.get("mat_corals", PackedInt32Array())
	if _mats_asked.is_empty():
		_mixed_toggle.set_pressed_no_signal(bool(s.get("zoanthus_mixed", false)))
	for k in mini(fragments.size(), MAT_CORALS.size()):
		if not _mats_asked.has(k):
			_mat_spins[k].set_value_no_signal(float(fragments[k]))
	clean_glass_toggle.set_pressed_no_signal(bool(s["clean_back_glass"]))
	_plant_toggle.set_pressed_no_signal(bool(s.get("sargassum", false)))
	_wavebox_mm = float(s.get("wavebox_mm", 0.0))
	_wavebox_toggle.set_pressed_no_signal(_wavebox_mm > 0.0)
	preset_opt.select(int(s["preset"]))
	_seed = int(s["seed"])
	_rock_attachment_mm = s["rock_attachment_mm"]
	_rock_neck_spin.set_value_no_signal(_rock_attachment_mm.x)

## Pick up finished simulation-thread jobs (called every frame).
func _poll_sim() -> void:
	while true:
		var ev: String = controller.poll_sim()
		if ev == "":
			break
		if ev.begins_with("error"):
			_long_job_label = ""
			status_label.text = ev
			continue
		match ev:
			"built":
				_long_job_label = ""
				_on_tank_ready()
			"loaded":
				_long_job_label = ""
				_sync_controls_to_tank()
				_on_tank_ready()
			"flow":
				_long_job_label = ""
				status_label.text = controller.get_summary()
				telem_label.text = controller.get_telemetry()
				_refresh_meshes()
				_start_water_motion()
			"days":
				_long_job_label = ""
				status_label.text = controller.get_summary()
				telem_label.text = controller.get_telemetry()
				_refresh_meshes()
			"visual":
				# Fine eroded rock surface finished meshing on its helper thread
				_refresh_meshes()
			"saved":
				_long_job_label = ""
				status_label.text = "Saved checkpoint to %s" % ProjectSettings.globalize_path(CHECKPOINT_PATH)
			"advanced":
				telem_label.text = controller.get_telemetry()
				_place_cucumbers()
				_sim_since_mesh_refresh_s += _inflight_sim_s
				_inflight_sim_s = 0.0
				# Refresh biology & sand cutaway meshes only when meaningful sim time has passed (>= 15 min)
				if _sim_since_mesh_refresh_s >= 900.0:
					_sim_since_mesh_refresh_s = 0.0
					_refresh_meshes()
	if _long_job_label != "" and controller.is_busy():
		status_label.text = "%s %d%%" % [_long_job_label, int(controller.get_progress() * 100.0)]

func _sync_shrimp_fields(s: Dictionary) -> void:
	var shrimps: PackedInt32Array = s.get("shrimps", PackedInt32Array())
	for k in mini(shrimps.size(), SHRIMPS.size()):
		if not _shrimps_asked.has(k):
			_shrimp_spins[k].set_value_no_signal(float(shrimps[k]))

func _target_light_multiplier() -> float:
	if _night_toggle.button_pressed:
		return NIGHT_LIGHT
	if _screenshot_path != "" or hold_midday_toggle.button_pressed:
		return 1.0
	# Map photoperiod (0.003 night .. 1.0 midday) with gentle moonlight floor so reef stays legible
	return clampf(controller.get_light_multiplier(), NIGHT_LIGHT, 1.0)

func _apply_lighting(blend: float) -> void:
	var target := _target_light_multiplier()
	_current_light_m = lerpf(_current_light_m, target, clampf(blend, 0.0, 1.0))
	var surf_is_overlay := overlay_opt.selected != 0
	var lm := _current_light_m
	_reef_shader_mat.set_shader_parameter("light_intensity", lm)
	_pebble_shader_mat.set_shader_parameter("light_intensity", lm)
	for mat in _shell_mats + _body_mats:
		mat.set_shader_parameter("light_intensity", lm)
	_water_shader_mat.set_shader_parameter("light_intensity", lm)
	_section_rock_mat.set_shader_parameter("light_intensity", lm)
	_plant_mat.set_shader_parameter("light_intensity", lm)
	_urchin_mat.set_shader_parameter("light_intensity", lm)
	for mat in _mat_materials:
		mat.set_shader_parameter("light_intensity", lm)
	for body: GeometryInstance3D in _cucumbers + [_pellet_instance]:
		(body.material_override as ShaderMaterial).set_shader_parameter("light_intensity", lm)
	_godray_shader_mat.set_shader_parameter("intensity", 0.065 * lm if not surf_is_overlay else 0.0)
	reef_spot_light.light_energy = 0.78 * lm
	sun_light.light_energy = 1.05 * lm
	_light_corals()
	# Smooth dusk/night tint transition on overhead LED panel & directional light
	var day_tint := Color(0.88, 0.95, 1.0)
	var moon_tint := Color(0.24, 0.44, 0.85)
	sun_light.light_color = moon_tint.lerp(day_tint, clampf((lm - NIGHT_LIGHT) / (1.0 - NIGHT_LIGHT), 0.0, 1.0))
	reef_spot_light.light_color = SPOT_COLOR
	# As it gets dark the UV lamp comes on: little to see of it, much that makes things glow
	var uv := 0.0
	if _uv_toggle.button_pressed:
		uv = 1.0 - smoothstep(NIGHT_LIGHT, 0.35, lm)
	var violet := Color(0.17, 0.05, 1.0)
	sun_light.light_color = sun_light.light_color.lerp(violet, uv)
	reef_spot_light.light_color = reef_spot_light.light_color.lerp(violet, uv)
	var env: Environment = $WorldEnvironment.environment
	env.ambient_light_energy = lerpf(AMBIENT_ENERGY, 0.02, uv)
	env.ambient_light_color = AMBIENT_COLOR.lerp(Color(0.25, 0.22, 1.0), uv)
	$FillLight.light_energy = FILL_ENERGY * (1.0 - uv)
	RenderingServer.global_shader_parameter_set("fluor_excitation", lerpf(0.12, 6.0, uv))
	var emitter_mat := led_emitter_mesh.get_surface_override_material(0) as StandardMaterial3D
	if emitter_mat != null:
		emitter_mat.emission_energy_multiplier = 0.45 + 2.15 * lm

func _refresh_meshes() -> void:
	var surf_is_overlay := overlay_opt.selected != 0
	var bed_is_overlay := bed_opt.selected != 0
	_reef_shader_mat.set_shader_parameter("overlay_mode", surf_is_overlay)
	_bed_shader_mat.set_shader_parameter("overlay_mode", bed_is_overlay)

	var agit := controller.get_surface_agitation_norm()
	_water_shader_mat.set_shader_parameter("agitation", agit)
	_reef_shader_mat.set_shader_parameter("caustic_speed", 0.55 + agit * 0.75)
	_pebble_shader_mat.set_shader_parameter("caustic_speed", 0.55 + agit * 0.75)
	_apply_lighting(1.0)

	sand_pebbles_multimesh.visible = not surf_is_overlay
	# Re-seat the pebbles on the live sand surface (same pebbles, new heights and films); the
	# grains against the glass are left out when the cutaway shows data
	sand_pebbles_multimesh.multimesh = controller.build_sand_pebble_multimesh(9000, bed_is_overlay)
	_place_snails()
	_sync_snail_fields()

	controller.update_urchin_multimesh(_urchin_instance.multimesh)
	_place_cucumbers()
	var trail: Image = controller.grazing_trail_image()
	_reef_shader_mat.set_shader_parameter(
		"grazed_glass", ImageTexture.create_from_image(trail) if trail != null else null)

	surface_mesh_instance.mesh = controller.build_surface_mesh(
		overlay_opt.selected,
		back_glass_toggle.button_pressed,
		bed_is_overlay
	)
	bed_hardware_instance.mesh = controller.build_tank_hardware_and_bed_mesh(bed_opt.selected)
	_refresh_section_meshes()
	_refresh_plant()
	_refresh_corals()
	_refresh_mat_corals()
	flow_vectors_instance.mesh = controller.build_flow_vectors_mesh(4)
	flow_vectors_instance.visible = flow_toggle.button_pressed
	streamlines_instance.mesh = controller.build_streamlines_mesh()
	streamlines_instance.visible = streamlines_toggle.button_pressed
	particles_multimesh.visible = particles_toggle.button_pressed and _snow == null
	_update_legend()

func _update_legend() -> void:
	if overlay_opt.selected != 0:
		legend_panel.visible = true
		match overlay_opt.selected:
			1:
				legend_title.text = "Peak PAR (umol/m^2/s)"
				legend_min.text = "0"
				legend_mid.text = "125"
				legend_max.text = "250+"
			2:
				legend_title.text = "Blue : Red Spectral Ratio"
				legend_min.text = "0"
				legend_mid.text = "12.5"
				legend_max.text = "25+"
			3:
				legend_title.text = "Near-Wall Flow Speed (m/s)"
				legend_min.text = "0.00"
				legend_mid.text = "0.10"
				legend_max.text = "0.20+"
			4:
				legend_title.text = "Wall Shear Stress (Pa, log)"
				legend_min.text = "1e-4"
				legend_mid.text = "5e-3"
				legend_max.text = "0.25"
			5:
				legend_title.text = "Boundary Layer DBL (mm)"
				legend_min.text = "0.05"
				legend_mid.text = "1.50"
				legend_max.text = "3.00"
			6:
				legend_title.text = "Total CCA Cover (%)"
				legend_min.text = "0%"
				legend_mid.text = "50%"
				legend_max.text = "100%"
			7:
				legend_title.text = "Total Lower Algae Cover (%)"
				legend_min.text = "0%"
				legend_mid.text = "50%"
				legend_max.text = "100%"
			8:
				legend_title.text = "Golden Diatoms Cover (%)"
				legend_min.text = "0%"
				legend_mid.text = "50%"
				legend_max.text = "100%"
			9:
				legend_title.text = "Green Film/Turf Cover (%)"
				legend_min.text = "0%"
				legend_mid.text = "50%"
				legend_max.text = "100%"
			10:
				legend_title.text = "Red Cyanobacteria Mat (%)"
				legend_min.text = "0%"
				legend_mid.text = "50%"
				legend_max.text = "100%"
			11:
				legend_title.text = "Settled Benthic Detritus (g/m^2)"
				legend_min.text = "0.0"
				legend_mid.text = "2.0"
				legend_max.text = "4.0+"
			12:
				legend_title.text = "Microfauna Pods Density"
				legend_min.text = "0.0"
				legend_mid.text = "0.5"
				legend_max.text = "1.0"
	elif bed_opt.selected != 0:
		legend_panel.visible = true
		match bed_opt.selected:
			1:
				legend_title.text = "Sand Porewater O2 (mg/L)"
				legend_min.text = "0.0 (Hypoxic)"
				legend_mid.text = "3.5"
				legend_max.text = "7.0 (Oxic)"
			2:
				legend_title.text = "Sand Porewater pH"
				legend_min.text = "7.1 (Dissolv)"
				legend_mid.text = "7.7"
				legend_max.text = "8.3 (Reef)"
			3:
				legend_title.text = "Sand Porewater NO3 (mg/L)"
				legend_min.text = "0.0"
				legend_mid.text = "7.5"
				legend_max.text = "15.0"
			4:
				legend_title.text = "Sand Porewater H2S (mg/L, log scale)"
				legend_min.text = "<0.01 (Clean)"
				legend_mid.text = "0.3"
				legend_max.text = "10+ (Sulfidic)"
			5:
				legend_title.text = "Sand Bioturbation (1e-9 m^2/s)"
				legend_min.text = "0.0"
				legend_mid.text = "2.5"
				legend_max.text = "5.0+"
			6:
				legend_title.text = "Sand Fines Fraction (0.4 mm grains)"
				legend_min.text = "0 %"
				legend_mid.text = "4 %"
				legend_max.text = "8 %+"
			7:
				legend_title.text = "Time Since Sand Was At The Surface"
				if _section_opt.selected > 0:
					legend_title.text += "\n(recorded at the glass only: grey on the cut)"
				legend_min.text = "Fresh"
				legend_mid.text = "4 weeks"
				legend_max.text = "Months"
	elif streamlines_toggle.button_pressed or flow_toggle.button_pressed:
		legend_panel.visible = true
		legend_title.text = "3D Flow Speed (m/s, fixed scale)"
		legend_min.text = "0.00"
		legend_mid.text = "0.04"
		legend_max.text = "0.16+"
	else:
		legend_panel.visible = false

func _update_particles(delta: float) -> void:
	if not particles_multimesh.visible or particles_multimesh.multimesh == null:
		return
	var positions := controller.advance_flow_particles(delta)
	var mm := particles_multimesh.multimesh
	var count := mini(positions.size(), mm.instance_count)
	var cut := _section_opt.selected > 0
	var p := _section_plane()
	var axis := 2 if p["along_x"] else 0
	var hidden := Basis.from_scale(Vector3.ZERO)
	for i in count:
		var gone: bool = cut and (positions[i][axis] - float(p["pos"])) * float(p["sign"]) > 0.0
		mm.set_instance_transform(i, Transform3D(hidden if gone else Basis.IDENTITY, positions[i]))

func _process(delta: float) -> void:
	_poll_sim()
	_update_day_counter()
	if not _tank_ready:
		return
	if _section_dirty:
		_refresh_section_meshes()
		_update_legend()
	_place_shrimps(delta)
	_place_fishes(delta)
	if not _mat_drawn.is_empty():
		var beats: PackedFloat32Array = controller.mat_coral_beats()
		_sway_clock += delta
		for k in mini(beats.size(), _mat_clocks.size()):
			_mat_clocks[k] += delta * beats[k] / 60.0
			_mat_materials[k].set_shader_parameter("beat_clock", _mat_clocks[k])
			_mat_materials[k].set_shader_parameter("sway_clock", _sway_clock)
		_move_mat_polyps(delta)
	if _water != null and _frames_until_shot < 0:
		_water.advance(delta)
	_update_particles(delta)
	if _running_time and speed_opt.selected != 0:
		controller.advance_snails(delta)
		_place_snails()
		controller.update_urchin_multimesh(_urchin_instance.multimesh)
	if _frames_until_shot > 0:
		# Wait for queued fast-forwarding and the fine rock mesh before counting down
		if controller.is_busy() or controller.is_visual_pending():
			return
		_frames_until_shot -= 1
		if _frames_until_shot == 0 and _screenshot_path != "":
			var img := get_viewport().get_texture().get_image()
			img.save_png(_screenshot_path)
			get_tree().quit()
		return
	if _running_time:
		var idx := clampi(speed_opt.selected, 0, SPEED_RATES.size() - 1)
		var rate := SPEED_RATES[idx]
		var quantum := SPEED_QUANTA[idx]
		if rate > 0.0 and quantum > 0.0:
			# Steps run on the simulation thread; if it can't keep up, time-lapse slows down
			# instead of the frame rate (the backlog is capped).
			_sim_accum_s = minf(_sim_accum_s + delta * rate, quantum * MAX_STEPS_PER_JOB)
			var steps := mini(int(_sim_accum_s / quantum), MAX_STEPS_PER_JOB)
			if steps > 0 and controller.request_advance(steps, quantum):
				_sim_accum_s -= steps * quantum
				_inflight_sim_s = steps * quantum
		# Smoothly update LED, directional light, water, caustics & god-rays every frame (no jerky jumps!)
		_apply_lighting(minf(delta * 8.0, 1.0))

func _on_feed_pinch_pressed() -> void:
	telem_label.text = controller.feed_pinch(0.10)

func _on_step7d_pressed() -> void:
	_long_job_label = controller.request_days(7.0)

func _on_step30d_pressed() -> void:
	_long_job_label = controller.request_days(30.0)

func _on_step90d_pressed() -> void:
	_long_job_label = controller.request_days(90.0)

func _on_save_pressed() -> void:
	_long_job_label = controller.save_checkpoint(ProjectSettings.globalize_path(CHECKPOINT_PATH))

func _on_load_pressed() -> void:
	if not FileAccess.file_exists(CHECKPOINT_PATH):
		status_label.text = "No saved checkpoint yet (%s)" % ProjectSettings.globalize_path(CHECKPOINT_PATH)
		return
	_tank_ready = false
	_sim_accum_s = 0.0
	_long_job_label = controller.load_checkpoint(ProjectSettings.globalize_path(CHECKPOINT_PATH))

func _on_rebuild_pressed() -> void:
	_rebuild_tank()

func _on_reseed_pressed() -> void:
	_seed += 1
	_rebuild_tank()

func _on_export_vtk_pressed() -> void:
	status_label.text = controller.export_vtk("outputs/godot_export")
