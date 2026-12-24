extends Camera2D
## Pan with WASD, the right stick or by dragging with the right or middle button; zoom with the
## wheel, - / = or the triggers. The arrow keys and d-pad move the map cursor, which the camera
## follows (`keep_in_view`). Panning, dragging and zooming act at once; `focus` and `keep_in_view`
## glide there, lagging a little behind the cursor.

## The player panned (`zoomed` false) or zoomed the view.
signal moved(zoomed: bool)

const PAN_SPEED := 900.0
const MIN_ZOOM := 0.3
const MAX_ZOOM := 2.0
## Doublings per second while a zoom key or trigger is held.
const ZOOM_SPEED := 1.5
## How fast a glide closes in: the share of the way left falls by e this many times a second.
const GLIDE_SPEED := 9.0

var bounds := Rect2()
## Width of a map that wraps east–west, in pixels; 0 = no wrap. The camera then pans freely
## sideways and its x is kept within one map width.
var wrap_width := 0.0
var _dragging := false
## Still to go of a glide, in pixels from `position`.
var _glide := Vector2.ZERO
## Whether the camera has been pointed anywhere yet: the first time it jumps there.
var _placed := false
## Returns true while the mouse belongs to something over the map (an open overlay): the wheel
## and drags then leave the camera alone.
var mouse_blocked := func(): return false


func _process(delta: float) -> void:
	var dir := Input.get_vector("pan_left", "pan_right", "pan_up", "pan_down")
	if dir != Vector2.ZERO:
		_glide = Vector2.ZERO
		position += dir * PAN_SPEED * delta / zoom.x
		_clamp()
		moved.emit(false)
	# Full speed once pressed: some pads' triggers never report their whole range.
	var z := float(Input.is_action_pressed("zoom_in")) - float(Input.is_action_pressed("zoom_out"))
	if z != 0.0:
		_zoom_at(pow(2.0, z * ZOOM_SPEED * delta), get_viewport_rect().size / 2)
	if _glide != Vector2.ZERO:
		var step := _glide if _glide.length() < 0.5 else _glide * (1.0 - exp(-GLIDE_SPEED * delta))
		_glide -= step
		position += step
		_clamp()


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
		_glide = Vector2.ZERO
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
	var d := world_pos - target()
	if wrap_width > 0.0:
		d.x = wrapf(d.x, -wrap_width / 2, wrap_width / 2)
	var shift := Vector2(signf(d.x) * maxf(absf(d.x) - half.x, 0.0), signf(d.y) * maxf(absf(d.y) - half.y, 0.0))
	if shift != Vector2.ZERO:
		_glide_to(target() + shift)
		moved.emit(false)


## Centres `world_pos`: gliding there, or with `jump` (and the first time) at once.
func focus(world_pos: Vector2, jump := false) -> void:
	if jump or not _placed:
		_placed = true
		_glide = Vector2.ZERO
		position = world_pos
		_clamp()
	else:
		_glide_to(world_pos)


## Where the camera is, or is gliding to.
func target() -> Vector2:
	return position + _glide


func _glide_to(world_pos: Vector2) -> void:
	_placed = true
	if bounds.has_area():
		world_pos.y = clampf(world_pos.y, bounds.position.y, bounds.end.y)
		if wrap_width <= 0.0:
			world_pos.x = clampf(world_pos.x, bounds.position.x, bounds.end.x)
	_glide = world_pos - position
	if wrap_width > 0.0:
		# The short way round.
		_glide.x = wrapf(_glide.x, -wrap_width / 2, wrap_width / 2)


func _clamp() -> void:
	if wrap_width > 0.0:
		position.x = fposmod(position.x, wrap_width)
		if bounds.has_area():
			position.y = clampf(position.y, bounds.position.y, bounds.end.y)
		return
	if bounds.has_area():
		position = position.clamp(bounds.position, bounds.end)
