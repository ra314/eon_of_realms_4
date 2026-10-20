extends Node2D
class_name Building

var P: Combatant
var sprite : Sprite2D
# This variable is necessary so that we can put it in the save file.
# In case a building is being built. And we need to reload from a save.
var is_being_built: bool

# A map from age to the techs that it allows research for at that age
var techs: Dictionary
var __food_income__: int:
	get:
		if is_surrendered: return 0
		if P.is_just_born: return 0
		var food_income_mods = P.stat_mods.get_mods(ENUMS.STAT.FOOD).values()
		return __food_income__ * (Utils.sum(food_income_mods)+1)
	set(value): __food_income__ = value
var __gold_income__: int:
	get:
		if is_surrendered: return 0
		if P.is_just_born: return 0
		if church != null:
			__gold_income__ = church.get_income()
		var gold_income_mods = P.stat_mods.get_mods(ENUMS.STAT.GOLD).values()
		return __gold_income__ * (Utils.sum(gold_income_mods)+1)
	set(value): __gold_income__ = value

var defense_boost: float = 0.0
# For example after a TOWN center has been destroyed, 
# it's adjacent buildings will be disabled.
var is_surrendered: bool
var building_number: int

var market: Market
var castle: Castle
var church: Church
var town_center: TownCenter
var mill: Mill

func init(_tile_pos: Vector2i, _combatant_enum: ENUMS.COMBATANT_NAME, _gm: GameManager, 
	_player: Player, health: int, is_just_born: bool, take_away_resources: bool, 
	look_around: bool, is_holding_relic: bool, is_non_functional: bool,
	_is_surrendered: bool, _name: String) -> Building:
	# Initialising variables
	assert(_combatant_enum in ConstData.BUILDING_NAME_TO_DATA)
	var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[_combatant_enum]
	__food_income__ = data.food_income
	__gold_income__ = data.gold_income
	defense_boost = data.defense_boost
	is_being_built = is_just_born
	is_surrendered = _is_surrendered
	AUTO.vec_2_building[_tile_pos] = self
	
	%Combatant.init(_tile_pos, health, _combatant_enum, _gm,
							_player, is_just_born, take_away_resources, 
							look_around, self, 0, is_holding_relic, 
							is_non_functional, _name)
	if P == null:
		queue_free()
		Utils.safe_erase(AUTO.vec_2_building, _tile_pos)
		return null
	
	# Early return
	if is_non_functional:
		Utils.safe_erase(AUTO.vec_2_building, _tile_pos)
		return self
	
	if is_just_born:
		# Add the building name to the list of building names once it has
		# been fully born
		P.fully_born.connect(add_self_to_player_building_counts, CONNECT_ONE_SHOT)
		# Show the proper sprite once fully constructed.
		P.fully_born.connect(func(): %Visuals.init(true, false, false, self))
	else:
		# add_self_to_player_building_counts
		Counter.increment(P.player.building_counts, P.combatant_enum)
	position = P.tile_pos*ConstData.TILE_SIZE
	
	AUTO.building_counter += 1
	building_number = AUTO.building_counter
	set_name("Building%d"%[AUTO.building_counter])
	
	if P.combatant_enum == ENUMS.COMBATANT_NAME.CASTLE:
		castle = Castle.new().init(self)
		add_child(castle)
	if P.combatant_enum == ENUMS.COMBATANT_NAME.MARKET:
		market = Market.new().init(self)
		add_child(market)
	if P.combatant_enum == ENUMS.COMBATANT_NAME.CHURCH:
		church = Church.new().init(self)
		add_child(church)
	if P.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
		town_center = TownCenter.new().init(self)
		add_child(town_center)
	if P.combatant_enum == ENUMS.COMBATANT_NAME.MILL:
		mill = Mill.new().init(self)
		add_child(mill)
	return self

