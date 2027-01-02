class_name ViewerUi
extends Control
## The controls over the tank: tabs at the top left, each with one panel; time at the top right; what
## is going on at the bottom. It only holds the controls, `main_viewer.gd` acts on them.

signal tab_changed(tab: String)
signal days_asked(days: float)
signal save_asked
signal load_asked

const TABS: Array[String] = ["Look", "Landscape", "Corals", "Seaweeds", "Animals", "Care", "Measure"]
const SPEEDS: Array[String] = ["Paused", "Real time", "1 minute / second", "1 hour / second", "1 day / second"]
const DAYS: Array[int] = [7, 30, 90]

var tab := "Look"
var pages: Dictionary = {}

# Time
var speed_opt := OptionButton.new()
var _day := UiKit.label("Day –", UiKit.TEXT, 22)
var _clock := UiKit.label("--:--", UiKit.DIM)

# Landscape
## Where the tools to lay rocks go
var rocks_box := VBoxContainer.new()
var new_tank_box := VBoxContainer.new()
## Entry of the first tank laid out after a real one (reef_core::showcase)
## Most the slider gives; a tank with stronger pumps goes up to theirs.
const MAX_FLOW_LPH := 2200.0
const SHOWCASE := 4
var preset_opt := OptionButton.new()
var rock_neck_spin := UiKit.number(20.0, 0.1, "mm")
var screen_toggle := UiKit.check("Window screen in the sand", true,
	"A coarse screen halfway down in the sand. A watchman goby digs its burrow down to it and no deeper,\nand snails stay above it too. Water, worms and waste pass through it. It is laid when a new tank is built.")
var fresh_toggle := UiKit.check("Dry sand, fresh live rock", false,
	"Start from scratch: sand without life, and live rock on which a little died on the way. Ammonia rises,\nthen nitrite, then algae. It has no animals, corals or food: put them in once the tank has cycled,\na few at a time. The numbers of the water tell when.")
var rebuild_btn: Button
var reseed_btn: Button

# Corals
var plant_toggle := UiKit.check("Sargassum (macroalga)", true,
	"A brown reef seaweed growing to the surface on the tank's nutrients.\nUnticking takes the plant out with all it has stored; ticking puts in a young one.")
var mixed_toggle := UiKit.check("Mixed colours", false,
	"Zoanthus put in from now on as single polyps of different colours, sprinkled over one place,\nthat grow into each other. Otherwise each piece is of one colour form.")
## How wide leather corals are put in
var leather_spin := UiKit.number(20.0, 0.5, "cm")
var leather_row := UiKit.row(["Width of the piece", leather_spin],
	"How wide a leather coral put in from now on is. A large one shades and slows the water\naround it from the first day; a small one grows into it over years.")

# Care
var feed_slider := UiKit.slider(0.0, 0.6, 0.02, 0.04)
var feed_pinch_btn: Button
var nori_spin := UiKit.number(1.0, 0.01, "g")
var flow_slider := UiKit.slider(50.0, MAX_FLOW_LPH, 10.0, 800.0)
var turns_spin := UiKit.number(30.0, 1.0, "s")
var pumps_toggle := UiKit.check("Set each pump", false,
	"Where each pump stands, where it points, how strong it is and when it runs")
var wavebox_toggle := UiKit.check("Wave box", false,
	"A pump rocking the water at the tank's sloshing period (~1 s)")
