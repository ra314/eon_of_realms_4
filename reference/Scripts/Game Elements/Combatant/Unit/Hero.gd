extends Node2D
class_name Hero

var u: Unit

func init(_u: Unit) -> Hero:
	u = _u
	name = _u.name + "-HERO"
	return self

# Precompute some data that is used in determining if certain hero powers are usable or in executing powers
func _precompute() -> Array:
	var enemy_units = AUTO.get_all_units().filter(func(x: Unit): return x.P.player.team_enum != u.P.player.team_enum)
	var friendly_units = AUTO.get_all_units().filter(func(x: Unit): return x.P.player.team_enum == u.P.player.team_enum)
	var is_on_tc = false
	if u.P.tile_pos in AUTO.vec_2_building:
		var building: Building = AUTO.vec_2_building[u.P.tile_pos]
		if building.P.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
			is_on_tc = true
	# Find visible friendlies and enemies.
	var visible_tiles = HashSet.neww(MapTools.get_reachable_tiles(u.P, ENUMS.BFS_COMBATANT_PROPERTY.SIGHT, u.P.gm.map_size))
	var visible_enemy_units = enemy_units.filter(func(x: Unit): return x.P.tile in visible_tiles)
	var visible_friendly_units = friendly_units.filter(func(x: Unit): return x.P.tile in visible_tiles)
	visible_friendly_units.erase(u)
	var visible_friendly_ranged_units = visible_friendly_units.filter(func(x: Unit): return x.P.combatant_type == ENUMS.COMBATANT_TYPE.RANGED)
	# Find cardinal and adjacent friendlies and enemies
	var cardinal_units = MapTools.get_adjacent_units(u.P.tile_pos, u.P.gm.map_size)
	var adjacent_units = cardinal_units + MapTools.get_diagonal_units(u.P.tile_pos, u.P.gm.map_size)
	var cardinal_friendlies = cardinal_units.filter(func(x: Unit): return x.P.player.team_enum == u.P.player.team_enum)
	var nearby_friendlies = adjacent_units.filter(func(x: Unit): return x.P.player.team_enum == u.P.player.team_enum)
	# var cardinal_enemies = cardinal_units.filter(func(x: Unit): return x.P.player.team_enum != u.P.player.team_enum)
	var nearby_enemies = adjacent_units.filter(func(x: Unit): return x.P.player.team_enum != u.P.player.team_enum)
	return [visible_friendly_units, visible_enemy_units, visible_friendly_ranged_units, is_on_tc, nearby_friendlies, nearby_enemies, cardinal_friendlies, friendly_units]

