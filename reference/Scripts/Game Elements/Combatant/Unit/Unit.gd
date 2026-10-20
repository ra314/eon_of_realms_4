extends Node2D
class_name Unit

var is_active: bool = false
var attack_range: int = 0
var has_moved_this_turn: bool:
	get:
		return has_moved_this_turn
	set(value):
		has_moved_this_turn = value
		P.set_gray(has_moved_this_turn)

var prev_tile_pos: Vector2i
var _speed: int = 0
func get_effective_speed() -> int:
	return _speed + Utils.sum(P.stat_mods.get_mods(ENUMS.STAT.SPEED).values())

var sprite : Sprite2D
var unit_number: int
var contained_combatant_node_names: Array[String]
var sprite_animated: AnimatedSprite2D

var P: Combatant
var monk: Monk
var villager: Villager
var hero: Hero

func init(_tile_pos: Vector2i, _combatant_enum: ENUMS.COMBATANT_NAME, 
	_gm: GameManager, _player: Player, health: int, is_just_born: bool, 
	take_away_resources: bool, look_around: bool, battles_entered: int,
	is_holding_relic: bool, is_non_functional: bool, 
	_contained_combatant_node_names: Array[String], _name: String) -> Unit:
	# Initialising variables
	assert(_combatant_enum in ConstData.UNIT_NAME_TO_DATA)
	var data: UnitData = ConstData.UNIT_NAME_TO_DATA[_combatant_enum]
	_speed = data.speed
	attack_range = data.attack_range
	contained_combatant_node_names = _contained_combatant_node_names
	AUTO.vec_2_unit[_tile_pos] = self
	
	%Combatant.init(_tile_pos, health, _combatant_enum, _gm, 
		_player, is_just_born, take_away_resources, look_around, self,
		battles_entered, is_holding_relic, is_non_functional, _name)
	if P == null:
		queue_free()
		Utils.safe_erase(AUTO.vec_2_unit, _tile_pos)
		return null
	
	# Early return
	if is_non_functional:
		Utils.safe_erase(AUTO.vec_2_unit, _tile_pos)
		return self
	
	# Enable unit movement at the end of every day
	# Enable passive healing from being on an allied building
	P.player.day_starting.connect(func(): has_moved_this_turn=false)
	P.player.day_starting.connect(gain_health_if_on_building)
	
	if ENUMS.ABILITY.FISHING_NET in P.abilities:
		P.player.day_starting.connect(set_food_income_if_on_fish)
	
	position = P.tile_pos*ConstData.TILE_SIZE
	
	AUTO.unit_counter += 1
	unit_number = AUTO.unit_counter
	set_name("Unit%d"%[AUTO.unit_counter])
	
	if is_just_born:
		# You cannot move on the turn you are born
		has_moved_this_turn = true
	if Monk.is_monk(_combatant_enum):
		monk = Monk.new().init(self)
		add_child(monk)
	if _combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER:
		villager = Villager.new().init(self)
		add_child(villager)
	if Hero.is_hero(_combatant_enum):
		hero = Hero.new().init(self)
		add_child(hero)
	return self

func set_food_income_if_on_fish() -> void:
	if P.tile_pos in AUTO.vec_2_resource:
		var resource: GResource = AUTO.vec_2_resource[P.tile_pos]
		if resource.resource_enum == ENUMS.RESOURCE.FISH:
			P.food_income = ConstData.FOOD_FROM_FISHING

static func create_unit(combatant_enum: ENUMS.COMBATANT_NAME, tile_pos: Vector2i, _gm: GameManager, \
	player: Player, is_just_born: bool, take_away_resources: bool, 
	look_around: bool, health: int,
	battles_entered: int, is_holding_relic: bool,
	is_non_functional: bool, 
	_contained_combatant_node_names: Array[String] = [], _name: String = "") -> Unit:
	var UNIT_NODE : Unit = ScenePreloader.UNIT_SCENE.instantiate() as Unit
	return UNIT_NODE.init(tile_pos, combatant_enum, _gm, 
		player, health, is_just_born, take_away_resources, look_around,
		battles_entered, is_holding_relic, is_non_functional, _contained_combatant_node_names, _name)

