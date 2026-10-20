extends Node2D
class_name Villager

var u: Unit

func init(_u: Unit) -> Villager:
	u = _u
	name = _u.name + "-VILLAGER"
	return self

# Input is an array of tile positions where the castle is to be placed
func build_large_building(locations: Array, combatant_enum: ENUMS.COMBATANT_NAME) -> void:
	# Find the top left corner by finding the tile pos closest to the origin
	var corner = Utils.array_custom_min(locations, func(x,y): return (x.x+x.y)<(y.x+y.y))
	# The corner is needed so that we can place the sprite there and
	# scale it by 2x2.
	var err = rpc("build_selected_building_real", combatant_enum, corner)
	if err: 
		u.P.gm.logger.log_rpc_error("build_selected_building_real", err)
		return

func build_selected_building(index: int) -> bool:
	assert(u.P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	if u.P.fake_combatant: 
		u.P.fake_combatant.die()
		u.P.fake_combatant = null
	var action = u.P.get_menu_action_and_del(index)
	if action == "cancel":
		u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
		u.P.gm.hide_corner_pop_ups()
		return false
	var building_name = action.to_upper().split(" ")[0]
	var building_enum = ENUMS.COMBATANT_NAME[building_name]
	if building_enum in ConstData.LARGE_BUILDINGS:
		# Check if the player has enough money to construct the building
		# before letting them select the location.
		var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[building_enum]
		var err_msg = u.P.player.has_enough_resources(data.get_food_and_gold_cost(u.P.player))
		if not err_msg:
			u.P.gm.state = ENUMS.GAME_STATE.SELECTING_CASTLE_LOCATION
			u.P.gm.uiManager.prev_selected_large_building = building_enum
			var possible_castle_locs := CanBuildX.get_possible_castle_locations(u.P.tile)
			u.P.gm.tilemap_highlighter.turn_on_highlight(possible_castle_locs.values()[0], ENUMS.HIGHLIGHT_COLOR.YELLOW)
			return false
		else:
			u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
			u.P.gm._root.create_notification_real(err_msg)
			u.P.gm.hide_corner_pop_ups()
			return false
	var err = rpc("build_selected_building_real", building_enum, u.P.tile_pos)
	if err:
		u.P.gm.logger.log_rpc_error("build_selected_building_real", err)
		return false
	return u.P.tile_pos in AUTO.vec_2_building

@rpc("any_peer", "call_local")
func build_selected_building_real(building_name: ENUMS.COMBATANT_NAME, location: Vector2i) -> bool:
	var building_name_str := Utils.enum_to_str(ENUMS.COMBATANT_NAME, building_name)
	var args := {"building_name": building_name_str, "location": var_to_str(location)}
	u.P.gm.logger.log_rpc("build_selected_building_real", args, self)
	var new_building = Building.create_building(building_name, 
								location, u.P.gm, u.P.player, true, true, true, 
								ConstData.BORN_HEALTH, false, false, false, "")
	# Unable to construct building
	if new_building == null:
		if u.P.gm.is_current_player():
			u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
		return false
	
	for player in u.P.gm.players:
		TechTree.apply_visibility_for_spies_tech(new_building, player)
	
	u.P.gm.get_node("Combatants").add_child(new_building)
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()
	return true

@rpc("any_peer", "call_local")
func demolish_building_real():
	u.P.gm.logger.log_rpc("demolish_building_real", {}, self)
	
	var building: Building = AUTO.vec_2_building[u.P.tile_pos]
	var food_and_gold_cost = building.demolish_self(false)
	# Gain money from demolition
	u.P.player.food += food_and_gold_cost.x
	u.P.player.gold += food_and_gold_cost.y
	u.P.gm.update_label()
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

@rpc("any_peer", "call_local")
func finish_building_real():
	u.P.gm.logger.log_rpc("finish_building_real", {}, self)
	
	var building: Building = AUTO.vec_2_building[u.P.tile_pos]
	var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[building.P.combatant_enum]
	var err_msg = u.P.player.take_away_resources(data.get_food_and_gold_cost(u.P.player)/2)
	if err_msg:
		if u.P.gm.is_current_player():
			u.P.gm._root.create_notification_real(err_msg)
			u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
		return
	building.is_being_built = true
	u.P.player.day_starting.connect(building.P.gain_birth_health, CONNECT_ONE_SHOT)
	
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

@rpc("any_peer", "call_local")
func repair_building_real():
	u.P.gm.logger.log_rpc("repair_building_real", {}, self)
	
	var building: Building = AUTO.vec_2_building[u.P.tile_pos]
	var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[building.P.combatant_enum]
	var err_msg = u.P.player.take_away_resources(data.get_food_and_gold_cost(u.P.player)/2)
	if err_msg:
		if u.P.gm.is_current_player():
			u.P.gm._root.create_notification_real(err_msg)
			u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
		return
	building.P.health = ConstData.MAX_HEALTH
	
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

# This function can only be called on a villager
# We assume that the villager can't get on impassible tiles.
func get_possible_buildables() -> Array:
	if not (ENUMS.ABILITY.BUILD in u.P.abilities): return []
	var buildings = []
	if CanBuildX.can_build_mine(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.MINE)
	if CanBuildX.can_build_mill(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.MILL)
	if CanBuildX.can_build_farm(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.FARM)
	if CanBuildX.can_build_tc(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.TOWN_CENTER)
	if CanBuildX.can_build_town_building(u.P.player, u.P.tile):
		buildings.append_array(get_buildable_town_buildings())
	if CanBuildX.can_build_tower(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.TOWER)
	if CanBuildX.can_build_castle(u.P.player, u.P.tile):
		buildings.append(ENUMS.COMBATANT_NAME.CASTLE)
	if CanBuildX.can_build_wonder(u.P.player):
		buildings.append(ENUMS.COMBATANT_NAME.WONDER)
	if ExperimentFlags.NAVAL_UNITS:
		if CanBuildX.can_build_port(u.P.player, u.P.tile):
			buildings.append(ENUMS.COMBATANT_NAME.PORT)
	return buildings

func get_buildable_town_buildings() -> Array[ENUMS.COMBATANT_NAME]:
	var buildings: Array[ENUMS.COMBATANT_NAME] = []
	for age in ENUMS.AGE.values():
		if age == ENUMS.AGE.UNSET:
			continue
		if age > u.P.player.age:
			break
		for building in ConstData.AGE_TO_BUILDINGS[age]:
			if building in ConstData.TOWN_BUILDINGS:
				buildings.append(building)
	return buildings
