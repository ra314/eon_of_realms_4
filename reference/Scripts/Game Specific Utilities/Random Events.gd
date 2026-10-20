class_name RandomEvents

static func can_spawn_villager(building: Building) -> bool:
	if building.P.combatant_enum != ENUMS.COMBATANT_NAME.TOWN_CENTER:
		return false
	if building.P.tile_pos in AUTO.vec_2_unit:
		return false
	return true

static func serf_boom(player: Player):
	for building in player.get_all_buildings():
		if can_spawn_villager(building):
			var new_unit := Unit.create_unit(ENUMS.COMBATANT_NAME.VILLAGER, building.P.tile_pos, 
				player.gm, player, false, false, true, ConstData.MAX_HEALTH, 0, false, false, [], "")
			player.gm.get_node("Combatants").add_child(new_unit)

static func plague(player: Player) -> void:
	for unit in player.get_all_units():
		unit.P.health -= ConstData.PLAGUE_HEALTH_LOSS
		if unit.P.health <= 0:
			unit.P.die(false)

static func roll(player: Player, gm: GameManager) -> void:
	var msg: String
	gm.logger.log_info("Using RNG to pick random event for the day.")
	match RANDOM.rng.randi_range(1, 4):
		1:	# Gold Rush
			player.todays_random_event = ENUMS.RANDOM_EVENT.GOLD_RUSH
			msg = "Gold Rush: Today's gold production is increased by 25%."
		2:	# Plentiful Harvest
			player.todays_random_event = ENUMS.RANDOM_EVENT.PLENTIFUL_HARVEST
			msg = "Plentiful Harvest: Today's food production is increased by 25%."
		3:	# Serf Boom
			serf_boom(player)
			msg = "Birth Boon: Gain a villager on every town center."
		4:	# Plague
			plague(player)
			msg = "Plague: All units lose 5 health."
		_:
			@warning_ignore("assert_always_false")
			assert(false)
	gm._root.create_notification_real(msg)