var scrape_spin := UiKit.number(365.0, 1.0, "days")
var wipe_spin := UiKit.number(365.0, 1.0, "days")
var change_spin := UiKit.number(100.0, 5.0, "%")
var change_days_spin := UiKit.number(60.0, 1.0, "days")
var salt_spin := UiKit.number(14.0, 0.5, "dKH")
var lime_spin := UiKit.number(100.0, 5.0, "%")
var two_part_spin := UiKit.number(10.0, 0.1, "dKH")
var refugium_spin := UiKit.number(5000.0, 50.0, "L/h")
## Length, depth and height of the water
var refugium_size: Array[SpinBox] = [UiKit.number(120.0, 1.0, "cm"), UiKit.number(60.0, 1.0, "cm"), UiKit.number(60.0, 1.0, "cm")]
var refugium_night := UiKit.check("Lit while the main tank is dark", true)
var refugium_btn: Button
var switch_btn: Button
var _refugium_new := VBoxContainer.new()
var skimmer_spin := UiKit.number(5000.0, 50.0, "L/h")
var surface_skimmer_spin := UiKit.number(2000.0, 50.0, "L/h")
var clean_glass_toggle := UiKit.check("Keep all glass clean", false,
	"No coralline on the back glass at all")
var hold_midday_toggle := UiKit.check("Hold midday", false,
	"Midday light whatever the tank's clock says: no flashing when time runs fast.\nThe simulation keeps its own day.")
var night_toggle := UiKit.check("Hold night", false,
	"Show the tank as at night whatever its clock says. The simulation keeps its own day.")
var pebbles_toggle := UiKit.check("Animals push pebbles", GrainPush.fits(),
	"The graphics card moves every pebble that a crab, snail, sea cucumber or sand star pushes, and those around it.\nOff: pebbles move only around animals that dig in, fewer of them, and the processor does it.\nOnly the picture changes. On by itself where there is a graphics card of its own.")
## How strong and sharp the rippling light is, in percent of what the lamp's panel gives
var caustics_slider := UiKit.slider(0.0, 500.0, 10.0, 200.0)
var _feed_value := UiKit.label("", UiKit.DIM)
var _flow_value := UiKit.label("", UiKit.DIM)
## Under "Light" in the Care tab, for the `LampPanel`
var lamps_box := VBoxContainer.new()
var _caustics_value := UiKit.label("", UiKit.DIM)

# Measure
var overlay_opt := OptionButton.new()
var bed_opt := OptionButton.new()
var streamlines_toggle := UiKit.check("Streamlines", false)
var flow_toggle := UiKit.check("Arrows", false)
var particles_toggle := UiKit.check("Drifting particles", true)
var back_glass_toggle := UiKit.check("Growth on the back glass", true)
var export_btn: Button
## Readings of the tank
var summary := UiKit.note("")
var telemetry := UiKit.note("")

var _buttons: Dictionary = {}
var _scrolls: Dictionary = {}
## How fast it draws (FpsMeter)
var rate := UiKit.label("", UiKit.DIM, 13)
var rate_toggle := UiKit.check("Frame rate", true,
	"How many pictures a second, and how long the graphics card and the processor take for one (F).\nThe screen sets the highest rate.")
var _status := PanelContainer.new()
var _status_label := UiKit.label("", UiKit.TEXT, 14)
var _legend := PanelContainer.new()
var _legend_title := UiKit.label("", UiKit.TEXT, 13)
var _legend_ticks: Array[Label] = []

func _init() -> void:
	theme = UiKit.theme()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_add_tabs()
	_add_time()
	_add_status()
	_add_legend()
	_add_rate()
	_add_landscape()
	_add_page("Corals", "", UiKit.PAGE_WIDTH)
	_add_page("Seaweeds", "Seaweeds find their own place and spread from there", 360.0)
	_add_page("Animals", "Animals find their own place", 360.0)
	_add_care()
	_add_measure()
	resized.connect(fit)

