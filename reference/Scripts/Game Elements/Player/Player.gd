extends Node
class_name Player
var age: ENUMS.AGE

# A set of ENUMS.TECHS
var techs: Dictionary
var has_researched_today := false
# A set of all the building types that are currently owned and functional
var building_counts: Dictionary
var player_name: ENUMS.PLAYER_NAME = ENUMS.PLAYER_NAME.UNSET
# Players that are odd numbered will face left.
# Helps with board readability and lessens the burden on color-blind users.
var left_facing : bool = false
var civ_enum: ENUMS.CIV = ENUMS.CIV.UNSET
var gm: GameManager
var day_count: int = 0
var order : int = 0
var nickname : String = ""
var selected_tile_pos_before_turn_end: Vector2i
var team_enum: ENUMS.TEAM_NAME
var color : ENUMS.TEAM_COLOR
var todays_random_event: ENUMS.RANDOM_EVENT
# Hero powers that are currently active today. The array is reset at the start of every day.
var active_powers := HashSet.neww([])

var food: int = ConstData.STARTING_FOOD
var gold: int = ConstData.STARTING_GOLD

func init(_player_name: ENUMS.PLAYER_NAME, _age: ENUMS.AGE,
	_gm: GameManager, _civ_enum: ENUMS.CIV, _team_enum: ENUMS.TEAM_NAME, 
	_color: ENUMS.TEAM_COLOR, _order: int, is_non_functional: bool):
	age = _age
	player_name = _player_name
	gm = _gm
	civ_enum = _civ_enum
	team_enum = _team_enum
	color = _color
	order = _order
	
	# Early return
	if is_non_functional:
		return self
	
	# Don't make the UNSET [0] face left.
	# Make all ODD Teamed players face left
	# Only applies to units
	if team_enum > 0 and (team_enum + 1) % 2 == 1:
		left_facing = true
	
	AUTO.player_counter += 1
	set_name("Player%d"%[AUTO.player_counter])
	AUTO.node_name_to_player[name] = self
	return self

static func create_player(_player_name: ENUMS.PLAYER_NAME, _age: ENUMS.AGE, 
	_gm: GameManager, _civ_enum: ENUMS.CIV, _team_enum: ENUMS.TEAM_NAME, _color: ENUMS.TEAM_COLOR, \
	_order: int, is_non_functional: bool) -> Player:
	var PLAYER_NODE : Player = ScenePreloader.PLAYER_SCENE.instantiate() as Player
	return PLAYER_NODE.init(_player_name, _age, _gm, _civ_enum, _team_enum, _color, _order, is_non_functional)

func _to_string() -> String:
	return Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name) + "\nDay: " + str(day_count) + \
			"\nFood: " + str(food) + "\nGold: " + str(gold)

func get_unique_string() -> String:
	return Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name)

func end_day() -> void:
	SaveManager.save_game_logs(gm.is_replay_mode_enabled, day_count, gm.save_dir, player_name, gm.logger)
	if gm.is_current_player():
		gm.get_node("CanvasLayer/Menu/VBox/End Day Button").disabled = true
	gm.update_label()
	selected_tile_pos_before_turn_end = gm.selected_tile_pos
	todays_random_event = ENUMS.RANDOM_EVENT.UNSET

func calc_unit_cap() -> int:
	return max(7, int(Utils.sum(count_eod_resources())/100.0))

func get_all_units() -> Array[Unit]:
	var retval: Array[Unit] = []
	retval.append_array(AUTO.get_all_units().filter(func(x): return x.P.player == self))
	return retval

func get_all_buildings() -> Array[Building]:
	var retval: Array[Building] = []
	retval.append_array(AUTO.get_all_buildings().filter(func(x): return x.P.player == self))
	return retval

func is_at_unit_cap() -> bool:
	return len(get_all_units()) >= calc_unit_cap()

# Castle cap is equal to the number of TCs
func calc_castle_cap() -> int:
	return len(get_all_buildings().filter(func(x: Building): return x.town_center != null))

# Returns amount of food and gold that you'd get and the end of the day
func count_eod_resources() -> Array:
	var food_count = 0
	var gold_count = 0
	for combatant in AUTO.get_all_combatants():
		combatant = combatant as Combatant
		if combatant.player == self:
			food_count += combatant.food_income
			gold_count += combatant.gold_income
	return [food_count, gold_count]

