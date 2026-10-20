class_name CanBuildX

### Building related code ###
const UNBUILDABLE_TILE_TYPES = {ENUMS.TILE_TYPE.SWAMP:1, ENUMS.TILE_TYPE.BRIDGE:1, ENUMS.TILE_TYPE.FORD:1}
static func build_pre_validation(player: Player, tile: Tile) -> bool:
	if tile.tile_type in UNBUILDABLE_TILE_TYPES: return false
	if tile.tile_type in MapTools.IMPASSABLE_TILES: return false
	if tile.tile_pos in AUTO.vec_2_building: return false
	if tile.tile_pos in AUTO.vec_2_unit:
		var unit: Unit = AUTO.vec_2_unit[tile.tile_pos]
		if unit.P.player.team_enum != player.team_enum:
			return false
	return true

static func is_on_non_consumable_resource(tile: Tile) -> bool:
	if tile.tile_pos in AUTO.vec_2_resource:
		var resource: GResource = AUTO.vec_2_resource[tile.tile_pos]
		return not resource.resource_enum in ConstData.CONSUMABLE_RESOURCE_ENUMS
	return false

static func build_TC_pre_validation(player: Player, tile: Tile) -> bool:
	if not build_pre_validation(player, tile): return false
	if is_on_non_consumable_resource(tile): 
		return false
	return not (tile.tile_type in {ENUMS.TILE_TYPE.MOUNTAIN:1, ENUMS.TILE_TYPE.MOUNTAIN_ROAD:1})

static func build_TC_improvement_pre_validation(player: Player, tile: Tile) -> bool:
	if not build_TC_pre_validation(player, tile): return false
	return player.has_TC()

static func is_tile_clear_for_castle(player: Player, tile: Tile) -> bool:
	if is_on_non_consumable_resource(tile): return false
	return build_pre_validation(player, tile)

# Return an array of array of vector2i
static func get_possible_castle_locations(tile: Tile) -> Dictionary:
	var retval := {}
	var player: Player = AUTO.vec_2_unit[tile.tile_pos].P.player
	# Check if any of the 4 orientations for the castle will work
	var diags := MapTools.generate_diagonal_tile_poss_in_map(tile.tile_pos, player.gm.map_size)
	for diag_tile_pos: Vector2i in diags:
		var dir = ConstData.DELTA_TO_DIR[diag_tile_pos-tile.tile_pos] as ENUMS.DIRECTION
		var square_tile_poss = MapTools.generate_square_tile_poss_in_map(tile.tile_pos, diag_tile_pos)
		var square_tiles = square_tile_poss.map(func(x): return AUTO.vec_2_tile[x])
		if square_tiles.all(func(x): return is_tile_clear_for_castle(player, x)):
			retval[dir] = square_tile_poss
	return retval

static func can_build_castle(player: Player, tile: Tile) -> bool:
	if not player.has_TC(): return false
	if player.age < ENUMS.AGE.CASTLE: return false
	var num_castles = player.building_counts.get(ENUMS.COMBATANT_NAME.CASTLE, 0)
	if num_castles >= player.calc_castle_cap(): return false
	return len(get_possible_castle_locations(tile)) > 0

static func can_build_wonder(player: Player) -> bool:
	if not player.has_TC(): return false
	if player.age < ENUMS.AGE.IMPERIAL: return false
	var num_wonders = player.building_counts.get(ENUMS.COMBATANT_NAME.WONDER,0)
	return num_wonders == 0

const TOWN_CENTER_MIN_DISTANCE = 6
static func can_build_tc(player: Player, tile: Tile) -> bool:
	if not build_TC_pre_validation(player, tile): return false
	# Checking for building a town center
	var town_centers = AUTO.get_all_buildings().filter(
				func(x): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER)
	var my_town_centers = town_centers.filter(func(x): return x.P.player==player)
	# Adhering to TC cap
	if len(my_town_centers) >= ConstData.MAX_TCS:
		return false
	var tc_distances = town_centers.map(func(tc): return Utils.manhattan_distance(tc.P.tile_pos, tile.tile_pos))
	# Check if any distance is smaller than the min distance
	return not tc_distances.any(func(x): return x < TOWN_CENTER_MIN_DISTANCE)

# If the tile is diagonal to your TC, and you in the second age or higher
# you can build a tower.
static func can_build_tower(player: Player, tile: Tile) -> bool:
	if not build_TC_improvement_pre_validation(player, tile): return false
	for building: Building in MapTools.get_diagonal_building(tile.tile_pos, ENUMS.COMBATANT_NAME.TOWN_CENTER, player.gm.map_size):
		if building.P.player != player:
			return false
		if building.is_being_built or building.is_surrendered:
			return false
		if player.age == ENUMS.AGE.DARK:
			return false
		return true
	return false
 
static func can_build_town_building(player: Player, tile: Tile) -> bool:
	if not build_TC_improvement_pre_validation(player, tile): return false
	for building: Building in MapTools.get_adjacent_building(tile.tile_pos, ENUMS.COMBATANT_NAME.TOWN_CENTER, player.gm.map_size):
		if building.P.player != player:
			return false
		if building.is_being_built or building.is_surrendered:
			return false
		return true
	return false

static func can_build_farm(player: Player, tile: Tile) -> bool:
	if not player.has_TC(): return false
	if not build_pre_validation(player, tile): return false
	for building in MapTools.get_adjacent_building(tile.tile_pos, ENUMS.COMBATANT_NAME.MILL, player.gm.map_size):
		building = building as Building
		# The adj tile has to contain a mill owned by you
		if building.P.player == player:
			# You can't build a farm if the mill isn't fully built.
			if not building.is_being_built:
				# and the curr tile has to be a plain.
				if tile.tile_type == ENUMS.TILE_TYPE.PLAINS:
					return true
	return false

static func can_build_mine(player: Player, tile: Tile) -> bool:
	if not player.has_TC(): return false
	if not build_pre_validation(player, tile): return false
	if tile.tile_pos in AUTO.vec_2_resource:
		var resource: GResource = AUTO.vec_2_resource[tile.tile_pos]
		if resource.resource_enum == ENUMS.RESOURCE.GOLD:
			return true
	return false

static func can_build_mill(player: Player, tile: Tile) -> bool:
	if not player.has_TC(): return false
	if not build_pre_validation(player, tile): return false
	if tile.tile_pos in AUTO.vec_2_resource:
		var resource: GResource = AUTO.vec_2_resource[tile.tile_pos]
		if resource.resource_enum == ENUMS.RESOURCE.FOOD:
			return true
	return false

static func can_build_port(player: Player, tile: Tile) -> bool:
	if not player.has_TC(): return false
	if not build_pre_validation(player, tile): return false
	if tile.tile_pos in AUTO.vec_2_resource: return false
	# Check if the port is adjacent to a river or ocean
	for adj_tile in MapTools.get_adjacent_tiles(tile, Vector2i.ZERO):
		adj_tile = adj_tile as Tile
		if adj_tile.tile_type in [ENUMS.TILE_TYPE.RIVER, ENUMS.TILE_TYPE.OCEAN]:
			return true
	return false
