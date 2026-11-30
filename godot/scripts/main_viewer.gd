extends Node3D
## Interactive Godot 4 Phase 0-2 viewer with PBR limestone/CCA/caustics shaders,
## rippled air-water surface, Starphire rimless glass, 60fps flow particles, and Viridis colorbar.

@onready var controller: ReefController = $ReefController
@onready var surface_mesh_instance: MeshInstance3D = $TankRoot/SurfaceMesh
@onready var bed_hardware_instance: MeshInstance3D = $TankRoot/BedHardwareMesh
@onready var water_surface_instance: MeshInstance3D = $TankRoot/WaterSurface
@onready var god_rays_a: MeshInstance3D = $TankRoot/GodRaysA
@onready var god_rays_b: MeshInstance3D = $TankRoot/GodRaysB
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
@onready var particles_toggle: CheckBox = $HUD/Panel/VBox/Controls/ParticlesToggle
@onready var flow_toggle: CheckBox = $HUD/Panel/VBox/Controls/FlowVecToggle
@onready var streamlines_toggle: CheckBox = $HUD/Panel/VBox/Controls/StreamlinesToggle
@onready var back_glass_toggle: CheckBox = $HUD/Panel/VBox/Controls/BackGlassToggle
@onready var clean_glass_toggle: CheckBox = $HUD/Panel/VBox/Controls/CleanGlassToggle
@onready var legend_panel: PanelContainer = $HUD/LegendPanel
@onready var legend_title: Label = $HUD/LegendPanel/VBox/LegendTitle
@onready var legend_min: Label = $HUD/LegendPanel/VBox/Ticks/MinLbl
@onready var legend_mid: Label = $HUD/LegendPanel/VBox/Ticks/MidLbl
@onready var legend_max: Label = $HUD/LegendPanel/VBox/Ticks/MaxLbl

var _seed: int = 42
var _running_time: bool = true
var _screenshot_path: String = ""
var _frames_until_shot: int = -1
var _init_fast_forward_days: float = 0.0
var _mesh_refresh_accum: float = 0.0

var _reef_shader_mat: ShaderMaterial
var _bed_shader_mat: ShaderMaterial
var _water_shader_mat: ShaderMaterial
var _godray_shader_mat: ShaderMaterial

func _ready() -> void:
	_setup_materials()
	_setup_particles_multimesh()
	_setup_ui()
	_parse_cmdline_args()
	_rebuild_tank()
	if _init_fast_forward_days > 0.0:
		telem_label.text = controller.step_days(_init_fast_forward_days)
		_refresh_meshes()
	_update_particles(0.016)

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
			"--hide-hud":
				hud_root.visible = false
		i += 1

func _setup_materials() -> void:
	_reef_shader_mat = ShaderMaterial.new()
	_reef_shader_mat.shader = load("res://shaders/reef_surface.gdshader")
	surface_mesh_instance.material_override = _reef_shader_mat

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

	var vec_mat := StandardMaterial3D.new()
	vec_mat.vertex_color_use_as_albedo = true
	vec_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	flow_vectors_instance.material_override = vec_mat

	var stream_mat := StandardMaterial3D.new()
	stream_mat.vertex_color_use_as_albedo = true
	stream_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	streamlines_instance.material_override = stream_mat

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
	preset_opt.add_item("Central Bommie", 0)
	preset_opt.add_item("Twin Island Canyon", 1)
	preset_opt.add_item("Reef Slope Ledge", 2)

	overlay_opt.add_item("Surface: Natural + Live CCA", 0)
	overlay_opt.add_item("Surface: Peak PAR (umol/m^2/s)", 1)
	overlay_opt.add_item("Surface: Blue:Red Spectral Ratio", 2)
	overlay_opt.add_item("Surface: Near-Wall Flow Speed", 3)
	overlay_opt.add_item("Surface: Wall Shear Stress (log)", 4)
	overlay_opt.add_item("Surface: Boundary Layer DBL (mm)", 5)
	overlay_opt.add_item("Surface: Total CCA Cover (0-100%)", 6)

	bed_opt.add_item("Sand Cutaway: Natural + H2S Stain", 0)
	bed_opt.add_item("Sand Cutaway: Porewater O2 (mg/L)", 1)
	bed_opt.add_item("Sand Cutaway: Porewater pH", 2)
	bed_opt.add_item("Sand Cutaway: Porewater NO3 (mg/L)", 3)
	bed_opt.add_item("Sand Cutaway: Porewater H2S (mg/L)", 4)

	flow_slider.value = 320.0
	flow_val_label.text = "320 L/h"
	flow_slider.value_changed.connect(func(v): flow_val_label.text = "%d L/h" % int(v))
	flow_slider.drag_ended.connect(func(changed):
		if changed:
			_rebuild_tank()
	)
	preset_opt.item_selected.connect(func(_i): _rebuild_tank())
	overlay_opt.item_selected.connect(func(_i): _refresh_meshes())
	bed_opt.item_selected.connect(func(_i): _refresh_meshes())
	back_glass_toggle.toggled.connect(func(_b): _refresh_meshes())
	clean_glass_toggle.toggled.connect(func(b):
		controller.set_clean_all_glass(b)
		_refresh_meshes()
	)
	particles_toggle.toggled.connect(func(b): particles_multimesh.visible = b)
	flow_toggle.toggled.connect(func(b): flow_vectors_instance.visible = b)
	streamlines_toggle.toggled.connect(func(b): streamlines_instance.visible = b)

