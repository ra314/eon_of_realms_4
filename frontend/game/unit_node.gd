extends Node2D
## One unit on the map: its sprite in its civ's style, owner colour, HP and relic (ribbons
## show only in the unit panel).
## Greyed out once it has acted (or was trained this turn), as in the original.

const T := Art.TILE
const GRAY := preload("res://Assets/Grayscale.gdshader")

## How much of the tile a figure fills.
const FIT := 0.86

## The sheets run at the original's 24 frames per second.
const FPS := 24.0

## Seconds to walk one tile.
const STEP := 0.09

## A walk is over.
signal arrived

var unit: Dictionary = {}
var sprite := Sprite2D.new()
## Used instead of `sprite` when the unit has an animation sheet in its style.
var anim := AnimatedSprite2D.new()
var moving := false
var _walk: Tween
## The tiles the walk has yet to reach.
var _left: Array = []
var _frames_for := ""


func _init() -> void:
	var m := ShaderMaterial.new()
	m.shader = GRAY
	for s in [sprite, anim]:
		s.position = Vector2(T, T) / 2 - Vector2(0, 3)
		s.material = m
		add_child(s)
	anim.visible = false
	anim.animation_finished.connect(_back_to_idle)


func set_unit(u: Dictionary) -> void:
	unit = u
	# Moved onto a tile its player does not see, and not yet kept: drawn over the fog, which
	# still hides the tile itself.
	z_index = 1 if u.get("unseen_tile", false) else 0
	sprite.texture = Art.unit_texture(u.kind, u.civ)
	if sprite.texture:
		var used := Art.used_rect(sprite.texture)
		sprite.region_enabled = true
		sprite.region_rect = used
		sprite.scale = Vector2.ONE * (T * FIT) / maxf(used.size.x, used.size.y)
	_set_frames(Art.unit_frames(u.kind, u.civ), u.kind + u.civ)
	# As in the original, odd-numbered players' units face left.
	var left := int(u.owner) % 2 == 1
	sprite.flip_h = left
	anim.flip_h = left
	_show_done()
	queue_redraw()


## Done for the turn. A unit still walking there does not show it until it arrives.
func _is_done() -> bool:
	return not moving and (unit.get("has_acted", false) or unit.get("newly_trained", false))


func _show_done() -> void:
	var done := _is_done()
	(sprite.material as ShaderMaterial).set_shader_parameter("gray_percentage", 0.75 if done else 0.0)
	if anim.visible:
		if done and anim.animation == &"Idle":
			anim.pause()
		elif not done and not anim.is_playing():
			anim.play()


func _set_frames(frames: SpriteFrames, key: String) -> void:
	if key == _frames_for:
		return
	_frames_for = key
	anim.visible = frames != null and frames.has_animation(&"Idle")
	sprite.visible = not anim.visible
	if not anim.visible:
		return
	anim.sprite_frames = frames
	var first := frames.get_frame_texture(&"Idle", 0)
	var used := Art.used_rect(first)
	anim.scale = Vector2.ONE * (T * FIT) / maxf(used.size.x, used.size.y)
	# Centre the figure, not the frame.
	anim.offset = first.get_size() / 2 - used.get_center()
	anim.play(&"Idle")
	_shuffle()


## Plays `name` once (Attack, Build), then goes back to Idle. Returns its length in seconds.
func play_once(name: StringName) -> float:
	if not anim.visible or not anim.sprite_frames.has_animation(name):
		return 0.0
	anim.sprite_frames.set_animation_loop(name, false)
	anim.play(name)
	return anim.sprite_frames.get_frame_count(name) / FPS


func _back_to_idle() -> void:
	anim.play(&"Idle")
	_shuffle()
	if _is_done():
		anim.pause()


## A random starting frame, so units with the same animation do not move in step.
func _shuffle() -> void:
	anim.frame = randi_range(0, anim.sprite_frames.get_frame_count(anim.animation) - 1)


## Walks the path (tile positions), then emits `arrived`. The rest of the game does not wait:
## orders given meanwhile take effect at once, and the walk catches up at its own speed.
func walk(path: Array) -> void:
	if _walk:
		_walk.kill()
	_left = path.map(func(p): return Vector2(p[0], p[1]))
	if _left.is_empty():
		_arrive()
		return
	moving = true
	_walk = create_tween()
	var at := position / T
	for to: Vector2 in _left:
		# A step across the wrap seam: walk off this edge, then appear on the other, where the
		# repeated map shows the same tile.
		if absf(to.x - at.x) > 1.5:
			var off := Vector2(ceilf(at.x) - 1 if to.x > at.x else floorf(at.x) + 1, to.y)
			_walk.tween_property(self, "position", off * T, STEP * minf(1.0, at.distance_to(off)))
			_walk.tween_callback(func(): position = to * T)
		else:
			_walk.tween_property(self, "position", to * T, STEP * minf(1.0, at.distance_to(to)))
		_walk.tween_callback(func(): _left.pop_front())
		at = to
	_walk.tween_callback(_arrive)


## The unit really stands on `tile`: a walk that leads elsewhere stops there if it is still
## ahead (an ambush), else the unit is put there at once (an undone move).
func settle_on(tile: Vector2) -> void:
	if moving:
		if _left.is_empty() or _left[-1] == tile:
			return
		var i := _left.find(tile)
		if i >= 0:
			walk(_left.slice(0, i + 1).map(func(p): return [p.x, p.y]))
			return
		_walk.kill()
		position = tile * T
		_arrive()
	position = tile * T


## Ends the walk at once, where it was going.
func finish_walk() -> void:
	if not moving:
		return
	_walk.kill()
	if not _left.is_empty():
		position = _left[-1] * T
	_arrive()


func _arrive() -> void:
	moving = false
	_left = []
	_show_done()
	arrived.emit()


## A battle strike: the Attack animation if the unit has one, else a short lunge toward
## `toward`; and a flash. Returns how long it takes.
func strike(toward: Vector2) -> float:
	var f := create_tween()
	var target: CanvasItem = anim if anim.visible else sprite
	f.tween_property(target, "self_modulate", Color(2, 1.6, 1.6), 0.06)
	f.tween_property(target, "self_modulate", Color.WHITE, 0.2)
	var length := play_once(&"Attack")
	if length > 0.0:
		return length
	var start := position
	var tw := create_tween()
	tw.tween_property(self, "position", start + (toward - start).limit_length(14.0), 0.08)
	tw.tween_property(self, "position", start, 0.12)
	return 0.2


func _draw() -> void:
	if unit.is_empty():
		return
	var font := ThemeDB.fallback_font
	var color := Art.player_color(int(unit.owner))
	# Owner disc, top-left.
	draw_circle(Vector2(8, 8), 6, color)
	draw_arc(Vector2(8, 8), 6, 0, TAU, 16, Color.BLACK, 1.5)
	# HP, bottom-right.
	var hp := str(int(unit.hp))
	var box := Rect2(Vector2(T - 26, T - 17), Vector2(25, 16))
	draw_rect(box, Color(color.darkened(0.4), 0.9))
	draw_string(font, box.position + Vector2(1, 13), hp, HORIZONTAL_ALIGNMENT_CENTER, box.size.x - 2, 13, Color.WHITE)
	if unit.relic:
		draw_texture_rect(Art.feature_texture("Relic"), Rect2(Vector2(T - 24, 0), Vector2(22, 22)), false)
	if unit.is_hero:
		draw_string_outline(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 3, Color.BLACK)
		draw_string(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("ffd84a"))
