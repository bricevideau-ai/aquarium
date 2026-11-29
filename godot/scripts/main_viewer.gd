extends Node3D
## Interactive Godot 4 Phase 0-1 viewer for the 96L Indo-Pacific Jaubert Reef Simulator.

@onready var controller: ReefController = $ReefController
@onready var surface_mesh_instance: MeshInstance3D = $TankRoot/SurfaceMesh
@onready var bed_hardware_instance: MeshInstance3D = $TankRoot/BedHardwareMesh
@onready var flow_vectors_instance: MeshInstance3D = $TankRoot/FlowVectors
@onready var streamlines_instance: MeshInstance3D = $TankRoot/Streamlines
@onready var status_label: Label = $HUD/Panel/VBox/StatusLabel
@onready var telem_label: Label = $HUD/Panel/VBox/TelemLabel
@onready var preset_opt: OptionButton = $HUD/Panel/VBox/Controls/PresetOpt
@onready var overlay_opt: OptionButton = $HUD/Panel/VBox/Controls/OverlayOpt
@onready var flow_slider: HSlider = $HUD/Panel/VBox/Controls/FlowRow/FlowSlider
@onready var flow_val_label: Label = $HUD/Panel/VBox/Controls/FlowRow/FlowVal
@onready var flow_toggle: CheckBox = $HUD/Panel/VBox/Controls/FlowVecToggle
@onready var streamlines_toggle: CheckBox = $HUD/Panel/VBox/Controls/StreamlinesToggle
@onready var back_glass_toggle: CheckBox = $HUD/Panel/VBox/Controls/BackGlassToggle

var _seed: int = 42
var _running_time: bool = true
var _screenshot_path: String = ""
var _frames_until_shot: int = -1

func _ready() -> void:
	_setup_materials()
	_setup_ui()
	_parse_cmdline_args()
	_rebuild_tank()

func _parse_cmdline_args() -> void:
	var args := OS.get_cmdline_user_args()
	var i := 0
	while i < args.size():
		match args[i]:
			"--screenshot":
				if i + 1 < args.size():
					_screenshot_path = args[i + 1]
					_frames_until_shot = 4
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
			"--preset":
				if i + 1 < args.size():
					preset_opt.select(int(args[i + 1]))
					i += 1
		i += 1

func _setup_materials() -> void:
	var surf_mat := StandardMaterial3D.new()
	surf_mat.vertex_color_use_as_albedo = true
	surf_mat.roughness = 0.85
	surf_mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	surface_mesh_instance.material_override = surf_mat

	var bed_mat := StandardMaterial3D.new()
	bed_mat.vertex_color_use_as_albedo = true
	bed_mat.roughness = 0.78
	bed_mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	bed_hardware_instance.material_override = bed_mat

	var vec_mat := StandardMaterial3D.new()
	vec_mat.vertex_color_use_as_albedo = true
	vec_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	flow_vectors_instance.material_override = vec_mat

	var stream_mat := StandardMaterial3D.new()
	stream_mat.vertex_color_use_as_albedo = true
	stream_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	streamlines_instance.material_override = stream_mat

func _setup_ui() -> void:
	preset_opt.add_item("Central Bommie", 0)
	preset_opt.add_item("Twin Island Canyon", 1)
	preset_opt.add_item("Reef Slope Ledge", 2)

	overlay_opt.add_item("Natural Rock & Sand", 0)
	overlay_opt.add_item("Peak PAR (umol/m^2/s)", 1)
	overlay_opt.add_item("Blue:Red Spectral Ratio", 2)
	overlay_opt.add_item("Near-Wall Flow Speed", 3)
	overlay_opt.add_item("Wall Shear Stress (log)", 4)
	overlay_opt.add_item("Boundary Layer DBL (mm)", 5)

	flow_slider.value = 320.0
	flow_val_label.text = "320 L/h"
	flow_slider.value_changed.connect(func(v): flow_val_label.text = "%d L/h" % int(v))
	# Auto-rebuild tank immediately when user releases the pump slider or switches preset
	flow_slider.drag_ended.connect(func(changed):
		if changed:
			_rebuild_tank()
	)
	preset_opt.item_selected.connect(func(_i): _rebuild_tank())
	overlay_opt.item_selected.connect(func(_i): _refresh_meshes())
	back_glass_toggle.toggled.connect(func(_b): _refresh_meshes())
	flow_toggle.toggled.connect(func(b): flow_vectors_instance.visible = b)
	streamlines_toggle.toggled.connect(func(b): streamlines_instance.visible = b)

func _rebuild_tank() -> void:
	status_label.text = "Baking aquascape, LBM flow, and 5-band PAR..."
	var summary := controller.build_tank(preset_opt.selected, _seed, float(flow_slider.value))
	status_label.text = summary
	_refresh_meshes()

func _refresh_meshes() -> void:
	surface_mesh_instance.mesh = controller.build_surface_mesh(
		overlay_opt.selected,
		back_glass_toggle.button_pressed
	)
	bed_hardware_instance.mesh = controller.build_tank_hardware_and_bed_mesh()
	flow_vectors_instance.mesh = controller.build_flow_vectors_mesh(4)
	flow_vectors_instance.visible = flow_toggle.button_pressed
	streamlines_instance.mesh = controller.build_streamlines_mesh()
	streamlines_instance.visible = streamlines_toggle.button_pressed

func _process(delta: float) -> void:
	if _frames_until_shot > 0:
		_frames_until_shot -= 1
		if _frames_until_shot == 0 and _screenshot_path != "":
			var img := get_viewport().get_texture().get_image()
			img.save_png(_screenshot_path)
			get_tree().quit()
		return
	if _running_time:
		telem_label.text = controller.step_minutes(delta * 10.0)

func _on_rebuild_pressed() -> void:
	_rebuild_tank()

func _on_reseed_pressed() -> void:
	_seed += 1
	_rebuild_tank()

func _on_export_vtk_pressed() -> void:
	status_label.text = controller.export_vtk("outputs/godot_export")
