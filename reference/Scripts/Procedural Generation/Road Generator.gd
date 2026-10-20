extends Node
class_name RoadGenerator

# Mapping between generic tile to road tile, so we get the aesthetics right
# when replacing tiles with a road.
const tile_to_road_map = {
	# Mappings to get specific road tiles instead of the generic ones.
	ENUMS.TILE_TYPE.OCEAN: ENUMS.TILE_TYPE.BRIDGE,
	ENUMS.TILE_TYPE.RIVER: ENUMS.TILE_TYPE.BRIDGE,
	ENUMS.TILE_TYPE.PLAINS: ENUMS.TILE_TYPE.PLAINS_ROAD,
	ENUMS.TILE_TYPE.DESERT: ENUMS.TILE_TYPE.DESERT_ROAD,
	ENUMS.TILE_TYPE.DESERT_HILLS: ENUMS.TILE_TYPE.DESERT_ROAD,
	ENUMS.TILE_TYPE.HILLS: ENUMS.TILE_TYPE.HILLS_ROAD,
	ENUMS.TILE_TYPE.MOUNTAIN: ENUMS.TILE_TYPE.MOUNTAIN_ROAD,
	# Mappings to prevent specific road tiles from being converted to generic road tiles.
	ENUMS.TILE_TYPE.BRIDGE: ENUMS.TILE_TYPE.BRIDGE,
	ENUMS.TILE_TYPE.PLAINS_ROAD: ENUMS.TILE_TYPE.PLAINS_ROAD,
	ENUMS.TILE_TYPE.DESERT_ROAD: ENUMS.TILE_TYPE.DESERT_ROAD,
	ENUMS.TILE_TYPE.HILLS_ROAD: ENUMS.TILE_TYPE.HILLS_ROAD,
	ENUMS.TILE_TYPE.MOUNTAIN_ROAD: ENUMS.TILE_TYPE.MOUNTAIN_ROAD,
}

enum STRAT {
	UNSET, 								# Asserts false.
	TSP, 								# Use travelling salesman problem to connect centroids.
	MST, 								# Use minimum spanning tree to connect centroids.
	MIN_WEIGHT_K_SPANNING_SUB_GRAPH, 
	# Try to heuristically solve the mininum weight k-spanning sub graph problem.
	# Starts with a complete graph, and randomly removes edges until the connectivity reaches k.
	# Finds the graph with the lowest edge sum after many iterations.
	SLIME_MOULD,						# Use the slime mould algorithm to generate connectivity.
	ITERATIVE_CUM_DIST_MIN,
	# Iteratively minimise the cumulative distance between centroids by adding roads.
	# Recompute the paths between centroids after adding each road.
}

static func add_road_tiles_to_map_from_parity(map: Array, map_size: Vector2i, parity_map: Array) -> void:
	for y in range(map_size.y):
		for x in range(map_size.x):
			if map[y][x] is String:
				map[y][x] = Utils.str_to_enum(ENUMS.TILE_TYPE, map[y][x])
			if parity_map[y][x]:
				var tile_type: ENUMS.TILE_TYPE = map[y][x]
				map[y][x] = tile_to_road_map.get(tile_type, ENUMS.TILE_TYPE.ROAD)

static func add_road_tiles_to_map_from_path(map: Array, map_size: Vector2i, path: Array) -> void:
	for point: Vector2i in path:
		var y = point.y
		var x = point.x
		var tile_type: ENUMS.TILE_TYPE = map[y][x]
		map[y][x] = tile_to_road_map.get(tile_type, ENUMS.TILE_TYPE.ROAD)

static func convert_paths_into_parity_map(map_size: Vector2i, paths: Array) -> Array:
	var parity_map = Numpy.zeros([map_size.y, map_size.x])
	for y in range(map_size.y):
		for x in range(map_size.x):
			parity_map[y][x] = false
	for path in paths:
		for loc: Vector2i in path:
			parity_map[loc.y][loc.x] = true
	return parity_map

# Take in an array of 3-tuples. {start: Vector2i, end: Vector2i, path_length: int}
static func get_paths_from_3_tuples(graph: AStar2D, _3_tuples: Array) -> Array:
	var paths := []
	for _3_tuple in _3_tuples:
		var start = _3_tuple[0]
		var end = _3_tuple[1]
		paths.append(graph.get_point_path(hash(start), hash(end)))
	return paths

static func compute_2d_vertex_weight_array(map_size: Vector2i, _map: Array, vertex_weight: Callable) -> Array:
	var _2d_vertex_weight_array = Numpy.zeros([map_size.y, map_size.x])
	for y in range(map_size.y):
		for x in range(map_size.x):
			_2d_vertex_weight_array[y][x] = vertex_weight.call(Vector2i(y,x), _map)
	return _2d_vertex_weight_array

static func score_connectivity(graph: AStar2D, nodes_of_interest: Array[Vector2i]) -> int:
	return Utils.sum(MapToGraph.calculate_pairwise_paths(graph, nodes_of_interest).map(func(x): return x[4]))

