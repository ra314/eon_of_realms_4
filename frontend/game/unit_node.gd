extends Node2D
## One unit on the map: its sprite in its owner's colour, HP, ribbons and relic. Greyed out once
## it has acted (or was trained this turn), as in the original.

const T := Art.TILE
const GRAY := preload("res://Assets/Grayscale.gdshader")

## How much of the tile a figure, or a framed portrait, fills.
const FIT := 0.86
const TOKEN_FIT := 0.74

var unit: Dictionary = {}
var sprite := Sprite2D.new()
var moving := false
var token := false


func _init() -> void:
	sprite.position = Vector2(T, T) / 2 - Vector2(0, 3)
	var m := ShaderMaterial.new()
	m.shader = GRAY
	sprite.material = m
	add_child(sprite)


func set_unit(u: Dictionary) -> void:
	unit = u
	var owner := int(u.owner)
	sprite.texture = Art.unit_texture(u.kind, owner)
	if sprite.texture:
		token = Art.is_opaque(sprite.texture)
		var used := Art.used_rect(sprite.texture)
		sprite.region_enabled = true
		sprite.region_rect = used
		sprite.scale = Vector2.ONE * (T * (TOKEN_FIT if token else FIT)) / maxf(used.size.x, used.size.y)
	sprite.modulate = Art.sprite_modulate(owner)
	var done: bool = u.has_acted or u.newly_trained
	(sprite.material as ShaderMaterial).set_shader_parameter("gray_percentage", 0.75 if done else 0.0)
	queue_redraw()


## Walks the path (tile positions), then calls `done`.
func walk(path: Array, done: Callable) -> void:
	moving = true
	var tw := create_tween()
	for p in path:
		tw.tween_property(self, "position", Vector2(p[0], p[1]) * T, 0.09)
	tw.tween_callback(func():
		moving = false
		done.call())


## A short lunge toward `toward` and a flash, for a battle.
func strike(toward: Vector2) -> void:
	var start := position
	var tw := create_tween()
	tw.tween_property(self, "position", start + (toward - start).limit_length(14.0), 0.08)
	tw.tween_property(self, "position", start, 0.12)
	var f := create_tween()
	f.tween_property(sprite, "self_modulate", Color(2, 1.6, 1.6), 0.06)
	f.tween_property(sprite, "self_modulate", Color.WHITE, 0.2)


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
	for i in int(unit.ribbons):
		draw_rect(Rect2(Vector2(3 + i * 7, T - 14), Vector2(5, 11)), Color("f2c037"))
	if unit.relic:
		draw_texture_rect(Art.feature_texture("Relic"), Rect2(Vector2(T - 24, 0), Vector2(22, 22)), false)
	if unit.is_hero:
		draw_string_outline(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 3, Color.BLACK)
		draw_string(font, Vector2(16, 13), "★", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("ffd84a"))
