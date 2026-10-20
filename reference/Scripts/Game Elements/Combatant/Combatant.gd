extends Node2D
class_name Combatant

# A tuple of x y coordinates
var tile_pos: Vector2i
var tile: Tile:
	get:return AUTO.vec_2_tile[tile_pos]
	set(_value):pass

var health: int = 0:
	get:return health
	set(value):
		health = clamp(value, 0, ConstData.MAX_HEALTH)
		%Visuals.set_health(health)

func lose_health_or_die(amount: int) -> void:
	health -= amount
	if health <= 0:
		die()

# For example if you research a tech that increase your attack stat, this won't
# modify your attack stat. This is important because modifiers like from
# terrain, only apply onto your base stats. Instead the modifier will be added to
# attack_mods. eg: 0.2 for a 20% boost.
# The format of this is {ENUMS.STAT.ATTACK: [[10],[0.2]]}
# This means a +10 to the stat and a final 20% boost
var attack_stat: int = 0
var defense_stat: int = 0
var stat_mods := StatMods.new()
var battles_entered: int = 0
var abilities: Dictionary

var _sight: int
var combatant_enum: ENUMS.COMBATANT_NAME

var combatant_type: ENUMS.COMBATANT_TYPE = ENUMS.COMBATANT_TYPE.UNSET
func is_building() -> bool:
	return combatant_type == ENUMS.COMBATANT_TYPE.BUILDING
func is_unit() -> bool:
	return combatant_type != ENUMS.COMBATANT_TYPE.UNSET and not is_building()

var gm: GameManager
var player: Player

# This is the child of the combatant, can be either a building or unit
var C
var is_just_born: bool
var is_holding_relic: bool
func get_combatant_number() -> int:
	if is_unit():
		return C.unit_number
	return C.building_number
func get_unique_string() -> String:
	return "%s#%d" % [Utils.enum_to_str(ENUMS.COMBATANT_NAME, combatant_enum), get_combatant_number()]

var food_income: int:
	get:
		if is_building():
			return C.__food_income__
		return food_income
	set(value): food_income = value
var gold_income: int:
	get:
		if is_building():
			return C.__gold_income__
		return 0
	set(value): gold_income = value

var menu: OptionButton
func create_popup_menu(actions: Array, callback: Callable, disabled: bool=false, disabled_actions: Array = []) -> void:
	if menu != null:
		menu.free()
		menu = null

	@warning_ignore("return_value_discarded")
	menu = OptionButton.new()
	# Null is always disabled
	menu.add_item("null")
	menu.set_item_disabled(0, true)
	
	var disabled_actions_set := HashSet.neww(disabled_actions)
	for idx in range(len(actions)):
		var action: String = actions[idx]
		menu.add_item(action)
		# Disable menu items
		if (action in disabled_actions_set) or disabled:
			# idx +1 to account for the already inserted "null" item
			menu.set_item_disabled(idx+1, true)
	
	# Cancel is never disabled
	menu.add_item("cancel")
	# len(actions) + 1 to account for "null" and "cancel" itself being added to the list
	menu.set_item_disabled(len(actions)+1, false)
	menu.select(0)
	
	%Visuals.get_node("%Popups").add_child(menu)
	menu.item_selected.connect(callback)
	menu.show_popup()

func get_menu_action_and_del(index: int) -> String:
	if menu == null:
		gm.logger.log_error("get_menu_action_and_del", "Asked to modify a non existent popup menu")
		return ""
	var action = menu.get_item_text(index)
	%Visuals.get_node("%Popups").remove_child(menu)
	menu.queue_free()
	menu = null
	return action