func gain_health_if_on_building() -> void:
	if not P.tile_pos in AUTO.vec_2_building: return
	var building: Building = AUTO.vec_2_building[P.tile_pos]
	if building.P.is_just_born: return
	if building.is_surrendered: return
	if building.P.player.team_enum != P.player.team_enum: return
	if P.is_just_born: return
	if ENUMS.TECH.IMPROVED_REPAIR in P.player.techs \
		and P.combatant_type == ENUMS.COMBATANT_TYPE.NAVAL:
		P.health += ConstData.HEALTH_HEALED_BY_PORT_PER_TURN
	else:
		P.health += ConstData.HEALTH_HEALED_BY_BUILDING_PER_TURN

func promote() -> bool:
	# Heros have their attack stat change between ages
	if Hero.is_hero(P.combatant_enum):
		var stats = Hero.get_hero_stats(P.combatant_enum, P.player.age)
		P.attack_stat = stats[0]
		P.defense_stat = stats[1]
		return true
	
	if not (P.combatant_enum in ConstData.UNIT_TO_PROMOTION):
		return false
	
	# Archers only promote when they hit imperial age
	if P.combatant_enum == ENUMS.COMBATANT_NAME.ARCHERS:
		if P.player.age != ENUMS.AGE.IMPERIAL:
			return false
	var new_unit := Unit.create_unit(ConstData.UNIT_TO_PROMOTION[P.combatant_enum],
		P.tile_pos, P.gm, P.player, false, false, true, P.health, P.battles_entered, P.is_holding_relic, false, [], "")
	new_unit.P.battles_entered = P.battles_entered
	new_unit.P.is_just_born = P.is_just_born
	new_unit.has_moved_this_turn = has_moved_this_turn
	AUTO.vec_2_unit[P.tile_pos] = new_unit
	P.gm.get_node("Combatants").add_child(new_unit)
	visible = false
	queue_free()
	return true

func perform_selected_action(index: int) -> void:
	assert(P.gm.state == ENUMS.GAME_STATE.SELECTING_ACTION)
	var action = P.get_menu_action_and_del(index)
	perform_selected_action_string(action)

