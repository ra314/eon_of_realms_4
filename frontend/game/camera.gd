extends Camera2D
## Pan with WASD / arrow keys or by dragging with the right or middle button; zoom with the wheel.

## The player panned (`zoomed` false) or zoomed the view.
signal moved(zoomed: bool)

const PAN_SPEED := 900.0
const MIN_ZOOM := 0.3
const MAX_ZOOM := 2.0

var bounds := Rect2()
## Width of a map that wraps east–west, in pixels; 0 = no wrap. The camera then pans freely
## sideways and its x is kept within one map width.
var wrap_width := 0.0
var _dragging := false


func _process(delta: float) -> void:
	var dir := Vector2(
		Input.get_axis("ui_left", "ui_right") + float(Input.is_key_pressed(KEY_D)) - float(Input.is_key_pressed(KEY_A)),
		Input.get_axis("ui_up", "ui_down") + float(Input.is_key_pressed(KEY_S)) - float(Input.is_key_pressed(KEY_W)),
	)
	if dir != Vector2.ZERO:
		position += dir.limit_length(1.0) * PAN_SPEED * delta / zoom.x
		_clamp()
		moved.emit(false)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				_zoom_at(1.1, event.position)
			MOUSE_BUTTON_WHEEL_DOWN:
				_zoom_at(1.0 / 1.1, event.position)
			MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
				_dragging = event.pressed
	elif event is InputEventMouseMotion and _dragging:
		position -= event.relative / zoom.x
		_clamp()
		moved.emit(false)


func _zoom_at(factor: float, screen_pos: Vector2) -> void:
	var before := get_canvas_transform().affine_inverse() * screen_pos
	zoom = (zoom * factor).clamp(Vector2.ONE * MIN_ZOOM, Vector2.ONE * MAX_ZOOM)
	force_update_scroll()
	var after := get_canvas_transform().affine_inverse() * screen_pos
	position += before - after
	_clamp()
	moved.emit(true)


func focus(world_pos: Vector2) -> void:
	position = world_pos
	_clamp()


func _clamp() -> void:
	if wrap_width > 0.0:
		position.x = fposmod(position.x, wrap_width)
		if bounds.has_area():
			position.y = clampf(position.y, bounds.position.y, bounds.end.y)
		return
	if bounds.has_area():
		position = position.clamp(bounds.position, bounds.end)