func init(_tile_pos: Vector2i, _health: int, 
	_combatant_enum: ENUMS.COMBATANT_NAME, _gm: GameManager, _player: Player,
	_is_just_born: bool, take_away_resources: bool, look_around: bool, 
	_C, _battles_entered: int, _is_holding_relic: bool, is_non_functional: bool, 
	_name: String) -> Combatant:
	tile_pos = _tile_pos
	combatant_enum = _combatant_enum
	gm = _gm
	player = _player
	C = _C
	C.P = self
	battles_entered = _battles_entered
	is_holding_relic = _is_holding_relic
	health = _health
	is_just_born = _is_just_born
	
	var food_and_gold_cost: Vector2i
	if _combatant_enum in ConstData.BUILDING_NAME_TO_DATA:
		var data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[_combatant_enum]
		defense_stat = data.defense_stat
		combatant_type = ENUMS.COMBATANT_TYPE.BUILDING
		_sight = data.sight
		food_and_gold_cost = data.get_food_and_gold_cost(player)
	else:
		var data: UnitData = ConstData.UNIT_NAME_TO_DATA[_combatant_enum]
		abilities = data.abilities.duplicate()
		combatant_type = data.combatant_type
		attack_stat = data.attack_stat
		defense_stat = data.defense_stat
		_sight = data.sight
		var is_on_market := false
		var spawning_building: Building = AUTO.vec_2_building.get(tile_pos, null)
		if spawning_building != null:
			if spawning_building.P.combatant_enum == ENUMS.COMBATANT_NAME.MARKET:
				is_on_market = true
		food_and_gold_cost = data.get_food_and_gold_cost(is_on_market, combatant_enum, player)
	# Heros have a different lookup table for attack and defense stat
	# Since it varies based on the age
	if Hero.is_hero(combatant_enum):
		var stats = Hero.get_hero_stats(combatant_enum, player.age)
		attack_stat = stats[0]
		defense_stat = stats[1]
	
	# Visuals
	var is_being_built := false
	if is_building():
		is_being_built = C.is_being_built
	%Visuals.init(not is_non_functional, is_non_functional, is_being_built, self)
	_C.sprite = %Visuals.get_node("%Sprite")
	#_C.sprite_animated = %Visuals.get_node("%Animated_Sprite")
	if is_non_functional:
		return self
	
	if is_just_born:
		player.day_starting.connect(gain_birth_health, CONNECT_ONE_SHOT)
	
	# For example if you've researched leather soles, you want the villager
	# to be spawned with a +1 speed.
	for tech in player.techs:
		TechTree.apply_tech_to_combatant(tech, self, look_around)
	
	# Taking away resources for creating the combatant
	if take_away_resources:
		var err_msg: String
		err_msg = player.take_away_resources(food_and_gold_cost)
		
		if err_msg:
			gm._root.create_notification_real(err_msg)
			queue_free()
			C.P = null
			return null
	
	# Updating visibility when you're spawned
	if look_around:
		if gm.is_black_map_enabled:
			clear_blackmap_by_looking_around()
		if gm.is_fog_of_war_enabled:
			clear_fog_of_war_in_LOS()
		gm.show_visible_entities()
	
	AUTO.combatant_counter += 1
	if _name != "":
		set_name(_name)
	else:
		set_name("Combatant%d"%[AUTO.combatant_counter])
	AUTO.node_name_to_combatant[name] = self
	
	return self

func get_effective_sight() -> int:
	var sight_mod = Utils.sum(stat_mods.get_mods(ENUMS.STAT.SIGHT).values())
	# Buildings do not get sight boost from terrain
	if is_building():
		return _sight + sight_mod
	return tile.sight_boost + _sight + sight_mod

signal fully_born
func can_gain_birth_health() -> bool:
	if is_building():
		# This is a shortcut, but basically building cant be fully born unless
		# there is a villager on top of them
		var building: Building = C
		if building.castle != null and building.castle.has_villager():
			return true
		if not (tile_pos in AUTO.vec_2_unit):
			return false
		var unit: Unit = AUTO.vec_2_unit[tile_pos]
		return unit.P.combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER
	else:
		# This is also a shortcut. Units can't be born unless they are on a 
		# building.
		if not (tile_pos in AUTO.vec_2_building):
			return false
		var building: Building = AUTO.vec_2_building[tile_pos]
		return not building.is_surrendered

func gain_birth_health() -> void:
	if can_gain_birth_health():
		health += ConstData.HEALTH_GAINED_AFTER_BIRTH
		if is_building():
			C.is_being_built = false
	is_just_born = false
	update_label()
	emit_signal("fully_born")

func get_type_matchup_mod(other_type: ENUMS.COMBATANT_TYPE, explanation: Dictionary) -> float:
	# RGD units no longer suffer penalty v.s. BLDGS.
	if combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
		if other_type == ENUMS.COMBATANT_TYPE.BUILDING:
			if ENUMS.TECH.FLAMING_ARROWS in player.techs:
				explanation["Tech: flaming arrows prevents debuff"] = 0.0
				return 0.0
	# Battleships gain +50% v.s. BLDGS.
	if combatant_enum == ENUMS.COMBATANT_NAME.BATTLE_SHIP:
		if other_type == ENUMS.COMBATANT_TYPE.BUILDING:
			if ENUMS.TECH.BOMBARDMENT in player.techs:
				explanation["Tech: bombardment"] = 0.50
				return 0.50
	# All INF units improve to +50% ATK v.s. BLDGS.
	if combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
		if other_type == ENUMS.COMBATANT_TYPE.BUILDING:
			if ENUMS.TECH.SAPPERS in player.techs:
				explanation["Tech: sappers"] = 0.50
				return 0.5
	var matchup_mod = ConstData.ATTACK_ADVANTAGES.get(combatant_type, {}).get(other_type, 0.0)
	if matchup_mod:
		explanation["%s vs %s" % [Utils.enum_to_str(ENUMS.COMBATANT_TYPE, combatant_type).to_lower(), Utils.enum_to_str(ENUMS.COMBATANT_TYPE, other_type).to_lower()]] = matchup_mod
	# Friendly units in sight gain +33% ATK vs. buildings.
	if other_type == ENUMS.COMBATANT_TYPE.BUILDING:
		if ENUMS.POWER.OVERWHELMING_SIEGE in player.active_powers:
			explanation["Power: overwhelming siege"] = 0.33
			matchup_mod += 0.33
	return matchup_mod

