extends Node2D
class_name GResource

var resource_enum: ENUMS.RESOURCE
var tile_pos: Vector2i
var sprite : Sprite2D
var gm: GameManager
var is_dead: bool
# Key is player_name, value is boolean
# True if a player has seen this resource after death
var seen_after_death: Dictionary

const SPRITE_OFFSET : Vector2 = Vector2(-ConstData.TILE_SIZE, -ConstData.TILE_SIZE)
func init(_resource_enum: ENUMS.RESOURCE, _tile_pos: Vector2i, _is_dead: bool,
				_seen_after_death: Dictionary, _gm: GameManager):
	resource_enum = _resource_enum
	tile_pos = _tile_pos
	is_dead = _is_dead
	seen_after_death = _seen_after_death
	position = tile_pos*ConstData.TILE_SIZE + ConstData.RESOURCE_PIXEL_OFFSET
	gm = _gm
	sprite = get_node("Game_Sprite")
	sprite.offset = SPRITE_OFFSET
	
	AUTO.vec_2_resource[_tile_pos] = self
	update_label()
	
	AUTO.resource_counter += 1
	set_name("Resource%d"%[AUTO.resource_counter])
	
	var texture_name = Utils.enum_to_str(ENUMS.RESOURCE,_resource_enum).capitalize()
	sprite.texture = load("res://Assets/Resources/Resource_" + texture_name + ".png")
	
	return self

func is_visible_to_player(player: Player) -> bool:
	var tile: Tile = AUTO.vec_2_tile[tile_pos]
	var is_black := false
	if gm.is_black_map_enabled:
		is_black = not tile.get_blackmap_revealed_dict(player.get_unique_string())
	var is_fogged := false
	if gm.is_fog_of_war_enabled:
		is_fogged = tile.get_LOS_count(player.get_unique_string()) == 0
	var seen_after_ded := false
	if is_dead:
		seen_after_ded = seen_after_death.get(player.player_name, false)
	var behind_building := (tile_pos in AUTO.vec_2_building) as bool
	if is_black:
		return false
	if seen_after_ded:
		return false
	if is_fogged:
		# Resources should always be visible through fog.
		# With the exception of death.
		return true
	else:
		# Resources not behind fog or blackmap are only invisible when
		# obscured by a building.
		return not behind_building

func refresh_dead() -> void:
	var tile: Tile = AUTO.vec_2_tile[tile_pos]
	for player : Player in gm.players:
		if tile.get_LOS_count(player.get_unique_string()) > 0:
			seen_after_death[player.player_name] = true
	
	# Disconnect once all players have seen the dead resource
	if seen_after_death.values().all(func(x: bool): return x):
		tile.LOS_count_changed.disconnect(refresh_dead)

func die():
	var tile: Tile = AUTO.vec_2_tile[tile_pos]
	for player : Player in gm.players:
		if player.player_name == ENUMS.PLAYER_NAME.UNSET:
			continue
		
		if player.can_see_directly(tile):
			seen_after_death[player.player_name] = true
			if gm.me_player == player: visible = false
		else:
			seen_after_death[player.player_name] = false
			tile.LOS_count_changed.connect(refresh_dead)
	is_dead = true

static func create_resource(_resource_enum: ENUMS.RESOURCE, _tile_pos: Vector2i,
	_is_dead: bool, _seen_after_death: Dictionary, _gm: GameManager) -> GResource:
	var RESOURCE_NODE : GResource = ScenePreloader.RESOURCE_SCENE.instantiate() as GResource
	return RESOURCE_NODE.init(_resource_enum, _tile_pos, _is_dead,
		_seen_after_death, _gm)

func update_label() -> void:
	$Label.text = Utils.enum_to_str(ENUMS.RESOURCE,resource_enum)