static func create_building(combatant_enum: ENUMS.COMBATANT_NAME, 
	tile_pos: Vector2i, _gm: GameManager, player: Player, is_just_born: bool, 
	take_away_resources: bool, look_around: bool, 
	health: int, is_holding_relic: bool,
	is_non_functional: bool, _is_surrendered: bool, _name: String) -> Building:
	var BUILDING_NODE : Building = ScenePreloader.BUILDING_SCENE.instantiate() as Building
	return BUILDING_NODE.init(tile_pos, combatant_enum, _gm, 
		player, health, is_just_born, take_away_resources, look_around, 
		is_holding_relic, is_non_functional, _is_surrendered, _name)

func add_self_to_player_building_counts() -> void:
	Counter.increment(P.player.building_counts, P.combatant_enum)

func surrender():
	is_surrendered = true
	Counter.decrement(P.player.building_counts, P.combatant_enum)
	get_node("White_Flag").visible = true

func get_captured(capturer: Combatant):
	is_surrendered = false
	P.player = capturer.player
	get_node("White_Flag").visible = false
	Counter.increment(P.player.building_counts, P.combatant_enum)
	# Kill any non allied units that are on captured buildings
	if P.tile_pos in AUTO.vec_2_unit:
		var unit: Unit = AUTO.vec_2_unit[P.tile_pos]
		if unit.P.team_name != P.team_name:
			unit.P.die()

func perform_selected_action(index: int) -> void:
	assert(P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var action: String = P.get_menu_action_and_del(index)
	action = action.split(":")[0]
	perform_selected_action_string(action)

func perform_selected_action_string(action: String) -> void:
	match action:
		"cancel":
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
		"age up":
			if P.player.has_researched_today:
				P.gm._root.create_notification_real("Youve already performed a research today, \
												and so cannot age up.")
			elif can_age_up():
				P.player.age_up()
			else:
				var age_str = Utils.enum_to_str(ENUMS.AGE,P.player.age).to_lower()
				var age_up_reqs: Array = ConstData.AGE_UP_REQS[P.player.age].duplicate()
				age_up_reqs.insert(1, age_str)
				var num_curr_age_techs = len(P.player.techs.keys().filter( 
					func(x): return ConstData.TECH_NAME_TO_DATA[x].age==P.player.age))
				var msg = ""
				msg += "cannot age up"
				msg += "\nrequires %d %s age techs, %d food, %d gold " % age_up_reqs
				msg += "\nbut you have %d %s age techs, %d food, %d gold" % \
					[num_curr_age_techs, age_str, P.player.food, P.player.gold]
				P.gm._root.create_notification_real(msg)
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
		"trade":
			var trade_rate = get_trade_rate()
			var actions = []
			actions.append("Trade %s gold for %s food" % trade_rate)
			actions.append("Trade %s food for %s gold" % trade_rate)
			P.create_popup_menu(actions, perform_resource_trade)
		"train":
			var trainables = get_trainable_units()
			var unit_infos = []
			for unit_enum in trainables:
				var unit_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,unit_enum).to_lower()
				var unit_data: UnitData = ConstData.UNIT_NAME_TO_DATA[unit_enum]
				var is_on_market = P.combatant_enum == ENUMS.COMBATANT_NAME.MARKET
				var unit_info = unit_name + " " + GameUtils.format_cost(unit_data.get_food_and_gold_cost(is_on_market, unit_enum, P.player))
				unit_infos.append(unit_info)
			var create_disabled_popup = (P.tile_pos in AUTO.vec_2_unit) or P.player.is_at_unit_cap()
			P.create_popup_menu(unit_infos, train_selected_unit, create_disabled_popup)
			P.menu.item_focused.connect(func(x): P.show_prospective_combatant_info(x, false))
		"research":
			P.gm.show_research(P.player)
		"resurrect hero":
			church.show_ressurect_menu()
		_:
			P.gm.logger.log_error("perform_selected_action_string", "Unimplemented building action: " + action)
			@warning_ignore("assert_always_false")
			assert(false)