func get_experience_mod(explanation: Dictionary) -> float:
	# Buildings don't get an experience mod
	if is_building():
		return 0.0
	var num_ribbons := get_ribbons()
	var mod := num_ribbons * 0.15
	if mod:
		explanation["Experience: %d ribbons" % num_ribbons] = mod
	return mod

func get_ribbons() -> int:
	var battles_per_ribbon = 3
	if ENUMS.ABILITY.SEASONED_VETERAN in abilities:
		battles_per_ribbon = 2
		
	@warning_ignore("integer_division")
	return min(battles_entered / battles_per_ribbon, ConstData.MAX_UNIT_RIBBONS)

func get_terrain_mod(explanation: Dictionary) -> float:
	# Buildings don't get a terrain mod
	if is_building():
		return 0.0
	if tile.defense_boost:
		explanation["Terrain: %s def bonus" % Utils.enum_to_str(ENUMS.TILE_TYPE, tile.tile_type).to_lower()] = tile.defense_boost
	return tile.defense_boost

const TOWER_ADJACENT_DEF_BOOST = +0.25
func get_num_adjacent_allied_towers() -> int:
	var count: int = 0
	for vec in ConstData.CARDINALS.values():
		if (tile_pos + vec) in AUTO.vec_2_building:
			var building = AUTO.vec_2_building[tile_pos+vec]
			if building.P.combatant_enum == ENUMS.COMBATANT_NAME.TOWER:
				if building.P.player == player:
					count += 1
	return count

# Get defense mod boost that is contributed by buildings
func get_building_mod(explanation: Dictionary) -> float:
	if is_building():
		if combatant_type in ConstData.TOWN_BUILDINGS:
			var num_adj_towers := get_num_adjacent_allied_towers()
			var mod := TOWER_ADJACENT_DEF_BOOST*num_adj_towers
			explanation["Terrain: %d adj towers"] = mod
			return mod
		return 0.0
	# If a unit is standing on a building
	elif is_unit():
		# Assuming that you can only be standing on a building that you own
		if tile_pos in AUTO.vec_2_building:
			var building: Building = AUTO.vec_2_building[tile_pos]
			explanation["Terrain: standing on %s" % Utils.enum_to_str(ENUMS.COMBATANT_NAME, building.P.combatant_enum)] = building.defense_boost
			return building.defense_boost
		return 0.0
	else:
		gm.logger.log_error("get_building_mod", "Encountered combatant with UNSET combatant type")
		@warning_ignore("assert_always_false")
		assert(false)
	return 0.0

func get_terrain_or_building_mod(explanation: Dictionary) -> float:
	if is_building():
		# Buildings aren't affected by terrain mods
		return get_building_mod(explanation)
	elif is_unit():
		# If the unit is standing on a building it takes precedence over terrain
		if tile_pos in AUTO.vec_2_building:
			return get_building_mod(explanation)
		else:
			return get_terrain_mod(explanation)
	else:
		gm.logger.log_error("get_terrain_or_building_mod", "Encountered combatant with UNSET combatant type")
		@warning_ignore("assert_always_false")
		assert(false)
	return 0.0

func get_attack_stat_mods(explanation: Dictionary) -> float:
	var attack_stat_mods = Utils.dict_map(stat_mods.get_mods(ENUMS.STAT.ATTACK), func(x): return [StatMods.convert_mod_key_to_description(x[0]), x[1]])
	explanation.merge(attack_stat_mods)
	return Utils.sum(attack_stat_mods.values())

func get_effective_attack_stat(other: Combatant, explanation:={}) -> int:
	var other_type := other.combatant_type if other!=null else ENUMS.COMBATANT_TYPE.UNSET
	var total_percent_multiplier = 1 + get_attack_stat_mods(explanation) + \
									get_type_matchup_mod(other_type, explanation) + get_experience_mod(explanation)
	# Check for abilities
	# Plains Charge - Gains +33% ATK when attacking units on Plains that don't have "Plains Charge.
	if ENUMS.ABILITY.PLAINS_CHARGE in abilities:
		if other!=null and not ENUMS.ABILITY.PLAINS_CHARGE in other.abilities:
			if other.tile.tile_type in {ENUMS.TILE_TYPE.PLAINS:1,ENUMS.TILE_TYPE.PLAINS_ROAD:1}:
				total_percent_multiplier += 0.33
				explanation["Ability: plains charge"] = 0.33
	# Desert Charge - Gain +33% ATK when attacking units on Desert that don't have
	if ENUMS.ABILITY.DESERT_CHARGE in abilities:
		if other!=null and not ENUMS.ABILITY.DESERT_CHARGE in other.abilities:
			if other.tile.tile_type in {ENUMS.TILE_TYPE.DESERT:1,ENUMS.TILE_TYPE.DESERT_ROAD:1}:
				total_percent_multiplier += 0.33
				explanation["Ability: desert charge"] = 0.33
	# Woodsman - +33% ATK and DEF when attacking units in the forest, that dont have Woodsman.
	if ENUMS.ABILITY.WOODSMAN in abilities:
		if other!=null and not ENUMS.ABILITY.WOODSMAN in other.abilities:
			if other.tile.tile_type == ENUMS.TILE_TYPE.FOREST:
				total_percent_multiplier += 0.33
				explanation["Ability: woodsman"] = 0.33
	# Scares Horses - +33% ATK and DEF when fighting horse units.
	if ENUMS.ABILITY.SCARES_HORSES in abilities:
		if other!=null and UnitData.is_horse(other.combatant_enum):
			total_percent_multiplier += 0.33
			explanation["Ability: scare horses"] = 0.33
	# Anti-Cavalry - When fighting cavalry, gets 83% ATK and DEF bonus and "First Strike."
	if ENUMS.ABILITY.ANTI_CAVALRY in abilities:
		if other!=null and other.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
			total_percent_multiplier += 0.83
			explanation["Ability: anti cavalry"] = 0.83
	# Causes Fear - Opponents always suffer -25% ATK and DEF.
	if other!= null and ENUMS.ABILITY.CAUSES_FEAR in other.abilities:
		total_percent_multiplier -= 0.25
		explanation["Ability: causes fear"] = -0.25
	# Volley - When health greater than 50% +33% ATK.
	if ENUMS.ABILITY.VOLLEY in abilities:
		if health >= 50:
			total_percent_multiplier += 0.33
			explanation["Ability: volley"] = 0.33
	# Pillage - All friendly units gain +50% ATK vs. Mills, Mines, and Farms
	if other!= null and other.combatant_enum in {ENUMS.COMBATANT_NAME.MILL:1, ENUMS.COMBATANT_NAME.FARM:1, ENUMS.COMBATANT_NAME.MINE:1}:
		if ENUMS.POWER.PILLAGE in player.active_powers:
			total_percent_multiplier += 0.50
			explanation["Power: pillage"] = 0.50
	return ceil(attack_stat * total_percent_multiplier)

