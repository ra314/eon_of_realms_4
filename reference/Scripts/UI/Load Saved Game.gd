extends Control
class_name LoadSavedGame

@onready var _root: Main = get_tree().get_root().get_node("Main")
var save_folder_selector: OptionButton
var save_file_selector: OptionButton
func curr_save_file_name() -> String:
	var sub_folder_name = Utils.get_dropdown_selection(save_folder_selector)
	var save_file_name = Utils.get_dropdown_selection(save_file_selector)
	return sub_folder_name + "/" + save_file_name

# Called when the node enters the scene tree for the first time.
func _ready():
	_refresh_games()

func _on_navigate() -> void:
	if _root.is_online_game and not _root.is_host:
		%Load_Start_Game.disabled = true
		%Back_To_Lobby.disabled = true
		%Replay_Mode.visible = true
	if _root.is_online_game:
		%Load_Start_Game.disabled = false
		%Back_To_Lobby.disabled = false
		%Replay_Mode.visible = false
	_refresh_games()

func _refresh_games() -> void:
	for node in %Save_Selector_Holder.get_children().duplicate():
		if node == null:
			continue
		
		node.queue_free()
	
	var save_dir := DirAccess.open("res://Saves/")
	var save_folders := save_dir.get_directories()
	save_folders.insert(0, "null")
	save_folder_selector = Main.create_option_menu(save_folders)
	%Save_Selector_Holder.add_child(save_folder_selector)
	save_folder_selector.item_selected.connect(func(x): create_save_file_selector(save_folder_selector.get_item_text(x)))

func create_save_file_selector(sub_folder_name: String) -> void:
	var save_folder := DirAccess.open("res://Saves/"+sub_folder_name)
	if save_file_selector != null: 
		save_file_selector.queue_free()
		save_file_selector = null
	if save_folder == null: return
	
	var save_files := []
	save_files.assign(save_folder.get_files())
	save_files.sort()
	save_files.reverse()
	save_files.insert(0, "null")
	save_files = save_files.filter(func(x: String): return not x.ends_with(".rpt"))
	save_file_selector = Main.create_option_menu(save_files)
	%Save_Selector_Holder.add_child(save_file_selector)
	save_file_selector.item_selected.connect(func(x): load_save_game_data(sub_folder_name+"/"+save_file_selector.get_item_text(x)))

func reset_loaded_text():
	for child in %Load_Player_Data.get_children():
		if child is Label:
			child.text = "N/A"
	%Load_Map_Name.text = "Map Name: N/A"

func load_save_game_data(file_name: String) -> void:
	reset_loaded_text()
	var file = FileAccess.open("res://Saves/" + file_name, FileAccess.READ)
	if file == null:
		printerr("Unable to find file with name ", file_name)
		assert(false)
		return
	var data = JSON.parse_string(file.get_as_text())
	assert(data != null)
	for player in data["players"]:
		# Skip the dummy player
		var player_name_str = player["name"]
		var player_name:= Utils.str_to_enum(ENUMS.PLAYER_NAME, player["name"]) as ENUMS.PLAYER_NAME
		if player_name == ENUMS.PLAYER_NAME.UNSET: continue
		
		var age_name = player["age"]
		var civ_name = player["civ"]
		var num_buildings = len(player["combatants"].filter(
			func(x): return Utils.str_to_enum(ENUMS.COMBATANT_NAME, x.name) in ConstData.BUILDING_NAME_TO_DATA))
		var num_units = len(player["combatants"]) - num_buildings
		var food = player["food"]
		var gold = player["gold"]
		var text = "%s age, %s, %d buildings, %d units, %d food, %d gold" % \
			[age_name, civ_name, num_buildings, num_units, food, gold]
		var label : Label = %Load_Player_Data.get_node(player_name_str) as Label
		if _root.is_online_game and _root.is_host:
			rpc("sync_load_game_data", label.get_path(), text, data["map_name"])
		else:
			sync_load_game_data_real(label.get_path(), text, data["map_name"])

# Synchronizes game data between clients when loading a save
@rpc("call_local")
func sync_load_game_data(path: NodePath, text: String, map: String) -> void:
	sync_load_game_data_real(path, text, map)

func sync_load_game_data_real(path: NodePath, text: String, map: String) -> void:
	var label : Label = get_node(path) as Label
	label.text = text
	label.add_theme_font_size_override("font_size", 50)
	%Load_Map_Name.text = "Map Name: " + map.capitalize()

func start_game() -> void:
	var file = FileAccess.open("res://Saves/" + curr_save_file_name(), FileAccess.READ)
	if file == null:
		return
	var data = JSON.parse_string(file.get_as_text())
	if _root.lobby.get_num_players() != len(data["players"]) and _root.is_online_game:
		var err_msg = "Need %d players, only have %d players" % \
			[len(data["players"]), _root.lobby.get_num_players()]
		_root.create_notification_broadcast(err_msg)
	data["folder_name"] = "res://Saves/" + curr_save_file_name().split("/")[0]
	data["is_replay_mode_enabled"] = %Replay_Mode.button_pressed
	data["visibility"] = %Visibility.button_pressed
	
	if not _root.is_online_game:
		start_game_real(data)
		return
	var err = rpc("start_game_real", data)
	if err:
		printerr("Failed to start game from save data. RpcErr: %s" % [err])

static func collect_game_options_into_dictionary(input: Dictionary) -> GameOptionsStruct:
	return GameOptionsStruct.init(
		input["is_black_map_enabled"],
		input["is_fog_of_war_enabled"],
		input["are_civ_specials_enabled"],
		input["are_heros_enabled"],
		input["are_random_events_enabled"],
		input["are_consumable_resources_enabled"],
		input["are_turn_timers_enabled"],
		input["is_replay_mode_enabled"],
		input["map_name"].to_snake_case(),
		ENUMS.AGE.UNSET
	)

@rpc("call_local")
func start_game_real(data: Dictionary) -> void:
	var gm := GameManager.create_game_manager(data["folder_name"], _root, 
		LoadSavedGame.collect_game_options_into_dictionary(data))
	
	_root.game = gm
	gm._root = _root
	
	# Load saved RNG state.
	RANDOM.rng.seed = data["rng_seed"]
	RANDOM.rng.state = data["rng_state"]
	
	if data["visibility"]:
		gm.is_black_map_enabled = false
		gm.is_fog_of_war_enabled = false
	gm.init_map(false)
	# Add in each player
	for player_data in data["players"]:
		var player := Player.from_json(player_data, gm)
		gm.get_node("Players").add_child(player)
		gm.player_enum_to_player[player.player_name] = player
	var curr_player_name := Utils.str_to_enum(ENUMS.PLAYER_NAME, data["curr_player_name"]) as ENUMS.PLAYER_NAME 
	gm.curr_player = gm.player_enum_to_player[curr_player_name]
	AUTO.combatant_counter = data["combatant_counter"]
	# Add in resources from save data
	for resource_data in data["resources"]:
		var resource = GResource.from_json(resource_data, gm)
		gm.get_node("Resources").add_child(resource)
		if resource.is_dead:
			for player in gm.players:
				if player.player_name in resource.seen_after_death:
					continue
				var tile: Tile = AUTO.vec_2_tile[resource.tile_pos]
				tile.LOS_count_changed.connect(resource.refresh_dead)
				break
	gm.update_label()
	_root.menu._on_enter_game()
	_root.get_node("%Game").add_child(gm)
	#_root.scene_manager._replace_scene(gm)

func _on_back_to_lobby() -> void:
	rpc("_sync_back")

@rpc("call_local")
func _sync_back() -> void:
	_root.menu._on_navigate_game_lobby()
