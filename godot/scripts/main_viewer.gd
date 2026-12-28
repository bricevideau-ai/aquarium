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
# What lives in the tank
var _stock: TankStock
var _ui: ViewerUi
var _coral_page: CoralPage
var _coral_tool: CoralTool
var _rock_tool: RockTool
var _pump_tool: PumpTool
var _snails: SnailView
var _animals: AnimalView
var _corals: StonyCoralView
var _mats: MatCoralView
var _seed: int = 42
# Thin-neck rock cutoffs in mm (simulated neck, drawn neck, full pit depth), as in
# reef_procgen::RockAttachment. Used by the next build.
var _rock_attachment_mm := Vector3(8.0, 1.6, 5.0)
var _running_time: bool = true
var _screenshot_path: String = ""
var _frames_until_shot: int = -1
var _init_fast_forward_days: float = 0.0
var _sim_accum_s: float = 0.0
var _sim_since_mesh_refresh_s: float = 0.0
var _current_light_m: float = 1.0
# The simulation runs on a background thread (ReefController). These track what was asked of it.
var _tank_ready: bool = false
# The panel follows the tank being built, instead of the tank the panel
var _syncs_after_build := false
# What the panel was set to before a tank that brought its own settings
var _own_settings := {}
var _inflight_sim_s: float = 0.0
var _long_job_label: String = ""
var _noted := ""
var _noted_until_ms := 0
# The left button turns the camera, and picks if the mouse stays where it was pressed
const CLICK_PX := 5.0
var _pressed_at := Vector2.ZERO
# The mouse has moved over the tank since the last frame
var _hovering := false
# Where a rock is being dragged to, done once a frame
var _dragged_to := Vector2.INF
const MAX_STEPS_PER_JOB: int = 24
const CHECKPOINT_PATH := "user://tank.reef"

# Sim seconds per real second matching SpeedOpt indices:
# 0: Pause | 1: 1x Real Time | 2: 1 min/s (60x) | 3: 1 hr/s (3600x) | 4: 1 day/s (86400x)
const SPEED_RATES: Array[float] = [0.0, 1.0, 60.0, 3600.0, 86400.0]
const SPEED_QUANTA: Array[float] = [0.0, 1.0, 5.0, 120.0, 3600.0]

var _reef_shader_mat: ShaderMaterial
var _pebble_shader_mat: ShaderMaterial
## Whether nori was given on the command line
var _nori_asked := false
## Whether days between two scrapings of the back glass were given there
var _scrape_asked := false
var _bed_shader_mat: ShaderMaterial
var _water_shader_mat: ShaderMaterial
var _godray_shader_mat: ShaderMaterial
# Live GPU water (LES flow, surface ripples, caustics); null when compute is unavailable.
var _water: WaterMotion
var _snow: GPUParticles3D
var _flow_refine: int = 0
var _water_warmup_s: float = 3.0
var _init_load_path: String = ""
var _init_pumps_path: String = ""
var _init_pump_turns: float = 0.0
# Films the tank if the command line asks for it
var _film := TankFilm.new(self)
# Wave box amplitude at the end walls (mm); 0 = none
var _wavebox_mm: float = 0.0
const WAVEBOX_DEFAULT_MM: float = 4.0
var _cut: SectionCut
var _lamps: LampPanel
# The Sargassum: one mesh, bent on the GPU by the live water
var _plant_instance := MeshInstance3D.new()
var _plant_mat: ShaderMaterial
var _plant_sway := PlantSway.new()
var _plant_revision: int = 0
var _hair := MultiMeshInstance3D.new()
var _hair_mat := ShaderMaterial.new()
var _hair_revision: int = 0
var _light: ReefLight
var _fog: FogVolume
var _frame: TankFrame
# The view was given on the command line
var _view_asked := false

func _ready() -> void:
	_frame = TankFrame.new($TankRoot)
	_stock = TankStock.new(controller)
	_stock.changed.connect(_on_stock_changed)
	_ui = ViewerUi.new()
	hud_root.add_child(_ui)
	_lamps = LampPanel.new(controller)
	_ui.pages["Care"].add_child(_lamps)
	_light = ReefLight.new(sun_light, reef_spot_light, $FillLight,
		led_emitter_mesh.get_surface_override_material(0) as StandardMaterial3D, $WorldEnvironment.environment,
		controller.ready_lamps()[0]["flux"])
	_fog = ReefLight.make_haze()
	$TankRoot.add_child(_fog)
	_setup_materials()
	_setup_particles_multimesh()
	_setup_ui()
	_parse_cmdline_args()
	_setup_pumps()
	_setup_water_motion()
	if _init_load_path != "":
		# Resume a saved tank instead of building one (--load path.reef)
		_long_job_label = controller.load_checkpoint(_init_load_path)
	else:
		_rebuild_tank()
	if _init_fast_forward_days > 0.0 and _init_load_path == "":
		# Queued after the build on the simulation thread; a loaded tank gets it once it is there
		_long_job_label = controller.request_days(_init_fast_forward_days)
	add_child(_film)
	if _film.path != "":
		hud_root.visible = false
		_film.make(orbit_camera)

## Whether the tank is there and nothing is being computed that will change its looks.
func is_settled() -> bool:
	return _tank_ready and _long_job_label == "" and not controller.is_visual_pending()

## Whether building or loading one has failed.
func has_no_tank() -> bool:
	return not _tank_ready and _long_job_label == ""

## The water that moves on the GPU, or null.
func live_water() -> WaterMotion:
	return _water