func get_attack_strength(other: Combatant) -> float:
	var temp_health = health
	# Frenzy - Attack and counterattack at full health (100) until completely dead.
	if ENUMS.ABILITY.FRENZY in abilities:
		temp_health = 100
	return float(temp_health * get_effective_attack_stat(other))

func get_defense_stat_mods(explanation: Dictionary) -> float:
	var defense_stat_mods := Utils.dict_map(stat_mods.get_mods(ENUMS.STAT.DEFENSE), func(x): return [StatMods.convert_mod_key_to_description(x[0]), x[1]])
	explanation.merge(defense_stat_mods)
	return Utils.sum(defense_stat_mods.values())

func get_effective_defense_stat(other: Combatant, explanation:={}) -> int:
	var other_type := other.combatant_type if other!=null else ENUMS.COMBATANT_TYPE.UNSET
	var total_percent_multiplier = 1 + get_type_matchup_mod(other_type, explanation) + get_experience_mod(explanation) + \
							get_terrain_or_building_mod(explanation) + get_defense_stat_mods(explanation)
	# Scares Horses - +33% ATK and DEF when fighting horse units.
	if ENUMS.ABILITY.SCARES_HORSES in abilities:
		if other!=null and UnitData.is_horse(other.combatant_enum):
			total_percent_multiplier += 0.33
			explanation["Ability: scares horses"] = 0.33
	# Anti-Cavalry - When fighting cavalry, gets 83% ATK and DEF bonus and "First Strike."
	if ENUMS.ABILITY.ANTI_CAVALRY in abilities:
		if other!=null and other.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
			total_percent_multiplier += 0.83
			explanation["Ability: anti-cavalry"] = 0.83
	# Causes Fear - Opponents always suffer -25% ATK and DEF.
	if other!=null and ENUMS.ABILITY.CAUSES_FEAR in other.abilities:
		total_percent_multiplier -= 0.25
		explanation["Ability: causes fear"] = -0.25
	# Woodsman - +33% ATK and DEF when fighting in the forest.
	if ENUMS.ABILITY.WOODSMAN in abilities:
		if tile.tile_type == ENUMS.TILE_TYPE.FOREST:
			total_percent_multiplier += 0.33
			explanation["Ability: woodsman"] = 0.33
	return ceil(defense_stat * total_percent_multiplier)

func get_defense_strength(other: Combatant) -> float:
	var temp_health = health
	# Frenzy - Attack and counterattack at full health (100) until completely dead.
	if ENUMS.ABILITY.FRENZY in abilities:
		temp_health = 100
	return float(temp_health * get_effective_defense_stat(other))

func reduce_health(percent: float) -> void:
	health = ceil(float(health) * percent)

