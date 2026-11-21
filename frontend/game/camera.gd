extends Camera2D
## Pan with WASD, the right stick or by dragging with the right or middle button; zoom with the
## wheel, - / = or the triggers. The arrow keys and d-pad move the map cursor, which the camera
## follows (`keep_in_view`).

## The player panned (`zoomed` false) or zoomed the view.
signal moved(zoomed: bool)

const PAN_SPEED := 900.0
const MIN_ZOOM := 0.3
const MAX_ZOOM := 2.0
## Doublings per second while a zoom key or trigger is held.
const ZOOM_SPEED := 1.5

var bounds := Rect2()
## Width of a map that wraps east–west, in pixels; 0 = no wrap. The camera then pans freely
## sideways and its x is kept within one map width.
var wrap_width := 0.0
var _dragging := false
## Returns true while the mouse belongs to something over the map (an open overlay): the wheel
## and drags then leave the camera alone.
var mouse_blocked := func(): return false


func _process(delta: float) -> void:
	var dir := Input.get_vector("pan_left", "pan_right", "pan_up", "pan_down")
	if dir != Vector2.ZERO:
		position += dir * PAN_SPEED * delta / zoom.x
		_clamp()
		moved.emit(false)
	# Full speed once pressed: some pads' triggers never report their whole range.
	var z := float(Input.is_action_pressed("zoom_in")) - float(Input.is_action_pressed("zoom_out"))
	if z != 0.0:
		_zoom_at(pow(2.0, z * ZOOM_SPEED * delta), get_viewport_rect().size / 2)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		# Every wheel event (a notch sends a press and a release), and the start of a drag; a
		# release still ends a drag that began on the map.
		var wheel: bool = event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]
		if mouse_blocked.call() and (wheel or event.pressed):
			return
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


## Pans just enough that `world_pos` lies in the middle `fraction` of the screen.
func keep_in_view(world_pos: Vector2, fraction := 0.6) -> void:
	var half := get_viewport_rect().size / zoom / 2.0 * fraction
	var d := world_pos - position
	if wrap_width > 0.0:
		d.x = wrapf(d.x, -wrap_width / 2, wrap_width / 2)
	var shift := Vector2(signf(d.x) * maxf(absf(d.x) - half.x, 0.0), signf(d.y) * maxf(absf(d.y) - half.y, 0.0))
	if shift != Vector2.ZERO:
		position += shift
		_clamp()
		moved.emit(false)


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
