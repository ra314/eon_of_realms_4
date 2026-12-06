extends Node2D
## Draws the terrain from the tileset atlas. Water and swamp join their neighbours through the
## blob tables in `frontend/tiles/autotile.json` (made by `tools/autotile.py`), roads through the
## four-side tables; other terrains pick a variant per tile.

const ATLAS_PATH := "res://Assets/Tiles/Tileset_Map.png"
const TABLE_PATH := "res://frontend/tiles/autotile.json"
const WATER := ["OCEAN", "RIVER", "FORD", "BRIDGE"]
const DESERTISH := ["DESERT", "DESERT_ROAD", "DESERT_HILLS", "DESERT_MOUNTAIN"]
const ROADISH := ["PLAINS_ROAD", "DESERT_ROAD", "HILLS_ROAD", "MOUNTAIN_ROAD", "BRIDGE"]
## Water a bridge crosses (a neighbouring bridge tile is more bridge, not water).
const OPEN_WATER := ["OCEAN", "RIVER", "FORD"]
## The deck of a bridge cell spans the whole tile along the bridge and these pixels of the
## atlas cell across it; the rest of the cell is drawn river bank, replaced by real water.
const DECK_FROM := 19
const DECK_TO := 109
const N := 1
const NE := 2
const E := 4
const SE := 8
const S := 16
const SW := 32
const W := 64
const NW := 128
const DIRS := [
	[N, Vector2i(0, -1)], [NE, Vector2i(1, -1)], [E, Vector2i(1, 0)], [SE, Vector2i(1, 1)],
	[S, Vector2i(0, 1)], [SW, Vector2i(-1, 1)], [W, Vector2i(-1, 0)], [NW, Vector2i(-1, -1)],
]

var atlas: Texture2D
var table: Dictionary
var cell: int
var width := 0
var height := 0
## The map wraps east–west: tiles off the left edge are those of the right edge.
var wrap_x := false
var tiles: Array = []
## [destination rect, atlas region] per draw, built once.
var _draws: Array = []


func build(terrain: Dictionary) -> void:
	atlas = Art.tex(ATLAS_PATH)
	table = JSON.parse_string(FileAccess.get_file_as_string(TABLE_PATH))
	cell = int(table.cell)
	width = int(terrain.width)
	height = int(terrain.height)
	wrap_x = terrain.get("wrap_x", false)
	tiles = terrain.tiles
	_draws.clear()
	for y in height:
		for x in width:
			var dest := Rect2(x * Art.TILE, y * Art.TILE, Art.TILE, Art.TILE)
			if terrain_at(Vector2i(x, y)) == "BRIDGE":
				_add_bridge(Vector2i(x, y), dest)
				continue
			var c := _cell_for(x, y)
			_draws.append([dest, Rect2(c.x * cell, c.y * cell, cell, cell)])
	queue_redraw()


func terrain_at(p: Vector2i) -> String:
	if wrap_x and width > 0:
		p.x = posmod(p.x, width)
	if p.x < 0 or p.y < 0 or p.x >= width or p.y >= height:
		return ""
	return tiles[p.y * width + p.x]


func _draw() -> void:
	if atlas == null:
		return
	for d in _draws:
		draw_texture_rect_region(atlas, d[0], d[1])


func _cell_for(x: int, y: int) -> Vector2i:
	var p := Vector2i(x, y)
	var t := terrain_at(p)
	match t:
		"OCEAN", "RIVER":
			var set_name := "water_desert" if _desert_side(p) else "water_plains"
			return _lookup(table.blob[set_name], _mask(p, func(o): return o == "" or o in WATER, true), p)
		"SWAMP":
			return _lookup(table.blob.swamp, _mask(p, func(o): return o == "" or o == "SWAMP", true), p)
		"PLAINS_ROAD", "DESERT_ROAD":
			var set_name := "road" if t == "PLAINS_ROAD" else "desert_road"
			return _lookup(table.road[set_name], _mask(p, func(o): return o in ROADISH, false), p)
		"HILLS_ROAD", "MOUNTAIN_ROAD":
			var base := "HILLS_ROAD" if t == "HILLS_ROAD" else "MOUNTAIN_ROAD"
			var ns := terrain_at(p + Vector2i(0, -1)) in ROADISH or terrain_at(p + Vector2i(0, 1)) in ROADISH
			return _single(base + ("_NS" if ns else "_EW"), p)
		"FORD":
			var water_ns := terrain_at(p + Vector2i(0, -1)) in WATER or terrain_at(p + Vector2i(0, 1)) in WATER
			return _single("FORD_NS" if water_ns else "FORD_EW", p)
		"CHASM":
			return _single("MOUNTAIN", p)
	return _single(t if table.single.has(t) else "PLAINS", p)