const POPUP_GOOD_SPRITE_SCALE = Vector2(0.376,0.376)
const POPUP_BAD_SPRITE_SCALE = Vector2(0.2,0.2)
@rpc("any_peer", "call_local")
func show_attack_panel(_tile_pos: Vector2i) -> void:
	var args := {"tile_pos": var_to_str(_tile_pos)}
	gm.logger.log_rpc("show_attack_panel", args, self)
	
	var panel = gm.get_node("%Confirm_Attack")
	panel.visible = true
	var you: Combatant
	var them: Combatant
	var health_after = attack_real(_tile_pos, true)
	var you_after_health: int
	var them_after_health: int
	# Perform a swap since this function can be called by RPC
	if gm.is_current_player():
		you = self
		them = AUTO.get_occupied_combatant(_tile_pos)[-1]
		panel.get_node("VBox/Label").visible = true
		panel.get_node("VBox/HBox2").visible = true
		you_after_health = health_after[0]
		them_after_health = health_after[1]
	else:
		them = self
		you = AUTO.get_occupied_combatant(_tile_pos)[-1]
		# Hide the are you sure you want to attack label
		# And the yes no buttons if you're not the person in control
		panel.get_node("VBox/Label").visible = false
		panel.get_node("VBox/HBox2").visible = false
		you_after_health = health_after[1]
		them_after_health = health_after[0]
	
	clear_attack_signals()
	var close : Button = gm.get_node("%Close_Attack")
	close.pressed.connect(cancel_attack, CONNECT_ONE_SHOT)
	
	var your_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,you.combatant_enum)
	var their_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,them.combatant_enum)
	panel.get_node("VBox/HBox/Yours/Name/Label").text = your_name.capitalize().to_upper()
	panel.get_node("VBox/HBox/Theirs/Name/Label").text = their_name.capitalize().to_upper()
	panel.get_node("VBox/HBox/Yours/Name/Control/Sprite2D").texture = you.C.sprite.texture
	if you.C.sprite.texture.get_size() == Vector2(256, 256):
		panel.get_node("VBox/HBox/Yours/Name/Control/Sprite2D").scale = POPUP_GOOD_SPRITE_SCALE
	else:
		panel.get_node("VBox/HBox/Yours/Name/Control/Sprite2D").scale = POPUP_BAD_SPRITE_SCALE
	panel.get_node("VBox/HBox/Theirs/Name/Control/Sprite2D").texture = them.C.sprite.texture
	if them.C.sprite.texture.get_size() == Vector2(256, 256):
		panel.get_node("VBox/HBox/Theirs/Name/Control/Sprite2D").scale = POPUP_GOOD_SPRITE_SCALE
	else:
		panel.get_node("VBox/HBox/Theirs/Name/Control/Sprite2D").scale = POPUP_BAD_SPRITE_SCALE
	panel.get_node("VBox/HBox/Yours/Health/Label").text = "%d -> %d" % [you.health, you_after_health]
	panel.get_node("VBox/HBox/Theirs/Health/Label").text = "%d -> %d" % [them.health, them_after_health]
	
	var exp_node: Panel = panel.get_node("Exp Panel")
	var exp_dict: Dictionary = {}
	panel.get_node("VBox/HBox/Yours/Attack/Label").text = "%d%+d" % [you.attack_stat, you.get_effective_attack_stat(them, exp_dict)-you.attack_stat]
	add_confirm_attack_hover_text(panel.get_node("VBox/HBox/Yours/Attack/Control2/Sprite2D"), exp_dict, exp_node)
	exp_dict.clear()
	panel.get_node("VBox/HBox/Yours/Defense/Label").text = "%d%+d" % [you.defense_stat, you.get_effective_defense_stat(them, exp_dict)-you.defense_stat]
	add_confirm_attack_hover_text(panel.get_node("VBox/HBox/Yours/Defense/Control2/Sprite2D"), exp_dict, exp_node)
	exp_dict.clear()
	panel.get_node("VBox/HBox/Theirs/Attack/Label").text = "%d%+d" % [them.attack_stat, them.get_effective_attack_stat(you, exp_dict)-them.attack_stat]
	add_confirm_attack_hover_text(panel.get_node("VBox/HBox/Theirs/Attack/Control2/Sprite2D"), exp_dict, exp_node)
	exp_dict.clear()
	panel.get_node("VBox/HBox/Theirs/Defense/Label").text = "%d%+d" % [them.defense_stat, them.get_effective_defense_stat(you, exp_dict)-them.defense_stat]
	add_confirm_attack_hover_text(panel.get_node("VBox/HBox/Theirs/Defense/Control2/Sprite2D"), exp_dict, exp_node)
	exp_dict.clear()
	if gm.is_current_player():
		panel.get_node("%ConfirmAttack_Yes").pressed.connect(confirm_attack, CONNECT_ONE_SHOT)
		panel.get_node("%ConfirmAttack_No").pressed.connect(cancel_attack, CONNECT_ONE_SHOT)
	if not gm.is_current_player():
		if gm.camera_sync == ENUMS.CAMERA_SYNC.PARTIAL:
			if gm.is_fog_of_war_enabled or gm.is_black_map_enabled:
				if gm.me_player.can_see_directly(them.tile):
					gm.focus_onto_combatant(them)
				elif gm.me_player.can_see_directly(you.tile):
					gm.focus_onto_combatant(you)

func add_confirm_attack_hover_text(node: Control, exp_dict: Dictionary, exp_node: Panel):
	exp_dict = Utils.dict_map(exp_dict, func(x): return [x[0], str(int(x[1]*100))+"%"])
	var text = "Explanation: " + str(exp_dict)
	node.mouse_entered.connect(func(): exp_node.get_children()[0].text = text)
	node.mouse_entered.connect(func(): exp_node.visible = true)
	node.mouse_exited.connect(func(): exp_node.visible = false)

