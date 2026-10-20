class_name SpawnGenerator

static func _score_spawn(spawn: Vector2i, resources: Dictionary, astar: AStar2D, debug: bool) -> float:
	var score := 0.0
	var perfect_score = len(resources)
	const villager_speed := 7.0
	const resource_weighting := {
		ENUMS.RESOURCE.GOLD: 1,		# Gold is better than food, since you only need 1 day to build a mine.
		ENUMS.RESOURCE.FOOD: 0.75,	# To fully spec out a farm requries 5 days, but produces more economic value overall.
		ENUMS.RESOURCE.RUINS: 0.10, # Ruins are typically at least as good as a goat or coin, with the exception of ambush.
		ENUMS.RESOURCE.GOAT: 0.05,
		ENUMS.RESOURCE.COINS: 0.05,
		ENUMS.RESOURCE.RELIC: 0.01,
		# Relics are only relevant after the third age. For the sake of allowing the players
		# to switch between ages without regenerating the spawn, we will just consider them as not important.
	}
	# Array to store contributions of each resource
	var resource_contributions := []
	
	for loc: Vector2i in resources.keys():
		var resource := resources[loc] as ENUMS.RESOURCE
		var weight = resource_weighting[resource]
		var distance := len(astar.get_point_path(hash(spawn), hash(loc))) as float
		# Discretize the distance, so that we acknowledge the number of days it takes a villager to get somewhere.
		# Movement is discrete in the game, based on your unit's speed.
		distance = ceil(distance/villager_speed)
		# Since we previously check that all players can reach each other.
		# If one player can't reach this resource, then the other can't either and can be skipped.
		if distance == 0: continue
		# Inverse square the distance so that nearer resources are valued much more than further
		# ones which are only important late game. Multiplying by a weighting factor
		# to acknowledge the differnt importances of different kinds of resources.
		var resource_score = (distance ** -2) * weight
		score += resource_score
		# Store resource contribution for sorting and printing later
		resource_contributions.append([Utils.enum_to_str(ENUMS.RESOURCE, resource), loc, resource_score])
	 # Sort resource contributions by score (descending)
	resource_contributions.sort_custom(func(x, y): return x[2] > y[2])
	
	if debug:
		# Print top 5 contributing resources
		print("Top 5 contributing resources for spawn at", spawn)
		for i in range(min(5, resource_contributions.size())):
			var contribution = resource_contributions[i]
			print(i + 1, ". Resource:", contribution[0], ", Score:", contribution[2], ", Loc:", contribution[1])
		
		# Print overall spawn score
		print("Overall score for spawn at", spawn, ":", score / perfect_score)
	
	return score / perfect_score

static func _are_spawn_qualities_equal(spawns: Array[Vector2i], resources: Dictionary, astar: AStar2D, debug: bool) -> bool:
	var scores := spawns.map(func(x): return _score_spawn(x, resources, astar, debug))
	const EQUALITY_THRESHOLD := 0.01
	return (scores.max() - scores.min()) < EQUALITY_THRESHOLD

static func _corner_spawns(map_size: Vector2i) -> Array[Dictionary]:
	var corners := _corners(map_size)
	var spawns := [
		{
			corners["NW"]: ENUMS.COMBATANT_NAME.VILLAGER,
			corners["NW"] + Vector2i.RIGHT: ENUMS.COMBATANT_NAME.HERO,
			corners["NW"] + Vector2i.DOWN: ENUMS.COMBATANT_NAME.MILITIA
		},
		{
			corners["NE"]: ENUMS.COMBATANT_NAME.VILLAGER,
			corners["NE"] + Vector2i.LEFT: ENUMS.COMBATANT_NAME.HERO,
			corners["NE"] + Vector2i.DOWN: ENUMS.COMBATANT_NAME.MILITIA
		},
		{
			corners["SW"]: ENUMS.COMBATANT_NAME.VILLAGER,
			corners["SW"] + Vector2i.RIGHT: ENUMS.COMBATANT_NAME.HERO,
			corners["SW"] + Vector2i.UP: ENUMS.COMBATANT_NAME.MILITIA
		},
		{
			corners["SE"]: ENUMS.COMBATANT_NAME.VILLAGER,
			corners["SE"] + Vector2i.LEFT: ENUMS.COMBATANT_NAME.HERO,
			corners["SE"] + Vector2i.UP: ENUMS.COMBATANT_NAME.MILITIA
		}
	] as Array[Dictionary]
	return spawns

static func _corners(map_size: Vector2i) -> Dictionary:
	var corners := {
		"NW": Vector2i.ZERO,
		"NE": Vector2i(map_size.x - 1, 0),
		"SW": Vector2i(0, map_size.y - 1),
		"SE": map_size - Vector2i.ONE
	}
	return corners

static func _are_spawns_on_land(spawns: Array, map: Array) -> bool:
	for spawn_group in spawns:
		for loc in spawn_group.keys():
			if map[loc.y][loc.x] == ENUMS.TILE_TYPE.OCEAN or map[loc.y][loc.x] == ENUMS.TILE_TYPE.RIVER:
				return false
	return true

static func _graph(map: Array, map_size: Vector2i) -> AStar2D:
	var vertex_weight_func := func (loc: Vector2i, _map: Array) -> int:
		var speed_cost := (ConstData.TILE_TYPE_TO_DATA[_map[loc.y][loc.x]] as TileDatta).speed_cost
		if _map[loc.y][loc.x] == ENUMS.TILE_TYPE.OCEAN or _map[loc.y][loc.x] == ENUMS.TILE_TYPE.RIVER:
			speed_cost = 10000
		return speed_cost
	return MapToGraph.create_a_star_grid(map_size, vertex_weight_func, map)

static func _are_corner_spawns_connected(corner_spawns: Array[Vector2i], astar: AStar2D) -> bool:
	return MapToGraph.calculate_pairwise_paths(astar, corner_spawns).map(func(x): return x[4]).max() < 10000

# Takes an array of size 4 containing spawn positions for 4 teams.
# And returns an array of size 2. We merge together 2 spawns to hopefully improve balance.
static func _merge_corner_spawns(spawns: Array[Dictionary]) -> Array[Dictionary]:
	var s1: Dictionary = spawns[0].duplicate()
	var s2: Dictionary = spawns[3].duplicate()
	# Replace hero with militia in secondary spawn location.
	for spawn in [spawns[1],spawns[2]]:
		for key in spawn:
			if spawn[key] == ENUMS.COMBATANT_NAME.HERO:
				spawn[key] = ENUMS.COMBATANT_NAME.MILITIA
	s1.merge(spawns[1])
	s2.merge(spawns[2])
	return [s1,s2]

# Returns an array of size 4 containing spawn positions for 4 teams.
# eg: [{Vector2i(0,0): HERO, Vector2i(1,0): VILLAGER, Vector2i(0,1): MILITIA}, ...]
# Returns an empty array if a spawn cannot be found.
# Take in resources as Dictionary[Vector2i]:ENUMS.RESOURCE
static func create_spawns(map: Array, map_size: Vector2i, resources: Dictionary, debug: bool) -> Array:
	var astar := _graph(map, map_size)
	var corners: Array[Vector2i]
	corners.assign(_corners(map_size).values())
	var spawns := _corner_spawns(map_size)
	if not _are_spawns_on_land(spawns, map): return []
	if not _are_corner_spawns_connected(corners, astar): return []
	if not _are_spawn_qualities_equal(corners, resources, astar, debug): return []
	return _merge_corner_spawns(spawns)