func _add_tabs() -> void:
	var bar := PanelContainer.new()
	bar.add_theme_stylebox_override("panel", _bar_box(4.0))
	bar.position = Vector2(16.0, 14.0)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	bar.add_child(row)
	for name: String in TABS:
		var b := UiKit.button(name, show_tab.bind(name))
		b.toggle_mode = true
		b.add_theme_stylebox_override("normal", UiKit.box(Color.TRANSPARENT, 9, 16.0, 7.0))
		b.add_theme_stylebox_override("hover", UiKit.box(Color(1.0, 1.0, 1.0, 0.08), 9, 16.0, 7.0))
		for state: String in ["pressed", "hover_pressed"]:
			b.add_theme_stylebox_override(state, UiKit.box(UiKit.TEXT, 9, 16.0, 7.0))
		for color: String in ["font_pressed_color", "font_hover_pressed_color"]:
			b.add_theme_color_override(color, UiKit.PANEL)
		row.add_child(b)
		_buttons[name] = b
	_buttons[tab].set_pressed_no_signal(true)
	add_child(bar)

func _bar_box(margin: float) -> StyleBoxFlat:
	var b := UiKit.box(UiKit.PANEL, 12, margin, 4.0)
	b.border_color = Color(1.0, 1.0, 1.0, 0.10)
	b.set_border_width_all(1)
	return b

func _add_time() -> void:
	var bar := PanelContainer.new()
	bar.name = "Time"
	bar.add_theme_stylebox_override("panel", _bar_box(8.0))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	bar.add_child(row)
	for text in SPEEDS:
		speed_opt.add_item(text)
	speed_opt.select(1)
	speed_opt.tooltip_text = "How fast time runs"
	row.add_child(speed_opt)
	var skip := MenuButton.new()
	skip.text = "Skip"
	skip.flat = false
	skip.tooltip_text = "Run some days ahead"
	for days in DAYS:
		skip.get_popup().add_item("%d days" % days, days)
	skip.get_popup().id_pressed.connect(func(days): days_asked.emit(float(days)))
	row.add_child(skip)
	row.add_child(_day)
	row.add_child(_clock)
	var tank := MenuButton.new()
	tank.text = "Tank"
	tank.flat = false
	tank.get_popup().add_item("Save", 0)
	tank.get_popup().add_item("Load", 1)
	tank.get_popup().id_pressed.connect(func(id): (save_asked if id == 0 else load_asked).emit())
	row.add_child(tank)
	add_child(bar)
	bar.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 14)
	bar.grow_horizontal = Control.GROW_DIRECTION_BEGIN

func _add_status() -> void:
	_status.add_theme_stylebox_override("panel", UiKit.box(UiKit.PANEL, 10, 16.0, 8.0))
	_status.add_child(_status_label)
	_status.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_status)
	_status.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM, Control.PRESET_MODE_MINSIZE, 16)
	_status.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_status.grow_vertical = Control.GROW_DIRECTION_BEGIN

func _add_rate() -> void:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", UiKit.box(UiKit.PANEL, 8, 10.0, 4.0))
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(rate)
	add_child(panel)
	panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT, Control.PRESET_MODE_MINSIZE, 8)
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN

func _add_legend() -> void:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 4)
	_legend.add_child(column)
	column.add_child(_legend_title)
	var bar := TextureRect.new()
	var ramp := GradientTexture2D.new()
	ramp.gradient = Gradient.new()
	ramp.gradient.offsets = PackedFloat32Array([0.0, 0.25, 0.5, 0.75, 1.0])
	ramp.gradient.colors = PackedColorArray([Color(0.267, 0.005, 0.329), Color(0.231, 0.322, 0.545),
		Color(0.129, 0.569, 0.549), Color(0.369, 0.788, 0.384), Color(0.993, 0.906, 0.144)])
	ramp.height = 12
	bar.texture = ramp
	bar.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	bar.custom_minimum_size = Vector2(266.0, 12.0)
	column.add_child(bar)
	var ticks := HBoxContainer.new()
	column.add_child(ticks)
	for side in [HORIZONTAL_ALIGNMENT_LEFT, HORIZONTAL_ALIGNMENT_CENTER, HORIZONTAL_ALIGNMENT_RIGHT]:
		var l := UiKit.label("", UiKit.DIM, 12)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		l.horizontal_alignment = side
		ticks.add_child(l)
		_legend_ticks.append(l)
	_legend.visible = false
	add_child(_legend)
	_legend.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, 16)
	_legend.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_legend.grow_vertical = Control.GROW_DIRECTION_BEGIN