func _on_stock_changed(group: String, telemetry: String) -> void:
	_ui.telemetry.text = telemetry
	match group:
		"snail": _snails.place(_ui.nori_spin.value)
		"urchin": _animals.place_urchins()
		"cucumber": _animals.place_cucumbers()
		"shrimp": _animals.place_shrimps(0.0, _current_light_m)
		"fish": _animals.place_fishes(0.0)
		"stony":
			if _tank_ready:
				_corals.refresh()
		"mat":
			if _tank_ready:
				_mats.refresh()

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_H:
			hud_root.visible = not hud_root.visible
		elif event.keycode == KEY_ESCAPE:
			_coral_tool.stop()
	if not _tank_ready:
		return
	if _ui.tab == "Landscape":
		_lay_rocks(event)
		return
	if _ui.tab != "Corals" or _rock_tool.waiting:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.shift_pressed:
		if event.pressed:
			_pressed_at = event.position
		elif event.position.distance_to(_pressed_at) < CLICK_PX:
			var ray := _ray(event.position)
			_coral_tool.click(ray[0], ray[1])
	elif event is InputEventMouseMotion and event.button_mask == 0:
		_hovering = true

func _lay_rocks(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if not event.pressed:
			_rock_tool.let_go()
		elif not event.shift_pressed:
			_pressed_at = event.position
			var ray := _ray(event.position)
			if _rock_tool.press(ray[0], ray[1]):
				orbit_camera.let_go()
	elif event is InputEventMouseMotion and _rock_tool.holding():
		if _rock_tool.dragging or event.position.distance_to(_pressed_at) > CLICK_PX:
			_dragged_to = event.position

## Ray into the tank under a point of the screen: from where, and which way. Of a reef that is cut
## open it starts at the cut.
func _ray(at: Vector2) -> Array[Vector3]:
	var from := orbit_camera.project_ray_origin(at)
	var dir := orbit_camera.project_ray_normal(at)
	if _cut.active():
		var p := _cut.plane()
		var axis := 2 if p["along_x"] else 0
		var beyond: float = (from[axis] - float(p["pos"])) * float(p["sign"])
		if beyond > 0.0 and dir[axis] * float(p["sign"]) < 0.0:
			from += dir * (beyond / absf(dir[axis]))
	return [from, dir]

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
					_ui.flow_slider.value = v
					i += 1
			"--pumps":
				# TOML file with the settings of each pump, such as the tank.toml of a run
				if i + 1 < args.size():
					_init_pumps_path = args[i + 1]
					i += 1
			"--pump-turns":
				# Seconds that each pump runs before the next takes over, 0 = both run all the time
				if i + 1 < args.size():
					_init_pump_turns = float(args[i + 1])
					i += 1
			"--overlay":
				if i + 1 < args.size():
					_ui.overlay_opt.select(int(args[i + 1]))
					i += 1
			"--bed":
				if i + 1 < args.size():
					_ui.bed_opt.select(int(args[i + 1]))
					i += 1
			"--cut":
				# --cut side,depth: cut the reef open from front/back/left/right, depth 0-1
				if i + 1 < args.size():
					var c := args[i + 1].split(",")
					_cut.set_cut(c[0], float(c[1]) if c.size() > 1 else -1.0)
					i += 1
			"--tank":
				# One laid out after a real tank: euphyllia-garden
				if i + 1 < args.size():
					var k := controller.showcases().find(args[i + 1])
					if k >= 0:
						_ui.preset_opt.select(ViewerUi.SHOWCASE + k)
					i += 1
			"--preset":
				if i + 1 < args.size():
					_ui.preset_opt.select(int(args[i + 1]))
					i += 1
			"--days":
				if i + 1 < args.size():
					_init_fast_forward_days = float(args[i + 1])
					i += 1
			"--hide-flow":
				_ui.flow_toggle.button_pressed = false
				_ui.streamlines_toggle.button_pressed = false
			"--show-flow":
				_ui.flow_toggle.button_pressed = true
				_ui.streamlines_toggle.button_pressed = true
			"--load":
				if i + 1 < args.size():
					_init_load_path = args[i + 1]
					i += 1
			"--tab":
				# Panel to open: landscape, corals, animals, care or measure
				if i + 1 < args.size():
					var tab := args[i + 1].capitalize()
					if tab in ViewerUi.TABS:
						_ui.show_tab(tab)
					i += 1
			"--hide-hud":
				hud_root.visible = false
			"--closeup":
				orbit_camera.set_view(Vector3(0.28, 0.14, 0.24), 0.34, 0.16, 0.28)
				_view_asked = true
			"--view":
				# --view tx,ty,tz,distance,yaw,pitch (orbit camera, metres / radians)
				if i + 1 < args.size():
					var v := args[i + 1].split_floats(",")
					if v.size() == 6:
						orbit_camera.set_view(Vector3(v[0], v[1], v[2]), v[3], v[4], v[5])
						_view_asked = true
					i += 1
			"--fov":
				# Angle of view from top to bottom (degrees); a small one from afar is a tele lens
				if i + 1 < args.size():
					orbit_camera.fov = float(args[i + 1])
					i += 1
			"--closeup-cutaway":
				orbit_camera.set_view(Vector3(0.30, 0.08, 0.38), 0.24, 0.08, 0.14)
				_view_asked = true
			"--flow-refine":
				# Live GPU flow lattice: 1 = 1 cm (simulation grid), 2 = 5 mm
				if i + 1 < args.size():
					_flow_refine = int(args[i + 1])
					i += 1
			"--wavebox":
				# Wave box amplitude at the end walls in mm (single wave along the length)
				if i + 1 < args.size():
					_wavebox_mm = float(args[i + 1])
					_ui.wavebox_toggle.set_pressed_no_signal(_wavebox_mm > 0.0)
					i += 1
			"--water-warmup":
				# Seconds of live water to run before a screenshot
				if i + 1 < args.size():
					_water_warmup_s = float(args[i + 1])
					i += 1
			"--feed":
				if i + 1 < args.size():
					var f := float(args[i + 1])
					_ui.feed_slider.value = f
					i += 1
			"--rock-neck":
				# Cut rock lobes held by necks thinner than this (mm, 2-20)
				if i + 1 < args.size():
					_ui.rock_neck_spin.value = float(args[i + 1])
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
			"--fresh":
				_ui.fresh_toggle.set_pressed_no_signal(true)
			"--no-sargassum":
				_ui.plant_toggle.set_pressed_no_signal(false)
			"--night":
				_ui.night_toggle.set_pressed_no_signal(true)
			"--uv":
				# The UV lamp instead of moonlight at night
				# How much of it, in percent; all if no number follows
				var share := 1.0
				if i + 1 < args.size() and args[i + 1].is_valid_float():
					share = clampf(float(args[i + 1]) / 100.0, 0.0, 1.0)
					i += 1
				_lamps.set_uv_share(share)
			"--lamp":
				# reef-led, sun, sun-10m, or its violet, royal blue, cyan, green-yellow and red (µmol/s)
				if i + 1 < args.size():
					_lamps.ask(args[i + 1])
					i += 1
			"--zoanthus-mixed":
				_ui.mixed_toggle.set_pressed_no_signal(true)
			"--leather-cm":
				# How wide the leather corals put in are (Sarcophyton, Lobophytum, Sinularia)
				if i + 1 < args.size():
					_ui.leather_spin.set_value_no_signal(float(args[i + 1]))
					i += 1
			"--nori":
				if i + 1 < args.size():
					_ui.nori_spin.set_value_no_signal(float(args[i + 1]))
					_nori_asked = true
					i += 1
			"--wipe-glass":
				if i + 1 < args.size():
					_ui.wipe_spin.set_value_no_signal(float(args[i + 1]))
					_scrape_asked = true
					i += 1
			"--scrape-glass":
				if i + 1 < args.size():
					_ui.scrape_spin.set_value_no_signal(float(args[i + 1]))
					_scrape_asked = true
					i += 1
			_:
				# How many of an animal or coral, or how to film them
				if i + 1 < args.size() and (
						_stock.take_arg(args[i], args[i + 1]) or _film.take_arg(args[i], args[i + 1])):
					i += 1
		i += 1

func _setup_materials() -> void:
	_reef_shader_mat = ShaderMaterial.new()
	_reef_shader_mat.shader = load("res://shaders/reef_surface.gdshader")
	surface_mesh_instance.material_override = _reef_shader_mat

	_pebble_shader_mat = ShaderMaterial.new()
	_pebble_shader_mat.shader = load("res://shaders/coral_pebble.gdshader")
	sand_pebbles_multimesh.material_override = _pebble_shader_mat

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

	_snails = SnailView.new(
		controller, [trochus_multimesh, cerith_multimesh] as Array[MultiMeshInstance3D])
	_animals = AnimalView.new(controller, _stock.most("cucumber"))
	_corals = StonyCoralView.new(controller)
	_mats = MatCoralView.new(controller)
	for view: Node3D in [_snails, _animals, _corals, _mats]:
		$TankRoot.add_child(view)

	_plant_mat = ShaderMaterial.new()
	_plant_mat.shader = load("res://shaders/sargassum.gdshader")
	_plant_sway.material = _plant_mat
	_plant_instance.name = "Sargassum"
	_plant_instance.material_override = _plant_mat
	# It bends away from the mesh's own bounds
	_plant_instance.custom_aabb = TankFrame.ROOM
	$TankRoot.add_child(_plant_instance)
	_hair_mat.shader = load("res://shaders/hair_algae.gdshader")
	# Before the water surface and the panes in front of it
	_hair_mat.render_priority = -1
	_hair.name = "HairAlgae"
	_hair.material_override = _hair_mat
	_hair.custom_aabb = TankFrame.ROOM
	_hair.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	$TankRoot.add_child(_hair)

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
	_ui.wavebox_toggle.text = "Wave box (standing wave, %.0f mm)" % WAVEBOX_DEFAULT_MM
	_ui.wavebox_toggle.toggled.connect(func(b):
		_wavebox_mm = WAVEBOX_DEFAULT_MM if b else 0.0
		_apply_wavebox()
		if _tank_ready:
			_refresh_meshes())
	_ui.plant_toggle.toggled.connect(func(b):
		_ui.telemetry.text = controller.set_sargassum(b)
		if _tank_ready:
			_refresh_plant())
	_ui.nori_spin.value_changed.connect(func(v): controller.set_daily_nori_grams(v))
	_ui.scrape_spin.value_changed.connect(func(v): controller.set_scrape_back_glass_days(v))
	_ui.wipe_spin.value_changed.connect(func(v): controller.set_wipe_glass_days(v))
	_ui.skimmer_spin.value_changed.connect(func(v): controller.set_skimmer_lph(v))
	_ui.surface_skimmer_spin.value_changed.connect(func(v): controller.set_surface_skimmer_lph(v))
	_ui.refugium_btn.pressed.connect(func():
		var size := _ui.refugium_size
		_long_job_label = controller.set_refugium(
			0.01 * Vector3(size[0].value, size[2].value, size[1].value),
			_ui.refugium_spin.value, _ui.refugium_night.button_pressed))
	_ui.switch_btn.pressed.connect(func():
		_long_job_label = "Going to the other tank..."
		controller.switch_tanks())
	for spin: SpinBox in [_ui.change_spin, _ui.change_days_spin, _ui.salt_spin, _ui.lime_spin, _ui.two_part_spin]:
		spin.value_changed.connect(func(_v): _send_water_care())
	_ui.mixed_toggle.toggled.connect(func(on): controller.set_zoanthus_mixed(on))
	_ui.leather_spin.value_changed.connect(func(v): controller.set_leather_cm(v))
	_ui.rock_neck_spin.value = _rock_attachment_mm.x
	_ui.rock_neck_spin.value_changed.connect(func(v): _rock_attachment_mm.x = v)
	_cut = SectionCut.new(controller, _ui.bed_opt, _reef_shader_mat, _bed_shader_mat, _fog)
	$TankRoot.add_child(_cut)
	_setup_corals()
	_setup_rocks()
	_ui.pages["Animals"].add_child(AnimalPage.new(_stock))
	_ui.tab_changed.connect(func(tab):
		if tab != "Corals":
			_coral_page.pick(-1)
			_coral_tool.leave()
		if tab == "Landscape":
			_rock_tool.open()
		else:
			_rock_tool.close()
		if tab != "Care":
			_ui.pumps_toggle.button_pressed = false)

	_ui.feed_slider.value_changed.connect(func(v):
		_ui.telemetry.text = controller.set_daily_feed_grams(float(v)))
	_ui.feed_pinch_btn.pressed.connect(func(): _ui.telemetry.text = controller.feed_pinch(0.10))
	_ui.rebuild_btn.pressed.connect(_new_tank)
	_ui.reseed_btn.pressed.connect(func():
		_seed += 1
		_new_tank())
	_ui.days_asked.connect(func(days): _long_job_label = controller.request_days(days))
	_ui.save_asked.connect(_save)
	_ui.load_asked.connect(_load)
	_ui.export_btn.pressed.connect(func(): _note(controller.export_vtk("outputs/godot_export")))
	_ui.overlay_opt.item_selected.connect(func(_i): _refresh_meshes())
	_ui.bed_opt.item_selected.connect(func(_i): _refresh_meshes())
	_ui.back_glass_toggle.toggled.connect(func(_b): _refresh_meshes())
	_ui.clean_glass_toggle.toggled.connect(func(b):
		controller.set_clean_all_glass(b)
		_refresh_meshes())
	_ui.speed_opt.item_selected.connect(func(idx):
		_sim_accum_s = 0.0
		# Steady midday light when a day passes in a second, or it flashes
		if idx == 4:
			_ui.hold_midday_toggle.button_pressed = true)
	_ui.hold_midday_toggle.toggled.connect(func(b):
		if b:
			_ui.night_toggle.set_pressed_no_signal(false)
		_apply_lighting(1.0))
	_ui.night_toggle.toggled.connect(func(b):
		if b:
			_ui.hold_midday_toggle.set_pressed_no_signal(false)
		_apply_lighting(1.0))
	_lamps.changed.connect(func(): _apply_lighting(1.0))
	_lamps.settled.connect(func():
		# The view of the light on the rock follows
		if _tank_ready and _ui.overlay_opt.selected != 0:
			_refresh_meshes())
	_ui.particles_toggle.toggled.connect(func(b): particles_multimesh.visible = b and _snow == null)
	_ui.flow_toggle.toggled.connect(func(b): flow_vectors_instance.visible = b)
	_ui.streamlines_toggle.toggled.connect(func(b): streamlines_instance.visible = b)

func _setup_corals() -> void:
	_coral_page = CoralPage.new(_stock, _ui.mixed_toggle, _ui.leather_row)
	var page: VBoxContainer = _ui.pages["Corals"]
	page.add_child(_coral_page)
	page.add_child(HSeparator.new())
	page.add_child(_ui.plant_toggle)
	_coral_tool = CoralTool.new(controller, _stock)
	$TankRoot.add_child(_coral_tool)
	_ui.add_card(_coral_tool.card())
	_coral_page.picked.connect(func(entry, form): _coral_tool.pick(entry, form))
	_coral_tool.dropped.connect(func(): _coral_page.pick(-1))
	_coral_tool.like_asked.connect(func(entry, form): _coral_page.pick(entry, form))
	_coral_tool.rearranged.connect(func():
		_corals.refresh()
		_mats.refresh()
		_stock.count_again())

func _setup_rocks() -> void:
	_rock_tool = RockTool.new(controller, _stock, _coral_page, orbit_camera, _reef_shader_mat)
	$TankRoot.add_child(_rock_tool)
	_rock_tool.new_tank_box = _ui.new_tank_box
	_ui.rocks_box.add_child(_rock_tool.page())
	_ui.add_card(_rock_tool.card())
	_ui.add_bar(_rock_tool.bar())
	_rock_tool.shown.connect(func(on):
		for view: Node3D in [_snails, trochus_multimesh, cerith_multimesh, _animals, _corals, _mats, _plant_instance, _hair]:
			view.visible = not on
		if _tank_ready:
			if on and _ui.overlay_opt.selected != 0:
				# The draft holds no measurements
				_ui.overlay_opt.select(0)
				_refresh_meshes()
			else:
				_build_surface())
	_rock_tool.emptied.connect(func(on):
		for view: Node3D in [surface_mesh_instance, sand_pebbles_multimesh, bed_hardware_instance]:
			view.visible = not on)
	_rock_tool.asked.connect(func(new_tank):
		if new_tank:
			_stock.leave_corals_out()
			_rebuild_tank(true)
		else:
			_long_job_label = controller.draft_put_in()
		_rock_tool.wait())

## Show what is going on, or else what the mouse does, and the time in the tank.
func _show_status() -> void:
	if _long_job_label != "" and controller.is_busy():
		var done := int(controller.get_progress() * 100.0)
		_ui.say(_long_job_label if done == 0 else "%s %d%%" % [_long_job_label, done])
	elif Time.get_ticks_msec() < _noted_until_ms:
		_ui.say(_noted)
	else:
		var hints := {"Corals": _coral_tool, "Landscape": _rock_tool}
		_ui.say(hints[_ui.tab].hint() if _tank_ready and hints.has(_ui.tab) else "")
	var clock: Vector2 = controller.get_tank_clock() if _tank_ready else Vector2(-1.0, 0.0)
	_ui.show_clock(clock.x, clock.y)

## Say something for a few seconds.
func _note(text: String) -> void:
	_noted = text
	_noted_until_ms = Time.get_ticks_msec() + 6000

func _setup_pumps() -> void:
	_pump_tool = PumpTool.new(controller, _ui)
	$TankRoot.add_child(_pump_tool)
	_ui.add_card(_pump_tool.card())
	if _init_pumps_path != "":
		_pump_tool.read(_init_pumps_path)
	else:
		_pump_tool.set_flow(_ui.flow_slider.value)
	if _init_pump_turns > 0.0:
		_pump_tool.set_turns(_init_pump_turns)
	# Solves the flow again on the simulation thread; life and chemistry go on as they are
	_pump_tool.settled.connect(func(pumps): _long_job_label = controller.update_pumps(pumps))

func _new_tank() -> void:
	if _rock_tool.active:
		_rock_tool.drop()
	_stock.leave_corals_out()
	_rebuild_tank()

## `with_draft`: with the rocks that were laid by hand.
func _rebuild_tank(with_draft := false) -> void:
	# Baking aquascape, LBM+Darcy flow and 5-band PAR run on the simulation thread;
	# _on_tank_ready() finishes the scene when poll_sim() reports "built".
	_tank_ready = false
	_sim_accum_s = 0.0
	var showcase := _ui.preset_opt.selected >= ViewerUi.SHOWCASE
	var fresh := not showcase and _ui.fresh_toggle.button_pressed
	if not showcase and not _own_settings.is_empty():
		_restore_settings()
	if showcase:
		_own_settings.merge(_settings())
	elif fresh:
		_own_settings = _stock_settings()
	controller.set_fresh_start(fresh)
	_long_job_label = controller.build_tank(
		_ui.preset_opt.selected,
		_seed,
		_pump_tool.pumps,
		_ui.clean_glass_toggle.button_pressed,
		_rock_attachment_mm,
		with_draft
	)
	if showcase:
		# It comes with its corals, its food and its lamps
		_syncs_after_build = true
		return
	# Queued behind the build, so they apply to the new tank
	if fresh:
		# It starts empty and unfed
		controller.set_scrape_back_glass_days(_ui.scrape_spin.value)
		controller.set_wipe_glass_days(_ui.wipe_spin.value)
		controller.set_skimmer_lph(_ui.skimmer_spin.value)
		controller.set_surface_skimmer_lph(_ui.surface_skimmer_spin.value)
		_send_water_care()
		_lamps.send_to_new_tank()
		_syncs_after_build = true
		return
	controller.set_daily_feed_grams(float(_ui.feed_slider.value))
	controller.set_daily_nori_grams(_ui.nori_spin.value)
	controller.set_scrape_back_glass_days(_ui.scrape_spin.value)
	controller.set_wipe_glass_days(_ui.wipe_spin.value)
	controller.set_skimmer_lph(_ui.skimmer_spin.value)
	controller.set_surface_skimmer_lph(_ui.surface_skimmer_spin.value)
	_send_water_care()
	controller.set_zoanthus_mixed(_ui.mixed_toggle.button_pressed)
	controller.set_leather_cm(_ui.leather_spin.value)
	_lamps.send_to_new_tank()
	_stock.stock_all()
	if not _ui.plant_toggle.button_pressed:
		controller.set_sargassum(false)

func _send_water_care() -> void:
	controller.set_water_change(_ui.change_spin.value, _ui.change_days_spin.value, _ui.salt_spin.value)
	controller.set_dosing(_ui.lime_spin.value, _ui.two_part_spin.value)

## What was set in the panel, to go back to after a tank that brought its own.
func _settings() -> Dictionary:
	var out := _stock_settings()
	out[_ui.scrape_spin] = _ui.scrape_spin.value
	out[_ui.wipe_spin] = _ui.wipe_spin.value
	out[_ui.skimmer_spin] = _ui.skimmer_spin.value
	out[_ui.surface_skimmer_spin] = _ui.surface_skimmer_spin.value
	out[_ui.change_spin] = _ui.change_spin.value
	out[_ui.change_days_spin] = _ui.change_days_spin.value
	out[_ui.salt_spin] = _ui.salt_spin.value
	out[_ui.lime_spin] = _ui.lime_spin.value
	out[_ui.two_part_spin] = _ui.two_part_spin.value
	out[_ui.clean_glass_toggle] = _ui.clean_glass_toggle.button_pressed
	out["lamp"] = _lamps.spectrum()
	out["pumps"] = _pump_tool.pumps
	return out

## The part of `_settings` that lives in the tank and feeds it.
func _stock_settings() -> Dictionary:
	var out := {}
	for control: Range in [_ui.feed_slider, _ui.nori_spin]:
		out[control] = control.value
	out[_ui.plant_toggle] = _ui.plant_toggle.button_pressed
	out["counts"] = _stock.counts.duplicate()
	return out

func _restore_settings() -> void:
	for key: Variant in _own_settings:
		if key is Range:
			key.set_value_no_signal(_own_settings[key])
		elif key is BaseButton:
			key.set_pressed_no_signal(_own_settings[key])
	_stock.counts = _own_settings["counts"]
	_stock.leave_corals_out()
	if _own_settings.has("lamp"):
		_lamps.set_spectrum(_own_settings["lamp"])
		_ui.flow_slider.max_value = ViewerUi.MAX_FLOW_LPH
		_pump_tool.set_pumps(_own_settings["pumps"])
	_own_settings = {}
	_ui.show_values()

func _on_tank_ready() -> void:
	_tank_ready = true
	var settings: Dictionary = controller.get_tank_settings()
	_ui.show_refugium(float(settings.get("refugium_lph", 0.0)), bool(settings.get("is_refugium", false)))
	var frame: Dictionary = controller.tank_frame()
	_reef_shader_mat.set_shader_parameter("bright_back", 1.0 if frame.get("bright_back", false) else 0.0)
	if _frame.fit(frame):
		_cut.apply()
		_light.reach(TankFrame.wider())
		# There is more water to look through, and more light on it; the reef should stay as clear
		(_fog.material as FogMaterial).density = ReefLight.HAZE / pow(maxf(TankFrame.wider(), 1.0), 2.0)
		if not _view_asked:
			orbit_camera.show_tank()
	_light.expose_for(_lamps.spectrum() if not TankFrame.usual() else _lamps.usual_spectrum())
	# In a wide tank the camera stands too far off to see the shadows of single grains
	sand_pebbles_multimesh.cast_shadow = (GeometryInstance3D.SHADOW_CASTING_SETTING_ON if TankFrame.wider() <= 1.5
		else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
	_plant_sway.set_rock(controller.rock_distance_grid())
	_plant_revision = -1
	_ui.summary.text = controller.get_summary()
	_ui.telemetry.text = controller.get_telemetry()
	sand_pebbles_multimesh.multimesh = controller.build_sand_pebble_multimesh(9000, _ui.bed_opt.selected != 0)
	if _stock.asked("mat"):
		controller.set_zoanthus_mixed(_ui.mixed_toggle.button_pressed)
		controller.set_leather_cm(_ui.leather_spin.value)
	_stock.stock_asked()
	if _nori_asked:
		_nori_asked = false
		controller.set_daily_nori_grams(_ui.nori_spin.value)
	if _scrape_asked:
		_scrape_asked = false
		controller.set_scrape_back_glass_days(_ui.scrape_spin.value)
		controller.set_wipe_glass_days(_ui.wipe_spin.value)
	_snails.build()
	_animals.build()
	_corals.forget()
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
		_note("Wave box: %.1f mm standing wave, period %.2f s" % [
			float(wave["amplitude_m"]) * 1000.0, float(wave["period_s"])])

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
		if TankFrame.wider() > 1.5:
			# The finer lattice would have too many cells to keep up with the clock
			refine = 1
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
		var pm := ShaderMaterial.new()
		pm.shader = load("res://shaders/marine_snow.gdshader")
		_snow.process_material = pm
		_snow.draw_pass_1 = particles_multimesh.multimesh.mesh
		$TankRoot.add_child(_snow)
		_ui.particles_toggle.toggled.connect(func(b): _snow.visible = b)
	_snow.visibility_aabb = TankFrame.ROOM.grow(0.05)
	_snow.visible = _ui.particles_toggle.button_pressed
	_snow.restart()
	particles_multimesh.visible = false

func _make_water_surface_mesh() -> PlaneMesh:
	var m := PlaneMesh.new()
	m.size = Vector2(TankFrame.size.x - 0.004, TankFrame.size.z - 0.004)
	m.subdivide_width = roundi(500.0 * m.size.x)
	m.subdivide_depth = roundi(500.0 * m.size.y)
	return m

## Sync the HUD controls to a tank loaded from a checkpoint without re-triggering their handlers.
func _sync_controls_to_tank() -> void:
	var s: Dictionary = controller.get_tank_settings()
	if s.is_empty():
		return
	_ui.feed_slider.set_value_no_signal(float(s["feed_g_per_day"]))
	# The slider has to reach the flow before it can show it
	var flow: float = controller.judge_pumps(controller.get_pumps())["flow_lph"]
	_ui.flow_slider.max_value = maxf(ViewerUi.MAX_FLOW_LPH, flow)
	_pump_tool.meet_tank()
	_stock.count_again()
	_lamps.meet_loaded_tank()
	if not _nori_asked:
		_ui.nori_spin.set_value_no_signal(float(s.get("nori_g_per_day", 0.0)))
	if not _scrape_asked:
		_ui.scrape_spin.set_value_no_signal(float(s.get("scrape_back_glass_days", 0.0)))
		_ui.wipe_spin.set_value_no_signal(float(s.get("wipe_glass_days", 0.0)))
	_ui.change_spin.set_value_no_signal(float(s.get("water_change_percent", 0.0)))
	_ui.change_days_spin.set_value_no_signal(float(s.get("water_change_days", 7.0)))
	_ui.salt_spin.set_value_no_signal(float(s.get("water_change_kh", 7.0)))
	_ui.lime_spin.set_value_no_signal(float(s.get("limewater_percent", 0.0)))
	_ui.two_part_spin.set_value_no_signal(float(s.get("two_part_dkh", 0.0)))
	_ui.skimmer_spin.set_value_no_signal(float(s.get("skimmer_lph", 0.0)))
	_ui.surface_skimmer_spin.set_value_no_signal(float(s.get("surface_skimmer_lph", 0.0)))
	if not _stock.asked("mat"):
		_ui.mixed_toggle.set_pressed_no_signal(bool(s.get("zoanthus_mixed", false)))
		_ui.leather_spin.set_value_no_signal(float(s.get("leather_cm", 7.0)))
	_ui.clean_glass_toggle.set_pressed_no_signal(bool(s["clean_back_glass"]))
	_ui.plant_toggle.set_pressed_no_signal(bool(s.get("sargassum", false)))
	_ui.fresh_toggle.set_pressed_no_signal(bool(s.get("fresh", false)))
	_wavebox_mm = float(s.get("wavebox_mm", 0.0))
	_ui.wavebox_toggle.set_pressed_no_signal(_wavebox_mm > 0.0)
	_ui.preset_opt.select(int(s["preset"]))
	_seed = int(s["seed"])
	_rock_attachment_mm = s["rock_attachment_mm"]
	_ui.rock_neck_spin.set_value_no_signal(_rock_attachment_mm.x)

## Pick up finished simulation-thread jobs (called every frame).
func _poll_sim() -> void:
	while true:
		var ev: String = controller.poll_sim()
		if ev == "":
			break
		if ev.begins_with("error"):
			_long_job_label = ""
			_note(ev)
			_rock_tool.finish()
			continue
		match ev:
			"built":
				_long_job_label = ""
				_rock_tool.finish()
				if _syncs_after_build:
					_syncs_after_build = false
					_sync_controls_to_tank()
				_on_tank_ready()
			"rearranged":
				_long_job_label = ""
				_rock_tool.finish()
				_on_tank_ready()
			"refugium", "switched":
				_long_job_label = ""
				_sync_controls_to_tank()
				_on_tank_ready()
			"loaded":
				_long_job_label = ""
				_rock_tool.finish()
				_sync_controls_to_tank()
				_on_tank_ready()
				if _init_fast_forward_days > 0.0:
					_long_job_label = controller.request_days(_init_fast_forward_days)
					_init_fast_forward_days = 0.0
			"flow":
				_long_job_label = ""
				_ui.summary.text = controller.get_summary()
				_ui.telemetry.text = controller.get_telemetry()
				_refresh_meshes()
				_start_water_motion()
			"followed":
				_ui.summary.text = controller.get_summary()
				_refresh_meshes()
			"days":
				_long_job_label = ""
				_ui.summary.text = controller.get_summary()
				_ui.telemetry.text = controller.get_telemetry()
				_refresh_meshes()
			"visual":
				# Fine eroded rock surface finished meshing on its helper thread
				_refresh_meshes()
			"saved":
				_long_job_label = ""
				_note("Saved to %s" % ProjectSettings.globalize_path(CHECKPOINT_PATH))
			"advanced":
				_ui.telemetry.text = controller.get_telemetry()
				_animals.place_cucumbers()
				_sim_since_mesh_refresh_s += _inflight_sim_s
				_inflight_sim_s = 0.0
				# Refresh biology & sand cutaway meshes only when meaningful sim time has passed (>= 15 min)
				if _sim_since_mesh_refresh_s >= 900.0:
					_sim_since_mesh_refresh_s = 0.0
					_refresh_meshes()

func _apply_lighting(blend: float) -> void:
	var target := _target_light_multiplier()
	_current_light_m = lerpf(_current_light_m, target, clampf(blend, 0.0, 1.0))
	var surf_is_overlay := _ui.overlay_opt.selected != 0
	var lm := _current_light_m
	_reef_shader_mat.set_shader_parameter("light_intensity", lm)
	_pebble_shader_mat.set_shader_parameter("light_intensity", lm)
	_plant_mat.set_shader_parameter("light_intensity", lm)
	_godray_shader_mat.set_shader_parameter("intensity", 0.065 if not surf_is_overlay else 0.0)
	_snails.light(lm)
	_animals.light(lm)
	_corals.light(lm)
	_mats.light(lm)
	_light.shine(lm, _lamps.uv_share(), _lamps.spectrum())

func _target_light_multiplier() -> float:
	if _ui.night_toggle.button_pressed:
		return ReefLight.NIGHT
	if _screenshot_path != "" or _ui.hold_midday_toggle.button_pressed:
		return 1.0
	# Map photoperiod (0.003 night .. 1.0 midday) with gentle moonlight floor so reef stays legible
	return clampf(controller.get_light_multiplier(), ReefLight.NIGHT, 1.0)

func _refresh_meshes() -> void:
	var surf_is_overlay := _ui.overlay_opt.selected != 0
	var bed_is_overlay := _ui.bed_opt.selected != 0
	_reef_shader_mat.set_shader_parameter("overlay_mode", surf_is_overlay)
	_bed_shader_mat.set_shader_parameter("overlay_mode", bed_is_overlay)
	var fine: bool = controller.get_tank_settings()["fine_sand"]
	_reef_shader_mat.set_shader_parameter("fine_sand", fine)
	_bed_shader_mat.set_shader_parameter("fine_sand", fine)

	var agit := controller.get_surface_agitation_norm()
	_water_shader_mat.set_shader_parameter("agitation", agit)
	_reef_shader_mat.set_shader_parameter("caustic_speed", 0.55 + agit * 0.75)
	_pebble_shader_mat.set_shader_parameter("caustic_speed", 0.55 + agit * 0.75)
	_apply_lighting(1.0)

	sand_pebbles_multimesh.visible = not surf_is_overlay and not (_rock_tool.drawn() and _rock_tool.from_empty)
	# Re-seat the pebbles on the live sand surface (same pebbles, new heights and films); the
	# grains against the glass are left out when the cutaway shows data
	sand_pebbles_multimesh.multimesh = controller.build_sand_pebble_multimesh(9000, bed_is_overlay)
	_snails.place(_ui.nori_spin.value)
	_stock.count_again()

	_animals.place_urchins()
	_animals.place_cucumbers()
	var trail: Image = controller.grazing_trail_image()
	_reef_shader_mat.set_shader_parameter(
		"grazed_glass", ImageTexture.create_from_image(trail) if trail != null else null)

	_build_surface()
	bed_hardware_instance.mesh = controller.build_tank_hardware_and_bed_mesh(_ui.bed_opt.selected)
	_cut.refresh(_ui.bed_opt.selected)
	_refresh_plant()
	_corals.refresh()
	_mats.refresh()
	_coral_tool.refresh()
	flow_vectors_instance.mesh = controller.build_flow_vectors_mesh(4)
	flow_vectors_instance.visible = _ui.flow_toggle.button_pressed
	streamlines_instance.mesh = controller.build_streamlines_mesh()
	streamlines_instance.visible = _ui.streamlines_toggle.button_pressed
	particles_multimesh.visible = _ui.particles_toggle.button_pressed and _snow == null
	_update_legend()

func _build_surface() -> void:
	surface_mesh_instance.mesh = controller.build_surface_mesh(
		_ui.overlay_opt.selected, _ui.back_glass_toggle.button_pressed, _ui.bed_opt.selected != 0)
	_hair.visible = _ui.overlay_opt.selected == 0 and not _rock_tool.drawn()
	var glass: bool = _ui.back_glass_toggle.button_pressed
	var rev := controller.hair_algae_revision() * 2 + int(glass)
	if rev != _hair_revision:
		_hair_revision = rev
		_hair.multimesh = controller.build_hair_algae(glass)

func _update_legend() -> void:
	var legend := OverlayLegend.pick(_ui.overlay_opt.selected, _ui.bed_opt.selected,
		_ui.streamlines_toggle.button_pressed or _ui.flow_toggle.button_pressed, _cut.active())
	_ui.show_legend(legend)

func _update_particles(delta: float) -> void:
	if not particles_multimesh.visible or particles_multimesh.multimesh == null:
		return
	var positions := controller.advance_flow_particles(delta)
	var mm := particles_multimesh.multimesh
	var count := mini(positions.size(), mm.instance_count)
	var cut := _cut.active()
	var p := _cut.plane()
	var axis := 2 if p["along_x"] else 0
	var hidden := Basis.from_scale(Vector3.ZERO)
	for i in count:
		var gone: bool = cut and (positions[i][axis] - float(p["pos"])) * float(p["sign"]) > 0.0
		mm.set_instance_transform(i, Transform3D(hidden if gone else Basis.IDENTITY, positions[i]))

func _process(delta: float) -> void:
	_poll_sim()
	_show_status()
	if not _tank_ready:
		return
	if _ui.tab == "Landscape":
		if _dragged_to != Vector2.INF:
			var to := _ray(_dragged_to)
			_dragged_to = Vector2.INF
			_rock_tool.drag(to[0], to[1])
		_rock_tool.work()
	if _hovering and _ui.tab == "Corals":
		_hovering = false
		var ray := _ray(get_viewport().get_mouse_position())
		_coral_tool.hover(ray[0], ray[1])
	if _cut.dirty:
		_cut.refresh(_ui.bed_opt.selected)
		_update_legend()
	_animals.place_shrimps(delta, _current_light_m)
	_animals.place_fishes(delta)
	_mats.move(delta, _current_light_m)
	_corals.move(delta)
	if _water != null and _water.is_ready:
		_water.follow(controller.poll_live_shape(_water.refine))
	if _water != null and _frames_until_shot < 0:
		_water.advance(delta)
	_update_particles(delta)
	if _running_time and _ui.speed_opt.selected != 0:
		controller.advance_snails(delta)
		_snails.place(_ui.nori_spin.value)
		_animals.place_urchins()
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
		var idx := clampi(_ui.speed_opt.selected, 0, SPEED_RATES.size() - 1)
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

func _save() -> void:
	_long_job_label = controller.save_checkpoint(ProjectSettings.globalize_path(CHECKPOINT_PATH))

func _load() -> void:
	if not FileAccess.file_exists(CHECKPOINT_PATH):
		_note("Nothing saved yet (%s)" % ProjectSettings.globalize_path(CHECKPOINT_PATH))
		return
	_tank_ready = false
	_sim_accum_s = 0.0
	_long_job_label = controller.load_checkpoint(ProjectSettings.globalize_path(CHECKPOINT_PATH))
