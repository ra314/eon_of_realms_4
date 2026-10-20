extends Node2D
class_name Mill

var b: Building

func init(_b: Building) -> Mill:
	b = _b
	name = _b.name + "-MILL"
	b.P.fully_born.connect(capture_adjacents_if_possible, CONNECT_ONE_SHOT)
	return self

func get_farms(check_ownership: bool) -> Array[Building]:
	var farms: Array[Building] = []
	for adj_building: Building in MapTools.get_adjacent_buildings(b.P.tile_pos, b.P.gm.map_size):
		if adj_building.P.combatant_enum != ENUMS.COMBATANT_NAME.FARM:
			continue
		if check_ownership and adj_building.P.player != b.P.player:
			continue
		farms.append(adj_building)
	return farms

func demolish_self(analytic_only: bool) -> Vector2i:
	var food_and_gold_cost := Vector2i.ZERO
	for farm: Building in get_farms(true):
		# Gain money from demolition
		var farm_data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[farm.P.combatant_enum]
		food_and_gold_cost += (farm_data.get_food_and_gold_cost(b.P.player)/2)
		if not analytic_only:
			farm.P.die(false)
	return food_and_gold_cost

func capture_adjacents_if_possible():
	var captured: int = 0
	# We're not actually sure who the owners of the farm were meant to be
	# so we ignore that check here when recapturing.
	for farm in get_farms(false):
		if farm.is_surrendered:
			farm.get_captured(b.P)
			captured += 1
	if captured>0:
		b.P.gm._root.create_notification_broadcast("%s has captured %d farms." % \
			[Utils.enum_to_str(ENUMS.PLAYER_NAME,b.P.player.player_name), captured])

func die():
	for farm in get_farms(true):
		farm.surrender()