## An empty panel under the tabs that scrolls if it is higher than the window.
func _add_page(name: String, title: String, width: float) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.name = name
	panel.position = Vector2(16.0, UiKit.BELOW_BAR)
	panel.visible = false
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size.x = width
	panel.add_child(scroll)
	var column := VBoxContainer.new()
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var margin := MarginContainer.new()
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	margin.add_child(column)
	scroll.add_child(margin)
	if title != "":
		column.add_child(UiKit.heading(title))
	add_child(panel)
	pages[name] = column
	_scrolls[name] = scroll
	column.minimum_size_changed.connect(fit)
	return column

## Give each panel the height it needs, as far as the window has it.
func fit() -> void:
	for name: String in _scrolls:
		var scroll: ScrollContainer = _scrolls[name]
		var column: Control = pages[name]
		var needs := column.get_combined_minimum_size().y
		var has := size.y - 74.0 - 40.0
		scroll.custom_minimum_size.y = minf(needs, has)
		# Keep clear of the scroll bar
		(column.get_parent() as MarginContainer).add_theme_constant_override("margin_right", 14 if needs > has else 0)
		var panel: Control = scroll.get_parent()
		panel.reset_size()

func _add_landscape() -> void:
	var page := _add_page("Landscape", "", UiKit.PAGE_WIDTH)
	page.add_child(rocks_box)
	page.add_child(new_tank_box)
	new_tank_box.add_child(UiKit.heading("Start a new tank"))
	for text: String in ["Central bommie", "Twin islands", "Reef slope with a ledge", "One live rock"]:
		preset_opt.add_item(text)
	# After real tanks, which bring all that is theirs
	for text: String in ["Euphyllia garden (120 cm)"]:
		preset_opt.add_item(text)
	new_tank_box.add_child(UiKit.row(["Layout", preset_opt]))
	var tip := "Rock lobes held by necks thinner than this are cut away in a new tank.\nRaise it if a lobe seems to float."
	rock_neck_spin.min_value = 2.0
	rock_neck_spin.custom_arrow_step = 0.5
	new_tank_box.add_child(UiKit.row(["Cut rock necks under", rock_neck_spin], tip))
	new_tank_box.add_child(fresh_toggle)
	new_tank_box.add_child(screen_toggle)
	new_tank_box.add_child(UiKit.note("It starts over: fresh sand, water and snails, no corals."))
	rebuild_btn = UiKit.main_button("New tank", func(): pass)
	reseed_btn = UiKit.button("Other rocks", func(): pass, "A new tank with other rocks in the same layout")
	new_tank_box.add_child(UiKit.row([rebuild_btn, reseed_btn]))