func perform_selected_action_string(action: String) -> void:
	action = action.split(" ")[0]
	match action:
		"cancel":
			move_to(prev_tile_pos)
			# This is needed because after calling move(), prev tile pos will be the new tile pos
			prev_tile_pos = P.tile_pos
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
		"done":
			P.gm.selected_combatant = null
			P.gm.state = ENUMS.GAME_STATE.UNSET
			var err = rpc("done_real")
			if err: 
				P.gm.logger.log_rpc_error("done_real", err)
				return
		"attack":
			if ENUMS.ABILITY.NO_MOVE_AND_ATTACK in P.abilities:
				if P.tile_pos != prev_tile_pos:
					return
			var target_tile_poss := get_attackable_combatants().map(func(x: Combatant): return x.tile_pos)
			P.gm.tilemap_highlighter.turn_on_highlight(target_tile_poss, ENUMS.HIGHLIGHT_COLOR.YELLOW)
			P.gm.state = ENUMS.GAME_STATE.SELECTING_COMBATANT_TO_ATTACK
		"build":
			var buildables = villager.get_possible_buildables()
			var building_infos = []
			for building_enum in buildables:
				var building_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,building_enum).to_lower()
				var building_data: BuildingData = ConstData.BUILDING_NAME_TO_DATA[building_enum]
				var building_info = building_name + " " + GameUtils.format_cost(building_data.get_food_and_gold_cost(P.player))
				building_infos.append(building_info)
			P.create_popup_menu(building_infos, villager.build_selected_building)
			P.menu.item_focused.connect(func(x): P.show_prospective_combatant_info(x, true))
		"demolish":
			var err = villager.rpc("demolish_building_real")
			if err:
				P.gm.logger.log_rpc_error("demolish_building_real", err)
				return
		"finish":
			var err = villager.rpc("finish_building_real")
			if err:
				P.gm.logger.log_rpc_error("finish_building_real", err)
				return
		"repair":
			var err = villager.rpc("repair_building_real")
			if err:
				P.gm.logger.log_rpc_error("repair_building_real", err)
				return
		"merge":
			var target_tile_poss := get_mergable_units().map(func(x: Unit): return x.P.tile_pos)
			P.gm.tilemap_highlighter.turn_on_highlight(target_tile_poss, ENUMS.HIGHLIGHT_COLOR.YELLOW)
			P.gm.state = ENUMS.GAME_STATE.SELECTING_UNIT_TO_MERGE
		"heal":
			var target_tile_poss := monk.get_healable_combatants().map(func(x: Combatant): return x.tile_pos)
			P.gm.tilemap_highlighter.turn_on_highlight(target_tile_poss, ENUMS.HIGHLIGHT_COLOR.YELLOW)
			P.gm.state = ENUMS.GAME_STATE.SELECTING_UNIT_TO_HEAL
		"convert":
			var target_tile_poss := monk.get_convertible_combatants().map(func(x: Combatant): return x.tile_pos)
			P.gm.tilemap_highlighter.turn_on_highlight(target_tile_poss, ENUMS.HIGHLIGHT_COLOR.YELLOW)
			P.gm.state = ENUMS.GAME_STATE.SELECTING_UNIT_TO_CONVERT
		"capture":
			var err = monk.rpc("capture_relic")
			if err:
				P.gm.logger.log_rpc_error("capture_relic", err)
				return
		"donate":
			var err = monk.rpc("donate_relic")
			if err:
				P.gm.logger.log_rpc_error("donate_relic", err)
				return
		"powers":
			var power_enums = hero.get_powers_for_hero()
			var usable_powers = hero.usable_powers()
			var power_strs = power_enums.map(func(x): return Utils.enum_to_str(ENUMS.POWER, x).to_lower())
			var bool_unusable_powers := HashSet.neww(power_enums)
			HashSet.remove_all(bool_unusable_powers, usable_powers)
			P.create_popup_menu(power_strs, hero.use_hero_power, false, bool_unusable_powers.values())
		_:
			P.gm.logger.log_error("perform_selected_action_string", "Unimplemented unit action: " + action)
			assert(false)

# If the unit has moved off their starting position, but has not confirmed
# Their end position.
var is_moving: bool
@rpc("any_peer", "call_local")
func done_real() -> void:
	P.gm.logger.log_rpc("done_real", {}, self)
	# Without the below statement, dead units were clearing out fog of war
	# This manifested as units keeping their vision zone even after they were dead in game.
	if P.health <= 0: return
	is_moving = false
	has_moved_this_turn = true
	if P.gm.is_fog_of_war_enabled:
		# Pull back in the fog of war, from initial position
		var final_tile_pos = P.tile_pos
		P.tile_pos = prev_tile_pos
		P.pull_in_fog_of_war_in_LOS()
		# Dispel fog of war from final position
		P.tile_pos = final_tile_pos
		P.clear_fog_of_war_in_LOS()
	# Reveal all blackmap tiles along the path of movement
	if P.gm.is_black_map_enabled:
		var end_tile = P.tile
		P.tile_pos = prev_tile_pos
		var path = MapTools.get_path_to_tile(P, ENUMS.BFS_COMBATANT_PROPERTY.SPEED, end_tile, P.gm.map_size)
		assert(path != null and len(path) != 0)
		# Go the the start tile again and trace along the path and clear up any black map tiles
		for tile in path:
			tile = tile as Tile
			P.tile_pos = tile.tile_pos
			P.clear_blackmap_by_looking_around()
		assert(P.tile == end_tile)
	# Resources that can be harvested are goats, coins or ruins
	var resource_on_new_tile = AUTO.vec_2_resource.get(P.tile_pos, null)
	if resource_on_new_tile != null:
		resource_on_new_tile.harvest(self)
	

