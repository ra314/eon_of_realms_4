class_name ResourceGenerator

# Following constants are based on the occurence rate of resources on the asia major map.
# Standard deviations were chosen arbitarily
# Map_size: (32,44) = 1408
# Gold: 18
# Wheat: 19
# Ruins: 18
# Coins: 8
# Goats: 9
# Relics: 10
const ASIA_MAJOR_NUM_TILES := 32.0*44.0
const PARAMS := {
	ENUMS.RESOURCE.GOLD: [18, 4],
	ENUMS.RESOURCE.FOOD: [18, 4],
	ENUMS.RESOURCE.RUINS: [18, 4],
	ENUMS.RESOURCE.COINS: [9, 2],
	ENUMS.RESOURCE.GOAT: [9, 2],
	ENUMS.RESOURCE.RELIC: [9, 2],
}
const CONSUMABLES_NOT_ALLOWED := [
	ENUMS.TILE_TYPE.UNSET, 
	ENUMS.TILE_TYPE.RIVER, 
	ENUMS.TILE_TYPE.OCEAN, 
	ENUMS.TILE_TYPE.BRIDGE, 
	ENUMS.TILE_TYPE.FORD
]

static func _get_allowed_tile_types(resource: ENUMS.RESOURCE) -> Dictionary:
	match resource:
		ENUMS.RESOURCE.GOLD:
			return HashSet.neww([ENUMS.TILE_TYPE.HILLS, ENUMS.TILE_TYPE.MOUNTAIN,
					ENUMS.TILE_TYPE.DESERT_HILLS, ENUMS.TILE_TYPE.DESERT_MOUNTAIN])
		ENUMS.RESOURCE.FOOD:
			return HashSet.neww([ENUMS.TILE_TYPE.PLAINS])
	var all_tile_types = HashSet.neww(ENUMS.TILE_TYPE.values())
	HashSet.remove_all(all_tile_types, CONSUMABLES_NOT_ALLOWED)
	return all_tile_types

# Randomly places resources with a normal distribution based on parameters in PARAMS.
# Resources are constrained in the tiles that they can be placed on.
# Returns Dictionary[Vector2i]:ENUMS.RESOURCE
const INFINITE_LOOP_DETECTOR = 100000
static func create_resources(game_map: Array, map_size: Vector2i, debug: bool) -> Dictionary:
	var resources := {}
	var num_tiles := map_size.x * map_size.y
	# Stratified sampling to avoid clustering of resources
	const SUB_SQUARE_SIZE = 8
	var all_sub_squares := []
	for x in range(floori(map_size.x as float / SUB_SQUARE_SIZE as float)+1):
		for y in range(floori(map_size.y as float / SUB_SQUARE_SIZE as float)+1):
			all_sub_squares.append(Vector2i(x, y))
	for param in PARAMS:
		var resource: ENUMS.RESOURCE = param
		var mean = PARAMS[param][0]/ASIA_MAJOR_NUM_TILES
		var std = PARAMS[param][1]/ASIA_MAJOR_NUM_TILES
		var num_resources = ceil(max(RANDOM.rng.randfn(mean, std)*num_tiles, 0))
		var allowed_tile_types = _get_allowed_tile_types(resource)
		# Selected locations so far for the current resource.
		var curr_locs := []
		var remaining_sub_squares = all_sub_squares.duplicate()
		var i = 0
		while num_resources > 0:
			i += 1
			if i > INFINITE_LOOP_DETECTOR:
				printerr("Failed to create map")
				break
			# Select a random subsquare
			if len(remaining_sub_squares) == 0:
				remaining_sub_squares = all_sub_squares.duplicate()
			var curr_sub_square := RANDOM.select_random_and_remove(remaining_sub_squares) as Vector2i
			var lower := curr_sub_square*SUB_SQUARE_SIZE
			var upper := (curr_sub_square+Vector2i.ONE)*SUB_SQUARE_SIZE
			upper = upper.clamp(Vector2i.ZERO, map_size)
			var allowed_locs := []
			for x in range(lower.x, upper.x):
				for y in range(lower.y, upper.y):
					var loc = Vector2i(x, y)
					# Select a random point within that subsquare
					# var loc := Vector2i(randi_range(lower.x, upper.x), randi_range(lower.y, upper.y))
					if loc in resources:
						continue
					if not (game_map[loc.y][loc.x] in allowed_tile_types):
						continue
					# Food resources are not allowed to be adjacent with other food resources.
					# Or on the border of the map.
					if resource == ENUMS.RESOURCE.FOOD:
						var distances = curr_locs.map(func(o): return Utils.manhattan_distance(loc, o))
						if distances and distances.min() <= 2:
							continue
						if MapTools.is_on_border(loc, map_size):
							continue
					allowed_locs.append(loc)
			if len(allowed_locs) == 0:
				continue
			var selected_loc = allowed_locs.pick_random()
			curr_locs.append(selected_loc)
			resources[selected_loc] = resource
			num_resources -= 1
	_food_post_processing(game_map, map_size, resources, debug)
	return resources

