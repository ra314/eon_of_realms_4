extends Node2D
## Coach marks (Design Docs/TUTORIAL.md §4.2): pulsing outlines on map tiles, drawn above the
## board, and around HUD controls and side-panel buttons, drawn on the HUD.

const T := Art.TILE
const COLOR := Color("ffe14a")

var tiles: Array = []
## HUD targets: Control nodes, or Strings naming a side-panel button by the start of its text.
var targets: Array = []
var hud: CanvasLayer
var _ring: Control
var _time := 0.0


func _ready() -> void:
	z_index = 20
	_ring = Control.new()
	_ring.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_ring.set_anchors_preset(Control.PRESET_FULL_RECT)
	_ring.draw.connect(_draw_controls)
	hud.add_child(_ring)


func set_marks(new_tiles: Array, new_targets: Array) -> void:
	tiles = new_tiles
	targets = new_targets
	queue_redraw()
	_ring.queue_redraw()


func clear() -> void:
	set_marks([], [])


func _process(delta: float) -> void:
	_time += delta
	if not tiles.is_empty():
		queue_redraw()
	if not targets.is_empty():
		_ring.queue_redraw()


func _pulse() -> float:
	return 0.55 + 0.45 * sin(_time * 5.0)


func _draw() -> void:
	var a := _pulse()
	for t in tiles:
		var r := Rect2(Vector2(int(t[0]), int(t[1])) * T, Vector2(T, T)).grow(2)
		draw_rect(r, Color(COLOR, 0.18 * a))
		draw_rect(r, Color(COLOR, a), false, 4.0)


func _draw_controls() -> void:
	var a := _pulse()
	for target in targets:
		var c: Control = target if target is Control else _side_button(str(target))
		if c == null or not is_instance_valid(c) or not c.is_visible_in_tree():
			continue
		var r := c.get_global_rect().grow(4)
		_ring.draw_rect(r, Color(COLOR, a), false, 3.0)


## The side panel's first button whose text starts with `prefix`.
func _side_button(prefix: String) -> Control:
	var side: Control = hud.controls.get("side")
	if side == null or not side.visible:
		return null
	return _find(side, prefix)


func _find(n: Node, prefix: String) -> Control:
	if n is Button and (n as Button).text.begins_with(prefix):
		return n
	for c in n.get_children():
		var f := _find(c, prefix)
		if f != null:
			return f
	return null
