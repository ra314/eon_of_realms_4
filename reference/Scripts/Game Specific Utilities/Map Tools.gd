class_name MapTools

static func is_in_map(pos: Vector2i, map_size: Vector2i):
	return not (pos.x < 0 or pos.y < 0 or pos.x >= map_size.x or pos.y >= map_size.y)

static func is_on_border(pos: Vector2i, map_size: Vector2i):
	return (pos.x == 0 or pos.y == 0 or pos.x == map_size.x-1 or pos.y == map_size.y-1)

static func generate_square_tile_poss_in_map(corner_one: Vector2i, corner_two: Vector2i) -> Array[Vector2i]:
	var x1 := corner_one.x
	var y1 := corner_one.y
	var x2 := corner_two.x
	var y2 := corner_two.y
	var retval: Array[Vector2i] = []
	for x in Utils.tween(x1, x2):
		for y in Utils.tween(y1, y2):
			retval.append(Vector2i(x, y))
	return retval.filter(func(x): return x in AUTO.vec_2_tile)

static func generate_adjacent_tile_poss(tile_pos: Vector2i) -> Array:
	return ConstData.CARDINALS.values().map(func(x): return tile_pos+x)
static func generate_diagonal_tile_poss(tile_pos: Vector2i) -> Array:
	return ConstData.INTER_CARDINALS.values().map(func(x): return tile_pos+x)
static func generate_adjacent_and_diagonal_tile_poss(tile_pos: Vector2i) -> Array:
	return generate_adjacent_tile_poss(tile_pos) + generate_diagonal_tile_poss(tile_pos)

static func generate_tile_poss_in_range(tile_pos: Vector2i, dist:int, map_size: Vector2i) -> Array:
	var retval = HashSet.neww([tile_pos])
	for i in range(-dist, dist+1):
		for j in range(-dist, dist+1):
			if abs(i) + abs(j) > dist:
				continue
			var new_pos = Vector2i(i + tile_pos.x, j + tile_pos.y)
			if not ExperimentFlags.WRAP_MAP_EDGES:
				if new_pos in AUTO.vec_2_tile:
					HashSet.add(retval, new_pos)
			else:
				HashSet.add(retval, Utils.posmod(new_pos, map_size))
	return retval.keys()

