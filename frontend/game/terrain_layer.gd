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
## Across a bridge cell of the atlas (pixels): the deck with its rails, and within it the planks,
## which span the whole cell along the bridge. The rails cover grass on the cell's banks.
const DECK_FROM := 19
const DECK_TO := 109
const PLANKS_FROM := 24
const PLANKS_TO := 104
## Along the deck, a pixel where the rails run over the water.
const RAIL_SLICE := 64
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


## A bridge is drawn as open water under it with the deck of the atlas's bridge cell on top. The
## water reaches the tile's edges at both ends of the bridge, so no bank or shore shows beside
## the deck; on its sides it joins the water around it. Of the cell only the planks are taken:
## its rails run over grass on the cell's banks, so each rail is drawn by stretching a slice of
## it from over the water along the whole tile.
func _add_bridge(p: Vector2i, dest: Rect2) -> void:
	var runs_ns := _bridge_runs_ns(p)
	var ends := [N, NE, NW, S, SE, SW] if runs_ns else [E, NE, SE, W, NW, SW]
	var mask := _mask(p, func(o): return o == "" or o in WATER, true)
	for b in ends:
		mask |= b
	# A corner is water only if both its sides are.
	for c in [[NE, N, E], [SE, S, E], [SW, S, W], [NW, N, W]]:
		if not (mask & c[1] and mask & c[2]):
			mask &= ~c[0]
	var set_name := "water_desert" if _desert_side(p) else "water_plains"
	var w := _lookup(table.blob[set_name], mask, p)
	_draws.append([dest, Rect2(w.x * cell, w.y * cell, cell, cell)])
	var side := "_DESERT" if _desert_side(p) else "_PLAINS"
	# The cell is named for the water's direction, across the deck.
	var c := _single(("BRIDGE_EW" if runs_ns else "BRIDGE_NS") + side, p)
	var origin := Vector2(c.x * cell, c.y * cell)
	var k := float(Art.TILE) / cell
	# [across from, across to, slice along the deck (-1: all of it)]
	for band in [[DECK_FROM, PLANKS_FROM, RAIL_SLICE], [PLANKS_FROM, PLANKS_TO, -1],
			[PLANKS_TO, DECK_TO, RAIL_SLICE]]:
		var along_from := 0 if band[2] < 0 else int(band[2])
		var along_len := cell if band[2] < 0 else 1
		var across_len: int = band[1] - band[0]
		var src: Rect2
		var to: Rect2
		if runs_ns:
			src = Rect2(origin + Vector2(band[0], along_from), Vector2(across_len, along_len))
			to = Rect2(dest.position + Vector2(band[0] * k, 0), Vector2(across_len * k, dest.size.y))
		else:
			src = Rect2(origin + Vector2(along_from, band[0]), Vector2(along_len, across_len))
			to = Rect2(dest.position + Vector2(0, band[0] * k), Vector2(dest.size.x, across_len * k))
		_draws.append([to, src])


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
