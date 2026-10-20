extends Node2D
class_name Monk

var u: Unit

func init(_u: Unit) -> Monk:
	u = _u
	name = _u.name + "-MONK"
	return self

func get_heal_amount() -> int:
	var heal_amount := 0
	if ENUMS.ABILITY.HEAL in u.P.abilities:
		heal_amount = 20
	elif ENUMS.ABILITY.IMPROVED_HEAL in u.P.abilities:
		heal_amount = 30
	if ENUMS.TECH.REDEMPTION in u.P.player.techs:
		heal_amount += 5
	if ENUMS.TECH.ATONEMENT in u.P.player.techs:
		heal_amount += 5
	return heal_amount

func get_convert_percent() -> int:
	var conversion_prob := 0
	# TODO identify the right probabilities for conversion
	if ENUMS.ABILITY.CONVERT in u.P.abilities:
		conversion_prob = 20
	elif ENUMS.ABILITY.IMPROVED_CONVERT in u.P.abilities:
		conversion_prob = 30
	if ENUMS.TECH.FERVOR in u.P.player.techs:
		conversion_prob += 5
	if ENUMS.TECH.PRINTING in u.P.player.techs:
		conversion_prob += 5
	return conversion_prob

# You can capture a relic if you are a monk
# Are not currently holding a relic
# Are on a tile containing a relic
func can_capture_relic() -> bool:
	if !u.P.is_holding_relic:
		if u.P.tile_pos in AUTO.vec_2_resource:
			var resource: GResource = AUTO.vec_2_resource[u.P.tile_pos]
			if resource.resource_enum == ENUMS.RESOURCE.RELIC:
				return true
	return false

# You can donate a relic if you are a monk
# Are holding a relic
# Are on a church
# The church doesn't already have a relic
func can_donate_relic() -> bool:
	if u.P.is_holding_relic:
		if u.P.tile_pos in AUTO.vec_2_building:
			var building: Building = AUTO.vec_2_building[u.P.tile_pos]
			if building.church != null:
				return building.church.can_accept_relic()
	return false

func get_convertible_combatants() -> Array:
	var convertibles = []
	for tile_pos in MapTools.generate_tile_poss_in_range(u.P.tile_pos, 2, u.P.gm.map_size):
		if tile_pos in AUTO.vec_2_unit:
			var target = AUTO.vec_2_unit[tile_pos]
			if target.P.player.team_enum != u.P.player.team_enum:
				# Can you convert combatants on buildings? NO
				if not target.P.tile_pos in AUTO.vec_2_building:
					convertibles.append(target.P)
	return convertibles

func get_healable_combatants() -> Array:
	var healables = []
	for target: Unit in MapTools.get_adjacent_units(u.P.tile_pos, u.P.gm.map_size):
		# Can you heal allied units not owned by you? YES
		if target.P.player.team_enum != u.P.player.team_enum:
			continue
		# You can't heal units already at 100
		if target.P.health >= 100:
			continue
		healables.append(target.P)
	return healables

func heal_selected_unit(clicked_tile_pos: Vector2i):
	var healable_combatants = get_healable_combatants()
	u.P.gm.tilemap_highlighter.turn_off_highlight(healable_combatants.map(func(x: Combatant): return x.tile_pos))
	if clicked_tile_pos in AUTO.vec_2_unit:
		var target_unit = AUTO.vec_2_unit[clicked_tile_pos]
		if target_unit.P in healable_combatants:
			heal(target_unit)
			u.P.gm.state = ENUMS.GAME_STATE.UNSET
			u.P.gm.selected_combatant = null
			u.done_real()
			return
	u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
	u.P.gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

func convert_selected_unit(clicked_tile_pos: Vector2i):
	var convertible_combatants = get_convertible_combatants()
	u.P.gm.tilemap_highlighter.turn_off_highlight(convertible_combatants.map(func(x: Combatant): return x.tile_pos))
	if clicked_tile_pos in AUTO.vec_2_unit:
		var target_unit = AUTO.vec_2_unit[clicked_tile_pos]
		if target_unit.P in convertible_combatants:
			convert_unit(target_unit)
			u.P.gm.state = ENUMS.GAME_STATE.UNSET
			u.P.gm.selected_combatant = null
			u.done_real()
			return
	u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
	u.P.gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

func heal(target: Unit):
	assert(target.P.health < 100)
	var heal_amount := get_heal_amount()
	var err = target.rpc("monk_heal_real", heal_amount)
	if err:
		u.P.gm.logger.log_rpc_error("monk_heal_real", err)

func convert_unit(target: Unit):
	assert(target.P.player != u.P.player)
	u.P.gm.logger.log_info("Using RNG to determine if monk conversion works.")
	if RANDOM.rng.randf() <= (get_convert_percent()/100.0):
		var err = target.rpc("monk_convert_real")
		if err:
			u.P.gm.logger.log_rpc_error("monk_convert_real", err)

@rpc("any_peer", "call_local")
func capture_relic() -> void:
	u.P.gm.logger.log_rpc("capture_relic", {}, self)
	u.P.is_holding_relic = true
	var resource: GResource = AUTO.vec_2_resource[u.P.tile_pos]
	resource.die()
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

@rpc("any_peer", "call_local")
func donate_relic():
	u.P.gm.logger.log_rpc("donate_relic", {}, self)
	u.P.is_holding_relic = false
	var building: Building = AUTO.vec_2_building[u.P.tile_pos]
	building.P.is_holding_relic = true
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

static var MONK_ENUMS = {
	ENUMS.COMBATANT_NAME.MONKS:1, 
	ENUMS.COMBATANT_NAME.ELITE_MONKS:1}

static func is_monk(combatant_enum: ENUMS.COMBATANT_NAME) -> bool:
	return combatant_enum in MONK_ENUMS
