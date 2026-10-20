class_name MapToGraph

# Returns an array of 5-tuples. {start: Vector2i, end: Vector2i, path: Array, path_length: int, path_cost: float}
static func calculate_pairwise_paths(graph: AStar2D, nodes_of_interest: Array[Vector2i]) -> Array:
	# Calulate paths between all centroids.
	var edges := []
	for c1c2 in Numpy.upper_triangular(nodes_of_interest):
		var c1: Vector2i = c1c2[0]
		var c2: Vector2i = c1c2[1]
		var path := graph.get_point_path(hash(c1), hash(c2))
		edges.append([c1, c2, path, len(path), Utils.get_existing_path_cost(graph, path)])
	return edges

# Initalize the astar grid to represent the movement cost for each tile type.
# Vertex weight is a function that takesa Vector2i and returns a weight.
static func create_a_star_grid(map_size: Vector2i, vertex_weight: Callable, map: Array) -> AStar2D:
	var astar = AStar2D.new()
	for y in range(map_size.y):
		for x in range(map_size.x):
			var loc := Vector2i(x,y)
			var node_weight = vertex_weight.call(loc, map)
			astar.add_point(hash(loc), loc, node_weight)
			for adj_loc in MapTools.generate_adjacent_tile_poss_in_map(loc, map_size):
				if not astar.has_point(hash(adj_loc)): continue
				if astar.are_points_connected(hash(adj_loc), hash(loc)): continue
				astar.connect_points(hash(loc), hash(adj_loc))
	return astar