func perform_resource_trade(index: int) -> void:
	assert(P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var trade_str = P.get_menu_action_and_del(index)
	if trade_str == "cancel":
		P.create_popup_menu(get_actions(), perform_selected_action)
		return
	var trade_resource = trade_str.split(" ")[2]
	var err = rpc("perform_resource_trade_real", trade_resource)
	if err: P.gm.logger.log_rpc_error("perform_resource_trade_real", err)

func get_trade_rate() -> Array:
	var trade_amount = ConstData.TRADE_RATE_BASE \
		- (ConstData.TRADE_REDUCTION_BY_LEVEL * calc_trade_rate_level())
	
	return [trade_amount, 100]

@rpc("any_peer", "call_local")
func perform_resource_trade_real(trade_resource: String) -> bool:
	var args := {"trade_resource": trade_resource}
	P.gm.logger.log_rpc("perform_resource_trade_real", args, self)
	var trade_rate = get_trade_rate()
	match trade_resource:
		"gold":
			if P.player.gold < trade_rate[0]:
				if P.gm.is_current_player():
					P.gm._root.create_notification_real("Need %s gold for trade, but only have %s gold" % [trade_rate[0], P.player.gold])
					P.create_popup_menu(get_actions(), perform_selected_action)
				return false
			P.player.gold -= trade_rate[0]
			P.player.food += trade_rate[1]
			P.gm.update_label()
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
			return true
		"food":
			if P.player.food < trade_rate[0]:
				if P.gm.is_current_player():
					P.gm._root.create_notification_real("Need %s food for trade, but only have %s food" % [trade_rate[0], P.player.food])
					P.create_popup_menu(get_actions(), perform_selected_action)
				return false
			P.player.food -= trade_rate[0]
			P.player.gold += trade_rate[1]
			P.gm.update_label()
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
			return true
		_:
			P.gm.logger.log_error("perform_resource_trade_real", "Unsupported action type for trading resources: " + trade_resource)
			@warning_ignore("assert_always_false")
			assert(false)
	return false

func calc_trade_rate_level() -> int:
	var level = 0
	if ENUMS.COMBATANT_NAME.MARKET in P.player.building_counts:
		level += 1
	if ENUMS.TECH.TRADING in P.player.techs:
		level += 1
	if ENUMS.TECH.OPEN_PORTS in P.player.techs:
		level += 1
	if ENUMS.TECH.BANKING in P.player.techs:
		level += 1
	if ENUMS.TECH.GUILDS in P.player.techs:
		level += 1
	return level

func can_age_up() -> bool:
	if P.player.has_researched_today:
		return false
	assert(P.player.age != ENUMS.AGE.IMPERIAL)
	var reqs = ConstData.AGE_UP_REQS[P.player.age]
	var techs_needed = reqs[0]
	var food_needed = reqs[1]
	var gold_needed = reqs[2]
	var curr_age_techs = P.player.techs.keys().filter(func(x): return ConstData.TECH_NAME_TO_DATA[x].age==P.player.age)
	if len(curr_age_techs) < techs_needed:
		return false
	if P.player.gold < gold_needed:
		return false
	if P.player.food < food_needed:
		return false
	return true

func train_selected_unit(index: int) -> bool:
	assert(P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	if P.fake_combatant: 
		P.fake_combatant.die()
		P.fake_combatant = null
	var unit = P.get_menu_action_and_del(index)
	if unit == "cancel":
		P.create_popup_menu(get_actions(), perform_selected_action)
		P.gm.hide_corner_pop_ups()
		return false
	var unit_name = unit.to_upper().split(" ")[0]
	var unit_enum = ENUMS.COMBATANT_NAME[unit_name]
	var err = rpc("train_selected_unit_real", unit_enum, P.gm.selected_tile_pos)
	if err: P.gm.logger.log_rpc_error("train_selected_unit_real", err)
	return P.tile_pos in AUTO.vec_2_unit

@rpc("any_peer", "call_local")
func train_selected_unit_real(unit_name: ENUMS.COMBATANT_NAME, loc: Vector2i) -> bool:
	var args := {"unit_name": Utils.enum_to_str(ENUMS.COMBATANT_NAME, unit_name), "loc": var_to_str(loc)}
	P.gm.logger.log_rpc("train_selected_unit_real", args, self)
	var new_unit = Unit.create_unit(unit_name, loc, P.gm, P.player, true, true, true, \
		ConstData.BORN_HEALTH, 0, false, false, [], "")
	if new_unit == null:
		if P.gm.is_current_player():
			P.create_popup_menu(get_actions(), perform_selected_action)
		return false
	P.gm.get_node("Combatants").add_child(new_unit)
	P.gm.selected_combatant = null
	P.gm.state = ENUMS.GAME_STATE.UNSET
	return true

func get_trainable_units() -> Array:
	if market != null: return market.get_trainables()
	if castle != null: return castle.get_trainables()
	
	var retval = ConstData.BUILDING_NAME_TO_AGE_TO_UNITS[P.combatant_enum][P.player.age]
	# It's easier to remove items from a hashset
	retval = HashSet.neww(retval)
	
	match P.combatant_enum:
		# Allows champions.
		ENUMS.COMBATANT_NAME.BARRACKS:
			if not (ENUMS.TECH.ARENA in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.CHAMPIONS)
		# Allows paladins.
		ENUMS.COMBATANT_NAME.STABLE:
			if not (ENUMS.TECH.SQUIRES in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.PALADINS)
		# Allows imperial age siege units to be trained.
		ENUMS.COMBATANT_NAME.SIEGE_WORKSHOP:
			if not (ENUMS.TECH.SIEGE_ENG in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.SIEGE_RAMS)
				retval.erase(ENUMS.COMBATANT_NAME.HEAVY_SCORPIONS)
			# Allows hand cannoneer and bombard canons.
			if not (ENUMS.TECH.CHEMISTRY in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.BOMBARD_CANNONS)
		ENUMS.COMBATANT_NAME.CASTLE:
			if not (ENUMS.TECH.SIEGE_ENG in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.TREBUCHET)
		# Allows hand cannoneer and bombard canons.
		ENUMS.COMBATANT_NAME.ARCHERY_RANGE:
			if not (ENUMS.TECH.CHEMISTRY in P.player.techs):
				retval.erase(ENUMS.COMBATANT_NAME.HAND_CANNONEERS)
	return retval.keys()

# Check that the building is capable of producing units at all
func can_train_units() -> bool:
	if P.combatant_enum in ConstData.BUILDING_NAME_TO_AGE_TO_UNITS:
		return true
	# Markets are a special case, because they produce just any unit.
	return P.combatant_enum == ENUMS.COMBATANT_NAME.MARKET

func get_actions() -> Array:
	if P.is_just_born: return []
	if is_being_built: return []
	var actions = []
	if P.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
		if P.player.age != ENUMS.AGE.IMPERIAL:
			var reqs = ConstData.AGE_UP_REQS[P.player.age]
			var techs_needed = reqs[0]
			var food_needed = reqs[1]
			var gold_needed = reqs[2]
			var age_str = Utils.enum_to_str(ENUMS.AGE,P.player.age).to_lower()
			actions.append("age up: (%d food, %d gold, %d %s age techs)" % \
				[food_needed, gold_needed, techs_needed, age_str])
		actions.append("trade")
		actions.append("research")
	if P.combatant_enum == ENUMS.COMBATANT_NAME.MARKET:
		actions.append("trade")
	if can_train_units():
		actions.append("train")
	if church != null and church.is_ressurect_allowed():
		actions.append("resurrect hero")
	return actions


const POPUP_GOOD_SPRITE_SCALE = Vector2(0.094,0.094)
const POPUP_BAD_SPRITE_SCALE = Vector2(0.1,0.1)
@rpc("any_peer", "call_local")
func show_info_in_corner_real():
	P.gm.hide_corner_pop_ups()
	P.gm.get_node("%Corner_Pop_Up").visible = true
	P.gm.get_node("%Building_Info").visible = true
	
	var gm : GameManager = P.gm as GameManager
	var b_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,P.combatant_enum)
	gm.get_node("%Building_Name").text = b_name.capitalize().to_upper()
	gm.get_node("%Building_Texture").texture = sprite.texture

	var building_data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[P.combatant_enum]
	gm.get_node("%Building_Specials").text = building_data.purpose

	var ages : AgeViewer = gm.get_node("%Building_Age_Viewer") as AgeViewer
	ages.set_age(P.player.age)
	
	gm.get_node("%Building_Health").text = str(P.health)
	gm.get_node("%Building_Attack").text = GameUtils.format_bonus(P.attack_stat, P.get_effective_attack_stat(null)-P.attack_stat)
	gm.get_node("%Building_Defense").text = GameUtils.format_bonus(P.defense_stat, P.get_effective_defense_stat(null)-P.defense_stat)
	gm.get_node("%Building_Food").text = str(P.food_income)
	gm.get_node("%Building_Gold").text = str(P.gold_income)
	gm.get_node("%Building_Defense_Boost").text = str(int(defense_boost*100))+"%"
	
	# Display the number of techs that a building unlocks in each age.
	var tech_counts_per_age := Utils.dict_map(ENUMS.AGE, func(x: Array): return [x[1], 0])
	tech_counts_per_age.erase(ENUMS.AGE.UNSET)
	
	for key in ConstData.TECH_NAME_TO_DATA.keys():
		var data : TechData = ConstData.TECH_NAME_TO_DATA[key]
		if data.building_required == P.combatant_enum:
			tech_counts_per_age[data.age] += 1
	
	gm.get_node("%Building_Techs_Per_Age").text = ""
	for age: ENUMS.AGE in tech_counts_per_age.keys():
		var amount : int = tech_counts_per_age.get(age, 0)
		gm.get_node("%Building_Techs_Per_Age").text \
			+= str(amount) + ("/" if age != ENUMS.AGE.IMPERIAL else "")
	
func _to_string():
	var str_def_boost = str(int(defense_boost*100))+"%"
	return str(P)+("\nDefense Boost: %s\nGold Income: %s\nFood Income: %s"%\
				[str_def_boost, "+"+str(P.gold_income), "+"+str(P.food_income)])

func get_mill() -> Building:
	if P.combatant_enum != ENUMS.COMBATANT_NAME.FARM:
		P.gm.logger.log_error("get_mill", "get_mill was not called on a farm")
		assert(false)
	var potential_mills = MapTools.get_adjacent_buildings(P.tile_pos, P.gm.map_size).filter( 
		func(x): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.MILL and x.P.player == P.player)
	assert(len(potential_mills)==1)
	return potential_mills[0]

func get_TC() -> Building:
	if not (P.combatant_enum in ConstData.TOWN_BUILDINGS):
		P.gm.logger.log_error("get_TC", "get_TC was not called on a town building")
		assert(false)
	var potential_tcs = MapTools.get_adjacent_buildings(P.tile_pos, P.gm.map_size).filter(
		func(x): return x.P.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER and x.P.player == P.player)
	assert(len(potential_tcs)==1)
	return potential_tcs[0]

func demolish_self(analytic_only: bool) -> Vector2i:
	var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[P.combatant_enum]
	var food_and_gold_cost = data.get_food_and_gold_cost(P.player)/2
	if not analytic_only:
		P.die(false)
	if town_center != null:
		food_and_gold_cost += town_center.demolish_self(analytic_only)
	if mill != null:
		food_and_gold_cost += mill.demolish_self(analytic_only)
	return food_and_gold_cost