func usable_powers() -> Array:
	var values = _precompute()
	var visible_friendly_units = values[0]
	var visible_enemy_units = values[1]
	var visible_friendly_ranged_units = values[2]
	var is_on_tc = values[3]
	var nearby_friendlies = values[4]
	var nearby_enemies = values[5]
	var cardinal_friendlies = values[6]
	
	var retval: Array[ENUMS.POWER] = []
	# Inspiration - Condition: None
	retval.append(ENUMS.POWER.INSPIRATION)
	# Divine Purpose - Condition: None
	retval.append(ENUMS.POWER.DIVINE_PURPOSE)
	# Blinding Faith - Condition: Enemy units are within Joan's sight
	if len(visible_enemy_units)>0: 
		retval.append(ENUMS.POWER.BLINDING_FAITH)
	# Weakened Resolve - Condition: Enemies are adjacent or diagonal to Joan
	if len(nearby_enemies)>0:
		retval.append(ENUMS.POWER.WEAKENED_RESOLVE) 
	# Pillage - Condition: None
	retval.append(ENUMS.POWER.PILLAGE)
	# Warrior Code - Condition: Minamoto is on a town center
	if is_on_tc:
		retval.append(ENUMS.POWER.WARRIOR_CODE)
	# Minamoto's Guard - Condition: Friendly units are directly adjacent to Minamoto
	if len(cardinal_friendlies) > 0:
		retval.append(ENUMS.POWER.MINAMOTOS_GUARD)
	# Inspiring General - Condition: None
	retval.append(ENUMS.POWER.INSPIRING_GENERAL)
	# Patron of the Arts - Condition: Genghis Khan is on a town center
	if is_on_tc:
		retval.append(ENUMS.POWER.PATRON_OF_THE_ARTS)
	# Nomadic Travel - Condition: Friendly units are adjacent or diagonal to Genghis
	if len(nearby_friendlies) > 0:
		retval.append(ENUMS.POWER.NOMADIC_TRAVEL)
	# Overwhelming Siege - Condition: Friendly units are within Genghis' sight
	if len(visible_friendly_units) > 0:
		retval.append(ENUMS.POWER.OVERWHELMING_SIEGE)
	# Mongol Terror - Condition: Enemy units are within Genghis' sight
	if len(visible_enemy_units) > 0:
		retval.append(ENUMS.POWER.MONGOL_TERROR)
	# Benefactor - Condition: Saladin is on a town center
	if is_on_tc:
		retval.append(ENUMS.POWER.BENEFACTOR)
	# Rain of Arrows - Condition: Friendly ranged units are within Saladin's sight
	if len(visible_friendly_ranged_units)>0:
		retval.append(ENUMS.POWER.RAIN_OF_ARROWS)
	# Aura of Invincibility - Condition: Friendly units are within Saladin's sight
	if len(visible_friendly_units)>0:
		retval.append(ENUMS.POWER.AURA_OF_INVINCIBILITY)
	# Hit and Run - Condition: Friendly units are adjacent to Saladin
	if len(cardinal_friendlies) > 0: 
		retval.append(ENUMS.POWER.HIT_AND_RUN)
	# Reckless and Fierce - Condition: Enemies are adjacent or diagonal to Richard
	if len(nearby_enemies) > 0:
		retval.append(ENUMS.POWER.RECKLESS_AND_FIERCE)
	# Superb Leader - Condition: Friendly units are within Richard's sight
	if len(visible_friendly_units)>0:
		retval.append(ENUMS.POWER.SUPERB_LEADER)
	# Recruit for the Cause - Condition: Richard is on a town center
	if is_on_tc:
		retval.append(ENUMS.POWER.RECRUIT_FOR_THE_CAUSE)
	# Firing Line - Condition: Friendly Ranged units are within Richard's sight
	if len(visible_friendly_ranged_units)>0:
		retval.append(ENUMS.POWER.FIRING_LINE)
	
	return HashSet.intersection(HashSet.neww(retval), HashSet.neww(get_powers_for_hero()))

