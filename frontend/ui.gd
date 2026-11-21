class_name Ui
## Shared widget styling.

const PANEL_BG := Color(0.12, 0.09, 0.06, 0.92)
const PANEL_BORDER := Color("c8a060")
const TEXT_DIM := Color(0.75, 0.72, 0.65)

static var _title_font: Font


static func title_font() -> Font:
	if _title_font == null:
		_title_font = load("res://Assets/Fonts/Classica/Classica-Bold.ttf")
	return _title_font


static func panel_style() -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = PANEL_BG
	s.border_color = PANEL_BORDER
	s.set_border_width_all(2)
	s.set_corner_radius_all(6)
	s.set_content_margin_all(16)
	return s


## An opaque, bordered tooltip for every control, so the text reads clearly over the map and
## over the overlays (Godot's default tooltip panel is see-through).
static func install_tooltip_theme(root: Window) -> void:
	var t := root.theme if root.theme != null else Theme.new()
	var s := panel_style()
	s.bg_color = Color(PANEL_BG, 1.0)
	s.set_content_margin_all(10)
	t.set_stylebox("panel", "TooltipPanel", s)
	t.set_color("font_color", "TooltipLabel", Color(0.96, 0.93, 0.86))
	t.set_font_size("font_size", "TooltipLabel", 15)
	root.theme = t


static func heading(text: String) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", title_font())
	l.add_theme_font_size_override("font_size", 24)
	l.add_theme_color_override("font_color", PANEL_BORDER)
	return l


static func label(text: String, size := 16) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	return l


static func button(text: String) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(0, 36)
	return b


## Keep an option list's popup below its button: a long list is cut to the room left under the
## button and scrolls, instead of sliding up over the button and whatever sits above it.
static func drop_below(option: OptionButton) -> void:
	var popup := option.get_popup()
	popup.about_to_popup.connect(func():
		var below: float = option.get_viewport_rect().end.y - option.get_global_rect().end.y
		var scale: float = option.get_global_transform_with_canvas().get_scale().y
		popup.max_size = Vector2i(16384, maxi(int(below * scale) - 8, 120)))


static func icon_label(icon: Texture2D, text: String, size := 16) -> HBoxContainer:
	var h := HBoxContainer.new()
	var t := TextureRect.new()
	t.texture = icon
	t.custom_minimum_size = Vector2(size + 6, size + 6)
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	h.add_child(t)
	h.add_child(label(text, size))
	return h


const AGES := ["Dark", "Feudal", "Castle", "Imperial"]


## The age's number, 1 (Dark) to 4 (Imperial); 0 for an unknown name.
static func age_number(age: String) -> int:
	return AGES.find(age) + 1


## "Feudal" -> "Age 2 · Feudal": the number and the name together.
static func age_name(age: String) -> String:
	var n := age_number(age)
	return ("Age %d · %s" % [n, age]) if n > 0 else age


## "TOWN_CENTER" -> "Town Center".
static func pretty(id: String) -> String:
	var words := PackedStringArray()
	for w in id.split("_"):
		words.append(w.capitalize())
	return " ".join(words)


static func cost_text(cost: Dictionary) -> String:
	var parts := PackedStringArray()
	if cost.get("food", 0) > 0:
		parts.append("%d food" % cost.food)
	if cost.get("gold", 0) > 0:
		parts.append("%d gold" % cost.gold)
	return "free" if parts.is_empty() else ", ".join(parts)