@rpc("any_peer", "call_local")
func hide_attack_panel() -> void:
	gm.logger.log_rpc("hide_attack_panel", {}, self)
	gm.get_node("%Confirm_Attack").visible = false

var tile_to_attack_unconfirmed: Vector2i
func attack(_tile_pos: Vector2i, is_confirmed: bool) -> void:
	if not is_confirmed:
		tile_to_attack_unconfirmed = _tile_pos
		var show_err = rpc("show_attack_panel", _tile_pos)
		if show_err: gm.logger.log_rpc_error("show_attack_panel", show_err)
		return
	var attack_err = rpc("attack_real", _tile_pos)
	if attack_err: gm.logger.log_rpc_error("attack_real", attack_err)
	var done_err = C.rpc("done_real")
	if done_err: gm.logger.log_rpc_error("done_real", done_err)

# Depending on the UI Route the player takes to close the attack panel
# Some signals are left connected to the same combatant even after closing
# This aims to fix that issue and reduce unnecessary errors in the debugger
func clear_attack_signals() -> void:
	Utils.disconnect_all(gm.get_node("%ConfirmAttack_Yes"))
	Utils.disconnect_all(gm.get_node("%ConfirmAttack_No"))
	Utils.disconnect_all(gm.get_node("%Close_Attack"))

func confirm_attack():
	attack(tile_to_attack_unconfirmed, true)
	var err = rpc("hide_attack_panel")
	if err: gm.logger.log_rpc_error("hide_attack_panel", err)

func cancel_attack():
	C.has_moved_this_turn = false
	gm.selected_combatant = self
	var err = rpc("hide_attack_panel")
	if err: gm.logger.log_rpc_error("hide_attack_panel", err)
	create_popup_menu(C.get_actions(), C.perform_selected_action)
	gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

# Determining who get's first strike
static func is_attack_order_swap_needed(c1:Combatant, c2:Combatant) -> bool:
	var c1_has_first_strike = false
	var c2_has_first_strike = false
	
	# Skirmish - Gains First Strike against all units with a range of 1.
	if Utils.manhattan_distance(c1.tile_pos, c2.tile_pos) == 1:
		if ENUMS.ABILITY.SKIRMISH in c1.abilities:
			c1_has_first_strike = true
		if ENUMS.ABILITY.SKIRMISH in c2.abilities:
			c2_has_first_strike = true
	# First Strike - Always strike first, even when defending (unless fighting another First Strike unit).
	if ENUMS.ABILITY.FIRST_STRIKE in c1.abilities:
		c1_has_first_strike = true
	if ENUMS.ABILITY.FIRST_STRIKE in c2.abilities:
		c2_has_first_strike = true
	# Anti-Cavalry - When fighting cavalry, gets 83% ATK and DEF bonus and "First Strike."
	if ENUMS.ABILITY.ANTI_CAVALRY in c1.abilities and c2.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
		c1_has_first_strike = true
	if ENUMS.ABILITY.ANTI_CAVALRY in c2.abilities and c1.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
		c2_has_first_strike = true
	
	if c2_has_first_strike and not c1_has_first_strike:
		return true
	return false