func roll_random_ruin_effect(c: Combatant) -> void:
	var effects := ENUMS.RANDOM_RUIN_EFFECT.values()
	effects.erase(ENUMS.RANDOM_RUIN_EFFECT.UNSET)
	gm.logger.log_info("Using RNG to determine random ruin effect.")
	match RANDOM.select_random(effects):
		ENUMS.RANDOM_RUIN_EFFECT.GOAT:
			c.player.food += ConstData.FOOD_FROM_GOAT
			c.gm.update_label()
			c.gm._root.create_notification_real("%s has gained %d food." % \
				[Utils.enum_to_str(ENUMS.PLAYER_NAME,c.player.player_name), 
				ConstData.FOOD_FROM_GOAT])
		ENUMS.RANDOM_RUIN_EFFECT.COINS:
			c.player.gold += ConstData.GOLD_FROM_COINS
			c.gm.update_label()
			c.gm._root.create_notification_real("%s has gained %d gold." % \
				[Utils.enum_to_str(ENUMS.PLAYER_NAME,c.player.player_name), 
				ConstData.FOOD_FROM_GOAT])
		ENUMS.RANDOM_RUIN_EFFECT.DEATH:
			c.gm._root.create_notification_real("%s belonging to %s was ambushed and lost 50 health." % \
				[Utils.enum_to_str(ENUMS.COMBATANT_NAME,c.combatant_enum), 
				Utils.enum_to_str(ENUMS.PLAYER_NAME,c.player.player_name)])
			c.lose_health_or_die(50)
		ENUMS.RANDOM_RUIN_EFFECT.TECH:
			var tech = TechTree.research_random_tech(c.player)
			if tech == ENUMS.TECH.UNSET:
				gm.logger.log_error("roll_random_ruin_effect", "WARNING: Could not find a tech to research")
				c.gm._root.create_notification_real("%s gained nothing from the ruin." % \
					Utils.enum_to_str(ENUMS.PLAYER_NAME,c.player.player_name))
				return
			c.gm.perform_research(tech, true)
		ENUMS.RANDOM_RUIN_EFFECT.UNIT:
			var new_pos = MapTools.find_closest_landable_tile(
				c.tile_pos, ENUMS.COMBATANT_TYPE.INFANTRY, c.player, c.tile_pos)
			if new_pos == -Vector2i.ONE:
				gm.logger.log_error("roll_random_ruin_effect", "WARNING: Could not find a position to place the unit. Rerolling the random effect.")
				c.gm._root.create_notification_real("Nothing was gained from the ruin.")
				return
			var new_unit = Unit.create_unit(ConstData.AGE_TO_STARTING_UNIT[c.player.age],
							new_pos, c.gm, 
							c.player, false, false, true, ConstData.BORN_HEALTH, 0, false, false, [], "")
			c.gm.get_node("Combatants").add_child(new_unit)
			c.gm._root.create_notification_real("%s got a new %s." % \
				[Utils.enum_to_str(ENUMS.PLAYER_NAME,c.player.player_name), 
				Utils.enum_to_str(ENUMS.COMBATANT_NAME,new_unit.P.combatant_enum)])
		_:
			gm.logger.log_error("roll_random_ruin_effect", "Unimplemented ruin effect")
			@warning_ignore("assert_always_false")
			assert(false)

func harvest(unit: Unit) -> void:
	if is_dead: return
	var c: Combatant = unit.P
	match resource_enum:
		ENUMS.RESOURCE.GOAT:
			c.player.food += ConstData.FOOD_FROM_GOAT
			c.gm.update_label()
			die()
		ENUMS.RESOURCE.COINS:
			c.player.gold += ConstData.GOLD_FROM_COINS
			c.gm.update_label()
			die()
		ENUMS.RESOURCE.RUINS:
			roll_random_ruin_effect(c)
			die()
		_:
			pass

func to_json() -> Dictionary:
	var _seen_after_death := seen_after_death.keys().map(func(x): return Utils.enum_to_str(ENUMS.PLAYER_NAME, x))
	_seen_after_death.sort()
	return {"name": Utils.enum_to_str(ENUMS.RESOURCE, resource_enum),
			"tile_pos": var_to_str(tile_pos),
			"is_dead": is_dead,
			"seen_after_death": _seen_after_death}

static func from_json(json: Dictionary, _gm: GameManager) -> GResource:
	var r_enum = Utils.str_to_enum(ENUMS.RESOURCE, json["name"])
	var _tile_pos: Vector2i = str_to_var(json["tile_pos"])
	var _is_dead: bool = json["is_dead"]
	var _seen_after_death = HashSet.neww(json["seen_after_death"].map(func(x): return Utils.str_to_enum(ENUMS.PLAYER_NAME, x)))
	return GResource.create_resource(r_enum, _tile_pos, _is_dead, _seen_after_death, _gm)
