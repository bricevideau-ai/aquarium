class_name UiKit
## Look of the viewer's panels, and the parts they are made of.

const PANEL := Color(0.047, 0.078, 0.098, 0.88)
const FIELD := Color(0.149, 0.212, 0.243)
const TEXT := Color(0.91, 0.94, 0.95)
const DIM := Color(0.62, 0.69, 0.72)
const ACCENT := Color(1.0, 0.77, 0.42)
const GOOD := Color(0.56, 0.94, 0.75)
const POOR := Color(1.0, 0.77, 0.42)
const BAD := Color(1.0, 0.55, 0.50)

## Panels keep this far from the sides of the window and from the bar at its top (pixels)
const SIDE_GAP := 14.0
const BELOW_BAR := 74.0
## Width of the pages for corals and landscape and of the card of the pumps
const PAGE_WIDTH := 330.0
## Width of the cards about a coral or a rock
const CARD_WIDTH := 290.0

static func box(color: Color, radius: int, margin_x: float, margin_y: float) -> StyleBoxFlat:
	var b := StyleBoxFlat.new()
	b.bg_color = color
	b.set_corner_radius_all(radius)
	b.content_margin_left = margin_x
	b.content_margin_right = margin_x
	b.content_margin_top = margin_y
	b.content_margin_bottom = margin_y
	return b

static func theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 15
	var panel := box(PANEL, 12, 14.0, 12.0)
	panel.border_color = Color(1.0, 1.0, 1.0, 0.10)
	panel.set_border_width_all(1)
	t.set_stylebox("panel", "PanelContainer", panel)
	t.set_color("font_color", "Label", TEXT)
	for type: String in ["Button", "OptionButton", "MenuButton"]:
		t.set_stylebox("normal", type, box(FIELD, 8, 12.0, 6.0))
		t.set_stylebox("hover", type, box(FIELD.lightened(0.12), 8, 12.0, 6.0))
		t.set_stylebox("pressed", type, box(FIELD.lightened(0.2), 8, 12.0, 6.0))
		t.set_stylebox("disabled", type, box(FIELD.darkened(0.3), 8, 12.0, 6.0))
		t.set_stylebox("focus", type, StyleBoxEmpty.new())
		t.set_color("font_color", type, TEXT)
		t.set_color("font_disabled_color", type, DIM.darkened(0.35))
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		t.set_stylebox(state, "CheckBox", StyleBoxEmpty.new())
	t.set_icon("unchecked", "CheckBox", _icon("<rect x='2' y='2' width='14' height='14' rx='3' fill='none' stroke='#9eb0b8' stroke-width='1.5'/>"))
	t.set_icon("checked", "CheckBox", _icon("<rect x='1' y='1' width='16' height='16' rx='3' fill='#e8f0f2'/><path d='M4.5 9l3 3.2 6-6.4' fill='none' stroke='#0c1419' stroke-width='2'/>"))
	t.set_color("font_color", "CheckBox", TEXT)
	t.set_constant("separation", "VBoxContainer", 8)
	t.set_constant("separation", "HBoxContainer", 8)
	return t

static func _icon(shapes: String) -> ImageTexture:
	var image := Image.new()
	image.load_svg_from_string("<svg xmlns='http://www.w3.org/2000/svg' width='18' height='18'>%s</svg>" % shapes)
	return ImageTexture.create_from_image(image)

static func label(text: String, color := TEXT, size := 0) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_color_override("font_color", color)
	if size > 0:
		l.add_theme_font_size_override("font_size", size)
	return l

static func heading(text: String) -> Label:
	return label(text, TEXT, 18)

## Text that wraps to the width of its panel.
static func note(text: String, color := DIM) -> Label:
	var l := label(text, color, 13)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l

static func button(text: String, pressed: Callable, hint := "") -> Button:
	var b := Button.new()
	b.text = text
	b.tooltip_text = hint
	b.pressed.connect(pressed)
	return b

## The button for what one most likely wants to do next.
static func main_button(text: String, pressed: Callable) -> Button:
	var b := button(text, pressed)
	for state: Array in [["normal", 0.0], ["hover", 0.15], ["pressed", 0.3]]:
		b.add_theme_stylebox_override(state[0], box(ACCENT.lightened(state[1]), 8, 14.0, 6.0))
	for color: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
		b.add_theme_color_override(color, Color(0.13, 0.09, 0.0))
	return b

static func check(text: String, on: bool, hint := "") -> CheckBox:
	var c := CheckBox.new()
	c.text = text
	c.button_pressed = on
	c.tooltip_text = hint
	return c

static func slider(low: float, high: float, step: float, value: float) -> HSlider:
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.value = value
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return s

static func number(most: float, step: float, suffix := "") -> SpinBox:
	var s := SpinBox.new()
	s.max_value = most
	s.step = step
	s.suffix = suffix
	s.custom_minimum_size.x = 110.0
	return s

## A row of `parts`; strings become labels, the first of which takes up the room that is left.
static func row(parts: Array, hint := "") -> HBoxContainer:
	var r := HBoxContainer.new()
	for part: Variant in parts:
		if part is String:
			var l := label(part)
			if r.get_child_count() == 0 and not parts.any(func(p): return p is HSlider):
				l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			l.tooltip_text = hint
			l.mouse_filter = Control.MOUSE_FILTER_PASS if hint == "" else Control.MOUSE_FILTER_STOP
			r.add_child(l)
		else:
			r.add_child(part)
	return r

## Picture of something in the tank by its name on the command line. Read from the file itself, so that
## it needs no import.
static func thumbnail(arg: String, size: Vector2) -> TextureRect:
	var t := TextureRect.new()
	t.custom_minimum_size = size
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	t.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var path := "res://thumbs/%s.jpg" % arg.trim_prefix("--")
	if FileAccess.file_exists(path):
		var image := Image.new()
		if image.load_jpg_from_buffer(FileAccess.get_file_as_bytes(path)) == OK:
			t.texture = ImageTexture.create_from_image(image)
	return t