# Returns the health of c1 and c2 after the end of the attack
@rpc("any_peer", "call_local")
func attack_real(_tile_pos: Vector2i, analytic_only: bool = false) -> Array:
	var args := {"tile_pos": var_to_str(_tile_pos), "analytic_only": var_to_str(analytic_only)}
	gm.logger.log_rpc("attack_real", args, self)
	var c1 : Combatant = self as Combatant
	# Attack a unit first is possible, then a building second
	var c2 : Combatant = AUTO.get_occupied_combatant(_tile_pos)[-1] as Combatant
	
	var were_combatants_swapped := false
	if Combatant.is_attack_order_swap_needed(c1, c2):
		c1 = c2
		c2 = self
		were_combatants_swapped = true
		print("Attack orders were swapped")
	
	var c1_og_health: int = c1.health
	var c2_og_health: int = c2.health
	var c1_og_battles_entered: int = c1.battles_entered
	var c2_og_battles_entered: int = c2.battles_entered
	
	c2.reduce_health(1-(c1.get_attack_strength(c2) / (2 * c2.get_defense_strength(c1))))
	c1.battles_entered += 1
	if not analytic_only: 
		c1.play_animation(ENUMS.ANIMATION.ATTACK, 0.0)
	
	c2.update_label()
	if c2.health <= 0:
		if ENUMS.ABILITY.ZEAL in c1.abilities and c2.is_unit(): c1.health += 20
		var retval1 = [c1.health, c2.health]
		if were_combatants_swapped: retval1.reverse()
		# Revert health change
		if analytic_only:
			c1.health = c1_og_health
			c2.health = c2_og_health
			c1.battles_entered = c1_og_battles_entered
			c2.battles_entered = c2_og_battles_entered
		else:
			c2.die()
		return retval1
	
	# If it is a unit and it can't counter attack
	if c2.can_counter(c1):
		c1.reduce_health(1-(c2.get_attack_strength(c1) / (2 * c1.get_defense_strength(c2))))
		c2.battles_entered += 1
		if not analytic_only: 
			c2.play_animation(ENUMS.ANIMATION.ATTACK, 0.35)
		
		c1.update_label()
		if c1.health <= 0:
			var retval2 = [c1.health, c2.health]
			if were_combatants_swapped: retval2.reverse()
			# Revert health change
			if analytic_only: 
				c1.health = c1_og_health
				c2.health = c2_og_health
				c1.battles_entered = c1_og_battles_entered
				c2.battles_entered = c2_og_battles_entered
			else:
				c1.die()
			return retval2
	
	# Rapid Fire - When attacking, gets additional attack after opponent's counter-attack.
	if ENUMS.ABILITY.RAPID_FIRE in c1.abilities:
		c2.reduce_health(1-(c1.get_attack_strength(c2) / (2 * c2.get_defense_strength(c1))))
		c2.update_label()
		if not analytic_only: 
			c1.play_animation(ENUMS.ANIMATION.ATTACK, 0.70)
		
		if c2.health <= 0:
			var retval3 = [c1.health, c2.health]
			if were_combatants_swapped: retval3.reverse()
			# Revert health change
			if analytic_only: 
				c1.health = c1_og_health
				c2.health = c2_og_health
				c1.battles_entered = c1_og_battles_entered
				c2.battles_entered = c2_og_battles_entered
			else:
				c2.die()
			return retval3
	
	# Zeal - Automatically heals 20 Health after any battle against another unit 
	if ENUMS.ABILITY.ZEAL in c1.abilities and c2.is_unit():
		c1.health += 20
	if ENUMS.ABILITY.ZEAL in c2.abilities and c1.is_unit():
		c2.health += 20
	
	var retval = [c1.health, c2.health]
	if were_combatants_swapped: retval.reverse()
	# Revert health change
	if analytic_only: 
		c1.health = c1_og_health
		c2.health = c2_og_health
		c1.battles_entered = c1_og_battles_entered
		c2.battles_entered = c2_og_battles_entered
	return retval

func can_counter(c1: Combatant) -> bool:
	if self.is_building():
		return false
	if ENUMS.ABILITY.NO_COUNTER in self.abilities:
		return false
	if ENUMS.ABILITY.UNITS_ONLY in self.abilities and c1.is_building():
		return false
	if ENUMS.ABILITY.BUILDINGS_ONLY in self.abilities and c1.is_unit():
		return false
	return c1 in C.get_attackable_combatants(true)

func die(did_die_through_combat=true) -> void:
	if is_building():
		if did_die_through_combat:
			# Remove castle from all locations in vec_2_building afted death.
			# The casle also performs erasing vec_2_building, since it needs to take care
			# of 4 tiles. So we put the other buildings in a separate branch.
			if C.castle != null:
				C.castle.die()
			else:
				# Disable adjacent town buildings if a town center dies
				if C.town_center != null: 
					C.town_center.die()
				# Disable adjacent farms if a mill dies
				if C.mill != null: 
					C.mill.die()
		Utils.safe_erase(AUTO.vec_2_building, tile_pos)
		if not is_just_born and not C.is_surrendered:
				Counter.decrement(player.building_counts, combatant_enum)
		# If there's a resource under the building, make it visible
		if tile_pos in AUTO.vec_2_resource:
			AUTO.vec_2_resource[tile_pos].get_node("Game_Sprite").visible = true
	elif is_unit():
		var found = AUTO.vec_2_unit.erase(tile_pos)
		if not found: 
			gm.logger.log_error("die", "Failed to find key in dict: " + str(tile_pos))
		for node_name in C.contained_combatant_node_names:
			var contained_combatant: Combatant = AUTO.node_name_to_combatant[node_name]
			contained_combatant.die(did_die_through_combat)
	else:
		gm.logger.log_error("die", "Encountered combatant with UNSET combatant type")
		@warning_ignore("assert_always_false")
		assert(false)
	visible = false
	# Relic needs to be available for recapture upon death
	if is_holding_relic:
		GResource.create_resource(ENUMS.RESOURCE.RELIC, tile_pos, false, {}, gm)
	
	if gm.is_fog_of_war_enabled:
		pull_in_fog_of_war_in_LOS()
	gm.show_visible_entities()
	queue_free()
	C.queue_free()

func _to_string() -> String:
	var str_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,combatant_enum)
	return "Name=%s Position=%s" % [str_name, str(tile_pos)]

func clear_blackmap_by_looking_around() -> void:
	for _tile in MapTools.get_reachable_tiles(self, ENUMS.BFS_COMBATANT_PROPERTY.SIGHT, gm.map_size):
		_tile = _tile as Tile
		_tile.update_blackmap_revealed_dict(player.get_unique_string(), false)

func clear_fog_of_war_in_LOS() -> void:
	for _tile in MapTools.get_reachable_tiles(self, ENUMS.BFS_COMBATANT_PROPERTY.SIGHT, gm.map_size):
		_tile = _tile as Tile
		_tile.update_LOS_count(player.get_unique_string(), get_unique_string(), true)