func _add_care() -> void:
	var page := _add_page("Care", "Food", 350.0)
	feed_pinch_btn = UiKit.button("Feed 0.1 g now", func(): pass)
	_feed_value.custom_minimum_size.x = 82.0
	page.add_child(UiKit.row(["Per day", feed_slider, _feed_value]))
	page.add_child(UiKit.row(["Nori per day", nori_spin],
		"Dried seaweed clipped to the right pane near the surface, for tangs, snails and urchins.\nWhat they leave is taken out the next day."))
	page.add_child(feed_pinch_btn)
	page.add_child(UiKit.heading("Water"))
	_flow_value.custom_minimum_size.x = 82.0
	page.add_child(UiKit.row(["Pumps", flow_slider, _flow_value],
		"Flow of all pumps together, averaged over time"))
	page.add_child(UiKit.row(["Take turns, each for", turns_spin],
		"The pumps run one after the other instead of together, so that the current\nkeeps changing direction and long tentacles swing. The tank keeps its flow. 0: all run all the time."))
	page.add_child(pumps_toggle)
	change_days_spin.min_value = 1.0
	change_days_spin.value = 7.0
	page.add_child(UiKit.row(["Change", change_spin, "every", change_days_spin],
		"How much of the water is swapped for fresh seawater, and how often; 0 % for never"))
	salt_spin.value = 7.0
	page.add_child(UiKit.row(["New water", salt_spin],
		"Alkalinity of the new water: 7 as on a reef, 11 to 13 for enriched salts, which also hold more calcium"))
	page.add_child(UiKit.row(["Limewater", lime_spin],
		"How much of the evaporated water is topped up with limewater. It brings alkalinity and calcium, and raises the pH"))
	page.add_child(UiKit.row(["Two-part doser, per day", two_part_spin],
		"Alkalinity dosed each day, with the calcium that corals use up along with it"))
	page.add_child(UiKit.row(["Skimmer", skimmer_spin],
		"Water drawn through a protein skimmer, 0 for none. Its foam carries off drifting waste and\ndissolved organics before they rot, and it airs the water."))
	page.add_child(UiKit.row(["Surface skimmer", surface_skimmer_spin],
		"Stands in the tank, draws in the oily film on the water and mixes it back, 0 for none.\nThe film slows the exchange of oxygen and CO2 with the air. A protein skimmer takes it too"))
	page.add_child(wavebox_toggle)
	_add_refugium(page)
	page.add_child(UiKit.heading("Glass"))
	page.add_child(UiKit.row(["Scrape the back every", scrape_spin],
		"Takes coralline and algae off the back glass every so many days, 0 for never.\nThe algae come off as a powder that a skimmer can catch; flakes of coralline sink."))
	page.add_child(UiKit.row(["Wipe the clean panes every", wipe_spin],
		"Algae grow on them in between. 0 keeps them bare all the time."))
	page.add_child(clean_glass_toggle)
	page.add_child(UiKit.heading("Light"))
	page.add_child(UiKit.row([hold_midday_toggle, night_toggle]))
	page.add_child(lamps_box)
	_caustics_value.custom_minimum_size.x = 82.0
	page.add_child(UiKit.row(["Caustics", caustics_slider, _caustics_value],
		"Light that the ripples focus on sand, rock and animals.\n200 % is usual, as from a lamp made of clusters of LEDs. 100 % is what an even panel gives;\nmore is as from a smaller lamp, with sharper and stronger lines. Only the picture changes."))
	page.add_child(UiKit.heading("Sand"))
	page.add_child(pebbles_toggle)
	pebbles_toggle.disabled = not WaterMotion.supported()
	feed_slider.value_changed.connect(func(_v): show_values())
	flow_slider.value_changed.connect(func(_v): show_values())
	caustics_slider.value_changed.connect(func(_v): show_values())
	show_values()

func _add_refugium(page: Control) -> void:
	page.add_child(UiKit.heading("Refugium"))
	refugium_spin.value = 200.0
	page.add_child(UiKit.row(["Flow through it", refugium_spin],
		"A second tank that shares its water with the first. The end of the pipe is one of the pumps\nin each tank: set its place, direction and width there."))
	for k: int in 3:
		refugium_size[k].min_value = [24.0, 20.0, 20.0][k]
		refugium_size[k].value = [40.0, 30.0, 30.0][k]
	_refugium_new.add_child(UiKit.row(["Length", refugium_size[0]]))
	_refugium_new.add_child(UiKit.row(["Depth", refugium_size[1]]))
	_refugium_new.add_child(UiKit.row(["Height of the water", refugium_size[2]]))
	_refugium_new.add_child(refugium_night)
	page.add_child(_refugium_new)
	refugium_btn = UiKit.button("Add refugium", func(): pass)
	switch_btn = UiKit.button("Show refugium", func(): pass,
		"Rocks, corals, animals, pumps and everything on these tabs are then those of the tank on screen")
	page.add_child(UiKit.row([refugium_btn, switch_btn]))
	show_refugium(0.0, false)

