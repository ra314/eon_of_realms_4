class_name PlayerStats

static func get_stats(player: Player) -> Dictionary:
	var retval := {}
	var units := player.get_all_units()
	retval["num_units"] = len(units)
	retval["num_villagers"] = len(units.filter(func(x: Unit): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER))
	retval["num_fishers"] = len(units.filter(func(x: Unit): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.FISHING_BOAT))
	retval["num_fighters"] = len(units) - (retval["num_villagers"] + retval["num_fishers"])
	retval["unit_cap"] = player.calc_unit_cap()
	retval["techs"] = get_num_relevant_techs(player.techs, player.age)
	retval["gold"] = player.gold
	retval["food"] = player.food
	retval["economy"] = player.count_eod_resources()
	retval["visible_tiles"] = len(AUTO.vec_2_tile.values().filter(func(x: Tile): return player.can_see_directly(x)))
	return retval

# There's a certain number of techs that you need to go from one age to the next.
# For example you need 7 techs to get from Age 2 (Feudal) to Age 3 (Castle).
# If you have more than 7 techs in the 2nd age, we ignore them when counting since
# it doesn't contribute to your ability to progress to the next age.
# Have excess techs is likely a sign of a string economy which would be visible from
# the other stats anyway.
static func get_num_relevant_techs(techs: Dictionary, curr_age: ENUMS.AGE) -> int:
	var techs_in_curr_age = techs.keys().filter(func(x): return ConstData.TECH_NAME_TO_DATA[x].age==curr_age)
	match curr_age:
		ENUMS.AGE.UNSET:
			return 0
		ENUMS.AGE.IMPERIAL:
			return len(techs_in_curr_age)
		_:
			return min(ConstData.AGE_UP_REQS[curr_age][0], len(techs_in_curr_age))
