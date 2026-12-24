extends CanvasLayer
## Hover text without a mouse: while the keyboard or a controller moves the focus, the tooltip of
## the focused control shows beside its panel. Anything with a tooltip but nothing to press (an
## ability, a researched tech) can be reached too once `explain` has set it up.

const DELAY := 0.25
const GAP := 10.0

var panel := PanelContainer.new()
var label := Label.new()
## Marks a focused control that, unlike a button, does not show its focus itself.
var outline := Panel.new()
## The last input came from the keyboard or a controller, not the mouse.
var _by_keys := false
var _shown_for := 0
var _wait := 0.0


## Gives `c` the hover text `text`, for the mouse and for the focus.
static func explain(c: Control, text: String) -> void:
	c.tooltip_text = text
	c.mouse_filter = Control.MOUSE_FILTER_STOP
	c.mouse_default_cursor_shape = Control.CURSOR_HELP
	c.focus_mode = Control.FOCUS_ALL
	c.set_meta("tip", true)


func _ready() -> void:
	layer = 10
	var style := Ui.panel_style()
	style.set_content_margin_all(10)
	panel.add_theme_stylebox_override("panel", style)
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.add_theme_font_size_override("font_size", 15)
	panel.add_child(label)
	add_child(panel)
	var box := StyleBoxFlat.new()
	box.draw_center = false
	box.border_color = Color.WHITE
	box.set_border_width_all(2)
	box.set_corner_radius_all(4)
	outline.add_theme_stylebox_override("panel", box)
	outline.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(outline)
	panel.hide()
	outline.hide()


func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton or (event is InputEventMouseMotion and event.relative.length() > 2.0):
		_by_keys = false
	elif event is InputEventKey or event is InputEventJoypadButton \
			or (event is InputEventJoypadMotion and absf(event.axis_value) > 0.5):
		_by_keys = true


func _process(delta: float) -> void:
	var c := get_viewport().gui_get_focus_owner()
	# A click on something that only explains itself leaves the keys to the map.
	if c != null and not _by_keys and c.has_meta("tip"):
		c.release_focus()
		c = null
	var id := c.get_instance_id() if c != null else 0
	if id != _shown_for:
		_shown_for = id
		_wait = DELAY
	_wait -= delta
	var on := c != null and _by_keys and c.is_visible_in_tree()
	outline.visible = on and c.has_meta("tip")
	if outline.visible:
		var r := c.get_global_rect().grow(3)
		outline.position = r.position
		outline.size = r.size
	panel.visible = on and _wait <= 0.0 and c.tooltip_text != ""
	if panel.visible:
		label.text = c.tooltip_text
		panel.reset_size()
		panel.position = _place(c, panel.get_combined_minimum_size())


## Beside the panel `c` is in, level with `c`: right of it, else left; under `c` when neither has
## the room (the top bar).
func _place(c: Control, size: Vector2) -> Vector2:
	var screen := get_viewport().get_visible_rect().size
	var r := c.get_global_rect()
	var host := r
	var n := c.get_parent()
	while n is Control:
		if n is PanelContainer:
			host = n.get_global_rect()
			break
		n = n.get_parent()
	var at := Vector2(host.end.x + GAP, r.position.y)
	if at.x + size.x > screen.x:
		at.x = host.position.x - GAP - size.x
	if at.x < 0.0:
		at = Vector2(r.position.x, r.end.y + GAP)
		if at.y + size.y > screen.y:
			at.y = r.position.y - GAP - size.y
	return at.clamp(Vector2.ZERO, (screen - size).max(Vector2.ZERO))