static func calc_random_event_bonus(event: ENUMS.RANDOM_EVENT) -> Array:
	var bonus := ConstData.RANDOM_EVENT_RESOURCE_BONUS_PERCENT
	match event:
		ENUMS.RANDOM_EVENT.PLENTIFUL_HARVEST:
			return [bonus, 1]
		ENUMS.RANDOM_EVENT.GOLD_RUSH:
			return [1, bonus]
	return [1,1]

func collect_eod_resources() -> void:
	var food_and_gold = count_eod_resources()
	if gm.are_random_events_enabled:
		var bonus := Player.calc_random_event_bonus(todays_random_event)
		food += (food_and_gold[0]*bonus[0])
		gold += (food_and_gold[1]*bonus[1])
		return
	assert(todays_random_event == ENUMS.RANDOM_EVENT.UNSET)
	food += food_and_gold[0]
	gold += food_and_gold[1]

signal day_starting
func start_day() -> void:
	# Saving the game state needs to be the first thing we do, before modifying the state.
	# Otherwise, when you load a game state, the mutations stack up.
	# For example the day is currently 2. This function runs, day count goes up to 3 and state is saved.
	# Then you load the save, day count goes up to 4 and you save again.
	# This also extends to collecting eod resources.
	SaveManager.save_game_state(gm.is_replay_mode_enabled, day_count+1, gm.save_dir, gm.curr_player.player_name, gm.to_json())
	day_count += 1
	has_researched_today = false
	active_powers.clear()
	day_starting.emit()
	if gm.are_random_events_enabled:
		RandomEvents.roll(self, gm)
	collect_eod_resources()
	day_start_UI_events()
	
	if gm.are_turn_timers_enabled:
		var display := gm.lobby.player_enum_to_display[player_name] as PlayerDisplay
		display.start_time()

func day_start_UI_events():
	if gm.is_current_player():
		gm.get_node("CanvasLayer/Menu/VBox/End Day Button").disabled = false
	gm.get_node("Camera2D").position = selected_tile_pos_before_turn_end * ConstData.TILE_SIZE
	gm.selected_tile_pos = selected_tile_pos_before_turn_end
	gm.show_visible_entities()
	gm.show_daily_banner()
	gm.update_label()

func take_away_age_up_resources() -> void:
	var reqs = ConstData.AGE_UP_REQS[age]
	var food_needed = reqs[1]
	var gold_needed = reqs[2]
	food -= food_needed
	gold -= gold_needed
	gm.update_label()

func promote_units_and_perform_age_up() -> void:
	@warning_ignore("int_as_enum_without_cast")
	age += 1
	var my_units = AUTO.get_all_units().filter(func(x: Unit): return x.P.player == self)
	my_units.map(func(x: Unit): x.promote())

func age_up() -> void:
	var err = rpc("age_up_real")
	if err: gm.logger.log_rpc_error("age_up_real", err)
	has_researched_today = true

signal aging_up
@rpc("any_peer", "call_local")
func age_up_real() -> void:
	gm.logger.log_rpc("age_up_real", {}, self)
	gm._root.create_notification_real("You have successfully aged up.")
	take_away_age_up_resources()
	promote_units_and_perform_age_up()
	aging_up.emit()

func has_enough_resources(food_and_gold_cost: Vector2i) -> String:
	if not (food>=food_and_gold_cost.x and gold >= food_and_gold_cost.y):
		return "Need %s food, %s gold, have %s food, %s gold" % \
			[food_and_gold_cost.x, food_and_gold_cost.y, food, gold]
	return ""

func take_away_resources(food_and_gold_cost: Vector2i) -> String:
	var err = has_enough_resources(food_and_gold_cost)
	if err:
		return err
	food -= food_and_gold_cost.x
	gold -= food_and_gold_cost.y
	gm.update_label()
	return ""

