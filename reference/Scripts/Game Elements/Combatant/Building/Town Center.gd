extends Node2D
class_name TownCenter

var b: Building

func init(_b: Building) -> TownCenter:
	b = _b
	name = _b.name + "-TOWN_CENTER"
	b.P.fully_born.connect(capture_adjacents_if_possible, CONNECT_ONE_SHOT)
	return self

func get_town_buildings(check_ownership: bool) -> Array[Building]:
	var adj := MapTools.get_adjacent_buildings(b.P.tile_pos, b.P.gm.map_size)
	var diag := MapTools.get_diagonal_buildings(b.P.tile_pos, b.P.gm.map_size)
	var town_buildings: Array[Building] = []
	for building: Building in adj+diag:
		if not (building.P.combatant_enum in ConstData.TOWN_BUILDINGS or building.P.combatant_enum == ENUMS.COMBATANT_NAME.TOWER):
			continue
		if check_ownership and building.P.player != b.P.player:
			continue
		town_buildings.append(building)
	return town_buildings

func demolish_self(analytic_only: bool) -> Vector2i:
	var food_and_gold_cost := Vector2i.ZERO
	for town_building: Building in get_town_buildings(true):
		# Gain money from demolition
		var town_data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[town_building.P.combatant_enum]
		food_and_gold_cost += (town_data.get_food_and_gold_cost(b.P.player)/2)
		if not analytic_only:
			town_building.P.die(false)
	return food_and_gold_cost

func capture_adjacents_if_possible():
	var captured: int = 0
	for town_building in get_town_buildings(false):
		if town_building.is_surrendered:
			town_building.get_captured(b.P)
			captured += 1
	if captured>0:
		b.P.gm._root.create_notification_broadcast("%s has captured %d town buildings." % \
			[Utils.enum_to_str(ENUMS.PLAYER_NAME,b.P.player.player_name), captured])

func die():
	for tb in get_town_buildings(true):
		tb.surrender()
