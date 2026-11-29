extends Node2D
## One unit on the map: its sprite in its civ's style, owner colour, HP, ribbons and relic.
## Greyed out once it has acted (or was trained this turn), as in the original.

const T := Art.TILE
const GRAY := preload("res://Assets/Grayscale.gdshader")

## How much of the tile a figure, or a framed portrait, fills.
const FIT := 0.86
const TOKEN_FIT := 0.74

## The sheets run at the original's 24 frames per second.
const FPS := 24.0

var unit: Dictionary = {}
var sprite := Sprite2D.new()
## Used instead of `sprite` when the unit has an animation sheet in its style.
var anim := AnimatedSprite2D.new()
var moving := false
var token := false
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
		token = Art.is_opaque(sprite.texture)
		var used := Art.used_rect(sprite.texture)
		sprite.region_enabled = true
		sprite.region_rect = used
		sprite.scale = Vector2.ONE * (T * (TOKEN_FIT if token else FIT)) / maxf(used.size.x, used.size.y)
	_set_frames(Art.unit_frames(u.kind, u.civ), u.kind + u.civ)
	# As in the original, odd-numbered players' units face left.
	var left := int(u.owner) % 2 == 1
	sprite.flip_h = left
	anim.flip_h = left
	var done: bool = u.has_acted or u.newly_trained
	(sprite.material as ShaderMaterial).set_shader_parameter("gray_percentage", 0.75 if done else 0.0)
	if anim.visible:
		if done and anim.animation == &"Idle":
			anim.pause()
		elif not done and not anim.is_playing():
			anim.play()
	queue_redraw()


func _set_frames(frames: SpriteFrames, key: String) -> void:
	if key == _frames_for:
		return
	_frames_for = key
	anim.visible = frames != null and frames.has_animation(&"Idle")
	sprite.visible = not anim.visible
	if not anim.visible:
		return
	token = false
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
	if unit.get("has_acted", false) or unit.get("newly_trained", false):
		anim.pause()


## A random starting frame, so units with the same animation do not move in step.
func _shuffle() -> void:
	anim.frame = randi_range(0, anim.sprite_frames.get_frame_count(anim.animation) - 1)


## Walks the path (tile positions), then calls `done`.
func walk(path: Array, done: Callable) -> void:
	moving = true
	var tw := create_tween()
	var at := position / T
	for p in path:
		var to := Vector2(p[0], p[1])
		# A step across the wrap seam: walk off this edge, then appear on the other, where the
		# repeated map shows the same tile.
		if absf(to.x - at.x) > 1.5:
			var off := Vector2(at.x + signf(at.x - to.x), to.y)
			tw.tween_property(self, "position", off * T, 0.09)
			tw.tween_callback(func(): position = to * T)
		else:
			tw.tween_property(self, "position", to * T, 0.09)
		at = to
	tw.tween_callback(func():
		moving = false
		done.call())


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
	if token and sprite.texture:
		var size := sprite.region_rect.size * sprite.scale
		draw_rect(Rect2(sprite.position - size / 2, size).grow(3), color.darkened(0.2))
	# Owner disc, top-left.
	draw_circle(Vector2(8, 8), 6, color)
	draw_arc(Vector2(8, 8), 6, 0, TAU, 16, Color.BLACK, 1.5)
	# HP, bottom-right.
	var hp := str(int(unit.hp))
	var box := Rect2(Vector2(T - 26, T - 17), Vector2(25, 16))
	draw_rect(box, Color(color.darkened(0.4), 0.9))
	draw_string(font, box.position + Vector2(1, 13), hp, HORIZONTAL_ALIGNMENT_CENTER, box.size.x - 2, 13, Color.WHITE)
	# Ribbons, bottom-left.
	var ribbon := Art.ribbon_texture()
	for i in int(unit.ribbons):
		draw_texture_rect(ribbon, Rect2(Vector2(1 + i * 11, T - 22), Vector2(15, 21)), false)
	if unit.relic:
		draw_texture_rect(Art.feature_texture("Relic"), Rect2(Vector2(T - 24, 0), Vector2(22, 22)), false)
	if unit.is_hero:
		draw_string_outline(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 3, Color.BLACK)
		draw_string(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("ffd84a"))
