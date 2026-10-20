class_name TileClick

static func show_combatant_info(tile_pos: Vector2i, gm: GameManager) -> void:
	var combatants := AUTO.get_occupied_combatant(tile_pos)
	var visible_combatants := combatants.filter(func(x): return x.is_visible_to_player(gm.curr_player))
	if len(visible_combatants) == 0:
		return
	var combatant: Combatant = visible_combatants[-1]
	combatant.C.show_info_in_corner_real()
	if combatant.is_unit():
		combatant.flash_reachable_tiles(ENUMS.BFS_COMBATANT_PROPERTY.SPEED)

static func combatants_to_pick_from(tile_pos: Vector2i, gm: GameManager) -> Array[Combatant]:
	var retval: Array[Combatant] = []
	for combatant in AUTO.get_occupied_combatant(tile_pos):
		if can_select_combatant(combatant, gm):
			retval.append(combatant)
		if combatant.combatant_enum != ENUMS.COMBATANT_NAME.TRANSPORT_BOAT: continue
		var unit: Unit = combatant.C
		for contained_combatant_node_name in unit.contained_combatant_node_names:
			var contained_combatant: Combatant = AUTO.node_name_to_combatant[contained_combatant_node_name]
			if can_select_combatant(contained_combatant, gm):
				retval.append(contained_combatant)
	return retval

static func pick_between_combatants(combatants: Array[Combatant], gm: GameManager) -> void:
	var combatant_names = []
	for combatant in combatants:
		combatant_names.append(Utils.enum_to_str(ENUMS.COMBATANT_NAME, combatant.combatant_enum).capitalize())
	var node_names = combatants.map(func(x): return x.name)
	combatants[0].create_popup_menu(combatant_names, TileClick.pick_between_combatants_callback.bind(gm, node_names))
	gm.selected_combatant = combatants[0]
	gm.state = ENUMS.GAME_STATE.SELECTING_ACTION
	return

static func pick_between_combatants_callback(index: int, gm: GameManager, node_names: Array):
	assert(gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var action = gm.selected_combatant.get_menu_action_and_del(index)
	if action == "cancel":
		gm.selected_combatant = null
		gm.state = ENUMS.GAME_STATE.UNSET
		return
	var combatant: Combatant = AUTO.node_name_to_combatant[node_names[index-1]]
	if combatant.is_building():
		select_building(combatant.C, gm)
	else:
		select_unit(combatant.C, gm)

static func can_select_combatant(combatant: Combatant, gm: GameManager) -> bool:
	if combatant.is_just_born:
		return false
	if gm.curr_player != combatant.player:
		return false
	if combatant.is_building():
		var building: Building = combatant.C
		if building.is_surrendered:
			return false
		return len(building.get_actions()) > 0
	# If combatant is a unit.
	var unit: Unit = combatant.C
	if unit.is_on_transport_boat():
		var transport_boat: Unit = AUTO.vec_2_unit[combatant.tile_pos]
		if transport_boat.has_moved_this_turn:
			return false
		# Check if the transport boat is adjacent to a tile that the contained units can move onto.
		return len(unit.get_reachable_tiles()) > 1
	return not combatant.C.has_moved_this_turn

static func select_unit(unit: Unit, gm: GameManager):
	unit.show_info_in_corner_real()
	gm.selected_combatant = unit.P
	var reachable_tiles := unit.get_reachable_tiles()
	reachable_tiles.append(unit.P.tile)
	var reachable_tile_poss := reachable_tiles.map(func(x: Tile): return x.tile_pos)
	gm.tilemap_highlighter.turn_on_highlight(reachable_tile_poss, ENUMS.HIGHLIGHT_COLOR.YELLOW)
	gm.state = ENUMS.GAME_STATE.MOVING

static func select_building(building: Building, gm: GameManager):
	building.show_info_in_corner_real()
	var actions = building.get_actions()
	gm.selected_combatant = building.P
	building.P.create_popup_menu(actions, building.perform_selected_action)
	gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

static func attack_selected_combatant(tile_pos: Vector2i, gm: GameManager):
	var unit = gm.selected_combatant.C
	var attackable_combatants = unit.get_attackable_combatants()
	var possible_targets = AUTO.get_occupied_combatant(tile_pos)
	gm.tilemap_highlighter.turn_off_highlight(attackable_combatants.map(func(x: Combatant): return x.tile_pos))
	
	if len(possible_targets) != 0:
		var target_combatant: Combatant = possible_targets[-1]
		if (target_combatant in attackable_combatants):
			unit.P.attack(tile_pos, false)
			gm.state = ENUMS.GAME_STATE.UNSET
			gm.selected_combatant = null
			return
	unit.P.create_popup_menu(unit.get_actions(), unit.perform_selected_action)
	gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

static func move_selected_unit(tile_pos: Vector2i, gm: GameManager):
	var unit: Unit = gm.selected_combatant.C
	gm.tilemap_highlighter.turn_off_highlight([unit.P.tile_pos])
	var reachable_tiles = unit.get_reachable_tiles()
	var tiles_positions = reachable_tiles.map(func(x: Tile): return x.tile_pos)
	gm.tilemap_highlighter.turn_off_highlight(tiles_positions)
	if tile_pos in tiles_positions:
		unit.is_moving = true
		unit.move_to(tile_pos)
		# await unit.finished_moving
		unit.P.create_popup_menu(unit.get_actions(), unit.perform_selected_action)
		gm.state = ENUMS.GAME_STATE.SELECTING_ACTION
	else:
		gm.state = ENUMS.GAME_STATE.UNSET
		gm.selected_combatant = null