func to_json() -> Dictionary:
	var dict = {"age":Utils.enum_to_str(ENUMS.AGE, age), 
		"techs":techs.keys().map(func(x): return Utils.enum_to_str(ENUMS.TECH, x)), 
		"civ": Utils.enum_to_str(ENUMS.CIV, civ_enum), "name": Utils.enum_to_str(ENUMS.PLAYER_NAME, player_name),
		"food":food, "gold":gold, "day_count":day_count, "team_name": team_enum,
		"color": Utils.enum_to_str(ENUMS.TEAM_COLOR, color), "order": order}
	dict["techs"].sort()
	var combatants = AUTO.get_all_combatants().filter(func(x: Combatant): return x.player==self)
	dict["combatants"] = combatants.map(func(x: Combatant): return x.to_json())
	dict["combatants"].sort_custom(func(a:Dictionary, b:Dictionary): return a["node_name"] > b["node_name"])
	dict["stats"] = PlayerStats.get_stats(self)
	dict["active_powers"] = active_powers.keys().map(func(x): return Utils.enum_to_str(ENUMS.POWER, x))
	dict["active_powers"].sort()
	dict["blackmap_bitmap"] = create_blackmap_bitmap()
	return dict

# Returns a newline separated grid of 1's and 0's which represent the tiles
# that the player has already revealed blackmap for.
func create_blackmap_bitmap() -> String:
	var bitmap = ""
	for y in range(gm.map_size.y):
		for x in range(gm.map_size.x):
			var tile := AUTO.vec_2_tile[Vector2i(x,y)] as Tile 
			if tile.get_blackmap_revealed_dict(get_unique_string()):
				bitmap += "1"
			else:
				bitmap += "0"
		bitmap += "\n"
	return bitmap

static func from_json(json: Dictionary, _gm: GameManager) -> Player:
	var _player_name = Utils.str_to_enum(ENUMS.PLAYER_NAME, json["name"])
	var _team_name = json["team_name"]
	var _age = Utils.str_to_enum(ENUMS.AGE, json["age"])
	var _civ_enum = Utils.str_to_enum(ENUMS.CIV, json["civ"])
	var _color = Utils.str_to_enum(ENUMS.TEAM_COLOR, json["color"])
	var _order = json["order"]
	var player = create_player(_player_name, _age, _gm, _civ_enum, _team_name, _color, _order, false)
	
	player.food = json["food"]
	player.gold = json["gold"]
	player.day_count = json["day_count"]
	player.techs = HashSet.neww(json["techs"].map(func(x): return Utils.str_to_enum(ENUMS.TECH, x)))
	player.active_powers = HashSet.neww(json["active_powers"].map(func(x): return Utils.str_to_enum(ENUMS.POWER, x)))
	
	# Add combatants that belong to each player
	for combatant_data in json["combatants"]:
		_gm.get_node("Combatants").add_child(Combatant.from_json(combatant_data, _gm, player).C)
	
	# Read the blackmap bitmap
	var bitmap = json["blackmap_bitmap"].split("\n")
	for y in range(_gm.map_size.y):
		for x in range(_gm.map_size.x):
			var tile := AUTO.vec_2_tile[Vector2i(x,y)] as Tile
			var c = bitmap[y][x]
			if c == "1":
				tile.update_blackmap_revealed_dict(player.get_unique_string(), true)
	return player

# If the tile is black or covered by fog, the tile cannot be directly seen.
func can_see_directly(tile: Tile) -> bool:
	if gm.is_black_map_enabled:
		if not tile.get_blackmap_revealed_dict(get_unique_string()):
			return false
	if gm.is_fog_of_war_enabled:
		if tile.get_LOS_count(get_unique_string()) == 0:
			return false
	return true

func show_visible_entities() -> void:
	for _tile in AUTO.vec_2_tile.values():
		var tile: Tile = _tile
		if gm.is_black_map_enabled:
			tile.is_black = not tile.get_blackmap_revealed_dict(get_unique_string())
		if gm.is_fog_of_war_enabled:
			tile.is_fogged = (tile.get_LOS_count(get_unique_string()) == 0)
	for _combatant in AUTO.get_all_combatants():
		var combatant: Combatant = _combatant
		combatant.visible = combatant.is_visible_to_player(self)
		# Hide combatants on transport boats
		if combatant.is_unit():
			if combatant.C.is_on_transport_boat():
				combatant.visible = false
	for _resource in AUTO.vec_2_resource.values():
		var resource: GResource = _resource
		resource.visible = resource.is_visible_to_player(self)

func has_TC() -> bool:
	return ENUMS.COMBATANT_NAME.TOWN_CENTER in building_counts