func get_actions() -> Array[String]:
	var actions: Array[String] = []
	if ENUMS.ABILITY.BUILD in P.abilities:
		if villager.get_possible_buildables():
			actions.append("build")
		var building: Building = AUTO.vec_2_building.get(P.tile_pos, null)
		# If you're on a building, we assume that you own it
		if building != null:
			var cost_str = GameUtils.format_cost(building.demolish_self(true))
			actions.append("demolish" + " (gain " + cost_str + ")")
			if building.is_being_built:
				actions.append("finish " + cost_str)
			elif building.P.health < ConstData.MAX_HEALTH:
				actions.append("repair " + cost_str)
	if get_attackable_combatants():
		actions.append("attack")
	if get_mergable_units():
		actions.append("merge")
	if Monk.is_monk(P.combatant_enum):
		if monk.get_convertible_combatants():
			actions.append("convert (%d%%)" % [monk.get_convert_percent()])
		if monk.get_healable_combatants():
			actions.append("heal (+%dHP)" % [monk.get_heal_amount()])
		if monk.can_capture_relic():
			actions.append("capture relic")
		if monk.can_donate_relic():
			actions.append("donate relic")
	if Hero.is_hero(P.combatant_enum):
		actions.append("powers")
	actions.append("done")
	return actions

func get_effective_attack_range() -> int:
	if attack_range == 1:
		return attack_range
	return attack_range + P.tile.range_boost

# Returns an array of units that you can merge into.
func get_mergable_units() -> Array[Unit]:
	if P.health == 100: return []
	var retval: Array[Unit]
	for unit: Unit in MapTools.get_adjacent_units(P.tile_pos, P.gm.map_size):
		if unit.P.player.team_enum != P.player.team_enum: continue
		if unit.P.combatant_enum != P.combatant_enum: continue
		if unit.P.health == 100: continue
		retval.append(unit)
	return retval

func merge_unit(tile_pos: Vector2i):
	var mergable_units := get_mergable_units()
	P.gm.tilemap_highlighter.turn_off_highlight(mergable_units.map(func(x: Unit): return x.P.tile_pos))
	if tile_pos in AUTO.vec_2_unit:
		var target_unit = AUTO.vec_2_unit[tile_pos]
		if target_unit in mergable_units:
			target_unit.rpc("merge_unit_real", P.health, P.battles_entered, P.tile_pos)
			P.gm.state = ENUMS.GAME_STATE.UNSET
			P.gm.selected_combatant = null
			return
	P.create_popup_menu(get_actions(), perform_selected_action)
	P.gm.state = ENUMS.GAME_STATE.SELECTING_ACTION

func get_attackable_combatants(being_attacked = false) -> Array:
	# You can't attack if you have move and attack, and you've moved this turn.
	if not being_attacked and (ENUMS.ABILITY.NO_MOVE_AND_ATTACK in P.abilities) and P.tile_pos != prev_tile_pos:
		return []
	
	var tiles_in_range = MapTools.generate_tile_poss_in_range(P.tile_pos, get_effective_attack_range(), P.gm.map_size)
	# You can't attack someone on the very tile that you're on.
	tiles_in_range.erase(P.tile_pos)
	
	# If you have a min range of 2, you can't attack directly adjacent tiles.
	if ENUMS.ABILITY.MIN_RANGE_2 in P.abilities:
		tiles_in_range = tiles_in_range.filter(func(x): return Utils.manhattan_distance(P.tile_pos, x) >= 2)
	
	# Filter down to tiles with a unit or building on it
	var tiles = tiles_in_range.filter(func(x): return len(AUTO.get_occupied_combatant(x)) > 0)
	# units take precedence over buildings when attacking a tile
	# This is guaranteed by the "get_occupied_combatant" function
	var combatants = tiles.map(func(x): return AUTO.get_occupied_combatant(x)[-1])
	# Filter down to enemy combatants
	combatants = combatants.filter(func(x: Combatant): return x.player.team_enum != P.player.team_enum)
	
	# Cavalry cannot attack units on swamp tiles
	# Battering rams can only attack buildings, scorpions can only attack units
	# Seems like siege can attack buildings on mountains, even though they
	# cannot traverse mountains unless there is a road these
	if P.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
		combatants = combatants.filter(func(x: Combatant): return x.tile.tile_type!=ENUMS.TILE_TYPE.SWAMP)
	
	if ENUMS.ABILITY.BUILDINGS_ONLY in P.abilities:
		combatants = combatants.filter(func(x: Combatant): return x.is_building())
	
	if ENUMS.ABILITY.UNITS_ONLY in P.abilities:
		combatants = combatants.filter(func(x: Combatant): return x.is_unit())
	
	# Filter down to the units that you can directly see.
	combatants = combatants.filter(func(x: Combatant): return x.is_visible_to_player(P.player))
	
	return combatants

