extends Node
class_name TileHighlighter
var _prev_highlighted_tile_poss: Array
var _tilemap: TileMap

func init(__tilemap: TileMap) -> TileHighlighter:
	_tilemap = __tilemap
	return self

const TILEMAP_UI_LAYER := 3
const HIGHLIGHT_TILE_TERRAIN_SET := 1
const HIGHLIGHT_COLOR_TO_TILE_ID = {ENUMS.HIGHLIGHT_COLOR.YELLOW: 1, ENUMS.HIGHLIGHT_COLOR.CYAN: 6}
func turn_off_highlight(tile_poss:Array) -> void:
	for tile_pos in tile_poss:
		_tilemap.set_cell(TILEMAP_UI_LAYER, tile_pos, -1)

const HIGHLIGHT_ATLAS_COORDS :=  Vector2i(1, 31)
func turn_on_highlight(tile_poss:Array, color: ENUMS.HIGHLIGHT_COLOR) -> void:
	turn_off_highlight(_prev_highlighted_tile_poss)
	#var tile_id: int = HIGHLIGHT_COLOR_TO_TILE_ID[color]
	for tile_pos in tile_poss:
		_tilemap.set_cell(TILEMAP_UI_LAYER, tile_pos, 0, HIGHLIGHT_ATLAS_COORDS)
	_prev_highlighted_tile_poss = tile_poss.duplicate()

const PROPERTY_TO_COLOR = {
	ENUMS.BFS_COMBATANT_PROPERTY.SIGHT: ENUMS.HIGHLIGHT_COLOR.CYAN,
	ENUMS.BFS_COMBATANT_PROPERTY.SPEED: ENUMS.HIGHLIGHT_COLOR.YELLOW,}
# Briefly highlight a set of tile for "duration" seconds, and then turn off the highlight.
func flash_tiles(tile_poss: Array, property: ENUMS.BFS_COMBATANT_PROPERTY, duration: float) -> void:
	turn_off_highlight(_prev_highlighted_tile_poss)
	turn_on_highlight(tile_poss, PROPERTY_TO_COLOR[property])
	get_tree().create_timer(duration).timeout.connect(func(): _flash_turnoff_callback(tile_poss))

func _flash_turnoff_callback(tile_poss: Array) -> void:
	# If this condition is true, that means another highlight was executed
	# before the flash turnoff callback was called.
	if _prev_highlighted_tile_poss != tile_poss:
		return
	turn_off_highlight(tile_poss)
