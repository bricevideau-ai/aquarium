class_name StockPage
extends VBoxContainer
## A panel that puts animals or seaweeds in and takes them out: they find their own place.

const ANIMALS: Array[String] = ["fish", "shrimp", "settled", "urchin", "cucumber", "sand star", "snail"]
## Where each lives, by its name on the command line.
const NOTES: Dictionary = {
	"--firefish": "Hovers over its hole at the foot of the rock",
	"--yellow-tang": "Roams and grazes, for a large tank",
	"--purple-tang": "Roams and grazes, for a large tank",
	"--clownfish": "Around an anemone, or a torch or toadstool",
	"--anthias": "Together in the current",
	"--cardinalfish": "Hovers before its shelter",
	"--six-line-wrasse": "In and out of the rocks",
	"--blue-tang": "Roams the reef, for a large tank",
	"--foxface": "Roams and grazes, for a large tank",
	"--flame-angelfish": "From hole to hole, nips at the rock",
	"--royal-gramma": "Upside down under its ledge",
	"--chromis": "A shoal in the current",
	"--yellow-wrasse": "Searches rock and sand, sleeps under it",
	"--lawnmower-blenny": "Sits on the rock, eats only algae",
	"--watchman-goby": "On the sand, dives into it",
	"--mandarin": "Eats only copepods, for a mature tank",
	"--pink-spotted-goby": "Digs a large burrow under a rock",
	"--cleaner-shrimps": "Under a ledge, cleans the fish",
	"--fire-shrimps": "Hides by day",
	"--peppermint-shrimps": "In groups, out at night",
	"--coral-banded-shrimps": "Under a ledge, out at night, fights other shrimps",
	"--pistol-shrimps": "Digs a burrow, which a watchman goby shares",
	"--anemones": "Finds its own place, home of clownfish",
	"--giant-clams": "High on the rock, in strong light",
	"--feather-dusters": "Combs food out of the water",
	"--urchins": "Grazes rock and glass",
	"--long-spined-urchins": "In a dark hole by day, grazes at night",
	"--cucumbers": "Sifts the sand",
	"--sand-stars": "In the sand, for a large, mature bed",
	"--trochus": "Grazes rock and glass",
	"--cerith": "Grazes and stirs the sand",
	"--stomatella": "Under the rock by day",
	"--columbella": "Rock and glass, breeds fast",
	"--hermit-crabs": "Rock and sand, eats algae and leftovers",
	"--nassarius": "Buried until it smells food",
	"--collonista": "Tiny, under the rock by day",
	"--astraea": "Grazes rock and glass",
	"--turbo": "Large, eats much hair algae",
	"--star-snails": "Spiny, grazes rock and glass",
	"--emerald-crabs": "Out on the rock at night, eats algae and leftovers",
	"--brittle-stars": "Out at night, sweeps up waste",
	"--halimeda": "On the rock, takes up calcium and alkalinity",
	"--caulerpa-racemosa": "Creeps over rock and sand",
	"--caulerpa-prolifera": "Creeps over sand and low rock",
	"--chaetomorpha": "A loose ball on sand or level rock, takes up nitrate",
	"--gracilaria": "A bush on the rock, food for tangs and urchins",
	"--sea-lettuce": "Fast where nitrate and phosphate are high",
	"--bubble-algae": "Spreads by spores, eaten by emerald crabs",
	"--serpent-stars": "Under the rock, out at night for leftovers",
}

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
	text.add_child(UiKit.note(NOTES.get(entry["arg"], "")))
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