# Generate tile positions while considereding the size of the map.
static func generate_adjacent_tile_poss_in_map(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	if ExperimentFlags.WRAP_MAP_EDGES:
		return generate_adjacent_tile_poss(tile_pos).map(func(x): return Utils.posmod(x, map_size) )
	return generate_adjacent_tile_poss(tile_pos).filter(func(x): return is_in_map(x, map_size))
static func generate_diagonal_tile_poss_in_map(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	return generate_diagonal_tile_poss(tile_pos).filter(func(x): return is_in_map(x, map_size))
static func generate_adjacent_and_diagonal_tile_poss_in_map(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	return generate_diagonal_tile_poss_in_map(tile_pos, map_size) + generate_adjacent_tile_poss_in_map(tile_pos, map_size)

static func get_adjacent_tiles(tile: Tile, map_size: Vector2) -> Array[Tile]:
	var retval: Array[Tile] = []
	for tile_pos in generate_adjacent_tile_poss_in_map(tile.tile_pos, map_size):
		retval.append(AUTO.vec_2_tile[tile_pos])
	return retval

static func get_adjacent_buildings(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	var adj_tiles = generate_adjacent_tile_poss_in_map(tile_pos, map_size)
	var tiles_with_buildings = adj_tiles.filter(func(x): return x in AUTO.vec_2_building)
	return tiles_with_buildings.map(func(x): return AUTO.vec_2_building[x])

static func get_adjacent_building(tile_pos: Vector2i, combatant_enum: ENUMS.COMBATANT_NAME, map_size: Vector2i) -> Array:
	return get_adjacent_buildings(tile_pos, map_size).filter(func(x): return x.P.combatant_enum == combatant_enum)
 
static func get_diagonal_building(tile_pos: Vector2i, combatant_enum: ENUMS.COMBATANT_NAME, map_size: Vector2i) -> Array:
	return get_diagonal_buildings(tile_pos, map_size).filter(func(x): return x.P.combatant_enum == combatant_enum)

static func get_diagonal_buildings(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	var diagonal_tile_poss = generate_diagonal_tile_poss_in_map(tile_pos, map_size)
	var tiles_with_buildings = diagonal_tile_poss.filter(func(x): return x in AUTO.vec_2_building)
	return tiles_with_buildings.map(func(x): return AUTO.vec_2_building[x])

static func get_adjacent_units(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	var adj_tiles = generate_adjacent_tile_poss_in_map(tile_pos, map_size)
	var tiles_with_units = adj_tiles.filter(func(x): return x in AUTO.vec_2_unit)
	return tiles_with_units.map(func(x): return AUTO.vec_2_unit[x])

static func get_diagonal_units(tile_pos: Vector2i, map_size: Vector2i) -> Array:
	var adj_tiles = generate_diagonal_tile_poss_in_map(tile_pos, map_size)
	var tiles_with_units = adj_tiles.filter(func(x): return x in AUTO.vec_2_unit)
	return tiles_with_units.map(func(x): return AUTO.vec_2_unit[x])

# Functions to get the available tiles to move to
const IMPASSABLE_TILES = {ENUMS.TILE_TYPE.RIVER:1, ENUMS.TILE_TYPE.OCEAN:1, ENUMS.TILE_TYPE.UNSET:1}
static func get_neighbours(location: Vector2i, curr_stat: int, combatant, property: ENUMS.BFS_COMBATANT_PROPERTY, map_size: Vector2i) -> Array:
	var retval = []
	# Get all adjacent locations within the bounds of the curr_stat travel distance
	for adj_tile in get_adjacent_tiles(AUTO.vec_2_tile[location], map_size):
		if property == ENUMS.BFS_COMBATANT_PROPERTY.SPEED:
			assert(combatant.is_unit())
			var unit: Unit = combatant.C
			# Checking if the unit is allowed on that tile
			if not can_pass_through_tile(adj_tile, unit):
				continue
			# Checking if there's enough movement cost to reach the tile
			# The "Scout" ability, allows them to run across 
			# mountains and hills with only a two-level movement cost.
			var speed_cost = adj_tile.speed_cost
			if (ENUMS.ABILITY.SCOUT in unit.P.abilities):
				speed_cost = min(adj_tile.speed_cost, 2)
			# If there is a building on a tile that contains a building that is allied, then you can pass
			# through it with a movement cost of 1. We guarantee that any buildings on this tile are
			# allied because of the "can_pass_through_tile" which we call inside this function
			if adj_tile.tile_pos in AUTO.vec_2_building:
				speed_cost = 1
			if curr_stat >= speed_cost:
				retval.append([adj_tile, curr_stat-speed_cost])
		elif property == ENUMS.BFS_COMBATANT_PROPERTY.SIGHT:
			if curr_stat >= adj_tile.sight_cost:
				retval.append([adj_tile, curr_stat-adj_tile.sight_cost])
		else:
			printerr("Encountered an UNSET property kind.")
			@warning_ignore("assert_always_false")
			assert(false)
	return retval

# Returns true or false if this unit type can land on a given tile type
const WATER_TILES = {ENUMS.TILE_TYPE.OCEAN:1, ENUMS.TILE_TYPE.RIVER:1}
const SIEGE_INACCESSIBLE_TILES = {ENUMS.TILE_TYPE.SWAMP:1, ENUMS.TILE_TYPE.MOUNTAIN:1, ENUMS.TILE_TYPE.FORD:1}
static func is_passable_tile_type(tile_type: ENUMS.TILE_TYPE, combatant_type: ENUMS.COMBATANT_TYPE) -> bool:
	if combatant_type == ENUMS.COMBATANT_TYPE.NAVAL:
		return tile_type in WATER_TILES
	if tile_type in WATER_TILES:
		return false
	if combatant_type == ENUMS.COMBATANT_TYPE.SIEGE:
		return not tile_type in SIEGE_INACCESSIBLE_TILES
	if combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
		return tile_type != ENUMS.TILE_TYPE.SWAMP
	return true

static func can_pass_through_tile(tile: Tile, unit: Unit) -> bool:
	if can_hop_onto_transport_ship(tile, unit.P.player):
		return true
	if can_move_to_port(tile, unit.P.player, true):
		return true
	if not is_passable_tile_type(tile.tile_type, unit.P.combatant_type):
		return false
	# If the tile is occupied
	var occupiers = AUTO.get_occupied_combatant(tile.tile_pos)
	if len(occupiers)>0:
		# We ASSUME that only a unit and building belonging to the same player can occupy the same tile
		# You can only pass through a building or a unit if they are on the same team as you
		if unit.P.player.team_enum != occupiers[0].player.team_enum:
			return false
	return true

static func can_hop_onto_transport_ship(tile: Tile, unit_owner: Player) -> bool:
	if not ExperimentFlags.NAVAL_UNITS:
		tile.gm.logger.log_err("can_hop_onto_transport_ship", "function was called without the naval unit experiment flag turned on")
		assert(false)
	if !(tile.tile_pos in AUTO.vec_2_unit):
		return false
	var unit_at_dest: Unit = AUTO.vec_2_unit[tile.tile_pos]
	if unit_at_dest.P.combatant_enum != ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
		return false
	if tile.tile_pos in AUTO.vec_2_building:
		return false
	if len(unit_at_dest.contained_combatant_node_names) >= 2:
		return false
	if !(tile.tile_type in WATER_TILES):
		return false
	if unit_at_dest.P.player != unit_owner:
		return false
	return true

# When just_passing is false, that means you want to land on the port.
static func can_move_to_port(tile: Tile, unit_owner: Player, just_passing: bool) -> bool:
	var building: Building = AUTO.vec_2_building.get(tile.tile_pos, null)
	if building == null:
		return false
	if building.P.combatant_enum != ENUMS.COMBATANT_NAME.PORT:
		return false
	if building.P.player != unit_owner:
		return false
	if just_passing:
		return true
	if tile.tile_pos in AUTO.vec_2_unit:
		return false
	return true

static func can_land_on(tile: Tile, combatant_type: ENUMS.COMBATANT_TYPE, 
	unit_owner: Player, unit_tile_pos: Vector2i) -> bool:
	# You can land onto the square that you're currently on
	if tile.tile_pos == unit_tile_pos:
		return true
	if can_hop_onto_transport_ship(tile, unit_owner):
		return true
	if can_move_to_port(tile, unit_owner, false):
		return true
	# Some kind of tiles, you just can't land on.
	if not is_passable_tile_type(tile.tile_type, combatant_type):
		return false
	# 2 units cannot be on the same tile
	if tile.tile_pos in AUTO.vec_2_unit:
		return false
	# If there is a building, you can only go there if you own it and no one is on it
	if tile.tile_pos in AUTO.vec_2_building:
		var building = AUTO.vec_2_building[tile.tile_pos]
		if building.P.player != unit_owner:
			return false
	# Exit condition
	return true

static func get_reachable_tiles(combatant: Combatant, property: ENUMS.BFS_COMBATANT_PROPERTY, map_size: Vector2) -> Array[Tile]:
	var retval: Array[Tile] = []
	for tile in get_bfs_traversal_graph(combatant, property, map_size).keys():
		tile = tile as Tile
		# We filter out occupied destination tiles.
		# The BFS only checks if you can pass through a tile, not if you can land on that tile.
		if property == ENUMS.BFS_COMBATANT_PROPERTY.SPEED:
			if not can_land_on(tile, combatant.combatant_type, combatant.player, combatant.tile_pos):
				continue
		retval.append(tile)
	return retval

# Returns empty array IFF there is no path to the destination.
# Includes both source and destination tiles in the path.
# If src and dest are same, an array of len 1 is returned.
static func get_path_to_tile(combatant: Combatant, property: ENUMS.BFS_COMBATANT_PROPERTY, destination: Tile, map_size: Vector2i) -> Array[Tile]:
	var reachable_tiles_and_path := get_bfs_traversal_graph(combatant, property, map_size)
	if not (destination in reachable_tiles_and_path):
		return []
	var path: Array[Tile] = [destination]
	# Infinite loops could be encountered if the graph reachable_tiles_and_path contains a cycle.
	var INFINITE_LOOP_PREVENTER = 1000
	var loop_counter = 1
	var curr := destination
	while curr != combatant.tile:
		loop_counter += 1
		if loop_counter > INFINITE_LOOP_PREVENTER:
			printerr("POSSIBLE INFINITE LOOP DETECTED")
			assert(false)
		curr = reachable_tiles_and_path[curr]
		path.append(curr)
	path.reverse()
	return path

# Key of the dictionary is a tile, value is the prev tile in the BFS.
static func get_bfs_traversal_graph(combatant: Combatant, property: ENUMS.BFS_COMBATANT_PROPERTY, map_size: Vector2i) -> Dictionary:
	if property == ENUMS.BFS_COMBATANT_PROPERTY.UNSET:
		printerr("get_reachable_tiles was not passed a valid ENUMS.BFS_COMBATANT_PROPERTY")
		@warning_ignore("assert_always_false")
		assert(false)
	# Buildings cannot move anywhere
	if property == ENUMS.BFS_COMBATANT_PROPERTY.SPEED and combatant.is_building():
		return {}
	
	# Key is the tile. Value is an array of prev tile and speed remaining
	var frontier = {}
	var starting_tile = combatant.tile
	if property == ENUMS.BFS_COMBATANT_PROPERTY.SPEED:
		frontier[starting_tile] = [starting_tile, combatant.C.get_effective_speed()]
	elif property == ENUMS.BFS_COMBATANT_PROPERTY.SIGHT:
		frontier[starting_tile] = [starting_tile, combatant.get_effective_sight()]
	else:
		printerr("Encountered an UNSET property kind.")
		@warning_ignore("assert_always_false")
		assert(false)
	
	var processed = {}
	while frontier:
		# This should really be improved with a priority queue
		# But that's a pain in the ass to implement
		# TODO Priority Queue???
		var curr_item = Utils.array_custom_max(Utils.dict_items(frontier), 
						func(x, y): return x[1][1] > y[1][1])
		var curr_tile = curr_item[0]
		var prev_tile = curr_item[1][0]
		var curr_stat = curr_item[1][1]
		var found = frontier.erase(curr_tile)
		if not found: printerr("Failed to find key in dictionary: " + str(curr_tile))
		processed[curr_tile] = prev_tile
		
		for neighbour in get_neighbours(curr_tile.tile_pos, curr_stat, combatant, property, map_size):
			if neighbour[0] in processed:
				continue
			if neighbour[0] in frontier:
				# If the tile is already in the frontier, and it was reached with
				# more speed to spare than the "neighbour" tile. Then skip neighbour.
				if neighbour[1] <= frontier[neighbour[0]][1]:
					continue
			frontier[neighbour[0]] = [curr_tile, neighbour[1]]
	return processed

# Returns Vectors(-1, -1) if no landable tile is found
static func find_closest_landable_tile(tile_pos: Vector2i, 
	combatant_type: ENUMS.COMBATANT_TYPE, unit_owner: Player, unit_tile_pos: Vector2i) -> Vector2i:
	var curr_search_radius: int = 1
	var atleast_one_tile_in_map_was_processed = false
	# The radius is defined with a manhattan distance
	# So the set of vectors that are this far away form a square around the center point
	while true:
		# Get all vectors that are curr_search_radius away.
		var square_side_length = (curr_search_radius*2)+1
		# curr vec starts out as the bottom left of the square
		# We continue by moving clockwise around the perimeter of the square, 
		# starting in the north direction
		var curr_vec = tile_pos + (ConstData.INTER_CARDINALS[ENUMS.DIRECTION.SW]*curr_search_radius)
		for dir in ConstData.CARDINALS.values():
			for i in range(1, square_side_length+1):
				curr_vec += dir
				if curr_vec in AUTO.vec_2_tile:
					atleast_one_tile_in_map_was_processed = true
					if MapTools.can_land_on(AUTO.vec_2_tile[curr_vec], combatant_type, unit_owner, unit_tile_pos):
						return curr_vec
		curr_search_radius += 1
		# This means that for the current square readius, all of the tiles are
		# outside the bounds. This assumes the map is convex.
		if not atleast_one_tile_in_map_was_processed:
			return -Vector2i.ONE
	# Unreachable code
	assert(false)
	return Vector2i.ZERO
