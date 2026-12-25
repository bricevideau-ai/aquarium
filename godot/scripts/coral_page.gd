class_name CoralPage
extends VBoxContainer
## The panel to pick a coral and its colour from.

## A species (entry of `ReefController.stock_list()`) and colour form were picked; -1 for none.
signal picked(entry: int, form: int)

const GROUPS: Array[String] = ["stony", "mat"]
const ZOANTHUS := 2
## The first leather coral among the mats; the later ones are leather corals too.
const LEATHERS := 6
## Colours of the Zoanthus forms, tentacles and inner disc, as in zoanthus.gdshader (linear).
const ZOANTHUS_FORMS: Array = [
	[Color(0.075, 0.36, 0.010), Color(0.44, 0.060, 0.004)], [Color(0.085, 0.19, 0.012), Color(0.15, 0.20, 0.44)],
	[Color(0.29, 0.23, 0.14), Color(0.008, 0.17, 0.030)], [Color(0.060, 0.38, 0.020), Color(0.42, 0.035, 0.12)],
	[Color(0.42, 0.18, 0.014), Color(0.46, 0.27, 0.012)], [Color(0.16, 0.25, 0.040), Color(0.10, 0.10, 0.42)],
	[Color(0.46, 0.095, 0.010), Color(0.30, 0.010, 0.012)], [Color(0.36, 0.33, 0.016), Color(0.012, 0.25, 0.24)],
]

var entry := -1
var form := 0
var _stock: TankStock
var _mixed: CheckBox
var _width: Control
var _cards: Dictionary = {}
var _colors := HFlowContainer.new()
var _color_label := UiKit.label("Colour", UiKit.DIM, 13)
# Entries by group, in the order of the species
var _species: Dictionary = {}

## A round sample of a colour form: tentacles outside, the middle inside.
class Swatch extends Button:
	var outer: Color
	var inner: Color
	func _init(a: Color, b: Color) -> void:
		outer = a
		inner = b
		toggle_mode = true
		custom_minimum_size = Vector2(34.0, 34.0)
		for state: String in ["normal", "hover", "pressed", "hover_pressed"]:
			add_theme_stylebox_override(state, StyleBoxEmpty.new())
	func _draw() -> void:
		var c := size * 0.5
		if button_pressed:
			draw_circle(c, 16.5, UiKit.ACCENT)
			draw_circle(c, 14.5, UiKit.PANEL)
		draw_circle(c, 12.5, outer)
		draw_circle(c, 6.0, inner)

## `mixed`: the box for pieces of many colours, which only Zoanthus can have. `width`: the row for the
## size of leather corals.
func _init(stock: TankStock, mixed: CheckBox, width: Control) -> void:
	_stock = stock
	_mixed = mixed
	_width = width
	add_child(UiKit.heading("Pick a coral, then a spot"))
	var grid := GridContainer.new()
	grid.columns = 3
	add_child(grid)
	for group in GROUPS:
		_species[group] = []
		for k in stock.list.size():
			if stock.list[k]["group"] == group:
				_species[group].append(k)
				grid.add_child(_card(k))
	add_child(_color_label)
	add_child(_colors)
	add_child(_mixed)
	add_child(_width)
	pick(-1)

func _card(k: int) -> Button:
	var card := Button.new()
	card.toggle_mode = true
	card.tooltip_text = _stock.list[k]["tip"]
	card.custom_minimum_size = Vector2(104.0, 90.0)
	var plain := UiKit.box(UiKit.FIELD.darkened(0.25), 9, 0.0, 0.0)
	var chosen: StyleBoxFlat = plain.duplicate()
	chosen.border_color = UiKit.ACCENT
	chosen.set_border_width_all(2)
	for state: String in ["normal", "hover"]:
		card.add_theme_stylebox_override(state, plain)
	for state: String in ["pressed", "hover_pressed"]:
		card.add_theme_stylebox_override(state, chosen)
	var column := VBoxContainer.new()
	column.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 3)
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_theme_constant_override("separation", 2)
	column.add_child(UiKit.thumbnail(_stock.list[k]["arg"], Vector2(98.0, 62.0)))
	var name_label := UiKit.label(_stock.list[k]["label"], UiKit.TEXT, 13)
	name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	column.add_child(name_label)
	card.add_child(column)
	card.pressed.connect(func(): pick(-1 if entry == k else k))
	_cards[k] = card
	return card

## Pick entry `k` in colour `color`, or nothing with -1.
func pick(k: int, color := 0) -> void:
	entry = k
	form = color
	for other: int in _cards:
		_cards[other].set_pressed_no_signal(other == k)
	for swatch in _colors.get_children():
		swatch.queue_free()
	var forms := colors_of(k)
	_color_label.visible = not forms.is_empty()
	_colors.visible = not forms.is_empty()
	for f in forms.size():
		var swatch := Swatch.new(forms[f][0], forms[f][1])
		swatch.set_pressed_no_signal(f == form)
		swatch.pressed.connect(func(): pick(k, f))
		_colors.add_child(swatch)
	_mixed.visible = k >= 0 and _species["mat"].find(k) == ZOANTHUS
	_width.visible = k >= 0 and _species["mat"].find(k) >= LEATHERS
	picked.emit(entry, form)

## Colours to choose from, each the outer and the inner one.
func colors_of(k: int) -> Array:
	var stony: int = _species["stony"].find(k)
	if stony >= 0:
		return StonyCoralView.LOOKS[stony]["forms"].map(func(f): return [f[0], f[1]])
	var mat: int = _species["mat"].find(k)
	if mat < 0:
		return []
	if mat == ZOANTHUS:
		return ZOANTHUS_FORMS.map(func(f): return [f[0].linear_to_srgb(), f[1].linear_to_srgb()])
	return MatCoralView.LOOKS[mat]["tones"].map(func(t): return [t[0], t[1]] if t is Array else [t, t])
