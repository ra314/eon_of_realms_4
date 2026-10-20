class_name UiManager

static func handle_arrow_keys_on_map(event: InputEvent, camera: Camera2D, tile_pos: Vector2i) -> Vector2i:
	var og_tile_pos := tile_pos
	if event.is_action_released("ui_up"):
		tile_pos += Vector2i(0,-1)
	elif event.is_action_released("ui_down"):
		tile_pos += Vector2i(0,1)
	elif event.is_action_released("ui_right"):
		tile_pos += Vector2i(1,0)
	elif event.is_action_released("ui_left"):
		tile_pos += Vector2i(-1,0)
	
	# Bounds checking to prevent you from selecting tiles outside the map
	if not (tile_pos in AUTO.vec_2_tile):
		return og_tile_pos
	
	# Moving around the camera.
	if event.is_action_released("ui_up"):
		camera.position.y -= ConstData.TILE_SIZE
	elif event.is_action_released("ui_down"):
		camera.position.y += ConstData.TILE_SIZE
	elif event.is_action_released("ui_right"):
		camera.position.x += ConstData.TILE_SIZE
	elif event.is_action_released("ui_left"):
		camera.position.x -= ConstData.TILE_SIZE
	
	return tile_pos

static func handle_pressing_tile(event: InputEvent, tile_pos: Vector2i) -> void:
	if event.is_action_released("ui_accept") and tile_pos in AUTO.vec_2_tile:
		AUTO.vec_2_tile[tile_pos].press_self()

const MAX_ZOOM_IN_LEVEL := 2
const MAX_ZOOM_OUT_LEVEL := -1
var zoom_level := 1
func handle_zoom(event: InputEvent, camera: Camera2D) -> void:
	if event.is_action_pressed("ZoomIn"):
		if zoom_level < MAX_ZOOM_IN_LEVEL:
			zoom_level += 1
			camera.zoom *= 2
	if event.is_action_pressed("ZoomOut"):
		if zoom_level > MAX_ZOOM_OUT_LEVEL:
			zoom_level -= 1
			camera.zoom *= 0.5

# LARGE BUILDING PLACEMENT
#######
# Typically most buildings are 1x1 in size. 
# But 2 buildings in particular (the castle and wonder) are 2x2 in size.
# When a villager goes to build one of these large buildings, they have 4 options.
# One corner of the large building is going to be on the same tile the villager is on.
# The second corner of the large building can be in any of the 4 cardinal corners (NW, NE, SE, SW).
# Diagram:
#     1O2
#     OVO
#     3O4
# The villager is in the middle and {1,2,3,4} indicate the possible castle locations.
# Castle second corner is used to cache what the last selected castle corner was,
# so that when the arrow keys are used to navigate the possible castle locations
# we know which corner to pick next.
var castle_second_corner := ENUMS.DIRECTION.UNSET
var prev_selected_large_building := ENUMS.COMBATANT_NAME.UNSET
func handle_selecting_castle_location(event: InputEvent, selected_tile: Tile) -> void:
	var possible_castle_locs := CanBuildX.get_possible_castle_locations(selected_tile)
	# Check that castle second corner is initialized correctly
	if castle_second_corner not in possible_castle_locs:
		castle_second_corner = ENUMS.DIRECTION.values()[possible_castle_locs.keys()[0]]
	# Find the index of the second corner in the list of possible second corners.
	# This is so that we can increment the index to rotate around the possible corners.
	var castle_second_corner_index := possible_castle_locs.keys().find(castle_second_corner)
	# Highlight next selection
	if event.is_action_released("ui_right") or event.is_action_released("ui_left"):
		# Dehighlight current selection
		selected_tile.gm.tilemap_highlighter.turn_off_highlight(possible_castle_locs[castle_second_corner])
		# Rotate the castle index and highlight a new set of tiles.
		if event.is_action_released("ui_right"): castle_second_corner_index += 1
		if event.is_action_released("ui_left"): castle_second_corner_index -= 1
		castle_second_corner_index = posmod(castle_second_corner_index,len(possible_castle_locs))
		castle_second_corner = possible_castle_locs.keys()[castle_second_corner_index]
		selected_tile.gm.tilemap_highlighter.turn_on_highlight(possible_castle_locs[castle_second_corner], ENUMS.HIGHLIGHT_COLOR.YELLOW)
	if event.is_action_released("ui_accept"):
		# Dehighlight current selection
		selected_tile.gm.tilemap_highlighter.turn_off_highlight(possible_castle_locs[castle_second_corner])
		# Build castle
		var unit: Unit = AUTO.vec_2_unit[selected_tile.tile_pos]
		unit.villager.build_large_building(possible_castle_locs[castle_second_corner], prev_selected_large_building)
		castle_second_corner = ENUMS.DIRECTION.UNSET
#######
