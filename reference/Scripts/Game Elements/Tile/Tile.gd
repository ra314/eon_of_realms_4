extends Area2D
class_name Tile

var tile_type: ENUMS.TILE_TYPE:
	get:
		return tile_type
	set(value):
		tile_type = value
		var data: TileDatta = ConstData.TILE_TYPE_TO_DATA[tile_type]
		# Initialising variables
		speed_cost = data.speed_cost
		sight_cost = data.sight_cost
		defense_boost = data.defense_boost
		range_boost = data.range_boost
		sight_boost = data.sight_boost
		terrain_id = data.terrain_id
		buildings_allowed = data.buildings_allowed
		specials = data.specials

var buildings_allowed:
	get:
		if tile_pos in AUTO.vec_2_resource:
			var resource: GResource = AUTO.vec_2_resource[tile_pos]
			if resource.resource_enum == ENUMS.RESOURCE.GOLD:
				return "Mine"
			elif resource.resource_enum == ENUMS.RESOURCE.FOOD:
				return "Mill"
		return buildings_allowed
	set(value):
		buildings_allowed = value

var tile_pos: Vector2i
var speed_cost: int = 0
var sight_cost: int = 0
# Eg: 1.2 for a 20
var defense_boost: float = 0.0
var range_boost: int = 0
var sight_boost: int = 0
var terrain_id: int = 0
var specials: String
var gm: GameManager
# By default objects and dictionaries are compared by reference
# Key is player, value is dict (but basically a hashset).
# The contents of the hashset are the combatants that can see the tile.
# So for each player, it's the number of eyes they have on this tile
# If a player has 3 units that can see this tile, the int will be 3
# This is updated as the units move. The tile becomes invisible when the count
# hits 0.
signal LOS_count_changed
var LOS_count: Dictionary
func get_LOS_count(key: String) -> int:
	return len(LOS_count.get(key, {}))
func update_LOS_count(player_key: String, combatant_key: String, increase: bool) -> void:
	if not player_key in LOS_count:
		LOS_count[player_key] = {}
	if increase:
		LOS_count[player_key][combatant_key] = true
	else:
		if combatant_key in LOS_count[player_key]:
			LOS_count[player_key].erase(combatant_key)
	emit_signal("LOS_count_changed")
	if player_key == Utils.enum_to_str(ENUMS.PLAYER_NAME, gm.me_player.player_name): 
		var count = get_LOS_count(player_key)
		is_fogged = (count==0)
	update_visibility_of_entities_on_tile()

signal blackmap_revealed
var blackmap_revealed_dict: Dictionary
func get_blackmap_revealed_dict(key: String) -> bool:
	return blackmap_revealed_dict.get(key, false)
func update_blackmap_revealed_dict(key: String, game_init: bool) -> void:
	blackmap_revealed_dict[key] = true
	if game_init:
		return
	emit_signal("blackmap_revealed")
	if key == Utils.enum_to_str(ENUMS.PLAYER_NAME, gm.me_player.player_name): 
		is_black = false
	update_visibility_of_entities_on_tile()

func init(_tile_type: ENUMS.TILE_TYPE, _tile_pos: Vector2i, _gm: GameManager) -> Tile:
	tile_type = _tile_type
	tile_pos = _tile_pos
	gm = _gm
	position = tile_pos*ConstData.TILE_SIZE
	
	# Index update
	AUTO.vec_2_tile[tile_pos] = self
	
	AUTO.tile_counter += 1
	set_name("Tile%d"%[AUTO.tile_counter])
	
	return self

static func create_tile(tile_name: ENUMS.TILE_TYPE, _tile_pos: Vector2i, _gm) -> Tile:
	var TILE_NODE : Tile = ScenePreloader.TILE_SCENE.instantiate() as Tile
	return TILE_NODE.init(tile_name, _tile_pos, _gm)