func move_to(new_tile_pos: Vector2i) -> void:
	var err = rpc("move_to_real", new_tile_pos)
	if err:
		P.gm.logger.log_rpc_error("move_to_real", err)

static func tile_pos_to_pixel_pos(tile_pos: Vector2i) -> Vector2:
	return tile_pos*ConstData.TILE_SIZE + ConstData.UNIT_PIXEL_OFFSET

signal finished_moving

# This function should only be called for real movement.
# Not arbitarily placing a unit on a tile.
# Because a movement animation will be played from the previous position to the new position.
@rpc("any_peer", "call_local")
func move_to_real(new_tile_pos: Vector2i) -> void:
	# Logging
	var args := {"new_tile_pos": var_to_str(new_tile_pos)}
	P.gm.logger.log_rpc("move_to_real", args, self)
	
	# Update of mutable game data
	prev_tile_pos = P.tile_pos
	position = Unit.tile_pos_to_pixel_pos(new_tile_pos)
	if P.tile_pos in AUTO.vec_2_unit:
		var unit_at_src_tile: Unit = AUTO.vec_2_unit[P.tile_pos]
		# Remove yourself from the contained nodes of the transport boat, if you are getting off
		if unit_at_src_tile != self:
			if ExperimentFlags.NAVAL_UNITS:
				assert(unit_at_src_tile.P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT)
				if P.name in unit_at_src_tile.contained_combatant_node_names:
					unit_at_src_tile.contained_combatant_node_names.erase(P.name)
				else:
					P.gm.logger.log_error("move_to_real", "Unit name not in the node_names of the transport boat: " + str(unit_at_src_tile.contained_combatant_node_names) + " " + str(P.to_json()))
			else:
				P.gm.logger.log_error("move_to_real", "A different unit than the selected unit was found at the src tile " + str(unit_at_src_tile.to_json()))
				assert(false)
		else:
			AUTO.vec_2_unit.erase(P.tile_pos)
	else:
		P.gm.logger.log_error("move_to_real", "Could not find key in dict: " + str(P.tile_pos))
	P.tile_pos = new_tile_pos
	# Move along the units inside the transport ship
	if P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
		if ExperimentFlags.NAVAL_UNITS:
			for contained_node_name in contained_combatant_node_names:
				AUTO.node_name_to_combatant[contained_node_name].tile_pos = new_tile_pos
		else:
			P.gm.logger.log_error("move_to_real", "Found a naval unit with the naval experiment turned on: " + str(P.to_json()))
			assert(false)
	# If you're moving onto a transport ship, then add yourself to that ship
	if P.tile_pos in AUTO.vec_2_unit:
		var unit_at_dest: Unit = AUTO.vec_2_unit[P.tile_pos]
		if ExperimentFlags.NAVAL_UNITS:
			if unit_at_dest.P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
				unit_at_dest.contained_combatant_node_names.append(P.name)
				P.visible = false
			else:
				P.gm.logger.log_error("move_to_real", "Found a non transport unit already at the destination: " + str(unit_at_dest.P.to_json()))
				assert(false)
		else:
				P.gm.logger.log_error("move_to_real", "Found a unit already at the destination: " + str(unit_at_dest.P.to_json()))
				assert(false)
	# Otherwise overwrite AUTO.vec_2_unit
	else:
		AUTO.vec_2_unit[P.tile_pos] = self
		P.visible = P.is_visible_to_player(P.gm.me_player)

func get_match_up_str() -> String:
	var retval = ""
	for c_type in ENUMS.COMBATANT_TYPE.values():
		var mod = P.get_type_matchup_mod(c_type, {})
		if mod != 0.0:
			retval += "Bonus vs %s: %+d%%\n" % [Utils.enum_to_str(ENUMS.COMBATANT_TYPE,c_type).capitalize(), mod*100]
	return retval