static func create_astar_with_roads(curr_map: Array, map_size: Vector2i, vertex_weight: Callable, paths: Array) -> AStar2D:
	var parity_map = convert_paths_into_parity_map(map_size, paths)
	add_road_tiles_to_map_from_parity(curr_map, map_size, parity_map)
	return MapToGraph.create_a_star_grid(map_size, vertex_weight, curr_map)

# Take in resources as Dictionary[Vector2i]:ENUMS.RESOURCE
static func create_roads(generator: MapGenerator, map: Array, map_size: Vector2i, resources: Dictionary, strategy: STRAT) -> void:
	# Create clusters for the resources on the map.
	@warning_ignore("unassigned_variable")
	var resource_locs: Array[Vector2i]
	resource_locs.assign(resources.keys())
	var clusterings := KMeans.auto_compute(resource_locs, 10, 20)
	@warning_ignore("unassigned_variable")
	var centroids: Array[Vector2i]
	centroids.assign(clusterings.keys())
	
	# Construct an a_star graph which contains all the edge connections between tiles.
	var vertex_weight_func := func (loc: Vector2i, _map: Array) -> int:
		var speed_cost := (ConstData.TILE_TYPE_TO_DATA[_map[loc.y][loc.x]] as TileDatta).speed_cost
		if _map[loc.y][loc.x] == ENUMS.TILE_TYPE.SWAMP: speed_cost = 10000
		if _map[loc.y][loc.x] == ENUMS.TILE_TYPE.OCEAN or _map[loc.y][loc.x] == ENUMS.TILE_TYPE.RIVER: speed_cost = 10
		return speed_cost
	var astar := MapToGraph.create_a_star_grid(map_size, vertex_weight_func, map)
	var start_end_and_cost := MapToGraph.calculate_pairwise_paths(astar, centroids).map(func(x): return [x[0], x[1], x[4]])
	var road_parity_map: Array
	match strategy:
		STRAT.UNSET:
			assert(false)
		STRAT.TSP:
			var roads_to_keep = BoostGraphLib.new().compute_travelling_salesman_problem(start_end_and_cost)
			var paths = get_paths_from_3_tuples(astar, roads_to_keep)
			road_parity_map = convert_paths_into_parity_map(map_size, paths)
		STRAT.MST:
			var roads_to_keep = BoostGraphLib.new().compute_minimum_spanning_tree(start_end_and_cost)
			var paths = get_paths_from_3_tuples(astar, roads_to_keep)
			road_parity_map = convert_paths_into_parity_map(map_size, paths)
		STRAT.MIN_WEIGHT_K_SPANNING_SUB_GRAPH:
			const k = 2
			const iterations = 100
			var roads_to_keep = BoostGraphLib.new().compute_min_weight_k_spanning_sub_graph(start_end_and_cost, k, iterations)
			var paths = get_paths_from_3_tuples(astar, roads_to_keep)
			road_parity_map = convert_paths_into_parity_map(map_size, paths)
		STRAT.SLIME_MOULD:
			var trail_deposition_rate = 5
			var diffusion_factor = 0.1
			var population_fill_rate = 0.05
			var num_iterations = 1000
			var visibility_threshold = 0.5
			var vertex_weight_2d_array := compute_2d_vertex_weight_array(map_size, map, vertex_weight_func)
			
			var slime_mould := SlimeMould.new()
			slime_mould.road_draw.connect(generator._on_road_draw)
			road_parity_map = slime_mould.compute_slime_mould_network(vertex_weight_2d_array, 
				centroids, trail_deposition_rate, diffusion_factor,
				population_fill_rate, num_iterations, visibility_threshold)
		STRAT.ITERATIVE_CUM_DIST_MIN:
			var avoid_resource_vertex_weight_func := func (loc: Vector2i, _map: Array) -> int:
				if loc in resources: return 10000
				return vertex_weight_func.call(loc, _map)
			const num_roads = 5
			var paths := []
			for road_number in range(num_roads):
				print("Creating road number ", road_number)
				# Store min scores and paths for current iterations.
				var min_score = 2**20
				var min_score_path = []
				var base_astar := create_astar_with_roads(map.duplicate(true), map_size, avoid_resource_vertex_weight_func, paths)
				# Iterate over all pairwise paths to find the best road to add
				for path_3_tuples in MapToGraph.calculate_pairwise_paths(base_astar, centroids):
					var curr_path: Array[Vector2i]
					curr_path.assign(path_3_tuples[2])
					var curr_astar := create_astar_with_roads(map.duplicate(true), map_size, avoid_resource_vertex_weight_func, paths+[curr_path])
					var score = score_connectivity(curr_astar, centroids)
					if score < min_score:
						min_score = score
						min_score_path = curr_path
				paths.append(min_score_path)
			road_parity_map = convert_paths_into_parity_map(map_size, paths)
	
	#add_road_tiles_to_map_from_parity(map, map_size, road_parity_map)