func execute_power(power: ENUMS.POWER) -> void:
	var values = _precompute()
	var visible_friendly_units = values[0]
	var visible_enemy_units = values[1]
	var visible_friendly_ranged_units = values[2]
	# var is_on_tc = values[3]
	var nearby_friendlies = values[4]
	var nearby_enemies = values[5]
	var cardinal_friendlies = values[6]
	var all_friendlies = values[7]
	
	match power:
		# Joan and adjacent units gain 20 HP.
		ENUMS.POWER.INSPIRATION:
			for unit: Unit in cardinal_friendlies:
				unit.P.health += 20
			u.P.health += 20
		# All friendly units gain 5 HP.
		ENUMS.POWER.DIVINE_PURPOSE:
			for unit: Unit in all_friendlies:
				unit.P.health += 5
		# All enemies in Joan's sight suffer -25% DEF.
		ENUMS.POWER.BLINDING_FAITH:
			for unit: Unit in visible_enemy_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.DEFENSE, ENUMS.POWER.BLINDING_FAITH, unit.P.player, unit.P.name, -0.25)
		# Adjacent and diagonal enemy units lose 25 HP.
		ENUMS.POWER.WEAKENED_RESOLVE:
			for unit: Unit in nearby_enemies:
				unit.P.lose_health_or_die(25)
		# All friendly units gain +50% ATK vs. Mills, Mines, and Farms
		ENUMS.POWER.PILLAGE: 
			HashSet.add(u.P.player.active_powers, ENUMS.POWER.PILLAGE)
		# Today, all units cost -20g/-20f less.
		ENUMS.POWER.WARRIOR_CODE: 
			HashSet.add(u.P.player.active_powers, ENUMS.POWER.WARRIOR_CODE)
		# Friendly units adjacent to Minamoto gain +33% ATK/DEF
		ENUMS.POWER.MINAMOTOS_GUARD: 
			for unit: Unit in cardinal_friendlies:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.ATTACK, ENUMS.POWER.MINAMOTOS_GUARD, unit.P.player, unit.P.name, 0.33)
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.DEFENSE, ENUMS.POWER.MINAMOTOS_GUARD, unit.P.player, unit.P.name, 0.33)
		# Minamoto and adjacent units recover 15 HP.
		ENUMS.POWER.INSPIRING_GENERAL:
			for unit: Unit in cardinal_friendlies:
				unit.P.health += 15
			u.P.health += 15
		# Today's research is discounted by -50g/-50f.
		ENUMS.POWER.PATRON_OF_THE_ARTS:
			HashSet.add(u.P.player.active_powers, ENUMS.POWER.PATRON_OF_THE_ARTS)
		# Friendly units are adjacent or diagonal to Genghis gain +5 move.
		ENUMS.POWER.NOMADIC_TRAVEL:
			for unit: Unit in nearby_friendlies:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.SPEED, ENUMS.POWER.NOMADIC_TRAVEL, unit.P.player, unit.P.name, 5)
		# Friendly units in sight gain +33% ATK vs. buildings.
		ENUMS.POWER.OVERWHELMING_SIEGE:
			HashSet.add(u.P.player.active_powers, ENUMS.POWER.OVERWHELMING_SIEGE)
		# Enemy units within Genghis' sight suffer -25% DEF.
		ENUMS.POWER.MONGOL_TERROR:
			for unit: Unit in visible_enemy_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.DEFENSE, ENUMS.POWER.MONGOL_TERROR, unit.P.player, unit.P.name, -0.25)
		# Adds 100g to the treasury.
		ENUMS.POWER.BENEFACTOR: 
			u.P.player.gold += 100
			u.P.gm.update_label()
		# Friendly ranged units within Saladin's sight gain +33% ATK.
		ENUMS.POWER.RAIN_OF_ARROWS:
			for unit: Unit in visible_friendly_ranged_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.ATTACK, ENUMS.POWER.RAIN_OF_ARROWS, unit.P.player, unit.P.name, 0.33)
		# Friendly units within Saladin's sight gain +33% DEF.
		ENUMS.POWER.AURA_OF_INVINCIBILITY:
			for unit: Unit in visible_friendly_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.DEFENSE, ENUMS.POWER.AURA_OF_INVINCIBILITY, unit.P.player, unit.P.name, 0.33)
		# Friendly units adjacent to Saladin gain +2 move and +25% ATK.
		ENUMS.POWER.HIT_AND_RUN:
			for unit: Unit in cardinal_friendlies:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.ATTACK, ENUMS.POWER.HIT_AND_RUN, unit.P.player, unit.P.name, 0.25)
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.SPEED, ENUMS.POWER.HIT_AND_RUN, unit.P.player, unit.P.name, 2)
		# Enemies adjacent or diagonal to Richard lose 20 HP.
		ENUMS.POWER.RECKLESS_AND_FIERCE:
			for unit: Unit in nearby_enemies:
				unit.P.lose_health_or_die(20)
		# Friendly units within Richard's sight gain +25% ATK.
		ENUMS.POWER.SUPERB_LEADER:
			for unit: Unit in visible_friendly_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.ATTACK, ENUMS.POWER.SUPERB_LEADER, unit.P.player, unit.P.name, 0.25)
		# Today, unit.P.player, unit.P.names cost -20g/20f."
		ENUMS.POWER.RECRUIT_FOR_THE_CAUSE:
			HashSet.add(u.P.player.active_powers, ENUMS.POWER.RECRUIT_FOR_THE_CAUSE)
		# Friendly Ranged units within Richard's sight gain +1 range.
		ENUMS.POWER.FIRING_LINE:
			for unit: Unit in visible_friendly_ranged_units:
				unit.P.stat_mods.add_power_mod(ENUMS.STAT.RANGE, ENUMS.POWER.FIRING_LINE, unit.P.player, unit.P.name, 1)