## A bridge is drawn as the water under it, joined to the water around it, with the deck of the
## atlas's bridge cell on top: a bridge longer than one tile or over open sea then reads as one
## deck over water, without the single-tile cell's river banks repeating along it.
func _add_bridge(p: Vector2i, dest: Rect2) -> void:
	var set_name := "water_desert" if _desert_side(p) else "water_plains"
	var w := _lookup(table.blob[set_name], _mask(p, func(o): return o == "" or o in WATER, true), p)
	_draws.append([dest, Rect2(w.x * cell, w.y * cell, cell, cell)])
	var runs_ns := _bridge_runs_ns(p)
	var side := "_DESERT" if _desert_side(p) else "_PLAINS"
	# The cell is named for the water's direction, across the deck.
	var c := _single(("BRIDGE_EW" if runs_ns else "BRIDGE_NS") + side, p)
	var src := Rect2(c.x * cell, c.y * cell, cell, cell)
	var k := float(Art.TILE) / cell
	if runs_ns:
		src.position.x += DECK_FROM
		src.size.x = DECK_TO - DECK_FROM
		dest = Rect2(dest.position.x + DECK_FROM * k, dest.position.y, (DECK_TO - DECK_FROM) * k, dest.size.y)
	else:
		src.position.y += DECK_FROM
		src.size.y = DECK_TO - DECK_FROM
		dest = Rect2(dest.position.x, dest.position.y + DECK_FROM * k, dest.size.x, (DECK_TO - DECK_FROM) * k)
	_draws.append([dest, src])


## Whether the bridge at `p` runs north–south: water lies east and west of it, and the bridge
## continues, or lands on a road, north and south.
func _bridge_runs_ns(p: Vector2i) -> bool:
	var score := 0
	for d in [Vector2i(0, -1), Vector2i(0, 1)]:
		var o := terrain_at(p + d)
		score += -1 if o in OPEN_WATER else (1 if o in ROADISH else 0)
	for d in [Vector2i(-1, 0), Vector2i(1, 0)]:
		var o := terrain_at(p + d)
		score += 1 if o in OPEN_WATER else (-1 if o in ROADISH else 0)
	return score > 0


## Whether most land around `p` is desert, so water there gets sandy shores.
func _desert_side(p: Vector2i) -> bool:
	var desert := 0
	var other := 0
	for d in DIRS:
		var o := terrain_at(p + d[1])
		if o == "" or o in WATER:
			continue
		if o in DESERTISH:
			desert += 1
		else:
			other += 1
	return desert > other


func _mask(p: Vector2i, same: Callable, corners: bool) -> int:
	var m := 0
	for d in DIRS:
		if not corners and d[0] in [NE, SE, SW, NW]:
			continue
		if same.call(terrain_at(p + d[1])):
			m |= d[0]
	if corners:
		for c in [[NE, N, E], [SE, S, E], [SW, S, W], [NW, N, W]]:
			if m & c[0] and not (m & c[1] and m & c[2]):
				m &= ~c[0]
	return m


func _lookup(set_table: Dictionary, mask: int, p: Vector2i) -> Vector2i:
	var key := str(mask)
	if not set_table.has(key):
		# The closest mask the set has (the atlas lacks the lone tile).
		var best := 999
		for k in set_table:
			var diff := _popcount(int(k) ^ mask)
			if diff < best:
				best = diff
				key = k
	var options: Array = set_table[key]
	var c: Array = options[_hash(p) % options.size()]
	return Vector2i(int(c[0]), int(c[1]))


func _single(name: String, p: Vector2i) -> Vector2i:
	var options: Array = table.single[name]
	var c: Array = options[_hash(p) % options.size()]
	return Vector2i(int(c[0]), int(c[1]))


func _hash(p: Vector2i) -> int:
	return absi((p.x * 73856093) ^ (p.y * 19349663)) >> 3


func _popcount(v: int) -> int:
	var c := 0
	while v:
		c += v & 1
		v >>= 1
	return c