const SPAWN_POINT : PackedScene = preload("res://Scenes/Game UI/UI_Spawn_Point.tscn")
static func create_map(map_JSON: Dictionary, _gm: GameManager, spawn_resources: bool, 
	consumable_resources_enabled: bool) -> Dictionary:
	var map_size = map_JSON["map_size"]
	var result = {"tiles":[], "resources":[], "map_size": map_size}
	
	# Debug labels for procedural generation.
	var noise_debug = Node2D.new()
	for x in range(result["map_size"].x):
		for y in range(result["map_size"].y):
			if map_JSON["game_map"][y][x] is String:
				map_JSON["game_map"][y][x] = Utils.str_to_enum(ENUMS.TILE_TYPE, \
					map_JSON["game_map"][y][x])
			result["tiles"].append(Tile.create_tile(map_JSON["game_map"][y][x],
							Vector2i(x,y), _gm))
			if "alt_map" in map_JSON:
				var l := Label.new()
				l.text = str(map_JSON["alt_map"][y][x])
				l.z_index = 1
				l.scale = Vector2(5,5)
				l.position = Vector2(x*128, y*128)
				noise_debug.add_child(l)
	_gm.add_child(noise_debug)
	noise_debug.visible = false
	
	if spawn_resources:
		for pos in map_JSON["resources"]:
			if not consumable_resources_enabled:
				if map_JSON["resources"][pos] in ConstData.CONSUMABLE_RESOURCE_ENUMS:
					continue
			if map_JSON["resources"][pos] is String:
				map_JSON["resources"][pos] = Utils.str_to_enum(ENUMS.RESOURCE, map_JSON["resources"][pos])
			var resource = GResource.create_resource(map_JSON["resources"][pos], pos, false, {}, _gm)
			result["resources"].append(resource)
	
	var tiles: Array[Tile] = []
	for tile in result["tiles"]: tiles.append(tile)
	update_tilemap(tiles, _gm.game_tilemap)
	
	# Spawn position previews.
	var pos_to_unit_map = {}
	var spawn_player_name := 1
	_gm.spawn_count = len(map_JSON["spawn_positions"])
	Utils.free_and_remove_children(_gm.get_node("%Spawns"))
	for player_pos_to_unit_map in map_JSON["spawn_positions"]:
		pos_to_unit_map.merge(player_pos_to_unit_map)
		for spawn_pos : Vector2i in player_pos_to_unit_map:
			var unit := player_pos_to_unit_map[spawn_pos] as ENUMS.COMBATANT_NAME
			# Assign a spawn point on the map to the position of the villager.
			# I would do a TC check but this seemed the best since you'd care more
			# about where Villagers are than any other unit.
			if unit == ENUMS.COMBATANT_NAME.VILLAGER:
				var spawn_point := SPAWN_POINT.instantiate() as SpawnPoint
				spawn_point.player_name = spawn_player_name as ENUMS.PLAYER_NAME
				_gm.get_node("%Spawns").add_child(spawn_point)
				spawn_point.global_position = ConstData.TILE_SIZE * Vector2(spawn_pos)
		
		spawn_player_name += 1
	
	# Debug print of the map
	var resource_str: String = ""
	for x in range(result["map_size"].x):
		for y in range(result["map_size"].y):
			var prefix = "."
			if Vector2i(y, x) in map_JSON["resources"]:
				var resource_enum = map_JSON["resources"][Vector2i(y, x)]
				var resource_name = Utils.enum_to_str(ENUMS.RESOURCE,resource_enum)
				prefix = resource_name[0]
			if Vector2i(y, x) in pos_to_unit_map:
				var unit_enum = pos_to_unit_map[Vector2i(y, x)]
				var unit_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME,unit_enum)
				prefix = unit_name[0]
			resource_str += prefix
		resource_str += "\n"
	print(resource_str)
	return result

static func update_tilemap(tiles: Array[Tile], tilemap: TileMap) -> void:
	COMPUTE_POOL.funcs["update_tilemap"] = []
	var tile_poss_by_terrain_id := {}
	for tile in tiles:
		if not (tile.terrain_id in tile_poss_by_terrain_id):
			tile_poss_by_terrain_id[tile.terrain_id] = []
		tile_poss_by_terrain_id[tile.terrain_id].append(tile.tile_pos)
	
	for kv in Utils.dict_items(tile_poss_by_terrain_id):
		var k = kv[0]
		var v = kv[1]
		var f = tilemap.set_cells_terrain_connect.bind(0, v, 0, k, false)
		COMPUTE_POOL.funcs["update_tilemap"].append(f)

signal pressed
# Actions on clicking tile
func _input_event(_viewport, event, _shape_idx) -> void:
	if gm.purpose != ENUMS.GAME_MANAGER_PURPOSE.STANDARD and \
		gm.purpose != ENUMS.GAME_MANAGER_PURPOSE.MAP_EDITOR:
		return
	
	if not event.is_pressed():
		return
	if event.button_index == MOUSE_BUTTON_WHEEL_UP:
		return
	if event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
		return
	if event.button_index == MOUSE_BUTTON_MIDDLE:
		return
	press_self()