func _rebuild_tank() -> void:
	status_label.text = "Baking aquascape, LBM+Darcy flow, and 5-band PAR..."
	var summary := controller.build_tank(
		preset_opt.selected,
		_seed,
		float(flow_slider.value),
		clean_glass_toggle.button_pressed
	)
	status_label.text = summary
	telem_label.text = controller.get_telemetry()
	_refresh_meshes()

func _refresh_meshes() -> void:
	var surf_is_overlay := overlay_opt.selected != 0
	var bed_is_overlay := bed_opt.selected != 0
	_reef_shader_mat.set_shader_parameter("overlay_mode", surf_is_overlay)
	_bed_shader_mat.set_shader_parameter("overlay_mode", bed_is_overlay)

	var agit := controller.get_surface_agitation_norm()
	_water_shader_mat.set_shader_parameter("agitation", agit)
	_reef_shader_mat.set_shader_parameter("caustic_speed", 0.55 + agit * 0.75)

	# Keep natural lighting vivid during midday beauty shots & screenshots
	var light_m := 1.0 if _screenshot_path != "" else clampf(controller.get_light_multiplier(), 0.18, 1.0)
	_reef_shader_mat.set_shader_parameter("light_intensity", light_m)
	_water_shader_mat.set_shader_parameter("light_intensity", light_m)
	_godray_shader_mat.set_shader_parameter("intensity", 0.065 * light_m if not surf_is_overlay else 0.0)
	reef_spot_light.light_energy = 0.78 * light_m

	surface_mesh_instance.mesh = controller.build_surface_mesh(
		overlay_opt.selected,
		back_glass_toggle.button_pressed
	)
	bed_hardware_instance.mesh = controller.build_tank_hardware_and_bed_mesh(bed_opt.selected)
	flow_vectors_instance.mesh = controller.build_flow_vectors_mesh(4)
	flow_vectors_instance.visible = flow_toggle.button_pressed
	streamlines_instance.mesh = controller.build_streamlines_mesh()
	streamlines_instance.visible = streamlines_toggle.button_pressed
	particles_multimesh.visible = particles_toggle.button_pressed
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
				legend_title.text = "Sand Porewater H2S (mg/L)"
				legend_min.text = "0.0 (Clean)"
				legend_mid.text = "1.0"
				legend_max.text = "2.0+ (Toxic)"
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
	for i in count:
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, positions[i]))

func _process(delta: float) -> void:
	_update_particles(delta)
	if _frames_until_shot > 0:
		_frames_until_shot -= 1
		if _frames_until_shot == 0 and _screenshot_path != "":
			var img := get_viewport().get_texture().get_image()
			img.save_png(_screenshot_path)
			get_tree().quit()
		return
	if _running_time:
		telem_label.text = controller.step_minutes(delta * 120.0)
		_mesh_refresh_accum += delta
		if _mesh_refresh_accum >= 1.2:
			_mesh_refresh_accum = 0.0
			_refresh_meshes()

func _on_step7d_pressed() -> void:
	telem_label.text = controller.step_days(7.0)
	_refresh_meshes()

func _on_step30d_pressed() -> void:
	telem_label.text = controller.step_days(30.0)
	_refresh_meshes()

func _on_rebuild_pressed() -> void:
	_rebuild_tank()

func _on_reseed_pressed() -> void:
	_seed += 1
	_rebuild_tank()

func _on_export_vtk_pressed() -> void:
	status_label.text = controller.export_vtk("outputs/godot_export")