## `lph`: what runs through the refugium, 0 if there is none. `inside`: it is the tank on screen.
func show_refugium(lph: float, inside: bool) -> void:
	if lph > 0.0:
		refugium_spin.set_value_no_signal(lph)
	_refugium_new.visible = lph <= 0.0
	refugium_btn.text = "Set flow" if lph > 0.0 else "Add refugium"
	refugium_btn.tooltip_text = "0 L/h takes the refugium out" if lph > 0.0 else ""
	switch_btn.visible = lph > 0.0
	switch_btn.text = "Show main tank" if inside else "Show refugium"

func _add_measure() -> void:
	var page := _add_page("Measure", "Show", 400.0)
	for view: Array in OverlayLegend.SURFACE:
		overlay_opt.add_item(view[0])
	for view: Array in OverlayLegend.SAND:
		bed_opt.add_item(view[0])
	for opt: OptionButton in [overlay_opt, bed_opt]:
		opt.clip_text = true
		page.add_child(opt)
	page.add_child(UiKit.row([streamlines_toggle, flow_toggle]))
	page.add_child(particles_toggle)
	page.add_child(back_glass_toggle)
	page.add_child(rate_toggle)
	page.add_child(UiKit.heading("Readings"))
	telemetry.add_theme_color_override("font_color", UiKit.TEXT)
	page.add_child(telemetry)
	page.add_child(summary)
	export_btn = UiKit.button("Export for ParaView", func(): pass, "Writes the fields of the tank as VTK files")
	page.add_child(export_btn)

func show_tab(name: String) -> void:
	tab = name
	for other: String in TABS:
		_buttons[other].set_pressed_no_signal(other == name)
	for page: String in _scrolls:
		_scrolls[page].get_parent().visible = page == name
	fit()
	tab_changed.emit(name)

## The amounts beside the sliders.
func show_values() -> void:
	_feed_value.text = "%.2f g" % feed_slider.value
	_flow_value.text = "%d L/h" % int(flow_slider.value)
	_caustics_value.text = "%d %%" % int(caustics_slider.value)

## What is going on, or what the mouse does; nothing if empty.
func say(text: String) -> void:
	if text == _status_label.text and _status.visible == (text != ""):
		return
	_status_label.text = text
	_status.visible = text != ""
	_status.reset_size()
	_status.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM, Control.PRESET_MODE_MINSIZE, 16)

## Days since the tank was started, and its hour; `day` below 0 if there is none.
func show_clock(day: float, hour: float) -> void:
	if day < 0.0:
		_day.text = "Day –"
		_clock.text = "--:--"
		return
	_day.text = "Day %d" % int(day + 1e-4)
	var minutes := int(hour * 60.0 + 0.01) % 1440
	_clock.text = "%02d:%02d" % [minutes / 60, minutes % 60]

## Put a panel about what was picked at the right side, or one across the bottom.
func add_card(card: Control) -> void:
	add_child(card)
	card.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	card.offset_top = UiKit.BELOW_BAR
	card.offset_right = -UiKit.SIDE_GAP
	card.grow_horizontal = Control.GROW_DIRECTION_BEGIN

func add_bar(bar: Control) -> void:
	add_child(bar)
	bar.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	bar.offset_bottom = -64.0
	bar.grow_horizontal = Control.GROW_DIRECTION_BOTH
	bar.grow_vertical = Control.GROW_DIRECTION_BEGIN

## `legend`: title, then the lowest, middle and highest number, after a name (see `OverlayLegend`).
func show_legend(legend: Array) -> void:
	_legend.visible = not legend.is_empty()
	if legend.is_empty():
		return
	_legend_title.text = legend[1]
	for k in 3:
		_legend_ticks[k].text = legend[2 + k]
	_legend.reset_size()
