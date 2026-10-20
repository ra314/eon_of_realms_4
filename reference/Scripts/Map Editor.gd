extends Node2D

var map_name_dropdown: OptionButton
var gm: GameManager
var _root: Main
@onready var layer_selector := %LayerSelector
@onready var type_selector := %TypeSelector
@onready var player_selector := %PlayerSelector

func _ready():
	# Mock _root
	_root = Main.new()
	_root.is_online_game = false
	# Add a dropdown for the map name.
	var file_names = DirAccess.open("res://Maps").get_files()
	var map_names = file_names.map(func(x): return x.capitalize().replace(".txt", ""))
	map_name_dropdown = Main.create_option_menu(map_names)
	$Camera2D/Init/HBox2.add_child(map_name_dropdown)
	%Start.button_up.connect(start)
	%ExportButton.button_up.connect(export_map)
	layer_selector.item_selected.connect(change_layer)
	type_selector.item_selected.connect(change_type)
	player_selector.item_selected.connect(changer_player)

func changer_player(idx: int) -> void:
	var item = player_selector.get_item_text(idx)
	gm.editor_player = Utils.str_to_enum(ENUMS.PLAYER_NAME, item)

func change_layer(idx: int) -> void:
	var item = layer_selector.get_item_text(idx)
	type_selector.clear()
	player_selector.visible = false
	if item == "Terrain":
		gm.state = ENUMS.GAME_STATE.CHANGE_TILE
		for tile_type_str in ENUMS.TILE_TYPE.keys():
			type_selector.add_item(tile_type_str)
	elif item == "Resource":
		gm.state = ENUMS.GAME_STATE.CHANGE_RESOURCE
		for resource_str in ENUMS.RESOURCE.keys():
			type_selector.add_item(resource_str)
	elif item == "Unit":
		gm.state = ENUMS.GAME_STATE.CHANGE_UNIT
		for unit_enum in ConstData.UNIT_NAME_TO_DATA.keys():
			var unit_str = Utils.enum_to_str(ENUMS.COMBATANT_NAME, unit_enum)
			type_selector.add_item(unit_str)
		player_selector.clear()
		player_selector.visible = true
		for player_enum in gm.player_enum_to_player.keys():
			var player_str = Utils.enum_to_str(ENUMS.PLAYER_NAME, player_enum)
			player_selector.add_item(player_str)
	else:
		assert(false)

func change_type(idx: int) -> void:
	var item = type_selector.get_item_text(idx)
	var curr_layer = Utils.get_dropdown_selection(layer_selector)
	if curr_layer == "Terrain":
		@warning_ignore("int_as_enum_without_cast")
		gm.editor_tile_type = Utils.str_to_enum(ENUMS.TILE_TYPE, item)
	elif curr_layer == "Resource":
		@warning_ignore("int_as_enum_without_cast")
		gm.editor_resource = Utils.str_to_enum(ENUMS.RESOURCE, item)
	elif curr_layer == "Unit":
		@warning_ignore("int_as_enum_without_cast")
		gm.editor_unit = Utils.str_to_enum(ENUMS.COMBATANT_NAME, item)
	else:
		assert(false)

var game_options := {
		"Blackmap": false,
		"FogOfWar": false,
		"CivSpecials": false,
		"Heros": true,
		"RandomEvents": false,
		"ConsumableResources": true,
		"ReplayMode": false}

func create_new_map() -> bool:
	var maxx: String = %MaxX.text
	var maxy: String = %MaxY.text
	if maxx == "" and maxy == "": return false
	if not maxx.is_valid_int() or not maxy.is_valid_int():
		%Notifications.create_notification_real("The entered size is not an int.")
		return false
	gm = GameManager.create_game_manager("", _root, "", game_options, ENUMS.GAME_MANAGER_PURPOSE.MAP_EDITOR)
	
	var tiles: Array[Tile] = []
	for x in range(int(maxx)):
		for y in range(int(maxy)):
			var new_tile := Tile.create_tile(ENUMS.TILE_TYPE.OCEAN, Vector2i(x,y), gm)
			gm.get_node("Tiles").add_child(new_tile)
			tiles.append(new_tile)
	Tile.update_tilemap(tiles, gm.game_tilemap)
	return true

func load_existing_map() -> bool:
	var map_name = Utils.get_dropdown_selection(map_name_dropdown).to_snake_case()
	var map_description = MapReader.read_map(map_name)["description"]
	%MapName.text = map_name
	%MapDescription.text = map_description
	gm = GameManager.create_game_manager("", _root, map_name, game_options, ENUMS.GAME_MANAGER_PURPOSE.MAP_EDITOR)
	gm.init_map(true)
	var team1 = ENUMS.TEAM_NAME.TEAM_1
	gm.init_default_players([
		PlayerUIMappingStruct.init(ENUMS.PLAYER_NAME.ALPHA, team1, ENUMS.CIV.FRANK, 0, false, ENUMS.TEAM_COLOR.BLUE, 0),
		PlayerUIMappingStruct.init(ENUMS.PLAYER_NAME.BRAVO, team1, ENUMS.CIV.JAPANESE, 0, false, ENUMS.TEAM_COLOR.RED, 1)], ENUMS.AGE.DARK, false)
	gm.init_popup_handler()
	return true

func start() -> void:
	$Camera2D/Init.visible = false
	$Camera2D/Menu.visible = true
	if not create_new_map():
		load_existing_map()
	gm.get_node("CanvasLayer").visible = false
	add_child(gm)
	return

func export_map() -> void:
	var maxx = gm.map_size.x
	var maxy = gm.map_size.y
	
	var map_name = %MapName.text
	if map_name == "":
		%Notifications.create_notification_real("Map name is empty!")
		return
	var map_description = %MapDescription.text
	if map_description == "":
		%Notifications.create_notification_real("Map description is empty!")
		return
	
	var export = {"description": map_description,
		"game_map": Numpy.zeros([maxy, maxx]), "resources": {},
		"map_size": gm.map_size, "spawn_positions": []}
	for x in range(maxx):
		for y in range(maxy):
			var tile: Tile = AUTO.vec_2_tile[Vector2i(x,y)]
			export["game_map"][y][x] = Utils.enum_to_str(ENUMS.TILE_TYPE, tile.tile_type)
	export["resources"] = Utils.dict_map(AUTO.vec_2_resource,
		func(x): return [x[0], Utils.enum_to_str(ENUMS.RESOURCE, x[1].resource_enum)])
	for player: Player in gm.players:
		if player.player_name == ENUMS.PLAYER_NAME.UNSET: continue
		export["spawn_positions"].append({})
		for combatant in AUTO.get_all_combatants():
			combatant = combatant as Combatant
			if combatant.player != player: continue
			if Hero.is_hero(combatant.combatant_enum):
				combatant.combatant_enum = ENUMS.COMBATANT_NAME.HERO
			var combatant_name = Utils.enum_to_str(ENUMS.COMBATANT_NAME, combatant.combatant_enum)
			export["spawn_positions"][-1][combatant.tile_pos] = combatant_name
	
	var file_name = "Maps/" + map_name + ".txt"
	if FileAccess.file_exists(file_name):
		%Notifications.create_notification_real("The map name youve selected is of a map that already exists.")
		%Notifications.create_notification_real("Pick another map name.")
		return
	var file = FileAccess.open(file_name, FileAccess.WRITE)
	file.store_string(JSON.stringify(export, "\t"))
