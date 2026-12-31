class_name StockPage
extends VBoxContainer
## A panel that puts animals or seaweeds in and takes them out: they find their own place.

const ANIMALS: Array[String] = ["fish", "shrimp", "settled", "urchin", "cucumber", "sand star", "snail"]

var _stock: TankStock
var _numbers: Dictionary = {}
var _less: Dictionary = {}
var _more: Dictionary = {}

func _init(stock: TankStock, groups: Array[String]) -> void:
	_stock = stock
	for group in groups:
		for k in stock.list.size():
			if stock.list[k]["group"] == group:
				_add_row(k)
	stock.counted.connect(show_counts)
	show_counts()

func _add_row(k: int) -> void:
	var entry: Dictionary = _stock.list[k]
	var row := HBoxContainer.new()
	row.tooltip_text = entry["tip"]
	row.add_child(UiKit.thumbnail(entry["arg"], Vector2(54.0, 42.0)))
	var text := VBoxContainer.new()
	text.add_theme_constant_override("separation", 0)
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.add_child(UiKit.label(entry["label"]))
	text.add_child(UiKit.note(entry["note"]))
	row.add_child(text)
	_less[k] = UiKit.button("–", func(): _stock.set_count(k, _stock.counts[k] - 1))
	_more[k] = UiKit.button("+", func(): _stock.set_count(k, _stock.counts[k] + 1))
	var number := UiKit.label("0")
	number.custom_minimum_size.x = 26.0
	number.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_numbers[k] = number
	for part: Control in [_less[k], number, _more[k]]:
		part.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(part)
	add_child(row)

func show_counts() -> void:
	for k: int in _numbers:
		var count := _stock.counts[k]
		_numbers[k].text = str(count)
		_less[k].disabled = count <= 0
		_more[k].disabled = count >= int(_stock.list[k]["most"])