func press_self() -> void:
	# If the camera is synced and it's not your turn you shouldn't be allowed to click
	# on stuff. Since this prevents you from seeing what the other player is doing.
	if gm.camera_sync and not gm.is_current_player(): return
	if not gm.input_allowed: return
	gm.input_allowed = false
	gm.pop_up_handler.pressed(ENUMS.POP_UP.NONE, [])
	match gm.state:
		ENUMS.GAME_STATE.CHANGE_TILE:
			tile_type = gm.editor_tile_type
			Tile.update_tilemap([self], gm.game_tilemap)
			return
		ENUMS.GAME_STATE.CHANGE_RESOURCE:
			if tile_pos in AUTO.vec_2_resource:
				var resource: GResource = AUTO.vec_2_resource[tile_pos]
				resource.free()
				AUTO.vec_2_resource.erase(tile_pos)
			var new_resource = GResource.create_resource(gm.editor_resource, tile_pos, false, {}, gm)
			gm.get_node("Resources").add_child(new_resource)
			return
		ENUMS.GAME_STATE.CHANGE_UNIT:
			if tile_pos in AUTO.vec_2_unit:
				var unit: Unit = AUTO.vec_2_unit[tile_pos]
				unit.P.free()
				unit.free()
				AUTO.vec_2_unit.erase(tile_pos)
			var new_unit = Unit.create_unit(gm.editor_unit, tile_pos, gm, gm.player_enum_to_player[gm.editor_player], false, false, false \
				, ConstData.MAX_HEALTH, 0, false, false, [], "")
			gm.get_node("Combatants").add_child(new_unit)
			return
	
	gm.get_node("%Daily_Banner").visible = false
	if gm.state == ENUMS.GAME_STATE.SELECTING_CASTLE_LOCATION: return
	# Don't allow player to click on a tile if it is black
	if gm.is_black_map_enabled:
		if not get_blackmap_revealed_dict(gm.me_player.get_unique_string()):
			if gm.state != ENUMS.GAME_STATE.MOVING:
				return
	gm.selected_tile_pos = tile_pos
	# Show info of the clicked item and perform early return
	if not gm.is_current_player():
		# Only show combatant infos if the player can directly see the tile.
		if gm.me_player.can_see_directly(self):
			if tile_pos in AUTO.vec_2_unit:
				var unit: Unit = AUTO.vec_2_unit[tile_pos]
				unit.P.flash_reachable_tiles(ENUMS.BFS_COMBATANT_PROPERTY.SPEED)
				unit.show_info_in_corner_real()
				return
			if tile_pos in AUTO.vec_2_building:
				var building: Building = AUTO.vec_2_building[tile_pos]
				building.show_info_in_corner_real()
				return
		show_info_in_corner_real()
		return
	
	# If a combatant is selected either move or attack
	if gm.selected_combatant:
		match gm.state:
			ENUMS.GAME_STATE.SELECTING_COMBATANT_TO_ATTACK:
				TileClick.attack_selected_combatant(tile_pos, gm)
			ENUMS.GAME_STATE.SELECTING_UNIT_TO_MERGE:
				gm.selected_combatant.C.merge_unit(tile_pos)
			ENUMS.GAME_STATE.SELECTING_UNIT_TO_HEAL:
				gm.selected_combatant.C.monk.heal_selected_unit(tile_pos)
			ENUMS.GAME_STATE.SELECTING_UNIT_TO_CONVERT:
				gm.selected_combatant.C.monk.convert_selected_unit(tile_pos)
			ENUMS.GAME_STATE.MOVING:
				TileClick.move_selected_unit(tile_pos, gm)
			ENUMS.GAME_STATE.UNSET:
				return
	else:
		# 3 scenarios here
		# 1. It's possible to select from multiple combatants, in which case you need a dialog for that.
		#    This could also happen is there's only a unit, but it's a transport ship is carrying units.
		# 2. No combatants are present here that you can do anything with. Show info and flash tiles.
		# 3. A single combatant is present, call select_building() or select_unit() depending on type.
		var combatants: Array[Combatant] = TileClick.combatants_to_pick_from(tile_pos, gm)
		match len(combatants):
			0:
				TileClick.show_combatant_info(tile_pos, gm)
			1:
				var combatant: Combatant = combatants[0]
				if combatant.is_unit():
					TileClick.select_unit(combatant.C, gm)
				else:
					TileClick.select_building(combatant.C, gm)
			_:
				TileClick.pick_between_combatants(combatants, gm)