const POPUP_GOOD_SPRITE_SCALE = Vector2(0.188,0.188)
const POPUP_BAD_SPRITE_SCALE = Vector2(0.1,0.1)
const POPUP_ABILITY_OVERRIDE_FONT_COLOR = Color(0.3, 0.3, 0.3, 1.0)
const POPUP_ABILITY_OVERRIDE_FONT_SIZE = 24
@rpc("any_peer", "call_local")
func show_info_in_corner_real():
	P.gm.hide_corner_pop_ups()
	P.gm.get_node("%Corner_Pop_Up").visible = true
	P.gm.get_node("%Unit_Info").visible = true
	
	var gm : GameManager = P.gm as GameManager
	var u_name : String = Utils.enum_to_str(ENUMS.COMBATANT_NAME,P.combatant_enum)
	gm.get_node("%Unit_Name").text = u_name.capitalize().to_upper()
	
	var unit_data : UnitData = ConstData.UNIT_NAME_TO_DATA[P.combatant_enum]
	
	var ages : AgeViewer = gm.get_node("%Unit_Age_Viewer") as AgeViewer
	ages.set_age(P.player.age)
	
	gm.get_node("%Unit_Texture").texture = sprite.texture
	gm.get_node("%Unit_Health").text = str(P.health)
	gm.get_node("%Unit_Speed").text = GameUtils.format_bonus(_speed, get_effective_speed()-_speed)
	gm.get_node("%Unit_Attack").text = GameUtils.format_bonus(P.attack_stat, P.get_effective_attack_stat(null)-P.attack_stat)
	gm.get_node("%Unit_Defense").text = GameUtils.format_bonus(P.defense_stat, P.get_effective_defense_stat(null)-P.defense_stat)
	gm.get_node("%Unit_Sight").text = GameUtils.format_bonus(P._sight, P.get_effective_sight()-P._sight)
	gm.get_node("%Unit_Range").text = GameUtils.format_bonus(attack_range, get_effective_attack_range()-attack_range)
	gm.get_node("%Unit_Matchups").text = get_match_up_str()
	gm.get_node("%Unit_Type").text = Utils.enum_to_str(ENUMS.COMBATANT_TYPE, unit_data.combatant_type).capitalize()
	
	for child in gm.get_node("%Unit_Abilities").get_children():
		child.free()
	
	gm.get_node("%Hero_Info_Panel").visible = false
	gm.get_node("%Ability_Info_Control").visible = false
	for ability in P.abilities:
		# Buttons for the hero powers are handled seperately
		if ability == ENUMS.ABILITY.HERO_POWERS:
			continue
		
		var button := Button.new()
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.text = Utils.enum_to_str(ENUMS.ABILITY, ability).capitalize()
		
		var control_node : Control = gm.get_node("%Ability_Info_Control") as Control
		var power_desc : String = ConstData.ABILITY_ENUM_TO_DESCRIPTION[ability]
		button.pressed.connect(func():
			var same_button : bool = gm.get_node("%Ability_Info_Text").text == power_desc
			control_node.visible = not control_node.visible or not same_button
			
			gm.get_node("%Ability_Info_Text").text = ConstData.ABILITY_ENUM_TO_DESCRIPTION[ability]
			gm.get_node("%Ability_Info_Name").text = Utils.enum_to_str(ENUMS.ABILITY,ability).capitalize())
		
		gm.get_node("%Unit_Abilities").add_child(button)
		button.add_theme_font_size_override("font_size", POPUP_ABILITY_OVERRIDE_FONT_SIZE)
		button.add_theme_color_override("font_color", \
			POPUP_ABILITY_OVERRIDE_FONT_COLOR)
	
	if Hero.is_hero(P.combatant_enum):
		var powers := hero.get_powers_for_hero()
		for power in powers:
			var button := Button.new()
			button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			button.text = Utils.enum_to_str(ENUMS.POWER, power).capitalize()
			var power_desc : String = Hero.get_power_description(power)
			
			var control_node : Control = gm.get_node("%Ability_Info_Control") as Control
			button.pressed.connect(func():
				var same_button : bool = gm.get_node("%Ability_Info_Text").text == power_desc
				control_node.visible = not control_node.visible or not same_button
				
				gm.get_node("%Ability_Info_Text").text = power_desc
				gm.get_node("%Ability_Info_Name").text = Utils.enum_to_str(ENUMS.POWER, power).capitalize())
			
			gm.get_node("%Unit_Abilities").add_child(button)
			
			var condition : String = Hero.get_power_condition(power)
			var show_condition : bool = not condition.is_empty() and not condition == "None."
			button.pressed.connect(func():
				gm.get_node("%Hero_Info_Panel").visible = show_condition
				gm.get_node("%Hero_Info_Condition").text = condition)
			
			button.add_theme_font_size_override("font_size", POPUP_ABILITY_OVERRIDE_FONT_SIZE)
			button.add_theme_color_override("font_color", \
				POPUP_ABILITY_OVERRIDE_FONT_COLOR)
	
	var ribbon_container = P.gm.get_node("%Ribbons") as HBoxContainer
	var ribbons = P.get_ribbons()
	
	for i in range(ribbon_container.get_child_count()):
		var child = ribbon_container.get_child(i) as Control
		child.visible = false
		
	for i in range(ribbons):
		var child = ribbon_container.get_child(i) as Control
		child.visible = true
	
	gm.get_node("%Unit_Battles").text = str(P.battles_entered)