# Farms can be built adjacent to food resources only if the adjacent tile is a plain tile.
# Each tile has 4 adjacent tiles. We aim to have a certain distribution of food tile to adjacent plain tiles.
# We want more food resources when 4 adjacent plains, roughly 40%.
# First we process the existing resources to find the existing distribution.
const PLAIN_DISTRIBUTION = [0.0, 0.1, 0.2, 0.3, 0.4]
static func _food_post_processing(game_map: Array, map_size: Vector2i, resources: Dictionary, debug: bool) -> void:
	var prev_score = INF
	var curr_dist = _get_plain_distribution(game_map, map_size, resources)
	var curr_score = _score_plain_distribution(curr_dist)
	var num_iters = 0
	while curr_score < prev_score and curr_score > 0:
		num_iters += 1
		var delta = range(len(curr_dist)).map(func(i): return curr_dist[i]-PLAIN_DISTRIBUTION[i])
		# Perform the redistribution
		_convert(Utils.arg_max(delta), Utils.arg_min(delta), game_map, map_size, resources)
		# Update variables for while loop
		prev_score = curr_score
		curr_dist = _get_plain_distribution(game_map, map_size, resources)
		curr_score = _score_plain_distribution(curr_dist)
	if debug:
		print("Rebalanced %d food resources to end up with a overall distribution of %s" % [num_iters, curr_dist])

# Finds a random food resource with x_adj plain tiles and converts it to having y_adj plain tiles.
static func _convert(x_adj: int, y_adj: int, game_map: Array, map_size: Vector2i, resources: Dictionary) -> void:
	# Pick a random food tile with the right number of adjacent_plains.
	var candidates := []
	for loc: Vector2i in resources:
		if resources[loc] != ENUMS.RESOURCE.FOOD: continue
		var adj_locs = MapTools.generate_adjacent_tile_poss_in_map(loc, map_size)
		var num_adj_plains := len(adj_locs.filter(func(x): return game_map[x.y][x.x] == ENUMS.TILE_TYPE.PLAINS))
		# You can't take a food with 2-adj plains to 4-adj plains, if the food tile is on the edge of the map
		# and only has 3 total adjacent squares.
		if len(adj_locs) < y_adj: continue
		if num_adj_plains == x_adj:
			candidates.append(loc)
	assert(candidates.size() != 0)
	var candidate = candidates.pick_random()
	var add_plains_bool = x_adj < y_adj
	# Add or remove plain tiles.
	for i in range(abs(x_adj - y_adj)):
		if add_plains_bool:
			# Select a random adjacent non-plains tile and convert it to plains
			var adj_locs = MapTools.generate_adjacent_tile_poss_in_map(candidate, map_size)
			var non_plains_adj = adj_locs.filter(func(loc): return game_map[loc.y][loc.x] != ENUMS.TILE_TYPE.PLAINS)
			assert(non_plains_adj.size() != 0) # No non-plains adjacent tiles available
			var tile_to_convert = non_plains_adj.pick_random()
			game_map[tile_to_convert.y][tile_to_convert.x] = ENUMS.TILE_TYPE.PLAINS
		else:
			# Select a random adjacent plains tile and convert it to a non-plain tile
			var adj_locs = MapTools.generate_adjacent_tile_poss_in_map(candidate, map_size)
			var plains_adj = adj_locs.filter(func(loc): return game_map[loc.y][loc.x] == ENUMS.TILE_TYPE.PLAINS)
			assert(plains_adj.size() != 0) # No plains adjacent tiles available
			var tile_to_convert = plains_adj.pick_random()
			# Sample the 8 tiles that are adjacent to the tile to be converted.
			var eight_nearby_locs = MapTools.generate_adjacent_and_diagonal_tile_poss_in_map(tile_to_convert, map_size)
			var non_plains_adj = eight_nearby_locs.filter(func(loc): return game_map[loc.y][loc.x] != ENUMS.TILE_TYPE.PLAINS) 
			if non_plains_adj:
				var non_plains_adj_candidate = non_plains_adj.pick_random()
				var non_plains_adj_tile_type = game_map[non_plains_adj_candidate.y][non_plains_adj_candidate.x]
				game_map[tile_to_convert.y][tile_to_convert.x] = non_plains_adj_tile_type
			else:
				game_map[tile_to_convert.y][tile_to_convert.x] = ENUMS.TILE_TYPE.HILLS

static func _score_plain_distribution(curr_dist: Array):
	var score = 0
	for i in range(len(curr_dist)):
		var diff = abs(curr_dist[i]-PLAIN_DISTRIBUTION[i])
		# Minimize sum of squares.
		score += (diff*100)**2
	return score

static func _get_plain_distribution(game_map: Array, map_size: Vector2i, resources: Dictionary) -> Array:
	var curr_dist := [0, 0, 0, 0, 0]
	for loc: Vector2i in resources:
		if resources[loc] != ENUMS.RESOURCE.FOOD: continue
		var adj_locs = MapTools.generate_adjacent_tile_poss_in_map(loc, map_size)
		var num_adj_plains := len(adj_locs.filter(func(x): return game_map[x.y][x.x] == ENUMS.TILE_TYPE.PLAINS))
		curr_dist[num_adj_plains] += 1
	var normalizer = Utils.sum(curr_dist)
	return curr_dist.map(func(x): return (x as float)/normalizer)