func pull_in_fog_of_war_in_LOS() -> void:
	for _tile in MapTools.get_reachable_tiles(self, ENUMS.BFS_COMBATANT_PROPERTY.SIGHT, gm.map_size):
		_tile = _tile as Tile
		_tile.update_LOS_count(player.get_unique_string(), get_unique_string(), false)

###
# Attacking strength = health of attacking unit * attack value of attacking unit
# Defense strength = health of defending unit * defense value of defending unit
#"		Percentage of          Attack strength
#       defending unit's  =  --------------------  * 100
#       health lost          2 * Defense strength"
# The calcualtion is the same for the counter attack execept you should now 
# use the decreased health value of the counter attacking unit
###

###
# A very important aspect of this game is developing strong, experienced units.
# Units get a "ribbon" every 3 battles (Samurai, every 2 battles!), up to a
# maximum of 3 ribbons (9 battles for most units, 6 battles for Samurai).  Every
# ribbon gives you a 15% bonus to both your attack and defense values
###

func update_label() -> void:
	get_node("Label").text = Utils.enum_to_str(ENUMS.COMBATANT_NAME,combatant_enum).substr(0,3) + " " + str(health)
	C.show_info_in_corner_real()

func to_json() -> Dictionary:
	return {"health":health,
		"tile_pos":var_to_str(tile_pos),
		"battles_entered":battles_entered, 
		"name": Utils.enum_to_str(ENUMS.COMBATANT_NAME, combatant_enum),
		"node_name": str(name),
		"is_just_born":is_just_born, 
		"is_being_built":C.is_being_built if is_building() else false,
		"is_holding_relic":is_holding_relic,
		"is_surrendered":C.is_surrendered if is_building() else false,
		"stat_mods":stat_mods.to_json(),
		"contained_combatant_node_names": C.contained_combatant_node_names if is_unit() else []}

static func from_json(json: Dictionary, _gm: GameManager, _player: Player) -> Combatant:
	var c_enum = Utils.str_to_enum(ENUMS.COMBATANT_NAME, json["name"])
	var _health = json["health"]
	var _is_just_born = json["is_just_born"]
	var _tile_pos = str_to_var(json["tile_pos"])
	var _is_holding_relic = json["is_holding_relic"]
	var combatant: Combatant
	if c_enum in ConstData.BUILDING_NAME_TO_DATA:
		var building = Building.create_building(c_enum, _tile_pos, _gm, 
			_player, _is_just_born, false, false, _health, 
			_is_holding_relic, false, json["is_surrendered"], json["node_name"])
		if json.get("is_being_built", false) and not _is_just_born:
			_player.day_starting.connect(building.P.gain_birth_health, CONNECT_ONE_SHOT)
		combatant = building.P
	else:
		var contained_combatant_names: Array[String] = []
		contained_combatant_names.append_array(json["contained_combatant_node_names"])
		var unit = Unit.create_unit(c_enum, _tile_pos, _gm, _player, _is_just_born, 
			false, false, _health, json["battles_entered"], 
			_is_holding_relic, false, contained_combatant_names, json["node_name"])
		combatant = unit.P
	combatant.stat_mods = StatMods.from_json(json["stat_mods"], _player)
	return combatant

var fake_combatant: Combatant
func show_prospective_combatant_info(index: int, is_prospective_combatant_a_building: bool) -> bool:
	if fake_combatant: 
		fake_combatant.die()
		fake_combatant = null
	assert(gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var action = menu.get_item_text(index)
	if action == "cancel": return false
	if action == "null": return false
	var c_name = action.to_upper().split(" ")[0]
	var c_enum = ENUMS.COMBATANT_NAME[c_name]
	if is_prospective_combatant_a_building:
		fake_combatant = Building.create_building(c_enum, Vector2i(-1,-1), gm, 
												player, false, false, false, ConstData.MAX_HEALTH, false, true, false, "").P
	else:
		fake_combatant = Unit.create_unit(c_enum, Vector2i(-1,-1), gm, 
											player, false, false, false, true, false, true, true, [], "").P
	fake_combatant.visible = false
	fake_combatant.C.show_info_in_corner_real()
	return true

func is_visible_to_player(_player: Player) -> bool:
	# A moving unit can always be seen by the owning player
	if is_unit():
		if C.is_moving:
			if player == _player:
				return true
	return _player.can_see_directly(tile)

func flash_reachable_tiles(property: ENUMS.BFS_COMBATANT_PROPERTY, flash_duration: float = 2.0) -> void:
	var tiles_to_flash = MapTools.get_reachable_tiles(self, property, gm.map_size)
	tiles_to_flash.append(tile)
	var tile_poss_to_flash = tiles_to_flash.map(func(x: Tile): return x.tile_pos)
	gm.tilemap_highlighter.flash_tiles(tile_poss_to_flash, property, flash_duration)

func set_gray(toggle: bool) -> void:
	%Visuals.set_gray(toggle)

func play_animation(animation: ENUMS.ANIMATION, delay: float) -> void:
	%Visuals.play_animation(animation, delay)
