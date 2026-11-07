extends Node2D
## Map features and buildings, drawn above the terrain; unit nodes are children, so they draw on
## top. Move/target highlights, hover and selection go on `overlay`, which draws above the fog, so
## a unit's options show even on Blackmap (as outlines, without the terrain). Rebuilt from each
## view the engine returns.

const UnitNode := preload("res://frontend/game/unit_node.gd")
const T := Art.TILE

var view: Dictionary = {}
## "x,y" → unit / building Dictionary from the view.
var unit_at := {}
var building_at := {}
var unit_nodes := {}
## "x,y" → Color, for the selected unit's or builder's options.
var highlights := {}
var selected_tile := Vector2i(-1, -1)
var hover_tile := Vector2i(-1, -1)
## The keyboard / controller cursor; drawn while `cursor_active` (the mouse hides it).
var cursor_tile := Vector2i(-1, -1)
var cursor_active := false
## [x, y] tiles shown for a moment, fading out: how far a unit that is done would reach.
var flash_tiles: Array = []
var flash_color := Color.WHITE
var flash_alpha := 0.0:
	set(a):
		flash_alpha = a
		queue_redraw()
var _flash_tween: Tween
## Above the fog layer (z_index), for what the player must see to click.
var overlay := Node2D.new()


func _ready() -> void:
	overlay.z_index = 1
	overlay.draw.connect(_draw_overlay)
	add_child(overlay)


static func key(x, y) -> String:
	return "%d,%d" % [int(x), int(y)]


func update_view(v: Dictionary) -> void:
	view = v
	unit_at.clear()
	building_at.clear()
	for b in v.buildings:
		for t in footprint(b):
			building_at[key(t.x, t.y)] = b
	var seen := {}
	for u in v.units:
		unit_at[key(u.x, u.y)] = u
		var id := int(u.id)
		seen[id] = true
		var n: Node2D = unit_nodes.get(id)
		if n == null:
			n = UnitNode.new()
			add_child(n)
			unit_nodes[id] = n
			n.position = Vector2(u.x, u.y) * T
		n.set_unit(u)
		if not n.moving:
			n.position = Vector2(u.x, u.y) * T
	for id in unit_nodes.keys():
		if not seen.has(id):
			unit_nodes[id].queue_free()
			unit_nodes.erase(id)
	queue_redraw()


## The tiles of a building: a 2×2 also covers the tiles left, above and above-left of its anchor.
func footprint(b: Dictionary) -> Array[Vector2i]:
	var p := Vector2i(int(b.x), int(b.y))
	if int(b.footprint) == 2:
		return [p, p + Vector2i(-1, 0), p + Vector2i(-1, -1), p + Vector2i(0, -1)]
	return [p]


func set_highlights(h: Dictionary) -> void:
	highlights = h
	queue_redraw()


func flash(tiles: Array, color: Color) -> void:
	if _flash_tween:
		_flash_tween.kill()
	flash_tiles = tiles
	flash_color = color
	flash_alpha = 1.0
	_flash_tween = create_tween()
	_flash_tween.tween_property(self, "flash_alpha", 0.0, 0.9).set_delay(0.6)


func _draw() -> void:
	overlay.queue_redraw()
	if view.is_empty():
		return
	var font := ThemeDB.fallback_font
	for r in view.resources:
		_feature(Art.feature_texture(r.kind), r.x, r.y, 0.9)
	for p in view.ruins:
		_feature(Art.feature_texture("Ruins"), p[0], p[1], 0.9)
	for p in view.pickups:
		_feature(Art.feature_texture(p.kind), p.x, p.y, 0.7)
	for p in view.relics:
		_feature(Art.feature_texture("Relic"), p[0], p[1], 0.7)
	for b in view.buildings:
		_building(b, font)
	for p in view.white_flags + view.mill_flags:
		_feature(Art.feature_texture("Flag"), p[0], p[1], 0.6)


func _draw_overlay() -> void:
	if view.is_empty():
		return
	for k in highlights:
		var xy: PackedStringArray = k.split(",")
		var r := Rect2(int(xy[0]) * T, int(xy[1]) * T, T, T).grow(-2)
		var c: Color = highlights[k]
		overlay.draw_rect(r, Color(c, 0.35))
		overlay.draw_rect(r, Color(c, 0.9), false, 2.0)
	if flash_alpha > 0.0:
		for t in flash_tiles:
			var r := Rect2(int(t[0]) * T, int(t[1]) * T, T, T).grow(-2)
			overlay.draw_rect(r, Color(flash_color, 0.3 * flash_alpha))
			overlay.draw_rect(r, Color(flash_color, 0.8 * flash_alpha), false, 2.0)
	if hover_tile.x >= 0:
		overlay.draw_rect(Rect2(hover_tile * T, Vector2(T, T)), Color(1, 1, 1, 0.5), false, 2.0)
	if selected_tile.x >= 0:
		overlay.draw_rect(Rect2(selected_tile * T, Vector2(T, T)).grow(-1), Color("ffd84a"), false, 3.0)
	if cursor_active and cursor_tile.x >= 0:
		var r := Rect2(cursor_tile * T, Vector2(T, T)).grow(3)
		overlay.draw_rect(r, Color(0, 0, 0, 0.7), false, 7.0)
		overlay.draw_rect(r, Color.WHITE, false, 3.0)


func _feature(tex: Texture2D, x, y, scale: float) -> void:
	if tex == null:
		return
	var s := T * scale
	draw_texture_rect(tex, Rect2(Vector2(x, y) * T + Vector2(T - s, T - s) / 2, Vector2(s, s)), false)


func _building(b: Dictionary, font: Font) -> void:
	var size := int(b.footprint)
	var origin := Vector2(int(b.x) - (size - 1), int(b.y) - (size - 1)) * T
	var rect := Rect2(origin, Vector2(size, size) * T)
	var owner := int(b.owner)
	var color := Art.player_color(owner)
	draw_rect(rect.grow(-1), Color(color, 0.25))
	var tex := Art.building_texture(b.kind, b.civ, b.complete)
	var mod := Color.WHITE if b.active else Color(0.55, 0.55, 0.55)
	if tex != null:
		draw_texture_rect(tex, rect, false, mod)
	draw_rect(rect.grow(-1), color, false, 2.0)
	# Town Center walls: one stone ring per level.
	for i in int(b.get("walls", 0)):
		draw_rect(rect.grow(-3 - 3 * i), Color("b8b0a0"), false, 2.0)
	# HP bar along the bottom.
	var bar := Rect2(rect.position + Vector2(4, rect.size.y - 8), Vector2(rect.size.x - 8, 5))
	draw_rect(bar, Color(0, 0, 0, 0.6))
	draw_rect(Rect2(bar.position, Vector2(bar.size.x * int(b.hp) / 100.0, bar.size.y)), color.lightened(0.2))
	if b.relic:
		var r := Art.feature_texture("Relic")
		draw_texture_rect(r, Rect2(rect.position + Vector2(rect.size.x - 26, 2), Vector2(24, 24)), false)
	if not b.active:
		draw_texture_rect(Art.feature_texture("Flag"), Rect2(rect.position + Vector2(2, 2), Vector2(26, 26)), false)
	if not b.complete:
		draw_string_outline(font, rect.position + Vector2(4, 16), "building", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, 3, Color.BLACK)
		draw_string(font, rect.position + Vector2(4, 16), "building", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Color.WHITE)
