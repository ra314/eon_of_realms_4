extends PanelContainer
## The advisor's box (Design Docs/TUTORIAL.md §4.1): one short line at a time at the bottom left,
## above the message log, never blocking the map. Next (Space or Enter) shows the next line,
## More its detail, » skips the rest of the lesson's dialogue, × hides the box until the next line.

signal next_pressed
signal skip_pressed
signal hidden_pressed

const WIDTH := 512

var text: RichTextLabel
var more_button: Button
var next_button: Button
var skip_button: Button
var count_label: Label
var _more: Array = []


func _ready() -> void:
	var style := Ui.panel_style()
	style.set_content_margin_all(12)
	add_theme_stylebox_override("panel", style)
	set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	offset_left = 8
	offset_right = 8 + WIDTH
	offset_bottom = -186
	offset_top = -186
	grow_vertical = Control.GROW_DIRECTION_BEGIN
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", 12)
	add_child(h)
	var portrait := TextureRect.new()
	portrait.texture = Art.unit_texture("LONGSWORDSMEN", "FRANKS")
	portrait.custom_minimum_size = Vector2(64, 64)
	portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	portrait.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	h.add_child(portrait)
	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	h.add_child(v)
	text = RichTextLabel.new()
	text.bbcode_enabled = true
	text.fit_content = true
	text.scroll_active = false
	text.custom_minimum_size = Vector2(WIDTH - 110, 0)
	text.add_theme_font_size_override("normal_font_size", 17)
	text.add_theme_font_size_override("bold_font_size", 17)
	v.add_child(text)
	var row := HBoxContainer.new()
	row.alignment = BoxContainer.ALIGNMENT_END
	row.add_theme_constant_override("separation", 6)
	v.add_child(row)
	count_label = Ui.label("", 13)
	count_label.add_theme_color_override("font_color", Ui.TEXT_DIM)
	count_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(count_label)
	more_button = _small("More", "Tell me more")
	more_button.pressed.connect(_show_more)
	row.add_child(more_button)
	next_button = _small("Next ▸", "Next line (Space)")
	next_button.pressed.connect(func(): next_pressed.emit())
	row.add_child(next_button)
	skip_button = _small("»", "Skip the rest of this lesson's dialogue (Shift+Space)")
	skip_button.pressed.connect(func(): skip_pressed.emit())
	row.add_child(skip_button)
	var hide := _small("×", "Hide until the next line")
	hide.pressed.connect(func(): hidden_pressed.emit())
	row.add_child(hide)
	visible = false


func _small(label: String, tip: String) -> Button:
	var b := Button.new()
	b.text = label
	b.tooltip_text = tip
	b.focus_mode = Control.FOCUS_NONE
	return b


## Shows `line` (with **bold** for controls), its detail behind More, and how many lines wait.
func show_line(line: String, more: Array, waiting: int) -> void:
	_more = more
	text.text = bold(line)
	more_button.visible = not more.is_empty()
	count_label.text = ("+%d more" % waiting) if waiting > 0 else ""
	visible = true


func _show_more() -> void:
	for m in _more:
		text.text += "\n[color=#d8cfb8]" + bold(m) + "[/color]"
	_more = []
	more_button.visible = false


## "**End Turn**" → BBCode bold.
static func bold(s: String) -> String:
	var parts := s.split("**")
	var out := ""
	for i in parts.size():
		out += ("[b]%s[/b]" % parts[i]) if i % 2 == 1 else parts[i]
	return out