### HERO POWERS ###
func use_hero_power(index: int) -> void:
	assert(u.P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var power = u.P.get_menu_action_and_del(index)
	if power == "cancel":
		u.P.create_popup_menu(u.get_actions(), u.perform_selected_action)
		u.P.gm.hide_corner_pop_ups()
		return
	
	var power_enum = Utils.str_to_enum(ENUMS.POWER, power.to_snake_case().to_upper())
	var err = rpc("use_hero_power_real", power_enum)
	if err:
		u.P.gm.logger.log_rpc_error("use_hero_power_real", err)

@rpc("any_peer", "call_local")
func use_hero_power_real(power: ENUMS.POWER) -> void:
	var args := {"power": Utils.enum_to_str(ENUMS.POWER, power)}
	u.P.gm.logger.log_rpc("use_hero_power_real", args, self)
	execute_power(power)
	u.P.gm.selected_combatant = null
	u.P.gm.state = ENUMS.GAME_STATE.UNSET
	u.done_real()

func get_powers_for_hero() -> Array:
	return HERO_TO_POWER[u.P.combatant_enum]

static func get_power_description(power: ENUMS.POWER) -> String:
	return POWER_TO_DESCRIPTION_AND_CONDITION[power][0]

static func get_power_condition(power: ENUMS.POWER) -> String:
	return POWER_TO_DESCRIPTION_AND_CONDITION[power][1]

static var POWER_TO_DESCRIPTION_AND_CONDITION = {
	ENUMS.POWER.INSPIRATION: ["Joan and adjacent units gain 20 HP.","None."],
	ENUMS.POWER.DIVINE_PURPOSE: ["All friendly units gain 5 HP.","None."],
	ENUMS.POWER.BLINDING_FAITH: ["All enemies in Joan's sight suffer -25% DEF.","Enemy units are within Joan's sight."],
	ENUMS.POWER.WEAKENED_RESOLVE: ["Adjacent and diagonal enemy units lose 25 HP.","Enemies are adjacent or diagonal to Joan."],
	ENUMS.POWER.PILLAGE: ['All friendly units gain +50% ATK vs. Mills, Mines, and Farms', 'None.'],
	ENUMS.POWER.WARRIOR_CODE: ['Today, all units cost -20g/-20f less.', 'Minamoto is on a town center.'],
	ENUMS.POWER.MINAMOTOS_GUARD: ['Those units gain +33% ATK/DEF', 'Friendly units are adjacent to Minamoto.'],
	ENUMS.POWER.INSPIRING_GENERAL: ['Minamoto and adjacent units recover 15 HP.', 'None.'],
	ENUMS.POWER.PATRON_OF_THE_ARTS: ["Today's research is discounted by -50g/-50f.", "Genghis Khan is on a town center."],
	ENUMS.POWER.NOMADIC_TRAVEL: ["Those units gain +5 move.", "Friendly units are adjacent or diagonal to Genghis."],
	ENUMS.POWER.OVERWHELMING_SIEGE: ["Friendly units in sight gain +33% ATK vs. buildings.", "Friendly units are within Genghis' sight."],
	ENUMS.POWER.MONGOL_TERROR: ["Those units suffer -25% DEF.", "Enemy units are within Genghis' sight."],
	ENUMS.POWER.BENEFACTOR: ["Adds 100g to the treasury.", "Saladin is on a town center."],
	ENUMS.POWER.RAIN_OF_ARROWS: ["Those units gain +33% ATK.", "Friendly ranged units are within Saladin's sight ."],
	ENUMS.POWER.AURA_OF_INVINCIBILITY: ["Those units gain +33% DEF.", "Friendly units are within Saladin's sight."],
	ENUMS.POWER.HIT_AND_RUN: ["Those units gain +2 move and +25% ATK.", "Friendly units are adjacent to Saladin."],
	ENUMS.POWER.RECKLESS_AND_FIERCE: ["Those units lose 20 HP.", "Enemies are adjacent or diagonal to Richard."],
	ENUMS.POWER.SUPERB_LEADER: ["These units gain +25% ATK.", "Friendly units are within Richard's sight."],
	ENUMS.POWER.RECRUIT_FOR_THE_CAUSE: ["Today, units cost -20g/20f.", "Richard is on a town center."],
	ENUMS.POWER.FIRING_LINE: ["These Ranged units gain +1 range.", "Friendly Ranged units within Richard's sight."]}

static var HERO_TO_POWER = {
	ENUMS.COMBATANT_NAME.JOAN_OF_ARC: [ENUMS.POWER.INSPIRATION,ENUMS.POWER.DIVINE_PURPOSE,ENUMS.POWER.BLINDING_FAITH,ENUMS.POWER.WEAKENED_RESOLVE],
	ENUMS.COMBATANT_NAME.MINAMOTO_YOSHITSUNE: [ENUMS.POWER.PILLAGE, ENUMS.POWER.WARRIOR_CODE, ENUMS.POWER.MINAMOTOS_GUARD, ENUMS.POWER.INSPIRING_GENERAL],
	ENUMS.COMBATANT_NAME.GENGHIS_KHAN: [ENUMS.POWER.PATRON_OF_THE_ARTS, ENUMS.POWER.NOMADIC_TRAVEL, ENUMS.POWER.OVERWHELMING_SIEGE, ENUMS.POWER.MONGOL_TERROR],
	ENUMS.COMBATANT_NAME.SALADIN: [ENUMS.POWER.BENEFACTOR, ENUMS.POWER.RAIN_OF_ARROWS, ENUMS.POWER.AURA_OF_INVINCIBILITY, ENUMS.POWER.HIT_AND_RUN],
	ENUMS.COMBATANT_NAME.RICHARD_THE_LIONHEART: [ENUMS.POWER.RECKLESS_AND_FIERCE, ENUMS.POWER.SUPERB_LEADER, ENUMS.POWER.RECRUIT_FOR_THE_CAUSE, ENUMS.POWER.FIRING_LINE]}


static var HERO_ENUMS = {
	ENUMS.COMBATANT_NAME.JOAN_OF_ARC:1, 
	ENUMS.COMBATANT_NAME.MINAMOTO_YOSHITSUNE:1,
	ENUMS.COMBATANT_NAME.GENGHIS_KHAN:1, 
	ENUMS.COMBATANT_NAME.SALADIN:1, 
	ENUMS.COMBATANT_NAME.RICHARD_THE_LIONHEART:1}
# Data Structure: attack_stat, defense_stat
static var HERO_TO_AGE_TO_STAT = {
	ENUMS.COMBATANT_NAME.JOAN_OF_ARC: 
		{ENUMS.AGE.DARK: [200, 350], 
		ENUMS.AGE.FEUDAL: [250, 400], 
		ENUMS.AGE.CASTLE: [300, 450], 
		ENUMS.AGE.IMPERIAL: [350, 500]},
	ENUMS.COMBATANT_NAME.MINAMOTO_YOSHITSUNE: 
		{ENUMS.AGE.DARK: [160, 315], 
		ENUMS.AGE.FEUDAL: [200, 360], 
		ENUMS.AGE.CASTLE: [240, 405], 
		ENUMS.AGE.IMPERIAL: [280, 450]},
	ENUMS.COMBATANT_NAME.GENGHIS_KHAN: 
		{ENUMS.AGE.DARK: [140, 245], 
		ENUMS.AGE.FEUDAL: [175, 280], 
		ENUMS.AGE.CASTLE: [245, 350],
		ENUMS.AGE.IMPERIAL: [245, 350]},
	ENUMS.COMBATANT_NAME.SALADIN: 
		{ENUMS.AGE.DARK: [180, 280], 
		ENUMS.AGE.FEUDAL: [225, 320], 
		ENUMS.AGE.CASTLE: [270, 360], 
		ENUMS.AGE.IMPERIAL: [315, 400]},
	ENUMS.COMBATANT_NAME.RICHARD_THE_LIONHEART: 
		{ENUMS.AGE.DARK: [200, 280], 
		ENUMS.AGE.FEUDAL: [250, 320], 
		ENUMS.AGE.CASTLE: [300, 360], 
		ENUMS.AGE.IMPERIAL: [350, 400]},}
static var CIV_TO_HERO = {
	ENUMS.CIV.FRANK: ENUMS.COMBATANT_NAME.JOAN_OF_ARC,
	ENUMS.CIV.BRITON: ENUMS.COMBATANT_NAME.RICHARD_THE_LIONHEART,
	ENUMS.CIV.SARACEN: ENUMS.COMBATANT_NAME.SALADIN,
	ENUMS.CIV.MONGOL: ENUMS.COMBATANT_NAME.GENGHIS_KHAN,
	ENUMS.CIV.JAPANESE: ENUMS.COMBATANT_NAME.MINAMOTO_YOSHITSUNE}

static func is_hero(combatant_enum: ENUMS.COMBATANT_NAME) -> bool:
	return combatant_enum in HERO_ENUMS
# Returns attack and defense stats.
static func get_hero_stats(combatant_enum: ENUMS.COMBATANT_NAME, age: ENUMS.AGE) -> Array:
	return HERO_TO_AGE_TO_STAT[combatant_enum][age]
static func get_hero_for_civ(civ: ENUMS.CIV) -> ENUMS.COMBATANT_NAME:
	return CIV_TO_HERO[civ]