func _to_string():
	var str_attack_range = "Base=%s,Total=%s"%[attack_range, get_effective_attack_range()]
	return str(P)+("\nAttack Range: %s\nSpeed: %d\nBattles Entered: %d"%\
				[str_attack_range, get_effective_speed(), P.battles_entered])

func is_on_transport_boat() -> bool:
	if not ExperimentFlags.NAVAL_UNITS:
		P.gm.logger.log_error("is_on_transport_boat", "function was called without naval unit experiment flag being on: " + str(P.to_json()))
		assert(false)
	if P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
		return false
	if P.tile_pos in AUTO.vec_2_unit:
		var unit: Unit = AUTO.vec_2_unit[P.tile_pos]
		if unit.P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:
			return true
	return false

# Does not do validation on if it should be allowed to move
func get_reachable_tiles() -> Array[Tile]:
	return MapTools.get_reachable_tiles(self.P, ENUMS.BFS_COMBATANT_PROPERTY.SPEED, P.gm.map_size)

@rpc("any_peer", "call_local")
func merge_unit_real(heal_amount: int, battle_experience_gained: int, incoming_unit_pos: Vector2i) -> void:
	var args := {"heal_amount": heal_amount, "battle_experience_gained": battle_experience_gained, "incoming_unit_pos": incoming_unit_pos}
	P.gm.logger.log_rpc("merge_unit_real", args, self)
	P.health += heal_amount
	P.battles_entered += battle_experience_gained
	var incoming_unit: Unit = AUTO.vec_2_unit[incoming_unit_pos]
	incoming_unit.P.die(false)
	done_real()

@rpc("any_peer", "call_local")
func monk_heal_real(heal_amount: int) -> void:
	var args := {"heal_amount": heal_amount}
	P.gm.logger.log_rpc("monk_heal_real", args, self)
	P.health += heal_amount

@rpc("any_peer", "call_local")
func monk_convert_real() -> void:
	P.gm.logger.log_rpc("monk_convert_real", {}, self)
	
	if (P.combatant_enum == ENUMS.COMBATANT_NAME.TRANSPORT_BOAT):
		P.gm.logger.log_rpc_error("monk_convert_real", ERR_BUG)
		assert(false)
	
	var new_unit := Unit.create_unit(P.combatant_enum, P.tile_pos, P.gm, 
		P.player, false, false, true, P.health, P.food, P.gold, false, [], "")
	AUTO.vec_2_unit[P.tile_pos] = new_unit
	P.gm.get_node("Combatants").add_child(new_unit)
	new_unit.has_moved_this_turn = true
	new_unit.P.battles_entered = P.battles_entered
	done_real()
	visible = false
	queue_free()
