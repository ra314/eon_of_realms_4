extends Node2D
## Blackmap (never seen) and Fog of War (seen before, not in sight) for the viewer's team, with
## the soft edges of the original's fog tiles. Fog of War is the same shapes, translucent; it also
## covers Blackmap, so the two blend.
##
## The original's fog pieces form a dual grid (`autotile.json` "fog", from `tools/autotile.py`):
## each is drawn centred on a corner where four tiles meet, chosen by which of the four are
## unseen. So an unseen tile is covered by the four pieces at its corners, and its soft edge spills
## a little onto its seen neighbours.

const T := Art.TILE
const BLACKMAP := Color("1d1206")
const FOG_ALPHA := 0.45
const ATLAS_PATH := "res://Assets/Tiles/Tileset_Map.png"
const TABLE_PATH := "res://frontend/tiles/autotile.json"
## Corner-mask bits: the unseen tiles around a corner.
const TL := 1
const TR := 2
const BL := 4
const BR := 8

var width := 0
var height := 0
var visibility := ""
var blanked := false
## The map wraps east–west (set by the game): corners at the seam join both edges.
var wrap_x := false
var atlas: Texture2D
var cell := 128
## Corner mask → atlas cell. The two diagonal masks are drawn as two single-tile pieces.
var pieces := {}


func _ready() -> void:
	atlas = Art.tex(ATLAS_PATH)
	var table: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(TABLE_PATH))
	cell = int(table.cell)
	for k in table.fog:
		pieces[int(k)] = Vector2i(int(table.fog[k][0]), int(table.fog[k][1]))


func update_visibility(w: int, vis: String) -> void:
	width = w
	visibility = vis
	height = vis.length() / maxi(w, 1)
	queue_redraw()


## Hides the whole map, between hotseat turns.
func set_hidden(h: bool) -> void:
	blanked = h
	queue_redraw()


func _draw() -> void:
	if width == 0:
		return
	if blanked:
		draw_rect(Rect2(-T * 50, -T * 50, (width + 100) * T, (height + 100) * T), BLACKMAP)
		return
	var fog_tint := Color(1, 1, 1, FOG_ALPHA)
	# Fog shading over everything unseen first, then Blackmap over what was never seen.
	for layer in [["FB", fog_tint], ["B", Color.WHITE]]:
		for vy in height + 1:
			# On a wrapping map corner `width` is corner 0 of the next copy.
			for vx in (width if wrap_x else width + 1):
				var mask := _corner(vx, vy, layer[0])
				if mask != 0:
					_corner_piece(vx, vy, mask, layer[1])


## Which of the four tiles around corner (vx, vy) are one of `states`. Off the map a tile takes
## the state of the nearest tile on it, so the map's edge neither reveals nor hides anything.
func _corner(vx: int, vy: int, states: String) -> int:
	var m := 0
	for c in [[TL, vx - 1, vy - 1], [TR, vx, vy - 1], [BL, vx - 1, vy], [BR, vx, vy]]:
		var x: int = posmod(c[1], width) if wrap_x else clampi(c[1], 0, width - 1)
		var y: int = clampi(c[2], 0, height - 1)
		if states.contains(visibility[y * width + x]):
			m |= c[0]
	return m


func _corner_piece(vx: int, vy: int, mask: int, tint: Color) -> void:
	var parts: Array = [mask]
	if mask == TL | BR or mask == TR | BL:
		parts = [mask & (TL | TR), mask & (BL | BR)]
	var dest := Rect2(Vector2(vx, vy) * T - Vector2(T, T) / 2, Vector2(T, T))
	for m in parts:
		var c: Vector2i = pieces[m]
		draw_texture_rect_region(atlas, dest, Rect2(c * cell, Vector2(cell, cell)), tint)