func _to_string() -> String:
	return Utils.enum_to_str(ENUMS.TILE_TYPE,tile_type) + " at " + str(tile_pos)

const TILEMAP_BLACKMAP_LAYER := 4
const BLACK_MAP_TILE_TERRAIN_SET := 1
const BLACK_MAP_TILE_ID := 0
var is_black := false:
	get:
		return is_black
	set(value):
		is_black = value
		if is_black:
			gm.game_tilemap.set_cells_terrain_connect(TILEMAP_BLACKMAP_LAYER, [tile_pos], BLACK_MAP_TILE_TERRAIN_SET, BLACK_MAP_TILE_ID)
		else:
			gm.game_tilemap.set_cell(TILEMAP_BLACKMAP_LAYER, tile_pos, -1)

const TILEMAP_FOGOFWAR_LAYER := 2
const FOGOFWAR_TERRAIN_SET := 1
const FOGOFWAR_TILE_ID := 5
var is_fogged := false :
	get:
		return is_fogged
	set(value):
		is_fogged = value
		if is_fogged:
			gm.game_tilemap.set_cells_terrain_connect(TILEMAP_FOGOFWAR_LAYER, [tile_pos], FOGOFWAR_TERRAIN_SET, FOGOFWAR_TILE_ID, false)
		else:
			gm.game_tilemap.set_cell(TILEMAP_FOGOFWAR_LAYER, tile_pos, -1)

const TILEMAP_SELECT_LAYER := 5
const SELECT_TILE_TERRAIN_SET := 1
const SELECT_TILE_ID := 2
var is_selected := false :
	get:
		return is_selected
	set(value):
		is_selected = value
		if is_selected:
			gm.game_tilemap.set_cells_terrain_connect(TILEMAP_SELECT_LAYER, [tile_pos], SELECT_TILE_TERRAIN_SET, SELECT_TILE_ID)
		else:
			gm.game_tilemap.set_cell(TILEMAP_SELECT_LAYER, tile_pos, -1)

func update_visibility_of_entities_on_tile() -> void:
	if tile_pos in AUTO.vec_2_resource:
		var resource: GResource = AUTO.vec_2_resource[tile_pos]
		resource.visible = resource.is_visible_to_player(gm.me_player)
	if tile_pos in AUTO.vec_2_building:
		var building: Building = AUTO.vec_2_building[tile_pos]
		building.P.visible = building.P.is_visible_to_player(gm.me_player)
	if tile_pos in AUTO.vec_2_unit:
		var unit: Unit = AUTO.vec_2_unit[tile_pos]
		unit.P.visible = unit.P.is_visible_to_player(gm.me_player)
		# Hide combatants on transport boats
		if unit.is_on_transport_boat():
			unit.P.visible = false

const SPEED_COST_IMPASSABLE = 100
@rpc("any_peer", "call_local")
func show_info_in_corner_real():
	gm.hide_corner_pop_ups()
	gm.get_node("%Corner_Pop_Up").visible = true
	gm.get_node("%Terrain_Info").visible = true
	
	var t_name = Utils.enum_to_str(ENUMS.TILE_TYPE,tile_type)
	gm.get_node("%Tile_Name").text = t_name.capitalize().to_upper()
	gm.get_node("%Tile_Texture").texture = load("res://Assets/UI/Display_Tile_" + Utils.to_upper_snake_case(Utils.enum_to_str(ENUMS.TILE_TYPE,tile_type)) + ".png")
	
	if speed_cost >= SPEED_COST_IMPASSABLE:
		gm.get_node("%Tile_Speed_Cost").text = "-"
	else:
		gm.get_node("%Tile_Speed_Cost").text = str(speed_cost)
	gm.get_node("%Tile_Sight_Cost").text = str(sight_cost)
	gm.get_node("%Tile_Defense_Boost").text = str(int(defense_boost*100))+"%"
	gm.get_node("%Tile_Range_Boost").text = str(range_boost)
	gm.get_node("%Tile_Sight_Boost").text = str(sight_boost)
	gm.get_node("%Tile_Allowed").text = buildings_allowed
	gm.get_node("%Tile_Special").text = specials
