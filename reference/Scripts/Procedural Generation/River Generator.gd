class_name RiverGenerator

# Return type is a dictionary of type Vector2i to Array of Vector2i.
# The cluster key is present in the array and is chosen to be the center of the array.
static func _get_clusters(map: Array, condition: Callable, map_size: Vector2i) -> Dictionary:
	var target_tiles := {}
	for y in range(map_size.y):
		for x in range(map_size.x):
			if condition.call(map[y][x]):
				HashSet.add(target_tiles, Vector2i(x, y))
	var clusters := {}
	while target_tiles:
		# Pick a target tile at random and start doing BFS
		var start = target_tiles.keys()[0]
		HashSet.remove(target_tiles, start)
		var frontier = [start]
		var curr_cluster := [start]
		clusters[start] = curr_cluster
		while frontier:
			var tile = frontier.pop_back()
			var adj_locs := MapTools.generate_adjacent_tile_poss_in_map(tile, map_size)
			var adj_mountains := adj_locs.filter(func(x): return x in target_tiles)
			HashSet.remove_all(target_tiles, adj_mountains)
			curr_cluster.append_array(adj_mountains)
			frontier.append_array(adj_mountains)
		# Pick cluster key that is central.
		var center = Utils.array_custom_min_2(curr_cluster, 
			func(x): return Utils.sum(curr_cluster.map(
				func(c): return Utils.manhattan_distance(c, x))))
		clusters[center] = clusters[start]
		if start != center:
			Utils.safe_erase(clusters, start)
	return clusters

static func create_rivers(alt_noise: FastNoiseLite, map: Array, map_size: Vector2i, _num_rivers: int):
	# Create a clustering of mountains and oceans.
	var mountains := _get_clusters(map, func(x): return x == ENUMS.TILE_TYPE.MOUNTAIN or x == ENUMS.TILE_TYPE.DESERT_MOUNTAIN, map_size)
	var oceans := _get_clusters(map, func(x): return x == ENUMS.TILE_TYPE.OCEAN, map_size)
	if len(mountains) == 0 or len(oceans) == 0:
		return
	
	# Pick the furthest mountain-ocean pair.
	var pairs := Numpy.cartesian_product(mountains.keys(), oceans.keys())
	var max_dist_pair = Utils.array_custom_max_2(pairs, func(x): return Utils.manhattan_distance(x[0], x[1]))
	var start = max_dist_pair[0]
	var end = max_dist_pair[1]
	# Perform A-Star
	var tile_type_weights := {
		ENUMS.TILE_TYPE.PLAINS: 0,
		ENUMS.TILE_TYPE.FOREST: 0.2,
		ENUMS.TILE_TYPE.SWAMP: 0.2,
		ENUMS.TILE_TYPE.HILLS: 0.4,
		ENUMS.TILE_TYPE.MOUNTAIN: 0.6,
		ENUMS.TILE_TYPE.DESERT_MOUNTAIN: 0.8,
		ENUMS.TILE_TYPE.DESERT: 0.8,
		ENUMS.TILE_TYPE.DESERT_HILLS: 0.8,
		ENUMS.TILE_TYPE.OCEAN: 10,
	}
	var vertex_weight_func := func (loc: Vector2i, _map: Array) -> float:
		var rand_noise := alt_noise.get_noise_2d(map_size.x+loc.x, map_size.y+loc.y)
		var alt := alt_noise.get_noise_2d(loc.x, loc.y)
		# Normalize weight to between 0 and 1.
		# Negative weights are not allowed for path finding.
		alt = (alt+1)*5
		rand_noise = (rand_noise+1)*5
		var tile_type: ENUMS.TILE_TYPE = _map[loc.y][loc.x]
		return tile_type_weights[tile_type]/5
	var astar := MapToGraph.create_a_star_grid(map_size, vertex_weight_func, map)
	var river = astar.get_point_path(hash(start), hash(end))
	print(len(river))
	for loc in river:
		map[loc.y][loc.x] = ENUMS.TILE_TYPE.ROAD
